use crate::settings::Language;
use anyhow::{Context, Result, ensure};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::{BufReader, BufWriter, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    process::Command,
};

pub const LAYERS_PER_TRACK: usize = 6;
pub const MIN_PZ_VERSION: &str = "42.23";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Visibility {
    #[default]
    Private,
    Public,
}
impl Visibility {
    pub fn name(self) -> &'static str {
        match self {
            Self::Private => "private",
            Self::Public => "public",
        }
    }
    fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "private" => Some(Self::Private),
            "public" => Some(Self::Public),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ExportOptions {
    pub update_existing: bool,
    pub keep_workshop_text: bool,
}

#[derive(Clone, Debug)]
pub struct WorkshopSummary {
    pub workshop_id: Option<String>,
    pub visibility: Option<Visibility>,
    pub raw_visibility: Option<String>,
    pub tags: Option<String>,
    pub track_count: usize,
}

#[derive(Clone, Debug)]
pub enum PackKind {
    Workshop {
        workshop_id: Option<String>,
        visibility: Option<Visibility>,
        raw_visibility: Option<String>,
        tags: Option<String>,
    },
    Standalone,
}

#[derive(Clone, Debug)]
pub struct ExistingPack {
    pub root: PathBuf,
    pub mod_dir: PathBuf,
    pub mod_id: String,
    pub title: String,
    pub kind: PackKind,
    pub track_keys: Vec<String>,
    pub legacy_10_layer: bool,
    pub missing_bass: Vec<String>,
    pub missing_bass_scripts: Vec<String>,
    pub scripts_need_reverb: usize,
    pub audio_file_count: usize,
    pub has_audio_bytes: bool,
    pub version_min: Option<String>,
    pub version_max: Option<String>,
    pub version_needs_update: bool,
    pub missing_require: bool,
    pub compact_detected: bool,
    pub missing_clean_count: usize,
}

impl ExistingPack {
    pub fn needs_any_update(&self, target_visibility: Option<Visibility>) -> bool {
        let vis_change = match (&self.kind, target_visibility) {
            (PackKind::Workshop { visibility, .. }, Some(t)) => *visibility != Some(t),
            _ => false,
        };
        !self.missing_bass.is_empty()
            || !self.missing_bass_scripts.is_empty()
            || self.scripts_need_reverb > 0
            || !self.has_audio_bytes
            || self.version_needs_update
            || self.missing_require
            || vis_change
    }
}

#[derive(Clone, Debug)]
pub struct UpgradeReport {
    pub path: PathBuf,
    pub bass_rendered: usize,
    pub reverb_updated: usize,
    pub audio_entries: usize,
    pub version_updated: bool,
}
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Album {
    pub title: String,
    pub id: String,
    pub es: String,
    pub en: String,
    pub cover: PathBuf,
    pub output: PathBuf,
    pub tracks: Vec<(PathBuf, String)>,
    pub compact: bool,
    #[serde(default)]
    pub visibility: Visibility,
}

fn command(ff: &Path) -> Command {
    let mut cmd = Command::new(ff);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    cmd.args(["-hide_banner", "-nostdin", "-y"]);
    cmd
}
fn run(l: Language, cmd: &mut Command) -> Result<String> {
    let out = cmd.output().context(l.pick(
        "Could not start FFmpeg",
        "No se pudo iniciar FFmpeg",
        "Não foi possível iniciar o FFmpeg",
    ))?;
    let text = String::from_utf8_lossy(&out.stderr);
    ensure!(
        out.status.success(),
        "{}",
        text.lines().rev().take(3).collect::<Vec<_>>().join(" ")
    );
    Ok(text.into_owned())
}
fn encode(
    l: Language,
    ff: &Path,
    src: &Path,
    out: &Path,
    profile: (u64, u8, &str),
    frames: u64,
) -> Result<u64> {
    let (hz, ch, quality) = profile;
    run(
        l,
        command(ff)
            .args([
                "-v", "error", "-f", "f32le", "-ar", "48000", "-ac", "2", "-i",
            ])
            .arg(src)
            .arg("-ar")
            .arg(hz.to_string())
            .arg("-ac")
            .arg(ch.to_string())
            .args(["-c:a", "libvorbis", "-q:a", quality])
            .arg(out),
    )?;
    let bytes = fs::read(out)?;
    let head = bytes
        .windows(6)
        .position(|s| s == b"vorbis")
        .context(l.pick("Invalid Vorbis", "Vorbis inválido", "Vorbis inválido"))?;
    let end = bytes
        .windows(4)
        .rposition(|s| s == b"OggS")
        .context(l.pick("Invalid OGG", "OGG inválido", "OGG inválido"))?;
    ensure!(
        bytes.len() >= end + 14 && bytes.len() >= head + 15 && bytes[end + 5] & 4 != 0,
        l.pick("Incomplete OGG", "OGG incompleto", "OGG incompleto")
    );
    let length = u64::from_le_bytes(bytes[end + 6..end + 14].try_into()?);
    ensure!(
        bytes[head + 10] == ch
            && u32::from_le_bytes(bytes[head + 11..head + 15].try_into()?) as u64 == hz
            && (length * 48000).abs_diff(frames * hz) <= 96000,
        l.pick(
            "Wrong duration or sample rate",
            "Duración o frecuencia incorrecta",
            "Duração ou frequência incorreta"
        )
    );
    Ok(length.saturating_mul(u64::from(ch)).saturating_mul(2))
}
fn layer(mode: &str, rate: u64, compact: bool) -> (u64, u8, &'static str) {
    match mode {
        "Radio" | "Far" => (16000, 1, if compact { "2" } else { "5" }),
        "Tape" => {
            if compact {
                (24000, 2, "2")
            } else {
                (48000, 2, "5")
            }
        }
        "Stereo" | "Bass" => {
            if compact {
                (32000, 2, "3")
            } else {
                (48000, 2, "5")
            }
        }
        _ => {
            if compact {
                (rate.min(48000), 2, "3")
            } else {
                (48000, 2, "5")
            }
        }
    }
}

fn reverb_props(layer_name: &str) -> (&'static str, u32) {
    match layer_name {
        "Clean" => ("0.55", 24),
        "Bass" => ("0.72", 32),
        "Far" => ("0.88", 45),
        _ => ("0.68", 28),
    }
}

fn reverb_props_for_sound(sound_name: &str) -> (&'static str, u32) {
    if sound_name.ends_with("_Clean") || sound_name.ends_with("Cabin") {
        ("0.55", 24)
    } else if sound_name.ends_with("_Bass") {
        ("0.72", 32)
    } else if sound_name.ends_with("Far") {
        ("0.88", 45)
    } else {
        ("0.68", 28)
    }
}

fn parse_pz_version(raw: &str) -> Option<Vec<u32>> {
    let mut parts: Vec<u32> = raw
        .trim()
        .split('.')
        .map(|s| s.parse::<u32>().ok())
        .collect::<Option<Vec<_>>>()?;
    if parts.is_empty() {
        return None;
    }
    while parts.len() > 1 && parts.last() == Some(&0) {
        parts.pop();
    }
    Some(parts)
}

fn version_is_below_min(raw: &str, min: &str) -> bool {
    match (parse_pz_version(raw), parse_pz_version(min)) {
        (Some(cur), Some(req)) => cur < req,
        _ => true,
    }
}

fn split_kv(line: &str) -> Option<(&str, &str)> {
    let (k, v) = line.split_once('=')?;
    Some((k.trim(), v.trim()))
}

fn read_workshop_kv(
    text: &str,
) -> (
    Option<String>,
    Option<Visibility>,
    Option<String>,
    Option<String>,
    usize,
) {
    let mut id = None;
    let mut vis = None;
    let mut raw_vis = None;
    let mut tags = None;
    let mut desc_lines = 0usize;
    for line in text.lines() {
        let line = line.trim_end_matches('\r');
        if let Some((k, v)) = split_kv(line) {
            match k {
                "id" if !v.is_empty() => id = Some(v.to_owned()),
                "visibility" if !v.is_empty() => {
                    raw_vis = Some(v.to_owned());
                    vis = Visibility::parse(v);
                }
                "tags" => tags = Some(v.to_owned()),
                "description" => desc_lines += 1,
                _ => {}
            }
        }
    }
    (id, vis, raw_vis, tags, desc_lines)
}

fn rewrite_workshop_txt(
    existing: &str,
    new_title: Option<&str>,
    new_visibility: Option<Visibility>,
) -> String {
    let mut out = Vec::new();
    let mut saw_title = false;
    let mut saw_visibility = false;
    for line in existing.lines() {
        let line = line.trim_end_matches('\r');
        if let Some((k, _)) = split_kv(line) {
            match k {
                "title" => {
                    saw_title = true;
                    if let Some(t) = new_title {
                        out.push(format!("title={t}"));
                    } else {
                        out.push(line.to_owned());
                    }
                    continue;
                }
                "visibility" => {
                    saw_visibility = true;
                    if let Some(v) = new_visibility {
                        out.push(format!("visibility={}", v.name()));
                    } else {
                        out.push(line.to_owned());
                    }
                    continue;
                }
                _ => {}
            }
        }
        out.push(line.to_owned());
    }
    if !saw_title && let Some(t) = new_title {
        out.push(format!("title={t}"));
    }
    if !saw_visibility && let Some(v) = new_visibility {
        out.push(format!("visibility={}", v.name()));
    }
    out.join("\n") + "\n"
}

fn format_workshop_txt(
    title: &str,
    en: &str,
    track_count: usize,
    mod_name: &str,
    visibility: Visibility,
    tags: Option<&str>,
    workshop_id: Option<&str>,
) -> String {
    let mut out = format!(
        "version=1\ntitle=Radio Magic - {title}\ndescription={en}\ndescription=Requires Radio Magic (3858039415) for Build {MIN_PZ_VERSION}+. Enable the base mod first. Analog Acoustics is optional.\ndescription=Adds {track_count} collectible CDs to 99.4 FM. Use the same pack on every client and server.\ndescription=Mod ID - {mod_name}\ntags={}\nvisibility={}\n",
        tags.unwrap_or(""),
        visibility.name()
    );
    if let Some(id) = workshop_id
        && !id.is_empty()
    {
        out.push_str(&format!("id={id}\n"));
    }
    out
}

struct ModInfoState {
    id: Option<String>,
    name: Option<String>,
    version_min: Option<String>,
    version_max: Option<String>,
    missing_require: bool,
    version_needs_update: bool,
    updated_text: String,
}

fn inspect_and_normalize_mod_info(text: &str) -> ModInfoState {
    let mut id = None;
    let mut name = None;
    let mut version_min = None;
    let mut version_max = None;
    let mut saw_require = false;
    let mut has_rm_require = false;
    let mut saw_min = false;
    let mut version_needs_update = false;
    let mut out = Vec::new();

    for line in text.lines() {
        let line = line.trim_end_matches('\r');
        if let Some((k, v)) = split_kv(line) {
            match k {
                "id" if !v.is_empty() => {
                    id = Some(v.to_owned());
                    out.push(line.to_owned());
                }
                "name" if !v.is_empty() => {
                    name = Some(v.to_owned());
                    out.push(line.to_owned());
                }
                "require" => {
                    saw_require = true;
                    let has = v.split(',').any(|item| {
                        item.trim()
                            .trim_start_matches('\\')
                            .eq_ignore_ascii_case("RadioMagic")
                    });
                    if has {
                        has_rm_require = true;
                        out.push(line.to_owned());
                    } else if v.is_empty() {
                        out.push("require=RadioMagic".to_owned());
                    } else {
                        out.push(format!("require=RadioMagic,{v}"));
                    }
                }
                "versionMin" => {
                    saw_min = true;
                    version_min = Some(v.to_owned());
                    if version_is_below_min(v, MIN_PZ_VERSION) {
                        version_needs_update = true;
                        out.push(format!("versionMin={MIN_PZ_VERSION}"));
                    } else {
                        out.push(line.to_owned());
                    }
                }
                "versionMax" => {
                    version_max = Some(v.to_owned());
                    version_needs_update = true;
                }
                _ => out.push(line.to_owned()),
            }
        } else {
            out.push(line.to_owned());
        }
    }

    if !saw_min {
        version_needs_update = true;
        out.push(format!("versionMin={MIN_PZ_VERSION}"));
    }
    let missing_require = !saw_require || !has_rm_require;
    if !saw_require {
        out.push("require=RadioMagic".to_owned());
    }

    ModInfoState {
        id,
        name,
        version_min,
        version_max,
        missing_require,
        version_needs_update,
        updated_text: out.join("\n") + "\n",
    }
}

struct AudioMeta {
    ms: u64,
    bytes: u64,
    rate: u32,
}

fn inspect_audio_meta(path: &Path) -> Result<AudioMeta> {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    let mut file = File::open(path)?;
    let len = file.metadata()?.len();
    if ext == "wav" {
        let head_len = len.min(65536) as usize;
        let mut head = vec![0u8; head_len];
        file.read_exact(&mut head)?;
        ensure!(
            head.len() >= 44 && &head[0..4] == b"RIFF" && &head[8..12] == b"WAVE",
            "Invalid WAV: {}",
            path.display()
        );
        let mut pos = 12usize;
        let mut byte_rate = 0u32;
        let mut rate = 0u32;
        let mut data_bytes = None;
        while pos + 8 <= head.len() {
            let chunk_id = &head[pos..pos + 4];
            let chunk_size = u32::from_le_bytes(head[pos + 4..pos + 8].try_into()?);
            if chunk_id == b"fmt " && pos + 24 <= head.len() {
                let format_tag = u16::from_le_bytes(head[pos + 8..pos + 10].try_into()?);
                ensure!(format_tag == 1, "Non-PCM WAV: {}", path.display());
                rate = u32::from_le_bytes(head[pos + 12..pos + 16].try_into()?);
                byte_rate = u32::from_le_bytes(head[pos + 16..pos + 20].try_into()?);
            } else if chunk_id == b"data" {
                data_bytes = Some(u64::from(chunk_size));
                break;
            }
            let step = (chunk_size as usize).saturating_add(chunk_size as usize & 1);
            pos = pos.saturating_add(8).saturating_add(step);
        }
        let bytes = data_bytes.context("WAV missing data chunk")?;
        ensure!(
            byte_rate > 0 && rate > 0 && bytes > 0,
            "Invalid WAV metadata"
        );
        let ms = (bytes * 1000 + u64::from(byte_rate) / 2) / u64::from(byte_rate);
        return Ok(AudioMeta { ms, bytes, rate });
    }

    let head_len = len.min(65536) as usize;
    let mut head = vec![0u8; head_len];
    file.read_exact(&mut head)?;
    ensure!(
        head.len() >= 27 && &head[0..4] == b"OggS",
        "Invalid OGG: {}",
        path.display()
    );
    let vorbis = head
        .windows(6)
        .position(|s| s == b"vorbis")
        .context("Invalid Vorbis header")?;
    ensure!(head.len() >= vorbis + 15, "Truncated Vorbis header");
    let channels = head[vorbis + 10];
    let rate = u32::from_le_bytes(head[vorbis + 11..vorbis + 15].try_into()?);
    ensure!(channels > 0 && rate > 0, "Invalid Vorbis channels/rate");

    let tail_len = len.min(65536) as usize;
    let mut tail = vec![0u8; tail_len];
    file.seek(SeekFrom::End(-(tail_len as i64)))?;
    file.read_exact(&mut tail)?;
    let end = tail
        .windows(4)
        .rposition(|s| s == b"OggS")
        .context("Missing OGG end page")?;
    ensure!(
        tail.len() >= end + 14 && tail[end + 5] & 4 != 0,
        "Incomplete OGG"
    );
    let samples = u64::from_le_bytes(tail[end + 6..end + 14].try_into()?);
    ensure!(samples > 0, "Empty OGG");
    let ms = (samples * 1000 + u64::from(rate) / 2) / u64::from(rate);
    let bytes = samples
        .saturating_mul(u64::from(channels))
        .saturating_mul(2);
    Ok(AudioMeta { ms, bytes, rate })
}

fn format_sound_block(clip: &str, ext: &str) -> String {
    let (reverb, rmax) = reverb_props_for_sound(clip);
    format!(
        "    sound {clip}\n    {{\n        category = RadioMagic,\n        is3D = true,\n        clip\n        {{\n            file = media/sound/{clip}.{ext},\n            distanceMin = 8,\n            distanceMax = 45,\n            reverbFactor = {reverb},\n            reverbMaxRange = {rmax},\n        }}\n    }}\n"
    )
}

fn extract_sound_name(trimmed: &str) -> Option<&str> {
    let rest = trimmed.strip_prefix("sound")?;
    let first = rest.chars().next()?;
    if !first.is_whitespace() {
        return None;
    }
    let name = rest
        .trim()
        .split(|c: char| c.is_whitespace() || c == '{')
        .next()?;
    (!name.is_empty()).then_some(name)
}

fn is_prop_line(trimmed: &str, key: &str) -> Option<String> {
    let rest = trimmed.strip_prefix(key)?;
    let rest = rest.trim_start();
    let val = rest.strip_prefix('=')?;
    Some(val.trim().trim_end_matches(',').trim().to_owned())
}

fn update_sound_script(
    text: &str,
    append_bass_keys: &[String],
) -> (String, usize, BTreeSet<String>) {
    let mut lines_out: Vec<String> = Vec::new();
    let mut seen_sounds = BTreeSet::new();
    let mut brace_depth = 0i32;
    let mut pending_sound: Option<String> = None;
    let mut current_sound: Option<String> = None;
    let mut pending_clip = false;
    let mut in_clip = false;
    let mut clip_indent = String::from("            ");
    let mut existing_factor: Option<String> = None;
    let mut existing_max: Option<String> = None;
    let mut updated_clips = 0usize;
    let mut appended = false;

    for raw in text.lines() {
        let line = raw.trim_end_matches('\r');
        let trimmed = line.trim();
        let is_comment = trimmed.starts_with("//");

        if !is_comment && !in_clip {
            if brace_depth == 1
                && let Some(name) = extract_sound_name(trimmed)
            {
                seen_sounds.insert(name.to_owned());
                pending_sound = Some(name.to_owned());
            }
            if brace_depth == 2
                && current_sound.is_some()
                && (trimmed == "clip"
                    || trimmed.starts_with("clip ")
                    || trimmed.starts_with("clip{"))
                && !(trimmed.contains('{') && trimmed.contains('}'))
            {
                pending_clip = true;
            }
        }

        if in_clip && !is_comment {
            if let Some(val) = is_prop_line(trimmed, "reverbFactor") {
                existing_factor = Some(val);
                continue;
            }
            if let Some(val) = is_prop_line(trimmed, "reverbMaxRange") {
                existing_max = Some(val);
                continue;
            }
            if trimmed.starts_with('}') {
                let (factor, rmax) = reverb_props_for_sound(current_sound.as_deref().unwrap_or(""));
                let rmax_str = rmax.to_string();
                if existing_factor.as_deref() != Some(factor)
                    || existing_max.as_deref() != Some(rmax_str.as_str())
                {
                    updated_clips += 1;
                }
                lines_out.push(format!("{clip_indent}reverbFactor = {factor},"));
                lines_out.push(format!("{clip_indent}reverbMaxRange = {rmax},"));
                in_clip = false;
                existing_factor = None;
                existing_max = None;
                brace_depth -= 1;
                lines_out.push(line.to_owned());
                continue;
            }
            if trimmed.starts_with("file") || trimmed.starts_with("distanceMin") {
                let lead: String = line.chars().take_while(|c| c.is_whitespace()).collect();
                if !lead.is_empty() {
                    clip_indent = lead;
                }
            }
            lines_out.push(line.to_owned());
            continue;
        }

        let opens = if is_comment {
            0
        } else {
            line.bytes().filter(|&b| b == b'{').count() as i32
        };
        let closes = if is_comment {
            0
        } else {
            line.bytes().filter(|&b| b == b'}').count() as i32
        };

        if brace_depth == 1
            && opens == 0
            && closes == 1
            && !appended
            && !append_bass_keys.is_empty()
        {
            for key in append_bass_keys {
                let clip = format!("RM_{key}_Bass");
                if seen_sounds.insert(clip.clone()) {
                    for b_line in format_sound_block(&clip, "ogg").lines() {
                        lines_out.push(b_line.to_owned());
                    }
                }
            }
            appended = true;
        }

        if !is_comment {
            if opens > 0 && pending_sound.is_some() && brace_depth == 1 {
                current_sound = pending_sound.take();
            }
            if opens > 0 && pending_clip && brace_depth == 2 {
                in_clip = true;
                pending_clip = false;
                existing_factor = None;
                existing_max = None;
            }
            brace_depth = (brace_depth + opens - closes).max(0);
            if brace_depth < 2 {
                current_sound = None;
                pending_clip = false;
            }
            if brace_depth < 1 {
                pending_sound = None;
            }
        }
        lines_out.push(line.to_owned());
    }

    (lines_out.join("\n") + "\n", updated_clips, seen_sounds)
}

fn find_pack_mod_dir(root: &Path) -> Result<(PathBuf, bool)> {
    let workshop_mods = root.join("Contents/mods");
    if workshop_mods.is_dir() {
        let mut dirs: Vec<PathBuf> = fs::read_dir(&workshop_mods)?
            .filter_map(std::result::Result::ok)
            .map(|e| e.path())
            .filter(|p| p.is_dir() && p.join("42/mod.info").is_file())
            .collect();
        dirs.sort();
        ensure!(
            dirs.len() == 1,
            "Expected a single mod inside Contents/mods"
        );
        return Ok((dirs.remove(0), true));
    }
    ensure!(
        root.join("42/mod.info").is_file(),
        "No 42/mod.info or Contents/mods/*/42/mod.info found in {}",
        root.display()
    );
    Ok((root.to_owned(), false))
}

fn copy_or_link(src: &Path, dst: &Path) -> Result<()> {
    if fs::hard_link(src, dst).is_ok() {
        return Ok(());
    }
    fs::copy(src, dst)?;
    Ok(())
}

fn mirror_tree_except(src: &Path, dst: &Path, skip_exact: &BTreeSet<PathBuf>) -> Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let src_path = entry.path();
        if skip_exact.contains(&src_path) {
            continue;
        }
        let dst_path = dst.join(entry.file_name());
        let ty = entry.file_type()?;
        if ty.is_dir() {
            mirror_tree_except(&src_path, &dst_path, skip_exact)?;
        } else if ty.is_file() {
            copy_or_link(&src_path, &dst_path)?;
        }
    }
    Ok(())
}

fn swap_staged_dir(staging: tempfile::TempDir, dest: &Path) -> Result<()> {
    if !dest.exists() {
        let staging_path = staging.keep();
        return Ok(fs::rename(staging_path, dest)?);
    }
    let parent = dest.parent().context("Output directory has no parent")?;
    let orig_perms = fs::metadata(dest).ok().map(|m| m.permissions());
    let backup = tempfile::Builder::new()
        .prefix(".studio-old-")
        .tempdir_in(parent)?;
    let prev = backup.path().join("prev");
    let staging_path = staging.keep();
    if let Some(perms) = orig_perms {
        let _ = fs::set_permissions(&staging_path, perms);
    }
    if let Err(err) = fs::rename(dest, &prev) {
        let _ = fs::remove_dir_all(&staging_path);
        return Err(err.into());
    }
    if let Err(err) = fs::rename(&staging_path, dest) {
        let _ = fs::rename(&prev, dest);
        let _ = fs::remove_dir_all(&staging_path);
        return Err(err.into());
    }
    Ok(())
}

struct CleanScan {
    clean_files: BTreeMap<String, PathBuf>,
    missing_bass: Vec<String>,
    legacy_10: bool,
    audio_count: usize,
}

fn collect_clean_files(sound_dir: &Path) -> Result<CleanScan> {
    let mut clean_files = BTreeMap::new();
    let mut all_files = BTreeSet::new();
    let mut legacy_10 = false;
    let mut audio_count = 0usize;
    if !sound_dir.is_dir() {
        return Ok(CleanScan {
            clean_files,
            missing_bass: Vec::new(),
            legacy_10: false,
            audio_count: 0,
        });
    }
    for entry in fs::read_dir(sound_dir)? {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let lower = name.to_ascii_lowercase();
        if !(lower.ends_with(".ogg") || lower.ends_with(".wav")) {
            continue;
        }
        audio_count += 1;
        if name.contains("_RadioFar.")
            || name.contains("_RadioCabin.")
            || name.contains("_TapeCabin.")
        {
            legacy_10 = true;
        }
        all_files.insert(name.clone());
        if let Some(stem) = name.strip_prefix("RM_")
            && let Some((key, rest)) = stem.rsplit_once("_Clean.")
            && (rest.eq_ignore_ascii_case("ogg") || rest.eq_ignore_ascii_case("wav"))
            && !key.is_empty()
            && key.bytes().all(|b| b.is_ascii_alphanumeric())
        {
            clean_files.insert(key.to_owned(), entry.path());
        }
    }
    let keys: Vec<String> = clean_files.keys().cloned().collect();
    let mut missing_bass = Vec::new();
    for key in &keys {
        if !all_files.contains(&format!("RM_{key}_Bass.ogg"))
            && !all_files.contains(&format!("RM_{key}_Bass.wav"))
        {
            missing_bass.push(key.clone());
        }
    }
    Ok(CleanScan {
        clean_files,
        missing_bass,
        legacy_10,
        audio_count,
    })
}

fn find_durations_lua(shared_dir: &Path, mod_id: &str) -> PathBuf {
    let preferred = shared_dir.join(format!("{mod_id}Durations.lua"));
    if preferred.is_file() {
        return preferred;
    }
    if let Ok(entries) = fs::read_dir(shared_dir) {
        for entry in entries.filter_map(std::result::Result::ok) {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.ends_with("Durations.lua") {
                return entry.path();
            }
        }
    }
    preferred
}

pub fn read_workshop_summary(dest: &Path) -> Option<WorkshopSummary> {
    if !dest.is_dir() {
        return None;
    }
    let ws_path = dest.join("workshop.txt");
    let text = fs::read_to_string(&ws_path).ok()?;
    let (workshop_id, visibility, raw_visibility, tags, _) = read_workshop_kv(&text);
    let track_count = find_pack_mod_dir(dest)
        .ok()
        .and_then(|(mod_dir, _)| collect_clean_files(&mod_dir.join("42/media/sound")).ok())
        .map_or(0, |scan| scan.clean_files.len());
    Some(WorkshopSummary {
        workshop_id,
        visibility,
        raw_visibility,
        tags,
        track_count,
    })
}

pub fn inspect_existing_pack(path: &Path, l: Language) -> Result<ExistingPack> {
    let (mod_dir, is_workshop) = find_pack_mod_dir(path).context(l.pick(
        "Select a pack folder (Workshop RMAlbum* or mod folder containing 42/mod.info)",
        "Elige una carpeta de pack (RMAlbum* de Workshop o mod con 42/mod.info)",
        "Escolha uma pasta de pacote (RMAlbum* do Workshop ou mod com 42/mod.info)",
    ))?;
    let mod_info_path = mod_dir.join("42/mod.info");
    let mod_info_text = fs::read_to_string(&mod_info_path)?;
    let info = inspect_and_normalize_mod_info(&mod_info_text);
    let mod_id = info
        .id
        .clone()
        .or_else(|| {
            mod_dir
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
        })
        .context("Missing mod id")?;
    let title = info.name.clone().unwrap_or_else(|| mod_id.clone());

    let ws_path = path.join("workshop.txt");
    let kind = if is_workshop && ws_path.is_file() {
        let ws_text = fs::read_to_string(&ws_path)?;
        let (workshop_id, visibility, raw_visibility, tags, _) = read_workshop_kv(&ws_text);
        PackKind::Workshop {
            workshop_id,
            visibility,
            raw_visibility,
            tags,
        }
    } else {
        PackKind::Standalone
    };

    let media = mod_dir.join("42/media");
    let sound_dir = media.join("sound");
    let CleanScan {
        clean_files,
        missing_bass,
        legacy_10: legacy_10_layer,
        audio_count: audio_file_count,
    } = collect_clean_files(&sound_dir)?;
    let track_keys: Vec<String> = clean_files.keys().cloned().collect();

    let scripts_dir = media.join("scripts");
    let mut scripts_need_reverb = 0usize;
    let mut seen_sounds = BTreeSet::new();
    let mut script_clean_count = 0usize;
    if scripts_dir.is_dir() {
        for entry in fs::read_dir(&scripts_dir)? {
            let entry = entry?;
            let p = entry.path();
            if p.extension().and_then(|s| s.to_str()) == Some("txt") {
                let text = fs::read_to_string(&p)?;
                let (_, changed, seen) = update_sound_script(&text, &[]);
                scripts_need_reverb += changed;
                for name in seen {
                    if name.starts_with("RM_") && name.ends_with("_Clean") {
                        script_clean_count += 1;
                    }
                    seen_sounds.insert(name);
                }
            }
        }
    }
    let missing_clean_count = script_clean_count.saturating_sub(track_keys.len());
    let missing_bass_scripts: Vec<String> = track_keys
        .iter()
        .filter(|k| !seen_sounds.contains(&format!("RM_{k}_Bass")))
        .cloned()
        .collect();

    let dur_path = find_durations_lua(&media.join("lua/shared"), &mod_id);
    let has_audio_bytes = dur_path.is_file()
        && fs::read_to_string(&dur_path)
            .map(|s| s.contains("RadioMagicAudioBytes["))
            .unwrap_or(false);

    let compact_detected = track_keys.first().is_none_or(|k| {
        let stereo_ogg = sound_dir.join(format!("RM_{k}_Stereo.ogg"));
        if stereo_ogg.is_file()
            && let Ok(meta) = inspect_audio_meta(&stereo_ogg)
        {
            return meta.rate < 44100;
        }
        true
    });

    Ok(ExistingPack {
        root: path.to_owned(),
        mod_dir,
        mod_id,
        title,
        kind,
        track_keys,
        legacy_10_layer,
        missing_bass,
        missing_bass_scripts,
        scripts_need_reverb,
        audio_file_count,
        has_audio_bytes,
        version_min: info.version_min,
        version_max: info.version_max,
        version_needs_update: info.version_needs_update,
        missing_require: info.missing_require,
        compact_detected,
        missing_clean_count,
    })
}

fn generate_durations_lua(sound_dir: &Path) -> Result<(String, usize)> {
    let mut lines = vec![
        "RadioMagicDurations = RadioMagicDurations or {}".to_owned(),
        "RadioMagicAudioBytes = RadioMagicAudioBytes or {}".to_owned(),
    ];
    let mut entries: Vec<(String, PathBuf)> = fs::read_dir(sound_dir)?
        .filter_map(std::result::Result::ok)
        .filter(|e| e.file_type().map(|t| t.is_file()).unwrap_or(false))
        .map(|e| (e.file_name().to_string_lossy().into_owned(), e.path()))
        .collect();
    entries.sort_by(|a, b| a.0.cmp(&b.0));

    let mut count = 0usize;
    for (name, path) in entries {
        let Some((clip, ext)) = name.rsplit_once('.') else {
            continue;
        };
        if !(ext.eq_ignore_ascii_case("ogg") || ext.eq_ignore_ascii_case("wav")) {
            continue;
        }
        if !(clip.starts_with("RM_") || clip.starts_with("FM_"))
            || !clip.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        {
            continue;
        }
        let meta = inspect_audio_meta(&path)?;
        if let Some(key) = clip
            .strip_prefix("RM_")
            .and_then(|s| s.strip_suffix("_Clean"))
        {
            lines.push(format!("RadioMagicDurations[\"{key}\"] = {}", meta.ms));
        }
        lines.push(format!("RadioMagicAudioBytes[\"{clip}\"] = {}", meta.bytes));
        count += 1;
    }
    Ok((lines.join("\n") + "\n", count))
}

pub fn upgrade_existing_pack(
    path: &Path,
    target_visibility: Option<Visibility>,
    l: Language,
    progress: impl Fn(usize, usize, String),
) -> Result<UpgradeReport> {
    let pack = inspect_existing_pack(path, l)?;
    let parent = path.parent().context(l.pick(
        "Pack folder has no parent directory",
        "La carpeta del pack no tiene carpeta superior",
        "A pasta do pacote não tem diretório pai",
    ))?;
    let rel_mod_dir = pack
        .mod_dir
        .strip_prefix(&pack.root)
        .unwrap_or(Path::new(""));
    let is_workshop = matches!(pack.kind, PackKind::Workshop { .. });
    let total = pack.missing_bass.len().max(1);

    let work = tempfile::tempdir()?;
    let tmp = work.path();
    let ff = if pack.missing_bass.is_empty() {
        None
    } else {
        Some(crate::download::ffmpeg(tmp)?)
    };

    let staging = tempfile::Builder::new()
        .prefix(".studio-upg-")
        .tempdir_in(parent)?;
    let staged_root = staging.path();
    let staged_mod_dir = if rel_mod_dir.as_os_str().is_empty() {
        staged_root.to_owned()
    } else {
        staged_root.join(rel_mod_dir)
    };
    let staged_media = staged_mod_dir.join("42/media");
    let staged_sound = staged_media.join("sound");
    let staged_scripts = staged_media.join("scripts");
    let staged_shared = staged_media.join("lua/shared");

    let orig_mod_info = pack.mod_dir.join("42/mod.info");
    let orig_ws = pack.root.join("workshop.txt");
    let orig_dur = find_durations_lua(&pack.mod_dir.join("42/media/lua/shared"), &pack.mod_id);
    let staged_dur = find_durations_lua(&staged_shared, &pack.mod_id);

    let mut skip = BTreeSet::new();
    skip.insert(orig_mod_info.clone());
    if is_workshop && orig_ws.is_file() {
        skip.insert(orig_ws.clone());
    }
    if orig_dur.is_file() {
        skip.insert(orig_dur.clone());
    }
    let orig_scripts_dir = pack.mod_dir.join("42/media/scripts");
    let mut script_paths = Vec::new();
    if orig_scripts_dir.is_dir() {
        for entry in fs::read_dir(&orig_scripts_dir)? {
            let entry = entry?;
            let p = entry.path();
            if p.extension().and_then(|s| s.to_str()) == Some("txt") {
                skip.insert(p.clone());
                script_paths.push(p);
            }
        }
        script_paths.sort();
    }

    mirror_tree_except(&pack.root, staged_root, &skip)?;
    fs::create_dir_all(&staged_sound)?;
    fs::create_dir_all(&staged_scripts)?;
    fs::create_dir_all(&staged_shared)?;

    let raw = tmp.join("raw");
    let near = tmp.join("near");
    let CleanScan { clean_files, .. } = collect_clean_files(&pack.mod_dir.join("42/media/sound"))?;
    let mut bass_rendered = 0usize;
    if let Some(ff) = ff.as_deref() {
        for (idx, key) in pack.missing_bass.iter().enumerate() {
            let clean_path = clean_files.get(key).context("Missing clean track file")?;
            progress(idx, total, format!("{key} · Bass"));
            let log = run(
                l,
                command(ff)
                    .args(["-protocol_whitelist", "file,pipe", "-i"])
                    .arg(clean_path)
                    .args(["-map", "0:a:0", "-ar", "48000", "-ac", "2", "-f", "f32le"])
                    .arg(&raw),
            )
            .with_context(|| key.clone())?;
            let rate = log
                .lines()
                .find(|l| l.contains("Audio:") && l.contains(" Hz"))
                .and_then(|l| {
                    l.split(" Hz")
                        .next()?
                        .split_whitespace()
                        .last()?
                        .parse::<u64>()
                        .ok()
                })
                .unwrap_or(48000);
            let frames = fs::metadata(&raw)?.len() / 8;
            ensure!(frames > 0, "Empty track: {key}");
            crate::render::process(
                "Bass",
                BufReader::new(File::open(&raw)?),
                BufWriter::new(File::create(&near)?),
                None,
            )
            .map_err(|e| anyhow::anyhow!("{e}"))?;
            let profile = layer("Bass", rate, pack.compact_detected);
            encode(
                l,
                ff,
                &near,
                &staged_sound.join(format!("RM_{key}_Bass.ogg")),
                profile,
                frames,
            )?;
            bass_rendered += 1;
            progress(idx + 1, total, format!("{key} · Bass"));
        }
    }

    // Rewrite scripts: inject/normalize reverb props on all clips and append missing Bass blocks.
    let mut reverb_updated = 0usize;
    let mut remaining_bass = pack.missing_bass_scripts.clone();
    let main_script_name = format!("{}.txt", pack.mod_id);
    for (i, sp) in script_paths.iter().enumerate() {
        let name = sp.file_name().context("Script filename")?;
        let text = fs::read_to_string(sp)?;
        let is_target = name == main_script_name.as_str()
            || text.contains("_Clean")
            || i + 1 == script_paths.len();
        let to_append = if is_target {
            let keys: Vec<String> = remaining_bass
                .iter()
                .filter(|k| {
                    text.contains(&format!("RM_{k}_Clean")) || name == main_script_name.as_str()
                })
                .cloned()
                .collect();
            remaining_bass.retain(|k| !keys.contains(k));
            keys
        } else {
            Vec::new()
        };
        let (updated, changed, _) = update_sound_script(&text, &to_append);
        reverb_updated += changed;
        fs::write(staged_scripts.join(name), updated)?;
    }
    if !remaining_bass.is_empty() {
        let mut fallback = String::from("module Base\n{\n");
        for key in &remaining_bass {
            fallback.push_str(&format_sound_block(&format!("RM_{key}_Bass"), "ogg"));
        }
        fallback.push_str("}\n");
        fs::write(
            staged_scripts.join(format!("{}_Bass.txt", pack.mod_id)),
            fallback,
        )?;
    }

    let (durations_lua, audio_entries) = generate_durations_lua(&staged_sound)?;
    fs::write(&staged_dur, durations_lua)?;

    let mod_info_text = fs::read_to_string(&orig_mod_info)?;
    let info = inspect_and_normalize_mod_info(&mod_info_text);
    fs::write(staged_mod_dir.join("42/mod.info"), info.updated_text)?;

    if is_workshop && orig_ws.is_file() {
        let ws_text = fs::read_to_string(&orig_ws)?;
        let updated_ws = rewrite_workshop_txt(&ws_text, None, target_visibility);
        fs::write(staged_root.join("workshop.txt"), updated_ws)?;
    }

    swap_staged_dir(staging, path)?;
    Ok(UpgradeReport {
        path: path.to_owned(),
        bass_rendered,
        reverb_updated,
        audio_entries,
        version_updated: info.version_needs_update || info.missing_require,
    })
}
impl Album {
    pub fn export_with_options(
        &self,
        l: Language,
        opts: ExportOptions,
        progress: impl Fn(usize, String),
    ) -> Result<PathBuf> {
        let id = &self.id;
        ensure!(
            (2..=24).contains(&id.len())
                && id.as_bytes()[0].is_ascii_alphabetic()
                && id.bytes().all(|b| b.is_ascii_alphanumeric()),
            l.pick(
                "Use 2–24 letters or digits, starting with a letter",
                "ID de 2 a 24 letras o números, empieza por una letra",
                "Use de 2 a 24 letras ou números, começando com uma letra"
            )
        );
        ensure!(
            (1..=999).contains(&self.tracks.len()),
            l.pick(
                "Add 1 to 999 tracks",
                "Añade entre 1 y 999 pistas",
                "Adicione de 1 a 999 faixas"
            )
        );
        for s in self
            .tracks
            .iter()
            .map(|x| &x.1)
            .chain([&self.title, &self.es, &self.en])
        {
            ensure!(
                !s.trim().is_empty() && !s.chars().any(char::is_control),
                l.pick(
                    "Complete all titles and descriptions on a single line",
                    "Completa títulos y descripciones en una línea",
                    "Preencha títulos e descrições em uma linha"
                )
            );
        }
        let name = format!("RMAlbum{id}");
        ensure!(
            !self.output.as_os_str().is_empty(),
            l.pick(
                "Choose an output folder",
                "Elige una carpeta de salida",
                "Escolha uma pasta de destino"
            )
        );
        let dest = self.output.join(&name);
        if dest.exists() && !opts.update_existing {
            anyhow::bail!(
                "{} · {}",
                l.pick(
                    "Already exists. Choose another output folder or enable update mode",
                    "Ya existe. Elige otra carpeta o actualiza el pack existente",
                    "Já existe. Escolha outra pasta ou atualize o pacote existente"
                ),
                dest.display()
            );
        }
        let existing_ws_text = if dest.exists() {
            fs::read_to_string(dest.join("workshop.txt")).ok()
        } else {
            None
        };
        let (existing_id, existing_tags) =
            existing_ws_text.as_deref().map_or((None, None), |txt| {
                let (id, _, _, tags, _) = read_workshop_kv(txt);
                (id, tags)
            });
        fs::create_dir_all(&self.output)?;
        let work = tempfile::tempdir()?;
        let tmp = work.path();
        let ff = crate::download::ffmpeg(tmp)?;
        let staging = tempfile::Builder::new()
            .prefix(".studio-")
            .tempdir_in(&self.output)?;
        let root = staging.path();
        let base = root.join("Contents/mods").join(&name).join("42");
        let media = base.join("media");
        let sound = media.join("sound");
        let shared = media.join("lua/shared");
        for dir in [&sound, &shared, &media.join("scripts")] {
            fs::create_dir_all(dir)?
        }
        let img = image::open(&self.cover).context(l.pick(
            "Choose a PNG or JPG cover",
            "Elige una portada PNG o JPG",
            "Escolha uma capa PNG ou JPG",
        ))?;
        let img = img
            .resize_to_fill(1024, 1024, image::imageops::FilterType::Lanczos3)
            .to_rgb8();
        img.save(base.join("poster.png"))?;
        image::imageops::resize(&img, 256, 256, image::imageops::FilterType::Lanczos3)
            .save(root.join("preview.png"))?;
        let mut scripts = String::from("module Base\n{\n");
        let mut lua = format!("require \"RMAlbums\"\nRadioMagicRegisterAlbum(\"{id}\", {{\n");
        let mut durations = String::from(
            "RadioMagicDurations = RadioMagicDurations or {}\nRadioMagicAudioBytes = RadioMagicAudioBytes or {}\n",
        );
        let mut names = BTreeMap::new();
        let raw = tmp.join("raw");
        let far = tmp.join("far");
        let near = tmp.join("near");
        for (i, (path, title)) in self.tracks.iter().enumerate() {
            let key = format!("{id}{:03}", i + 1);
            progress(i * LAYERS_PER_TRACK, title.clone());
            let log = run(
                l,
                command(&ff)
                    .args(["-protocol_whitelist", "file,pipe", "-i"])
                    .arg(path)
                    .args(["-map", "0:a:0", "-ar", "48000", "-ac", "2", "-f", "f32le"])
                    .arg(&raw),
            )
            .with_context(|| title.clone())?;
            let rate = log
                .lines()
                .find(|l| l.contains("Audio:") && l.contains(" Hz"))
                .and_then(|l| {
                    l.split(" Hz")
                        .next()?
                        .split_whitespace()
                        .last()?
                        .parse::<u64>()
                        .ok()
                })
                .context(l.pick(
                    "Unknown sample rate",
                    "Frecuencia desconocida",
                    "Frequência desconhecida",
                ))?;
            let frames = fs::metadata(&raw)?.len() / 8;
            ensure!(
                frames > 0,
                l.pick("Empty track", "Pista vacía", "Faixa vazia")
            );
            durations.push_str(&format!(
                "RadioMagicDurations[\"{key}\"] = {}\n",
                (frames * 1000 + 24000) / 48000
            ));
            lua.push_str(&format!("    \"{key}\",\n"));
            names.insert(
                format!("Base.RMTape_{key}"),
                format!("Radio Magic CD - {title}"),
            );
            scripts.push_str(&format!("    item RMTape_{key}\n    {{\n        DisplayCategory = Entertainment,\n        ItemType = base:normal,\n        Weight = 0.1,\n        Icon = Disc,\n        WorldStaticModel = Disk,\n    }}\n"));
            let mut count = i * LAYERS_PER_TRACK;
            for mode in ["Clean", "Radio", "Tape", "Stereo", "Bass"] {
                let files: Vec<(&str, &Path)> = if mode == "Clean" {
                    vec![("Clean", raw.as_path())]
                } else {
                    let far_target = (mode == "Tape").then_some(far.as_path());
                    crate::render::process(
                        mode,
                        BufReader::new(File::open(&raw)?),
                        BufWriter::new(File::create(&near)?),
                        far_target,
                    )
                    .map_err(|e| anyhow::anyhow!("{e}"))?;
                    if far_target.is_some() {
                        vec![(mode, near.as_path()), ("Far", far.as_path())]
                    } else {
                        vec![(mode, near.as_path())]
                    }
                };
                for (layer_name, file) in files {
                    let profile = layer(layer_name, rate, self.compact);
                    let clip = format!("RM_{key}_{layer_name}");
                    let pcm_bytes = encode(
                        l,
                        &ff,
                        file,
                        &sound.join(format!("{clip}.ogg")),
                        profile,
                        frames,
                    )?;
                    durations
                        .push_str(&format!("RadioMagicAudioBytes[\"{clip}\"] = {pcm_bytes}\n"));
                    let (reverb, rmax) = reverb_props(layer_name);
                    scripts.push_str(&format!(
                        "    sound {clip}\n    {{\n        category = RadioMagic,\n        is3D = true,\n        clip\n        {{\n            file = media/sound/{clip}.ogg,\n            distanceMin = 8,\n            distanceMax = 45,\n            reverbFactor = {reverb},\n            reverbMaxRange = {rmax},\n        }}\n    }}\n"
                    ));
                    count += 1;
                    progress(count, format!("{title} · {layer_name}"));
                }
            }
        }
        fs::write(media.join(format!("scripts/{name}.txt")), scripts + "}\n")?;
        fs::write(shared.join(format!("{name}.lua")), lua + "})\n")?;
        fs::write(shared.join(format!("{name}Durations.lua")), durations)?;
        for lang in ["ES", "EN"] {
            let dir = shared.join("Translate").join(lang);
            fs::create_dir_all(&dir)?;
            fs::write(
                dir.join("ItemName.json"),
                serde_json::to_vec_pretty(&names)?,
            )?
        }
        fs::write(
            base.join("mod.info"),
            format!(
                "name=Radio Magic - {}\nid={name}\nrequire=RadioMagic\nversionMin={MIN_PZ_VERSION}\nposter=poster.png\ndescription={} / {}\n",
                self.title, self.es, self.en
            ),
        )?;
        let ws_text = if opts.keep_workshop_text
            && let Some(prev) = existing_ws_text.as_deref()
        {
            rewrite_workshop_txt(
                prev,
                Some(&format!("Radio Magic - {}", self.title)),
                Some(self.visibility),
            )
        } else {
            format_workshop_txt(
                &self.title,
                &self.en,
                self.tracks.len(),
                &name,
                self.visibility,
                existing_tags.as_deref(),
                existing_id.as_deref(),
            )
        };
        fs::write(root.join("workshop.txt"), ws_text)?;
        if !opts.update_existing {
            ensure!(
                !dest.exists(),
                l.pick(
                    "Folder already exists",
                    "Carpeta existente",
                    "A pasta já existe"
                )
            );
        }
        swap_staged_dir(staging, &dest)?;
        Ok(dest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn old_projects_default_to_private_and_public_round_trips() {
        let mut json = serde_json::to_value(Album::default()).unwrap();
        json.as_object_mut().unwrap().remove("visibility");
        let mut album: Album = serde_json::from_value(json).unwrap();
        assert_eq!(album.visibility.name(), "private");
        album.visibility = Visibility::Public;
        let json = serde_json::to_string(&album).unwrap();
        let saved: Album = serde_json::from_str(&json).unwrap();
        assert_eq!(saved.visibility.name(), "public");
        assert!(serde_json::from_str::<Visibility>(r#""anything""#).is_err());
    }

    #[test]
    fn bass_layer_and_reverb_match_mod_spec() {
        assert_eq!(layer("Bass", 44100, true), (32000, 2, "3"));
        assert_eq!(layer("Bass", 44100, false), (48000, 2, "5"));
        assert_eq!(reverb_props("Clean"), ("0.55", 24));
        assert_eq!(reverb_props("Radio"), ("0.68", 28));
        assert_eq!(reverb_props("Tape"), ("0.68", 28));
        assert_eq!(reverb_props("Stereo"), ("0.68", 28));
        assert_eq!(reverb_props("Bass"), ("0.72", 32));
        assert_eq!(reverb_props("Far"), ("0.88", 45));
        assert_eq!(reverb_props_for_sound("RM_X001_RadioFar"), ("0.88", 45));
        assert_eq!(reverb_props_for_sound("RM_X001_TapeCabin"), ("0.55", 24));
        assert_eq!(reverb_props_for_sound("RM_X001_Bass"), ("0.72", 32));
    }

    #[test]
    fn mod_info_normalization_is_forward_compatible() {
        let legacy = "name=Old Pack\nid=RMAlbumOld\nversionMin=42.20\nversionMax=42.23\n";
        let state = inspect_and_normalize_mod_info(legacy);
        assert!(state.version_needs_update);
        assert!(state.missing_require);
        assert!(state.updated_text.contains("versionMin=42.23\n"));
        assert!(!state.updated_text.contains("versionMax="));
        assert!(state.updated_text.contains("require=RadioMagic\n"));

        let newer = "name=Future Pack\nid=RMAlbumFuture\nrequire=\\RadioMagic\nversionMin=42.25\n";
        let state = inspect_and_normalize_mod_info(newer);
        assert!(!state.version_needs_update);
        assert!(!state.missing_require);
        assert!(state.updated_text.contains("versionMin=42.25\n"));
    }

    #[test]
    fn workshop_rewrite_preserves_id_tags_and_descriptions() {
        let ws = "version=1\ntitle=Radio Magic - Demo\ndescription=Line 1\ndescription=Line 2\ntags=Build 42;Audio\nvisibility=public\nid=3858047507\n";
        let kept = rewrite_workshop_txt(ws, None, Some(Visibility::Private));
        assert!(kept.contains("title=Radio Magic - Demo\n"));
        assert!(kept.contains("description=Line 1\ndescription=Line 2\n"));
        assert!(kept.contains("tags=Build 42;Audio\n"));
        assert!(kept.contains("visibility=private\n"));
        assert!(kept.contains("id=3858047507\n"));

        let fresh = format_workshop_txt(
            "Demo",
            "Desc",
            2,
            "RMAlbumDemo",
            Visibility::Public,
            Some("Build 42;Audio"),
            Some("3858047507"),
        );
        assert!(fresh.contains("tags=Build 42;Audio\n"));
        assert!(fresh.contains("visibility=public\n"));
        assert!(fresh.contains("id=3858047507\n"));
        assert!(fresh.contains("Build 42.23+"));
    }

    #[test]
    fn sound_script_update_is_idempotent_and_appends_bass() {
        let raw = "module Base\n{\n    item RMTape_A001\n    {\n        Weight = 0.1,\n    }\n    sound RM_A001_Clean\n    {\n        category = RadioMagic,\n        is3D = true,\n        clip\n        {\n            file = media/sound/RM_A001_Clean.ogg,\n            distanceMin = 8,\n            distanceMax = 45,\n        }\n    }\n}\n";
        let (once, changed, _) = update_sound_script(raw, &["A001".to_owned()]);
        assert_eq!(changed, 1);
        assert!(once.contains("reverbFactor = 0.55,"));
        assert!(once.contains("reverbMaxRange = 24,"));
        assert!(once.contains("sound RM_A001_Bass"));
        assert!(once.contains("reverbFactor = 0.72,"));
        assert!(once.contains("reverbMaxRange = 32,"));

        let (twice, changed2, _) = update_sound_script(&once, &["A001".to_owned()]);
        assert_eq!(changed2, 0);
        assert_eq!(twice, once);
    }

    #[test]
    fn bass_dsp_render_accepts_bass_mode() {
        let pcm = vec![0u8; 7680];
        let mut out = Vec::new();
        crate::render::process("Bass", pcm.as_slice(), &mut out, None).unwrap();
        assert_eq!(out.len(), pcm.len());
    }

    #[test]
    fn upgrade_five_layer_pack_adds_bass_reverb_and_preserves_workshop_id() {
        let dir = tempfile::tempdir().unwrap();
        let tmp = dir.path();
        let ff = match crate::download::ffmpeg(tmp) {
            Ok(p) => p,
            Err(_) => return,
        };
        let src_wav = tmp.join("tone.wav");
        let status = Command::new(&ff)
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-y",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=220:duration=0.4",
                "-ar",
                "48000",
                "-ac",
                "2",
            ])
            .arg(&src_wav)
            .status()
            .unwrap();
        assert!(status.success());

        let pack_root = tmp.join("RMAlbumTest5");
        let mod_dir = pack_root.join("Contents/mods/RMAlbumTest5/42");
        let sound_dir = mod_dir.join("media/sound");
        let scripts_dir = mod_dir.join("media/scripts");
        let shared_dir = mod_dir.join("media/lua/shared");
        fs::create_dir_all(&sound_dir).unwrap();
        fs::create_dir_all(&scripts_dir).unwrap();
        fs::create_dir_all(&shared_dir).unwrap();

        let cover = tmp.join("cover.png");
        image::RgbImage::new(64, 64).save(&cover).unwrap();
        let album = Album {
            title: "Test Five".into(),
            id: "Test5".into(),
            es: "Desc ES".into(),
            en: "Desc EN".into(),
            cover,
            output: tmp.join("out"),
            tracks: vec![(src_wav, "Tone One".into())],
            compact: true,
            visibility: Visibility::Public,
        };
        let exported = album
            .export_with_options(Language::En, ExportOptions::default(), |_, _| {})
            .unwrap();
        // Verify fresh export already has 6 OGGs + reverb + versionMin=42.23
        let exp_sound = exported.join("Contents/mods/RMAlbumTest5/42/media/sound");
        assert!(exp_sound.join("RM_Test5001_Bass.ogg").is_file());
        let exp_script = fs::read_to_string(
            exported.join("Contents/mods/RMAlbumTest5/42/media/scripts/RMAlbumTest5.txt"),
        )
        .unwrap();
        assert!(exp_script.contains("reverbFactor = 0.72,"));
        assert!(exp_script.contains("reverbMaxRange = 32,"));

        // Simulate an older published 5-layer public pack without Bass, reverb, AudioBytes, or versionMax removal.
        fs::copy(
            exp_sound.join("RM_Test5001_Clean.ogg"),
            sound_dir.join("RM_Test5001_Clean.ogg"),
        )
        .unwrap();
        for layer_name in ["Radio", "Tape", "Stereo", "Far"] {
            let f = format!("RM_Test5001_{layer_name}.ogg");
            fs::copy(exp_sound.join(&f), sound_dir.join(&f)).unwrap();
        }
        fs::write(
            mod_dir.join("mod.info"),
            "name=Radio Magic - Test Five\nid=RMAlbumTest5\nversionMin=42.22\nversionMax=42.23\nposter=poster.png\n",
        )
        .unwrap();
        fs::write(
            scripts_dir.join("RMAlbumTest5.txt"),
            "module Base\n{\n    sound RM_Test5001_Clean\n    {\n        category = RadioMagic,\n        is3D = true,\n        clip\n        {\n            file = media/sound/RM_Test5001_Clean.ogg,\n            distanceMin = 8,\n            distanceMax = 45,\n        }\n    }\n}\n",
        )
        .unwrap();
        fs::write(
            shared_dir.join("RMAlbumTest5Durations.lua"),
            "RadioMagicDurations = RadioMagicDurations or {}\nRadioMagicDurations[\"Test5001\"] = 400\n",
        )
        .unwrap();
        fs::write(
            pack_root.join("workshop.txt"),
            "version=1\ntitle=Radio Magic - Test Five\ndescription=Custom line\ntags=Build 42;Audio\nvisibility=public\nid=999888777\n",
        )
        .unwrap();

        let inspected = inspect_existing_pack(&pack_root, Language::En).unwrap();
        assert_eq!(inspected.missing_bass, vec!["Test5001"]);
        assert_eq!(inspected.scripts_need_reverb, 1);
        assert!(!inspected.has_audio_bytes);
        assert!(inspected.version_needs_update);
        assert!(inspected.missing_require);

        let report = upgrade_existing_pack(
            &pack_root,
            Some(Visibility::Public),
            Language::En,
            |_, _, _| {},
        )
        .unwrap();
        assert_eq!(report.bass_rendered, 1);
        assert_eq!(report.reverb_updated, 1);
        assert_eq!(report.audio_entries, 6);
        assert!(report.version_updated);

        let ws = fs::read_to_string(pack_root.join("workshop.txt")).unwrap();
        assert!(ws.contains("id=999888777\n"));
        assert!(ws.contains("tags=Build 42;Audio\n"));
        assert!(ws.contains("description=Custom line\n"));
        assert!(ws.contains("visibility=public\n"));

        let mod_info = fs::read_to_string(mod_dir.join("mod.info")).unwrap();
        assert!(mod_info.contains("versionMin=42.23\n"));
        assert!(!mod_info.contains("versionMax="));
        assert!(mod_info.contains("require=RadioMagic\n"));

        // Second inspect confirms complete idempotency.
        let after = inspect_existing_pack(&pack_root, Language::En).unwrap();
        assert!(!after.needs_any_update(Some(Visibility::Public)));
    }
}
