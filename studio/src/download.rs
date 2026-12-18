use crate::settings::Language;
use anyhow::{Context, Result, ensure};
use command_group::CommandGroup;
use std::{
    fs::{self, File},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

#[derive(Default, Clone, Copy, PartialEq, Eq)]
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

    pub fn name(self) -> &'static str {
        match self {
            Self::Flac => "FLAC",
            Self::Ogg => "OGG",
            Self::Mp3 => "MP3",
            Self::Wav => "WAV",
            Self::M4a => "M4A",
            Self::Opus => "Opus",
        }
    }

    fn codec(self) -> &'static [&'static str] {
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

fn run(cmd: &mut Command, dir: &Path, cancel: &AtomicBool, l: Language) -> Result<String> {
    ensure!(!cancel.load(Ordering::Relaxed), "cancel");
    let stdout = dir.join("stdout");
    let stderr = dir.join("stderr");
    cmd.stdin(Stdio::null())
        .stdout(File::create(&stdout)?)
        .stderr(File::create(&stderr)?);
    let mut group = cmd.group();
    #[cfg(windows)]
    group.creation_flags(0x08000000).kill_on_drop(true);
    let mut child = group
        .spawn()
        .with_context(|| cmd.get_program().to_string_lossy().into_owned())?;
    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if cancel.load(Ordering::Relaxed) || start.elapsed() > Duration::from_secs(900) {
            let _ = child.kill();
            let _ = child.wait();
            anyhow::bail!(l.pick(
                "Download timed out",
                "Se agotó el tiempo de descarga",
                "Tempo de download esgotado"
            ));
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    if !status.success() {
        let log = fs::read_to_string(stderr).unwrap_or_default();
        anyhow::bail!(
            "{}",
            log.lines()
                .rev()
                .find(|s| !s.trim().is_empty())
                .unwrap_or("Download / FFmpeg")
                .chars()
                .take(240)
                .collect::<String>()
        );
    }
    Ok(fs::read_to_string(stdout)?)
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

fn filename(title: &str) -> String {
    let clean: String = title
        .chars()
        .take(48)
        .map(|c| {
            if c.is_control() || r#"<>:"/\|?*"#.contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    format!("RM - {} - ", clean.trim())
}

pub fn fetch(
    raw: &str,
    format: Format,
    dest: &Path,
    cancel: &AtomicBool,
    l: Language,
) -> Result<(PathBuf, String)> {
    let url = source_url(raw, l)?;
    ensure!(!cancel.load(Ordering::Relaxed), "cancel");
    fs::create_dir_all(dest)?;
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    #[cfg(windows)]
    let (yt, deno) = {
        // The official directory build avoids a second self-extracting launcher on Windows.
        let bytes = include_bytes!("../../target/native/win32/yt-dlp_win.zip");
        let tools = dir.join("yt-dlp");
        zip::ZipArchive::new(std::io::Cursor::new(&bytes[..]))?.extract(&tools)?;
        (
            tools.join("yt-dlp.exe"),
            tool(
                dir,
                "deno.exe",
                include_bytes!("../../target/native/win32/deno.exe"),
            )?,
        )
    };
    #[cfg(not(windows))]
    let (yt, deno) = (tool("yt-dlp")?, tool("deno")?);
    let mut cmd = Command::new(yt);
    cmd.current_dir(dir)
        .args([
            "--ignore-config",
            "--no-plugin-dirs",
            "--no-playlist",
            "--playlist-items",
            "1",
            "--socket-timeout",
            "20",
            "--retries",
            "2",
            "--no-progress",
            "--no-simulate",
            "--encoding",
            "utf-8",
            "--print",
            "after_move:%(title)j",
            "-f",
            "bestaudio/best",
            "-o",
            "source",
            "--js-runtimes",
        ])
        .arg(format!("deno:{}", deno.display()))
        .arg("--")
        .arg(url.as_str());
    let metadata = run(&mut cmd, dir, cancel, l).context("yt-dlp")?;
    let title: String = serde_json::from_str(metadata.trim()).context("yt-dlp · title")?;
    let title = title.replace(char::is_control, " ").trim().to_owned();
    ensure!(!title.is_empty(), "yt-dlp · title");
    let suffix = format!(".{}", format.name().to_ascii_lowercase());
    // Keep incomplete conversions hidden from the user's music library.
    let staging = tempfile::Builder::new()
        .prefix(".studio-")
        .tempdir_in(dest)?;
    let out = tempfile::Builder::new()
        .prefix(&filename(&title))
        .suffix(&suffix)
        .tempfile_in(staging.path())?;
    let mut ff = Command::new(ffmpeg(dir)?);
    ff.args([
        "-nostdin",
        "-y",
        "-v",
        "error",
        "-protocol_whitelist",
        "file,pipe",
        "-i",
    ])
    .arg(dir.join("source"))
    .args(["-map", "0:a:0", "-vn", "-c:a"])
    .args(format.codec())
    .arg(out.path());
    run(&mut ff, dir, cancel, l).context("FFmpeg")?;
    ensure!(
        !cancel.load(Ordering::Relaxed) && out.as_file().metadata()?.len() > 0,
        "FFmpeg"
    );
    let path = dest.join(out.path().file_name().context("FFmpeg")?);
    out.persist_noclobber(&path)?;
    Ok((path, title))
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
        assert_eq!(filename("../a:b?"), "RM - .._a_b_ - ");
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
            assert_eq!(
                path.extension().unwrap(),
                format.name().to_ascii_lowercase().as_str()
            );
        }
    }
}
