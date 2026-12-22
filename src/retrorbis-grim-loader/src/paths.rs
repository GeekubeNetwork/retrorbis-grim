// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
//! RetrOrbis for Grim Fandango (retrorbis_grim) - retrorbis-grim-loader. Developer: Geekube Network.
//! runtime file layout inside the game folder, next to glu32.dll:
//!   RetrOrbis\grim\config\retrorbis_grim.toml  user settings, never overwritten by updates (legacy retrorbis_grim.toml in the game folder is read if it is missing)
//!   RetrOrbis\grim\data\<table>.tsv   read-only tables (fallback: legacy retrorbis_grim-*.tsv in the game folder)
//!   RetrOrbis\grim\assets\           HD content (fallback: legacy Mods\ folder)
//!   RetrOrbis\grim\presets\<name>.toml user presets (legacy retrorbis_grim-preset-<name>.toml in the game folder: read-only fallback)
//!   RetrOrbis\grim\lang\en.toml, it.toml  UI texts
//!   RetrOrbis\grim\screenshots\       F8 PNG screenshots
//!   RetrOrbis\grim\logs\retrorbis_grim.log
//! Pure path helpers; callers create the folders on demand.

pub const LEGACY_CONFIG: &str = "retrorbis_grim.toml";

pub fn root(game: &str) -> String {
    format!("{}\\RetrOrbis", game)
}
pub fn grim(game: &str) -> String {
    format!("{}\\RetrOrbis\\grim", game)
}
pub fn config(game: &str) -> String {
    format!("{}\\RetrOrbis\\grim\\config\\retrorbis_grim.toml", game)
}
pub fn keybinds(game: &str) -> String {
    format!("{}\\RetrOrbis\\grim\\config\\keybinds.toml", game)
}
pub fn legacy_config(game: &str) -> String {
    format!("{}\\{}", game, LEGACY_CONFIG)
}
pub fn presets(game: &str) -> String {
    format!("{}\\RetrOrbis\\grim\\presets", game)
}
pub fn screenshots(game: &str) -> String {
    format!("{}\\RetrOrbis\\grim\\screenshots", game)
}
pub fn logs(game: &str) -> String {
    format!("{}\\RetrOrbis\\grim\\logs", game)
}
pub fn dumps(game: &str) -> String {
    format!("{}\\RetrOrbis\\grim\\dumps", game)
}
pub fn stats(game: &str) -> String {
    format!("{}\\RetrOrbis\\grim\\stats.toml", game)
}

pub fn config_dir(game: &str) -> String {
    format!("{}\\RetrOrbis\\grim\\config", game)
}
pub fn data(game: &str) -> String {
    format!("{}\\RetrOrbis\\grim\\data", game)
}
pub fn assets(game: &str) -> String {
    format!("{}\\RetrOrbis\\grim\\assets", game)
}

pub fn log_file(game: &str) -> String {
    format!("{}\\retrorbis_grim.log", logs(game))
}

/// Read-only table lookup with legacy fallback:
/// For "retrorbis_grim-<suffix>", checks:
///   1. RetrOrbis\grim\data\retrorbis_grim-<suffix>
///   2. RetrOrbis\grim\data\retrorbis_grim-<suffix>
///   3. <game>\retrorbis_grim-<suffix>
///   4. <game>\retrorbis_grim-<suffix>
/// Otherwise checks RetrOrbis\grim\data\<name>, then <game>\<name>.
pub fn data_file(game: &str, name: &str) -> String {
    let d = format!("{}\\{}", data(game), name);
    if std::path::Path::new(&d).is_file() {
        return d;
    }
    if let Some(suffix) = name.strip_prefix("retrorbis_grim-") {
        let legacy = format!("retrorbis_grim-{}", suffix);
        let dl = format!("{}\\{}", data(game), legacy);
        if std::path::Path::new(&dl).is_file() {
            return dl;
        }
        let gn = format!("{}\\{}", game, name);
        if std::path::Path::new(&gn).is_file() {
            return gn;
        }
        return format!("{}\\{}", game, legacy);
    }
    format!("{}\\{}", game, name)
}

/// Creates RetrOrbis\grim and, if sub is not empty, RetrOrbis\grim\sub.
pub fn ensure_dir(game: &str, sub: &str) -> std::io::Result<String> {
    let _ = std::fs::create_dir(root(game));
    std::fs::create_dir_all(grim(game))?;
    if sub.is_empty() {
        return Ok(grim(game));
    }
    let d = format!("{}\\{}", grim(game), sub);
    std::fs::create_dir_all(&d)?;
    Ok(d)
}

/// File the settings are read from: RetrOrbis\grim\retrorbis_grim.toml if it exists, otherwise the legacy retrorbis_grim.toml.
pub fn config_read(game: &str) -> String {
    let c = config(game);
    if std::path::Path::new(&c).is_file() {
        c
    } else {
        legacy_config(game)
    }
}

/// File the settings are written to: always RetrOrbis\grim\retrorbis_grim.toml (folders created).
/// On the first save, if retrorbis_grim.toml does not exist yet and the legacy retrorbis_grim.toml does, the legacy content is
/// copied first, so the save keeps the user's order and comments. The legacy file is never modified.
pub fn config_write(game: &str) -> String {
    let c = config(game);
    let _ = ensure_dir(game, "config");
    if !std::path::Path::new(&c).exists() {
        let l = legacy_config(game);
        if std::path::Path::new(&l).is_file() {
            let _ = std::fs::copy(&l, &c);
        }
    }
    c
}

/// Settings text: retrorbis_grim.toml, else legacy retrorbis_grim.toml, else empty (built-in defaults).
pub fn read_config(game: &str) -> String {
    std::fs::read_to_string(config_read(game)).unwrap_or_default()
}

/// Optional keybind overrides from RetrOrbis\grim\config\keybinds.toml (None if absent).
pub fn read_keybinds(game: &str) -> Option<String> {
    let p = keybinds(game);
    if std::path::Path::new(&p).is_file() {
        std::fs::read_to_string(p).ok()
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tmpdir(tag: &str) -> String {
        let base = std::env::var("RETRORBIS_TEST_TMP").unwrap_or_else(|_| std::env::temp_dir().to_string_lossy().to_string());
        let d = std::path::Path::new(&base).join(format!("paths_test_{}_{}", tag, std::process::id()));
        let _ = std::fs::create_dir_all(&d);
        d.to_string_lossy().to_string()
    }
    #[test]
    fn layout_paths() {
        assert!(config("G").ends_with("G\\RetrOrbis\\grim\\config\\retrorbis_grim.toml"));
        assert!(keybinds("G").ends_with("G\\RetrOrbis\\grim\\config\\keybinds.toml"));
        assert!(data("G").ends_with("G\\RetrOrbis\\grim\\data"));
        assert!(assets("G").ends_with("G\\RetrOrbis\\grim\\assets"));
        assert!(presets("G").ends_with("G\\RetrOrbis\\grim\\presets"));
        assert!(screenshots("G").ends_with("G\\RetrOrbis\\grim\\screenshots"));
        assert!(logs("G").ends_with("G\\RetrOrbis\\grim\\logs"));
        assert!(stats("G").ends_with("G\\RetrOrbis\\grim\\stats.toml"));
    }
    #[test]
    fn config_legacy_fallback_and_first_save() {
        let d = tmpdir("cfg");
        assert_eq!(read_config(&d), "");
        std::fs::write(legacy_config(&d), "fx = true\n# legacy comment\n").unwrap();
        assert_eq!(config_read(&d), legacy_config(&d));
        assert!(read_config(&d).contains("legacy comment"));
        let w = config_write(&d);
        assert_eq!(w, config(&d));
        assert!(read_config(&d).contains("legacy comment"), "first save copies the legacy file");
        assert_eq!(std::fs::read_to_string(legacy_config(&d)).unwrap(), "fx = true\n# legacy comment\n", "legacy untouched");
        std::fs::write(config(&d), "fx = false\n").unwrap();
        assert_eq!(config_read(&d), config(&d), "retrorbis_grim.toml wins over the legacy file");
        assert_eq!(read_config(&d), "fx = false\n");
    }
    #[test]
    fn data_file_priority_and_legacy_fallback() {
        let d = tmpdir("tables");
        let _ = ensure_dir(&d, "data");
        assert!(log_file(&d).ends_with("RetrOrbis\\grim\\logs\\retrorbis_grim.log"));
        assert!(data_file(&d, "retrorbis_grim-scene.tsv").ends_with("\\retrorbis_grim-scene.tsv"));
        let legacy_root = format!("{}\\retrorbis_grim-scene.tsv", d);
        std::fs::write(&legacy_root, "root").unwrap();
        assert_eq!(data_file(&d, "retrorbis_grim-scene.tsv"), legacy_root);
        let legacy_data = format!("{}\\retrorbis_grim-scene.tsv", data(&d));
        std::fs::write(&legacy_data, "data_legacy").unwrap();
        assert_eq!(data_file(&d, "retrorbis_grim-scene.tsv"), legacy_data);
        let new_data = format!("{}\\retrorbis_grim-scene.tsv", data(&d));
        std::fs::write(&new_data, "data_new").unwrap();
        assert_eq!(data_file(&d, "retrorbis_grim-scene.tsv"), new_data);
    }
}
