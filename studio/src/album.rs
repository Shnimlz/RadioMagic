use anyhow::{Context, Result, ensure};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{BufReader, BufWriter},
    path::{Path, PathBuf},
    process::Command,
};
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
fn run(cmd: &mut Command) -> Result<String> {
    let out = cmd.output().context("No se pudo iniciar FFmpeg")?;
    let text = String::from_utf8_lossy(&out.stderr);
    ensure!(
        out.status.success(),
        "{}",
        text.lines().rev().take(3).collect::<Vec<_>>().join(" ")
    );
    Ok(text.into_owned())
}
fn encode(
    ff: &Path,
    src: &Path,
    out: &Path,
    hz: u64,
    ch: u8,
    compact: bool,
    frames: u64,
) -> Result<()> {
    run(command(ff)
        .args([
            "-v", "error", "-f", "f32le", "-ar", "48000", "-ac", "2", "-i",
        ])
        .arg(src)
        .arg("-ar")
        .arg(hz.to_string())
        .arg("-ac")
        .arg(ch.to_string())
        .args(["-c:a", "libvorbis", "-q:a", if compact { "2" } else { "5" }])
        .arg(out))?;
    let bytes = fs::read(out)?;
    let head = bytes
        .windows(6)
        .position(|s| s == b"vorbis")
        .context("Vorbis inválido")?;
    let end = bytes
        .windows(4)
        .rposition(|s| s == b"OggS")
        .context("OGG inválido")?;
    ensure!(
        bytes.len() >= end + 14 && bytes.len() >= head + 15 && bytes[end + 5] & 4 != 0,
        "OGG incompleto"
    );
    let length = u64::from_le_bytes(bytes[end + 6..end + 14].try_into()?);
    ensure!(
        bytes[head + 10] == ch
            && u32::from_le_bytes(bytes[head + 11..head + 15].try_into()?) as u64 == hz
            && (length * 48000).abs_diff(frames * hz) <= 96000,
        "Duración o frecuencia incorrecta"
    );
    Ok(())
}
fn layer(mode: &str, rate: u64, compact: bool) -> (u64, u8) {
    if !compact {
        return (48000, 2);
    }
    let hz = match mode {
        "Clean" => rate.min(48000),
        "RadioFar" => 16000,
        s if s.starts_with("Radio") => 24000,
        s if s.starts_with("Tape") => 32000,
        _ => 48000,
    };
    (hz, if mode.ends_with("Far") { 1 } else { 2 })
}
impl Album {
    pub fn export(&self, progress: impl Fn(usize, String)) -> Result<PathBuf> {
        let id = &self.id;
        ensure!(
            (2..=24).contains(&id.len())
                && id.as_bytes()[0].is_ascii_alphabetic()
                && id.bytes().all(|b| b.is_ascii_alphanumeric()),
            "ID de 2 a 24 letras o números, empieza por una letra"
        );
        ensure!(
            (1..=999).contains(&self.tracks.len()),
            "Añade entre 1 y 999 pistas"
        );
        for s in self
            .tracks
            .iter()
            .map(|x| &x.1)
            .chain([&self.title, &self.es, &self.en])
        {
            ensure!(
                !s.trim().is_empty() && !s.chars().any(char::is_control),
                "Completa títulos y descripciones en una línea"
            );
        }
        let name = format!("RMAlbum{id}");
        let dest = self.output.join(&name);
        ensure!(
            !dest.exists(),
            "Ya existe {}. Elige otra carpeta de salida.",
            dest.display()
        );
        fs::create_dir_all(&self.output)?;
        let work = tempfile::tempdir()?;
        let tmp = work.path();
        #[cfg(windows)]
        let ff = {
            let f = tmp.join("ffmpeg.exe");
            fs::write(&f, include_bytes!("../../target/native/win32/ffmpeg"))?;
            f
        };
        #[cfg(not(windows))]
        let ff = {
            let p = std::env::current_exe()?.with_file_name("ffmpeg");
            if p.is_file() {
                p
            } else {
                PathBuf::from("ffmpeg")
            }
        };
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
        let img = image::open(&self.cover).context("Elige una portada PNG o JPG")?;
        let img = img
            .resize_to_fill(1024, 1024, image::imageops::FilterType::Lanczos3)
            .to_rgb8();
        img.save(base.join("poster.png"))?;
        image::imageops::resize(&img, 256, 256, image::imageops::FilterType::Lanczos3)
            .save(root.join("preview.png"))?;
        let mut scripts = String::from("module Base\n{\n");
        let mut lua = format!("require \"RMAlbums\"\nRadioMagicRegisterAlbum(\"{id}\", {{\n");
        let mut durations = String::from("RadioMagicDurations = RadioMagicDurations or {}\n");
        let mut names = BTreeMap::new();
        let raw = tmp.join("raw");
        let far = tmp.join("far");
        let cabin = tmp.join("cabin");
        let near = tmp.join("near");
        for (i, (path, title)) in self.tracks.iter().enumerate() {
            let key = format!("{id}{:03}", i + 1);
            progress(i * 10, title.clone());
            let log = run(command(&ff)
                .args(["-protocol_whitelist", "file,pipe", "-i"])
                .arg(path)
                .args(["-map", "0:a:0", "-ar", "48000", "-ac", "2", "-f", "f32le"])
                .arg(&raw))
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
                .context("Frecuencia desconocida")?;
            let frames = fs::metadata(&raw)?.len() / 8;
            ensure!(frames > 0, "Pista vacía");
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
            let mut count = i * 10;
            for mode in ["Clean", "Radio", "Tape", "Stereo"] {
                let files = if mode == "Clean" {
                    vec![("", &raw)]
                } else {
                    crate::render::process(
                        mode,
                        BufReader::new(File::open(&raw)?),
                        BufWriter::new(File::create(&near)?),
                        &far,
                        &cabin,
                    )
                    .map_err(|e| anyhow::anyhow!("{e}"))?;
                    vec![("", &near), ("Far", &far), ("Cabin", &cabin)]
                };
                for (suffix, file) in files {
                    let layer_name = format!("{mode}{suffix}");
                    let (hz, ch) = layer(&layer_name, rate, self.compact);
                    let clip = format!("RM_{key}_{layer_name}");
                    encode(
                        &ff,
                        file,
                        &sound.join(format!("{clip}.ogg")),
                        hz,
                        ch,
                        self.compact,
                        frames,
                    )?;
                    scripts.push_str(&format!("    sound {clip}\n    {{\n        category = RadioMagic,\n        is3D = true,\n        clip\n        {{\n            file = media/sound/{clip}.ogg,\n            distanceMin = 8,\n            distanceMax = 45,\n        }}\n    }}\n"));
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
                "name=Radio Magic - {}\nid={name}\nrequire=RadioMagic\nversionMin=42.23\nposter=poster.png\ndescription={} / {}\n",
                self.title, self.es, self.en
            ),
        )?;
        fs::write(
            root.join("workshop.txt"),
            format!(
                "version=1\ntitle=Radio Magic - {}\ndescription={}\ndescription=Requires Radio Magic (3858039415). Enable the base mod first. Analog Acoustics is optional.\ndescription=Adds {} collectible CDs to 99.4 FM. Use the same pack on every client and server.\ndescription=Mod ID - {name}\ntags=\nvisibility=private\n",
                self.title,
                self.en,
                self.tracks.len()
            ),
        )?;
        ensure!(!dest.exists(), "Carpeta existente");
        fs::rename(root, &dest)?;
        Ok(dest)
    }
}
