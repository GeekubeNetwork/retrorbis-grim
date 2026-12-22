// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
//! Reflections of the characters only, in scene space, BEFORE present
//! (therefore before Q2/CRT: same geometry at 4:3 and 16:9). Our own pure code (no GL calls): table
//! `retrorbis_grim-scene.tsv`, live parameters (repr(C) with native/retrorbis_grim_scene.cpp and retrorbis_grim_ovl.cpp), GLSL shader of the pass and
//! Line-by-line CPU reference of the reflection shader (`cpu_reflect`, cross-checked against the offline Python twin).
//!
//! Algorithm (per scene pixel, GL coordinates: origin bottom left, pixel centres at +0.5):
//! 1. Feet pass: per 4px column, scans bottom-to-top in [polygon_bottom, contact_line] for the first character pixel;
//! of the game R32F mask with z in the row window (selection per room); if that point is not in the
//!    if none lies inside the polygon, that column has no feet (character is not standing on this surface).
//! 2. Smoothed feet: minimum over +-R columns (single contact line per silhouette so leg gaps do not shift the axis).
//! 3. reflection: a pixel p of the polygon below the feet (distance d = f - line, 1..fade) takes the colour of line f + d (mirror
//!    mirrors across the feet axis only if source is character (1px eroded mask: no background rim) and target pixel
//!    has no 3D character/prop (1px dilated mask: occlusion), with distance blur and fade.
//!    Background pixels are never mirrored (character mask only); engine foot shadows stay untouched.
//! and therefore it does not double.

/// Live parameters (F10 / toml). repr(C): 40 bytes, equal to `RetrOrbisScene` in native/retrorbis_grim_scene.h (+ glow, probe, flicker).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneParams {
    /// master switch `scenes` (category `Scene` of F10)
    pub master: i32,
    /// `scene_reflect`: character reflections
    pub reflect: i32,
    /// `scene_reflect_strength`: multiplies the strength of the room row (0..2, 1 = as in the table)
    pub strength: f32,
    /// `scene_reflect_blur`: multiplies the blur of the row (0..2)
    pub blur: f32,
    /// `scene_glow`: glow of the painted lamps (`lamp` rows of the table)
    pub glow: i32,
    /// `scene_glow_strength`: multiplies `lamp` row intensity (0..2, 1 = table value; capped at 0.95 per source).
    pub glow_strength: f32,
    /// `scene_probe`: light probe on the characters (`probe` row of the room)
    pub probe: i32,
    /// `scene_probe_strength`: multiplies `probe` row strength (0..2; capped at 1).
    pub probe_strength: f32,
    /// `scene_flicker`: enables bulb/neon lamp flicker (default OFF).
    pub flicker: i32,
    /// `scene_flicker_strength`: scales table flicker amplitude (0..2; capped at +-15%, dips 0.50).
    pub flicker_strength: f32,
    /// `scene_occl`: probes and halos use the visible character mask (character Z in front of background Z).
    /// background R16F of the game); on by default (only with the pass on). Off = full mask as before.
    pub occl: i32,
    /// epsilon of the Z comparison (fixed OCCL_EPS, not a key)
    pub occl_eps: f32,
 /// (particles): `scene_particles`: particles of the `part` rows (DLL without the key = off; the pack turns it on)
    pub particles: i32,
    /// `scene_particles_strength`: particle density multiplier 0..2 (0 = no quads; capped at 2000 quads/room).
    pub particles_strength: f32,
    /// `scene_rays`: volumetric lamp light cones (drawn inside halo pass; requires `scene_glow` and `scene_occl`).
    pub rays: i32,
    /// `scene_rays_strength`: volumetric rays strength 0..2.
    pub rays_strength: f32,
    /// `scene_rim`: Next-Gen rim light (`nextgen.rs`).
    pub rim: i32,
    pub rim_strength: f32,
    /// `scene_contact`: Next-Gen contact AO (`nextgen.rs`).
    pub contact: i32,
    pub contact_strength: f32,
    /// `scene_bloom`: Next-Gen selective HDR bloom (`nextgen.rs`).
    pub bloom: i32,
    pub bloom_strength: f32,
    /// `scene_ssr`: Next-Gen screen-space reflection (`nextgen.rs`).
    pub ssr: i32,
    pub ssr_strength: f32,
    /// `scene_fog`: Next-Gen depth fog (`nextgen.rs`).
    pub fog: i32,
    pub fog_strength: f32,
    /// `scene_caustics`: Next-Gen water caustics (`nextgen.rs`).
    pub caustics: i32,
    pub caustics_strength: f32,
    /// `scene_halation`: Next-Gen 35mm halation (`nextgen.rs`).
    pub halation: i32,
    pub halation_strength: f32,
    /// `scene_vignette`: Next-Gen adaptive vignette (`nextgen.rs`).
    pub vignette: i32,
    pub vignette_strength: f32,
    /// `scene_windows`: Next-Gen diagonal window god rays (`nextgen.rs`).
    pub windows: i32,
    pub windows_strength: f32,
    /// `scene_flare`: Next-Gen window lens flare (`nextgen.rs`).
    pub flare: i32,
    pub flare_strength: f32,
    /// scene_air `living air`: very light atmospheric haze tinted with the colours of the room
    pub air: i32,
    pub air_strength: f32,
    /// `scene_aa`: 3D silhouette anti-aliasing on Manny/props + coherent micro-grain.
    pub aa: i32,
    pub aa_strength: f32,
}

/// Depth occlusion epsilon for `Z_char > Z_bg - eps` (~4 half-float steps).
pub const OCCL_EPS: f32 = 0.002;

impl Default for SceneParams {
    /// Default DLL without config keys: all scene effects off.
    fn default() -> Self {
        SceneParams { master: 0, reflect: 0, strength: 1.0, blur: 1.0, glow: 0, glow_strength: 1.0, probe: 0, probe_strength: 1.0, flicker: 0, flicker_strength: 1.0, occl: 1, occl_eps: OCCL_EPS, particles: 0, particles_strength: 1.0, rays: 0, rays_strength: 1.0, rim: 0, rim_strength: 1.50, contact: 0, contact_strength: 1.0, bloom: 0, bloom_strength: 1.0, ssr: 0, ssr_strength: 1.0, fog: 0, fog_strength: 1.0, caustics: 0, caustics_strength: 1.0, halation: 0, halation_strength: 1.0, vignette: 0, vignette_strength: 1.0, windows: 0, windows_strength: 1.0, flare: 0, flare_strength: 1.0, air: 0, air_strength: 1.0, aa: 0, aa_strength: 1.0 }
    }
}

pub const STRENGTH_RANGE: (f32, f32) = (0.0, 2.0);
pub const BLUR_RANGE: (f32, f32) = (0.0, 2.0);
pub const GLOW_RANGE: (f32, f32) = (0.0, 2.0);
pub const PROBE_RANGE: (f32, f32) = (0.0, 2.0);
pub const FLICKER_RANGE: (f32, f32) = (0.0, 2.0);
pub const RAYS_RANGE: (f32, f32) = (0.0, 2.0);

fn clamp_f(x: f32, r: (f32, f32), def: f32) -> f32 {
    if x.is_finite() {
        x.clamp(r.0, r.1)
    } else {
        def
    }
}

impl SceneParams {
    pub fn clamped(mut self) -> SceneParams {
        self.master = (self.master != 0) as i32;
        self.reflect = (self.reflect != 0) as i32;
        self.strength = clamp_f(self.strength, STRENGTH_RANGE, 1.0);
        self.blur = clamp_f(self.blur, BLUR_RANGE, 1.0);
        self.glow = (self.glow != 0) as i32;
        self.glow_strength = clamp_f(self.glow_strength, GLOW_RANGE, 1.0);
        self.probe = (self.probe != 0) as i32;
        self.probe_strength = clamp_f(self.probe_strength, PROBE_RANGE, 1.0);
        self.flicker = (self.flicker != 0) as i32;
        self.flicker_strength = clamp_f(self.flicker_strength, FLICKER_RANGE, 1.0);
        self.occl = (self.occl != 0) as i32;
        self.occl_eps = OCCL_EPS;
        self.particles = (self.particles != 0) as i32;
        self.particles_strength = clamp_f(self.particles_strength, crate::particles::PARTICLES_RANGE, 1.0);
        self.rays = (self.rays != 0) as i32;
        self.rays_strength = clamp_f(self.rays_strength, RAYS_RANGE, 1.0);
        self.rim = (self.rim != 0) as i32;
        self.rim_strength = clamp_f(self.rim_strength, crate::nextgen::NG_RANGE, 1.50);
        self.contact = (self.contact != 0) as i32;
        self.contact_strength = clamp_f(self.contact_strength, crate::nextgen::NG_RANGE, 1.0);
        self.bloom = (self.bloom != 0) as i32;
        self.bloom_strength = clamp_f(self.bloom_strength, crate::nextgen::NG_RANGE, 1.0);
        self.ssr = (self.ssr != 0) as i32;
        self.ssr_strength = clamp_f(self.ssr_strength, crate::nextgen::NG_RANGE, 1.0);
        self.fog = (self.fog != 0) as i32;
        self.fog_strength = clamp_f(self.fog_strength, crate::nextgen::NG_RANGE, 1.0);
        self.caustics = (self.caustics != 0) as i32;
        self.caustics_strength = clamp_f(self.caustics_strength, crate::nextgen::NG_RANGE, 1.0);
        self.halation = (self.halation != 0) as i32;
        self.halation_strength = clamp_f(self.halation_strength, crate::nextgen::NG_RANGE, 1.0);
        self.vignette = (self.vignette != 0) as i32;
        self.vignette_strength = clamp_f(self.vignette_strength, crate::nextgen::NG_RANGE, 1.0);
        self.windows = (self.windows != 0) as i32;
        self.windows_strength = clamp_f(self.windows_strength, crate::nextgen::NG_RANGE, 1.0);
        self.flare = (self.flare != 0) as i32;
        self.flare_strength = clamp_f(self.flare_strength, crate::nextgen::NG_RANGE, 1.0);
        self.air = (self.air != 0) as i32;
        self.air_strength = clamp_f(self.air_strength, crate::nextgen::NG_RANGE, 1.0);
        self.aa = (self.aa != 0) as i32;
        self.aa_strength = clamp_f(self.aa_strength, crate::nextgen::NG_RANGE, 1.0);
        self
    }
    /// Returns true if particles should draw (density 0 skips draw).
    pub fn particles_active(&self) -> bool {
        self.master != 0 && self.particles != 0 && self.particles_strength > 0.0
    }
    /// Returns true if lamp halos should draw (strength 0 skips draw).
    pub fn glow_active(&self) -> bool {
        self.master != 0 && self.glow != 0 && self.glow_strength > 0.0
    }
    /// Returns true if character light probes should run.
    pub fn probe_active(&self) -> bool {
        self.master != 0 && self.probe != 0 && self.probe_strength > 0.0
    }
    /// at least one effect of the `scene` pass on (with all parameters off the pass makes no GL call)
    pub fn any_active(&self) -> bool {
        self.reflect_active() || self.glow_active() || self.probe_active() || self.particles_active() || self.ng_active()
    }
    /// at least one Next-Gen effect on (strength > 0)
    pub fn ng_active(&self) -> bool {
        self.master != 0 && ((self.rim != 0 && self.rim_strength > 0.0) || (self.contact != 0 && self.contact_strength > 0.0) || (self.bloom != 0 && self.bloom_strength > 0.0) || (self.ssr != 0 && self.ssr_strength > 0.0) || (self.fog != 0 && self.fog_strength > 0.0) || (self.caustics != 0 && self.caustics_strength > 0.0) || (self.halation != 0 && self.halation_strength > 0.0) || (self.vignette != 0 && self.vignette_strength > 0.0) || (self.windows != 0 && self.windows_strength > 0.0) || (self.flare != 0 && self.flare_strength > 0.0))
    }
    /// Returns true if the reflection pass has work (strength 0 skips pass entirely).
    pub fn reflect_active(&self) -> bool {
        self.master != 0 && self.reflect != 0 && self.strength > 0.0
    }
    /// `Ok(true)` key recognized, `Ok(false)` not is a key of the pass, `Err` value not valid.
    pub fn set_key(&mut self, k: &str, v: &str) -> Result<bool, String> {
        let b = |v: &str| -> Result<i32, String> {
            match v.to_ascii_lowercase().as_str() {
                "true" | "1" | "yes" | "on" => Ok(1),
                "false" | "0" | "no" | "off" => Ok(0),
                _ => Err(format!("'{}' is not a boolean", v)),
            }
        };
        let f = |v: &str, r: (f32, f32)| -> Result<f32, String> {
            let x = v.parse::<f32>().map_err(|_| format!("'{}' is not a number", v))?;
            Ok(clamp_f(x, r, r.0))
        };
        match k {
            "scene" => self.master = b(v)?,
            "scene_reflect" => self.reflect = b(v)?,
            "scene_reflect_strength" => self.strength = f(v, STRENGTH_RANGE)?,
            "scene_reflect_blur" => self.blur = f(v, BLUR_RANGE)?,
            "scene_glow" => self.glow = b(v)?,
            "scene_glow_strength" => self.glow_strength = f(v, GLOW_RANGE)?,
            "scene_probe" => self.probe = b(v)?,
            "scene_probe_strength" => self.probe_strength = f(v, PROBE_RANGE)?,
            "scene_flicker" => self.flicker = b(v)?,
            "scene_flicker_strength" => self.flicker_strength = f(v, FLICKER_RANGE)?,
            "scene_occl" => self.occl = b(v)?,
            "scene_particles" => self.particles = b(v)?,
            "scene_particles_strength" => self.particles_strength = f(v, crate::particles::PARTICLES_RANGE)?,
            "scene_rays" => self.rays = b(v)?,
            "scene_rays_strength" => self.rays_strength = f(v, RAYS_RANGE)?,
            "scene_rim" => self.rim = b(v)?,
            "scene_rim_strength" => self.rim_strength = f(v, crate::nextgen::NG_RANGE)?,
            "scene_contact" => self.contact = b(v)?,
            "scene_contact_strength" => self.contact_strength = f(v, crate::nextgen::NG_RANGE)?,
            "scene_bloom" => self.bloom = b(v)?,
            "scene_bloom_strength" => self.bloom_strength = f(v, crate::nextgen::NG_RANGE)?,
            "scene_ssr" => self.ssr = b(v)?,
            "scene_ssr_strength" => self.ssr_strength = f(v, crate::nextgen::NG_RANGE)?,
            "scene_fog" => self.fog = b(v)?,
            "scene_fog_strength" => self.fog_strength = f(v, crate::nextgen::NG_RANGE)?,
            "scene_caustics" => self.caustics = b(v)?,
            "scene_caustics_strength" => self.caustics_strength = f(v, crate::nextgen::NG_RANGE)?,
            "scene_halation" => self.halation = b(v)?,
            "scene_halation_strength" => self.halation_strength = f(v, crate::nextgen::NG_RANGE)?,
            "scene_vignette" => self.vignette = b(v)?,
            "scene_vignette_strength" => self.vignette_strength = f(v, crate::nextgen::NG_RANGE)?,
            "scene_windows" => self.windows = b(v)?,
            "scene_windows_strength" => self.windows_strength = f(v, crate::nextgen::NG_RANGE)?,
            "scene_flare" => self.flare = b(v)?,
            "scene_flare_strength" => self.flare_strength = f(v, crate::nextgen::NG_RANGE)?,
            "scene_air" => self.air = b(v)?,
            "scene_air_strength" => self.air_strength = f(v, crate::nextgen::NG_RANGE)?,
            "scene_aa" => self.aa = b(v)?,
            "scene_aa_strength" => self.aa_strength = f(v, crate::nextgen::NG_RANGE)?,
            _ => return Ok(false),
        }
        Ok(true)
    }
    pub fn toml_pairs(&self) -> Vec<(&'static str, String)> {
        let b = |x: i32| if x != 0 { "true".to_string() } else { "false".to_string() };
        vec![
            ("scene", b(self.master)),
            ("scene_reflect", b(self.reflect)),
            ("scene_reflect_strength", format!("{:.2}", self.strength)),
            ("scene_reflect_blur", format!("{:.2}", self.blur)),
            ("scene_glow", b(self.glow)),
            ("scene_glow_strength", format!("{:.2}", self.glow_strength)),
            ("scene_probe", b(self.probe)),
            ("scene_probe_strength", format!("{:.2}", self.probe_strength)),
            ("scene_flicker", b(self.flicker)),
            ("scene_flicker_strength", format!("{:.2}", self.flicker_strength)),
            ("scene_occl", b(self.occl)),
            ("scene_particles", b(self.particles)),
            ("scene_particles_strength", format!("{:.2}", self.particles_strength)),
            ("scene_rays", b(self.rays)),
            ("scene_rays_strength", format!("{:.2}", self.rays_strength)),
            ("scene_rim", b(self.rim)),
            ("scene_rim_strength", format!("{:.2}", self.rim_strength)),
            ("scene_contact", b(self.contact)),
            ("scene_contact_strength", format!("{:.2}", self.contact_strength)),
            ("scene_bloom", b(self.bloom)),
            ("scene_bloom_strength", format!("{:.2}", self.bloom_strength)),
            ("scene_ssr", b(self.ssr)),
            ("scene_ssr_strength", format!("{:.2}", self.ssr_strength)),
            ("scene_fog", b(self.fog)),
            ("scene_fog_strength", format!("{:.2}", self.fog_strength)),
            ("scene_caustics", b(self.caustics)),
            ("scene_caustics_strength", format!("{:.2}", self.caustics_strength)),
            ("scene_halation", b(self.halation)),
            ("scene_halation_strength", format!("{:.2}", self.halation_strength)),
            ("scene_vignette", b(self.vignette)),
            ("scene_vignette_strength", format!("{:.2}", self.vignette_strength)),
            ("scene_windows", b(self.windows)),
            ("scene_windows_strength", format!("{:.2}", self.windows_strength)),
            ("scene_flare", b(self.flare)),
            ("scene_flare_strength", format!("{:.2}", self.flare_strength)),
            ("scene_air", b(self.air)),
            ("scene_air_strength", format!("{:.2}", self.air_strength)),
            ("scene_aa", b(self.aa)),
            ("scene_aa_strength", format!("{:.2}", self.aa_strength)),
        ]
    }
}

/// effective strength and blur of a row (table x F10 slider, limited to 0..1 as in `native_row`)
pub fn effective(r: &SceneRow, p: &SceneParams) -> (f32, f32) {
    let p = p.clamped();
    ((r.strength * p.strength).clamp(0.0, 1.0), (r.blur * p.blur).clamp(0.0, 1.0))
}

fn state_word(p: &SceneParams) -> &'static str {
    if p.reflect_active() {
        "ON"
    } else if p.master == 0 || p.reflect == 0 {
        "OFF"
    } else {
        "OFF (strength 0)"
    }
}

/// Formats log line when an F10 scene slider changes (pure logic, no GL calls).
pub fn slider_line(frame: u32, room: &str, row: Option<&SceneRow>, p: &SceneParams) -> String {
    let p = p.clamped();
    let eff = match row {
        Some(r) => {
            let (s, b) = effective(r, &p);
            format!("; room {}: effective strength {:.3}, effective blur {:.3}", room, s, b)
        }
        None => format!("; room {}: no line", if room.is_empty() { "?" } else { room }),
    };
    format!("scene: F10 slider: strength x{:.2}, blur x{:.2}, reflections {} (frame {}){}", p.strength, p.blur, state_word(&p), frame, eff)
}

/// Formats live scene values log line on F8 screenshot.
pub fn f8_line(frame: u32, room: &str, row: Option<&SceneRow>, p: &SceneParams) -> String {
    let p = p.clamped();
    let eff = match row {
        Some(r) => {
            let (s, b) = effective(r, &p);
            format!("line strength {:.3} -> effective {:.3}, line blur {:.3} -> effective {:.3}", r.strength, s, r.blur, b)
        }
        None => "no line for the room".to_string(),
    };
    format!("scene: F8 f{} room {}: reflections {}, slider strength x{:.2} blur x{:.2}, {}", frame, if room.is_empty() { "?" } else { room }, state_word(&p), p.strength, p.blur, eff)
}

/// Emits a warning if a TOML value was out of range and clamped.
pub fn range_warning(k: &str, v: &str) -> Option<String> {
    let r = match k {
        "scene_reflect_strength" => STRENGTH_RANGE,
        "scene_reflect_blur" => BLUR_RANGE,
        "scene_glow_strength" => GLOW_RANGE,
        "scene_probe_strength" => PROBE_RANGE,
        "scene_flicker_strength" => FLICKER_RANGE,
        "scene_particles_strength" => crate::particles::PARTICLES_RANGE,
        "scene_rays_strength" => RAYS_RANGE,
        _ => return None,
    };
    let x = v.parse::<f32>().ok()?;
    if x.is_finite() && (x < r.0 || x > r.1) {
        Some(format!("{} {} outside {}..{}, clamped to {}", k, v, r.0, r.1, x.clamp(r.0, r.1)))
    } else {
        None
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    Floor,
    Water,
    /// deferred (glass). The rows are read but the pass does not use them yet.
    Glass,
}

/// A table row: a background surface. Normalised 4:3 coordinates (0..1, y from top).
#[derive(Clone, Debug, PartialEq)]
pub struct SceneRow {
    pub room: String,
    pub kind: Surface,
    /// Setup contact line: upper bound of the feet-search band (y top-down).
    pub contact: f32,
    /// Character Z window to reflect (engine R32F values): excludes static props and distant figures.
    pub zmin: f32,
    pub zmax: f32,
    pub strength: f32,
    pub blur: f32,
    pub ripple: f32,
    /// Reflection length below feet, as a fraction of scene height.
    pub fade: f32,
    pub poly: Vec<(f32, f32)>,
}

pub const MAX_POLY: usize = 8;
pub const FADE_RANGE: (f32, f32) = (0.02, 0.5);
pub const TSV_HEADER: &str = "room\tkind\tcontact\tzmin\tzmax\tstrength\tblur\twaves\tfade\tpolygon";

/// `room<TAB>none[<TAB>note]` marks a reviewed room with no scene effects (parsed and ignored).
pub fn is_none_row(l: &str) -> bool {
    l.split('\t').nth(1).map(|k| k.trim().eq_ignore_ascii_case("none")).unwrap_or(false)
}

/// Reads `retrorbis_grim-scene.tsv`. Rows with errors: skipped with a warning (never an effect with wrong numbers).
pub fn parse_scene(text: &str) -> (Vec<SceneRow>, Vec<String>) {
    let mut rows = Vec::new();
    let mut warn = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let l = line.trim_end_matches('\r');
        if l.trim().is_empty() || l.trim_start().starts_with('#') || l.starts_with("room\t") || l.starts_with("stanza\t") {
            continue;
        }
        if crate::lights::is_light_row(l) || crate::particles::is_part_row(l) || crate::occl::is_occl_row(l) {
            continue; // lamp/probe rows read by parse_lights
        }
        if is_none_row(l) {
            continue; // background seen again without effects
        }
        match parse_row(l) {
            Ok(r) => rows.push(r),
            Err(e) => warn.push(format!("scene table line {}: {}: line skipped", n + 1, e)),
        }
    }
    (rows, warn)
}

fn parse_row(l: &str) -> Result<SceneRow, String> {
    let c: Vec<&str> = l.split('\t').map(|s| s.trim()).collect();
    if c.len() != 10 {
        return Err(format!("{} columns (need 10: {})", c.len(), TSV_HEADER.replace('\t', ", ")));
    }
    let room = crate::wdiag::room_key(c[0]);
    if room.is_empty() || !room.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '_') {
        return Err(format!("room '{}' not valid", c[0]));
    }
    let kind = match c[1].to_ascii_lowercase().as_str() {
        "floor" | "pavimento" => Surface::Floor,
        "water" | "acqua" => Surface::Water,
        "glass" | "vetro" => Surface::Glass,
        x => return Err(format!("type '{}' unknown (floor/water/glass/lamp/probe)", x)),
    };
    let num = |i: usize, name: &str, lo: f32, hi: f32| -> Result<f32, String> {
        let x: f32 = c[i].parse().map_err(|_| format!("{} '{}' is not a number", name, c[i]))?;
        if !x.is_finite() || x < lo || x > hi {
            return Err(format!("{} {} outside {}..{}", name, c[i], lo, hi));
        }
        Ok(x)
    };
    let contact = num(2, "contatto", 0.0, 1.0)?;
    let zmin = num(3, "zmin", 0.0, 1.0)?;
    let zmax = num(4, "zmax", 0.0, 1.0)?;
    if zmin >= zmax {
        return Err(format!("zmin {} not lower than zmax {}", zmin, zmax));
    }
    let strength = num(5, "strength", 0.0, 1.0)?;
    let blur = num(6, "blur", 0.0, 1.0)?;
    let ripple = num(7, "onde", 0.0, 1.0)?;
    let fade = num(8, "fade", FADE_RANGE.0, FADE_RANGE.1)?;
    let mut poly = Vec::new();
    for v in c[9].split(';').filter(|s| !s.trim().is_empty()) {
        let Some((x, y)) = v.split_once(',') else { return Err(format!("vertex '{}' without a comma", v)) };
        let (x, y): (f32, f32) = (x.trim().parse().map_err(|_| format!("vertice '{}'", v))?, y.trim().parse().map_err(|_| format!("vertice '{}'", v))?);
        if !(0.0..=1.0).contains(&x) || !(0.0..=1.0).contains(&y) {
            return Err(format!("vertex '{}' outside 0..1", v));
        }
        poly.push((x, y));
    }
    if poly.len() < 3 || poly.len() > MAX_POLY {
        return Err(format!("polygon with {} vertices (3..{} needed)", poly.len(), MAX_POLY));
    }
    if poly_area(&poly).abs() < 1e-4 {
        return Err("degenerate polygon (area ~0)".to_string());
    }
    Ok(SceneRow { room, kind, contact, zmin, zmax, strength, blur, ripple, fade, poly })
}

pub fn poly_area(p: &[(f32, f32)]) -> f32 {
    let mut a = 0.0;
    for i in 0..p.len() {
        let (x0, y0) = p[i];
        let (x1, y1) = p[(i + 1) % p.len()];
        a += x0 * y1 - x1 * y0;
    }
    a * 0.5
}

/// Row used by the pass for the room: the first floor/water (glass is deferred).
pub fn row_for<'a>(rows: &'a [SceneRow], room: &str) -> Option<&'a SceneRow> {
    let k = crate::wdiag::room_key(room);
    rows.iter().find(|r| r.room == k && r.kind != Surface::Glass)
}

/// Row passed to native/retrorbis_grim_scene.cpp (repr(C), 132 bytes, equal to `RetrOrbisSceneRow`). Values already multiplied by the slider.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NativeRow {
    pub kind: i32,
    pub npoly: i32,
    pub contact: f32,
    pub zmin: f32,
    pub zmax: f32,
    pub strength: f32,
    pub blur: f32,
    pub ripple: f32,
    pub fade: f32,
    pub poly: [f32; 16],
    pub room: [u8; 32],
}

/// (cause of the floors without reflection): the z window of the row was measured at a single point (0.03..0.06 wide) or
/// Wide Z window so feet stay tracked as Manny moves in depth across the room.
/// Now: placeholder = wide window REFL_Z_AUTO; measured rows = widened by REFL_Z_TOL per side.
pub const REFL_Z_TOL: f32 = 0.06;
pub const REFL_Z_PLACEHOLDER: (f32, f32) = (0.30, 0.55);
pub const REFL_Z_AUTO: (f32, f32) = (0.05, 0.95);
/// Strength boost curve: `1 - (1 - s)^REFL_BOOST_EXP`, capped at REFL_MAX (glossy, never mirror).
pub const REFL_BOOST_EXP: f32 = 1.8;
pub const REFL_MAX: f32 = 0.85;

pub fn refl_window(zmin: f32, zmax: f32) -> (f32, f32) {
    if (zmin - REFL_Z_PLACEHOLDER.0).abs() < 1e-4 && (zmax - REFL_Z_PLACEHOLDER.1).abs() < 1e-4 {
        REFL_Z_AUTO
    } else {
        ((zmin - REFL_Z_TOL).max(0.0), (zmax + REFL_Z_TOL).min(1.0))
    }
}

pub fn refl_boost(s: f32) -> f32 {
    if s <= 0.0 {
        0.0
    } else {
        (1.0 - (1.0 - s.min(1.0)).powf(REFL_BOOST_EXP)).min(REFL_MAX)
    }
}

pub fn native_row(r: &SceneRow, p: &SceneParams) -> NativeRow {
    let mut poly = [0f32; 16];
    for (i, (x, y)) in r.poly.iter().take(MAX_POLY).enumerate() {
        poly[2 * i] = *x;
        poly[2 * i + 1] = *y;
    }
    let mut room = [0u8; 32];
    for (i, b) in r.room.bytes().take(31).enumerate() {
        room[i] = b;
    }
    let p = p.clamped();
    NativeRow {
        kind: match r.kind {
            Surface::Floor => 0,
            Surface::Water => 1,
            Surface::Glass => 2,
        },
        npoly: r.poly.len().min(MAX_POLY) as i32,
        contact: r.contact,
        zmin: refl_window(r.zmin, r.zmax).0,
        zmax: refl_window(r.zmin, r.zmax).1,
        strength: refl_boost((r.strength * p.strength).clamp(0.0, 1.0)),
        blur: (r.blur * p.blur).clamp(0.0, 1.0),
        ripple: if r.kind == Surface::Water { r.ripple } else { 0.0 },
        fade: r.fade,
        poly,
        room,
    }
}

/// Builds a no-reflection geometry (npoly = 0: pass applies glow/probe only), keeping room name for GPU timings.
pub fn native_row_none(room: &str) -> NativeRow {
    let mut r = [0u8; 32];
    for (i, b) in crate::wdiag::room_key(room).bytes().take(31).enumerate() {
        r[i] = b;
    }
    NativeRow { kind: 0, npoly: 0, contact: 0.0, zmin: 0.0, zmax: 0.0, strength: 0.0, blur: 0.0, ripple: 0.0, fade: 0.0, poly: [0.0; 16], room: r }
}

/// Geometry in GL pixels of the W x H scene (same formulas as `geom()` in native/retrorbis_grim_scene.cpp).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Geom {
    pub w: i32,
    pub h: i32,
    pub poly: [(f32, f32); MAX_POLY],
    pub n: usize,
    /// x0, y0, x1, y1 of the polygon (GL px)
    pub bbox: [f32; 4],
    /// Feet search band: from polygon bottom (`y0`) to contact line (`y1`), GL px.
    pub band: (f32, f32),
    pub zmin: f32,
    pub zmax: f32,
    pub fade_px: f32,
    pub blur_px: f32,
    pub ripple_px: f32,
    pub strength: f32,
    /// Feet column width (`CELL` px) and horizontal smoothing radius in columns.
    pub cells: i32,
    pub smooth_r: i32,
}

pub const CELL: i32 = 4;
/// maximum blur (strength 1) and wave amplitude, in px at 1440 lines (scale with the height)
pub const BLUR_MAX_PX_1440: f32 = 12.0;
pub const RIPPLE_MAX_PX_1440: f32 = 4.0;
pub const SMOOTH_PX_1440: f32 = 96.0;

pub fn geom(r: &NativeRow, w: i32, h: i32) -> Geom {
    let (wf, hf) = (w as f32, h as f32);
    let n = (r.npoly.clamp(0, MAX_POLY as i32)) as usize;
    let mut poly = [(0f32, 0f32); MAX_POLY];
    let mut bb = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for i in 0..n {
        let p = (r.poly[2 * i] * wf, (1.0 - r.poly[2 * i + 1]) * hf);
        poly[i] = p;
        bb = [bb[0].min(p.0), bb[1].min(p.1), bb[2].max(p.0), bb[3].max(p.1)];
    }
    let s = hf / 1440.0;
    Geom {
        w,
        h,
        poly,
        n,
        bbox: bb,
        band: (bb[1], (1.0 - r.contact) * hf),
        zmin: r.zmin,
        zmax: r.zmax,
        fade_px: (r.fade * hf).max(1.0),
        blur_px: r.blur * BLUR_MAX_PX_1440 * s,
        ripple_px: r.ripple * RIPPLE_MAX_PX_1440 * s,
        strength: r.strength,
        cells: (w + CELL - 1) / CELL,
        smooth_r: (SMOOTH_PX_1440 * s / CELL as f32).ceil() as i32,
    }
}

/// Even-odd point-in-polygon test matching shader `inpoly`.
pub fn inpoly(g: &Geom, x: f32, y: f32) -> bool {
    let mut c = false;
    let mut j = g.n.wrapping_sub(1);
    for i in 0..g.n {
        let (a, b) = (g.poly[i], g.poly[j]);
        if (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0 {
            c = !c;
        }
        j = i;
    }
    c
}

/// Rate-limits F10 slider log lines to at most one per `LOG_GAP_MS`, plus a final line with the settled value.
/// `changed` = value modified this frame; `urgent` = toggle changed (log immediately). Returns true when caller
/// should emit the log line now; deferred lines flush once 250 ms elapse so the final value is always logged.
/// Ensures zero log spam during slider drags.
pub const LOG_GAP_MS: u64 = 250;
#[derive(Clone, Copy, Debug, Default)]
pub struct LogLimit {
    last: Option<u64>,
    pending: bool,
}
impl LogLimit {
    pub const fn new() -> Self {
        LogLimit { last: None, pending: false }
    }
    pub fn tick(&mut self, now_ms: u64, changed: bool, urgent: bool) -> bool {
        if changed {
            self.pending = true;
        }
        if !self.pending {
            return false;
        }
        let ok = urgent || self.last.map_or(true, |l| now_ms.saturating_sub(l) >= LOG_GAP_MS);
        if ok {
            self.last = Some(now_ms);
            self.pending = false;
        }
        ok
    }
}

/// Mask R32F in memory (lines from bottom, as the texture GL)
pub struct Mask<'a> {
    pub w: i32,
    pub h: i32,
    pub z: &'a [f32],
    /// Z of the background (R16F of the game, same measurement); None = occlusion off o target not found
    pub bg: Option<&'a [f32]>,
    /// occlusion polygon in GL px (empty = none; the caller sets it only with scene_occl on)
    pub occ: &'a [[f32; 2]],
}

impl Mask<'_> {
    /// texelFetch with coordinates kept inside the texture (the shader does the same clamp)
    pub fn at(&self, x: i32, y: i32) -> f32 {
        let x = x.clamp(0, self.w - 1);
        let y = y.clamp(0, self.h - 1);
        self.z[(y * self.w + x) as usize]
    }
    /// Visible character pixel check matching `vis()` in FS_REFL/FS_PMIP/FS_GLOW.
    pub fn vis(&self, x: i32, y: i32) -> bool {
        let z = self.at(x, y);
        if z == 0.0 {
            return false;
        }
        if self.occ.len() >= 3 && crate::occl::inside(self.occ, x as f32 + 0.5, y as f32 + 0.5) {
            return false;
        }
        match self.bg {
            None => true,
            Some(b) => {
                let x = x.clamp(0, self.w - 1);
                let y = y.clamp(0, self.h - 1);
                z > b[(y * self.w + x) as usize] - OCCL_EPS
            }
        }
    }
    pub fn hit(&self, g: &Geom, x: i32, y: i32) -> bool {
        let z = self.at(x, y);
        z >= g.zmin && z <= g.zmax
    }
}

/// Pass 1: per-column feet line (GL px, -1 = no feet on this surface). Matches FS_FEET.
pub fn feet_raw(m: &Mask, g: &Geom) -> Vec<f32> {
    (0..g.cells)
        .map(|c| {
            let cx = c * CELL;
            let y0 = g.band.0.floor().max(0.0) as i32;
            let y1 = g.band.1.min(g.h as f32 - 1.0) as i32;
            let mut y = y0;
            while y <= y1 {
                if m.hit(g, cx + 1, y) || m.hit(g, cx + 3, y) {
                    let mut f = y;
                    if y - 1 >= y0 && (m.hit(g, cx + 1, y - 1) || m.hit(g, cx + 3, y - 1)) {
                        f = y - 1;
                    }
                    return if inpoly(g, cx as f32 + 2.0, f as f32 + 0.5) { f as f32 } else { -1.0 };
                }
                y += 2;
            }
            -1.0
        })
        .collect()
}

/// Pass 2: minimum feet Y over +-smooth_r columns. Matches FS_FEET2.
pub fn feet_smooth(raw: &[f32], g: &Geom) -> Vec<f32> {
    (0..raw.len() as i32)
        .map(|c| {
            let mut best = -1.0f32;
            for k in -g.smooth_r..=g.smooth_r {
                let i = c + k;
                if i < 0 || i >= raw.len() as i32 {
                    continue;
                }
                let v = raw[i as usize];
                if v >= 0.0 && (best < 0.0 || v < best) {
                    best = v;
                }
            }
            best
        })
        .collect()
}

/// Bottom-up RGB image sampled with linear filtering and edge clamping (matching GL `texture()`).
pub struct Color<'a> {
    pub w: i32,
    pub h: i32,
    pub c: &'a [[f32; 3]],
}

impl Color<'_> {
    pub fn texel(&self, x: i32, y: i32) -> [f32; 3] {
        self.c[(y.clamp(0, self.h - 1) * self.w + x.clamp(0, self.w - 1)) as usize]
    }
    pub fn bilinear(&self, x: f32, y: f32) -> [f32; 3] {
        let (fx, fy) = (x - 0.5, y - 0.5);
        let (x0, y0) = (fx.floor(), fy.floor());
        let (ax, ay) = (fx - x0, fy - y0);
        let (x0, y0) = (x0 as i32, y0 as i32);
        let (a, b, c, d) = (self.texel(x0, y0), self.texel(x0 + 1, y0), self.texel(x0, y0 + 1), self.texel(x0 + 1, y0 + 1));
        let mut o = [0f32; 3];
        for i in 0..3 {
            o[i] = (a[i] * (1.0 - ax) + b[i] * ax) * (1.0 - ay) + (c[i] * (1.0 - ax) + d[i] * ax) * ay;
        }
        o
    }
}

/// Fake Fresnel falloff: stronger when feet are farther (higher on screen). Matches shader.
pub fn fresnel(f: f32, h: f32) -> f32 {
    (0.6 + 0.8 * (f / h)).clamp(0.6, 1.0)
}

/// valid source: character in the z window, mask eroded by 1 px (no border with the background)
fn src_ok(m: &Mask, g: &Geom, x: i32, y: i32) -> bool {
    m.hit(g, x, y) && m.hit(g, x - 1, y) && m.hit(g, x + 1, y) && m.hit(g, x, y - 1) && m.hit(g, x, y + 1)
}

/// Checks if the first character pixel above the feet line in this column (up to 24 px) is occluded by
/// background geometry (e.g. desk/counter). Active only with occlusion on. Matches `feet_hidden()` in FS_REFL.
pub fn feet_hidden(m: &Mask, ix: i32, f: f32) -> bool {
    if m.bg.is_none() {
        return false;
    }
    let fy = f as i32;
    for k in 0..24 {
        let y = (fy + k).clamp(0, m.h - 1);
        if m.at(ix, y) != 0.0 {
            return !m.vis(ix, y);
        }
    }
    false
}

/// Result of one pixel of the pass (for the tests and the twin)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Px {
    pub rgb: [f32; 3],
    /// alpha of the reflection used (0 = pixel unchanged)
    pub a: f32,
    /// flipped source row (GL px), if there is a reflection
    pub src_y: f32,
}

/// Pass 3 on pixel `(ix, iy)`, matching FS_REFL. `feet` = output of `feet_smooth`, `time` in seconds.
pub fn reflect_px(col: &Color, m: &Mask, g: &Geom, feet: &[f32], ix: i32, iy: i32, time: f32) -> Px {
    let c = col.texel(ix, iy);
    let none = Px { rgb: c, a: 0.0, src_y: -1.0 };
    let (px, py) = (ix as f32 + 0.5, iy as f32 + 0.5);
    if px < g.bbox[0] || px > g.bbox[2] || py < g.bbox[1] || py > g.bbox[3] || !inpoly(g, px, py) {
        return none;
    }
    let ci = ((ix / CELL) as usize).min(feet.len().saturating_sub(1));
    let f = feet.get(ci).copied().unwrap_or(-1.0);
    if f < 0.0 {
        return none;
    }
    let d = f - iy as f32;
    if d < 1.0 || d > g.fade_px {
        return none;
    }
    if feet_hidden(m, ix, f) {
        return none; // feet hidden by the background (desk of cf_1)
    }
    for j in -1..=1 {
        for i in -1..=1 {
            if m.at(ix + i, iy + j) != 0.0 {
                return none; // occlusion: character or 3D prop already occupies this pixel (1px dilated)
            }
        }
    }
    let t = d / g.fade_px;
    let sy = f + d + 0.5;
    let sx = px + g.ripple_px * (py * 0.35 + time * 2.0).sin() * t;
    let r = g.blur_px * t;
    let taps = [(0.0, 0.0), (-r, -r), (r, -r), (-r, r), (r, r)];
    let mut acc = [0f32; 3];
    let mut ws = 0.0f32;
    for (ox, oy) in taps {
        let (qx, qy) = (sx + ox, sy + oy);
        if src_ok(m, g, qx.floor() as i32, qy.floor() as i32) && (m.bg.is_none() || m.vis(qx.floor() as i32, qy.floor() as i32)) {
            let s = col.bilinear(qx, qy);
            for k in 0..3 {
                acc[k] += s[k];
            }
            ws += 1.0;
        }
    }
    if ws <= 0.0 {
        return none;
    }
    let a = g.strength * (1.0 - t) * (1.0 - t) * fresnel(f, g.h as f32) * (ws / 5.0);
    let mut o = c;
    for k in 0..3 {
        let s = acc[k] / ws;
        o[k] = c[k] + (s - c[k]) * a;
    }
    Px { rgb: o, a, src_y: sy - 0.5 }
}

/// Full CPU reference pass (feet -> feet2 -> reflection) across the entire scene.
pub fn cpu_reflect(col: &Color, m: &Mask, g: &Geom, time: f32) -> (Vec<Px>, Vec<f32>) {
    let feet = feet_smooth(&feet_raw(m, g), g);
    let mut out = Vec::with_capacity((g.w * g.h) as usize);
    for y in 0..g.h {
        for x in 0..g.w {
            out.push(reflect_px(col, m, g, &feet, x, y, time));
        }
    }
    (out, feet)
}

/// Vertex shader: full-screen triangle (as fx::VS)
pub const VS: &str = "#version 330 core
out vec2 v_uv;
void main() {
    vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
    v_uv = p;
    gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}
\0";

/// Pass 1 (R32F target `cells x 1`): feet line per 4px column. Matches `feet_raw`.
pub const FS_FEET: &str = "#version 330 core
out vec4 o;
uniform sampler2D u_mask;
uniform vec2 u_size;
uniform vec4 u_band;   // y0, y1 (GL px), zmin, zmax
uniform int u_npoly;
uniform vec2 u_poly[8];
bool inpoly(vec2 p) {
    bool c = false;
    int j = u_npoly - 1;
    for (int i = 0; i < 8; i++) {
        if (i >= u_npoly) break;
        vec2 a = u_poly[i]; vec2 b = u_poly[j];
        if (((a.y > p.y) != (b.y > p.y)) && (p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x)) c = !c;
        j = i;
    }
    return c;
}
bool hit(int x, int y) {
    ivec2 s = ivec2(u_size) - 1;
    float z = texelFetch(u_mask, clamp(ivec2(x, y), ivec2(0), s), 0).r;
    return z >= u_band.z && z <= u_band.w;
}
void main() {
    int cx = int(gl_FragCoord.x) * 4;
    int y0 = max(int(floor(u_band.x)), 0);
    int y1 = int(min(u_band.y, u_size.y - 1.0));
    float res = -1.0;
    for (int k = 0; k < 4096; k++) {
        int y = y0 + 2 * k;
        if (y > y1) break;
        if (hit(cx + 1, y) || hit(cx + 3, y)) {
            int f = y;
            if (y - 1 >= y0 && (hit(cx + 1, y - 1) || hit(cx + 3, y - 1))) f = y - 1;
            res = inpoly(vec2(float(cx) + 2.0, float(f) + 0.5)) ? float(f) : -1.0;
            break;
        }
    }
    o = vec4(res, 0.0, 0.0, 1.0);
}
\0";

/// Pass 2 (R32F target `cells x 1`): minimum feet over +-u_r columns. Matches `feet_smooth`.
pub const FS_FEET2: &str = "#version 330 core
out vec4 o;
uniform sampler2D u_feet;
uniform int u_cells;
uniform int u_r;
void main() {
    int c = int(gl_FragCoord.x);
    float best = -1.0;
    for (int k = -64; k <= 64; k++) {
        if (k < -u_r || k > u_r) continue;
        int i = c + k;
        if (i < 0 || i >= u_cells) continue;
        float v = texelFetch(u_feet, ivec2(i, 0), 0).r;
        if (v >= 0.0 && (best < 0.0 || v < best)) best = v;
    }
    o = vec4(best, 0.0, 0.0, 1.0);
}
\0";

/// Pass 3 (bersaglio: copies our of the color of the scene, W x H): reflection. Equal a `reflect_px`.
/// On character mask pixels (where reflections never draw), the same pass applies the light probe.
/// equal to `lights::probe_px` (no extra full-screen pass).
pub const FS_REFL: &str = "#version 330 core
out vec4 o;
uniform sampler2D u_col;    // scene color (linear filter, clamp)
uniform sampler2D u_mask;   // R32F of the game (texelFetch)
uniform sampler2D u_feet;   // smoothed feet (texelFetch)
uniform sampler2D u_probe;  // 20x15 probe mip (linear filter, clamp)
uniform vec3 u_pv;          // probe on (0/1), bust row in GL coordinates (1 - v), strength
uniform vec2 u_size;
uniform vec4 u_z;           // zmin, zmax, fade_px, blur_px
uniform vec4 u_k;           // strength, waves_px, time (s), cells
uniform vec4 u_bbox;        // x0, y0, x1, y1
uniform int u_npoly;
uniform vec2 u_poly[8];
uniform sampler2D u_bgz;    // Z of the game background R16F (texelFetch)
uniform vec2 u_occ;         // occlusion enabled (0/1), epsilon
bool inpoly(vec2 p) {
    bool c = false;
    int j = u_npoly - 1;
    for (int i = 0; i < 8; i++) {
        if (i >= u_npoly) break;
        vec2 a = u_poly[i]; vec2 b = u_poly[j];
        if (((a.y > p.y) != (b.y > p.y)) && (p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x)) c = !c;
        j = i;
    }
    return c;
}
float zat(int x, int y) {
    ivec2 s = ivec2(u_size) - 1;
    return texelFetch(u_mask, clamp(ivec2(x, y), ivec2(0), s), 0).r;
}
uniform int u_nocc;         // Polygon vertices for occlusion (0 = none)
uniform vec2 u_occp[8];     // Occlusion polygon in GL px
bool inocc(vec2 p) {
    bool c = false;
    int j = u_nocc - 1;
    for (int i = 0; i < 8; i++) {
        if (i >= u_nocc) break;
        vec2 a = u_occp[i]; vec2 b = u_occp[j];
        if (((a.y > p.y) != (b.y > p.y)) && (p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x)) c = !c;
        j = i;
    }
    return c;
}
// Visible character pixel check (Z_char > Z_bg - eps); reflections use the full mask.
bool visat(ivec2 q) {
    float z = texelFetch(u_mask, q, 0).r;
    if (z == 0.0) return false;
    if (u_nocc >= 3 && inocc(vec2(q) + 0.5)) return false;   // static foreground occluder (occl row)
    return u_occ.x < 0.5 || z > texelFetch(u_bgz, q, 0).r - u_occ.y;
}
// Foreground background object (desk, counter) between feet and pixel: sudden background Z jump
// along the column blocks reflection so reflections never bleed through desks.
bool refl_blocked(ivec2 ip, float f) {
    ivec2 s = ivec2(u_size) - 1;
    float d = f - float(ip.y);
    float za = texelFetch(u_bgz, clamp(ivec2(ip.x, int(f + d / 6.0)), ivec2(0), s), 0).r;
    float prev = texelFetch(u_bgz, clamp(ivec2(ip.x, int(f) - 1), ivec2(0), s), 0).r;
    float thr = 0.012 + 4.0 * min(abs(prev - za), 0.006);
    for (int k = 1; k <= 6; k++) {
        float z = texelFetch(u_bgz, clamp(ivec2(ip.x, int(f - 1.0 - d * float(k) / 6.0)), ivec2(0), s), 0).r;
        if (z - prev > thr) return true;
        prev = z;
    }
    return false;
}
// (playtest, cf_1): real cause of the reflection through the desk: the characters R32F also contains the pixels
// When legs/feet are hidden behind a desk or counter, the feet line falls behind the desk and
// reflections would otherwise start on top of the desk with no Z jump between feet and pixel.
// Checking whether the first character pixel above feet is occluded suppresses hidden-feet reflections,
// and reflection samples use only visible character pixels. Open floors remain untouched.
bool feet_hidden(ivec2 ip, float f) {
    ivec2 s = ivec2(u_size) - 1;
    int fy = int(f);
    for (int k = 0; k < 24; k++) {
        ivec2 q = clamp(ivec2(ip.x, fy + k), ivec2(0), s);
        if (texelFetch(u_mask, q, 0).r != 0.0) return !visat(q);
    }
    return false;
}
bool src_vis(int x, int y) {
    if (u_occ.x < 0.5) return true;
    return visat(clamp(ivec2(x, y), ivec2(0), ivec2(u_size) - 1));
}
bool hit(int x, int y) { float z = zat(x, y); return z >= u_z.x && z <= u_z.y; }
bool src_ok(int x, int y) { return hit(x, y) && hit(x - 1, y) && hit(x + 1, y) && hit(x, y - 1) && hit(x, y + 1); }
const vec3 LUMA = vec3(0.2126, 0.7152, 0.0722);
// smoothed probe in space (3 taps at +-1 cell of the 20x15 mip, weights 1/4 1/2 1/4)
vec3 probe3(float u) {
    return 0.25 * texture(u_probe, vec2(u - 0.05, u_pv.y)).rgb + 0.5 * texture(u_probe, vec2(u, u_pv.y)).rgb + 0.25 * texture(u_probe, vec2(u + 0.05, u_pv.y)).rgb;
}
vec3 probe_gain(float x) {
    vec3 r = vec3(0.0);
    for (int k = 0; k < 17; k++) r += texture(u_probe, vec2(0.10 + 0.05 * float(k), u_pv.y)).rgb;
    r /= 17.0;
    vec3 P = probe3(x / u_size.x);
    float lp = max(dot(P, LUMA), 1e-4);
    float lr = max(dot(r, LUMA), 1e-4);
    float gl = pow(lp / lr, 0.35);
    vec3 t = pow((P / lp) / max(r / lr, vec3(1e-4)), vec3(0.5));
    t /= max(dot(t, LUMA), 1e-4);
    return pow(clamp(gl * t, vec3(0.70710678), vec3(1.41421356)), vec3(u_pv.z));
}
void main() {
    ivec2 ip = ivec2(gl_FragCoord.xy);
    vec2 p = gl_FragCoord.xy;
    vec4 c = texelFetch(u_col, ip, 0);
    o = c;
    if (u_pv.x > 0.5 && visat(ip)) { o = vec4(clamp(c.rgb * probe_gain(p.x), 0.0, 1.0), c.a); return; }
    if (p.x < u_bbox.x || p.x > u_bbox.z || p.y < u_bbox.y || p.y > u_bbox.w || !inpoly(p)) return;
    int ci = min(ip.x / 4, int(u_k.w) - 1);
    float f = texelFetch(u_feet, ivec2(ci, 0), 0).r;
    if (f < 0.0) return;
    float d = f - float(ip.y);
    if (d < 1.0 || d > u_z.z) return;
    if (u_occ.x > 0.5 && refl_blocked(ip, f)) return;   // -
    if (u_occ.x > 0.5 && feet_hidden(ip, f)) return;   // -
    for (int j = -1; j <= 1; j++)
        for (int i = -1; i <= 1; i++)
            if (zat(ip.x + i, ip.y + j) != 0.0) return;
    float t = d / u_z.z;
    float sy = f + d + 0.5;
    float sx = p.x + u_k.y * sin(p.y * 0.35 + u_k.z * 2.0) * t;
    float r = u_z.w * t;
    vec2 taps[5] = vec2[5](vec2(0.0), vec2(-r, -r), vec2(r, -r), vec2(-r, r), vec2(r, r));
    vec3 acc = vec3(0.0);
    float ws = 0.0;
    for (int k = 0; k < 5; k++) {
        vec2 q = vec2(sx, sy) + taps[k];
        if (src_ok(int(floor(q.x)), int(floor(q.y))) && src_vis(int(floor(q.x)), int(floor(q.y)))) {   // -
            acc += texture(u_col, q / u_size).rgb;
            ws += 1.0;
        }
    }
    if (ws <= 0.0) return;
    float fres = clamp(0.6 + 0.8 * (f / u_size.y), 0.6, 1.0);
    float a = u_k.x * (1.0 - t) * (1.0 - t) * fres * (ws / 5.0);
    o = vec4(mix(c.rgb, acc / ws, a), c.a);
}
\0";

#[cfg(test)]
mod tests {
    use super::*;

    const ROW: &str = "mo_0_ddtws\tfloor\t0.80\t0.50\t0.72\t0.35\t0.25\t0\t0.12\t0.00,0.66;0.40,0.66;0.92,0.78;0.92,1.00;0.00,1.00\n";

    /// Verifies that feet hidden behind a background desk suppress reflection in that column,
    /// while open floors keep reflections and occlusion-off preserves legacy behavior.
    #[test]
    fn feet_hidden_desk() {
        let (w, h) = (32i32, 64i32);
        let mut z = vec![0f32; (w * h) as usize];
        let mut c = vec![[0.2f32; 3]; (w * h) as usize];
        for y in 20..50 {
            for x in 8..16 {
                z[(y * w + x) as usize] = 0.5;
                c[(y * w + x) as usize] = [1.0; 3];
            }
        }
        let mut poly = [(0f32, 0f32); MAX_POLY];
        poly[..4].copy_from_slice(&[(0.0, 0.0), (32.0, 0.0), (32.0, 30.0), (0.0, 30.0)]);
        let g = Geom { w, h, poly, n: 4, bbox: [0.0, 0.0, 32.0, 30.0], band: (0.0, 30.0), zmin: 0.4, zmax: 0.6, fade_px: 20.0, blur_px: 0.0, ripple_px: 0.0, strength: 1.0, cells: w / CELL, smooth_r: 0 };
        let col = Color { w, h, c: &c };
        let floor = vec![0.3f32; (w * h) as usize];
        let mut desk = floor.clone();
        for y in 0..35 {
            for x in 0..w {
                desk[(y * w + x) as usize] = 0.8;
            }
        }
        let free = Mask { w, h, z: &z, bg: Some(&floor), occ: &[] };
        let feet = feet_smooth(&feet_raw(&free, &g), &g);
        assert_eq!(feet[2], 20.0);
        assert!(!feet_hidden(&free, 10, feet[2]));
        assert!(reflect_px(&col, &free, &g, &feet, 10, 15, 0.0).a > 0.1, "open floor keeps reflection");
        let dm = Mask { w, h, z: &z, bg: Some(&desk), occ: &[] };
        let feet = feet_smooth(&feet_raw(&dm, &g), &g);
        assert!(feet_hidden(&dm, 10, feet[2]));
        assert_eq!(reflect_px(&col, &dm, &g, &feet, 10, 15, 0.0).a, 0.0, "desk in front of feet suppresses reflection");
        let off = Mask { w, h, z: &z, bg: None, occ: &[] };
        assert!(!feet_hidden(&off, 10, 20.0), "occlusion off: legacy behavior");
        assert!(reflect_px(&col, &off, &g, &feet_smooth(&feet_raw(&off, &g), &g), 10, 15, 0.0).a > 0.1);
        for k in ["bool feet_hidden(ivec2 ip, float f)", "feet_hidden(ip, f)) return;", "src_vis(int(floor(q.x))", "refl_blocked(ip, f)) return;"] {
            assert!(FS_REFL.contains(k), "{}", k);
        }
    }

    #[test]
    fn scene_defaults_off() {
        let p = SceneParams::default();
        assert!(!p.reflect_active(), "no keys: everything off");
        assert_eq!(std::mem::size_of::<SceneParams>(), 160, "SceneParams layout size (160 bytes)");
        assert!(!p.glow_active() && !p.probe_active() && p.flicker == 0 && !p.any_active(), "glow/probe/flicker off without keys");
        assert_eq!(std::mem::size_of::<NativeRow>(), 132);
        let p = SceneParams { master: 1, reflect: 1, strength: 0.0, blur: 1.0, ..SceneParams::default() };
        assert!(!p.reflect_active(), "strength 0 skips pass");
        let p = SceneParams { master: 1, reflect: 0, ..p };
        assert!(!p.reflect_active());
        assert!(SceneParams { master: 1, reflect: 1, strength: 0.5, blur: 0.0, ..SceneParams::default() }.reflect_active());
    }

    #[test]
    fn scene_keys_clamp_nan_roundtrip() {
        let mut p = SceneParams::default();
        assert_eq!(p.set_key("scene", "true"), Ok(true));
        assert_eq!(p.set_key("scene_reflect", "on"), Ok(true));
        assert_eq!(p.set_key("scene_reflect_strength", "9"), Ok(true));
        assert_eq!(p.strength, 2.0);
        assert_eq!(p.set_key("scene_reflect_blur", "NaN"), Ok(true));
        assert_eq!(p.blur, 0.0, "NaN clamps to lower bound");
        assert!(p.set_key("scene_reflect", "boh").is_err());
        assert_eq!(p.set_key("scene_bogus", "1"), Ok(false));
        assert_eq!(p.set_key("scene_glow", "true"), Ok(true));
        assert_eq!(p.set_key("scene_glow_strength", "-1"), Ok(true));
        assert_eq!(p.glow_strength, 0.0);
        assert!(!p.glow_active(), "glow strength 0 skips draw");
        assert_eq!(p.set_key("scene_glow_strength", "1.5"), Ok(true));
        assert_eq!(p.set_key("scene_probe", "1"), Ok(true));
        assert_eq!(p.set_key("scene_probe_strength", "0.6"), Ok(true));
        assert_eq!(p.set_key("scene_flicker", "yes"), Ok(true));
        assert_eq!(p.set_key("scene_flicker_strength", "5"), Ok(true));
        assert_eq!(p.flicker_strength, 2.0);
        assert!(p.glow_active() && p.probe_active() && p.flicker == 1);
        assert!(p.set_key("scene_flicker", "forse").is_err());
        let q = SceneParams { strength: f32::NAN, blur: f32::INFINITY, master: 3, reflect: -1, ..SceneParams::default() }.clamped();
        assert_eq!(q, SceneParams { master: 1, reflect: 1, strength: 1.0, blur: 1.0, ..SceneParams::default() });
        let mut r = SceneParams::default();
        for (k, v) in p.toml_pairs() {
            assert_eq!(r.set_key(k, &v), Ok(true));
        }
        assert_eq!(r, p);
        assert!(range_warning("scene_reflect_strength", "3").is_some() && range_warning("scene_reflect_strength", "1").is_none());
        assert!(range_warning("scene_glow_strength", "2.5").is_some() && range_warning("scene_probe_strength", "-0.1").is_some() && range_warning("scene_probe_strength", "0.6").is_none());
    }

    #[test]
    fn parse_rows_and_errors() {
        let t = format!("# commento\n{}\n{}{}ha_9\tglass\t0.5\t0.1\t0.2\t0.1\t0.1\t0\t0.1\t0,0;1,0;1,1\nx\tfloor\t1\n", TSV_HEADER, ROW, "mo_0_ddtws\tfloor\t0.8\t0.7\t0.5\t0.3\t0.3\t0\t0.1\t0,0;1,0;1,1\n");
        let (rows, w) = parse_scene(&t);
        assert_eq!(rows.len(), 2, "{:?}", w);
        assert_eq!(w.len(), 2, "{:?}", w);
        assert!(w[0].contains("zmin") && w[1].contains("columns"), "{:?}", w);
        assert_eq!(rows[0].poly.len(), 5);
        assert_eq!(rows[1].kind, Surface::Glass);
        assert!(row_for(&rows, "MO_0_DDTWS.png").is_some());
        assert!(row_for(&rows, "ha_9").is_none(), "glass deferred: no pass");
        assert!(row_for(&rows, "mo_1_winws").is_none(), "missing rows = no effect");
        for bad in ["a\tfloor\t0.5\t0.1\t0.2\t0.1\t0.1\t0\t0.001\t0,0;1,0;1,1", "a\tfloor\t0.5\t0.1\t0.2\t0.1\t0.1\t0\t0.1\t0,0;1,0", "a\tfloor\t0.5\t0.1\t0.2\t0.1\t0.1\t0\t0.1\t0,0;1,0;2,1", "a\tsabbia\t0.5\t0.1\t0.2\t0.1\t0.1\t0\t0.1\t0,0;1,0;1,1", "a\tfloor\t0.5\t0.1\t0.2\t0.1\t0.1\t0\t0.1\t0,0;0.5,0.5;1,1"] {
            let (r, w) = parse_scene(bad);
            assert!(r.is_empty() && w.len() == 1, "{} -> {:?}", bad, w);
        }
    }

    #[test]
    fn pack_scene_table_if_present() {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("retrorbis_grim-scene.tsv");
        let t = std::fs::read_to_string(&p).expect("scene table in source");
        let (rows, w) = parse_scene(&t);
        assert!(w.is_empty(), "{:?}", w);
        let rooms: Vec<&str> = rows.iter().map(|r| r.room.as_str()).collect();
        // Pilot rooms followed by Year 1-4 surfaces; no glass rows.
        assert_eq!(&rooms[..4], ["mo_0_ddtws", "ha_2_intls", "ga_0_elerv", "ha_0_elvos"], "D7: i 4 pilota");
        assert_eq!(rooms.len(), 68, "room table size (floor and water rows per year)");
        assert!(rows.iter().all(|r| r.kind != Surface::Glass), "no glass surfaces");
        // Z windows exclude ha_0_elvos plate (z 0.650-0.670) and distant figure in ha_2_intls (z ~0.127).
        let r = row_for(&rows, "ha_0_elvos").unwrap();
        assert!(r.zmax < 0.650 && r.zmin <= 0.36 && r.zmax >= 0.41);
        let r = row_for(&rows, "ha_2_intls").unwrap();
        assert!(r.zmin > 0.127 && r.zmin <= 0.39 && r.zmax >= 0.46);
        let r = row_for(&rows, "mo_0_ddtws").unwrap();
        assert!(r.zmin <= 0.556 && r.zmax >= 0.666);
        // strengths of the first version x1.5 and polygon of 8 vertices for the painted pipeline
        for (room, f) in [("mo_0_ddtws", 0.525f32), ("ha_2_intls", 0.27), ("ga_0_elerv", 0.45), ("ha_0_elvos", 0.27)] {
            let r = row_for(&rows, room).unwrap();
            assert!((r.strength - f).abs() < 1e-6 && r.strength < 1.0, "{}: strength {}", room, r.strength);
        }
        let r = row_for(&rows, "mo_0_ddtws").unwrap();
        assert_eq!(r.poly.len(), 8);
        assert!(r.poly.iter().all(|&(_, y)| y <= 0.82 + 1e-6), "no polygon below pipe edge");
        let r = row_for(&rows, "ga_0_elerv").unwrap();
        assert!(r.zmin <= 0.405 && r.zmax >= 0.46 && r.kind == Surface::Water);
        // Contact line above measured feet (y top-down), polygon bottom below.
        for (room, feet_top) in [("mo_0_ddtws", 1262.0 / 1440.0), ("ha_2_intls", 1036.0 / 1440.0), ("ha_0_elvos", 1166.0 / 1440.0), ("ga_0_elerv", 1233.0 / 1440.0)] {
            let r = row_for(&rows, room).unwrap();
            assert!(r.contact < feet_top - 0.02, "{}: contact {} above feet {}", room, r.contact, feet_top);
        }
        // (tester decisions 07/12 10:24 CET): lamp/probe rows
        let (lamps, probes, w) = crate::lights::parse_lights(&t);
        assert!(w.is_empty(), "{:?}", w);
        let n: Vec<usize> = ["mo_0_ddtws", "ha_2_intls", "ga_0_elerv", "ha_0_elvos"].iter().map(|r| crate::lights::lamps_for(&lamps, r).len()).collect();
        assert_eq!(n, [2, 7, 3, 4], "16 pilot light sources");
        let imax = lamps.iter().map(|l| l.intensity).fold(0f32, f32::max);
        assert!((imax - 0.64).abs() < 1e-6, "D1 B: x1,6, massimo 0,64 ({})", imax);
        for (room, name, i) in [("mo_0_ddtws", "scrivania", 0.24f32), ("ha_2_intls", "porta_luce", 0.12), ("ga_0_elerv", "spia_rossa", 0.22)] {
            let l = lamps.iter().find(|l| l.room == room && l.name == name).expect("estimated-center lamp");
            assert!((l.intensity - i).abs() < 1e-6 && l.flicker == crate::lights::Flicker::None, "{} {} low intensity {}", room, name, l.intensity);
        }
        let pil = ["mo_0_ddtws", "ha_2_intls", "ga_0_elerv", "ha_0_elvos"];
        let fl: Vec<(&str, &str)> = lamps.iter().filter(|l| l.flicker != crate::lights::Flicker::None && pil.contains(&l.room.as_str())).map(|l| (l.room.as_str(), l.name.as_str())).collect();
        assert_eq!(fl, [("mo_0_ddtws", "soffitto"), ("ga_0_elerv", "lampada_muro"), ("ga_0_elerv", "neon_soffitto")], "pilot flicker lamps");
        // outside the pilot flicker only on cold signs (neon_*) and the mo_1 ceiling light (as mo_0)
        assert!(lamps.iter().filter(|l| l.flicker != crate::lights::Flicker::None && !pil.contains(&l.room.as_str())).all(|l| l.name.starts_with("neon_") || (l.room == "mo_1_winws" && l.name == "soffitto")));
        assert_eq!(probes.len(), 128, "full 4-year probe count (128 probes)");
        assert!(probes.iter().all(|p| (p.strength - 0.60).abs() < 1e-6), "probe strength 0.60");
    }


    /// Verifies slider log formatting for effective strength/blur including extremes and NaN.
    #[test]
    fn log_lines() {
        let (rows, w) = parse_scene("room\ttype\tcontact\tzmin\tzmax\tstrength\tblur\twaves\tfade\tpolygon\nmo_0_ddtws\tfloor\t0.66\t0.50\t0.72\t0.525\t0.25\t0\t0.12\t0.00,0.66;0.40,0.66;0.52,0.74\n");
        assert!(w.is_empty(), "{:?}", w);
        let r = row_for(&rows, "mo_0_ddtws");
        let p = SceneParams { master: 1, reflect: 1, strength: 2.0, blur: 1.0, ..SceneParams::default() };
        let l = f8_line(184804, "mo_0_ddtws", r, &p);
        assert!(l.contains("reflections ON") && l.contains("slider strength x2.00") && l.contains("effective 1.000"), "{}", l);
        let l = slider_line(7, "mo_0_ddtws", r, &SceneParams { master: 1, reflect: 1, strength: 0.0, blur: 1.0, ..SceneParams::default() });
        assert!(l.contains("OFF (strength 0)") && l.contains("effective strength 0.000"), "{}", l);
        let l = slider_line(7, "", None, &SceneParams { master: 1, reflect: 1, strength: f32::NAN, blur: 9.0, ..SceneParams::default() });
        assert!(l.contains("room ?: no line") && l.contains("strength x1.00") && l.contains("blur x2.00"), "{}", l);
        assert!(f8_line(1, "x", None, &p).contains("no line for the room"));
        assert_eq!(effective(r.unwrap(), &SceneParams { master: 1, reflect: 1, strength: 1.0, blur: 1.0, ..SceneParams::default() }), (0.525, 0.25));
    }

    fn synth(w: i32, h: i32, fx: i32, feet_gl: i32, height: i32, half: i32, z: f32) -> Vec<f32> {
        let mut m = vec![0f32; (w * h) as usize];
        for y in feet_gl..(feet_gl + height).min(h) {
            // silhouette: two legs at the bottom (gap in the middle), full body on top
            for x in (fx - half).max(0)..(fx + half).min(w) {
                let legs = y < feet_gl + height / 3;
                if legs && (x - fx).abs() < half / 3 {
                    continue;
                }
                m[(y * w + x) as usize] = z;
            }
        }
        m
    }

    fn row_full() -> NativeRow {
        let r = SceneRow { room: "t".into(), kind: Surface::Floor, contact: 0.5, zmin: 0.3, zmax: 0.6, strength: 1.0, blur: 0.0, ripple: 0.0, fade: 0.3, poly: vec![(0.0, 0.5), (1.0, 0.5), (1.0, 1.0), (0.0, 1.0)] };
        native_row(&r, &SceneParams { master: 1, reflect: 1, strength: 1.0, blur: 1.0, ..SceneParams::default() })
    }

    #[test]
    fn mirror_geometry() {
        let (w, h) = (320, 240);
        let g = geom(&row_full(), w, h);
        for (fx, feet) in [(60, 40), (160, 30), (250, 60), (100, 90)] {
            let m = synth(w, h, fx, feet, 80, 20, 0.45);
            let mk = Mask { w, h, z: &m, bg: None, occ: &[] };
            let col: Vec<[f32; 3]> = (0..w * h).map(|i| if m[i as usize] != 0.0 { [1.0, 0.5, 0.25] } else { [0.0, 0.0, 0.0] }).collect();
            let c = Color { w, h, c: &col };
            let (out, f) = cpu_reflect(&c, &mk, &g, 0.0);
            let fc = f[(fx / CELL) as usize];
            assert_eq!(fc, feet as f32, "contact line equals silhouette bottom (including legs)");
            // Mirrored profile: row feet-d samples row feet+d; reflected X matches eroded source.
            for d in [3, 10, 25] {
                let yr = feet - d;
                if yr < 0 || d as f32 > g.fade_px {
                    continue;
                }
                let xs: Vec<i32> = (0..w).filter(|&x| out[(yr * w + x) as usize].a > 0.0).collect();
                let src: Vec<i32> = (0..w).filter(|&x| super::src_ok(&mk, &g, x, feet + d)).collect();
                assert_eq!(xs.first(), src.first(), "pos {} d {}", fx, d);
                assert_eq!(xs.last(), src.last(), "pos {} d {}", fx, d);
            }
        }
    }

    #[test]
    fn only_inside_only_chars_occlusion() {
        let (w, h) = (320, 240);
        let r = SceneRow { room: "t".into(), kind: Surface::Floor, contact: 0.4, zmin: 0.3, zmax: 0.6, strength: 1.0, blur: 0.5, ripple: 0.0, fade: 0.3, poly: vec![(0.1, 0.6), (0.7, 0.6), (0.8, 1.0), (0.05, 1.0)] };
        let g = geom(&native_row(&r, &SceneParams { master: 1, reflect: 1, strength: 1.0, blur: 1.0, ..SceneParams::default() }), w, h);
        let mut m = synth(w, h, 120, 50, 90, 24, 0.45);
        // Static foreground prop (Z outside window) below feet occludes reflection and is not reflected.
        for y in 10..30 {
            for x in 100..140 {
                m[(y * w + x) as usize] = 0.66;
            }
        }
        let mk = Mask { w, h, z: &m, bg: None, occ: &[] };
        let col: Vec<[f32; 3]> = (0..w * h).map(|i| [(i % w) as f32 / w as f32, 0.3, (i / w) as f32 / h as f32]).collect();
        let c = Color { w, h, c: &col };
        let (out, _) = cpu_reflect(&c, &mk, &g, 0.0);
        let mut changed = 0;
        for y in 0..h {
            for x in 0..w {
                let o = out[(y * w + x) as usize];
                if o.a == 0.0 {
                    assert_eq!(o.rgb, c.texel(x, y), "background unchanged bit-for-bit");
                    continue;
                }
                changed += 1;
                assert!(inpoly(&g, x as f32 + 0.5, y as f32 + 0.5), "outside polygon");
                assert!(super::src_ok(&mk, &g, x, o.src_y as i32) || g.blur_px > 0.0, "character source");
                for j in -1..=1 {
                    for i in -1..=1 {
                        assert_eq!(mk.at(x + i, y + j), 0.0, "no reflection over characters/props");
                    }
                }
            }
        }
        assert!(changed > 200, "{}", changed);
    }

    #[test]
    fn extremes_no_nan_no_flash() {
        let (w, h) = (160, 120);
        let m = synth(w, h, 80, 30, 60, 14, 0.45);
        let mk = Mask { w, h, z: &m, bg: None, occ: &[] };
        let col: Vec<[f32; 3]> = (0..w * h).map(|i| if m[i as usize] != 0.0 { [0.9, 0.8, 0.7] } else { [0.1, 0.2, 0.3] }).collect();
        let c = Color { w, h, c: &col };
        for (s, b, rp, fade) in [(0.0, 0.0, 0.0, 0.02), (1.0, 1.0, 1.0, 0.5), (1.0, 0.0, 1.0, 0.02), (0.5, 1.0, 0.0, 0.5)] {
            let r = SceneRow { room: "t".into(), kind: Surface::Water, contact: 0.3, zmin: 0.3, zmax: 0.6, strength: s, blur: b, ripple: rp, fade, poly: vec![(0.0, 0.5), (1.0, 0.5), (1.0, 1.0), (0.0, 1.0)] };
            let g = geom(&native_row(&r, &SceneParams { master: 1, reflect: 1, strength: 1.0, blur: 1.0, ..SceneParams::default() }), w, h);
            for t in [0.0f32, 1.7, 1000.0] {
                let (out, _) = cpu_reflect(&c, &mk, &g, t);
                for o in &out {
                    assert!(o.rgb.iter().all(|v| v.is_finite()) && o.a.is_finite());
                    for k in 0..3 {
                        let (bg, ch) = ([0.1f32, 0.2, 0.3][k], [0.9f32, 0.8, 0.7][k]);
                        let (lo, hi) = (bg.min(ch), bg.max(ch));
                        assert!(o.rgb[k] >= lo - 1e-5 && o.rgb[k] <= hi + 1e-5, "lampo: {:?}", o.rgb);
                    }
                    if s == 0.0 {
                        assert_eq!(o.a, 0.0, "strength 0 leaves all pixels unchanged");
                    }
                }
            }
        }
    }

    /// Golden cross-check against the offline numpy twin across 4 synthetic 1440x1080 poses.
    #[test]
    fn twin_golden() {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/scene_golden.txt");
        let Ok(t) = std::fs::read_to_string(&p) else { return };
        let mut n = 0;
        for l in t.lines().filter(|l| l.starts_with("pos ")) {
            // pos <fx> <feet> <h> <half> : feet_c <v> ; prof <d>:<x0>-<x1> ... ; changed <n> ; sum <s>
            let f: Vec<&str> = l.split_whitespace().collect();
            let num = |i: usize| f[i].parse::<i32>().unwrap();
            let (fx, feet, ht, half) = (num(1), num(2), num(3), num(4));
            let (w, h) = (1440, 1080);
            let r = SceneRow { room: "t".into(), kind: Surface::Floor, contact: 0.45, zmin: 0.3, zmax: 0.6, strength: 0.8, blur: 0.5, ripple: 0.0, fade: 0.2, poly: vec![(0.02, 0.55), (0.98, 0.55), (0.98, 0.99), (0.02, 0.99)] };
            let g = geom(&native_row(&r, &SceneParams { master: 1, reflect: 1, strength: 1.0, blur: 1.0, ..SceneParams::default() }), w, h);
            let m = synth(w, h, fx, feet, ht, half, 0.45);
            let mk = Mask { w, h, z: &m, bg: None, occ: &[] };
            let col: Vec<[f32; 3]> = (0..w * h).map(|i| if m[i as usize] != 0.0 { [0.8, 0.6, 0.4] } else { [0.1, 0.1, 0.2] }).collect();
            let c = Color { w, h, c: &col };
            let (out, feetv) = cpu_reflect(&c, &mk, &g, 0.0);
            let i = f.iter().position(|s| *s == "feet_c").unwrap();
            let fc: f32 = f[i + 1].parse().unwrap();
            assert!((feetv[(fx / CELL) as usize] - fc).abs() <= 1.0, "contact line {} vs twin {}", feetv[(fx / CELL) as usize], fc);
            let j = f.iter().position(|s| *s == "prof").unwrap();
            for item in f[j + 1..].iter().take_while(|s| **s != ";") {
                let (d, xr) = item.split_once(':').unwrap();
                let (x0, x1) = xr.split_once('_').unwrap();
                let (d, x0, x1): (i32, i32, i32) = (d.parse().unwrap(), x0.parse().unwrap(), x1.parse().unwrap());
                let yr = feetv[(fx / CELL) as usize] as i32 - d;
                let xs: Vec<i32> = (0..w).filter(|&x| out[(yr * w + x) as usize].a > 0.0).collect();
                let (a, b) = (*xs.first().unwrap_or(&-1), *xs.last().unwrap_or(&-1));
                assert!((a - x0).abs() <= 1 && (b - x1).abs() <= 1, "profile d {}: {}..{} vs twin {}..{}", d, a, b, x0, x1);
            }
            n += 1;
        }
        assert_eq!(n, 4, "4 golden poses");
    }

    /// Verifies slider log throttling: 3 s drag at 60 ticks/s -> <= 14 lines, >= 250 ms apart, final line has final value.
    #[test]
    fn slider_log_limit() {
        let mut l = LogLimit::new();
        let mut val = 0.0f32;
        let mut lines: Vec<(u64, f32)> = Vec::new();
        for k in 0..240u64 {
            let now = k * 1000 / 60;
            let changed = k < 180;
            if changed {
                val = 0.01 * k as f32;
            }
            if l.tick(now, changed, false) {
                lines.push((now, val));
            }
        }
        assert!(lines.len() <= 14 && lines.len() >= 12, "{:?}", lines);
        assert!(lines.windows(2).all(|w| w[1].0 - w[0].0 >= LOG_GAP_MS), "{:?}", lines);
        assert_eq!(lines.last().unwrap().1, 0.01 * 179.0, "last line has final value");
        // no change = no line; switch = line immediately
        let mut l = LogLimit::new();
        assert!(!l.tick(0, false, false));
        assert!(l.tick(10, true, false));
        assert!(!l.tick(20, true, false));
        assert!(l.tick(30, true, true), "toggle logs immediately");
        assert!(!l.tick(40, false, false));
    }

    #[cfg(feature = "dev-tools")]
    #[test]
    fn scene_occl_key() {
        let mut p = SceneParams::default();
        assert_eq!((p.occl, p.occl_eps), (1, OCCL_EPS), "occlusion enabled by default");
        assert!(p.set_key("scene_occl", "false").unwrap());
        assert_eq!(p.occl, 0);
        assert!(p.toml_pairs().iter().any(|(k, v)| *k == "scene_occl" && v == "false"));
        p.occl = 7;
        p.occl_eps = 1.0;
        assert_eq!((p.clamped().occl, p.clamped().occl_eps), (1, OCCL_EPS));
    }

    /// Verifies production scene table: 0 skipped rows across all parsers and full room coverage.
    /// (rows or `none`), <= 8 lamps and <= 8 emitters per background, polygons 3..8; the 4 pilots with the rows of the later version
    #[cfg(feature = "dev-tools")]
    #[test]
    fn pack_scene_file() {
        let t = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/retrorbis_grim-scene.tsv")).unwrap();
        let (rows, w) = parse_scene(&t);
        let (lamps, probes, wl) = crate::lights::parse_lights(&t);
        let (parts, wp) = crate::particles::parse_particles(&t);
        let (occ, wo) = crate::occl::parse_occl(&t);
        assert!(w.is_empty() && wl.is_empty() && wp.is_empty() && wo.is_empty(), "{:?} {:?} {:?} {:?}", w, wl, wp, wo);
        let data = t.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#') && !l.starts_with("room\t") && !l.starts_with("stanza\t")).count();
        let nones = t.lines().filter(|l| is_none_row(l) && !l.starts_with("room\t") && !l.starts_with("stanza\t")).count();
        assert_eq!(rows.len() + lamps.len() + probes.len() + parts.len() + occ.len() + nones, data, "every row handled by a parser");
        for b in crate::tour_list::BGS.iter().filter(|b| b.year == 1) {
            let has = t.lines().any(|l| l.split('\t').next() == Some(b.stem));
            assert!(has, "{} has neither rows nor none", b.stem);
            assert!(lamps.iter().filter(|x| x.room == b.stem).count() <= 8);
            assert!(parts.iter().filter(|x| x.room == b.stem).count() <= 8);
        }
        for r in &rows {
            assert!((3..=8).contains(&r.poly.len()), "{} poligono {}", r.room, r.poly.len());
        }
        let pil = ["mo_0_ddtws", "ha_2_intls", "ga_0_elerv", "ha_0_elvos"];
        assert_eq!(rows.iter().filter(|r| pil.contains(&r.room.as_str())).count(), 4);
        assert_eq!(lamps.iter().filter(|l| pil.contains(&l.room.as_str())).count(), 16);
    }

    /// widened z window (placeholder = automatic) and reflection strengths with the boost
    #[test]
    fn floor_reflection_fix() {
        assert_eq!(refl_window(0.30, 0.55), REFL_Z_AUTO);
        let (a, b) = refl_window(0.32, 0.35);
        assert!((a - 0.26).abs() < 1e-6 && (b - 0.41).abs() < 1e-6);
        assert_eq!(refl_window(0.02, 0.99), (0.0, 1.0));
        assert!((refl_boost(0.27) - 0.4321).abs() < 1e-3 && refl_boost(1.0) == REFL_MAX && refl_boost(0.0) == 0.0);
        let mut prev = 0.0;
        for k in 1..=100 {
            let v = refl_boost(k as f32 / 100.0);
            assert!(v >= prev && v >= (k as f32 / 100.0).min(REFL_MAX) - 1e-6);
            prev = v;
        }
        let (rows, w) = parse_scene("hf_1_intha\tfloor\t0.60\t0.32\t0.35\t0.27\t0.70\t0\t0.10\t0.352,0.998;0.356,0.783;0.403,0.713;0.997,0.902\n");
        assert!(w.is_empty());
        let on = SceneParams { master: 1, reflect: 1, ..SceneParams::default() };
        let n = native_row(&rows[0], &on);
        assert!((n.zmin - 0.26).abs() < 1e-6 && (n.zmax - 0.41).abs() < 1e-6 && (n.strength - 0.4321).abs() < 1e-3);
        assert!(SceneParams::default().rays == 0, "default DLL without keys: rays off");
        let mut p = SceneParams::default();
        assert_eq!(p.set_key("scene_rays", "true"), Ok(true));
        assert_eq!(p.set_key("scene_rays_strength", "1.5"), Ok(true));
        assert!(p.rays == 1 && p.rays_strength == 1.5);
    }
}

// Shared shader light classification helper (used by character draw detection in both Release and Debug).
pub fn light_kind(name: &str) -> Option<usize> {
    let n = name.to_ascii_lowercase();
    let has = |s: &str| n.contains(s);
    if has("deferred_char_light_viz") || has("deferred_char_resolve_viz") {
        return Some(11);
    }
    if has("deferred_char_light_") {
        if has("_shadow") {
            return Some(4);
        }
        if has("_point") {
            return Some(0);
        }
        if has("_spot") {
            return Some(1);
        }
        if has("_directional") {
            return Some(2);
        }
        if has("_gradient") {
            return Some(3);
        }
        return Some(4);
    }
    if has("deferred_char_ao") {
        return Some(5);
    }
    if has("deferred_char_resolve_shadows") {
        return Some(7);
    }
    if has("deferred_char_resolve") {
        return Some(6);
    }
    if has("deferred_light_") {
        return Some(8);
    }
    if has("deferred_resolve") {
        return Some(9);
    }
    if has("smooth_lighting") {
        return Some(10);
    }
    None
}
