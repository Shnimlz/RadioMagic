use std::path::{Path, PathBuf};

const ZOMBOID: u32 = 108600;

pub struct Locations {
    pub game: Option<PathBuf>,
    pub workshop: Option<PathBuf>,
}

impl Locations {
    pub fn detect() -> Self {
        let home = dirs::home_dir();
        let mut roots: Vec<_> = steamlocate::locate_all()
            .unwrap_or_default()
            .into_iter()
            .map(|s| s.path().to_owned())
            .collect();
        #[cfg(windows)]
        {
            use winreg::{RegKey, enums::HKEY_CURRENT_USER};
            if let Ok(path) = RegKey::predef(HKEY_CURRENT_USER)
                .open_subkey("Software\\Valve\\Steam")
                .and_then(|k| k.get_value::<String, _>("SteamPath"))
            {
                roots.push(PathBuf::from(path));
            }
            for var in ["ProgramFiles(x86)", "ProgramFiles"] {
                if let Some(base) = std::env::var_os(var) {
                    roots.push(PathBuf::from(base).join("Steam"));
                }
            }
        }
        #[cfg(target_os = "linux")]
        if let Some(h) = &home {
            for sub in [
                ".steam/steam",
                ".steam/root",
                ".local/share/Steam",
                ".var/app/com.valvesoftware.Steam/.local/share/Steam",
            ] {
                roots.push(h.join(sub));
            }
        }
        Self::from_roots(home.as_deref(), roots)
    }

    fn from_roots(home: Option<&Path>, roots: Vec<PathBuf>) -> Self {
        let mut libraries = Vec::new();
        for root in roots {
            if !root.is_dir() || libraries.contains(&root) {
                continue;
            }
            if let Ok(steam) = steamlocate::SteamDir::from_dir(&root) {
                libraries.extend(steam.library_paths().unwrap_or_default());
            }
            libraries.push(root);
        }
        Self::resolve(home, &libraries)
    }

    fn resolve(home: Option<&Path>, libraries: &[PathBuf]) -> Self {
        let game = libraries.iter().find_map(|root| {
            let lib = steamlocate::Library::from_dir(root).ok()?;
            let app = lib.app(ZOMBOID)?.ok()?;
            let path = lib.resolve_app_dir(&app);
            path.is_dir().then_some(path)
        });
        // Steam's workshop/content is a subscription cache. Drafts belong to the player.
        let profile = home.map(|h| h.join("Zomboid"));
        #[cfg(target_os = "linux")]
        let profile = profile
            .filter(|p| p.is_dir())
            .or_else(|| {
                home.map(|h| h.join(".var/app/com.valvesoftware.Steam/Zomboid"))
                    .filter(|p| p.is_dir())
            })
            .or_else(|| {
                libraries
                    .iter()
                    .map(|l| {
                        l.join("steamapps/compatdata/108600/pfx/drive_c/users/steamuser/Zomboid")
                    })
                    .find(|p| p.is_dir())
            })
            .or_else(|| home.map(|h| h.join("Zomboid")));
        Self {
            game,
            workshop: profile.map(|p| p.join("Workshop")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn never_default_to_steam_cache_or_relative_path() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(Locations::resolve(None, &[]).workshop, None);
        assert_eq!(
            Locations::resolve(Some(dir.path()), &[]).workshop,
            Some(dir.path().join("Zomboid/Workshop"))
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn native_profile_precedes_proton() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let proton = root.join("steamapps/compatdata/108600/pfx/drive_c/users/steamuser/Zomboid");
        std::fs::create_dir_all(&proton).unwrap();
        let detect = || {
            Locations::resolve(Some(root), &[root.to_owned()])
                .workshop
                .unwrap()
        };
        assert_eq!(detect(), proton.join("Workshop"));
        std::fs::create_dir(root.join("Zomboid")).unwrap();
        assert_eq!(detect(), root.join("Zomboid/Workshop"));
    }
    #[test]
    fn secondary_library_manifest_resolves_installation() {
        let dir = tempfile::tempdir().unwrap();
        let steam = dir.path().join("Steam");
        let library = dir.path().join("Other library");
        let game = library.join("steamapps/common/ProjectZomboid");
        std::fs::create_dir_all(steam.join("steamapps")).unwrap();
        std::fs::create_dir_all(&game).unwrap();
        let path = library.to_str().unwrap().replace('\\', "\\\\");
        std::fs::write(
            steam.join("steamapps/libraryfolders.vdf"),
            format!(r#""libraryfolders" {{ "1" {{ "path" "{path}" }} }}"#),
        )
        .unwrap();
        std::fs::write(
            library.join("steamapps/appmanifest_108600.acf"),
            r#""AppState" { "appid" "108600" "installdir" "ProjectZomboid" }"#,
        )
        .unwrap();
        let paths = Locations::from_roots(Some(dir.path()), vec![steam]);
        assert_eq!(paths.game, Some(game));
        assert_eq!(paths.workshop, Some(dir.path().join("Zomboid/Workshop")));
    }
}
