use crate::theme::ThemeId;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
pub enum Language {
    #[default]
    En,
    Es,
    Pt,
}

impl Language {
    pub const ALL: [Self; 3] = [Self::En, Self::Es, Self::Pt];

    pub const fn pick(self, en: &'static str, es: &'static str, pt: &'static str) -> &'static str {
        match self {
            Self::En => en,
            Self::Es => es,
            Self::Pt => pt,
        }
    }

    pub fn title_hint(self) -> &'static str {
        self.pick(
            "Midnight Frequency",
            "Frecuencia de medianoche",
            "Frequência da meia-noite",
        )
    }

    pub fn english_hint(self) -> &'static str {
        self.pick(
            "Describe the album in English",
            "Describe el álbum en inglés",
            "Descreva o álbum em inglês",
        )
    }

    pub fn spanish_hint(self) -> &'static str {
        self.pick(
            "Describe the album in Spanish",
            "Describe el álbum en español",
            "Descreva o álbum em espanhol",
        )
    }

    pub fn filter(self) -> &'static str {
        self.pick("Filter tracks…", "Filtrar pistas…", "Filtrar faixas…")
    }
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Settings {
    pub theme: ThemeId,
    pub language: Language,
    pub tour_finished: bool,
    pub downloads: Option<PathBuf>,
}

impl Settings {
    fn path() -> Result<PathBuf> {
        Ok(dirs::config_dir()
            .context("No config directory")?
            .join("RadioMagicStudio/settings.json"))
    }

    pub fn load() -> Self {
        Self::path()
            .ok()
            .and_then(|p| fs::read(p).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> Result<()> {
        self.write(&Self::path()?)
    }

    fn write(&self, path: &Path) -> Result<()> {
        let dir = path.parent().context("No settings directory")?;
        fs::create_dir_all(dir)?;
        let mut file = tempfile::NamedTempFile::new_in(dir)?;
        serde_json::to_writer_pretty(&mut file, self)?;
        file.persist(path)?;
        Ok(())
    }

    pub fn download_dir(&self) -> Option<PathBuf> {
        self.downloads.clone().or_else(|| {
            dirs::audio_dir()
                .or_else(dirs::home_dir)
                .map(|p| p.join("RadioMagicStudio/Downloads"))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preferences_round_trip_and_upgrade() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("nested/settings.json");
        let mut s: Settings = serde_json::from_str("{}")?;
        assert!(!s.tour_finished);
        assert_eq!(s.language, Language::En);
        assert_eq!(s.language.spanish_hint(), "Describe the album in Spanish");
        s.write(&path)?;
        s.tour_finished = true;
        s.theme = ThemeId::Sunset;
        s.language = Language::Pt;
        s.downloads = Some(dir.path().to_owned());
        s.write(&path)?;
        let saved: Settings = serde_json::from_slice(&fs::read(path)?)?;
        assert_eq!(saved.language, Language::Pt);
        assert_eq!(saved.theme, ThemeId::Sunset);
        assert!(saved.tour_finished);
        assert_eq!(saved.download_dir().as_deref(), Some(dir.path()));
        Ok(())
    }
}
