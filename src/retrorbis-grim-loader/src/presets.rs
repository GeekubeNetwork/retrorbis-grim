// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
//! RetrOrbis for Grim Fandango (retrorbis_grim) - retrorbis-grim-loader. Developer: Geekube Network.
//! user presets of the look settings, stored in retrorbis_grim-presets.toml next to the game.
//! Pure functions (no Windows, no files): parse, validate, add/replace, delete and write back. win.rs does the file I/O.
//!
//! File format (one section per preset, keys are the same as in retrorbis_grim.toml):
//!   [preset "My Look"]
//!   fx = true
//!   fx_bloom_strength = 0.220
//!   ...
//! Only look keys are kept (see is_look_key); unknown keys are ignored with a warning, the file never breaks the game.

/// File name, next to GrimFandango.exe (same folder as retrorbis_grim.toml).
pub const FILE_NAME: &str = "retrorbis_grim-presets.toml";
/// Maximum number of presets and maximum name length (characters).
pub const MAX_PRESETS: usize = 32;
pub const MAX_NAME: usize = 32;

#[derive(Debug, Clone, PartialEq)]
pub struct Preset {
    pub name: String,
    pub pairs: Vec<(String, String)>,
}

/// Keys a preset may contain: the look of the image only (effects, unified CRT/glass, movie and game sharpening).
/// Not included: layout and behaviour keys such as fx_area_43, wide_q2, wide_balance, wide_crt_menu/intro, wide_click_edges.
/// Scene options saved in presets (the artistic ones: reflections, lamp glow, rays, probe light, flicker,
/// particles and the next-gen looks). Kept out (display/PC/correctness): scene (master, F6), scene_occl, scene_aa, scene_aa_strength.
pub const SCENE_LOOK_KEYS: &[&str] = &[
    "scene_reflect", "scene_reflect_strength", "scene_reflect_blur", "scene_glow", "scene_glow_strength", "scene_rays", "scene_rays_strength",
    "scene_probe", "scene_probe_strength", "scene_flicker", "scene_flicker_strength", "scene_particles", "scene_particles_strength",
    "scene_rim", "scene_rim_strength", "scene_contact", "scene_contact_strength", "scene_bloom", "scene_bloom_strength", "scene_ssr", "scene_ssr_strength",
    "scene_fog", "scene_fog_strength", "scene_caustics", "scene_caustics_strength", "scene_halation", "scene_halation_strength",
    "scene_vignette", "scene_vignette_strength", "scene_windows", "scene_windows_strength", "scene_flare", "scene_flare_strength", "scene_air", "scene_air_strength",
];
pub fn is_scene_look_key(k: &str) -> bool {
    SCENE_LOOK_KEYS.contains(&k)
}

pub fn is_look_key(k: &str) -> bool {
    const WIDE: &[&str] = &[
        "wide_crt", "wide_crt_k", "wide_crt_vignette", "wide_crt_scan", "wide_crt_mask", "wide_crt_round", "wide_glass",
        "wide_glass_reflect", "wide_glass_shadow", "wide_glass_glare", "wide_glass_ca", "wide_dither",
    ];
    const MOVIE: &[&str] = &["movie_deband", "movie_cas", "movie_cas_strength", "movie_deband_strength", "game_cas", "game_cas_strength"];
    ((k == "fx" || k.starts_with("fx_")) && k != "fx_area_43") || WIDE.contains(&k) || MOVIE.contains(&k) || is_scene_look_key(k)
}

/// A valid name: 1..=32 characters after trimming, printable ASCII, none of # [ ] " ' (they would break the toml line
/// or the section header). Returns the trimmed name.
pub fn validate_name(name: &str) -> Result<String, &'static str> {
    let n = name.trim();
    if n.is_empty() {
        return Err("empty name");
    }
    if n.chars().count() > MAX_NAME {
        return Err("name longer than 32 characters");
    }
    if n.chars().any(|c| !(' '..='~').contains(&c)) {
        return Err("only printable ASCII characters");
    }
    if n.chars().any(|c| matches!(c, '#' | '[' | ']' | '"' | '\'' | '\\')) {
        return Err("no # [ ] quotes or backslash");
    }
    Ok(n.to_string())
}

/// Parses the presets file. Returns the presets in file order and warnings (unknown keys, bad headers, bad names,
/// keys outside a section, duplicate names: the last one wins).
pub fn parse(text: &str) -> (Vec<Preset>, Vec<String>) {
    let mut out: Vec<Preset> = Vec::new();
    let mut warn = Vec::new();
    let mut cur: Option<usize> = None;
    for (n, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            cur = None;
            let inner = line.strip_prefix("[preset \"").and_then(|r| r.strip_suffix("\"]"));
            match inner.map(validate_name) {
                Some(Ok(name)) => {
                    if let Some(i) = out.iter().position(|p| p.name == name) {
                        warn.push(format!("line {}: preset '{}' defined twice, the last one is kept", n + 1, name));
                        out.remove(i);
                    }
                    out.push(Preset { name, pairs: Vec::new() });
                    cur = Some(out.len() - 1);
                }
                Some(Err(e)) => warn.push(format!("line {}: bad preset name ({}): section skipped", n + 1, e)),
                None => warn.push(format!("line {}: expected [preset \"name\"]: section skipped", n + 1)),
            }
            continue;
        }
        let code = line.split('#').next().unwrap_or("").trim();
        let Some((k, v)) = code.split_once('=') else {
            warn.push(format!("line {}: not a key = value line: ignored", n + 1));
            continue;
        };
        let (k, v) = (k.trim(), v.trim().trim_matches('"'));
        let Some(i) = cur else {
            warn.push(format!("line {}: key '{}' outside a preset section: ignored", n + 1, k));
            continue;
        };
        if !is_look_key(k) {
            warn.push(format!("line {}: key '{}' is not a look key: ignored", n + 1, k));
            continue;
        }
        let p = &mut out[i];
        if let Some(e) = p.pairs.iter_mut().find(|(kk, _)| kk == k) {
            e.1 = v.to_string();
        } else {
            p.pairs.push((k.to_string(), v.to_string()));
        }
    }
    (out, warn)
}

/// Writes the presets file (header comment + one section per preset).
pub fn render(list: &[Preset]) -> String {
    let mut s = String::new();
    s.push_str("# RetrOrbis for Grim Fandango (retrorbis_grim) - user presets, written by F10 > Looks & Presets.\n");
    s.push_str("# One [preset \"name\"] section per preset; keys as in retrorbis_grim.toml (look settings only).\n");
    s.push_str("# Share a preset by copying this file. Names: 1-32 characters, no # [ ] or quotes.\n");
    for p in list {
        s.push('\n');
        s.push_str(&format!("[preset \"{}\"]\n", p.name));
        for (k, v) in &p.pairs {
            s.push_str(&format!("{} = {}\n", k, v));
        }
    }
    s
}

/// Adds or replaces (same name) a preset with the look keys of 'pairs'. Err if the name is invalid or the list is full.
pub fn upsert(list: &mut Vec<Preset>, name: &str, pairs: &[(&str, String)]) -> Result<String, &'static str> {
    let name = validate_name(name)?;
    let kept: Vec<(String, String)> = pairs.iter().filter(|(k, _)| is_look_key(k)).map(|(k, v)| (k.to_string(), v.clone())).collect();
    if let Some(p) = list.iter_mut().find(|p| p.name == name) {
        p.pairs = kept;
    } else {
        if list.len() >= MAX_PRESETS {
            return Err("preset list full");
        }
        list.push(Preset { name: name.clone(), pairs: kept });
    }
    Ok(name)
}

/// Removes the preset called 'name'. true if it existed.
pub fn remove(list: &mut Vec<Preset>, name: &str) -> bool {
    let n = name.trim();
    let before = list.len();
    list.retain(|p| p.name != n);
    list.len() != before
}

/// Names separated by NUL, double NUL at the end, at most 'cap' bytes (format read by retrorbis_grim_ovl.cpp).
pub fn names_nul(list: &[Preset], cap: usize) -> Vec<u8> {
    let mut v = Vec::new();
    for p in list {
        if v.len() + p.name.len() + 2 > cap {
            break;
        }
        v.extend_from_slice(p.name.as_bytes());
        v.push(0);
    }
    v.push(0);
    v
}


// ---------------------------------------------------------------- one file per preset
// retrorbis_grim-preset-<sanitised name>.toml next to the game; the exact name stays inside as [preset "Name"].

/// Old single preset file (migrated to one file per preset, then moved to _archive/).
pub const OLD_FILE_NAME: &str = FILE_NAME;
pub const FILE_PREFIX: &str = "retrorbis_grim-preset-";
pub const FILE_SUFFIX: &str = ".toml";
pub const ARCHIVE_DIR: &str = "_archive";

/// File stem for a preset name: Windows-invalid characters \ / : * ? " < > | and control characters become '_',
/// trailing dots and spaces are trimmed; reserved DOS names (CON, PRN, AUX, NUL, COM1-9, LPT1-9, ignoring case) get a '_' prefix.
pub fn file_stem(name: &str) -> String {
    let mut s: String = name.trim().chars().map(|c| if "\\/:*?\"<>|".contains(c) || (c as u32) < 0x20 { '_' } else { c }).collect();
    while s.ends_with('.') || s.ends_with(' ') {
        s.pop();
    }
    if s.is_empty() {
        s.push('_');
    }
    let up = s.to_ascii_uppercase();
    const RESERVED_DOS: &[&str] = &["CON", "PRN", "AUX", "NUL"];
    let com_lpt = (up.starts_with("COM") || up.starts_with("LPT")) && up.len() == 4 && matches!(up.as_bytes()[3], b'1'..=b'9');
    if RESERVED_DOS.contains(&up.as_str()) || com_lpt {
        s.insert(0, '_');
    }
    s
}

/// file name of a preset inside RetrOrbis\grim\presets\: <sanitised name>.toml.
pub fn file_name(name: &str) -> String {
    format!("{}{}", file_stem(name), FILE_SUFFIX)
}

/// Legacy file name (before): retrorbis_grim-preset-<sanitised name>.toml next to the game.
pub fn legacy_file_name(name: &str) -> String {
    format!("{}{}{}", FILE_PREFIX, file_stem(name), FILE_SUFFIX)
}

/// Key used to compare file names ignoring case (Windows file system).
pub fn file_key(name: &str) -> String {
    file_name(name).to_ascii_lowercase()
}

/// true if 'fname' is a preset file in RetrOrbis\grim\presets\ (any *.toml, ignoring case).
pub fn is_preset_file(fname: &str) -> bool {
    let f = fname.to_ascii_lowercase();
    f.ends_with(FILE_SUFFIX) && f.len() > FILE_SUFFIX.len() && !f.starts_with('.') && !f.starts_with(FILE_PREFIX) && f != OLD_FILE_NAME && f != "retrorbis_grim.toml" && f != "config.toml"
}

/// True if 'fname' is a legacy preset file name (prefix and suffix, ignoring case).
pub fn is_legacy_preset_file(fname: &str) -> bool {
    let f = fname.to_ascii_lowercase();
    f.starts_with(FILE_PREFIX) && f.ends_with(FILE_SUFFIX) && f.len() > FILE_PREFIX.len() + FILE_SUFFIX.len()
}

/// Renders one preset as the content of its own file.
pub fn render_one(p: &Preset) -> String {
    let mut s = String::new();
    s.push_str("# RetrOrbis for Grim Fandango (retrorbis_grim) - user preset, written by F10 > Looks & Presets.\n");
    s.push_str("# One preset per file (RetrOrbis\\grim\\presets\\<name>.toml); keys as in config.toml (look settings only).\n");
    s.push_str("# Share a preset by copying this file. The preset name is the one in the [preset \"...\"] header.\n\n");
    s.push_str(&format!("[preset \"{}\"]\n", p.name));
    for (k, v) in &p.pairs {
        s.push_str(&format!("{} = {}\n", k, v));
    }
    s
}

/// Collision: an existing preset with a different name whose file name equals that of 'name' ignoring case.
pub fn collision<'a>(list: &'a [Preset], name: &str) -> Option<&'a str> {
    let k = file_key(name);
    list.iter().find(|p| p.name != name && file_key(&p.name) == k).map(|p| p.name.as_str())
}

/// Reads every retrorbis_grim-preset-*.toml in 'dir'. Returns presets sorted by name (ignoring case) and warnings.
/// A file without a valid [preset "name"] header is skipped with a warning.
pub fn scan(dir: &str) -> (Vec<Preset>, Vec<String>) {
    scan_with(dir, false)
}

/// Reads the legacy preset files retrorbis_grim-preset-*.toml in the game folder 'dir' (read-only fallback).
pub fn scan_legacy(dir: &str) -> (Vec<Preset>, Vec<String>) {
    scan_with(dir, true)
}

fn scan_with(dir: &str, legacy: bool) -> (Vec<Preset>, Vec<String>) {
    let mut out: Vec<Preset> = Vec::new();
    let mut warn = Vec::new();
    let d = std::path::Path::new(dir);
    let Ok(rd) = std::fs::read_dir(d) else { return (out, warn) };
    let mut files: Vec<String> = rd.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().to_string()).filter(|f| if legacy { is_legacy_preset_file(f) } else { is_preset_file(f) }).collect();
    files.sort_by_key(|f| f.to_ascii_lowercase());
    for f in files {
        let text = match std::fs::read_to_string(d.join(&f)) {
            Ok(t) => t,
            Err(e) => {
                warn.push(format!("{}: cannot read ({})", f, e));
                continue;
            }
        };
        let (l, w) = parse(&text);
        for x in w {
            warn.push(format!("{}: {}", f, x));
        }
        let Some(p) = l.into_iter().next() else {
            warn.push(format!("{}: no [preset \"name\"] section: skipped", f));
            continue;
        };
        if out.iter().any(|o| o.name == p.name) {
            warn.push(format!("{}: preset '{}' already read from another file: skipped", f, p.name));
            continue;
        }
        let expect = if legacy { legacy_file_name(&p.name) } else { file_name(&p.name) };
        if expect.to_ascii_lowercase() != f.to_ascii_lowercase() {
            warn.push(format!("{}: file name does not match the preset name '{}' (expected {})", f, p.name, expect));
        }
        out.push(p);
    }
    out.sort_by(|a, b| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()).then(a.name.cmp(&b.name)));
    (out, warn)
}

/// Writes one preset to its own file.
pub fn write_one(dir: &str, p: &Preset) -> std::io::Result<()> {
    std::fs::write(std::path::Path::new(dir).join(file_name(&p.name)), render_one(p))
}

/// Path of the existing file of preset 'name' (real file name found ignoring case), if any.
fn existing_file(dir: &str, name: &str) -> Option<std::path::PathBuf> {
    let want = file_name(name).to_ascii_lowercase();
    let rd = std::fs::read_dir(dir).ok()?;
    rd.filter_map(|e| e.ok()).find(|e| e.file_name().to_string_lossy().to_ascii_lowercase() == want).map(|e| e.path())
}

/// Deletes the file of the preset 'name' (user request from F10 > Delete). Ok(false) if it did not exist.
pub fn delete_one(dir: &str, name: &str) -> std::io::Result<bool> {
    match existing_file(dir, name) {
        Some(p) => {
            std::fs::remove_file(p)?;
            Ok(true)
        }
        None => Ok(false),
    }
}

/// Migration of the old single file retrorbis_grim-presets.toml: writes one file per preset (never overwrites an
/// existing preset file), then moves the old file into _archive/ next to it (created if needed; never overwrites).
/// Returns log lines. Does nothing if the old file does not exist.
pub fn migrate(dir: &str) -> Vec<String> {
    migrate_to(dir, dir)
}

/// migration of the old single file retrorbis_grim-presets.toml in the game folder 'root': writes one file per
/// preset into 'dest' (RetrOrbis\grim\presets, created if needed; never overwrites an existing preset file), then moves
/// the old file into _archive/ in the game folder (created if needed; never overwrites). Returns log lines.
pub fn migrate_to(root: &str, dest: &str) -> Vec<String> {
    let mut log = Vec::new();
    let d = std::path::Path::new(root);
    let nd = std::path::Path::new(dest);
    let old = d.join(OLD_FILE_NAME);
    if !old.is_file() {
        return log;
    }
    let text = match std::fs::read_to_string(&old) {
        Ok(t) => t,
        Err(e) => {
            log.push(format!("presets: migration: cannot read {} ({}); left as it is", OLD_FILE_NAME, e));
            return log;
        }
    };
    let (list, w) = parse(&text);
    for x in w.iter().take(8) {
        log.push(format!("presets: migration: {}", x));
    }
    let mut written = 0;
    let mut kept = 0;
    let mut failed = 0;
    let mut seen: Vec<String> = Vec::new();
    if !list.is_empty() {
        let _ = std::fs::create_dir_all(nd);
    }
    for p in &list {
        let f = nd.join(file_name(&p.name));
        let k = file_key(&p.name);
        let clash = std::fs::read_dir(nd).map(|rd| rd.filter_map(|e| e.ok()).any(|e| e.file_name().to_string_lossy().to_ascii_lowercase() == k)).unwrap_or(false);
        let legacy_same = d.join(legacy_file_name(&p.name));
        let legacy_clash = std::fs::read_dir(d).map(|rd| rd.filter_map(|e| e.ok()).any(|e| e.file_name().to_string_lossy().to_ascii_lowercase() == legacy_file_name(&p.name).to_ascii_lowercase())).unwrap_or(false);
        let _ = &legacy_same;
        if clash || legacy_clash || seen.contains(&k) {
            kept += 1;
            log.push(format!("presets: migration: '{}' not written, {} already exists", p.name, file_name(&p.name)));
            continue;
        }
        match std::fs::write(&f, render_one(p)) {
            Ok(_) => {
                written += 1;
                seen.push(k);
            }
            Err(e) => {
                failed += 1;
                log.push(format!("presets: migration: writing {} failed ({})", file_name(&p.name), e));
            }
        }
    }
    if failed > 0 {
        log.push(format!("presets: migration: {} file(s) failed: {} kept in place", failed, OLD_FILE_NAME));
        return log;
    }
    let arc = d.join(ARCHIVE_DIR);
    if let Err(e) = std::fs::create_dir_all(&arc) {
        log.push(format!("presets: migration: cannot create {} ({}); {} kept in place", ARCHIVE_DIR, e, OLD_FILE_NAME));
        return log;
    }
    let mut dst = arc.join(OLD_FILE_NAME);
    let mut n = 2;
    while dst.exists() {
        dst = arc.join(format!("retrorbis_grim-presets.{}.toml", n));
        n += 1;
    }
    let dn = dst.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default();
    match std::fs::rename(&old, &dst) {
        Ok(_) => log.push(format!(
            "presets: migration: {} preset(s) from {} -> one file per preset ({} written, {} kept existing); old file moved to {}/{}",
            list.len(), OLD_FILE_NAME, written, kept, ARCHIVE_DIR, dn
        )),
        Err(e) => log.push(format!("presets: migration: moving {} to {} failed ({})", OLD_FILE_NAME, ARCHIVE_DIR, e)),
    }
    log
}

/// keys of the "CRT & Glass" sub-block (Preset Settings): the unified CRT switch (fx_crt), the CRT sliders
/// (including fx_crt_curve, not shown in F10 but saved in presets) and the glass / dither controls.
pub const CRT_GLASS_KEYS: &[&str] = &[
    "fx_crt", "fx_crt_amount", "fx_crt_mask", "fx_crt_curve",
    "wide_crt", "wide_crt_k", "wide_crt_vignette", "wide_crt_scan", "wide_crt_mask", "wide_crt_round", "wide_glass",
    "wide_glass_reflect", "wide_glass_shadow", "wide_glass_glare", "wide_glass_ca", "wide_dither",
];
pub fn is_crt_glass_key(k: &str) -> bool {
    CRT_GLASS_KEYS.contains(&k)
}

/// keys of the "Color & Effects" sub-block: every fx key saved in presets except the CRT ones and fx_look
/// (the selected Look itself is never changed by the "Defaults" button).
pub fn is_color_effects_key(k: &str) -> bool {
    (k == "fx" || k.starts_with("fx_")) && k != "fx_area_43" && k != "fx_look" && !k.starts_with("fx_crt")
}

/// Shipped reference configuration (assets/RetrOrbis/grim/config/retrorbis_grim.toml): the built-in factory settings.
const FACTORY_CONFIG: &str = include_str!("../../../assets/RetrOrbis/grim/config/retrorbis_grim.toml");

/// Built-in factory Scene values: the Scene keys of the shipped reference configuration
/// (all Scene effects on, Rim Light 1.50). The struct default is the all-off state used when no config key exists,
/// so it is not the factory look.
pub fn factory_scene() -> crate::scene::SceneParams {
    crate::config::Config::parse(FACTORY_CONFIG).0.scene_p.clamped()
}

/// Built-in factory movie / game sharpening values saved in presets:
/// (movie_deband, movie_cas, movie_cas_strength, movie_deband_strength, game_cas, game_cas_strength).
pub fn factory_movie() -> (bool, bool, f32, f32, bool, f32) {
    let c = crate::config::Config::parse(FACTORY_CONFIG).0;
    (c.movie_deband, c.movie_cas, c.movie_cas_strength, c.movie_deband_strength, c.game_cas, c.game_cas_strength)
}

/// A built-in Look was chosen, or Reset to Built-in was clicked: every key a Custom preset can save goes back to the
/// built-in factory values. Color & Effects and the fx CRT fields come from the selected Look (apply_look), the
/// wide CRT & Glass fields from WideParams::default() (display keys q2, balance, crt_menu, crt_intro and click_edges
/// are kept), and the Scene values from the shipped reference configuration. Returns the factory Scene values.
pub fn restore_builtin(look: i32, f: &mut crate::fx::FxParams, w: &mut crate::wide::WideParams) -> crate::scene::SceneParams {
    f.look = look.clamp(0, crate::fx::LOOKS.len() as i32 - 1);
    let idx = f.look;
    f.apply_look(idx);
    crate::wide::reset_crt(f, w, &[]);
    factory_scene()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<(&'static str, String)> {
        vec![
            ("fx", "true".to_string()),
            ("fx_bloom_strength", "0.300".to_string()),
            ("fx_look", "cinema_noir".to_string()),
            ("fx_area_43", "true".to_string()),
            ("wide_crt", "true".to_string()),
            ("wide_crt_k", "0.120".to_string()),
            ("wide_q2", "true".to_string()),
            ("wide_balance", "0.250".to_string()),
            ("movie_cas_strength", "1.50".to_string()),
            ("game_cas", "false".to_string()),
        ]
    }

    #[test]
    fn presets_roundtrip() {
        let mut l = Vec::new();
        assert_eq!(upsert(&mut l, "  Noir Night ", &sample()), Ok("Noir Night".to_string()));
        assert_eq!(upsert(&mut l, "Warm 2", &sample()), Ok("Warm 2".to_string()));
        // layout keys are not stored
        let keys: Vec<&str> = l[0].pairs.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(keys, ["fx", "fx_bloom_strength", "fx_look", "wide_crt", "wide_crt_k", "movie_cas_strength", "game_cas"]);
        let text = render(&l);
        let (back, w) = parse(&text);
        assert!(w.is_empty(), "{:?}", w);
        assert_eq!(back, l);
        assert_eq!(render(&back), text, "render(parse(x)) is stable");
        // replace keeps the position, delete removes only that one
        let mut s2 = sample();
        s2[1].1 = "0.500".to_string();
        upsert(&mut l, "Noir Night", &s2).unwrap();
        assert_eq!(l.len(), 2);
        assert_eq!(l[0].pairs[1].1, "0.500");
        assert!(remove(&mut l, "Noir Night"));
        assert!(!remove(&mut l, "Noir Night"));
        assert_eq!(l.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Warm 2"]);
        assert_eq!(names_nul(&l, 64), b"Warm 2\0\0".to_vec());
        assert_eq!(parse(&render(&[])).0, Vec::<Preset>::new());
        println!("presets save/load/delete roundtrip ok");
    }

    #[test]
    fn preset_names() {
        for bad in ["", "   ", "a#b", "my \"look\"", "it's", "[x]", "a]b", "back\\slash", "tab\there", "\u{e8}cco", "123456789012345678901234567890123"] {
            assert!(validate_name(bad).is_err(), "'{}' must be rejected", bad);
        }
        for good in ["Noir", "My Look 2", "Dia - warm (v2)", "12345678901234567890123456789012", "A+B=C!"] {
            assert_eq!(validate_name(good), Ok(good.to_string()));
        }
        let mut l = Vec::new();
        assert!(upsert(&mut l, "bad#name", &sample()).is_err() && l.is_empty());
        for i in 0..MAX_PRESETS {
            upsert(&mut l, &format!("P{}", i), &sample()).unwrap();
        }
        assert_eq!(upsert(&mut l, "One Too Many", &sample()), Err("preset list full"));
        assert!(upsert(&mut l, "P3", &sample()).is_ok(), "replacing works with a full list");
        println!("preset name validation ok");
    }

    #[test]
    fn presets_bad_file() {
        let t = "# c\nfx = true\n[preset \"A\"]\nfx = false # off\nhd_images = true\nwide_q2 = false\nnonsense\n[preset \"bad#\"]\nfx = true\n[other]\nfx_grain = true\n[preset \"B\"]\nfx_grain = true\n[preset \"A\"]\nfx_crt = true\n";
        let (l, w) = parse(t);
        assert_eq!(l.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["B", "A"]);
        assert_eq!(l[1].pairs, vec![("fx_crt".to_string(), "true".to_string())]);
        assert_eq!(w.len(), 9, "{:?}", w);
        assert!(w.iter().any(|x| x.contains("hd_images")) && w.iter().any(|x| x.contains("outside")) && w.iter().any(|x| x.contains("twice")));
        println!("presets file with bad lines parsed, {} warnings", w.len());
    }

    // ---------------- one file per preset
    fn tdir(name: &str) -> String {
        // a fresh folder per run (old runs are moved to _archive, never deleted)
        let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tmp/test-presets");
        let d = base.join(name);
        if d.exists() {
            let a = base.join("_archive");
            std::fs::create_dir_all(&a).unwrap();
            let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
            std::fs::rename(&d, a.join(format!("{}-{}", name, t))).unwrap();
        }
        std::fs::create_dir_all(&d).unwrap();
        d.to_string_lossy().to_string()
    }
    fn put(dir: &str, file: &str, text: &str) {
        std::fs::write(std::path::Path::new(dir).join(file), text).unwrap();
    }
    fn names_of(l: &[Preset]) -> Vec<String> {
        l.iter().map(|p| p.name.clone()).collect()
    }

    #[test]
    fn preset_file_names() {
        assert_eq!(file_name("Noir Night"), "Noir Night.toml");
        assert_eq!(legacy_file_name("Noir Night"), "retrorbis_grim-preset-Noir Night.toml");
        assert_eq!(file_stem("a/b:c*d?e\"f<g>h|i"), "a_b_c_d_e_f_g_h_i");
        assert_eq!(file_stem("dots... "), "dots");
        assert_eq!(file_stem("end. . "), "end");
        assert_eq!(file_stem("..."), "_");
        for r in ["CON", "prn", "Aux", "nul", "COM1", "com9", "LPT1", "lpt9"] {
            assert_eq!(file_stem(r), format!("_{}", r), "{}", r);
        }
        for ok in ["COM0", "COM10", "CONSOLE", "LPT", "NULL"] {
            assert_eq!(file_stem(ok), ok);
        }
        assert!(is_legacy_preset_file("retrorbis_grim-preset-X.toml"));
        assert!(is_legacy_preset_file("RETRORBIS_GRIM-PRESET-x.TOML"));
        assert!(is_preset_file("X.toml") && is_preset_file("Noir Night.TOML"));
        assert!(!is_preset_file("retrorbis_grim-preset-X.toml"), "legacy files are read by scan_legacy only");
        assert!(!is_preset_file("retrorbis_grim-presets.toml"));
        assert!(!is_preset_file("retrorbis_grim-preset-.toml"));
        assert!(!is_preset_file("notes.txt"));
        println!("r6b1b: preset file name sanitising ok");
    }

    #[test]
    fn preset_collision() {
        let mut l = Vec::new();
        upsert(&mut l, "Warm: Look", &sample()).unwrap();
        upsert(&mut l, "Night", &sample()).unwrap();
        assert_eq!(collision(&l, "warm? look"), Some("Warm: Look"));
        assert_eq!(collision(&l, "WARM: LOOK"), Some("Warm: Look"));
        assert_eq!(collision(&l, "Warm: Look"), None, "same preset: replace allowed");
        assert_eq!(collision(&l, "night"), Some("Night"));
        assert_eq!(collision(&l, "Night"), None);
        assert_eq!(collision(&l, "Other"), None);
        println!("r6b1b: preset file name collisions ok");
    }

    #[test]
    fn preset_files_roundtrip_and_delete() {
        let d = tdir("roundtrip");
        let mut l = Vec::new();
        upsert(&mut l, "Noir Night", &sample()).unwrap();
        upsert(&mut l, "a/b", &sample()).unwrap();
        upsert(&mut l, "con", &sample()).unwrap();
        for p in &l {
            write_one(&d, p).unwrap();
        }
        assert!(std::path::Path::new(&d).join("a_b.toml").is_file());
        assert!(std::path::Path::new(&d).join("_con.toml").is_file());
        put(&d, "retrorbis_grim.toml", "fx = true\n");
        put(&d, "retrorbis_grim-presets.toml", "[preset \"Old\"]\nfx = false\n");
        let (back, w) = scan(&d);
        assert!(w.is_empty(), "{:?}", w);
        assert_eq!(back.len(), 3);
        for p in &l {
            assert!(back.contains(p), "{:?}", p.name);
        }
        assert_eq!(parse(&render_one(&l[0])).0, vec![l[0].clone()]);
        assert_eq!(delete_one(&d, "NOIR NIGHT").unwrap(), true, "delete finds the file ignoring case");
        assert!(!std::path::Path::new(&d).join("Noir Night.toml").exists());
        assert_eq!(delete_one(&d, "Noir Night").unwrap(), false);
        let (back, _) = scan(&d);
        assert_eq!(names_of(&back), ["a/b", "con"]);
        assert!(std::path::Path::new(&d).join("retrorbis_grim-presets.toml").is_file(), "old file untouched by scan/delete");
        println!("r6b1b: preset files roundtrip, scan and delete ok");
    }

    #[test]
    fn preset_migration() {
        let d = tdir("migrate");
        let old = "[preset \"TEST\"]\nfx = true\nfx_bloom_strength = 0.300\n\n[preset \"TEST1\"]\nfx = false\n\n[preset \"Keep\"]\nfx = true\n";
        put(&d, "retrorbis_grim-presets.toml", old);
        put(&d, "retrorbis_grim-preset-Keep.toml", "# existing\n[preset \"Keep\"]\nfx_grain = true\n");
        let lg = migrate(&d);
        assert!(lg.iter().any(|x| x.contains("3 preset(s)") && x.contains("_archive/retrorbis_grim-presets.toml")), "{:?}", lg);
        assert!(!std::path::Path::new(&d).join("retrorbis_grim-presets.toml").exists());
        assert_eq!(std::fs::read_to_string(std::path::Path::new(&d).join("_archive/retrorbis_grim-presets.toml")).unwrap(), old);
        let (mut l, w) = scan(&d);
        for p in scan_legacy(&d).0 {
            if !l.iter().any(|o| o.name == p.name) {
                l.push(p);
            }
        }
        assert!(w.is_empty(), "{:?}", w);
        let mut ns = names_of(&l);
        ns.sort();
        assert_eq!(ns, ["Keep", "TEST", "TEST1"]);
        let keep = l.iter().find(|p| p.name == "Keep").unwrap();
        assert_eq!(keep.pairs, vec![("fx_grain".to_string(), "true".to_string())], "existing file never overwritten");
        assert!(migrate(&d).is_empty(), "second run does nothing");
        // a new old file later goes to _archive without overwriting the previous archive
        put(&d, "retrorbis_grim-presets.toml", "[preset \"Later\"]\nfx = true\n");
        migrate(&d);
        assert!(std::path::Path::new(&d).join("_archive/retrorbis_grim-presets.2.toml").is_file());
        assert_eq!(std::fs::read_to_string(std::path::Path::new(&d).join("_archive/retrorbis_grim-presets.toml")).unwrap(), old);
        let (l, _) = scan(&d);
        assert!(names_of(&l).contains(&"Later".to_string()));
        println!("r6b1b: preset migration ok");
    }
    #[test]
    fn builtin_look_and_reset_drop_every_custom_preset_value() {
        use crate::fx::{FxParams, LOOKS};
        use crate::wide::WideParams;
        let factory_scene = factory_scene();
        // The factory Scene is the shipped configuration, not the all-off struct default.
        assert_ne!(factory_scene, crate::scene::SceneParams::default());
        assert_eq!((factory_scene.master, factory_scene.rim, factory_scene.rim_strength), (1, 1, 1.50));
        assert_eq!(factory_movie(), (true, true, 2.0, 1.0, true, 1.0));
        for look in 0..LOOKS.len() as i32 {
            let want_fx = crate::wide::look_values(look);
            // 1. Start from the built-in Look, 2. save a Custom preset with random values, 3. load it.
            let mut f = FxParams::default();
            f.apply_look(look);
            let mut w = WideParams::default();
            w.q2 = 0; w.balance = 0.8; w.crt_menu = 0; w.crt_intro = 1; w.click_edges = 0;
            let display = (w.q2, w.balance, w.crt_menu, w.crt_intro, w.click_edges);
            let sc = factory_scene;
            let mut pairs: Vec<(&'static str, String)> = Vec::new();
            pairs.extend(f.toml_pairs());
            pairs.extend(w.toml_pairs());
            pairs.extend(sc.toml_pairs());
            let mut rnd: Vec<(String, String)> = Vec::new();
            for (i, (k, v)) in pairs.iter().enumerate() {
                if !is_look_key(k) || *k == "fx_look" || *k == "fx_area_43" {
                    continue;
                }
                let nv = if v == "true" { "false".to_string() } else if v == "false" { "true".to_string() }
                    else if k.ends_with("_preset") { v.clone() }
                    else { format!("{:.3}", 0.13 + 0.071 * (i % 23) as f32) };
                rnd.push((k.to_string(), nv));
            }
            for k in ["movie_deband", "movie_cas", "game_cas"] { rnd.push((k.to_string(), "false".to_string())); }
            rnd.push(("movie_cas_strength".to_string(), "0.37".to_string()));
            rnd.push(("game_cas_strength".to_string(), "1.77".to_string()));
            let saved = rnd.clone();
            for (k, v) in &saved {
                if k == "fx" || k.starts_with("fx_") { let _ = f.set_key(k, v); }
                else if k.starts_with("wide_") { let _ = w.set_key(k, v); }
            }
            assert_ne!(w.glass_ca, WideParams::default().glass_ca, "custom preset changed CRT & Glass");
            // 4. Switch to the built-in Look (or Reset to Built-in): same restore path.
            let got_scene = restore_builtin(look, &mut f, &mut w);
            let mut now: Vec<(String, String)> = Vec::new();
            now.extend(f.toml_pairs().into_iter().map(|(k, v)| (k.to_string(), v)));
            now.extend(w.toml_pairs().into_iter().map(|(k, v)| (k.to_string(), v)));
            now.extend(got_scene.toml_pairs().into_iter().map(|(k, v)| (k.to_string(), v)));
            let mut want: Vec<(String, String)> = Vec::new();
            let mut fw = WideParams::default();
            fw.q2 = display.0; fw.balance = display.1; fw.crt_menu = display.2; fw.crt_intro = display.3; fw.click_edges = display.4;
            want.extend(want_fx.toml_pairs().into_iter().map(|(k, v)| (k.to_string(), v)));
            want.extend(fw.toml_pairs().into_iter().map(|(k, v)| (k.to_string(), v)));
            want.extend(factory_scene.toml_pairs().into_iter().map(|(k, v)| (k.to_string(), v)));
            for (k, _) in &saved {
                if k.starts_with("movie_") || k.starts_with("game_") { continue; }
                let a = now.iter().find(|(kk, _)| kk == k).unwrap().1.clone();
                let b = want.iter().find(|(kk, _)| kk == k).unwrap().1.clone();
                if let (Ok(x), Ok(y)) = (a.parse::<f32>(), b.parse::<f32>()) {
                    assert!((x - y).abs() < 0.0011, "{} of Look {}: {} != factory {}", k, LOOKS[look as usize].id, a, b);
                } else {
                    assert_eq!(a, b, "{} of Look {}", k, LOOKS[look as usize].id);
                }
            }
            assert_eq!((w.q2, w.balance, w.crt_menu, w.crt_intro, w.click_edges), display, "display keys kept");
            assert_eq!(f.look, look);
            assert_eq!(got_scene, factory_scene);
        }
    }
}

