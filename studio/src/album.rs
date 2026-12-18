use crate::settings::Language;
use anyhow::{Context, Result, ensure};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{BufReader, BufWriter},
    path::{Path, PathBuf},
    process::Command,
};
#[derive(Clone, Copy, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Visibility {
    #[default]
    Private,
    Public,
}
impl Visibility {
    fn name(self) -> &'static str {
        match self {
            Self::Private => "private",
            Self::Public => "public",
        }
    }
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
        "Stereo" => {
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
impl Album {
    pub fn export(&self, l: Language, progress: impl Fn(usize, String)) -> Result<PathBuf> {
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
        ensure!(
            !dest.exists(),
            "{} · {}",
            l.pick(
                "Already exists. Choose another output folder",
                "Ya existe. Elige otra carpeta de salida",
                "Já existe. Escolha outra pasta de destino"
            ),
            dest.display()
        );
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
            progress(i * 5, title.clone());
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
            let mut count = i * 5;
            for mode in ["Clean", "Radio", "Tape", "Stereo"] {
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
                "version=1\ntitle=Radio Magic - {}\ndescription={}\ndescription=Requires Radio Magic (3858039415). Enable the base mod first. Analog Acoustics is optional.\ndescription=Adds {} collectible CDs to 99.4 FM. Use the same pack on every client and server.\ndescription=Mod ID - {name}\ntags=\nvisibility={}\n",
                self.title,
                self.en,
                self.tracks.len(),
                self.visibility.name()
            ),
        )?;
        ensure!(
            !dest.exists(),
            l.pick(
                "Folder already exists",
                "Carpeta existente",
                "A pasta já existe"
            )
        );
        fs::rename(root, &dest)?;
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
}
