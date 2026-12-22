// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
//! post-process effects: parameters, toml keys and GLSL shader. All our own code and shaders.
//!
//! Full-screen post-processing pass invoked in `SDL_GL_SwapWindow`: runs after the engine frame
//! (Remastered lighting + FXAA left untouched) and before the ImGui overlay. With `fx = false`, pass is skipped.
//! does not make any GL call: the frame is exactly the original, bit for bit.
//! No effect here reads the Z buffer (no fog, no depth of field).
//! Restricted to the 4:3 game box by default (`fx_area_43 = true`, scissor + clamped UV taps)
//! so Remastered decorative sidebars remain untouched.
//! Includes CRT/scanlines (optional mask & curvature), chromatic aberration, per-zone grading
//! radial chromatic aberration, refined grain (size, mid-tone curve), per-zone grading (own curves, 5 presets,
//! (`retrorbis_grim-zones.tsv`), and subtle glow-based lens flare. All off by default; zero Z reads.
//! Off = the same branches as before (every new block sits inside an `if` on its own switch).

/// Parameters shared with `native/retrorbis_grim_fx.cpp` (same order and size: 168 bytes).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FxParams {
    /// master switch: 0 = no pass (identity with the original)
    pub master: i32,
    pub bloom: i32,
    pub grade: i32,
    pub sharpen: i32,
    pub grain: i32,
    pub vignette: i32,
    /// 1 = effects only in the central 4:3 box (side bars untouched); 0 = full screen as before
    pub area43: i32,
    /// strength of the glow (0..1, screen)
    pub bloom_strength: f32,
    /// Bloom luminance threshold (0.5..0.98).
    pub bloom_threshold: f32,
    /// exposure in stops (-1..1)
    pub exposure: f32,
    /// S-curve contrast with fixed 0, 0.5, and 1 pivots (-0.5..1).
    pub contrast: f32,
    /// Saturation (0..2, 1 = neutral).
    pub saturation: f32,
    /// temperature (-1 cold .. 1 warm)
    pub warmth: f32,
    /// Adaptive sharpening strength (0..1).
    pub sharpen_amount: f32,
    /// grain (0..0.1)
    pub grain_amount: f32,
    /// vignette (0..1)
    pub vignette_amount: f32,
    /// Frame counter (grain seed), updated by the loader.
    pub frame: u32,
    // ---- Color group fields (appended so the first 68 bytes keep ABI layout compatibility) ----
    pub crt: i32,
    /// radial chromatic aberration (key `fx_ca`)
    pub ca: i32,
    /// grading for zone (key `fx_lut`)
    pub lut: i32,
    pub flare: i32,
    /// global grading preset (0 neutral filmic, 1 warm, 2 cold, 3 noir, 4 sepia): applies where the zones table has no row
    pub lut_preset: i32,
    /// written by the loader for F10: preset in use + 10 if it comes from the zones table, -1 = none
    pub lut_cur: i32,
    /// scanline (0..1)
    pub crt_amount: f32,
    /// vertical RGB line mask (0..1, 0 = off)
    pub crt_mask: f32,
    /// CRT curvature (0..0.15, 0 = off).
    pub crt_curve: f32,
    /// Chromatic aberration (0..1; 1 = 1% of box width at corners).
    pub ca_amount: f32,
    /// grain size in pixels (1..3)
    pub grain_size: f32,
    /// curve on the mid-tones (0..1)
    pub grain_mid: f32,
    /// Global per-zone grading strength (0..1).
    pub lut_strength: f32,
    /// Lens flare strength (0..1).
    pub flare_amount: f32,
    /// coefficients of the preset resolved for the current room: written by the loader every frame, not read from the toml
    pub lut_lift: [f32; 3],
    pub lut_gamma: [f32; 3],
    pub lut_gain: [f32; 3],
    /// Preset saturation already blended by strength.
    pub lut_sat: f32,
    /// Active Look index (0 = Original); UI label only, actual values live in sliders.
    pub look: i32,
    /// level of the Degauss 1 -> 0 (written by the loader every frame, not read from the toml)
    pub degauss: f32,
    /// PS1 1998 Demake Mode blend weight 0..1 (written per frame by loader, blended via Transition Speed, never saved to toml)
    pub demake: f32,
    /// Calavera Silver Screen Noir Mode blend weight 0..1 (written per frame by loader, blended via Transition Speed, never saved to toml)
    pub noir: f32,
}

/// Preset of the grading for zone: name, lift, gamma, gain, saturation. Curves our (no file `.cube`).
/// Grading formula (shader & twin): `g = clamp(c*(1+(gain-1)*pr) + lift*(1-c)); g = pow(g, 1/gamma); g = mix(luma(g), g, sat); c = mix(c, g, strength)`.
/// Tuned presets: cold (sat 1.10, lift blue 0.065), sepia (sat 0.32),
/// noir (slightly brighter gamma 0.82, gain 1.06, sat 0.25), while warm and neutral keep seamless room transitions.
/// Stronger presets and highlight protection: pr = 1 - smoothstep(0.75, 1, c), the gain tends to 1 towards white.
pub const LUT_PRESETS: [(&str, [f32; 3], [f32; 3], [f32; 3], f32); 6] = [
    ("neutro", [0.015, 0.015, 0.015], [1.0, 1.0, 1.0], [0.985, 0.985, 0.985], 1.0),
    ("caldo", [0.085, 0.040, 0.0], [0.92, 1.0, 1.08], [1.03, 1.0, 0.82], 1.20),
    ("freddo", [0.0, 0.030, 0.065], [1.06, 1.0, 0.94], [0.88, 0.98, 1.03], 1.10),
    ("noir", [0.0, 0.0, 0.0], [0.82, 0.82, 0.82], [1.06, 1.06, 1.06], 0.25),
    ("seppia", [0.080, 0.040, 0.0], [1.0, 1.0, 1.0], [1.0, 0.88, 0.60], 0.32),
    // Underwater seabed grading (Year 3): aqua shadows, cyan highlights, red absorption.
    ("acquamarina", [0.0, 0.040, 0.055], [1.05, 0.98, 0.95], [0.84, 1.02, 1.06], 1.08),
];

/// Rooms that were too white in playtests (he_0_dorws: light walls + 3 almost white lamps + warm zone 1.0 + glow):
/// Dedicated hot-room trim (exposure -0.12 EV, bloom x0.55, flare x0.5, halved warm grading, highlight shoulder).
pub const HOT_WHITE_ROOMS: &[&str] = &["he_0_dorws"];
pub fn is_hot_white_room(stem: &str) -> bool {
    HOT_WHITE_ROOMS.iter().any(|r| *r == stem)
}

/// Aquamarine preset index and Cinema Noir anti-doubling Look index.
pub const LUT_ACQUA: i32 = 5;
pub const LOOK_CINEMA_NOIR: i32 = 2;
/// the 10 rooms of the real seafloor (rows with the underwater dust, as nextgen::is_seafloor)
pub const SEAFLOOR_ROOMS: [&str; 10] = ["ac_0_cnvws", "cy_0_surla", "ea_0_widha", "ps_0_widha", "ps_1_barfg", "ps_2_subla", "ps_4_intro", "su_0_chews", "ul_bk_o", "ul_bk_p"];
pub fn is_seafloor_room(stem: &str) -> bool {
    let r = stem.to_ascii_lowercase();
    !r.is_empty() && SEAFLOOR_ROOMS.iter().any(|s| r.starts_with(s))
}
/// Degauss animation duration (frames) and decay curve 1 -> 0.
pub const DEGAUSS_FRAMES: u32 = 110;
pub fn degauss_level(frame: u32, at: u32) -> f32 {
    if at == u32::MAX {
        return 0.0;
    }
    let d = frame.wrapping_sub(at);
    if d >= DEGAUSS_FRAMES { 0.0 } else { 1.0 - d as f32 / DEGAUSS_FRAMES as f32 }
}

/// grace frames after the last Z draw of a room before it counts as `no scene` (ESC menu).
pub const SCENE_GRACE_FRAMES: u32 = 3;
/// Post-FX CRT curvature stays 0 (geometry curvature is owned exclusively by the unified CRT pass).
pub const NEW_CRT_CURVE: f32 = 0.0;

/// the effects pass starts only if the game drew the Z of a room less than `grace` frames ago.
/// `last` = last frame with a Z draw (u32::MAX = never); `frame` = current frame (wrapping counter).
pub fn scene_active(frame: u32, last: u32, grace: u32) -> bool {
    last != u32::MAX && frame.wrapping_sub(last) <= grace
}

/// Animated scenes where the engine draws characters and engine lights without a background Z quad.
/// (su_0 during the animation: 0 Z draws for ~1700 frames). Counts as a scene if the Z was already drawn in this room
/// (room_same) and the character light programs were used less than the grace frames ago (not true in the ESC menu).
pub fn scene_or_anim(frame: u32, last_z: u32, last_char: u32, room_same: bool, grace: u32) -> bool {
    scene_active(frame, last_z, grace) || (room_same && last_z != u32::MAX && scene_active(frame, last_char, grace))
}

/// Resolves a grading preset index from its name or numeric string.
pub fn lut_preset_index(v: &str) -> Option<i32> {
    let t = v.trim().trim_matches('"').to_ascii_lowercase();
    if let Some(i) = LUT_PRESETS.iter().position(|p| p.0 == t) {
        return Some(i as i32);
    }
    match t.as_str() {
        "neutral" | "neutro" => return Some(0),
        "warm" | "caldo" => return Some(1),
        "cold" | "freddo" => return Some(2),
        "noir" => return Some(3),
        "sepia" | "seppia" => return Some(4),
        _ => {}
    }
    match t.parse::<i32>() {
        Ok(i) if (0..LUT_PRESETS.len() as i32).contains(&i) => Some(i),
        _ => None,
    }
}

/// a recipe (`Look`): toml identifier, name in F10 and values of the `fx_*` keys (same as the toml). Recipes written by us.
pub struct Look {
    pub id: &'static str,
    pub name: &'static str,
    /// name shown in F10 when the overlay UI language is English (the toml stores `id`).
    pub name_en: &'static str,
    pub pairs: &'static [(&'static str, &'static str)],
}

/// 4 curated Looks: Original + Remaster HD (balanced default) + Cinema Noir + Dia de los Muertos;
/// retro-modern CRT enabled by default on the 3 active Looks (subtle curvature, RGB mask, phosphor grain, Degauss).
pub const LOOKS: &[Look] = &[
    Look {
        id: "originale",
        name: "Originale",
        name_en: "Original",
        pairs: &[
            ("fx", "false"),
            ("fx_bloom", "false"),
            ("fx_grade", "false"),
            ("fx_sharpen", "false"),
            ("fx_vignette", "false"),
            ("fx_grain", "false"),
            ("fx_crt", "false"),
            ("fx_ca", "false"),
            ("fx_lut", "false"),
            ("fx_flare", "false"),
            ("fx_bloom_strength", "0.20"),
            ("fx_bloom_threshold", "0.75"),
            ("fx_exposure", "0.00"),
            ("fx_contrast", "0.00"),
            ("fx_saturation", "1.00"),
            ("fx_warmth", "0.00"),
            ("fx_sharpen_amount", "0.25"),
            ("fx_vignette_amount", "0.30"),
            ("fx_grain_amount", "0.02"),
            ("fx_grain_size", "1.0"),
            ("fx_grain_mid", "0.00"),
            ("fx_crt_amount", "0.35"),
            ("fx_crt_mask", "0.00"),
            ("fx_crt_curve", "0.000"),
            ("fx_ca_amount", "0.30"),
            ("fx_lut_preset", "neutro"),
            ("fx_lut_strength", "0.80"),
            ("fx_flare_amount", "0.30"),
        ],
    },
    Look {
        id: "remaster_hd",
        name: "Remaster HD",
        name_en: "Remaster HD",
        pairs: &[
            ("fx", "true"),
            ("fx_bloom", "true"),
            ("fx_grade", "true"),
            ("fx_sharpen", "true"),
            ("fx_vignette", "true"),
            ("fx_grain", "true"),
            ("fx_crt", "true"),
            ("fx_ca", "true"),
            ("fx_lut", "true"),
            ("fx_flare", "true"),
            ("fx_bloom_strength", "0.22"),
            ("fx_bloom_threshold", "0.82"),
            ("fx_exposure", "0.00"),
            ("fx_contrast", "0.28"),   // +5% (0.265)
            ("fx_saturation", "1.06"),
            ("fx_warmth", "0.08"),
            ("fx_sharpen_amount", "0.30"),
            ("fx_vignette_amount", "0.24"),
            ("fx_grain_amount", "0.069"),   // grain tuned in playtests
            ("fx_grain_size", "1.5"),
            ("fx_grain_mid", "0.60"),
            ("fx_crt_amount", "0.22"),
            ("fx_crt_mask", "0.28"),
            ("fx_crt_curve", "0.025"),
            ("fx_ca_amount", "0.15"),
            ("fx_lut_preset", "neutro"),
            ("fx_lut_strength", "0.70"),
            ("fx_flare_amount", "0.30"),
        ],
    },
    Look {
        id: "cinema_noir",
        name: "Cinema Noir",
        name_en: "Cinema Noir",
        pairs: &[
            ("fx", "true"),
            ("fx_bloom", "true"),
            ("fx_grade", "true"),
            ("fx_sharpen", "true"),
            ("fx_vignette", "true"),
            ("fx_grain", "true"),
            ("fx_crt", "true"),
            ("fx_ca", "false"),
            ("fx_lut", "true"),
            ("fx_flare", "false"),
            ("fx_bloom_strength", "0.25"),
            ("fx_bloom_threshold", "0.78"),
            ("fx_exposure", "-0.05"),
            ("fx_contrast", "0.48"),   // +4% (0.46), noir anti-doubling unchanged
            ("fx_saturation", "0.20"),
            ("fx_warmth", "0.10"),
            ("fx_sharpen_amount", "0.30"),
            ("fx_vignette_amount", "0.42"),
            ("fx_grain_amount", "0.069"),   // grain tuned in playtests
            ("fx_grain_size", "1.5"),
            ("fx_grain_mid", "0.70"),
            ("fx_crt_amount", "0.22"),
            ("fx_crt_mask", "0.28"),
            ("fx_crt_curve", "0.025"),
            ("fx_ca_amount", "0.30"),
            ("fx_lut_preset", "noir"),
            ("fx_lut_strength", "0.80"),
            ("fx_flare_amount", "0.30"),
        ],
    },
    Look {
        id: "dia_de_los_muertos",
        name: "Dia de los Muertos",
        name_en: "Dia de los Muertos",
        pairs: &[
            ("fx", "true"),
            ("fx_bloom", "true"),
            ("fx_grade", "true"),
            ("fx_sharpen", "true"),
            ("fx_vignette", "true"),
            ("fx_grain", "true"),
            ("fx_crt", "true"),
            ("fx_ca", "false"),
            ("fx_lut", "true"),
            ("fx_flare", "true"),
            ("fx_bloom_strength", "0.40"),
            ("fx_bloom_threshold", "0.70"),
            ("fx_exposure", "0.05"),
            ("fx_contrast", "0.28"),
            ("fx_saturation", "1.60"),
            ("fx_warmth", "0.40"),
            ("fx_sharpen_amount", "0.35"),
            ("fx_vignette_amount", "0.25"),
            ("fx_grain_amount", "0.069"),   // grain tuned in playtests
            ("fx_grain_size", "1.5"),
            ("fx_grain_mid", "0.00"),
            ("fx_crt_amount", "0.22"),
            ("fx_crt_mask", "0.28"),
            ("fx_crt_curve", "0.025"),
            ("fx_ca_amount", "0.30"),
            ("fx_lut_preset", "caldo"),
            ("fx_lut_strength", "1.00"),
            ("fx_flare_amount", "0.45"),
        ],
    },
];

/// Resolves a Look index from its ID, display name, or numeric string.
pub fn look_index(v: &str) -> Option<i32> {
    let t = v.trim().trim_matches('"').to_ascii_lowercase();
    // Legacy Look IDs map cleanly to the closest current Look.
    let t = match t.as_str() {
        "remaster_pulito" | "cinema" | "crt_90" | "notte_blu" | "notte blu" => "remaster_hd".to_string(),
        "film_noir" => "cinema_noir".to_string(),
        // English name/id aliases (the saved id stays "originale")
        "original" => "originale".to_string(),
        _ => t,
    };
    if let Some(i) = LOOKS.iter().position(|l| l.id == t || l.name.to_ascii_lowercase() == t) {
        return Some(i as i32);
    }
    match t.parse::<i32>() {
        Ok(i) if (0..LOOKS.len() as i32).contains(&i) => Some(i),
        _ => None,
    }
}

/// Look name shown in F10: English for UI language 0 (en), Italian for 1 (it).
pub fn look_label(i: usize, lang: u32) -> &'static str {
    let l = &LOOKS[i.min(LOOKS.len() - 1)];
    if lang == 1 { l.name } else { l.name_en }
}

/// NUL-separated Look labels for `ImGui::Combo`, double-NUL terminated.
/// names follow the overlay UI language (`lang`: 0 = en, 1 = it).
pub fn look_items(lang: u32) -> Vec<u8> {
    let mut v = Vec::new();
    for (i, _) in LOOKS.iter().enumerate() {
        v.extend_from_slice(look_label(i, lang).as_bytes());
        v.push(0);
    }
    v.push(0);
    v
}

/// A row of the zones table: set prefix (`mo`, `ha`...), preset, strength.
#[derive(Debug, Clone, PartialEq)]
pub struct Zone {
    pub prefix: String,
    pub preset: i32,
    pub strength: f32,
}

/// Reads `retrorbis_grim-zones.tsv`: lines `prefix<TAB>preset<TAB>strength`, `#` = comment, empty lines ignored.
/// Invalid rows are skipped with warnings; out-of-range strengths are clamped with warnings.
pub fn parse_zones(text: &str) -> (Vec<Zone>, Vec<String>) {
    let mut out: Vec<Zone> = Vec::new();
    let mut warn = Vec::new();
    for (n, raw) in text.lines().enumerate() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let cols: Vec<&str> = line.split(|c: char| c == '\t' || c == ' ').filter(|c| !c.is_empty()).collect();
        if cols.len() < 2 {
            warn.push(format!("zones line {}: prefix and preset are required", n + 1));
            continue;
        }
        let prefix = cols[0].to_ascii_lowercase();
        if prefix.is_empty() || prefix.len() > 8 || !prefix.chars().all(|c| c.is_ascii_alphanumeric()) {
            warn.push(format!("zones line {}: prefix '{}' not valid", n + 1, cols[0]));
            continue;
        }
        let Some(preset) = lut_preset_index(cols[1]) else {
            warn.push(format!("zones line {}: preset '{}' unknown (neutro, caldo, freddo, noir, seppia)", n + 1, cols[1]));
            continue;
        };
        let mut strength = 1.0f32;
        if let Some(f) = cols.get(2) {
            match f.parse::<f32>() {
                Ok(x) if x.is_finite() => {
                    if !(0.0..=1.0).contains(&x) {
                        warn.push(format!("zones line {}: strength {} outside 0..1, clamped", n + 1, x));
                    }
                    strength = x.clamp(0.0, 1.0);
                }
                _ => {
                    warn.push(format!("zones line {}: strength '{}' is not a number", n + 1, f));
                    continue;
                }
            }
        }
        if out.iter().any(|z| z.prefix == prefix) {
            warn.push(format!("zones line {}: prefix '{}' repeated, the first line wins", n + 1, prefix));
            continue;
        }
        out.push(Zone { prefix, preset, strength });
    }
    (out, warn)
}

/// Prefix of the set from the stem of the background (`mo_0_ddtws` -> `mo`).
pub fn zone_prefix(stem: &str) -> String {
    stem.split('_').next().unwrap_or("").to_ascii_lowercase()
}

impl Default for FxParams {
    /// Default all-off state (`master = 0`). Turning on enables conservative bloom, grading, and sharpness,
    /// leaving grain and vignette off until explicitly enabled.
    fn default() -> Self {
        FxParams {
            master: 0,
            bloom: 1,
            grade: 1,
            sharpen: 1,
            grain: 0,
            vignette: 0,
            area43: 1,
            bloom_strength: 0.20,
            bloom_threshold: 0.78,
            exposure: 0.0,
            contrast: 0.10,
            saturation: 1.05,
            warmth: 0.0,
            sharpen_amount: 0.35,
            grain_amount: 0.02,
            vignette_amount: 0.25,
            frame: 0,
            crt: 0,
            ca: 0,
            lut: 0,
            flare: 0,
            lut_preset: 0,
            lut_cur: -1,
            crt_amount: 0.35,
            crt_mask: 0.0,
            crt_curve: 0.0,
            ca_amount: 0.30,
            grain_size: 1.0,
            grain_mid: 0.0,
            lut_strength: 1.00,
            flare_amount: 0.30,
            lut_lift: [0.0; 3],
            lut_gamma: [1.0; 3],
            lut_gain: [1.0; 3],
            lut_sat: 1.0,
            look: 0,
            degauss: 0.0,
            demake: 0.0,
            noir: 0.0,
        }
    }
}

/// Valid `[min, max]` bounds for every float key, matching F10 slider ranges.
pub const RANGES: &[(&str, f32, f32)] = &[
    ("fx_bloom_strength", 0.0, 1.0),
    ("fx_bloom_threshold", 0.5, 0.98),
    ("fx_exposure", -1.0, 1.0),
    ("fx_contrast", -0.5, 1.0),
    ("fx_saturation", 0.0, 2.0),
    ("fx_warmth", -1.0, 1.0),
    ("fx_sharpen_amount", 0.0, 1.0),
    ("fx_grain_amount", 0.0, 0.1),
    ("fx_vignette_amount", 0.0, 1.0),
    ("fx_crt_amount", 0.0, 1.0),
    ("fx_crt_mask", 0.0, 1.0),
    ("fx_crt_curve", 0.0, 0.15),
    ("fx_ca_amount", 0.0, 1.0),
    ("fx_grain_size", 1.0, 3.0),
    ("fx_grain_mid", 0.0, 1.0),
    ("fx_lut_strength", 0.0, 1.0),
    ("fx_flare_amount", 0.0, 1.0),
];

/// Returns a warning if a TOML float value was out of bounds and clamped.
pub fn range_warning(key: &str, v: &str) -> Option<String> {
    let (lo, hi) = range_of(key)?;
    let x = v.trim().parse::<f32>().ok()?;
    if x.is_nan() || x < lo || x > hi {
        Some(format!("{} = {} outside {}..{}, clamped to {}", key, v.trim(), lo, hi, clampf(key, x)))
    } else {
        None
    }
}

fn range_of(key: &str) -> Option<(f32, f32)> {
    RANGES.iter().find(|r| r.0 == key).map(|r| (r.1, r.2))
}

fn clampf(key: &str, v: f32) -> f32 {
    let (lo, hi) = range_of(key).unwrap_or((f32::MIN, f32::MAX));
    if v.is_nan() {
        lo
    } else {
        v.clamp(lo, hi)
    }
}

impl FxParams {
    /// True if the pass must run in this frame (needs the master switch and at least one effect on).
    pub fn active(&self) -> bool {
        self.demake > 0.001
            || self.noir > 0.001
            || (self.master != 0
                && (self.bloom != 0 || self.grade != 0 || self.sharpen != 0 || self.grain != 0 || self.vignette != 0 || self.crt != 0 || self.ca != 0 || self.lut != 0 || self.flare != 0))
    }

    /// Clamps every value to its range (after the toml or after the slider).
    pub fn clamped(mut self) -> Self {
        self.bloom_strength = clampf("fx_bloom_strength", self.bloom_strength);
        self.bloom_threshold = clampf("fx_bloom_threshold", self.bloom_threshold);
        self.exposure = clampf("fx_exposure", self.exposure);
        self.contrast = clampf("fx_contrast", self.contrast);
        self.saturation = clampf("fx_saturation", self.saturation);
        self.warmth = clampf("fx_warmth", self.warmth);
        self.sharpen_amount = clampf("fx_sharpen_amount", self.sharpen_amount);
        self.grain_amount = clampf("fx_grain_amount", self.grain_amount);
        self.vignette_amount = clampf("fx_vignette_amount", self.vignette_amount);
        self.crt_amount = clampf("fx_crt_amount", self.crt_amount);
        self.crt_mask = clampf("fx_crt_mask", self.crt_mask);
        self.crt_curve = clampf("fx_crt_curve", self.crt_curve);
        self.ca_amount = clampf("fx_ca_amount", self.ca_amount);
        self.grain_size = clampf("fx_grain_size", self.grain_size);
        self.grain_mid = clampf("fx_grain_mid", self.grain_mid);
        self.lut_strength = clampf("fx_lut_strength", self.lut_strength);
        self.flare_amount = clampf("fx_flare_amount", self.flare_amount);
        self.lut_preset = self.lut_preset.clamp(0, LUT_PRESETS.len() as i32 - 1);
        self.look = self.look.clamp(0, LOOKS.len() as i32 - 1);
        for f in [&mut self.master, &mut self.bloom, &mut self.grade, &mut self.sharpen, &mut self.grain, &mut self.vignette, &mut self.area43, &mut self.crt, &mut self.ca, &mut self.lut, &mut self.flare] {
            *f = (*f != 0) as i32;
        }
        self
    }

    /// Applies one TOML key: `Ok(true)` = recognized FX key, `Ok(false)` = not an FX key,
    /// `Err` = invalid FX value (previous value preserved).
    pub fn set_key(&mut self, k: &str, v: &str) -> Result<bool, String> {
        let b = |v: &str| -> Result<i32, String> {
            match v.to_ascii_lowercase().as_str() {
                "true" | "1" | "yes" | "on" => Ok(1),
                "false" | "0" | "no" | "off" => Ok(0),
                _ => Err(format!("'{}' is not a boolean", v)),
            }
        };
        let f = |v: &str| -> Result<f32, String> { v.parse::<f32>().map_err(|_| format!("'{}' is not a number", v)) };
        match k {
            "fx" => self.master = b(v)?,
            "fx_bloom" => self.bloom = b(v)?,
            "fx_grade" => self.grade = b(v)?,
            "fx_sharpen" => self.sharpen = b(v)?,
            "fx_grain" => self.grain = b(v)?,
            "fx_vignette" => self.vignette = b(v)?,
            "fx_area_43" => self.area43 = b(v)?,
            "fx_bloom_strength" => self.bloom_strength = clampf(k, f(v)?),
            "fx_bloom_threshold" => self.bloom_threshold = clampf(k, f(v)?),
            "fx_exposure" => self.exposure = clampf(k, f(v)?),
            "fx_contrast" => self.contrast = clampf(k, f(v)?),
            "fx_saturation" => self.saturation = clampf(k, f(v)?),
            "fx_warmth" => self.warmth = clampf(k, f(v)?),
            "fx_sharpen_amount" => self.sharpen_amount = clampf(k, f(v)?),
            "fx_grain_amount" => self.grain_amount = clampf(k, f(v)?),
            "fx_vignette_amount" => self.vignette_amount = clampf(k, f(v)?),
            "fx_crt" => self.crt = b(v)?,
            "fx_crt_amount" => self.crt_amount = clampf(k, f(v)?),
            "fx_crt_mask" => self.crt_mask = clampf(k, f(v)?),
            "fx_crt_curve" => self.crt_curve = clampf(k, f(v)?),
            "fx_ca" => self.ca = b(v)?,
            "fx_ca_amount" => self.ca_amount = clampf(k, f(v)?),
            "fx_grain_size" => self.grain_size = clampf(k, f(v)?),
            "fx_grain_mid" => self.grain_mid = clampf(k, f(v)?),
            "fx_lut" => self.lut = b(v)?,
            "fx_lut_preset" => self.lut_preset = lut_preset_index(v).ok_or_else(|| format!("'{}' is not a preset (neutro, caldo, freddo, noir, seppia or 0..4)", v))?,
            "fx_lut_strength" => self.lut_strength = clampf(k, f(v)?),
            "fx_flare" => self.flare = b(v)?,
            "fx_look" => self.look = look_index(v).ok_or_else(|| format!("'{}' is not a Look (originale, remaster_hd, cinema_noir, dia_de_los_muertos or 0..3)", v))?,
            "fx_flare_amount" => self.flare_amount = clampf(k, f(v)?),
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// Key/value pairs written back to TOML on Save.
    pub fn toml_pairs(&self) -> Vec<(&'static str, String)> {
        let b = |x: i32| if x != 0 { "true".to_string() } else { "false".to_string() };
        let f = |x: f32| format!("{:.3}", x);
        vec![
            ("fx", b(self.master)),
            ("fx_bloom", b(self.bloom)),
            ("fx_bloom_strength", f(self.bloom_strength)),
            ("fx_bloom_threshold", f(self.bloom_threshold)),
            ("fx_grade", b(self.grade)),
            ("fx_exposure", f(self.exposure)),
            ("fx_contrast", f(self.contrast)),
            ("fx_saturation", f(self.saturation)),
            ("fx_warmth", f(self.warmth)),
            ("fx_sharpen", b(self.sharpen)),
            ("fx_sharpen_amount", f(self.sharpen_amount)),
            ("fx_grain", b(self.grain)),
            ("fx_grain_amount", f(self.grain_amount)),
            ("fx_vignette", b(self.vignette)),
            ("fx_vignette_amount", f(self.vignette_amount)),
            ("fx_area_43", b(self.area43)),
            ("fx_grain_size", f(self.grain_size)),
            ("fx_grain_mid", f(self.grain_mid)),
            ("fx_crt", b(self.crt)),
            ("fx_crt_amount", f(self.crt_amount)),
            ("fx_crt_mask", f(self.crt_mask)),
            ("fx_crt_curve", f(self.crt_curve)),
            ("fx_ca", b(self.ca)),
            ("fx_ca_amount", f(self.ca_amount)),
            ("fx_lut", b(self.lut)),
            ("fx_lut_preset", LUT_PRESETS[self.lut_preset.clamp(0, LUT_PRESETS.len() as i32 - 1) as usize].0.to_string()),
            ("fx_lut_strength", f(self.lut_strength)),
            ("fx_flare", b(self.flare)),
            ("fx_flare_amount", f(self.flare_amount)),
            ("fx_look", LOOKS[self.look.clamp(0, LOOKS.len() as i32 - 1) as usize].id.to_string()),
        ]
    }

    /// Applies Look `idx`: sets all Image, Retro, and Color switches/sliders from the Look recipe
    /// (validated via `set_key`). Preserves `area43`, `frame`, and `lut_cur`. Active Looks enable `fx` and
    /// `fx_lut` so per-zone grading stays active; Original turns all FX off.
    pub fn apply_look(&mut self, idx: i32) {
        let i = idx.clamp(0, LOOKS.len() as i32 - 1) as usize;
        let mut n = FxParams { area43: self.area43, frame: self.frame, lut_cur: self.lut_cur, ..FxParams::default() };
        for (k, v) in LOOKS[i].pairs {
            let _ = n.set_key(k, v);
        }
        n.look = i as i32;
        *self = n.clamped();
    }

    /// a single CRT. F5 and the F10 checkbox are the same state (fx.crt): on = effects CRT + CRT/glass 16:9 together
    pub fn crt_unified_on(&self) -> bool {
        self.master != 0 && self.crt != 0
    }

    /// F5 unified CRT toggle: toggles only CRT while keeping film grain (`fx_grain`) independent.
    pub fn toggle_crt(&mut self) -> bool {
        self.crt = if self.crt != 0 { 0 } else { 1 };
        self.crt != 0
    }

    /// Applies highlight trim for over-bright rooms after `resolve_lut`; other rooms stay untouched.
    pub fn hot_room_trim(&mut self, stem: &str) -> bool {
        if !is_hot_white_room(stem) {
            return false;
        }
        self.exposure -= 0.12;
        self.bloom_strength *= 0.55;
        self.flare_amount *= 0.5;
        for ch in 0..3 {
            self.lut_lift[ch] *= 0.5;
            self.lut_gain[ch] = (1.0 + (self.lut_gain[ch] - 1.0) * 0.5).min(1.0);
            self.lut_gamma[ch] *= 0.95;   // shoulder: mid-tones and lights a little lower (pow 1/gamma)
        }
        self.lut_sat = 1.0 + (self.lut_sat - 1.0) * 0.5;
        true
    }

    /// Resolves the grading for the room: zones table row if there is one, otherwise preset and global strengths.
    /// Writes the coefficients (already mixed with the strengths: lift*strength, gamma and gain towards 1, saturation towards 1) and `lut_cur`.
    pub fn resolve_lut(&mut self, stem: &str, zones: &[Zone]) {
        let pre = zone_prefix(stem);
        let (preset, strength, from_table) = match zones.iter().find(|z| !pre.is_empty() && z.prefix == pre) {
            Some(z) => (z.preset, z.strength * self.lut_strength, true),
            None => (self.lut_preset, self.lut_strength, false),
        };
        // seafloor = dedicated aquamarine (wins over the zones table)
        let (preset, strength, from_table) = if is_seafloor_room(stem) { (LUT_ACQUA, (self.lut_strength + 0.15).clamp(0.6, 1.0), true) } else { (preset, strength, from_table) };
        let i = preset.clamp(0, LUT_PRESETS.len() as i32 - 1) as usize;
        let (_, lift, gamma, gain, sat) = LUT_PRESETS[i];
        let s = strength.clamp(0.0, 1.0);
        for ch in 0..3 {
            self.lut_lift[ch] = lift[ch] * s;
            self.lut_gamma[ch] = 1.0 + (gamma[ch] - 1.0) * s;
            self.lut_gain[ch] = 1.0 + (gain[ch] - 1.0) * s;
        }
        self.lut_sat = 1.0 + (sat - 1.0) * s;
        // noir anti-doubling: Cinema Noir on a zone that is already noir = halved curve and lifted blacks (never full black)
        if self.look == LOOK_CINEMA_NOIR && i == 3 {
            for ch in 0..3 {
                self.lut_lift[ch] += 0.035 * s;
                self.lut_gamma[ch] = 1.0 + (self.lut_gamma[ch] - 1.0) * 0.5;
                self.lut_gain[ch] = 1.0 + (self.lut_gain[ch] - 1.0) * 0.5;
            }
        }
        self.lut_cur = i as i32 + if from_table { 10 } else { 0 };
    }
}

/// box of the game inside the window (x, y, width, height; origin at the bottom left as glScissor).
/// The Remastered draws the 4:3 image at the centre and fills the rest with decorative bands (tester log: scene 1440x1080
/// inside a 1920x1080 window). A window wider than 4:3: bands on the right and on the left; taller: top and bottom.
/// Must match `area43()` in `native/retrorbis_grim_fx.cpp` (verified by `area_43_cases` and the offline Python twin).
pub fn area_43(w: i32, h: i32) -> (i32, i32, i32, i32) {
    if w <= 0 || h <= 0 {
        return (0, 0, w.max(0), h.max(0));
    }
    let (w64, h64) = (w as i64, h as i64);
    if w64 * 3 > h64 * 4 {
        let gw = ((h64 * 4 + 1) / 3).min(w64) as i32;
        ((w - gw) / 2, 0, gw, h)
    } else if w64 * 3 < h64 * 4 {
        let gh = ((w64 * 3 + 2) / 4).min(h64) as i32;
        (0, (h - gh) / 2, w, gh)
    } else {
        (0, 0, w, h)
    }
}

// ------------------------------------------------------------------ GLSL 330 core shaders
// Strings are NUL-terminated so they can be passed directly to glShaderSource from C++.

/// Vertex shader: one full-screen triangle from gl_VertexID (no vertex buffer).
pub const VS: &str = "#version 330 core
out vec2 v_uv;
void main() {
    vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
    v_uv = p;
    gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}
\0";

/// Bloom pass 1: 1/4-res downsample (4 bilinear taps = 4x4 box) with soft luminance threshold.
pub const FS_BRIGHT: &str = "#version 330 core
in vec2 v_uv;
out vec4 o;
uniform sampler2D u_src;
uniform vec2 u_texel;      // 1 / full-res source dimensions
uniform float u_threshold;
uniform vec4 u_rect;       // box of the game in uv (x0, y0, x1, y1); outside it nothing glows
void main() {
    vec3 c = texture(u_src, v_uv + u_texel * vec2(-1.0, -1.0)).rgb
           + texture(u_src, v_uv + u_texel * vec2( 1.0, -1.0)).rgb
           + texture(u_src, v_uv + u_texel * vec2(-1.0,  1.0)).rgb
           + texture(u_src, v_uv + u_texel * vec2( 1.0,  1.0)).rgb;
    c *= 0.25;
    float l = dot(c, vec3(0.2126, 0.7152, 0.0722));
    float knee = 0.08;
    float soft = clamp(l - u_threshold + knee, 0.0, 2.0 * knee);
    soft = soft * soft / (4.0 * knee);
    float w = max(soft, l - u_threshold) / max(l, 1e-4);
    vec2 in2 = step(u_rect.xy, v_uv) * step(v_uv, u_rect.zw);
    o = vec4(c * w * (in2.x * in2.y), 1.0);
}
\0";

/// Bloom pass 2/3: separable 9-tap Gaussian blur using 5 bilinear fetches.
pub const FS_BLUR: &str = "#version 330 core
in vec2 v_uv;
out vec4 o;
uniform sampler2D u_src;
uniform vec2 u_dir;        // (1/w, 0) or (0, 1/h) of the reduced texture
void main() {
    vec3 c = texture(u_src, v_uv).rgb * 0.2270270270;
    c += texture(u_src, v_uv + u_dir * 1.3846153846).rgb * 0.3162162162;
    c += texture(u_src, v_uv - u_dir * 1.3846153846).rgb * 0.3162162162;
    c += texture(u_src, v_uv + u_dir * 3.2307692308).rgb * 0.0702702703;
    c += texture(u_src, v_uv - u_dir * 3.2307692308).rgb * 0.0702702703;
    o = vec4(c, 1.0);
}
\0";

/// Final composite pass to backbuffer: adaptive sharpen, screen bloom, grading, vignette, grain.
/// Pure black sidebars remain pure black (multiplicative / zero-preserving ops only).
pub const FS_COMPOSITE: &str = "#version 330 core
in vec2 v_uv;
out vec4 o;
uniform sampler2D u_scene;
uniform sampler2D u_bloom;
uniform vec2 u_texel;      // 1 / frame dimensions
uniform vec2 u_size;       // frame dimensions in pixels
uniform vec4 u_on;         // bloom, grade, sharpen, vignette (0/1)
uniform float u_grain_on;
uniform float u_bloom_strength;
uniform float u_exposure;
uniform float u_contrast;
uniform float u_saturation;
uniform float u_warmth;
uniform float u_sharpen;
uniform float u_grain;
uniform float u_vignette;
uniform float u_frame;
uniform vec4 u_rect;       // 4:3 game box in UV (x0, y0, x1, y1); neighbor taps clamp inside
uniform vec4 u_on2;        // CRT, chromatic aberration, per-zone grading, lens flare (0/1)
uniform vec4 u_crt;        // scanlines, mask, curvature, integer scanline period in px
uniform float u_degauss;   // Degauss 1 -> 0
uniform vec2 u_rpx;        // origin of the box in pixels (x, y) for rows and mask
uniform float u_ca;
uniform vec2 u_grain2;     // grain size in px, midtone curve
uniform vec3 u_lut_lift;
uniform vec3 u_lut_gamma;
uniform vec3 u_lut_gain;
uniform float u_lut_sat;
uniform float u_flare;
uniform float u_demake;    // PS1 1998 Demake Mode 0..1
uniform float u_noir;      // Calavera Silver Screen Noir Mode 0..1
const vec3 LUMA = vec3(0.2126, 0.7152, 0.0722);
float hash12(vec2 p) {
    vec3 p3 = fract(vec3(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}
vec3 at(vec2 uv) { return texture(u_scene, clamp(uv, u_rect.xy + 0.5 * u_texel, u_rect.zw - 0.5 * u_texel)).rgb; }
void main() {
    vec2 uv = v_uv;
    bool curved = false;
    vec2 rs = max(u_rect.zw - u_rect.xy, vec2(1e-4));
    vec2 cc = 0.5 * (u_rect.xy + u_rect.zw);
    if (u_on2.x > 0.5 && u_crt.z > 0.0) {
        // Curvature inside game box: outside the curved bezel is black (sidebars stay outside scissor).
        vec2 q = (uv - u_rect.xy) / rs - 0.5;
        q *= 1.0 + u_crt.z * dot(q, q) * 4.0;
        if (abs(q.x) > 0.5 || abs(q.y) > 0.5) { o = vec4(0.0, 0.0, 0.0, 1.0); return; }
        uv = u_rect.xy + (q + 0.5) * rs;
        curved = true;
    }
    if (u_on2.x > 0.5 && u_degauss > 0.0) {
        // Degauss: damped radial wave + horizontal shimmer.
        float dg = u_degauss * u_degauss;
        vec2 dq = uv - cc;
        float rr0 = length(dq / rs);
        uv += dq * (0.012 * dg * sin(rr0 * 26.0 - u_degauss * 40.0));
        uv.x += 0.004 * dg * rs.x * sin(uv.y * 90.0 + u_degauss * 55.0);
        curved = true;
    }
    // Curvature taps near the box border stay clamped inside via `at()` (never sample sidebars).
    vec3 c = curved ? at(uv) : texture(u_scene, uv).rgb;
    if (u_demake > 0.001) {
        // PS1 1998 Demake Mode (320x240 virtual grid, subtle jitter, 15-bit RGB555 + 4x4 Bayer ordered dithering)
        vec2 luv = clamp((uv - u_rect.xy) / rs, vec2(0.0), vec2(1.0));
        vec2 grid = vec2(320.0, 240.0);
        float row = floor(luv.y * grid.y);
        float jx = (sin(row * 1.7 + u_frame * 0.45) * 0.25 + (hash12(vec2(row, floor(u_frame * 0.5))) - 0.5) * 0.20) * u_demake;
        vec2 pcell = floor(luv * grid + vec2(jx, 0.0));
        vec2 q_uv = u_rect.xy + ((pcell + 0.5) / grid) * rs;
        vec3 dc = at(q_uv);
        dc = clamp((dc - 0.5) * 1.08 + 0.5, 0.0, 1.0);
        int bx = int(mod(pcell.x, 4.0));
        int by = int(mod(pcell.y, 4.0));
        int bidx = (by & 3) * 4 + (bx & 3);
        const float BAYER[16] = float[16](
             0.0,  8.0,  2.0, 10.0,
            12.0,  4.0, 14.0,  6.0,
             3.0, 11.0,  1.0,  9.0,
            15.0,  7.0, 13.0,  5.0
        );
        float dither = (BAYER[bidx] / 16.0 - 0.5) / 31.0;
        dc = clamp(floor((dc + dither) * 31.0 + 0.5) / 31.0, 0.0, 1.0);
        c = mix(c, dc, u_demake);
    }
    if (u_on2.y > 0.5 && u_ca > 0.0) {
        // Radial chromatic aberration: red outward, blue inward, clamped inside box.
        vec2 off = (uv - cc) * (u_ca * 0.02);
        c.r = at(uv + off).r;
        c.b = at(uv - off).b;
    }
    if (u_on.z > 0.5 && u_sharpen > 0.0) {
        vec3 n = at(uv + vec2(0.0, -u_texel.y));
        vec3 s = at(uv + vec2(0.0,  u_texel.y));
        vec3 w = at(uv + vec2(-u_texel.x, 0.0));
        vec3 e = at(uv + vec2( u_texel.x, 0.0));
        vec3 mn = min(c, min(min(n, s), min(w, e)));
        vec3 mx = max(c, max(max(n, s), max(w, e)));
        vec3 blur = (n + s + w + e) * 0.25;
        float range = dot(mx - mn, LUMA);
        float adapt = 1.0 - smoothstep(0.15, 0.60, range);
        c = clamp(c + (c - blur) * (u_sharpen * 1.5 * adapt), mn, mx);
    }
    if (u_on.x > 0.5 && u_bloom_strength > 0.0) {
        // Pure black 4:3 sidebars do not receive bloom bleed.
        float keep = smoothstep(0.0, 2.0 / 255.0, max(c.r, max(c.g, c.b)));
        vec3 b = texture(u_bloom, uv).rgb * (u_bloom_strength * keep);
        c = 1.0 - (1.0 - c) * (1.0 - clamp(b, 0.0, 1.0));
    }
    if (u_on2.w > 0.5 && u_flare > 0.0) {
        // Subtle lens flare: 3 tinted mirrored bloom reflections across box center (screen blend).
        float keepf = smoothstep(0.0, 2.0 / 255.0, max(c.r, max(c.g, c.b)));
        vec3 f = vec3(0.0);
        vec2 d = cc - uv;
        vec2 s1 = uv + d * 2.0;   // specular
        vec2 s2 = uv + d * 1.45;
        vec2 s3 = uv + d * 2.6;
        f += texture(u_bloom, s1).rgb * vec3(1.00, 0.78, 0.50) * (1.0 - smoothstep(0.25, 0.75, length((s1 - cc) / rs)));
        f += texture(u_bloom, s2).rgb * vec3(0.55, 0.75, 1.00) * (1.0 - smoothstep(0.25, 0.75, length((s2 - cc) / rs))) * 0.7;
        f += texture(u_bloom, s3).rgb * vec3(0.85, 0.60, 1.00) * (1.0 - smoothstep(0.25, 0.75, length((s3 - cc) / rs))) * 0.5;
        f *= u_flare * 0.8 * keepf;
        c = 1.0 - (1.0 - c) * (1.0 - clamp(f, 0.0, 1.0));
    }
    if (u_on.y > 0.5) {
        c *= exp2(u_exposure);
        c *= vec3(1.0 + 0.06 * u_warmth, 1.0, 1.0 - 0.06 * u_warmth);
        c = clamp(c, 0.0, 1.0);
        float l = dot(c, LUMA);
        c = max(mix(vec3(l), c, u_saturation), 0.0);
        c = clamp(c, 0.0, 1.0);
        c = c + u_contrast * (smoothstep(0.0, 1.0, c) - c);
    }
    if (u_on2.z > 0.5) {
        // Per-zone grading: preset coefficients pre-blended with strength by loader (0 = identity).
        vec3 pr = 1.0 - smoothstep(vec3(0.75), vec3(1.0), c);   // highlight protection: the gain tends to 1 towards white
        vec3 g = clamp(c * (vec3(1.0) + (u_lut_gain - vec3(1.0)) * pr) + u_lut_lift * (1.0 - c), 0.0, 1.0);
        g = pow(g, 1.0 / max(u_lut_gamma, vec3(0.05)));
        float lg = dot(g, LUMA);
        c = clamp(mix(vec3(lg), g, u_lut_sat), 0.0, 1.0);
    }
    if (u_noir > 0.001) {
        // Calavera Silver Screen Noir: 1940s high-contrast silver-halide monochrome with warm shadow tint and fine film grain
        float nl = dot(c, vec3(0.299, 0.587, 0.114));
        float lift = pow(clamp(nl * 1.06 + 0.012, 0.0, 1.0), 0.93);
        float sc = clamp(smoothstep(0.045, 0.945, lift) * 0.68 + lift * 0.36, 0.0, 1.0);
        sc = clamp((sc - 0.49) * 1.15 + 0.50, 0.0, 1.0);
        vec3 tint = mix(vec3(0.95, 0.92, 0.87), vec3(1.03, 1.02, 0.99), sc);
        vec3 nc = clamp(vec3(sc) * tint, 0.0, 1.0);
        float fg = (hash12(floor(gl_FragCoord.xy * 0.5) + vec2(u_frame * 1.37, u_frame * 0.73)) - 0.5) * 0.055;
        nc = clamp(nc + fg * smoothstep(0.0, 0.08, sc), 0.0, 1.0);
        vec2 nd = ((uv - cc) / rs) * vec2(rs.x * u_size.x / max(rs.y * u_size.y, 1.0), 1.0);
        nc *= 1.0 - 0.24 * smoothstep(0.55, 1.15, length(nd));
        c = mix(c, nc, u_noir);
    }
    if (u_on.w > 0.5 && u_vignette > 0.0) {
        vec2 d = ((uv - 0.5 * (u_rect.xy + u_rect.zw)) / rs) * vec2(rs.x * u_size.x / max(rs.y * u_size.y, 1.0), 1.0);
        float r = length(d) / 0.9;
        c *= 1.0 - u_vignette * smoothstep(0.45, 1.05, r);
    }
    if (u_on2.x > 0.5) {
        // Scanlines with integer pixel period (no moire) and column RGB shadow mask.
        vec2 pp = gl_FragCoord.xy - u_rpx;
        if (u_crt.x > 0.0) {
            // phase 0 = dark line, the others light (also with the minimum period of 2 px)
            float t = mod(floor(pp.y), u_crt.w) / u_crt.w;
            float beam = 0.5 - 0.5 * cos(6.28318531 * t);
            c *= (1.0 - u_crt.x * 0.6 * (1.0 - beam)) * (1.0 + 0.2 * u_crt.x);
        }
        if (u_crt.y > 0.0) {
            // staggered-slot RGB mask, radial (more light towards the corners) + phosphor grain coordinated with the triad
            float k = mod(floor(pp.x) + (mod(floor(pp.y / 3.0), 2.0) > 0.5 ? 1.0 : 0.0), 3.0);
            vec3 m = vec3(k < 0.5 ? 1.0 : 0.0, (k > 0.5 && k < 1.5) ? 1.0 : 0.0, k > 1.5 ? 1.0 : 0.0);
            vec2 rq = (uv - cc) / rs;
            float rad = 1.0 - 0.45 * clamp(dot(rq, rq) * 2.0, 0.0, 1.0);
            float ph = 0.93 + 0.07 * hash12(floor(pp / 3.0) + vec2(u_frame * 0.37, u_frame * 0.11));
            c *= mix(vec3(1.0), (vec3(0.72) + 0.56 * m) * 1.08 * ph, u_crt.y * rad);
        }
        if (u_degauss > 0.0) {
            // Degauss: colour rings that scroll and fade out
            float ph2 = length((uv - cc) / rs) * 14.0 - u_degauss * 30.0;
            c = max(c * (1.0 + 0.35 * u_degauss * vec3(sin(ph2), sin(ph2 + 2.094), sin(ph2 + 4.189))), vec3(0.0));
        }
    }
    if (u_grain_on > 0.5 && u_grain > 0.0) {
        float l = dot(c, LUMA);
        vec2 gp = gl_FragCoord.xy;
        if (u_grain2.x > 1.0) gp = floor(gl_FragCoord.xy / u_grain2.x) + 0.5;
        float g = hash12(gp + vec2(u_frame * 37.0, u_frame * 17.0)) - 0.5;
        float wl = smoothstep(0.0, 0.05, l);
        if (u_grain2.y > 0.0) wl = mix(wl, clamp(4.0 * l * (1.0 - l), 0.0, 1.0), u_grain2.y);
        c += g * u_grain * wl;
    }
    o = vec4(clamp(c, 0.0, 1.0), 1.0);
}
\0";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_matches_cpp() {
        // retrorbis_grim_fx.h: 7 int + 9 float + 1 unsigned = 68 byte + 6 int + 8 float + 10 float = 164 byte
        assert_eq!(std::mem::size_of::<FxParams>(), 180);
        assert_eq!(std::mem::offset_of!(FxParams, frame), 64, "first 68 bytes keep ABI layout");
        assert_eq!(std::mem::offset_of!(FxParams, crt), 68);
        assert_eq!(std::mem::offset_of!(FxParams, crt_amount), 92);
        assert_eq!(std::mem::offset_of!(FxParams, lut_lift), 124);
        assert_eq!(std::mem::offset_of!(FxParams, lut_sat), 160);
        assert_eq!(std::mem::offset_of!(FxParams, look), 164);
        assert_eq!(std::mem::align_of::<FxParams>(), 4);
    }

    #[test]
    fn default_is_off() {
        let p = FxParams::default();
        assert_eq!(p.master, 0);
        assert!(!p.active(), "default has no active pass");
        let mut q = p;
        q.master = 1;
        assert!(q.active());
        q.bloom = 0;
        q.grade = 0;
        q.sharpen = 0;
        assert!(!q.active(), "master on with no effects still skips pass");
    }

    #[test]
    fn keys_and_clamp() {
        let mut p = FxParams::default();
        assert_eq!(p.set_key("fx", "true"), Ok(true));
        assert_eq!(p.master, 1);
        assert_eq!(p.set_key("fx_exposure", "5"), Ok(true));
        assert_eq!(p.exposure, 1.0);
        assert_eq!(p.set_key("fx_grain_amount", "-3"), Ok(true));
        assert_eq!(p.grain_amount, 0.0);
        assert!(p.set_key("fx_bloom", "forse").is_err());
        assert_eq!(p.bloom, 1, "invalid value keeps previous");
        assert_eq!(p.set_key("hd_images", "true"), Ok(false));
        let mut n = FxParams::default();
        n.saturation = f32::NAN;
        n.vignette = 7;
        let n = n.clamped();
        assert_eq!(n.saturation, 0.0);
        assert_eq!(n.vignette, 1);
    }

    #[test]
    fn area_43_cases() {
        // window 16:9 of the log of the tester: scene 1440x1080 to the center, bands from 240 px
        assert_eq!(area_43(1920, 1080), (240, 0, 1440, 1080));
        assert_eq!(area_43(2560, 1440), (320, 0, 1920, 1440));
        assert_eq!(area_43(3440, 1440), (760, 0, 1920, 1440));
        assert_eq!(area_43(1366, 768), (171, 0, 1024, 768));
        assert_eq!(area_43(1600, 1200), (0, 0, 1600, 1200), "exact 4:3 uses full screen");
        assert_eq!(area_43(1280, 1024), (0, 32, 1280, 960), "5:4 adds top/bottom letterbox");
        assert_eq!(area_43(0, 0), (0, 0, 0, 0));
        for (w, h) in [(1920, 1080), (1366, 768), (1280, 1024), (800, 600), (5120, 1440)] {
            let (x, y, gw, gh) = area_43(w, h);
            assert!(x >= 0 && y >= 0 && x + gw <= w && y + gh <= h);
            assert!(((gw as f64 / gh as f64) - 4.0 / 3.0).abs() < 0.01, "{}x{}", w, h);
        }
    }

    #[test]
    fn area43_default_on_and_key() {
        let mut p = FxParams::default();
        assert_eq!(p.area43, 1, "default restricts FX to 4:3 box");
        assert_eq!(p.set_key("fx_area_43", "false"), Ok(true));
        assert_eq!(p.area43, 0);
        assert!(!FxParams { master: 0, ..p }.active(), "area43 alone does not activate pass");
        // Bloom and sharpening taps stay strictly inside the 4:3 box.
        assert!(FS_BRIGHT.contains("uniform vec4 u_rect") && FS_BRIGHT.contains("step(u_rect.xy, v_uv)"));
        assert!(FS_COMPOSITE.contains("clamp(uv, u_rect.xy"));
    }

    #[test]
    fn toml_roundtrip() {
        let mut p = FxParams::default();
        p.master = 1;
        p.warmth = -0.25;
        p.grain = 1;
        let mut q = FxParams::default();
        for (k, v) in p.toml_pairs() {
            assert_eq!(q.set_key(k, &v), Ok(true), "{}", k);
        }
        assert_eq!(p, q);
        assert_eq!(p.toml_pairs().len(), 30);
        // the new keys are written and read back
        let mut p = FxParams::default();
        p.master = 1;
        p.crt = 1;
        p.crt_curve = 0.08;
        p.ca = 1;
        p.lut = 1;
        p.lut_preset = 3;
        p.flare = 1;
        p.grain_size = 2.0;
        p.grain_mid = 0.5;
        let mut q = FxParams::default();
        for (k, v) in p.toml_pairs() {
            assert_eq!(q.set_key(k, &v), Ok(true), "{}", k);
        }
        assert_eq!(p, q);
        assert!(p.toml_pairs().iter().any(|(k, v)| *k == "fx_lut_preset" && v == "noir"));
    }

    #[test]
    fn colour_group_default_off_and_keys() {
        let d = FxParams::default();
        assert_eq!((d.crt, d.ca, d.lut, d.flare), (0, 0, 0, 0), "color group off by default");
        assert_eq!((d.grain_size, d.grain_mid), (1.0, 0.0), "default grain settings");
        // one new effect on is enough for the pass (with the master switch)
        let only = FxParams { master: 1, bloom: 0, grade: 0, sharpen: 0, ..d };
        assert!(!only.active());
        for f in 0..4 {
            let mut q = only;
            match f {
                0 => q.crt = 1,
                1 => q.ca = 1,
                2 => q.lut = 1,
                _ => q.flare = 1,
            }
            assert!(q.active(), "effect {}", f);
            assert!(!FxParams { master: 0, ..q }.active(), "master off skips pass");
        }
        let mut p = FxParams::default();
        assert_eq!(p.set_key("fx_crt_curve", "0.9"), Ok(true));
        assert_eq!(p.crt_curve, 0.15);
        assert_eq!(p.set_key("fx_grain_size", "0"), Ok(true));
        assert_eq!(p.grain_size, 1.0);
        assert_eq!(p.set_key("fx_lut_preset", "caldo"), Ok(true));
        assert_eq!(p.lut_preset, 1);
        assert_eq!(p.set_key("fx_lut_preset", "4"), Ok(true));
        assert_eq!(p.lut_preset, 4);
        assert!(p.set_key("fx_lut_preset", "viola").is_err());
        assert_eq!(p.lut_preset, 4, "invalid preset keeps previous");
        assert!(p.set_key("fx_ca", "forse").is_err());
        assert!(range_warning("fx_crt_curve", "0.9").unwrap().contains("0.15"));
        assert!(range_warning("fx_crt_curve", "0.1").is_none());
        assert!(range_warning("fx_warmth", "9").is_some(), "legacy FX keys also warn out of range");
        assert!(range_warning("fx_crt", "true").is_none());
        let mut n = FxParams { lut_preset: 99, crt: 5, ca_amount: f32::NAN, ..FxParams::default() };
        n = n.clamped();
        assert_eq!((n.lut_preset, n.crt, n.ca_amount), (5, 1, 0.0));
    }

    #[test]
    fn zones_table_and_resolve() {
        let (z, w) = parse_zones("# prefix preset strength\nmo\twarm\t0.8\nGA cold\nsl\tnoir\t3\nxx\tpurple\nmo\tnoir\n\n  # empty\nh!\twarm\n");
        assert_eq!(z, vec![
            Zone { prefix: "mo".into(), preset: 1, strength: 0.8 },
            Zone { prefix: "ga".into(), preset: 2, strength: 1.0 },
            Zone { prefix: "sl".into(), preset: 3, strength: 1.0 },
        ]);
        assert_eq!(w.len(), 4, "{:?}", w); // clamped strength 3, unknown preset, duplicate prefix, invalid prefix
        assert_eq!(zone_prefix("mo_0_ddtws"), "mo");
        let mut p = FxParams { lut_strength: 1.0, lut_preset: 0, ..FxParams::default() };
        p.resolve_lut("mo_0_ddtws", &z);
        assert_eq!(p.lut_cur, 11, "from table: warm");
        let cal = LUT_PRESETS[1].3[2];
        assert!((p.lut_gain[2] - (1.0 + (cal - 1.0) * 0.8)).abs() < 1e-6);
        p.resolve_lut("ha_0_elvos", &z);
        assert_eq!(p.lut_cur, 0, "no row: global preset");
        // Strength 0 = exact identity coefficients.
        let mut q = FxParams { lut_strength: 0.0, ..FxParams::default() };
        q.resolve_lut("sl_3_winha", &z);
        assert_eq!((q.lut_lift, q.lut_gamma, q.lut_gain, q.lut_sat), ([0.0; 3], [1.0; 3], [1.0; 3], 1.0));
        // table of the pack (if present): read without warnings
        let tp = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("retrorbis_grim-zones.tsv");
        if let Ok(t) = std::fs::read_to_string(&tp) {
            let (_, w) = parse_zones(&t);
            assert!(w.is_empty(), "{:?}", w);
        }
    }

    #[test]
    fn looks_apply_keep_zone_grading_and_roundtrip() {
        let switches = ["fx_bloom", "fx_grade", "fx_sharpen", "fx_vignette", "fx_grain", "fx_crt", "fx_ca", "fx_lut", "fx_flare"];
        assert_eq!(LOOKS.len(), 4, "Original + 3 curated Looks");
        assert!(LOOKS.iter().all(|l| l.id != "notte_blu" && !l.name.contains("Notte")), "legacy notte_blu removed");
        assert_eq!(LOOKS[1].id, "remaster_hd");
        assert_eq!(LOOKS[0].id, "originale");
        let mut ids = std::collections::BTreeSet::new();
        for l in LOOKS {
            assert!(ids.insert(l.id), "id ripetuto {}", l.id);
            // Every Look recipe: valid keys, zero range warnings, all switches explicit.
            let mut p = FxParams::default();
            for (k, v) in l.pairs {
                assert_eq!(p.set_key(k, v), Ok(true), "{} {}={}", l.id, k, v);
                assert!(range_warning(k, v).is_none(), "{} {}={} out of range", l.id, k, v);
            }
            for sw in switches {
                assert!(l.pairs.iter().any(|(k, _)| *k == sw), "{} missing {}", l.id, sw);
            }
            assert!(l.pairs.iter().any(|(k, _)| *k == "fx"));
        }
        // Original turns all FX off, including per-zone grading.
        let mut p = FxParams { master: 1, lut: 1, crt: 1, ..FxParams::default() };
        p.apply_look(0);
        assert_eq!((p.master, p.bloom, p.grade, p.sharpen, p.vignette, p.grain, p.crt, p.ca, p.lut, p.flare), (0, 0, 0, 0, 0, 0, 0, 0, 0, 0));
        assert!(!p.active());
        assert_eq!(p.look, 0);
        // Every other Look enables fx and per-zone grading, even when switching Looks sequentially.
        let zones = vec![Zone { prefix: "mo".into(), preset: 1, strength: 1.0 }];
        let mut q = FxParams { area43: 0, ..FxParams::default() };
        for round in 0..2 {
            for i in (1..LOOKS.len() as i32).chain(std::iter::once(0)).chain(1..3) {
                q.apply_look(i);
                assert_eq!(q.look, i, "round {}", round);
                assert_eq!(q.area43, 0, "area43 does not change with Look");
                if i != 0 {
                    assert_eq!((q.master, q.lut), (1, 1), "{}: Look keeps per-zone grading enabled", LOOKS[i as usize].id);
                    assert!(q.active());
                    // the zone row wins over the Look fallback preset, with its strength x the Look strength
                    q.resolve_lut("mo_0_ddtws", &zones);
                    assert_eq!(q.lut_cur, 11, "{}: mo -> warm from table", LOOKS[i as usize].id);
                    q.resolve_lut("ha_0_elvos", &zones);
                    assert_eq!(q.lut_cur, q.lut_preset, "{}: no row falls back to Look preset", LOOKS[i as usize].id);
                } else {
                    assert_eq!((q.master, q.lut), (0, 0));
                }
            }
        }
        // F10 combo entries match LOOKS list.
        let items = look_items(1);
        assert!(items.ends_with(&[0, 0]));
        assert_eq!(items.split(|b| *b == 0).filter(|s| !s.is_empty()).count(), LOOKS.len());
        // toml: Look name + values; `Saves in the toml` and read-back
        let mut r = FxParams::default();
        r.apply_look(2);
        r.warmth = -0.2; // touch-up after the choice
        let mut back = FxParams::default();
        for (k, v) in r.toml_pairs() {
            assert_eq!(back.set_key(k, &v), Ok(true), "{}", k);
        }
        assert_eq!(back, r);
        assert!(r.toml_pairs().iter().any(|(k, v)| *k == "fx_look" && v == "cinema_noir"));
        let toml = crate::overlay::save_kv("fx = false\n", &r.toml_pairs());
        let (c, w) = crate::config::Config::parse(&toml);
        assert!(w.is_empty(), "{:?}", w);
        assert_eq!(c.fx, r);
        // wrong keys
        let mut z = FxParams::default();
        assert!(z.set_key("fx_look", "boh").is_err());
        assert_eq!(z.set_key("fx_look", "Cinema"), Ok(true));
        assert_eq!(z.look, 1, "cinema -> Remaster HD");
        assert_eq!(z.set_key("fx_look", "notte_blu"), Ok(true));
        assert_eq!(z.look, 1, "notte_blu -> Remaster HD");
        assert_eq!(z.set_key("fx_look", "film_noir"), Ok(true));
        assert_eq!(z.look, 2);
        assert_eq!(z.set_key("fx_look", "3"), Ok(true));
        assert_eq!(z.look, 3);
        assert!(z.set_key("fx_look", "5").is_err());
        assert!(z.set_key("fx_look", "99").is_err());
        assert_eq!(FxParams { look: 99, ..FxParams::default() }.clamped().look, LOOKS.len() as i32 - 1);
    }

    #[test]
    fn colour_blocks_are_gated() {
        // every new block of the shader is inside its own switch: off = same branches as the
        for g in ["if (u_on2.x > 0.5 && u_crt.z > 0.0)", "if (u_on2.y > 0.5 && u_ca > 0.0)", "if (u_on2.w > 0.5 && u_flare > 0.0)", "if (u_on2.z > 0.5)", "if (u_on2.x > 0.5)", "if (u_grain2.x > 1.0)", "if (u_grain2.y > 0.0)"] {
            assert!(FS_COMPOSITE.contains(g), "{}", g);
        }
        assert!(FS_COMPOSITE.contains("vec2 uv = v_uv;"));
        assert_eq!(FS_COMPOSITE.matches("v_uv").count(), 2, "v_uv only in declaration and copy");
    }

    #[test]
    fn shaders_are_ours_and_terminated() {
        for (name, s) in [("VS", VS), ("BRIGHT", FS_BRIGHT), ("BLUR", FS_BLUR), ("COMPOSITE", FS_COMPOSITE)] {
            assert!(s.starts_with("#version 330 core\n"), "{}", name);
            assert!(s.ends_with('\0'), "{}", name);
            assert_eq!(s.matches('\0').count(), 1, "{}", name);
        }
        // no use of the Z
        for s in [FS_BRIGHT, FS_BLUR, FS_COMPOSITE] {
            assert!(!s.contains("depth") && !s.contains("u_z"));
        }
        for u in ["u_scene", "u_bloom", "u_texel", "u_size", "u_on", "u_grain_on", "u_bloom_strength", "u_exposure", "u_contrast", "u_saturation", "u_warmth", "u_sharpen", "u_grain", "u_vignette", "u_frame", "u_rect", "u_on2", "u_crt", "u_rpx", "u_ca", "u_grain2", "u_lut_lift", "u_lut_gamma", "u_lut_gain", "u_lut_sat", "u_flare"] {
            assert!(FS_COMPOSITE.contains(&format!("uniform ")) && FS_COMPOSITE.contains(u), "{}", u);
        }
    }

    /// Verifies tuned grading preset curves (cold, sepia, noir).
    #[test]
    fn lut_presets_follow_playtest_feedback() {
        let by = |n: &str| *LUT_PRESETS.iter().find(|p| p.0 == n).unwrap();
        let (_, fl, fg, fn_, fs) = by("freddo");
        // lift (0, .03, .09) gamma (1.08, 1, .92) gain (.82, .97, 1.04) sat .88
        assert!(fs > 0.88, "cold more saturated");
        assert!(fl[2] < 0.090 && fg[0] < 1.08 && fg[2] > 0.92 && fn_[0] > 0.82, "cold less blue");
        assert!(fl[2] > fl[1] && fn_[2] > fn_[0], "cold remains cool (blue > green > red lift)");
        let (_, _, sg, _, ss) = by("seppia");
        assert!(ss > 0.25 && ss < 1.0, "sepia richer while still tinted");
        assert_eq!(sg, [1.0; 3]);
        let (_, nl, ng, nn, ns) = by("noir");
        assert!(ng[0] > 0.80 && ng[0] < 1.0 && nn[0] > 1.04 && nn[0] <= 1.10, "noir slightly brighter");
        assert!(ns > 0.20 && ns < 0.40, "noir subtly saturated, remains noir");
        assert_eq!(nl, [0.0; 3]);
        // unchanged: neutral and warm
        assert_eq!(by("caldo"), ("caldo", [0.085, 0.040, 0.0], [0.92, 1.0, 1.08], [1.03, 1.0, 0.82], 1.20));
        assert_eq!(by("neutro").4, 1.0);
        // brightness of a mid grey (shader formula, strength 1): noir 5 > noir 4 (gamma .80, gain 1.04); no preset burns the white
        let lum = |lift: f32, gamma: f32, gain: f32, c: f32| {
            let pr = 1.0 - { let t = ((c - 0.75) / 0.25).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
            ((c * (1.0 + (gain - 1.0) * pr) + lift * (1.0 - c)).clamp(0.0, 1.0)).powf(1.0 / gamma)
        };
        assert!(lum(0.0, ng[0], nn[0], 0.3) > lum(0.0, 0.80, 1.04, 0.3));
        for (n, l, g, gn, _) in LUT_PRESETS {
            for ch in 0..3 {
                assert!(lum(l[ch], g[ch], gn[ch], 1.0) <= 1.0 + 1e-6, "{} channel {}", n, ch);
            }
        }
    }

    #[test]
    fn scene_or_anim_rules() {
        assert!(scene_or_anim(101, 100, u32::MAX, true, SCENE_GRACE_FRAMES), "normal Z");
        assert!(scene_or_anim(5000, 1000, 4999, true, SCENE_GRACE_FRAMES), "su_0: animation without Z but with character lights");
        assert!(!scene_or_anim(5000, 1000, 4999, false, SCENE_GRACE_FRAMES), "room changed after last Z: inactive");
        assert!(!scene_or_anim(5000, 1000, 4000, true, SCENE_GRACE_FRAMES), "ESC menu: neither Z nor character lights");
        assert!(!scene_or_anim(200, u32::MAX, 199, true, SCENE_GRACE_FRAMES), "title menu: never saw Z");
    }

    #[test]
    fn scene_active_menu_logic() {
        assert!(!scene_active(10, u32::MAX, SCENE_GRACE_FRAMES), "no scene drawn yet (title menu)");
        assert!(scene_active(101, 100, SCENE_GRACE_FRAMES), "normal scene frame: swap after Z draw");
        assert!(scene_active(100, 100, SCENE_GRACE_FRAMES));
        assert!(scene_active(103, 100, SCENE_GRACE_FRAMES), "within grace window");
        assert!(!scene_active(104, 100, SCENE_GRACE_FRAMES), "ESC menu: no Z for > 3 frames");
        assert!(!scene_active(5000, 100, SCENE_GRACE_FRAMES));
        assert!(scene_active(1, u32::MAX - 1, SCENE_GRACE_FRAMES), "frame counter wraparound (diff 3)");
        assert!(!scene_active(2, u32::MAX - 1, SCENE_GRACE_FRAMES), "wrapping: difference of 4 is beyond the tolerance");
        assert!(!scene_active(u32::MAX - 1, 5, SCENE_GRACE_FRAMES));
    }

    /// Verifies contrast tuning, hot-room trim on he_0_dorws, and unified CRT curvature.
    #[test]
    fn f5_never_touches_film_grain() {
        for l in ["remaster_hd", "cinema_noir", "dia_de_los_muertos"] {
            let mut p = FxParams::default();
            for (k, v) in LOOKS.iter().find(|x| x.id == l).unwrap().pairs {
                let _ = p.set_key(k, v);
            }
            assert!(p.grain == 1 && p.grain_amount == 0.069 && p.grain_size == 1.5, "{}: grain from the playtests", l);
            let q = p;
            assert!(!p.toggle_crt(), "F5: CRT off");
            assert!(p.grain == q.grain && p.grain_amount == q.grain_amount && p.grain_size == q.grain_size && p.grain_mid == q.grain_mid, "grain independent from CRT");
            assert!(p.crt == 0 && p.active(), "with CRT off pass stays active for grain and Look");
            assert!(p.toggle_crt() && p.crt == 1 && p.grain == q.grain);
        }
        assert!(FS_COMPOSITE.contains("if (u_grain_on > 0.5 && u_grain > 0.0)") && !FS_COMPOSITE.contains("u_on2.x > 0.5 && u_grain_on"), "grain outside CRT block");
    }

    /// a single CRT (state fx.crt), the effects CRT no longer curves, contrast tuning
    #[test]
    fn single_crt_no_extra_curvature_contrast() {
        let mut p = FxParams { master: 1, crt: 1, ..FxParams::default() };
        assert!(p.crt_unified_on());
        assert!(!p.toggle_crt() && !p.crt_unified_on() && p.toggle_crt() && p.crt_unified_on());
        p.master = 0;
        assert!(!p.crt_unified_on(), "Original/Master off: no CRT");
        assert_eq!(NEW_CRT_CURVE, 0.0, "only legacy CRT owns curvature");
        for id in ["remaster_hd", "cinema_noir", "dia_de_los_muertos"] {
            let l = LOOKS.iter().find(|l| l.id == id).unwrap();
            assert!(l.pairs.contains(&("fx_crt", "true")), "{}: CRT on by default", id);
        }
        let c = |id: &str| LOOKS.iter().find(|l| l.id == id).unwrap().pairs.iter().find(|(k, _)| *k == "fx_contrast").unwrap().1.parse::<f32>().unwrap();
        assert!((c("remaster_hd") - 0.28).abs() < 1e-6 && (c("cinema_noir") - 0.48).abs() < 1e-6 && (c("dia_de_los_muertos") - 0.28).abs() < 1e-6);
    }

    #[test]
    fn contrast_hot_room_unified_crt() {
        let hd = LOOKS.iter().find(|l| l.id == "remaster_hd").unwrap();
        let no = LOOKS.iter().find(|l| l.id == "cinema_noir").unwrap();
        assert!(hd.pairs.contains(&("fx_contrast", "0.28")) && no.pairs.contains(&("fx_contrast", "0.48")), "Remaster HD 0.28, Cinema Noir 0.48 contrast");
        let mut p = FxParams { exposure: 0.0, bloom_strength: 0.22, lut_lift: [0.08, 0.04, 0.0], lut_gain: [1.03, 1.0, 0.82], lut_gamma: [0.92, 1.0, 1.08], lut_sat: 1.2, ..FxParams::default() };
        let q = p;
        assert!(!p.hot_room_trim("ha_3_intha") && p.exposure == q.exposure && p.bloom_strength == q.bloom_strength, "other rooms untouched");
        assert!(p.hot_room_trim("he_0_dorws"));
        assert!(p.exposure < -0.1 && p.bloom_strength < 0.13 && p.lut_gain.iter().all(|g| *g <= 1.0) && (p.lut_sat - 1.1).abs() < 1e-5);
        assert!(FS_COMPOSITE.contains("q *= 1.0 + u_crt.z * dot(q, q) * 4.0;") && FS_COMPOSITE.contains("rad = 1.0 - 0.45"), "CRT shader formula preserved");
    }

    /// Verifies Look defaults, CRT defaults, underwater aquamarine override, noir anti-doubling, and Degauss.
    #[test]
    fn looks_crt_aqua_noir_degauss() {
        let ids: Vec<&str> = LOOKS.iter().map(|l| l.id).collect();
        assert_eq!(ids, ["originale", "remaster_hd", "cinema_noir", "dia_de_los_muertos"]);
        for i in 1..4 {
            let mut p = FxParams::default();
            p.apply_look(i);
            assert!(p.crt == 1 && p.master == 1 && p.lut == 1, "{}: CRT on by default", LOOKS[i as usize].id);
            assert!(p.crt_curve > 0.0 && p.crt_curve <= 0.03 && p.crt_mask <= 0.30 && p.crt_amount <= 0.25, "subtle crisp CRT");
        }
        let mut hd = FxParams::default();
        hd.apply_look(1);
        assert!(hd.contrast > 0.15 && hd.contrast < 0.30 && hd.saturation >= 1.0 && hd.saturation < 1.15, "Remaster HD: balanced Cinema touch");
        let mut o = FxParams::default();
        o.apply_look(0);
        assert!(o.crt == 0 && !o.active());
        // aquamarine on the 10 seafloor rooms, also over the zones table
        let zones = vec![Zone { prefix: "ps".into(), preset: 2, strength: 1.0 }];
        for r in SEAFLOOR_ROOMS {
            hd.resolve_lut(r, &zones);
            assert_eq!(hd.lut_cur, 10 + LUT_ACQUA, "{}", r);
            assert!(hd.lut_gain[0] < 1.0 && hd.lut_gain[2] > 1.0);
        }
        hd.resolve_lut("ps_3_dkfg", &zones);
        assert_eq!(hd.lut_cur, 12, "dry ps room keeps table preset");
        assert_eq!(lut_preset_index("acquamarina"), Some(LUT_ACQUA));
        // noir anti-doubling
        let nz = vec![Zone { prefix: "ha".into(), preset: 3, strength: 1.0 }];
        let mut n = FxParams::default();
        n.apply_look(LOOK_CINEMA_NOIR);
        n.resolve_lut("ha_3_evaws", &nz);
        let mut d = FxParams::default();
        d.apply_look(3);
        d.lut_strength = n.lut_strength;
        d.resolve_lut("ha_3_evaws", &nz);
        assert!(n.lut_lift[0] > d.lut_lift[0] + 0.02 && (n.lut_gamma[0] - 1.0).abs() < (d.lut_gamma[0] - 1.0).abs(), "Cinema Noir on noir zone lifts blacks");
        // Degauss
        assert_eq!(degauss_level(10, u32::MAX), 0.0);
        assert_eq!(degauss_level(100, 100), 1.0);
        assert!(degauss_level(155, 100) > 0.4 && degauss_level(155, 100) < 0.6);
        assert_eq!(degauss_level(100 + DEGAUSS_FRAMES, 100), 0.0);
        assert!(crate::fx::FX_SRC_ALL().contains("u_degauss") && crate::fx::FX_SRC_ALL().contains("rad = 1.0 - 0.45"));
    }
}

/// all the shader of the pass effects in a text (for i test)
#[cfg(test)]
#[allow(non_snake_case)]
pub fn FX_SRC_ALL() -> String {
    String::from(include_str!("fx.rs"))
}
