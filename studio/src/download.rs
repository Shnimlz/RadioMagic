use crate::settings::Language;
use anyhow::{Context, Result, anyhow, bail, ensure};
use command_group::CommandGroup;
use serde::Deserialize;
#[cfg(windows)]
use std::sync::Mutex;
use std::{
    collections::{HashMap, HashSet},
    fs::{self, File},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

pub const MAX_ALBUM_TRACKS: usize = 999;
pub const DYNAMIC_MIX_INSPECT_CAP: usize = 250;
pub const DYNAMIC_MIX_DEFAULT_LIMIT: usize = 50;
pub const LARGE_PLAYLIST_WARN_THRESHOLD: usize = 100;
pub const LONG_TRACK_WARN_SECS: f64 = 20.0 * 60.0;
pub const CHAPTER_SPLIT_AUTO_MIN_SECS: f64 = 15.0 * 60.0;

const MAX_CONSECUTIVE_FAILURES: usize = 5;
const INSPECT_TIMEOUT: Duration = Duration::from_secs(120);
const TRACK_TIMEOUT: Duration = Duration::from_secs(600);
const MIX_DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(1800);
const FFMPEG_TIMEOUT: Duration = Duration::from_secs(600);

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    #[default]
    Flac,
    Ogg,
    Mp3,
    Wav,
    M4a,
    Opus,
}

impl Format {
    pub const ALL: [Self; 6] = [
        Self::Flac,
        Self::Ogg,
        Self::Mp3,
        Self::Wav,
        Self::M4a,
        Self::Opus,
    ];

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Flac => "FLAC",
            Self::Ogg => "OGG",
            Self::Mp3 => "MP3",
            Self::Wav => "WAV",
            Self::M4a => "M4A",
            Self::Opus => "Opus",
        }
    }

    #[must_use]
    pub const fn ext(self) -> &'static str {
        match self {
            Self::Flac => "flac",
            Self::Ogg => "ogg",
            Self::Mp3 => "mp3",
            Self::Wav => "wav",
            Self::M4a => "m4a",
            Self::Opus => "opus",
        }
    }

    const fn codec(self) -> &'static [&'static str] {
        match self {
            Self::Flac => &["flac"],
            Self::Ogg => &["libvorbis", "-q:a", "6"],
            Self::Mp3 => &["libmp3lame", "-q:a", "2"],
            Self::Wav => &["pcm_s16le"],
            Self::M4a => &["aac", "-b:a", "192k"],
            Self::Opus => &["libopus", "-b:a", "160k"],
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Chapter {
    pub index: usize,
    pub title: String,
    pub start_secs: f64,
    pub end_secs: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TrackEntry {
    pub key: String,
    pub title: String,
    pub has_known_title: bool,
    pub url: String,
    pub duration_secs: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SourcePlan {
    Single {
        entry: TrackEntry,
        chapters: Vec<Chapter>,
    },
    Collection {
        title: String,
        id: Option<String>,
        is_dynamic_mix: bool,
        truncated_at_cap: bool,
        entries: Vec<TrackEntry>,
        unavailable_count: usize,
        single_video_url: Option<String>,
    },
}

#[derive(Clone, Debug)]
pub struct Inspection {
    pub raw_url: String,
    pub plan: SourcePlan,
}

impl Inspection {
    #[must_use]
    pub fn default_mode(&self) -> DownloadMode {
        match &self.plan {
            SourcePlan::Single { entry, chapters } => {
                if chapters.len() >= 2
                    && entry
                        .duration_secs
                        .is_some_and(|d| d >= CHAPTER_SPLIT_AUTO_MIN_SECS)
                {
                    DownloadMode::SplitChapters
                } else {
                    DownloadMode::SingleWhole
                }
            }
            SourcePlan::Collection { .. } => DownloadMode::Collection,
        }
    }

    #[must_use]
    pub fn total_items_for_mode(&self, mode: DownloadMode) -> usize {
        match (&self.plan, mode) {
            (SourcePlan::Single { chapters, .. }, DownloadMode::SplitChapters) => chapters.len(),
            (SourcePlan::Collection { entries, .. }, DownloadMode::Collection) => entries.len(),
            _ => 1,
        }
    }

    #[must_use]
    pub fn default_limit(&self, mode: DownloadMode, remaining_slots: usize) -> usize {
        let max_items = self.total_items_for_mode(mode).min(remaining_slots);
        match (&self.plan, mode) {
            (
                SourcePlan::Collection {
                    is_dynamic_mix: true,
                    ..
                },
                DownloadMode::Collection,
            ) => DYNAMIC_MIX_DEFAULT_LIMIT.min(max_items),
            _ => max_items,
        }
    }

    #[must_use]
    pub fn target_dir(&self, mode: DownloadMode, base_dest: &Path) -> PathBuf {
        match (&self.plan, mode) {
            (SourcePlan::Single { entry, .. }, DownloadMode::SplitChapters) => {
                base_dest.join(folder_name(&entry.title, Some(&entry.key)))
            }
            (SourcePlan::Collection { title, id, .. }, DownloadMode::Collection) => {
                base_dest.join(folder_name(title, id.as_deref()))
            }
            _ => base_dest.to_path_buf(),
        }
    }

    #[must_use]
    pub fn expected_keys(&self, mode: DownloadMode, limit: usize) -> Vec<String> {
        match (&self.plan, mode) {
            (SourcePlan::Single { entry, .. }, DownloadMode::SingleWhole) => {
                vec![entry.key.clone()]
            }
            (SourcePlan::Single { entry, chapters }, DownloadMode::SplitChapters) => chapters
                .iter()
                .take(limit)
                .map(|ch| chapter_key(&entry.key, ch.index))
                .collect(),
            (SourcePlan::Collection { entries, .. }, DownloadMode::Collection) => {
                entries.iter().take(limit).map(|e| e.key.clone()).collect()
            }
            (
                SourcePlan::Collection {
                    single_video_url,
                    entries,
                    ..
                },
                DownloadMode::SingleWhole,
            ) => {
                if let Some(url) = single_video_url {
                    if let Some(vid) = extract_youtube_video_id(url) {
                        return vec![sanitize_key(&vid)];
                    }
                    return vec![hash_key(url)];
                }
                entries
                    .first()
                    .map(|e| vec![e.key.clone()])
                    .unwrap_or_default()
            }
            _ => Vec::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DownloadMode {
    SingleWhole,
    SplitChapters,
    Collection,
}

#[derive(Clone, Debug)]
pub struct DownloadRequest {
    pub inspection: Inspection,
    pub mode: DownloadMode,
    pub limit: usize,
    pub format: Format,
    pub dest: PathBuf,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProgressStage {
    Downloading,
    Converting,
    Splitting,
    Waiting,
    Reusing,
}

#[derive(Clone, Debug)]
pub struct FailedTrack {
    pub title: String,
    pub reason: String,
}

#[derive(Clone, Debug)]
pub struct DownloadOutcome {
    pub target_dir: PathBuf,
    pub added: usize,
    pub reused: usize,
    pub failures: Vec<FailedTrack>,
    pub cancelled: bool,
    pub rate_limited: bool,
    pub stopped_early_reason: Option<String>,
    pub fatal_error: Option<String>,
}

#[derive(Clone, Debug)]
pub enum DownloadEvent {
    Progress {
        completed: usize,
        total: usize,
        current_title: String,
        stage: ProgressStage,
        reused: usize,
        failed: usize,
    },
    TrackReady {
        path: PathBuf,
        title: String,
    },
    Finished(DownloadOutcome),
}

#[derive(Clone, Debug)]
struct ResolvedTools {
    yt_dlp: PathBuf,
    deno: PathBuf,
    ffmpeg: Option<PathBuf>,
}

#[cfg(windows)]
struct CachedWindowsTools {
    _dir: tempfile::TempDir,
    yt_dlp: PathBuf,
    deno: PathBuf,
    ffmpeg: Option<PathBuf>,
}

/// Caches bundled external binaries for the lifetime of a Studio session.
/// On Linux this resolves paths next to the executable (zero disk copy).
/// On Windows this extracts `yt-dlp_win.zip`, `deno.exe`, and `ffmpeg.exe` once
/// and cleans up the temporary directory when dropped.
#[derive(Default)]
pub struct ToolCache {
    #[cfg(windows)]
    inner: Mutex<Option<CachedWindowsTools>>,
    #[cfg(all(test, not(windows)))]
    override_tools: Option<ResolvedTools>,
}

impl ToolCache {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[cfg(all(test, not(windows)))]
    fn with_paths(yt_dlp: PathBuf, deno: PathBuf, ffmpeg: PathBuf) -> Self {
        Self {
            override_tools: Some(ResolvedTools {
                yt_dlp,
                deno,
                ffmpeg: Some(ffmpeg),
            }),
        }
    }

    fn resolve(&self, need_ffmpeg: bool) -> Result<ResolvedTools> {
        #[cfg(windows)]
        {
            let mut guard = self
                .inner
                .lock()
                .map_err(|_| anyhow!("tool cache lock poisoned"))?;
            if guard.is_none() {
                let dir = tempfile::tempdir()?;
                let root = dir.path();
                // The official directory build avoids a second self-extracting launcher on Windows.
                let bytes = include_bytes!("../../target/native/win32/yt-dlp_win.zip");
                let tools_dir = root.join("yt-dlp");
                zip::ZipArchive::new(std::io::Cursor::new(&bytes[..]))?.extract(&tools_dir)?;
                let deno = tool(
                    root,
                    "deno.exe",
                    include_bytes!("../../target/native/win32/deno.exe"),
                )?;
                *guard = Some(CachedWindowsTools {
                    _dir: dir,
                    yt_dlp: tools_dir.join("yt-dlp.exe"),
                    deno,
                    ffmpeg: None,
                });
            }
            let cached = guard
                .as_mut()
                .ok_or_else(|| anyhow!("tool cache initialization failed"))?;
            if need_ffmpeg && cached.ffmpeg.is_none() {
                cached.ffmpeg = Some(ffmpeg(cached._dir.path())?);
            }
            Ok(ResolvedTools {
                yt_dlp: cached.yt_dlp.clone(),
                deno: cached.deno.clone(),
                ffmpeg: cached.ffmpeg.clone(),
            })
        }
        #[cfg(not(windows))]
        {
            #[cfg(test)]
            if let Some(tools) = &self.override_tools {
                return Ok(tools.clone());
            }
            Ok(ResolvedTools {
                yt_dlp: tool("yt-dlp")?,
                deno: tool("deno")?,
                ffmpeg: if need_ffmpeg {
                    Some(tool("ffmpeg")?)
                } else {
                    None
                },
            })
        }
    }
}

#[cfg(windows)]
fn tool(dir: &Path, name: &str, bytes: &[u8]) -> Result<PathBuf> {
    let path = dir.join(name);
    fs::write(&path, bytes)?;
    Ok(path)
}

#[cfg(not(windows))]
fn tool(name: &str) -> Result<PathBuf> {
    let path = std::env::current_exe()?.with_file_name(name);
    Ok(if path.is_file() { path } else { name.into() })
}

pub fn ffmpeg(_dir: &Path) -> Result<PathBuf> {
    #[cfg(windows)]
    return tool(
        _dir,
        "ffmpeg.exe",
        include_bytes!("../../target/native/win32/ffmpeg"),
    );
    #[cfg(not(windows))]
    tool("ffmpeg")
}

#[derive(Debug)]
enum RunError {
    Cancelled,
    TimedOut,
    Failed { message: String, stdout: String },
    Io(anyhow::Error),
}

impl RunError {
    fn into_anyhow(self, l: Language) -> anyhow::Error {
        match self {
            Self::Cancelled => anyhow!("cancel"),
            Self::TimedOut => anyhow!(l.pick(
                "Download timed out",
                "Se agotó el tiempo de descarga",
                "Tempo de download esgotado"
            )),
            Self::Failed { message, .. } => anyhow!("{message}"),
            Self::Io(e) => e,
        }
    }
}

fn run_process(
    cmd: &mut Command,
    dir: &Path,
    cancel: &AtomicBool,
    timeout: Duration,
) -> std::result::Result<String, RunError> {
    if cancel.load(Ordering::Relaxed) {
        return Err(RunError::Cancelled);
    }
    let stdout = dir.join("stdout");
    let stderr = dir.join("stderr");
    let stdout_file = File::create(&stdout).map_err(|e| RunError::Io(e.into()))?;
    let stderr_file = File::create(&stderr).map_err(|e| RunError::Io(e.into()))?;
    cmd.stdin(Stdio::null())
        .stdout(stdout_file)
        .stderr(stderr_file);
    let mut group = cmd.group();
    #[cfg(windows)]
    group.creation_flags(0x08000000).kill_on_drop(true);
    let mut child = group.spawn().map_err(|e| {
        let prog = cmd.get_program().to_string_lossy().into_owned();
        RunError::Io(anyhow::Error::new(e).context(prog))
    })?;
    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|e| RunError::Io(e.into()))? {
            break status;
        }
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(RunError::Cancelled);
        }
        if start.elapsed() > timeout {
            let _ = child.kill();
            let _ = child.wait();
            return Err(RunError::TimedOut);
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    let out = fs::read_to_string(&stdout).unwrap_or_default();
    if !status.success() {
        let log = fs::read_to_string(&stderr).unwrap_or_default();
        let message = log
            .lines()
            .rev()
            .find(|s| !s.trim().is_empty())
            .unwrap_or("Download / FFmpeg")
            .chars()
            .take(240)
            .collect::<String>();
        return Err(RunError::Failed {
            message,
            stdout: out,
        });
    }
    Ok(out)
}

fn source_url(raw: &str, l: Language) -> Result<url::Url> {
    let msg = l.pick(
        "Enter an HTTP or HTTPS link",
        "Introduce un enlace HTTP o HTTPS",
        "Insira um link HTTP ou HTTPS",
    );
    let url = url::Url::parse(raw.trim()).context(msg)?;
    ensure!(
        matches!(url.scheme(), "http" | "https")
            && url.has_host()
            && url.username().is_empty()
            && url.password().is_none(),
        msg
    );
    Ok(url)
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct UrlAnalysis {
    is_youtube: bool,
    list_id: Option<String>,
    is_dynamic_mix: bool,
    is_private_youtube_list: bool,
    single_video_url: Option<String>,
}

fn is_youtube_host(host: &str) -> bool {
    let host = host.to_ascii_lowercase();
    host == "youtu.be"
        || host == "youtube.com"
        || host.ends_with(".youtube.com")
        || host == "youtube-nocookie.com"
        || host.ends_with(".youtube-nocookie.com")
}

fn analyze_url(url: &url::Url) -> UrlAnalysis {
    let is_youtube = url.host_str().is_some_and(is_youtube_host);
    if !is_youtube {
        return UrlAnalysis {
            is_youtube: false,
            list_id: None,
            is_dynamic_mix: false,
            is_private_youtube_list: false,
            single_video_url: None,
        };
    }

    let mut list_id = None;
    let mut video_id = None;
    for (k, v) in url.query_pairs() {
        if k == "list" && !v.is_empty() {
            list_id = Some(v.into_owned());
        } else if k == "v" && !v.is_empty() {
            video_id = Some(v.into_owned());
        }
    }

    let is_youtu_be = url
        .host_str()
        .is_some_and(|h| h.eq_ignore_ascii_case("youtu.be"));
    if video_id.is_none() && is_youtu_be {
        let seg = url.path().trim_matches('/');
        if !seg.is_empty() && !seg.contains('/') {
            video_id = Some(seg.to_owned());
        }
    }

    let is_dynamic_mix = list_id
        .as_deref()
        .is_some_and(|id| id.starts_with("RD") && !id.starts_with("RDCLAK"));
    let is_private_youtube_list = list_id
        .as_deref()
        .is_some_and(|id| matches!(id, "WL" | "LL" | "RDMM" | "LM"));

    let single_video_url = if list_id.is_some() {
        video_id.map(|vid| format!("https://www.youtube.com/watch?v={vid}"))
    } else {
        None
    };

    UrlAnalysis {
        is_youtube,
        list_id,
        is_dynamic_mix,
        is_private_youtube_list,
        single_video_url,
    }
}

fn extract_youtube_video_id(raw: &str) -> Option<String> {
    let url = url::Url::parse(raw).ok()?;
    if !url.host_str().is_some_and(is_youtube_host) {
        return None;
    }
    if url
        .host_str()
        .is_some_and(|h| h.eq_ignore_ascii_case("youtu.be"))
    {
        let seg = url.path().trim_matches('/');
        if !seg.is_empty() && !seg.contains('/') {
            return Some(seg.to_owned());
        }
    }
    url.query_pairs()
        .find(|(k, v)| k == "v" && !v.is_empty())
        .map(|(_, v)| v.into_owned())
}

fn is_loopback_url(raw: &str) -> bool {
    url::Url::parse(raw)
        .ok()
        .and_then(|u| u.host_str().map(str::to_ascii_lowercase))
        .is_some_and(|h| matches!(h.as_str(), "127.0.0.1" | "localhost" | "::1" | "[::1]"))
}

fn clean_title(raw: &str) -> String {
    raw.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn is_windows_reserved_name(name: &str) -> bool {
    let base = name.split('.').next().unwrap_or(name);
    matches!(
        base.to_ascii_uppercase().as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    )
}

fn sanitize_segment(raw: &str, max_chars: usize, fallback: &str) -> String {
    let replaced: String = raw
        .chars()
        .take(max_chars)
        .map(|c| {
            if c.is_control() || r#"<>:"/\|?*"#.contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    let trimmed = replaced.trim().trim_end_matches(['.', ' ']);
    if trimmed.is_empty() || trimmed.chars().all(|c| c == '.' || c == '_') {
        return fallback.to_owned();
    }
    if is_windows_reserved_name(trimmed) {
        format!("_{trimmed}")
    } else {
        trimmed.to_owned()
    }
}

fn sanitize_key(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(28)
        .collect();
    if cleaned.is_empty() {
        hash_key(raw)
    } else {
        cleaned
    }
}

fn hash_key(input: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in input.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{hash:016x}")
}

fn chapter_key(video_key: &str, chapter_index: usize) -> String {
    format!("{video_key}_ch{chapter_index:03}")
}

fn folder_name(title: &str, id: Option<&str>) -> String {
    let clean = sanitize_segment(title, 44, "Playlist");
    match id.map(sanitize_key).filter(|k| !k.is_empty()) {
        Some(key) => {
            let short_key: String = key.chars().take(16).collect();
            format!("{clean} [{short_key}]")
        }
        None => clean,
    }
}

fn track_filename(order: Option<usize>, title: &str, key: &str, format: Format) -> String {
    let clean = sanitize_segment(title, 48, "Track");
    let safe_key = sanitize_key(key);
    let ext = format.ext();
    match order {
        Some(n) => format!("{n:03} - {clean} [{safe_key}].{ext}"),
        None => format!("RM - {clean} [{safe_key}].{ext}"),
    }
}

fn extract_key_from_filename(file_name: &str, format: Format) -> Option<String> {
    let suffix = format!(".{}", format.ext());
    let stem = file_name.strip_suffix(&suffix)?;
    let inner = stem.strip_suffix(']')?;
    let start = inner.rfind('[')?;
    let key = &inner[start + 1..];
    if !key.is_empty()
        && key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        Some(key.to_owned())
    } else {
        None
    }
}

pub fn index_existing_tracks(dir: &Path, format: Format) -> HashMap<String, PathBuf> {
    let mut map = HashMap::new();
    let Ok(entries) = fs::read_dir(dir) else {
        return map;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        if entry.metadata().map(|m| m.len()).unwrap_or(0) == 0 {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if let Some(key) = extract_key_from_filename(name, format) {
            map.entry(key).or_insert(path);
        }
    }
    map
}

#[must_use]
pub fn count_cached_tracks(
    inspection: &Inspection,
    mode: DownloadMode,
    limit: usize,
    format: Format,
    base_dest: &Path,
) -> usize {
    let target = inspection.target_dir(mode, base_dest);
    let existing = index_existing_tracks(&target, format);
    if existing.is_empty() {
        return 0;
    }
    inspection
        .expected_keys(mode, limit)
        .iter()
        .filter(|k| existing.contains_key(k.as_str()))
        .count()
}

fn is_unavailable_entry(entry: &RawEntry) -> bool {
    if let Some(title) = entry.title.as_deref() {
        let lower = title.trim().to_ascii_lowercase();
        if matches!(
            lower.as_str(),
            "[deleted video]" | "[private video]" | "[unavailable video]"
        ) {
            return true;
        }
    }
    if let Some(avail) = entry.availability.as_deref()
        && matches!(
            avail.to_ascii_lowercase().as_str(),
            "private" | "needs_auth" | "subscriber_only" | "premium_only"
        )
    {
        return true;
    }
    if let Some(live) = entry.live_status.as_deref()
        && matches!(
            live.to_ascii_lowercase().as_str(),
            "is_live" | "is_upcoming"
        )
    {
        return true;
    }
    false
}

fn is_rate_limit_error(message: &str) -> bool {
    let lower = message.to_ascii_lowercase();
    lower.contains("http error 429")
        || lower.contains("too many requests")
        || lower.contains("sign in to confirm")
        || lower.contains("not a bot")
        || lower.contains("rate-limit")
        || lower.contains("rate limit")
}

fn extract_title_from_filename(path: &Path) -> Option<String> {
    let stem = path.file_stem()?.to_str()?;
    let without_key = if let Some(inner) = stem.strip_suffix(']')
        && let Some(start) = inner.rfind('[')
    {
        inner[..start].trim_end()
    } else {
        stem
    };
    let stripped = if let Some(rest) = without_key.strip_prefix("RM - ") {
        rest
    } else if let Some((prefix, rest)) = without_key.split_once(" - ")
        && prefix.chars().all(|c| c.is_ascii_digit())
    {
        rest
    } else {
        without_key
    };
    let cleaned = clean_title(stripped);
    (!cleaned.is_empty()).then_some(cleaned)
}

fn extract_smuggled_videoid(raw_url: &str) -> Option<String> {
    let (_, fragment) = raw_url.split_once("#__youtubedl_smuggle=")?;
    let pair = format!("v={fragment}");
    let decoded = url::form_urlencoded::parse(pair.as_bytes())
        .next()
        .map(|(_, v)| v.into_owned())
        .unwrap_or_else(|| fragment.to_owned());
    let json: serde_json::Value = serde_json::from_str(&decoded).ok()?;
    json.get("force_videoid")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
}

fn resolve_entry_url(entry: &RawEntry, parent_is_youtube: bool, l: Language) -> Option<String> {
    let entry_is_youtube = parent_is_youtube
        || entry
            .ie_key
            .as_deref()
            .is_some_and(|k| k.to_ascii_lowercase().starts_with("youtube"));

    if let Some(u) = entry
        .webpage_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if let Ok(parsed) = source_url(u, l) {
            return Some(parsed.into());
        }
        if u.contains("://") {
            return None;
        }
    }
    if let Some(u) = entry
        .url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if let Ok(parsed) = source_url(u, l) {
            return Some(parsed.into());
        }
        if u.contains("://") {
            return None;
        }
        if entry_is_youtube && !u.contains('/') {
            let candidate = format!("https://www.youtube.com/watch?v={u}");
            if let Ok(parsed) = source_url(&candidate, l) {
                return Some(parsed.into());
            }
        }
        return None;
    }
    if entry_is_youtube
        && let Some(id) = entry.id.as_deref().map(str::trim).filter(|s| !s.is_empty())
    {
        let candidate = format!("https://www.youtube.com/watch?v={id}");
        if let Ok(parsed) = source_url(&candidate, l) {
            return Some(parsed.into());
        }
    }
    None
}

fn compute_entry_key(id: Option<&str>, resolved_url: &str) -> String {
    if let Some(id) = id.map(str::trim).filter(|s| !s.is_empty()) {
        return sanitize_key(id);
    }
    if let Some(smuggled) = extract_smuggled_videoid(resolved_url) {
        return sanitize_key(&smuggled);
    }
    if let Some(vid) = extract_youtube_video_id(resolved_url) {
        return sanitize_key(&vid);
    }
    hash_key(resolved_url)
}

#[derive(Deserialize)]
struct RawMetadata {
    #[serde(rename = "_type")]
    kind: Option<String>,
    id: Option<String>,
    title: Option<String>,
    webpage_url: Option<String>,
    original_url: Option<String>,
    url: Option<String>,
    duration: Option<f64>,
    chapters: Option<Vec<RawChapter>>,
    entries: Option<Vec<Option<RawEntry>>>,
    availability: Option<String>,
    live_status: Option<String>,
}

#[derive(Deserialize)]
struct RawChapter {
    start_time: f64,
    end_time: f64,
    title: Option<String>,
}

#[derive(Deserialize)]
struct RawEntry {
    #[serde(rename = "_type")]
    kind: Option<String>,
    id: Option<String>,
    title: Option<String>,
    url: Option<String>,
    webpage_url: Option<String>,
    ie_key: Option<String>,
    duration: Option<f64>,
    availability: Option<String>,
    live_status: Option<String>,
}

fn parse_inspection_json(
    raw_json: &str,
    original_url: &url::Url,
    analysis: &UrlAnalysis,
    inspect_cap: usize,
    l: Language,
) -> Result<Inspection> {
    let meta: RawMetadata = serde_json::from_str(raw_json.trim()).context(l.pick(
        "Could not read link metadata",
        "No se pudieron leer los metadatos del enlace",
        "Não foi possível ler os metadados do link",
    ))?;

    if let Some(live) = meta.live_status.as_deref()
        && matches!(
            live.to_ascii_lowercase().as_str(),
            "is_live" | "is_upcoming"
        )
    {
        bail!(l.pick(
            "Live streams cannot be added to an album",
            "Las transmisiones en directo no se pueden añadir a un álbum",
            "Transmissões ao vivo não podem ser adicionadas ao álbum",
        ));
    }

    if let Some(avail) = meta.availability.as_deref()
        && matches!(
            avail.to_ascii_lowercase().as_str(),
            "private" | "needs_auth" | "subscriber_only" | "premium_only"
        )
    {
        bail!(l.pick(
            "This source requires login or is private",
            "Esta fuente requiere inicio de sesión o es privada",
            "Esta fonte exige login ou é privada",
        ));
    }

    let is_playlist = meta.kind.as_deref() == Some("playlist") || meta.entries.is_some();
    if is_playlist {
        let raw_entries = meta.entries.unwrap_or_default();
        let raw_len = raw_entries.len();
        let mut entries = Vec::with_capacity(raw_len);
        let mut seen_keys = HashSet::with_capacity(raw_len);
        let mut unavailable_count = 0usize;
        let mut nested_playlists = 0usize;

        for maybe_entry in raw_entries {
            let Some(entry) = maybe_entry else {
                unavailable_count += 1;
                continue;
            };
            if matches!(entry.kind.as_deref(), Some("playlist" | "multi_video")) {
                nested_playlists += 1;
                continue;
            }
            if is_unavailable_entry(&entry) {
                unavailable_count += 1;
                continue;
            }
            let Some(resolved_url) = resolve_entry_url(&entry, analysis.is_youtube, l) else {
                unavailable_count += 1;
                continue;
            };
            let key = compute_entry_key(entry.id.as_deref(), &resolved_url);
            if !seen_keys.insert(key.clone()) {
                continue;
            }
            let cleaned = entry
                .title
                .as_deref()
                .map(clean_title)
                .filter(|t| !t.is_empty());
            let has_known_title = cleaned.is_some();
            let title = cleaned.unwrap_or_else(|| format!("Track {:03}", entries.len() + 1));
            let duration_secs = entry.duration.filter(|d| d.is_finite() && *d > 0.0);
            entries.push(TrackEntry {
                key,
                title,
                has_known_title,
                url: resolved_url,
                duration_secs,
            });
        }

        if entries.is_empty() {
            if nested_playlists > 0 {
                bail!(l.pick(
                    "Paste a specific playlist, mix or /videos link instead of a channel root",
                    "Pega un enlace de playlist, mix o pestaña /videos en lugar de la portada del canal",
                    "Cole o link de uma playlist, mix ou aba /videos em vez da página inicial do canal",
                ));
            }
            bail!(l.pick(
                "No downloadable tracks found in this playlist",
                "No se encontraron pistas descargables en esta playlist",
                "Nenhuma faixa disponível encontrada nesta playlist",
            ));
        }

        let title = meta
            .title
            .as_deref()
            .map(clean_title)
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| {
                if analysis.is_dynamic_mix {
                    "YouTube Mix".to_owned()
                } else {
                    "Playlist".to_owned()
                }
            });
        let id = meta
            .id
            .filter(|s| !s.trim().is_empty())
            .or_else(|| analysis.list_id.clone());

        return Ok(Inspection {
            raw_url: original_url.as_str().to_owned(),
            plan: SourcePlan::Collection {
                title,
                id,
                is_dynamic_mix: analysis.is_dynamic_mix,
                truncated_at_cap: raw_len >= inspect_cap,
                entries,
                unavailable_count,
                single_video_url: analysis.single_video_url.clone(),
            },
        });
    }

    // Single media item (possibly with chapters for a DJ / album mix)
    let resolved_url = meta
        .webpage_url
        .as_deref()
        .and_then(|u| source_url(u, l).ok())
        .or_else(|| {
            meta.original_url
                .as_deref()
                .and_then(|u| source_url(u, l).ok())
        })
        .or_else(|| meta.url.as_deref().and_then(|u| source_url(u, l).ok()))
        .map_or_else(|| original_url.as_str().to_owned(), String::from);

    let key = compute_entry_key(meta.id.as_deref(), &resolved_url);
    let cleaned_title = meta
        .title
        .as_deref()
        .map(clean_title)
        .filter(|t| !t.is_empty());
    let has_known_title = cleaned_title.is_some();
    let title = cleaned_title.unwrap_or_else(|| "Track".to_owned());
    let duration_secs = meta.duration.filter(|d| d.is_finite() && *d > 0.0);

    let mut chapters = Vec::new();
    if let Some(raw_chapters) = meta.chapters {
        for ch in raw_chapters {
            if !ch.start_time.is_finite()
                || !ch.end_time.is_finite()
                || ch.start_time < 0.0
                || ch.end_time <= ch.start_time + 0.5
            {
                continue;
            }
            let index = chapters.len() + 1;
            let ch_title = ch
                .title
                .as_deref()
                .map(clean_title)
                .filter(|t| !t.is_empty())
                .unwrap_or_else(|| format!("Track {index:02}"));
            chapters.push(Chapter {
                index,
                title: ch_title,
                start_secs: ch.start_time,
                end_secs: ch.end_time,
            });
        }
    }

    Ok(Inspection {
        raw_url: original_url.as_str().to_owned(),
        plan: SourcePlan::Single {
            entry: TrackEntry {
                key,
                title,
                has_known_title,
                url: resolved_url,
                duration_secs,
            },
            chapters,
        },
    })
}

pub fn inspect(
    raw: &str,
    cache: &ToolCache,
    cancel: &AtomicBool,
    l: Language,
) -> Result<Inspection> {
    let url = source_url(raw, l)?;
    ensure!(!cancel.load(Ordering::Relaxed), "cancel");
    let analysis = analyze_url(&url);
    let tools = cache.resolve(false)?;
    let tmp = tempfile::tempdir()?;
    let inspect_cap = if analysis.is_dynamic_mix {
        DYNAMIC_MIX_INSPECT_CAP
    } else {
        MAX_ALBUM_TRACKS
    };
    let item_range = format!("1:{inspect_cap}");

    let mut cmd = Command::new(&tools.yt_dlp);
    cmd.current_dir(tmp.path())
        .args([
            "--ignore-config",
            "--no-plugin-dirs",
            "--yes-playlist",
            "--flat-playlist",
            "--dump-single-json",
            "--no-warnings",
            "--no-abort-on-error",
            "--socket-timeout",
            "20",
            "--retries",
            "2",
            "--encoding",
            "utf-8",
            "--playlist-items",
            &item_range,
            "--js-runtimes",
        ])
        .arg(format!("deno:{}", tools.deno.display()))
        .arg("--")
        .arg(url.as_str());

    let raw_json = match run_process(&mut cmd, tmp.path(), cancel, INSPECT_TIMEOUT) {
        Ok(out) => out,
        Err(RunError::Failed { message, stdout }) => {
            // yt-dlp can return a non-zero exit code when a playlist contains
            // some unavailable items even though stdout holds valid playlist JSON.
            if !stdout.trim().is_empty()
                && let Ok(parsed) = parse_inspection_json(&stdout, &url, &analysis, inspect_cap, l)
            {
                return Ok(parsed);
            }
            if analysis.is_private_youtube_list {
                bail!(
                    "{} · {message}",
                    l.pick(
                        "This YouTube list requires browser login, which Studio does not import",
                        "Esta lista de YouTube requiere sesión del navegador y Studio no importa cookies",
                        "Esta lista do YouTube exige login do navegador e o Studio não importa cookies",
                    )
                );
            }
            bail!("{message}");
        }
        Err(err) => return Err(err.into_anyhow(l)).context("yt-dlp"),
    };

    parse_inspection_json(&raw_json, &url, &analysis, inspect_cap, l)
}

fn sleep_cancellable(duration: Duration, cancel: &AtomicBool) -> bool {
    let start = Instant::now();
    while start.elapsed() < duration {
        if cancel.load(Ordering::Relaxed) {
            return true;
        }
        let remain = duration.saturating_sub(start.elapsed());
        std::thread::sleep(remain.min(Duration::from_millis(100)));
    }
    cancel.load(Ordering::Relaxed)
}

fn download_raw_source(
    tools: &ResolvedTools,
    entry_url: &str,
    work_dir: &Path,
    cancel: &AtomicBool,
    timeout: Duration,
) -> std::result::Result<(PathBuf, Option<String>), RunError> {
    let mut cmd = Command::new(&tools.yt_dlp);
    cmd.current_dir(work_dir)
        .args([
            "--ignore-config",
            "--no-plugin-dirs",
            "--no-playlist",
            "--playlist-items",
            "1",
            "--socket-timeout",
            "20",
            "--retries",
            "3",
            "--retry-sleep",
            "exp=1:10",
            "--no-progress",
            "--no-simulate",
            "--encoding",
            "utf-8",
            "--print",
            "after_move:%(filepath)j",
            "--print",
            "after_move:%(title)j",
            "-f",
            "bestaudio/best",
            "-o",
            "source",
            "--js-runtimes",
        ])
        .arg(format!("deno:{}", tools.deno.display()))
        .arg("--")
        .arg(entry_url);

    let metadata = run_process(&mut cmd, work_dir, cancel, timeout)?;
    let lines: Vec<&str> = metadata
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let parsed_path = lines
        .iter()
        .rev()
        .nth(1)
        .and_then(|line| serde_json::from_str::<String>(line).ok())
        .map(PathBuf::from)
        .filter(|p| p.is_file());
    let parsed_title = lines
        .last()
        .and_then(|line| serde_json::from_str::<String>(line).ok())
        .map(|s| clean_title(&s))
        .filter(|s| !s.is_empty());

    let source_path = parsed_path.unwrap_or_else(|| work_dir.join("source"));
    if !source_path.is_file() {
        return Err(RunError::Failed {
            message: "yt-dlp produced no audio file".to_owned(),
            stdout: metadata,
        });
    }
    Ok((source_path, parsed_title))
}

#[allow(clippy::too_many_arguments)]
fn convert_to_target(
    ffmpeg_bin: &Path,
    source_path: &Path,
    target_dir: &Path,
    final_name: &str,
    format: Format,
    slice: Option<(f64, f64)>,
    work_dir: &Path,
    cancel: &AtomicBool,
) -> std::result::Result<PathBuf, RunError> {
    let staging = tempfile::Builder::new()
        .prefix(".studio-")
        .tempdir_in(target_dir)
        .map_err(|e| RunError::Io(e.into()))?;
    let staged_file = staging.path().join(final_name);

    let mut ff = Command::new(ffmpeg_bin);
    ff.args([
        "-nostdin",
        "-y",
        "-v",
        "error",
        "-protocol_whitelist",
        "file,pipe",
    ]);
    if let Some((start_secs, end_secs)) = slice {
        let dur_secs = (end_secs - start_secs).max(0.1);
        ff.args([
            "-ss",
            &format!("{start_secs:.3}"),
            "-t",
            &format!("{dur_secs:.3}"),
        ]);
    }
    ff.arg("-i")
        .arg(source_path)
        .args(["-map", "0:a:0", "-vn", "-c:a"])
        .args(format.codec())
        .arg(&staged_file);

    run_process(&mut ff, work_dir, cancel, FFMPEG_TIMEOUT)?;
    if cancel.load(Ordering::Relaxed) {
        return Err(RunError::Cancelled);
    }
    let meta = fs::metadata(&staged_file).map_err(|e| RunError::Io(e.into()))?;
    if meta.len() == 0 {
        return Err(RunError::Failed {
            message: "FFmpeg produced an empty audio file".to_owned(),
            stdout: String::new(),
        });
    }

    let final_path = unique_dest_path(target_dir, final_name);
    fs::rename(&staged_file, &final_path).map_err(|e| RunError::Io(e.into()))?;
    Ok(final_path)
}

fn unique_dest_path(dir: &Path, preferred_name: &str) -> PathBuf {
    let candidate = dir.join(preferred_name);
    if !candidate.exists() {
        return candidate;
    }
    let path = Path::new(preferred_name);
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("track");
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    let (prefix, key_tag) = if let Some(inner) = stem.strip_suffix(']')
        && let Some(start) = inner.rfind('[')
    {
        (inner[..start].trim_end(), Some(&stem[start..]))
    } else {
        (stem, None)
    };
    for n in 2..=9999 {
        let name = match (key_tag, ext.is_empty()) {
            (Some(tag), false) => format!("{prefix} ({n}) {tag}.{ext}"),
            (Some(tag), true) => format!("{prefix} ({n}) {tag}"),
            (None, false) => format!("{prefix} ({n}).{ext}"),
            (None, true) => format!("{prefix} ({n})"),
        };
        let next = dir.join(name);
        if !next.exists() {
            return next;
        }
    }
    candidate
}

pub fn execute(
    req: &DownloadRequest,
    cache: &ToolCache,
    cancel: &AtomicBool,
    l: Language,
    mut emit: impl FnMut(DownloadEvent),
) {
    let target_dir = req.inspection.target_dir(req.mode, &req.dest);
    let mut outcome = DownloadOutcome {
        target_dir: target_dir.clone(),
        added: 0,
        reused: 0,
        failures: Vec::new(),
        cancelled: false,
        rate_limited: false,
        stopped_early_reason: None,
        fatal_error: None,
    };

    if cancel.load(Ordering::Relaxed) {
        outcome.cancelled = true;
        emit(DownloadEvent::Finished(outcome));
        return;
    }

    if let Err(err) = fs::create_dir_all(&target_dir) {
        outcome.fatal_error = Some(format!("{err}"));
        emit(DownloadEvent::Finished(outcome));
        return;
    }

    let tools = match cache.resolve(true) {
        Ok(t) => t,
        Err(err) => {
            outcome.fatal_error = Some(format!("{err:#}"));
            emit(DownloadEvent::Finished(outcome));
            return;
        }
    };
    let Some(ffmpeg_bin) = tools.ffmpeg.as_deref() else {
        outcome.fatal_error = Some("FFmpeg unavailable".to_owned());
        emit(DownloadEvent::Finished(outcome));
        return;
    };

    match (&req.inspection.plan, req.mode) {
        (SourcePlan::Single { entry, chapters }, DownloadMode::SplitChapters)
            if chapters.len() >= 2 =>
        {
            execute_split_chapters(
                entry,
                chapters,
                req.limit,
                req.format,
                &target_dir,
                &tools,
                ffmpeg_bin,
                cancel,
                l,
                &mut outcome,
                &mut emit,
            );
        }
        (SourcePlan::Collection { entries, .. }, DownloadMode::Collection) => {
            execute_collection(
                entries,
                req.limit,
                req.format,
                &target_dir,
                &tools,
                ffmpeg_bin,
                cancel,
                l,
                &mut outcome,
                &mut emit,
            );
        }
        (SourcePlan::Single { entry, .. }, _) => {
            execute_single_entry(
                entry,
                req.format,
                &target_dir,
                &tools,
                ffmpeg_bin,
                cancel,
                l,
                &mut outcome,
                &mut emit,
            );
        }
        (
            SourcePlan::Collection {
                single_video_url,
                entries,
                ..
            },
            _,
        ) => {
            let entry = if let Some(url) = single_video_url {
                let vid_key = extract_youtube_video_id(url)
                    .map(|id| sanitize_key(&id))
                    .unwrap_or_else(|| hash_key(url));
                if let Some(found) = entries.iter().find(|e| e.key == vid_key) {
                    found.clone()
                } else {
                    TrackEntry {
                        key: vid_key,
                        title: "Track".to_owned(),
                        has_known_title: false,
                        url: url.clone(),
                        duration_secs: None,
                    }
                }
            } else if let Some(first) = entries.first() {
                first.clone()
            } else {
                outcome.fatal_error = Some(
                    l.pick(
                        "No track available to download",
                        "No hay ninguna pista disponible para descargar",
                        "Nenhuma faixa disponível para baixar",
                    )
                    .to_owned(),
                );
                emit(DownloadEvent::Finished(outcome));
                return;
            };
            execute_single_entry(
                &entry,
                req.format,
                &target_dir,
                &tools,
                ffmpeg_bin,
                cancel,
                l,
                &mut outcome,
                &mut emit,
            );
        }
    }

    emit(DownloadEvent::Finished(outcome));
}

#[allow(clippy::too_many_arguments)]
fn execute_single_entry(
    entry: &TrackEntry,
    format: Format,
    target_dir: &Path,
    tools: &ResolvedTools,
    ffmpeg_bin: &Path,
    cancel: &AtomicBool,
    l: Language,
    outcome: &mut DownloadOutcome,
    emit: &mut impl FnMut(DownloadEvent),
) {
    let existing = index_existing_tracks(target_dir, format);
    if let Some(path) = existing.get(&entry.key) {
        let reused_title = if entry.has_known_title {
            entry.title.clone()
        } else {
            extract_title_from_filename(path).unwrap_or_else(|| entry.title.clone())
        };
        emit(DownloadEvent::Progress {
            completed: 0,
            total: 1,
            current_title: reused_title.clone(),
            stage: ProgressStage::Reusing,
            reused: 0,
            failed: 0,
        });
        outcome.reused += 1;
        outcome.added += 1;
        emit(DownloadEvent::TrackReady {
            path: path.clone(),
            title: reused_title,
        });
        return;
    }

    let tmp = match tempfile::tempdir() {
        Ok(t) => t,
        Err(e) => {
            outcome.fatal_error = Some(format!("{e}"));
            return;
        }
    };

    emit(DownloadEvent::Progress {
        completed: 0,
        total: 1,
        current_title: entry.title.clone(),
        stage: ProgressStage::Downloading,
        reused: 0,
        failed: 0,
    });

    let timeout = if entry
        .duration_secs
        .is_some_and(|d| d >= LONG_TRACK_WARN_SECS)
    {
        MIX_DOWNLOAD_TIMEOUT
    } else {
        TRACK_TIMEOUT
    };

    let (source_path, downloaded_title) =
        match download_raw_source(tools, &entry.url, tmp.path(), cancel, timeout) {
            Ok(res) => res,
            Err(RunError::Cancelled) => {
                outcome.cancelled = true;
                return;
            }
            Err(err) => {
                outcome.fatal_error = Some(format!("yt-dlp · {}", err.into_anyhow(l)));
                return;
            }
        };

    let final_title = if entry.has_known_title {
        entry.title.clone()
    } else {
        downloaded_title.unwrap_or_else(|| entry.title.clone())
    };

    emit(DownloadEvent::Progress {
        completed: 0,
        total: 1,
        current_title: final_title.clone(),
        stage: ProgressStage::Converting,
        reused: 0,
        failed: 0,
    });

    let filename = track_filename(None, &final_title, &entry.key, format);
    match convert_to_target(
        ffmpeg_bin,
        &source_path,
        target_dir,
        &filename,
        format,
        None,
        tmp.path(),
        cancel,
    ) {
        Ok(path) => {
            outcome.added += 1;
            emit(DownloadEvent::TrackReady {
                path,
                title: final_title,
            });
        }
        Err(RunError::Cancelled) => {
            outcome.cancelled = true;
        }
        Err(err) => {
            outcome.fatal_error = Some(format!("FFmpeg · {}", err.into_anyhow(l)));
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn execute_split_chapters(
    entry: &TrackEntry,
    chapters: &[Chapter],
    limit: usize,
    format: Format,
    target_dir: &Path,
    tools: &ResolvedTools,
    ffmpeg_bin: &Path,
    cancel: &AtomicBool,
    l: Language,
    outcome: &mut DownloadOutcome,
    emit: &mut impl FnMut(DownloadEvent),
) {
    let selected: Vec<&Chapter> = chapters.iter().take(limit.min(MAX_ALBUM_TRACKS)).collect();
    let total = selected.len();
    if total == 0 {
        return;
    }

    let existing = index_existing_tracks(target_dir, format);
    let mut missing = Vec::new();
    let mut completed = 0usize;

    for ch in &selected {
        if cancel.load(Ordering::Relaxed) {
            outcome.cancelled = true;
            return;
        }
        let key = chapter_key(&entry.key, ch.index);
        if let Some(path) = existing.get(&key) {
            emit(DownloadEvent::Progress {
                completed,
                total,
                current_title: ch.title.clone(),
                stage: ProgressStage::Reusing,
                reused: outcome.reused,
                failed: outcome.failures.len(),
            });
            outcome.reused += 1;
            outcome.added += 1;
            completed += 1;
            emit(DownloadEvent::TrackReady {
                path: path.clone(),
                title: ch.title.clone(),
            });
        } else {
            missing.push((*ch, key));
        }
    }

    if missing.is_empty() {
        return;
    }

    let tmp = match tempfile::tempdir() {
        Ok(t) => t,
        Err(e) => {
            outcome.fatal_error = Some(format!("{e}"));
            return;
        }
    };

    emit(DownloadEvent::Progress {
        completed,
        total,
        current_title: entry.title.clone(),
        stage: ProgressStage::Downloading,
        reused: outcome.reused,
        failed: outcome.failures.len(),
    });

    let (source_path, _) =
        match download_raw_source(tools, &entry.url, tmp.path(), cancel, MIX_DOWNLOAD_TIMEOUT) {
            Ok(res) => res,
            Err(RunError::Cancelled) => {
                outcome.cancelled = true;
                return;
            }
            Err(err) => {
                outcome.fatal_error = Some(format!("yt-dlp · {}", err.into_anyhow(l)));
                return;
            }
        };

    for (ch, key) in missing {
        if cancel.load(Ordering::Relaxed) {
            outcome.cancelled = true;
            break;
        }
        emit(DownloadEvent::Progress {
            completed,
            total,
            current_title: ch.title.clone(),
            stage: ProgressStage::Splitting,
            reused: outcome.reused,
            failed: outcome.failures.len(),
        });
        let fname = track_filename(Some(ch.index), &ch.title, &key, format);
        match convert_to_target(
            ffmpeg_bin,
            &source_path,
            target_dir,
            &fname,
            format,
            Some((ch.start_secs, ch.end_secs)),
            tmp.path(),
            cancel,
        ) {
            Ok(path) => {
                outcome.added += 1;
                completed += 1;
                emit(DownloadEvent::TrackReady {
                    path,
                    title: ch.title.clone(),
                });
            }
            Err(RunError::Cancelled) => {
                outcome.cancelled = true;
                break;
            }
            Err(err) => {
                completed += 1;
                outcome.failures.push(FailedTrack {
                    title: ch.title.clone(),
                    reason: err.into_anyhow(l).to_string(),
                });
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn execute_collection(
    entries: &[TrackEntry],
    limit: usize,
    format: Format,
    target_dir: &Path,
    tools: &ResolvedTools,
    ffmpeg_bin: &Path,
    cancel: &AtomicBool,
    l: Language,
    outcome: &mut DownloadOutcome,
    emit: &mut impl FnMut(DownloadEvent),
) {
    let selected = &entries[..entries.len().min(limit).min(MAX_ALBUM_TRACKS)];
    let total = selected.len();
    if total == 0 {
        return;
    }

    let existing = index_existing_tracks(target_dir, format);
    let pace_delay = if total > 50 {
        Duration::from_millis(2200)
    } else {
        Duration::from_millis(1200)
    };
    let mut did_network_download = false;
    let mut consecutive_failures = 0usize;

    for (idx, entry) in selected.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            outcome.cancelled = true;
            break;
        }
        let order = idx + 1;

        if let Some(path) = existing.get(&entry.key) {
            let reused_title = if entry.has_known_title {
                entry.title.clone()
            } else {
                extract_title_from_filename(path).unwrap_or_else(|| entry.title.clone())
            };
            emit(DownloadEvent::Progress {
                completed: idx,
                total,
                current_title: reused_title.clone(),
                stage: ProgressStage::Reusing,
                reused: outcome.reused,
                failed: outcome.failures.len(),
            });
            outcome.reused += 1;
            outcome.added += 1;
            emit(DownloadEvent::TrackReady {
                path: path.clone(),
                title: reused_title,
            });
            continue;
        }

        if did_network_download && !is_loopback_url(&entry.url) {
            emit(DownloadEvent::Progress {
                completed: idx,
                total,
                current_title: entry.title.clone(),
                stage: ProgressStage::Waiting,
                reused: outcome.reused,
                failed: outcome.failures.len(),
            });
            if sleep_cancellable(pace_delay, cancel) {
                outcome.cancelled = true;
                break;
            }
        }

        let track_tmp = match tempfile::tempdir() {
            Ok(t) => t,
            Err(e) => {
                outcome.fatal_error = Some(format!("{e}"));
                break;
            }
        };

        emit(DownloadEvent::Progress {
            completed: idx,
            total,
            current_title: entry.title.clone(),
            stage: ProgressStage::Downloading,
            reused: outcome.reused,
            failed: outcome.failures.len(),
        });

        did_network_download = true;
        let (source_path, downloaded_title) = match download_raw_source(
            tools,
            &entry.url,
            track_tmp.path(),
            cancel,
            TRACK_TIMEOUT,
        ) {
            Ok(res) => res,
            Err(RunError::Cancelled) => {
                outcome.cancelled = true;
                break;
            }
            Err(err) => {
                let msg = err.into_anyhow(l).to_string();
                let rate_limited = is_rate_limit_error(&msg);
                outcome.failures.push(FailedTrack {
                    title: entry.title.clone(),
                    reason: msg,
                });
                consecutive_failures += 1;
                if rate_limited {
                    outcome.rate_limited = true;
                    outcome.stopped_early_reason = Some(
                            l.pick(
                                "YouTube rate-limited or requested login. Completed tracks were kept; try again later to resume.",
                                "YouTube limitó las peticiones o pidió sesión. Las pistas completadas se conservan; vuelve a intentarlo más tarde para reanudar.",
                                "O YouTube limitou as requisições ou pediu login. As faixas concluídas foram mantidas; tente novamente mais tarde para retomar.",
                            )
                            .to_owned(),
                        );
                    break;
                }
                if consecutive_failures >= MAX_CONSECUTIVE_FAILURES {
                    outcome.stopped_early_reason = Some(
                            l.pick(
                                "Stopped after 5 consecutive failures. Completed tracks were kept; run again to resume.",
                                "Detenido tras 5 fallos seguidos. Las pistas completadas se conservan; ejecuta de nuevo para reanudar.",
                                "Interrompido após 5 falhas seguidas. As faixas concluídas foram mantidas; execute novamente para retomar.",
                            )
                            .to_owned(),
                        );
                    break;
                }
                continue;
            }
        };

        let final_title = if entry.has_known_title {
            entry.title.clone()
        } else {
            downloaded_title.unwrap_or_else(|| entry.title.clone())
        };

        emit(DownloadEvent::Progress {
            completed: idx,
            total,
            current_title: final_title.clone(),
            stage: ProgressStage::Converting,
            reused: outcome.reused,
            failed: outcome.failures.len(),
        });

        let fname = track_filename(Some(order), &final_title, &entry.key, format);
        match convert_to_target(
            ffmpeg_bin,
            &source_path,
            target_dir,
            &fname,
            format,
            None,
            track_tmp.path(),
            cancel,
        ) {
            Ok(path) => {
                consecutive_failures = 0;
                outcome.added += 1;
                emit(DownloadEvent::TrackReady {
                    path,
                    title: final_title,
                });
            }
            Err(RunError::Cancelled) => {
                outcome.cancelled = true;
                break;
            }
            Err(err) => {
                consecutive_failures += 1;
                outcome.failures.push(FailedTrack {
                    title: final_title,
                    reason: err.into_anyhow(l).to_string(),
                });
                if consecutive_failures >= MAX_CONSECUTIVE_FAILURES {
                    outcome.stopped_early_reason = Some(
                        l.pick(
                            "Stopped after 5 consecutive failures. Completed tracks were kept; run again to resume.",
                            "Detenido tras 5 fallos seguidos. Las pistas completadas se conservan; ejecuta de nuevo para reanudar.",
                            "Interrompido após 5 falhas seguidas. As faixas concluídas foram mantidas; execute novamente para retomar.",
                        )
                        .to_owned(),
                    );
                    break;
                }
            }
        }
    }
}

/// Convenience helper for single-track fetch (used by tests and simple single-URL callers).
#[allow(dead_code)]
pub fn fetch(
    raw: &str,
    format: Format,
    dest: &Path,
    cancel: &AtomicBool,
    l: Language,
) -> Result<(PathBuf, String)> {
    let url = source_url(raw, l)?;
    ensure!(!cancel.load(Ordering::Relaxed), "cancel");
    let cache = ToolCache::new();
    let inspection = Inspection {
        raw_url: url.as_str().to_owned(),
        plan: SourcePlan::Single {
            entry: TrackEntry {
                key: compute_entry_key(None, url.as_str()),
                title: "Track".to_owned(),
                has_known_title: false,
                url: url.as_str().to_owned(),
                duration_secs: None,
            },
            chapters: Vec::new(),
        },
    };
    let req = DownloadRequest {
        inspection,
        mode: DownloadMode::SingleWhole,
        limit: 1,
        format,
        dest: dest.to_path_buf(),
    };
    let mut track = None;
    let mut final_outcome = None;
    execute(&req, &cache, cancel, l, |ev| match ev {
        DownloadEvent::TrackReady { path, title } => track = Some((path, title)),
        DownloadEvent::Finished(out) => final_outcome = Some(out),
        DownloadEvent::Progress { .. } => {}
    });
    if let Some(res) = track {
        return Ok(res);
    }
    let out = final_outcome.context("download failed")?;
    if out.cancelled {
        bail!("cancel");
    }
    if let Some(err) = out.fatal_error {
        bail!("{err}");
    }
    bail!("download failed")
}

#[must_use]
pub fn format_duration(secs: f64) -> String {
    let total = secs.max(0.0).round() as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_web_links() {
        for bad in [
            "file:///etc/passwd",
            "--help",
            "ftp://host",
            "https://a:b@host",
            "",
        ] {
            assert!(source_url(bad, Language::Es).is_err());
        }
        assert!(source_url(" https://youtu.be/track?t=2 ", Language::Es).is_ok());
        assert_eq!(sanitize_segment("../a:b?", 48, "Track"), ".._a_b_");
        assert_eq!(sanitize_segment("CON", 48, "Track"), "_CON");
        assert_eq!(sanitize_segment("Track... ", 48, "Track"), "Track");
    }

    #[test]
    fn analyzes_youtube_playlists_and_mixes() {
        let mix = source_url(
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ&list=RDdQw4w9WgXcQ&start_radio=1",
            Language::En,
        )
        .unwrap();
        let a = analyze_url(&mix);
        assert!(a.is_youtube);
        assert!(a.is_dynamic_mix);
        assert!(!a.is_private_youtube_list);
        assert_eq!(a.list_id.as_deref(), Some("RDdQw4w9WgXcQ"));
        assert_eq!(
            a.single_video_url.as_deref(),
            Some("https://www.youtube.com/watch?v=dQw4w9WgXcQ")
        );

        let yt_music_curated = source_url(
            "https://music.youtube.com/playlist?list=RDCLAK5uy_k123456",
            Language::En,
        )
        .unwrap();
        let b = analyze_url(&yt_music_curated);
        assert!(b.is_youtube);
        assert!(!b.is_dynamic_mix);
        assert_eq!(b.single_video_url, None);

        let normal_pl = source_url(
            "https://www.youtube.com/watch?v=abc12345678&list=PL999&index=12",
            Language::En,
        )
        .unwrap();
        let c = analyze_url(&normal_pl);
        assert!(!c.is_dynamic_mix);
        assert_eq!(c.list_id.as_deref(), Some("PL999"));
        assert_eq!(
            c.single_video_url.as_deref(),
            Some("https://www.youtube.com/watch?v=abc12345678")
        );

        let my_mix =
            source_url("https://www.youtube.com/playlist?list=RDMM", Language::En).unwrap();
        let d = analyze_url(&my_mix);
        assert!(d.is_dynamic_mix);
        assert!(d.is_private_youtube_list);
    }

    #[test]
    fn parses_playlist_filters_unavailable_dedups_and_blocks_bad_schemes() {
        let json = r#"{
            "_type": "playlist",
            "id": "PL12345",
            "title": "  90s Radio: Late Night  ",
            "entries": [
                {"id": "vidA1234567", "title": "First Song", "url": "vidA1234567", "ie_key": "Youtube", "duration": 210.0},
                null,
                {"id": "vidPrivate", "title": "[Private video]", "url": "vidPrivate", "ie_key": "Youtube"},
                {"id": "vidDeleted", "title": "[Deleted video]", "url": "vidDeleted", "ie_key": "Youtube"},
                {"id": "vidLive", "title": "24/7 Lofi", "url": "vidLive", "ie_key": "Youtube", "live_status": "is_live"},
                {"id": "vidA1234567", "title": "First Song Duplicate", "url": "vidA1234567", "ie_key": "Youtube"},
                {"id": "badFile", "title": "Evil", "url": "file:///etc/passwd"},
                {"id": "vidB7654321", "title": "Second\tSong\nClean", "webpage_url": "https://www.youtube.com/watch?v=vidB7654321", "duration": 185.5}
            ]
        }"#;
        let url = source_url(
            "https://www.youtube.com/playlist?list=PL12345",
            Language::En,
        )
        .unwrap();
        let analysis = analyze_url(&url);
        let ins =
            parse_inspection_json(json, &url, &analysis, MAX_ALBUM_TRACKS, Language::En).unwrap();
        match ins.plan {
            SourcePlan::Collection {
                title,
                id,
                is_dynamic_mix,
                truncated_at_cap,
                entries,
                unavailable_count,
                ..
            } => {
                assert_eq!(title, "90s Radio: Late Night");
                assert_eq!(id.as_deref(), Some("PL12345"));
                assert!(!is_dynamic_mix);
                assert!(!truncated_at_cap);
                assert_eq!(entries.len(), 2);
                assert_eq!(unavailable_count, 5); // null + private + deleted + live + bad scheme
                assert_eq!(entries[0].key, "vidA1234567");
                assert_eq!(
                    entries[0].url,
                    "https://www.youtube.com/watch?v=vidA1234567"
                );
                assert_eq!(entries[1].title, "Second Song Clean");
            }
            _ => panic!("expected collection"),
        }
    }

    #[test]
    fn parses_single_video_chapters_and_auto_selects_split_for_long_mixes() {
        let json = r#"{
            "_type": "video",
            "id": "mix998877",
            "title": "Deep House Tape",
            "webpage_url": "https://www.youtube.com/watch?v=mix998877",
            "duration": 3600.0,
            "chapters": [
                {"start_time": 0.0, "end_time": 180.0, "title": "Track One"},
                {"start_time": 180.0, "end_time": 180.2, "title": "Too short"},
                {"start_time": 180.0, "end_time": 420.5, "title": "Track Two"}
            ]
        }"#;
        let url = source_url("https://www.youtube.com/watch?v=mix998877", Language::En).unwrap();
        let analysis = analyze_url(&url);
        let ins =
            parse_inspection_json(json, &url, &analysis, MAX_ALBUM_TRACKS, Language::En).unwrap();
        assert_eq!(ins.default_mode(), DownloadMode::SplitChapters);
        assert_eq!(ins.total_items_for_mode(DownloadMode::SplitChapters), 2);
        assert_eq!(ins.total_items_for_mode(DownloadMode::SingleWhole), 1);

        // Short music video with 2 chapters should default to Whole track.
        let short_json = json.replace("3600.0", "210.0");
        let short_ins =
            parse_inspection_json(&short_json, &url, &analysis, MAX_ALBUM_TRACKS, Language::En)
                .unwrap();
        assert_eq!(short_ins.default_mode(), DownloadMode::SingleWhole);
    }

    #[test]
    fn dedup_index_matches_bracketed_keys_even_with_brackets_in_title() {
        let dir = tempfile::tempdir().unwrap();
        let f1 = dir
            .path()
            .join("001 - Song [Official Audio] [dQw4w9WgXcQ].flac");
        let f2 = dir.path().join("002 - Empty [empty123].flac");
        let f3 = dir.path().join("003 - Other Format [dQw4w9WgXcQ].mp3");
        fs::write(&f1, b"audio-bytes").unwrap();
        fs::write(&f2, b"").unwrap();
        fs::write(&f3, b"mp3-bytes").unwrap();

        let flac_map = index_existing_tracks(dir.path(), Format::Flac);
        assert_eq!(flac_map.len(), 1);
        assert_eq!(flac_map.get("dQw4w9WgXcQ"), Some(&f1));

        let mp3_map = index_existing_tracks(dir.path(), Format::Mp3);
        assert_eq!(mp3_map.len(), 1);
        assert_eq!(mp3_map.get("dQw4w9WgXcQ"), Some(&f3));
    }

    #[test]
    fn dynamic_mix_defaults_to_safe_cap() {
        let entries: Vec<TrackEntry> = (1..=120)
            .map(|i| TrackEntry {
                key: format!("vid{i:03}"),
                title: format!("Song {i}"),
                has_known_title: true,
                url: format!("https://www.youtube.com/watch?v=vid{i:03}"),
                duration_secs: Some(180.0),
            })
            .collect();
        let ins = Inspection {
            raw_url: "https://www.youtube.com/watch?v=vid001&list=RDvid001".to_owned(),
            plan: SourcePlan::Collection {
                title: "Mix - Test".to_owned(),
                id: Some("RDvid001".to_owned()),
                is_dynamic_mix: true,
                truncated_at_cap: false,
                entries,
                unavailable_count: 0,
                single_video_url: Some("https://www.youtube.com/watch?v=vid001".to_owned()),
            },
        };
        assert_eq!(
            ins.default_limit(DownloadMode::Collection, 999),
            DYNAMIC_MIX_DEFAULT_LIMIT
        );
        assert_eq!(ins.default_limit(DownloadMode::Collection, 20), 20);
    }

    #[test]
    fn detects_rate_limit_messages() {
        assert!(is_rate_limit_error(
            "ERROR: unable to download video data: HTTP Error 429: Too Many Requests"
        ));
        assert!(is_rate_limit_error(
            "ERROR: [youtube] xyz: Sign in to confirm you're not a bot."
        ));
        assert!(!is_rate_limit_error(
            "ERROR: [youtube] xyz: Video unavailable"
        ));
    }

    #[test]
    fn cancelled_before_start_leaves_no_files() {
        let dir = tempfile::tempdir().unwrap();
        let result = fetch(
            "https://example.invalid/",
            Format::Flac,
            dir.path(),
            &AtomicBool::new(true),
            Language::Es,
        );
        assert!(result.is_err());
        assert_eq!(dir.path().read_dir().unwrap().count(), 0);
    }

    #[test]
    fn extracts_title_from_reused_filenames() {
        assert_eq!(
            extract_title_from_filename(Path::new("/tmp/RM - Midnight Song [dQw4w9WgXcQ].flac")),
            Some("Midnight Song".to_owned())
        );
        assert_eq!(
            extract_title_from_filename(Path::new("/tmp/012 - Track [Live] [vid123].ogg")),
            Some("Track [Live]".to_owned())
        );
    }

    #[test]
    fn unique_dest_preserves_key_suffix_for_dedup() {
        let dir = tempfile::tempdir().unwrap();
        let name = "001 - Song [abc123].flac";
        fs::write(dir.path().join(name), b"first").unwrap();
        let next = unique_dest_path(dir.path(), name);
        let next_name = next.file_name().unwrap().to_str().unwrap();
        assert_eq!(next_name, "001 - Song (2) [abc123].flac");
        assert_eq!(
            extract_key_from_filename(next_name, Format::Flac).as_deref(),
            Some("abc123")
        );
    }

    #[test]
    fn rejects_channel_root_with_only_nested_playlists() {
        let json = r#"{
            "_type": "playlist",
            "id": "UC123",
            "title": "Some Channel",
            "entries": [
                {"_type": "playlist", "id": "UU123", "title": "Videos", "url": "https://www.youtube.com/@foo/videos"}
            ]
        }"#;
        let url = source_url("https://www.youtube.com/@foo", Language::En).unwrap();
        let analysis = analyze_url(&url);
        let err = parse_inspection_json(json, &url, &analysis, MAX_ALBUM_TRACKS, Language::En)
            .unwrap_err();
        assert!(err.to_string().contains("/videos"));
    }

    fn loopback_test_cache() -> Option<ToolCache> {
        #[cfg(windows)]
        {
            Some(ToolCache::new())
        }
        #[cfg(not(windows))]
        {
            let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../target/native/linux");
            let yt = root.join("yt-dlp");
            let deno = root.join("deno");
            let ff = root.join("ffmpeg");
            if yt.is_file() && deno.is_file() && ff.is_file() {
                Some(ToolCache::with_paths(yt, deno, ff))
            } else {
                None
            }
        }
    }

    struct LoopbackServer {
        port: u16,
        stop: std::sync::Arc<AtomicBool>,
        requests: std::sync::Arc<std::sync::atomic::AtomicUsize>,
        handle: Option<std::thread::JoinHandle<()>>,
    }

    impl Drop for LoopbackServer {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::Relaxed);
            if let Some(h) = self.handle.take() {
                let _ = h.join();
            }
        }
    }

    fn make_ogg_fixture(ff: &Path, dir: &Path, name: &str, secs: u32) -> Vec<u8> {
        let out = dir.join(name);
        let status = Command::new(ff)
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                &format!("sine=frequency=440:duration={secs}"),
                "-c:a",
                "libvorbis",
            ])
            .arg(&out)
            .status()
            .unwrap();
        assert!(status.success(), "ffmpeg failed generating audio fixture");
        fs::read(&out).unwrap()
    }

    #[test]
    fn loopback_playlist_105_tracks_resume_partial_failure_and_chapter_split() {
        let Some(cache) = loopback_test_cache() else {
            return;
        };
        let tools = cache.resolve(true).unwrap();
        let ff = tools.ffmpeg.as_deref().unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let short_ogg = make_ogg_fixture(ff, tmp.path(), "short.ogg", 1);
        let mix_ogg = make_ogg_fixture(ff, tmp.path(), "mix.ogg", 6);

        // Build a 105-track RSS playlist (track #2 intentionally returns 404 to test resilience)
        // plus a 6-second mix endpoint for chapter splitting.
        let mut routes: HashMap<String, (u16, &'static str, Vec<u8>)> = HashMap::new();
        routes.insert("/short.ogg".to_owned(), (200, "audio/ogg", short_ogg));
        routes.insert("/mix.ogg".to_owned(), (200, "audio/ogg", mix_ogg));

        let srv = {
            use std::io::{Read, Write};
            use std::net::TcpListener;
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            listener.set_nonblocking(true).unwrap();
            let port = listener.local_addr().unwrap().port();

            let mut rss = String::from(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?><rss version=\"2.0\"><channel><title>Mega 105 Radio</title>",
            );
            for i in 1..=105usize {
                let target = if i == 2 {
                    format!("http://127.0.0.1:{port}/missing.ogg")
                } else {
                    format!("http://127.0.0.1:{port}/short.ogg?t={i}")
                };
                rss.push_str(&format!(
                    "<item><title>Track Number {i:03}</title><guid>track_{i:03}</guid><enclosure url=\"{target}\" type=\"audio/ogg\"/></item>"
                ));
            }
            rss.push_str("</channel></rss>");
            routes.insert(
                "/feed.xml".to_owned(),
                (200, "application/rss+xml", rss.into_bytes()),
            );

            let stop = std::sync::Arc::new(AtomicBool::new(false));
            let requests = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
            let stop_bg = stop.clone();
            let req_bg = requests.clone();
            let handle = std::thread::spawn(move || {
                while !stop_bg.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((mut stream, _)) => {
                            let _ = stream.set_nonblocking(false);
                            let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                            let mut buf = [0u8; 4096];
                            let n = stream.read(&mut buf).unwrap_or(0);
                            if n == 0 {
                                continue;
                            }
                            let req_line = String::from_utf8_lossy(&buf[..n]);
                            let raw_path = req_line
                                .lines()
                                .next()
                                .and_then(|l| l.split_whitespace().nth(1))
                                .unwrap_or("/");
                            let base_path = raw_path.split('?').next().unwrap_or(raw_path);
                            req_bg.fetch_add(1, Ordering::Relaxed);
                            let (status, ctype, body) = routes
                                .get(base_path)
                                .map(|(s, ct, b)| (*s, *ct, b.as_slice()))
                                .unwrap_or((404, "text/plain", b"not found"));
                            let reason = if status == 200 { "OK" } else { "Not Found" };
                            let head = format!(
                                "HTTP/1.1 {status} {reason}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                body.len()
                            );
                            let _ = stream.write_all(head.as_bytes());
                            let _ = stream.write_all(body);
                            let _ = stream.flush();
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                            std::thread::sleep(Duration::from_millis(10));
                        }
                        Err(_) => break,
                    }
                }
            });
            LoopbackServer {
                port,
                stop,
                requests,
                handle: Some(handle),
            }
        };

        // 1) Inspect 105-track playlist
        let feed_url = format!("http://127.0.0.1:{}/feed.xml", srv.port);
        let cancel = AtomicBool::new(false);
        let inspection = inspect(&feed_url, &cache, &cancel, Language::En).unwrap();
        match &inspection.plan {
            SourcePlan::Collection { title, entries, .. } => {
                assert_eq!(title, "Mega 105 Radio");
                assert_eq!(entries.len(), 105);
                assert_eq!(entries[0].title, "Track Number 001");
                assert_eq!(entries[104].title, "Track Number 105");
            }
            _ => panic!("expected 105-track collection"),
        }

        // 2) Download first 3 tracks: #1 succeeds, #2 fails (404), #3 succeeds (resilience!)
        let dest = tmp.path().join("Downloads");
        let req = DownloadRequest {
            inspection: inspection.clone(),
            mode: DownloadMode::Collection,
            limit: 3,
            format: Format::Ogg,
            dest: dest.clone(),
        };
        let mut ready = Vec::new();
        let mut outcome = None;
        execute(&req, &cache, &cancel, Language::En, |ev| match ev {
            DownloadEvent::TrackReady { path, title } => ready.push((path, title)),
            DownloadEvent::Finished(o) => outcome = Some(o),
            DownloadEvent::Progress { .. } => {}
        });
        let out1 = outcome.unwrap();
        assert_eq!(out1.added, 2);
        assert_eq!(out1.reused, 0);
        assert_eq!(out1.failures.len(), 1);
        assert_eq!(out1.failures[0].title, "Track Number 002");
        assert!(out1.target_dir.starts_with(&dest) && out1.target_dir != dest);
        assert_eq!(ready.len(), 2);
        assert!(ready[0].0.is_file() && ready[1].0.is_file());

        // 3) Check cached count and resume with limit=4 (reuses #1 and #3, skips failing #2, downloads #4!)
        assert_eq!(
            count_cached_tracks(&inspection, DownloadMode::Collection, 4, Format::Ogg, &dest),
            2
        );
        let req2 = DownloadRequest {
            inspection: inspection.clone(),
            mode: DownloadMode::Collection,
            limit: 4,
            format: Format::Ogg,
            dest: dest.clone(),
        };
        let mut outcome2 = None;
        execute(&req2, &cache, &cancel, Language::En, |ev| {
            if let DownloadEvent::Finished(o) = ev {
                outcome2 = Some(o);
            }
        });
        let out2 = outcome2.unwrap();
        assert_eq!(out2.added, 3); // #1 reused + #3 reused + #4 new
        assert_eq!(out2.reused, 2);
        assert_eq!(out2.failures.len(), 1);

        // 4) Cancel mid-batch after track #1 on a fresh dest keeps track #1
        let dest_cancel = tmp.path().join("DownloadsCancel");
        let cancel_mid = AtomicBool::new(false);
        let req_cancel = DownloadRequest {
            inspection,
            mode: DownloadMode::Collection,
            limit: 4,
            format: Format::Ogg,
            dest: dest_cancel,
        };
        let mut outcome_cancel = None;
        execute(
            &req_cancel,
            &cache,
            &cancel_mid,
            Language::En,
            |ev| match ev {
                DownloadEvent::TrackReady { .. } => cancel_mid.store(true, Ordering::Relaxed),
                DownloadEvent::Finished(o) => outcome_cancel = Some(o),
                DownloadEvent::Progress { .. } => {}
            },
        );
        let out_c = outcome_cancel.unwrap();
        assert!(out_c.cancelled);
        assert_eq!(out_c.added, 1);

        // 5) Chaptered Mix splitting + zero-network resume
        let mix_url = format!("http://127.0.0.1:{}/mix.ogg", srv.port);
        let mix_inspection = Inspection {
            raw_url: mix_url.clone(),
            plan: SourcePlan::Single {
                entry: TrackEntry {
                    key: "mixtape99".to_owned(),
                    title: "Late Night Tape".to_owned(),
                    has_known_title: true,
                    url: mix_url,
                    duration_secs: Some(6.0),
                },
                chapters: vec![
                    Chapter {
                        index: 1,
                        title: "Intro".to_owned(),
                        start_secs: 0.0,
                        end_secs: 2.0,
                    },
                    Chapter {
                        index: 2,
                        title: "Cruising".to_owned(),
                        start_secs: 2.0,
                        end_secs: 4.0,
                    },
                    Chapter {
                        index: 3,
                        title: "Outro".to_owned(),
                        start_secs: 4.0,
                        end_secs: 6.0,
                    },
                ],
            },
        };
        let req_mix = DownloadRequest {
            inspection: mix_inspection.clone(),
            mode: DownloadMode::SplitChapters,
            limit: 3,
            format: Format::Ogg,
            dest: dest.clone(),
        };
        let mut split_files = Vec::new();
        let mut mix_out = None;
        execute(&req_mix, &cache, &cancel, Language::En, |ev| match ev {
            DownloadEvent::TrackReady { path, title } => split_files.push((path, title)),
            DownloadEvent::Finished(o) => mix_out = Some(o),
            DownloadEvent::Progress { .. } => {}
        });
        let mix_out = mix_out.unwrap();
        assert_eq!(mix_out.added, 3);
        assert_eq!(mix_out.reused, 0);
        assert!(mix_out.failures.is_empty());
        assert_eq!(split_files.len(), 3);
        assert!(split_files.iter().all(|(p, _)| p.is_file()));

        // Second run must reuse all 3 chapters without hitting the HTTP server!
        let reqs_before = srv.requests.load(Ordering::Relaxed);
        let mut mix_out2 = None;
        execute(&req_mix, &cache, &cancel, Language::En, |ev| {
            if let DownloadEvent::Finished(o) = ev {
                mix_out2 = Some(o);
            }
        });
        let mix_out2 = mix_out2.unwrap();
        assert_eq!(mix_out2.added, 3);
        assert_eq!(mix_out2.reused, 3);
        assert_eq!(srv.requests.load(Ordering::Relaxed), reqs_before);
    }

    #[test]
    #[ignore = "requires yt-dlp, FFmpeg and STUDIO_TEST_URL"]
    fn import_all_formats() {
        let dir = tempfile::tempdir().unwrap();
        let url = std::env::var("STUDIO_TEST_URL").unwrap();
        for format in Format::ALL {
            let (path, title) = fetch(
                &url,
                format,
                dir.path(),
                &AtomicBool::new(false),
                Language::Es,
            )
            .unwrap();
            assert!(path.is_file() && !title.is_empty());
            assert_eq!(path.extension().unwrap(), format.ext());
        }
    }
}
