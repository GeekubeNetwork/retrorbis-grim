// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
//! (tester decisions, 07/12 10:24 CET): glow of the painted lamps
//! and light probes on the characters, in the same `scene` pass as the reflections (before present, therefore before Q2/CRT).
//! Our own pure code (no GL calls): `lamp` and `probe` rows of `retrorbis_grim-scene.tsv`, repr(C) structs for
//! `native/retrorbis_grim_scene.cpp`, deterministic flicker (32-bit integer hash), GLSL shaders, and CPU reference
//! (used from the tests and mirrored by the offline numpy twin).
//!
//! Halo: per lamp `h = I * color * (1 - t^2)^2` with `t = dist / R` (`R` as fraction of scene height),
//! screen-blended (`1 - prod(1 - h)`) via `GL_ONE, GL_ONE_MINUS_SRC_COLOR`.
//! Covered ONLY by the characters (R32F mask of the game dilated by 1 px); no background depth.
//! Probe: 20x15 mip of scene color excluding masked character pixels (8x8 samples/cell); for each character pixel
//! reads the mip at matching X and torso row `v`; reference = mean across `u = 0.10..0.90` (17 samples).
//! Gain: `luma^0.35 * tint^0.5` normalized, clamped to +-0.5 stops, raised to strength (0.60 in table).
//! Multiplies only character mask pixels inside the reflection pass.
//! (FS_REFL: the reflection never goes on mask pixels, so the two effects do not touch each other; no extra full-screen pass).

use crate::scene::{Color, Mask, SceneParams};

pub const MAX_LAMPS: usize = 24;
/// Two-layer halo: core (row radius) + soft wide layer (`radius * HALO_WIDE`, capped at `HALO_WIDE_MAX * height`),
/// weight `HALO_WIDE_K`, profile `(1 - d^2)^3` (zero value and derivative at edge: no ring). Capped at `HALO_TERM_MAX`.
pub const HALO_WIDE: f32 = 2.6;
pub const HALO_WIDE_MAX: f32 = 0.40;
pub const HALO_WIDE_K: f32 = 0.35;
pub const HALO_TERM_MAX: f32 = 0.95;
/// Neon boost parameters: 2.5x flicker amplitude, intensity boost, and minimum tube radius.
pub const NEON_AMP_BOOST: f32 = 3.5;   // x3.5 (was x2.5)
pub const NEON_AMP_MAX: f32 = 0.55;   // deeper electrical neon dips
pub const NEON_GLOW_BOOST: f32 = 1.7;   // richer colored neon halo
pub const NEON_MIN_R: f32 = 0.075;   // wider neon tube halo
/// directional volumetric beams (fan cone towards the floor) with streaks and fBm haze; identical to
/// Matches `cone()` in `FS_GLOW` (GPU-only for mist/streaks/Manny shadow; shape helper for tests & scissor boxes).
pub const CONE_TAN: f32 = 0.58;
pub const CONE_LEN: f32 = 1.0;   // scissor 1.00 h (smoke tail 1.95 x 0.48 h)
#[allow(dead_code)]
const _CONE_LEN_R2B: f32 = 0.85;   // scissor box height (0.85h) remains larger than beam core
/// core length of the beam proportional to the lamp radius: 0.30 h (radius <= 0.030 h) .. 0.42 h (radius >= 0.090 h);
/// Soft mist tail extending up to `CONE_TAIL * length` (exponential falloff).
pub const CONE_LEN_MIN: f32 = 0.36;   // (was 0.30)
pub const CONE_LEN_MAX: f32 = 0.48;   // (was 0.42)
pub const CONE_TAIL: f32 = 1.95;   // extended mist tail
/// low / table lamps: table v (y from top) 0.36 -> 0.45, beam fades to 0
pub const CONE_LOW_V0: f32 = 0.36;
pub const CONE_LOW_V1: f32 = 0.45;
pub const CONE_APEX: f32 = 0.6;
pub const CONE_GAIN: f32 = 0.34;   // balanced volumetric beam gain
pub const CONE_MAX: f32 = 0.70;
/// Beam weight per lamp (stored in `lcol[k][3]`): 1.0 for lamps, `NEON_CONE` for neon signs.
pub const NEON_CONE: f32 = 0.0;   // neon without beam (only coloured glow + flicker)

fn sstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Beam core length (fraction of `h`) given halo radius `r` (px); matches `cone()` in `FS_GLOW`.
pub fn cone_len(r: f32, h: f32) -> f32 {
    (CONE_LEN_MIN + 2.0 * (r / h - 0.030)).clamp(CONE_LEN_MIN, CONE_LEN_MAX)
}

/// Beam height weight; `ly_gl` is GL Y (px, bottom-up), so table `v = 1 - ly_gl / h`.
pub fn cone_low(ly_gl: f32, h: f32) -> f32 {
    1.0 - sstep(CONE_LOW_V0, CONE_LOW_V1, 1.0 - ly_gl / h)
}

/// Beam silhouette (Gaussian sides + exponential falloff, excluding streaks/mist) at `(dx, dy_down)` px.
pub fn cone_shape(dx: f32, dy_down: f32, r: f32, h: f32) -> f32 {
    let y = dy_down + CONE_APEX * r;
    if y <= 0.0 {
        return 0.0;
    }
    let t = dy_down / (cone_len(r, h) * h);
    if t >= CONE_TAIL {
        return 0.0;
    }
    let a = dx.abs() / (y * CONE_TAN);
    if a >= 1.0 {
        return 0.0;
    }
    // Soft Gaussian sides, exponential falloff along beam, plus soft mist tail up to CONE_TAIL.
    (-1.8 * a * a).exp() * (1.0 - sstep(0.70, 1.0, a)) * sstep(-0.02, 0.08, t) * (-1.05 * t.max(0.0)).exp() * (1.0 - sstep(0.95, CONE_TAIL, t))
}

pub fn cone_weight(l: &Lamp) -> f32 {
    if l.flicker == Flicker::Neon {
        NEON_CONE
    } else if !l.beam {
        0.0 // lamp glow only
    } else {
        1.0
    }
}

/// box (GL px, x0, y0, x1, y1 float) of the lamp beam (same formulas as native/retrorbis_grim_scene.cpp)
pub fn cone_box(lx: f32, ly: f32, r: f32, h: f32) -> [f32; 4] {
    let lc = CONE_LEN * h;
    let hx = CONE_TAN * (lc + CONE_APEX * r) + 1.0;
    [lx - hx, ly - lc - 1.0, lx + hx, ly + 1.0]
}
/// smooth probe: exponential average of the mip with time constant PROBE_TAU s (native/retrorbis_grim_scene.cpp, RGBA16F mip);
/// Time jump > `PROBE_RESET_DT` or room change triggers an instant reset.
pub const PROBE_TAU: f32 = 0.25;
pub const PROBE_RESET_DT: f32 = 0.5;

/// Wide halo layer radius (px) from core radius `r` and height `h` (matches `wide_r()` in `FS_GLOW`).
pub fn wide_r(r: f32, h: f32) -> f32 {
    (r * HALO_WIDE).min(HALO_WIDE_MAX * h).max(r)
}

/// Two-layer halo profile at distance `dist` (px); matches `halo()` in `FS_GLOW`.
pub fn halo(dist: f32, r: f32, h: f32) -> f32 {
    let mut f = 0.0;
    let d = dist / r;
    if d < 1.0 {
        f += (1.0 - d * d) * (1.0 - d * d);
    }
    let dw = dist / wide_r(r, h);
    if dw < 1.0 {
        let q = 1.0 - dw * dw;
        f += HALO_WIDE_K * q * q * q;
    }
    f
}

/// Exponential moving average weight for probe mip over timestep `dt` (1.0 = instant reset).
pub fn probe_ema_alpha(dt: f32, tau: f32) -> f32 {
    if !dt.is_finite() || dt < 0.0 || dt > PROBE_RESET_DT || tau <= 0.0 {
        1.0
    } else {
        1.0 - (-dt / tau).exp()
    }
}

/// Single EMA step for probe mip (matches `GL_SRC_ALPHA` blend in mip pass).
pub fn probe_ema(prev: [f32; 3], cur: [f32; 3], dt: f32) -> [f32; 3] {
    let a = probe_ema_alpha(dt, PROBE_TAU);
    [prev[0] + (cur[0] - prev[0]) * a, prev[1] + (cur[1] - prev[1]) * a, prev[2] + (cur[2] - prev[2]) * a]
}
pub const LAMP_HEADER: &str = "room\tlamp\tname\tu\tv\tradius\tr\tg\tb\tintensity\tflicker\tamp\thz";
pub const PROBE_HEADER: &str = "room\tprobe\tv_torso\tstrength";
/// Valid halo radius range as a fraction of scene height.
pub const RADIUS_RANGE: (f32, f32) = (0.005, 0.30);
/// Maximum intensity per light source.
pub const I_MAX: f32 = 0.95;
/// maximum flicker amplitude +-15 %
pub const AMP_MAX: f32 = 0.15;
pub const HZ_MAX: f32 = 30.0;
/// Dip flicker style: sudden electrical voltage dips up to depth 0.50 (even with slider).
pub const DIP_MAX: f32 = 0.50;
/// Caps strong events to at most 3 per second (bands >= 0.5 s).
pub const DIP_HZ_MAX: f32 = 2.0;
/// Dip probability per band and envelope timing (fall, hold, recovery in seconds).
pub const DIP_P: f64 = 0.45;
pub const DIP_ATT: f64 = 0.03;
pub const DIP_HOLD: f64 = 0.05;
pub const DIP_REL: f64 = 0.18;
pub const PROBE_W: i32 = 20;
pub const PROBE_H: i32 = 15;
pub const PROBE_SS: i32 = 8;
pub const PROBE_GAMMA: f32 = 0.35;
pub const PROBE_TINT: f32 = 0.5;
pub const PROBE_STOPS: f32 = 0.5;
pub const LUMA: [f32; 3] = [0.2126, 0.7152, 0.0722];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flicker {
    None,
    /// bulb: slow value noise, 1 +- amp
    Bulb,
    /// Neon: mostly steady with periodic drops down to `1 - amp`.
    Neon,
    /// Sudden bulb dips: in each `1/hz` s band, with probability `DIP_P`, drops to `1 - amp`
    /// over 30 ms, holds 50 ms, recovers over 180 ms (`amp <= DIP_MAX`, `hz <= DIP_HZ_MAX`).
    Dip,
}

impl Flicker {
    /// Maximum flicker amplitude by style (0.15 standard, 0.50 for dip).
    pub fn amp_max(self) -> f32 {
        if self == Flicker::Dip {
            DIP_MAX
        } else {
            AMP_MAX
        }
    }
}

/// `lamp` row: a source painted into a background (coordinates in the 4:3 box, 0..1, y from top)
#[derive(Clone, Debug, PartialEq)]
pub struct Lamp {
    pub room: String,
    pub name: String,
    pub u: f32,
    pub v: f32,
    pub radius: f32,
    pub col: [f32; 3],
    pub intensity: f32,
    pub flicker: Flicker,
    pub amp: f32,
    pub hz: f32,
    /// `false` = halo-only (`flicker = glow`: no volumetric beam, no flicker, no neon boost).
    pub beam: bool,
}

/// `probe` row: bust line (v from top) and probe strengths for the room
#[derive(Clone, Debug, PartialEq)]
pub struct Probe {
    pub room: String,
    pub v: f32,
    pub strength: f32,
}

/// true if the table row is of type lamp/probe (read by `parse_lights`; `parse_scene` skips it without warning)
pub fn is_light_row(l: &str) -> bool {
    let t = l.split('\t').nth(1).map(|s| s.trim().to_ascii_lowercase()).unwrap_or_default();
    matches!(t.as_str(), "lamp" | "lampada" | "probe" | "sonda")
}

/// Reads the lamp/probe rows of `retrorbis_grim-scene.tsv`. Rows with errors: skipped with a warning. Over MAX_LAMPS per room: warning,
/// the successive ignored. A only probe for room (the first).
pub fn parse_lights(text: &str) -> (Vec<Lamp>, Vec<Probe>, Vec<String>) {
    let (mut lamps, mut probes, mut warn) = (Vec::<Lamp>::new(), Vec::<Probe>::new(), Vec::new());
    for (n, line) in text.lines().enumerate() {
        let l = line.trim_end_matches('\r');
        if l.trim().is_empty() || l.trim_start().starts_with('#') || l.starts_with("room\t") || l.starts_with("stanza\t") || !is_light_row(l) {
            continue;
        }
        let c: Vec<&str> = l.split('\t').map(|s| s.trim()).collect();
        let kind = c[1].to_ascii_lowercase();
        let r = if kind == "lamp" || kind == "lampada" { parse_lamp(&c).map(Ok) } else { parse_probe(&c).map(Err) };
        match r {
            Ok(Ok(lp)) => {
                if lamps.iter().filter(|x| x.room == lp.room).count() >= MAX_LAMPS {
                    warn.push(format!("scene table line {}: room {} already has {} lamps (maximum): line ignored", n + 1, lp.room, MAX_LAMPS));
                } else {
                    lamps.push(lp);
                }
            }
            Ok(Err(pr)) => {
                if probes.iter().any(|x| x.room == pr.room) {
                    warn.push(format!("scene table line {}: second probe for {}: line ignored", n + 1, pr.room));
                } else {
                    probes.push(pr);
                }
            }
            Err(e) => warn.push(format!("scene table line {}: {}: line skipped", n + 1, e)),
        }
    }
    (lamps, probes, warn)
}

fn room_of(c: &[&str]) -> Result<String, String> {
    let room = crate::wdiag::room_key(c[0]);
    if room.is_empty() || !room.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '_') {
        return Err(format!("room '{}' not valid", c[0]));
    }
    Ok(room)
}

fn num(c: &[&str], i: usize, name: &str, lo: f32, hi: f32) -> Result<f32, String> {
    let x: f32 = c[i].parse().map_err(|_| format!("{} '{}' is not a number", name, c[i]))?;
    if !x.is_finite() || x < lo || x > hi {
        return Err(format!("{} {} outside {}..{}", name, c[i], lo, hi));
    }
    Ok(x)
}

fn parse_lamp(c: &[&str]) -> Result<Lamp, String> {
    if c.len() != 13 && c.len() != 14 {
        return Err(format!("lamp: {} columns (need 13, +1 optional note: {})", c.len(), LAMP_HEADER.replace('\t', ", ")));
    }
    let room = room_of(c)?;
    let name = c[2].to_string();
    if name.is_empty() || name.len() > 31 {
        return Err(format!("name '{}' empty or longer than 31", name));
    }
    let u = num(c, 3, "u", 0.0, 1.0)?;
    let v = num(c, 4, "v", 0.0, 1.0)?;
    let radius = num(c, 5, "radius", RADIUS_RANGE.0, RADIUS_RANGE.1)?;
    let col = [num(c, 6, "r", 0.0, 1.0)?, num(c, 7, "g", 0.0, 1.0)?, num(c, 8, "b", 0.0, 1.0)?];
    let intensity = num(c, 9, "intensita", 0.0, I_MAX)?;
    // (playtest, Cafe Calavera): `baglioris` = as `none` but without beam (green screens, high spotlights of hl_1)
    let fl_s = c[10].to_ascii_lowercase();
    let beam = !matches!(fl_s.as_str(), "bagliore" | "glow");
    let flicker = match fl_s.as_str() {
        "nessuno" | "none" | "-" | "bagliore" | "glow" => Flicker::None,
        "lampadina" | "bulb" => Flicker::Bulb,
        "neon" => Flicker::Neon,
        "cali" | "dip" => Flicker::Dip,
        x => return Err(format!("unknown flicker '{}' (none/bulb/neon/dip/glow)", x)),
    };
    let amp = num(c, 11, "ampiezza", 0.0, flicker.amp_max())?;
    let hz = num(c, 12, "hz", 0.0, if flicker == Flicker::Dip { DIP_HZ_MAX } else { HZ_MAX })?;
    Ok(Lamp { room, name, u, v, radius, col, intensity, flicker, amp, hz, beam })
}

fn parse_probe(c: &[&str]) -> Result<Probe, String> {
    if c.len() != 4 && c.len() != 5 {
        return Err(format!("probe: {} columns (need 4, +1 optional note: {})", c.len(), PROBE_HEADER.replace('\t', ", ")));
    }
    let room = room_of(c)?;
    let v = num(c, 2, "v_busto", 0.0, 1.0)?;
    let strength = num(c, 3, "strength", 0.0, 1.0)?;
    Ok(Probe { room, v, strength })
}

pub fn lamps_for<'a>(lamps: &'a [Lamp], room: &str) -> Vec<&'a Lamp> {
    let k = crate::wdiag::room_key(room);
    lamps.iter().filter(|l| l.room == k).take(MAX_LAMPS).collect()
}

pub fn probe_for<'a>(probes: &'a [Probe], room: &str) -> Option<&'a Probe> {
    let k = crate::wdiag::room_key(room);
    probes.iter().find(|p| p.room == k)
}

// ---------------- Deterministic flicker (matches `flicker()` in the offline Python twin) ----------------
pub fn hash32(mut n: u32) -> u32 {
    n ^= n >> 16;
    n = n.wrapping_mul(0x7feb352d);
    n ^= n >> 15;
    n = n.wrapping_mul(0x846ca68b);
    n ^= n >> 16;
    n
}

fn rnd(n: u32) -> f64 {
    hash32(n) as f64 / 4294967295.0
}

/// Intensity multiplier at time `t` (s). `seed = 1000 + lamp_index_in_room`.
pub fn flicker(style: Flicker, amp: f32, hz: f32, seed: u32, t: f64) -> f32 {
    if style == Flicker::None || amp <= 0.0 || hz <= 0.0 || !t.is_finite() {
        return 1.0;
    }
    let x = t.max(0.0) * hz as f64;
    if style == Flicker::Dip {
        return dip(amp.min(DIP_MAX) as f64, hz as f64, seed, x);
    }
    let i = x.floor();
    let fr = x - i;
    let sm = fr * fr * (3.0 - 2.0 * fr);
    let i = i as u64 as u32;
    let k = seed.wrapping_mul(7919).wrapping_add(i);
    let a = rnd(k) * 2.0 - 1.0;
    let b = rnd(k.wrapping_add(1)) * 2.0 - 1.0;
    let n = a + (b - a) * sm;
    let amp = amp as f64;
    (match style {
        Flicker::Bulb => 1.0 + amp * n,
        _ => 1.0 - amp * (n * 1.6 - 0.5).max(0.0) / 1.1,
    }) as f32
}

/// Evaluates one dip per band (`x = time * bands_per_sec`); deterministic from hash of `(seed, band)`.
fn dip(depth: f64, hz: f64, seed: u32, x: f64) -> f32 {
    let i = x.floor();
    let k = seed.wrapping_mul(7919).wrapping_add(i as u64 as u32);
    if rnd(k) >= DIP_P {
        return 1.0;
    }
    let slot = 1.0 / hz;
    let dur = DIP_ATT + DIP_HOLD + DIP_REL;
    let u = (x - i) * slot - rnd(k.wrapping_add(17)) * (slot - dur).max(0.0);
    if u < 0.0 || u > dur {
        return 1.0;
    }
    let e = if u < DIP_ATT { u / DIP_ATT } else if u < DIP_ATT + DIP_HOLD { 1.0 } else { 1.0 - (u - DIP_ATT - DIP_HOLD) / DIP_REL };
    (1.0 - depth * e) as f32
}

/// Lamps and probe of the room passed to native/retrorbis_grim_scene.cpp (repr(C), 344 bytes (272 + occl polygon), equal to `RetrOrbisSceneLights`).
/// Values already scaled by slider and flicker. `lamp[i] = [u, v (4:3 top-down), radius (frac h), intensity]`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NativeLights {
    pub nlamp: i32,
    pub probe_on: i32,
    pub probe_v: f32,
    pub probe_strength: f32,
    pub lamp: [[f32; 4]; MAX_LAMPS],
    pub lcol: [[f32; 4]; MAX_LAMPS],
    /// polygon `occl` of the room (u, v 4:3, y from top); nocc 0 = none (vedi crate::occl)
    pub nocc: i32,
    pub pad: i32,
    pub occ: [[f32; 2]; crate::occl::MAX_OCC],
}

impl NativeLights {
    pub fn none() -> NativeLights {
        NativeLights { nlamp: 0, probe_on: 0, probe_v: 0.0, probe_strength: 0.0, lamp: [[0.0; 4]; MAX_LAMPS], lcol: [[0.0; 4]; MAX_LAMPS], nocc: 0, pad: 0, occ: [[0.0; 2]; crate::occl::MAX_OCC] }
    }
    pub fn active(&self) -> bool {
        self.nlamp > 0 || self.probe_on != 0
    }
}

/// Effective lamp intensity (table * slider * flicker, capped at `I_MAX`).
pub fn lamp_intensity(l: &Lamp, idx: usize, p: &SceneParams, t: f64) -> f32 {
    let p = p.clamped();
    // Boost neon amplitude and intensity so neon signs breathe and glow vividly.
    let neon = l.flicker == Flicker::Neon;
    let amp = if neon { (l.amp * p.flicker_strength * NEON_AMP_BOOST).min(NEON_AMP_MAX) } else { (l.amp * p.flicker_strength).min(l.flicker.amp_max()) };
    let fl = if p.flicker != 0 { flicker(l.flicker, amp, l.hz, 1000 + idx as u32, t) } else { 1.0 };
    let boost = if neon { NEON_GLOW_BOOST } else { 1.0 };
    (l.intensity * boost * p.glow_strength * fl).clamp(0.0, I_MAX)
}

pub fn probe_strength(pr: &Probe, p: &SceneParams) -> f32 {
    (pr.strength * p.clamped().probe_strength).clamp(0.0, 1.0)
}

pub fn native_lights(lamps: &[&Lamp], probe: Option<&Probe>, p: &SceneParams, t: f64) -> NativeLights {
    let p = p.clamped();
    let mut o = NativeLights::none();
    if p.glow_active() {
        let mut n = 0;
        for (i, l) in lamps.iter().take(MAX_LAMPS).enumerate() {
            let ie = lamp_intensity(l, i, &p, t);
            if ie <= 0.0 {
                continue;
            }
            o.lamp[n] = [l.u, l.v, if l.flicker == Flicker::Neon { l.radius.max(NEON_MIN_R) } else { l.radius }, ie];
            o.lcol[n] = [l.col[0], l.col[1], l.col[2], cone_weight(l)];   // beam weight
            n += 1;
        }
        o.nlamp = n as i32;
    }
    if p.probe_active() {
        if let Some(pr) = probe {
            let s = probe_strength(pr, &p);
            if s > 0.0 {
                o.probe_on = 1;
                o.probe_v = pr.v;
                o.probe_strength = s;
            }
        }
    }
    o
}

/// Room light summary log line (also shown in F10 overlay).
pub fn room_text(lamps: &[&Lamp], probe: Option<&Probe>, p: &SceneParams) -> String {
    let p = p.clamped();
    let nf = lamps.iter().filter(|l| l.flicker != Flicker::None).count();
    let g = if lamps.is_empty() {
        "no lamps".to_string()
    } else {
        format!(
            "{} lamps (glow {} x{:.2}, max intensity {:.3}; flicker {} x{:.2} on {})",
            lamps.len(),
            if p.glow_active() { "ON" } else { "OFF" },
            p.glow_strength,
            lamps.iter().map(|l| (l.intensity * p.glow_strength).min(I_MAX)).fold(0.0f32, f32::max),
            if p.flicker != 0 { "ON" } else { "off" },
            p.flicker_strength,
            nf
        )
    };
    let s = match probe {
        Some(pr) => format!("probe {} torso line {:.3} strength {:.2} -> effective {:.3}", if p.probe_active() { "ON" } else { "OFF" }, pr.v, pr.strength, probe_strength(pr, &p)),
        None => "no probe".to_string(),
    };
    format!("{}; {}", g, s)
}

/// Log line emitted when glow, probe, or flicker controls change in F10.
pub fn lights_slider_line(frame: u32, room: &str, lamps: &[&Lamp], probe: Option<&Probe>, p: &SceneParams) -> String {
    let p = p.clamped();
    format!(
        "scene: lights F10: glow {} x{:.2}, probe {} x{:.2}, flicker {} x{:.2} (frame {}); room {}: {}",
        if p.glow != 0 { "on" } else { "off" },
        p.glow_strength,
        if p.probe != 0 { "on" } else { "off" },
        p.probe_strength,
        if p.flicker != 0 { "ON" } else { "OFF" },
        p.flicker_strength,
        frame,
        if room.is_empty() { "?" } else { room },
        room_text(lamps, probe, &p)
    )
}

/// Log line emitted on F8 screenshot with live light values.
pub fn lights_f8_line(frame: u32, room: &str, lamps: &[&Lamp], probe: Option<&Probe>, p: &SceneParams) -> String {
    format!("scene: F8 f{} room {}: lights: {}", frame, if room.is_empty() { "?" } else { room }, room_text(lamps, probe, p))
}

// ---------------- CPU reference matching GLSL shaders ----------------
/// Probe mip pass (`FS_PMIP`): 20x15 bottom-up GL layout; averages unmasked samples (8x8 per cell),
/// falling back to all samples if a cell is fully covered.
pub fn probe_mip(col: &Color, m: &Mask) -> Vec<[f32; 3]> {
    let (w, h) = (col.w as f32, col.h as f32);
    let (cw, ch) = (w / PROBE_W as f32, h / PROBE_H as f32);
    let mut out = Vec::with_capacity((PROBE_W * PROBE_H) as usize);
    for j in 0..PROBE_H {
        for i in 0..PROBE_W {
            let (bx, by) = (i as f32 * cw, j as f32 * ch);
            let (mut a, mut b, mut n) = ([0f32; 3], [0f32; 3], 0f32);
            for sj in 0..PROBE_SS {
                for si in 0..PROBE_SS {
                    let qx = ((bx + (si as f32 + 0.5) * cw / PROBE_SS as f32).floor() as i32).clamp(0, col.w - 1);
                    let qy = ((by + (sj as f32 + 0.5) * ch / PROBE_SS as f32).floor() as i32).clamp(0, col.h - 1);
                    let c = col.texel(qx, qy);
                    for k in 0..3 {
                        b[k] += c[k];
                    }
                    if !m.vis(qx, qy) {
                        for k in 0..3 {
                            a[k] += c[k];
                        }
                        n += 1.0;
                    }
                }
            }
            let tot = (PROBE_SS * PROBE_SS) as f32;
            out.push(if n > 0.0 { [a[0] / n, a[1] / n, a[2] / n] } else { [b[0] / tot, b[1] / tot, b[2] / tot] });
        }
    }
    out
}

/// Bilinear mip sample with edge clamp (matching GL linear `texture()`), normalized GL coords (y bottom-up).
pub fn probe_sample(mip: &[[f32; 3]], x: f32, y: f32) -> [f32; 3] {
    let c = Color { w: PROBE_W, h: PROBE_H, c: mip };
    c.bilinear(x * PROBE_W as f32, y * PROBE_H as f32)
}

/// Spatially smoothed probe sample (3 taps at +-1 cell, weights 1/4, 1/2, 1/4), matching `probe3()` in `FS_REFL`.
pub fn probe_sample3(mip: &[[f32; 3]], x: f32, y: f32) -> [f32; 3] {
    let d = 1.0 / PROBE_W as f32;
    let (a, b, c) = (probe_sample(mip, x - d, y), probe_sample(mip, x, y), probe_sample(mip, x + d, y));
    [0.25 * a[0] + 0.5 * b[0] + 0.25 * c[0], 0.25 * a[1] + 0.5 * b[1] + 0.25 * c[1], 0.25 * a[2] + 0.5 * b[2] + 0.25 * c[2]]
}

/// Path reference: mean of 17 samples along `u = 0.10..0.90` at torso row `v` (top-down).
pub fn probe_ref(mip: &[[f32; 3]], v: f32) -> [f32; 3] {
    let mut r = [0f32; 3];
    for k in 0..17 {
        let s = probe_sample(mip, 0.10 + 0.05 * k as f32, 1.0 - v);
        for i in 0..3 {
            r[i] += s[i];
        }
    }
    [r[0] / 17.0, r[1] / 17.0, r[2] / 17.0]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// RGB probe gain (matching `probe_gain()` in `scene::FS_REFL`): clamped to +-`PROBE_STOPS`, raised to strength.
pub fn probe_gain(pr: [f32; 3], rf: [f32; 3], strength: f32) -> [f32; 3] {
    let lp = dot(pr, LUMA).max(1e-4);
    let lr = dot(rf, LUMA).max(1e-4);
    let gl = (lp / lr).powf(PROBE_GAMMA);
    let mut t = [0f32; 3];
    for i in 0..3 {
        t[i] = ((pr[i] / lp) / (rf[i] / lr).max(1e-4)).powf(PROBE_TINT);
    }
    let tl = dot(t, LUMA).max(1e-4);
    let (lo, hi) = (2f32.powf(-PROBE_STOPS), 2f32.powf(PROBE_STOPS));
    let mut g = [0f32; 3];
    for i in 0..3 {
        g[i] = (gl * t[i] / tl).clamp(lo, hi).powf(strength);
    }
    g
}

/// Halo on one pixel (matching `FS_GLOW` + screen blend); `c` is post-reflection color.
pub fn glow_px(nl: &NativeLights, m: &Mask, ix: i32, iy: i32, c: [f32; 3]) -> [f32; 3] {
    let (w, h) = (m.w as f32, m.h as f32);
    let (px, py) = (ix as f32 + 0.5, iy as f32 + 0.5);
    let mut keep = [1f32; 3];
    for k in 0..(nl.nlamp.clamp(0, MAX_LAMPS as i32) as usize) {
        let l = nl.lamp[k];
        let (lx, ly, r) = (l[0] * w, (1.0 - l[1]) * h, l[2] * h);
        let dist = ((px - lx) * (px - lx) + (py - ly) * (py - ly)).sqrt();
        let f = halo(dist, r, h); // double layer (the volumetric rays are GPU only, off here)
        if f > 0.0 {
            for i in 0..3 {
                keep[i] *= 1.0 - (nl.lcol[k][i] * (l[3] * f)).clamp(0.0, HALO_TERM_MAX);
            }
        }
    }
    if keep == [1.0; 3] {
        return c;
    }
    for j in -1..=1 {
        for i in -1..=1 {
            if m.vis(ix + i, iy + j) {
                return c; // covered by the characters (VISIBLE mask dilated by 1 px)
            }
        }
    }
    let mut o = c;
    for i in 0..3 {
        let s = 1.0 - keep[i];
        o[i] = s + c[i] * (1.0 - s);
    }
    o
}

/// Probe on one pixel (matching probe block in `scene::FS_REFL`, clamped to 0..1).
pub fn probe_px(mip: &[[f32; 3]], rf: [f32; 3], nl: &NativeLights, m: &Mask, ix: i32, iy: i32, c: [f32; 3]) -> [f32; 3] {
    if nl.probe_on == 0 || !m.vis(ix, iy) {
        return c;
    }
    let pr = probe_sample3(mip, (ix as f32 + 0.5) / m.w as f32, 1.0 - nl.probe_v);
    let g = probe_gain(pr, rf, nl.probe_strength);
    [(c[0] * g[0]).clamp(0.0, 1.0), (c[1] * g[1]).clamp(0.0, 1.0), (c[2] * g[2]).clamp(0.0, 1.0)]
}

/// Full-scene CPU reference for glow + probe (`col` = raw game color for mip; `base` = post-reflection color).
pub fn cpu_lights(col: &Color, base: &[[f32; 3]], m: &Mask, nl: &NativeLights) -> Vec<[f32; 3]> {
    let mip = probe_mip(col, m);
    let rf = probe_ref(&mip, nl.probe_v);
    let mut out = Vec::with_capacity(base.len());
    for y in 0..m.h {
        for x in 0..m.w {
            let c = base[(y * m.w + x) as usize];
            let c = glow_px(nl, m, x, y, c);
            out.push(probe_px(&mip, rf, nl, m, x, y, c));
        }
    }
    out
}

/// GL scissor rects `(x, y, w, h)` for halos, one per lamp (+1 px pad, clamped to scene).
/// Matches draw loop in `native/retrorbis_grim_scene.cpp` (one draw per lamp; screen blend is associative).
/// CPU mirror of the coloured haze of the background (FS_GLOW::misttint): bg = local average of the scene colour, lc = lamp colour,
/// `tn` = progression down the cone (0 near lamp, 1 at the bottom): lamp tint near bulb, background tint toward tail.
pub fn mist_color(bg: [f32; 3], lc: [f32; 3], tn: f32) -> [f32; 3] {
    let a = [bg[0].clamp(0.0, 1.0), bg[1].clamp(0.0, 1.0), bg[2].clamp(0.0, 1.0)];
    let mx = a[0].max(a[1]).max(a[2]).max(1e-3);
    let ss = |e0: f32, e1: f32, x: f32| { let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
    let body = 0.40 + 0.60 * ss(0.02, 0.35, mx);
    let lmx = lc[0].max(lc[1]).max(lc[2]);
    let mut out = [0.0f32; 3];
    for i in 0..3 {
        let hue = (a[i] / mx) * 0.88 + 0.12;
        let tinted = (lc[i] * 0.20 + hue * body * lmx * 0.80).clamp(0.0, 1.0);
        let w = 0.85 * tn.clamp(0.0, 1.0);
        out[i] = lc[i] * (1.0 - w) + tinted * w;
    }
    out
}

pub fn glow_boxes(nl: &NativeLights, w: i32, h: i32) -> Vec<[i32; 4]> {
    let (wf, hf) = (w as f32, h as f32);
    let mut out = Vec::new();
    for k in 0..(nl.nlamp.clamp(0, MAX_LAMPS as i32) as usize) {
        let l = nl.lamp[k];
        let (lx, ly, r) = (l[0] * wf, (1.0 - l[1]) * hf, l[2] * hf);
        if r < 1.0 || l[3] <= 0.0 {
            continue;
        }
        let r = wide_r(r, hf); // scissor box covers wide halo layer and rays
        let (fx0, fy0, fx1, fy1) = (lx - r - 1.0, ly - r - 1.0, lx + r + 1.0, ly + r + 1.0);
        let x0 = if fx0 < 0.0 { 0 } else { fx0 as i32 };
        let y0 = if fy0 < 0.0 { 0 } else { fy0 as i32 };
        let x1 = (if fx1 > wf { w } else { fx1 as i32 + 1 }).min(w);
        let y1 = (if fy1 > hf { h } else { fy1 as i32 + 1 }).min(h);
        if x1 > x0 && y1 > y0 {
            out.push([x0, y0, x1 - x0, y1 - y0]);
        }
    }
    out
}

// ---------------- GLSL shaders (sharing fullscreen triangle VS from scene.rs) ----------------
/// `probe mip` pass (RGBA8 20x15 target): colour of the scene without the mask pixels. Equal to `probe_mip`.
pub const FS_PMIP: &str = "#version 330 core
out vec4 o;
uniform sampler2D u_col;    // color of the scene (texelFetch)
uniform sampler2D u_mask;   // R32F of the game (texelFetch)
uniform sampler2D u_bgz;    // Z of the game background R16F (texelFetch)
uniform vec2 u_occ;         // occlusion enabled (0/1), epsilon
uniform vec2 u_size;
uniform float u_tk;         // EMA weight (1 = instant reset; GL_SRC_ALPHA blend onto RGBA16F mip)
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
bool vis(ivec2 q) {
    float z = texelFetch(u_mask, q, 0).r;
    if (z == 0.0) return false;
    if (u_nocc >= 3 && inocc(vec2(q) + 0.5)) return false;   // static foreground occluder (occl row)
    return u_occ.x < 0.5 || z > texelFetch(u_bgz, q, 0).r - u_occ.y;
}
void main() {
    ivec2 t = ivec2(gl_FragCoord.xy);
    vec2 cs = u_size / vec2(20.0, 15.0);
    vec2 base = vec2(t) * cs;
    ivec2 s = ivec2(u_size) - 1;
    vec3 a = vec3(0.0);
    vec3 b = vec3(0.0);
    float n = 0.0;
    for (int j = 0; j < 8; j++) {
        for (int i = 0; i < 8; i++) {
            ivec2 q = clamp(ivec2(floor(base + (vec2(float(i), float(j)) + 0.5) * cs / 8.0)), ivec2(0), s);
            vec3 c = texelFetch(u_col, q, 0).rgb;
            b += c;
            if (!vis(q)) { a += c; n += 1.0; }
        }
    }
    o = vec4(n > 0.0 ? a / n : b / 64.0, u_tk);
}
\0";

/// Only (on our own colour copies, GL_ONE, GL_ONE_MINUS_SRC_COLOR blend = screen; one draw per lamp with the scissor
/// on its own square, u_n = 1).
/// Matches `glow_px`.
pub const FS_GLOW: &str = "#version 330 core
out vec4 o;
uniform sampler2D u_mask;   // R32F of the game (texelFetch)
uniform sampler2D u_bgz;    // Z of the game background R16F (texelFetch)
uniform vec2 u_occ;         // occlusion enabled (0/1), epsilon
uniform vec2 u_size;
uniform int u_n;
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
bool vis(ivec2 q) {
    float z = texelFetch(u_mask, q, 0).r;
    if (z == 0.0) return false;
    if (u_nocc >= 3 && inocc(vec2(q) + 0.5)) return false;   // static foreground occluder (occl row)
    return u_occ.x < 0.5 || z > texelFetch(u_bgz, q, 0).r - u_occ.y;
}
uniform vec4 u_lamp[24];    // x, y (GL px), radius (px), intensity (MAX_LAMPS 24; 1 draw/lamp, u_n = 1)
uniform vec3 u_lcol[24];
uniform sampler2D u_col;    // colour of the scene (volumetric rays)
uniform vec2 u_rays;        // volumetric rays enabled (0/1), strength
const vec3 LUMA = vec3(0.2126, 0.7152, 0.0722);
float wide_r(float r) { return max(min(r * 2.6, 0.40 * u_size.y), r); }
float halo(float dist, float r) {
    float f = 0.0;
    float d = dist / max(r, 1e-3);
    if (d < 1.0) f += (1.0 - d * d) * (1.0 - d * d);
    float dw = dist / max(wide_r(r), 1e-3);
    if (dw < 1.0) { float q = 1.0 - dw * dw; f += 0.35 * q * q * q; }
    return f;
}
// dosed volumetric beams: short fan cone towards the floor (GL: y up, below the lamp = lp.y - p.y > 0),
// core length 0.30..0.42 h proportional to the lamp radius, exponential fade that continues into a haze tail
// soft Gaussian sides, low-contrast silky streaks, attenuation over bright backgrounds,
// no beam for neons (u_cone = 0) and for low / table lamps (table v = 1 - lp.y / h >= 0.45);
// volumetric character shadow: 14 IGN-jittered raymarch taps for a smooth soft shadow.
uniform float u_time;       // elapsed time (s) for streaks and mist
uniform float u_cone;       // lamp beam weight (`lcol[k][3]`: 1 lamps, 0 neon)
const float CONE_TAN = 0.58, CONE_APEX = 0.6, CONE_GAIN = 0.34;
const float CONE_LEN_MIN = 0.36, CONE_LEN_MAX = 0.48, CONE_TAIL = 1.95;   // smoke tail +26%
float hash12(vec2 q) { vec3 p3 = fract(vec3(q.xyx) * 0.1031); p3 += dot(p3, p3.yzx + 33.33); return fract((p3.x + p3.y) * p3.z); }
float vnoise(vec2 q) {
    vec2 i = floor(q), f = fract(q);
    vec2 u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash12(i), hash12(i + vec2(1.0, 0.0)), u.x), mix(hash12(i + vec2(0.0, 1.0)), hash12(i + vec2(1.0, 1.0)), u.x), u.y);
}
float fbm(vec2 q) {
    float s = 0.0, a = 0.5;
    for (int i = 0; i < 4; i++) { s += a * vnoise(q); q = q * 2.03 + vec2(17.1, 9.2); a *= 0.5; }
    return s;
}
float ign(vec2 q) { return fract(52.9829189 * fract(dot(q, vec2(0.06711056, 0.00583715)))); }
float cone(vec2 p, vec2 lp, float r, out float tn) {
    tn = 0.0;
    if (u_rays.x < 0.5 || u_cone <= 0.0) return 0.0;
    // low / table lamps: table v (y from top) = 1 - lp.y / h; fades from 0.36, no beam from 0.45
    float lowk = 1.0 - smoothstep(0.36, 0.45, 1.0 - lp.y / u_size.y);
    if (lowk <= 0.0) return 0.0;
    vec2 d = vec2(p.x - lp.x, lp.y - p.y);   // d.y > 0: bottom the lamp, toward the floor
    float y = d.y + CONE_APEX * r;
    if (y <= 0.0) return 0.0;
    float lenf = clamp(CONE_LEN_MIN + 2.0 * (r / u_size.y - 0.030), CONE_LEN_MIN, CONE_LEN_MAX);
    float t = d.y / (lenf * u_size.y);
    if (t >= CONE_TAIL) return 0.0;
    float a = abs(d.x) / max(y * CONE_TAN, 1e-4);
    if (a >= 1.0) return 0.0;
    float lat = exp(-1.8 * a * a) * (1.0 - smoothstep(0.70, 1.0, a));
    float along = smoothstep(-0.02, 0.08, t) * (exp(-1.05 * max(t, 0.0)) + 0.10 * smoothstep(0.85, 1.35, t)) * (1.0 - smoothstep(1.05, CONE_TAIL, t));   // smooth mist tail
    float shape = lat * along;
    if (shape <= 0.0) return 0.0;
    float ang = atan(d.x, y);
    float ph = lp.x * 0.013 + lp.y * 0.007;
    float st = 0.5 * sin(ang * 23.0 + ph + 0.35 * sin(u_time * 0.21 + ph)) + 0.3 * sin(ang * 41.0 - 1.7 * ph + u_time * 0.13)
             + 0.2 * sin(ang * 67.0 + 2.3 * ph - u_time * 0.09);
    float streak = 0.84 + 0.16 * pow(clamp(0.5 + 0.5 * st, 0.0, 1.0), 1.6);   // subtle silky streaks
    vec2 q = p / u_size.y;
    // swirling smoke as a double layer with domain warp (about 2x livelier than before)
    q += 0.05 * vec2(sin(u_time * 0.10 + q.y * 3.1), cos(u_time * 0.08 + q.x * 2.3));
    vec2 w1 = vec2(fbm(q * 2.1 + vec2(u_time * 0.07, 1.7)), fbm(q * 2.1 + vec2(5.2, -u_time * 0.06)));
    vec2 w2 = vec2(fbm(q * 3.3 - vec2(u_time * 0.09, 3.1)), fbm(q * 3.3 + vec2(8.3, u_time * 0.08)));
    float m = 0.60 * fbm(q * vec2(3.2, 5.0) + 0.55 * w1 + vec2(u_time * 0.07, -u_time * 0.036))
            + 0.40 * fbm(q * vec2(7.0, 9.0) - 0.45 * w2 - vec2(u_time * 0.12, u_time * 0.05) + 5.3);
    float mist = smoothstep(0.22, 0.80, m);
    // Mist density ramps up inside core and softens into the tail (t > 1).
    float neb = mix(0.85, 0.62 + 0.88 * mist, smoothstep(0.06, 0.50, t));   // readable mist
    neb *= mix(1.0, 0.85 + 1.30 * mist, smoothstep(0.80, 1.30, t));   // visible smoke tail
    neb *= 1.12;   // smoke +12%
    // volumetric shadow: 14 taps along the pixel -> lamp ray, shifted by the pixel IGN jitter
    ivec2 s = ivec2(u_size) - 1;
    float jit = ign(p);
    float occ = 0.0;
    for (int k = 0; k < 14; k++) {
        float f = (float(k) + jit) / 14.0;
        vec2 sp = mix(p, lp, 0.04 + 0.92 * f);
        if (length(sp - lp) < 1.15 * r) continue;   // (black spot at ha_3): the 3D lampshade does not cast a shadow onto its own beam
        occ += vis(clamp(ivec2(sp), ivec2(0), s)) ? 1.0 : 0.0;
    }
    float sh = 1.0 - 0.92 * smoothstep(0.0, 0.26, occ / 14.0);   // soft Manny volumetric shadow with IGN jitter
    // light backgrounds: the beam fades (never washed out)
    ivec2 ip = clamp(ivec2(p), ivec2(0), s);
    float lum = clamp(dot(max(texelFetch(u_col, ip, 0).rgb, vec3(0.0)), LUMA), 0.0, 1.0);   // negative/NaN colour never in the beam
    float bright = mix(1.0, 0.62, smoothstep(0.35, 0.85, lum));
    tn = smoothstep(0.10, 0.95, t);   // progression down the cone (0 near lamp, 1 at bottom)
    return max(u_rays.y * CONE_GAIN * u_cone * lowk * shape * streak * neb * sh * bright, 0.0);
}
// haze colour: from the light colour near the lamp towards a softly raised version of the local background colour
// (5 wide taps on the scene colour: on the red carpet the warm light fades into a warm reddish haze, not a pale grey)
vec3 misttint(vec2 p, vec3 lc) {
    float o = 0.012 * u_size.y;
    ivec2 s = ivec2(u_size) - 1;
    vec3 a = max(texelFetch(u_col, clamp(ivec2(p), ivec2(0), s), 0).rgb, vec3(0.0));
    a += max(texelFetch(u_col, clamp(ivec2(p + vec2(o, 0.0)), ivec2(0), s), 0).rgb, vec3(0.0));
    a += max(texelFetch(u_col, clamp(ivec2(p - vec2(o, 0.0)), ivec2(0), s), 0).rgb, vec3(0.0));
    a += max(texelFetch(u_col, clamp(ivec2(p + vec2(0.0, o)), ivec2(0), s), 0).rgb, vec3(0.0));
    a += max(texelFetch(u_col, clamp(ivec2(p - vec2(0.0, o)), ivec2(0), s), 0).rgb, vec3(0.0));
    a = min(a * 0.2, vec3(1.0));
    float mx = max(max(a.r, a.g), max(a.b, 1e-3));
    vec3 hue = mix(a / mx, vec3(1.0), 0.12);
    float body = 0.40 + 0.60 * smoothstep(0.02, 0.35, mx);
    return clamp(mix(lc, hue * body * max(max(lc.r, lc.g), lc.b), 0.80), 0.0, 1.0);
}
void main() {
    vec2 p = gl_FragCoord.xy;
    vec3 keep = vec3(1.0);
    for (int k = 0; k < 24; k++) {
        if (k >= u_n) break;
        float dist = length(p - u_lamp[k].xy);
        float f = max(halo(dist, u_lamp[k].z), 0.0);
        float tn = 0.0;
        float g = cone(p, u_lamp[k].xy, u_lamp[k].z, tn);
        if (f > 0.0) keep *= vec3(1.0) - clamp(u_lcol[k] * (u_lamp[k].w * f), 0.0, 0.95);
        if (g > 0.0) keep *= vec3(1.0) - clamp(mix(u_lcol[k], misttint(p, u_lcol[k]), 0.85 * tn) * (sqrt(max(u_lamp[k].w, 0.0)) * g), 0.0, 0.70);
    }
    if (any(isnan(keep)) || any(isinf(keep))) discard;   // never NaN/Inf in the blend (black)
    keep = clamp(keep, vec3(0.0), vec3(1.0));
    if (all(equal(keep, vec3(1.0)))) discard;
    ivec2 ip = ivec2(p);
    ivec2 s = ivec2(u_size) - 1;
    // (black spot of the Eva lamp at ha_3): no more hard 3x3 hole on the 3D pixel. Soft 5x5 coverage of the mask
    // Soft rim and 85% halo wrap over 3D lampshades inside core while excluding distant Manny.
    float cov = 0.0;
    for (int j = -2; j <= 2; j++)
        for (int i = -2; i <= 2; i++)
            cov += vis(clamp(ip + ivec2(i, j), ivec2(0), s)) ? ((abs(i) == 2 || abs(j) == 2) ? 0.5 : 1.0) : 0.0;
    cov = clamp(cov / 17.0, 0.0, 1.0);
    float nearl = 0.0;
    for (int k = 0; k < 24; k++) {
        if (k >= u_n) break;
        nearl = max(nearl, 1.0 - smoothstep(0.9, 1.6, length(p - u_lamp[k].xy) / max(u_lamp[k].z, 1.0)));
    }
    float kk = 1.0 - smoothstep(0.0, 1.0, cov) * (1.0 - 0.85 * nearl);
    if (kk <= 0.002) discard;
    o = vec4(clamp((vec3(1.0) - keep) * kk, 0.0, 1.0), 1.0);   // never negative components (black in screen blend)
}
\0";



#[cfg(test)]
mod tests {
    use super::*;

    const T: &str = "# 17c\nstanza\tlamp\tnome\tu\tv\traggio\tr\tg\tb\tintensita\tsfarfallio\tampiezza\thz\n\
mo_0_ddtws\tlamp\tsoffitto\t0.631\t0.107\t0.090\t1.00\t0.88\t0.62\t0.64\tlampadina\t0.05\t0.7\tplafoniera\n\
mo_0_ddtws\tlamp\tscrivania\t0.640\t0.455\t0.055\t1.00\t0.86\t0.58\t0.24\tnessuno\t0\t0\n\
mo_0_ddtws\tprobe\t0.441\t0.60\n\
mo_0_ddtws\tfloor\t0.66\t0.50\t0.72\t0.525\t0.25\t0\t0.12\t0.24,0.70;0.40,0.66;0.54,0.74\n";

    #[test]
    fn parse_lamp_probe_rows() {
        let (l, p, w) = parse_lights(T);
        assert!(w.is_empty(), "{:?}", w);
        assert_eq!((l.len(), p.len()), (2, 1));
        assert_eq!(l[0].flicker, Flicker::Bulb);
        assert!((l[0].intensity - 0.64).abs() < 1e-6 && (p[0].v - 0.441).abs() < 1e-6 && (p[0].strength - 0.6).abs() < 1e-6);
        // Light rows do not trigger warnings in the surface parser.
        let (rows, w) = crate::scene::parse_scene(T);
        assert!(w.is_empty() && rows.len() == 1, "{:?}", w);
        assert_eq!(lamps_for(&l, "MO_0_DDTWS.png").len(), 2);
        assert!(probe_for(&p, "ha_2_intls").is_none());
        for bad in [
            "a\tlamp\tx\t0.5\t0.5\t0.5\t1\t1\t1\t0.3\tnone\t0\t0",     // radius > 0.30
            "a\tlamp\tx\t0.5\t0.5\t0.05\t1\t1\t1\t0.96\tnone\t0\t0",   // intensity > 0.95
            "a\tlamp\tx\t0.5\t0.5\t0.05\t1\t1\t1\t0.3\tneon\t0.2\t8",     // amplitude > 0.15
            "a\tlamp\tx\t0.5\t0.5\t0.05\t1\t1\t1\t0.3\tstrobo\t0.1\t8",
            "a\tlamp\tx\t0.5\t0.5\t0.05\t1\t1\t1",
            "a\tprobe\t1.2\t0.6",
            "a\tprobe\t0.5\t0.6\tnota\textra",
        ] {
            let (l, p, w) = parse_lights(bad);
            assert!(l.is_empty() && p.is_empty() && w.len() == 1, "{} -> {:?}", bad, w);
        }
        let many: String = (0..30).map(|i| format!("a\tlamp\tl{}\t0.5\t0.5\t0.05\t1\t1\t1\t0.3\tnessuno\t0\t0\n", i)).collect();
        let (l, _, w) = parse_lights(&(many + "a\tprobe\t0.5\t0.6\na\tprobe\t0.4\t0.6\n"));
        assert_eq!((l.len(), w.len()), (MAX_LAMPS, 7), "{:?}", w); // 30 lamps -> 24 + 6 warnings, + second probe
    }

    #[test]
    fn flicker_deterministic_bounded() {
        // same values as the python twin (hash32 of the offline twin)
        assert_eq!((hash32(0), hash32(1), hash32(123456)), (0, 0x688990c0, 0xbd2111c0));
        assert!((flicker(Flicker::Bulb, 0.05, 0.7, 1000, 12.3) - 0.98381653).abs() < 1e-6);
        assert!((flicker(Flicker::Bulb, 0.05, 2.0, 1000, 100.0) - 1.02227405).abs() < 1e-6);
        assert!((flicker(Flicker::Neon, 0.12, 8.0, 1001, 0.0) - 0.89975725).abs() < 1e-6);
        for (st, amp, hz) in [(Flicker::Bulb, 0.05f32, 0.7f32), (Flicker::Bulb, 0.05, 2.0), (Flicker::Neon, 0.12, 8.0)] {
            let s1: Vec<f32> = (0..600).map(|k| flicker(st, amp, hz, 1000, k as f64 / 60.0)).collect();
            let s2: Vec<f32> = (0..600).map(|k| flicker(st, amp, hz, 1000, k as f64 / 60.0)).collect();
            assert_eq!(s1, s2, "flicker: deterministic");
            assert!(s1.iter().all(|x| (x - 1.0).abs() <= amp + 1e-6 && (x - 1.0).abs() <= 0.15), "flicker: within ±15 %");
            if st == Flicker::Neon {
                assert!(s1.iter().all(|&x| x <= 1.0 + 1e-6), "neon: dips only");
            }
        }
        assert_eq!(flicker(Flicker::None, 0.1, 5.0, 1000, 3.0), 1.0);
        assert_eq!(flicker(Flicker::Bulb, 0.1, 5.0, 1000, f64::NAN), 1.0);
    }

    #[test]
    fn native_lights_off_by_default_and_caps() {
        let (l, p, _) = parse_lights(T);
        let lr = lamps_for(&l, "mo_0_ddtws");
        let pr = probe_for(&p, "mo_0_ddtws");
        assert!(!native_lights(&lr, pr, &SceneParams::default(), 1.0).active(), "default: everything off");
        let on = SceneParams { master: 1, glow: 1, probe: 1, ..SceneParams::default() };
        let n = native_lights(&lr, pr, &on, 1.0);
        assert_eq!((n.nlamp, n.probe_on), (2, 1));
        assert!((n.lamp[0][3] - 0.64).abs() < 1e-6 && (n.probe_strength - 0.6).abs() < 1e-6, "flicker off: table intensity");
        let n2 = native_lights(&lr, pr, &SceneParams { glow_strength: 2.0, probe_strength: 2.0, ..on }, 1.0);
        assert!((n2.lamp[0][3] - I_MAX).abs() < 1e-6 && (n2.probe_strength - 1.0).abs() < 1e-6, "tetti");
        let n3 = native_lights(&lr, pr, &SceneParams { glow_strength: 0.0, ..on }, 1.0);
        assert_eq!(n3.nlamp, 0);
        let nf = native_lights(&lr, pr, &SceneParams { flicker: 1, ..on }, 12.3);
        assert!((nf.lamp[0][3] / 0.64 - 1.0).abs() <= 0.05 + 1e-5 && nf.lamp[1][3] == n.lamp[1][3], "flicker only on bulb");
        assert!(!native_lights(&lr, pr, &SceneParams { master: 0, ..on }, 1.0).active());
        assert_eq!(std::mem::size_of::<NativeLights>(), 856, "MAX_LAMPS 24 (16 + 2 x 24 x 16 + nocc, pad, occ[8][2])");
        assert_eq!(std::mem::size_of::<SceneParams>(), 160, "+ Next-Gen (64)");
        // Flicker amplitude slider capped at +-15%.
        for k in 0..600 {
            let t = k as f64 / 60.0;
            let a = native_lights(&lr, pr, &SceneParams { flicker: 1, flicker_strength: 2.0, ..on }, t).lamp[0][3] / 0.64;
            assert!((a - 1.0).abs() <= 0.10 + 1e-5);
            let z = native_lights(&lr, pr, &SceneParams { flicker: 1, flicker_strength: 0.0, ..on }, t).lamp[0][3];
            assert!((z - 0.64).abs() < 1e-6);
        }
        let t = room_text(&lr, pr, &on);
        assert!(t.contains("2 lamps (glow ON x1.00") && t.contains("probe ON torso line 0.441 strength 0.60 -> effective 0.600"), "{}", t);
        let s = lights_slider_line(5, "mo_0_ddtws", &lr, pr, &SceneParams { flicker: 1, ..on });
        assert!(s.contains("flicker ON x1.00 (frame 5)") && s.contains("flicker ON x1.00 on 1"), "{}", s);
        assert!(lights_f8_line(9, "", &[], None, &on).contains("room ?: lights: no lamps; no probe"));
    }

    fn scene(w: i32, h: i32) -> (Vec<[f32; 3]>, Vec<f32>) {
        let mut c = vec![[0.2f32, 0.3, 0.4]; (w * h) as usize];
        let mut z = vec![0f32; (w * h) as usize];
        for y in 0..h {
            for x in 0..w {
                // background: more bright on the right; character: rectangle to the center
                c[(y * w + x) as usize] = [0.1 + 0.6 * x as f32 / w as f32, 0.15 + 0.3 * x as f32 / w as f32, 0.2];
                if (x - w / 2).abs() < 10 && y > 10 && y < 60 {
                    z[(y * w + x) as usize] = 0.5;
                    c[(y * w + x) as usize] = [0.5, 0.4, 0.3];
                }
            }
        }
        (c, z)
    }

    #[test]
    fn glow_props() {
        let (w, h) = (160, 120);
        let (c, z) = scene(w, h);
        let m = Mask { w, h, z: &z, bg: None, occ: &[] };
        let mut nl = NativeLights::none();
        nl.nlamp = 2;
        nl.lamp[0] = [0.5, 0.25, 0.25, 0.64]; // top the character, radius 30 px
        nl.lcol[0] = [1.0, 0.88, 0.62, 0.0];
        nl.lamp[1] = [0.1, 0.2, 0.1, 0.95];
        nl.lcol[1] = [1.0, 1.0, 1.0, 0.0];
        let out = cpu_lights(&Color { w, h, c: &c }, &c, &m, &nl);
        let (mut changed, mut max_add) = (0, 0f32);
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) as usize;
                let (a, b) = (c[i], out[i]);
                let d = (0..3).map(|k| (b[k] - a[k]).abs()).fold(0f32, f32::max);
                let near_mask = (-1..=1).any(|j| (-1..=1).any(|ii| m.at(x + ii, y + j) != 0.0));
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let inside = (0..2).any(|k| {
                    let l = nl.lamp[k];
                    ((px - l[0] * w as f32).powi(2) + (py - (1.0 - l[1]) * h as f32).powi(2)).sqrt() < wide_r(l[2] * h as f32, h as f32)
                });
                if d > 0.0 {
                    changed += 1;
                    assert!(inside && !near_mask, "altered only inside radii and outside dilated mask ({}, {})", x, y);
                    assert!((0..3).all(|k| b[k] >= a[k] - 1e-6 && b[k] <= 1.0), "screen blend only brightens, never > 1");
                }
                max_add = max_add.max(d);
            }
        }
        assert!(changed > 1000 && max_add <= 0.95 + 1e-5, "{} {}", changed, max_add);
        // one box per lamp; every altered pixel lies inside at least one
        let bx = glow_boxes(&nl, w, h);
        assert_eq!(bx.len(), 2, "one scissor box per lamp covering wide layer");
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) as usize;
                if out[i] != c[i] {
                    assert!(bx.iter().any(|b| x >= b[0] && x < b[0] + b[2] && y >= b[1] && y < b[1] + b[3]), "({}, {}) outside scissor boxes", x, y);
                }
            }
        }
        assert!(glow_boxes(&NativeLights::none(), w, h).is_empty());
    }

    #[test]
    fn probe_props() {
        let (w, h) = (160, 120);
        let (c, z) = scene(w, h);
        let m = Mask { w, h, z: &z, bg: None, occ: &[] };
        let col = Color { w, h, c: &c };
        let mip = probe_mip(&col, &m);
        assert_eq!(mip.len(), 300);
        // the character (0.5, 0.4, 0.3) does not enter the mip: the cells below it have the background colour
        let cell = mip[(2 * PROBE_W + 8) as usize];
        assert!((cell[2] - 0.2).abs() < 1e-5 && (cell[0] - 0.5).abs() > 0.05, "{:?}", cell);
        let full = mip[(2 * PROBE_W + 10) as usize];
        assert!((full[0] - 0.5).abs() < 1e-5 && (full[2] - 0.3).abs() < 1e-5, "fully covered cell averages all samples {:?}", full);
        let mut nl = NativeLights::none();
        nl.probe_on = 1;
        nl.probe_v = 0.6;
        nl.probe_strength = 0.6;
        let out = cpu_lights(&col, &c, &m, &nl);
        let lim = (2f32.powf(-0.5 * 0.6) - 1e-4, 2f32.powf(0.5 * 0.6) + 1e-4);
        for i in 0..c.len() {
            if z[i] == 0.0 {
                assert_eq!(out[i], c[i], "outside mask: unchanged");
            } else {
                for k in 0..3 {
                    let g = out[i][k] / c[i][k];
                    assert!(g >= lim.0 && g <= lim.1, "gain {} outside +-0.5 stop^0.6", g);
                }
            }
        }
        // Blacks stay black; strength 0 = unchanged; equal probe/ref = gain 1.
        assert_eq!(probe_gain([0.3, 0.3, 0.3], [0.3, 0.3, 0.3], 1.0).map(|x| (x * 1e5).round() / 1e5), [1.0, 1.0, 1.0]);
        assert_eq!(probe_gain([0.9, 0.1, 0.1], [0.1, 0.1, 0.1], 0.0), [1.0, 1.0, 1.0]);
        let g = probe_gain([0.0, 0.0, 0.0], [0.3, 0.3, 0.3], 1.0);
        assert!(g.iter().all(|x| x.is_finite() && *x >= 0.7071 - 1e-4 && *x <= 1.4143));
        let g = probe_gain([0.8, 0.8, 0.8], [0.1, 0.1, 0.1], 1.0);
        assert!(g.iter().all(|x| (x - 2f32.sqrt()).abs() < 1e-4), "cap +0.5 stops {:?}", g);
        // Luminance change sign matches (probe - reference).
        let rf = probe_ref(&mip, 0.6);
        let left = probe_sample(&mip, 0.1, 0.4);
        let gl = probe_gain(left, rf, 0.6);
        assert!(dot(gl, LUMA) < 1.0 && dot(left, LUMA) < dot(rf, LUMA));
        let right = probe_sample(&mip, 0.9, 0.4);
        assert!(dot(probe_gain(right, rf, 0.6), LUMA) > 1.0);
    }

    /// with the background Z, hidden pixels do not take the probe, they enter the mip, they do not cover the halo;
    /// Zero or absent background Z produces identical output to unoccluded pass.
    #[test]
    fn occlusion_props() {
        let (w, h) = (160, 120);
        let (c, z) = scene(w, h);
        // Foreground wall covering right half of character (Z 0.9 > 0.5); background behind elsewhere (0.3).
        let bg: Vec<f32> = (0..w * h).map(|i| if i % w >= w / 2 { 0.9 } else { 0.3 }).collect();
        let zero = vec![0f32; (w * h) as usize];
        let col = Color { w, h, c: &c };
        let m3 = Mask { w, h, z: &z, bg: None, occ: &[] };
        let m0 = Mask { w, h, z: &z, bg: Some(&zero), occ: &[] };
        let m4 = Mask { w, h, z: &z, bg: Some(&bg), occ: &[] };
        let mut nl = NativeLights::none();
        nl.probe_on = 1;
        nl.probe_v = 0.6;
        nl.probe_strength = 0.6;
        nl.nlamp = 1;
        nl.lamp[0] = [0.56, 0.6, 0.2, 0.64]; // over hidden half
        nl.lcol[0] = [1.0, 0.88, 0.62, 0.0];
        let o3 = cpu_lights(&col, &c, &m3, &nl);
        assert_eq!(o3, cpu_lights(&col, &c, &m0, &nl), "zero bg Z matches unoccluded bit-for-bit");
        let o4 = cpu_lights(&col, &c, &m4, &nl);
        let (mut hid, mut vis, mut glow_hid) = (0, 0, 0);
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) as usize;
                if z[i] == 0.0 {
                    continue;
                }
                assert_eq!(m4.vis(x, y), x < w / 2);
                if !m4.vis(x, y) {
                    hid += 1;
                    // No probe on hidden pixels (only halo reaches them).
                    let g = glow_px(&nl, &m4, x, y, c[i]);
                    assert_eq!(o4[i], g, "O1a ({}, {})", x, y);
                    let far_from_vis = (-1..=1).all(|j| (-1..=1).all(|k| !m4.vis(x + k, y + j)));
                    if g != c[i] && far_from_vis {
                        glow_hid += 1;
                    }
                } else {
                    vis += 1;
                }
            }
        }
        assert!(hid > 400 && vis > 400 && glow_hid > 100, "{} {} {}", hid, vis, glow_hid);
        // Mip includes hidden pixels (foreground wall): cell under right half picks up wall color.
        let mip4 = probe_mip(&col, &m4);
        let mip3 = probe_mip(&col, &m3);
        assert_ne!(mip4, mip3);
        let nd = mip4.iter().zip(&mip3).filter(|(a, b)| a != b).count();
        assert!(nd > 0 && nd <= 16, "mip cells changed only under hidden half: {}", nd);
        // Character fully in front of background = full mask.
        let back = vec![0.1f32; (w * h) as usize];
        let mb = Mask { w, h, z: &z, bg: Some(&back), occ: &[] };
        assert_eq!(cpu_lights(&col, &c, &mb, &nl), o3, "unoccluded character matches baseline");
        // Epsilon: equal Z within 0.002 counts as visible.
        let near: Vec<f32> = vec![0.5 + 0.0019; (w * h) as usize];
        assert!(Mask { w, h, z: &z, bg: Some(&near), occ: &[] }.vis(w / 2, 30));
        let far: Vec<f32> = vec![0.5 + 0.0021; (w * h) as usize];
        assert!(!Mask { w, h, z: &z, bg: Some(&far), occ: &[] }.vis(w / 2, 30));
    }

    /// deterministic dips, multiplier in [0.50, 1], at most 3 strong events in every 1 s window
    #[test]
    fn flicker_dips() {
        let strong = |s: &[f32]| -> Vec<usize> {
            let mut on = Vec::new();
            let mut prev = false;
            for k in 1..s.len() {
                let f = (s[k] - s[k - 1]).abs() > 0.10;
                if f && !prev {
                    on.push(k);
                }
                prev = f;
            }
            on
        };
        let mut total = 0;
        for (amp, hz) in [(0.40f32, 0.8f32), (0.35, 1.5), (0.50, 2.0)] {
            for sl in [0.0f32, 0.5, 1.0, 1.5, 2.0] {
                let depth = (amp * sl).min(DIP_MAX);
                for seed in 1000..1008u32 {
                    let s1: Vec<f32> = (0..3600).map(|k| flicker(Flicker::Dip, depth, hz, seed, k as f64 / 60.0)).collect();
                    let s2: Vec<f32> = (0..3600).map(|k| flicker(Flicker::Dip, depth, hz, seed, k as f64 / 60.0)).collect();
                    assert_eq!(s1, s2, "flicker dips (1)");
                    assert!(s1.iter().all(|&x| x >= 1.0 - depth - 1e-6 && x >= 0.5 - 1e-6 && x <= 1.0 + 1e-6), "flicker dips (2)");
                    let on = strong(&s1);
                    for (i, &a) in on.iter().enumerate() {
                        let n = on[i..].iter().take_while(|&&b| b < a + 60).count();
                        assert!(n <= 3, "flicker dips (3): {} strong events in 1 s (amp {} hz {} slider {} seed {})", n, amp, hz, sl, seed);
                    }
                    if sl == 1.0 {
                        total += on.len();
                    }
                    if sl == 0.0 {
                        assert!(s1.iter().all(|&x| x == 1.0));
                    }
                }
            }
        }
        assert!(total > 100, "the dips are present: {}", total);
        // Cross-check against the offline Python twin: fall, hold, recovery of the first mo_0 dip.
        for (t, v) in [(0.26, 0.84164648), (0.30, 0.6), (0.40, 0.75972559), (10.0, 1.0)] {
            assert!((flicker(Flicker::Dip, 0.40, 0.8, 1000, t) - v).abs() < 1e-5, "cali {} {}", t, flicker(Flicker::Dip, 0.40, 0.8, 1000, t));
        }
        assert!((flicker(Flicker::Dip, 0.35, 1.5, 1000, 0.13) - 0.672432).abs() < 1e-5);
        // Cap at 0.50 even with slider at 2.0; off by default.
        let l = Lamp { room: "a".into(), name: "x".into(), u: 0.5, v: 0.5, radius: 0.05, col: [1.0; 3], intensity: 0.64, flicker: Flicker::Dip, amp: 0.40, hz: 0.8, beam: true };
        let d = SceneParams::default();
        assert_eq!(d.flicker, 0);
        assert!((0..3600).all(|k| lamp_intensity(&l, 0, &d, k as f64 / 60.0) == (0.64 * d.glow_strength).clamp(0.0, I_MAX)));
        let on = SceneParams { master: 1, glow: 1, flicker: 1, flicker_strength: 2.0, ..Default::default() };
        let mn = (0..36000).map(|k| lamp_intensity(&l, 0, &on, k as f64 / 60.0)).fold(1.0f32, f32::min);
        assert!(mn >= 0.64 * 0.5 - 1e-5 && mn < 0.64 * 0.55, "{}", mn);
        // Table limits: dip up to 0.50 @ 2 bands/s; neon stays at 0.15.
        for (row, ok) in [
            ("a\tlamp\tx\t0.5\t0.5\t0.05\t1\t1\t1\t0.3\tcali\t0.50\t2.0", true),
            ("a\tlamp\tx\t0.5\t0.5\t0.05\t1\t1\t1\t0.3\tcali\t0.51\t1.0", false),
            ("a\tlamp\tx\t0.5\t0.5\t0.05\t1\t1\t1\t0.3\tcali\t0.40\t2.1", false),
            ("a\tlamp\tx\t0.5\t0.5\t0.05\t1\t1\t1\t0.3\tneon\t0.16\t8", false),
            ("a\tlamp\tx\t0.5\t0.5\t0.05\t1\t1\t1\t0.3\tneon\t0.15\t8", true),
        ] {
            let (l, _, w) = parse_lights(row);
            assert_eq!(l.len() == 1 && w.is_empty(), ok, "{} {:?}", row, w);
        }
        let neon = Lamp { flicker: Flicker::Neon, amp: 0.15, hz: 8.0, ..l.clone() };
        assert!((0..3600).all(|k| { let x = lamp_intensity(&neon, 1, &on, k as f64 / 60.0) / (0.64 * on.glow_strength * NEON_GLOW_BOOST); x >= 1.0 - NEON_AMP_MAX - 1e-5 && x <= 1.0 + 1e-5 })); // boosted neon range
        // Production table: two dip bulbs and neon 0.15 @ 8 Hz.
        let (l, _, w) = parse_lights(include_str!("../retrorbis_grim-scene.tsv"));
        assert!(w.is_empty(), "{:?}", w);
        let f = |r: &str, n: &str| l.iter().find(|x| x.room == r && x.name == n).map(|x| (x.flicker, x.amp, x.hz)).unwrap();
        assert_eq!(f("mo_0_ddtws", "soffitto"), (Flicker::Dip, 0.40, 0.8));
        assert_eq!(f("ga_0_elerv", "lampada_muro"), (Flicker::Dip, 0.35, 1.5));
        assert_eq!(f("ga_0_elerv", "neon_soffitto"), (Flicker::Neon, 0.15, 8.0));
    }

    /// 24 lamps per room, struct shared with retrorbis_grim_scene.h
    #[test]
    fn max_lamps_24() {
        assert_eq!(MAX_LAMPS, 24);
        let many: String = (0..24).map(|i| format!("a\tlamp\tl{}\t0.5\t0.5\t0.05\t1\t1\t1\t0.3\tnessuno\t0\t0\n", i)).collect();
        let (l, _, w) = parse_lights(&many);
        assert!(l.len() == 24 && w.is_empty());
        let on = SceneParams { master: 1, glow: 1, ..SceneParams::default() };
        let refs: Vec<&Lamp> = l.iter().collect();
        assert_eq!(native_lights(&refs, None, &on, 1.0).nlamp, 24);
        assert!(FS_GLOW.contains("u_lamp[24]") && FS_GLOW.contains("k < 24"));
    }

    /// Two-layer halo: full core, soft wide layer, continuous zero at edge (no ring).
    #[test]
    fn dual_halo() {
        let (r, h) = (30.0f32, 1440.0f32);
        assert!((halo(0.0, r, h) - (1.0 + HALO_WIDE_K)).abs() < 1e-6);
        let rw = wide_r(r, h);
        assert!((rw - 78.0).abs() < 1e-4 && wide_r(500.0, h) == HALO_WIDE_MAX * h);
        assert!(halo(r * 1.5, r, h) > 0.0 && halo(r * 1.5, r, h) < HALO_WIDE_K, "wide layer beyond core");
        assert!(halo(rw - 0.01, r, h) < 1e-6 && halo(rw, r, h) == 0.0, "smooth zero edge");
        let mut prev = halo(0.0, r, h);
        for k in 1..200 {
            let v = halo(k as f32 * rw / 200.0, r, h);
            assert!(v <= prev + 1e-6 && prev - v < 0.05, "monotonic without steps ({})", k);
            prev = v;
        }
    }

    /// (playtest): flicker `baglioris` = glow only, no beam and no boost / minimum radius of the neon;
    /// Verifies Cafe Calavera green screens at low glow and hl_1 beams on 6 lamps (cap 24).
    #[test]
    fn glow_without_beam() {
        let t = "a\tlamp\tx\t0.5\t0.2\t0.020\t0.10\t1.00\t0.20\t0.100\tbagliore\t0.00\t0.0\na\tlamp\ty\t0.6\t0.2\t0.020\t1\t1\t1\t0.320\tnessuno\t0.00\t0.0\n";
        let (l, _, w) = parse_lights(t);
        assert!(w.is_empty(), "{:?}", w);
        assert!(!l[0].beam && l[0].flicker == Flicker::None && l[1].beam);
        assert_eq!(cone_weight(&l[0]), 0.0);
        assert_eq!(cone_weight(&l[1]), 1.0);
        let on = SceneParams { master: 1, glow: 1, flicker: 1, ..SceneParams::default() };
        let refs: Vec<&Lamp> = l.iter().collect();
        let n = native_lights(&refs, None, &on, 0.5);
        assert!((n.lamp[0][2] - 0.020).abs() < 1e-6 && (n.lamp[0][3] - 0.100).abs() < 1e-5 && n.lcol[0][3] == 0.0 && n.lcol[1][3] == 1.0, "{:?} {:?}", n.lamp[0], n.lcol[0]);
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("retrorbis_grim-scene.tsv");
        let (all, _, w) = parse_lights(&std::fs::read_to_string(&p).unwrap());
        assert!(w.is_empty(), "{:?}", w);
        let cafe: Vec<&Lamp> = all.iter().filter(|l| l.room.starts_with("hl_")).collect();
        assert!(cafe.iter().all(|l| l.flicker != Flicker::Neon), "no neon in Cafe Calavera");
        let verdi: Vec<&&Lamp> = cafe.iter().filter(|l| l.name.starts_with("schermo_verde_")).collect();
        assert!(verdi.len() == 12 && verdi.iter().all(|l| !l.beam && l.intensity <= 0.100 + 1e-6 && l.radius <= 0.025 + 1e-6), "{}", verdi.len());
        let mut f: Vec<&str> = cafe.iter().filter(|l| l.room == "hl_1_elews" && cone_weight(l) > 0.0 && l.v < 0.45).map(|l| l.name.as_str()).collect();
        f.sort();
        assert_eq!(f, ["faretto_1", "lampadario_1", "lampadario_2", "luce_c5", "luce_c7", "luce_c9"]);
        for r in ["hl_0_dorrv", "hl_1_elews", "hl_2_glot", "lo_0_tubws"] {
            assert!(all.iter().filter(|l| l.room == r).count() <= MAX_LAMPS, "{}", r);
        }
        let a = all.iter().find(|l| l.room == "lo_0_tubws" && l.name == "applique_bronzo").unwrap();
        assert!((a.u - 0.660).abs() < 1e-6 && (a.v - 0.245).abs() < 1e-6 && a.beam);
    }

    /// Verifies neon boost parameters (amplitude, intensity, minimum radius).
    #[test]
    fn neon_boost() {
        let t = "nl_2_neoha\tlamp\tneon_tubo\t0.786\t0.310\t0.030\t0.82\t0.81\t1.00\t0.450\tneon\t0.06\t7.0\n";
        let (l, _, w) = parse_lights(t);
        assert!(w.is_empty());
        let on = SceneParams { master: 1, glow: 1, flicker: 1, ..SceneParams::default() };
        let refs: Vec<&Lamp> = l.iter().collect();
        let (mut lo, mut hi) = (1f32, 0f32);
        for k in 0..1200 {
            let n = native_lights(&refs, None, &on, k as f64 / 60.0);
            assert!((n.lamp[0][2] - NEON_MIN_R).abs() < 1e-6);
            lo = lo.min(n.lamp[0][3]);
            hi = hi.max(n.lamp[0][3]);
        }
        assert!((hi - 0.45 * NEON_GLOW_BOOST).abs() < 1e-4, "{}", hi);
        assert!(lo < hi * 0.90, "cali visibili: {} {}", lo, hi);
    }

    /// Verifies downward directional volumetric beams, boosted neon, and per-lamp beam weight.
    #[test]
    fn cone_streaks_mist_neon() {
        let h = 1440.0;
        assert!(cone_shape(0.0, 120.0, 20.0, h) > 0.4, "beam present below lamp");
        assert_eq!(cone_shape(0.0, -60.0, 20.0, h), 0.0, "no beam above lamp");
        assert_eq!(cone_shape(900.0, 300.0, 20.0, h), 0.0, "no beam outside cone");
        assert_eq!(cone_shape(0.0, CONE_TAIL * cone_len(20.0, h) * h + 1.0, 20.0, h), 0.0);
        assert!(cone_shape(60.0, 300.0, 20.0, h) > 0.0 && cone_shape(60.0, 60.0, 20.0, h) == 0.0, "the fan widens going down");
        for k in 0..50 {
            let (dx, dy) = (k as f32 * 13.0 - 300.0, k as f32 * 21.0 + 5.0);
            assert!((0.0..=1.0).contains(&cone_shape(dx, dy, 20.0, h)));
        }
        let b = cone_box(500.0, 1300.0, 20.0, h);
        assert!(b[1] < 1300.0 - 0.8 * h && b[0] < 500.0 - 0.45 * h && b[2] > 500.0 + 0.45 * h, "{:?}", b);
        for s in ["float cone(", "lp.y - p.y", "atan(d.x, y)", "fbm(", "u_time", "u_cone", "sqrt(max(u_lamp[k].w, 0.0)) * g", "mix(p, lp,", "misttint(vec2 p, vec3 lc)", "misttint(p, u_lcol[k])", "isnan(keep)", "0.92 * smoothstep(0.0, 0.26, occ / 14.0)", "float tn", "out float tn"] {
            assert!(FS_GLOW.contains(s), "{}", s);
        }
        assert!(!FS_GLOW.contains("float rays("));
        assert!(NEON_AMP_BOOST >= 3.5 && NEON_AMP_MAX >= 0.55 && NEON_GLOW_BOOST >= 1.7 && NEON_MIN_R >= 0.075);
        let t = "nl_2_neoha\tlamp\tneon_tubo\t0.786\t0.310\t0.030\t0.82\t0.81\t1.00\t0.450\tneon\t0.06\t7.0\n\
nl_2_neoha\tlamp\tlampione\t0.300\t0.100\t0.050\t1.00\t0.90\t0.70\t0.600\tnessuno\t0\t0\n";
        let (l, _, w) = parse_lights(t);
        assert!(w.is_empty() && l.len() == 2);
        let on = SceneParams { master: 1, glow: 1, flicker: 1, ..SceneParams::default() };
        let refs: Vec<&Lamp> = l.iter().collect();
        let n = native_lights(&refs, None, &on, 1.0);
        assert!(n.nlamp == 2 && n.lcol[0][3] == 0.0 && (n.lcol[1][3] - 1.0).abs() < 1e-6, "neon has no beam");
    }

    /// dosed beams: short and proportional to the radius, haze tail, low lamps without beam, neon without beam,
    /// volumetric shadow with 14 taps and IGN jitter, low-contrast streaks, attenuation on light backgrounds
    #[test]
    fn cone_calibration() {
        // Balanced beam gain.
        let h = 1440.0;
        assert!((CONE_GAIN - 0.34).abs() < 1e-6 && NEON_CONE == 0.0);
        assert!((cone_len(0.030 * h, h) - 0.36).abs() < 1e-6 && (cone_len(0.090 * h, h) - 0.48).abs() < 1e-6);
        assert!(cone_len(0.2 * h, h) == 0.48 && CONE_TAIL * CONE_LEN_MAX < CONE_LEN, "C++ scissor box contains full beam");
        let mut prev = 1.0;
        for k in 9..40 {
            let v = cone_shape(0.0, k as f32 * 12.0, 0.09 * h, h);
            assert!(v <= prev + 1e-6, "dissolve {} {}", k, v);
            prev = v;
        }
        assert!(cone_shape(0.0, 1.2 * 0.48 * h, 0.09 * h, h) > 0.0, "coda di nebbiolina oltre il nucleo");
        assert!(cone_shape(0.0, 0.4 * h, 0.06 * h, h) > (-1.6f32 * 0.4 / 0.42).exp() * 0.0, "softer falloff");
        assert_eq!(cone_low((1.0 - 0.30) * h, h), 1.0);
        assert!(cone_low((1.0 - 0.455) * h, h) < 0.06);
        assert_eq!(cone_low((1.0 - 0.48) * h, h), 0.0);
        for s in ["CONE_GAIN = 0.34", "CONE_LEN_MIN = 0.36, CONE_LEN_MAX = 0.48, CONE_TAIL = 1.95", "1.0 - lp.y / u_size.y", "smoothstep(0.36, 0.45",
                  "k < 14", "ign(p)", "0.84 + 0.16 *", "exp(-1.05 * max(t, 0.0))", "float bright = mix(1.0, 0.62", "0.85 + 1.30 * mist", "double layer",
                  "length(sp - lp) < 1.15 * r", "max(r, 1e-3)", "max(y * CONE_TAN, 1e-4)", "clamp((vec3(1.0) - keep) * kk, 0.0, 1.0)", "cov / 17.0", "0.85 * nearl"] {
            assert!(FS_GLOW.contains(s), "{}", s);
        }
        assert!(!FS_GLOW.contains("k <= 5") && !FS_GLOW.contains("exp(-1.6 *"));
    }

    /// Smooth probe EMA: converges without jumps and resets cleanly after a time jump.
    #[test]
    fn probe_smoothing() {
        let (mut v, target) = ([0.2f32, 0.2, 0.2], [0.8f32, 0.6, 0.4]);
        let mut last = v;
        for _ in 0..120 {
            v = probe_ema(v, target, 1.0 / 60.0);
            assert!((v[0] - last[0]).abs() <= 0.6 * (1.0 - (-1.0f32 / 60.0 / PROBE_TAU).exp()) + 1e-6, "no sudden jump");
            assert!(v[0] >= last[0] && v[0] <= target[0] + 1e-6);
            last = v;
        }
        assert!((v[0] - 0.8).abs() < 0.01, "converge in 2 s: {:?}", v);
        assert_eq!(probe_ema([0.1; 3], [0.9; 3], 2.0), [0.9; 3]);
        assert_eq!(probe_ema_alpha(-1.0, PROBE_TAU), 1.0);
        let mip: Vec<[f32; 3]> = (0..300).map(|i| [((i % 20) as f32) / 19.0; 3]).collect();
        let a = probe_sample3(&mip, 0.5, 0.5)[0];
        assert!((a - probe_sample(&mip, 0.5, 0.5)[0]).abs() < 1e-5, "linear gradient unchanged by smoothing");
        assert!(FS_PMIP.contains("u_tk") && crate::scene::FS_REFL.contains("probe3("));
    }

    /// the haze goes from the light colour to the background colour (red carpet = warm reddish haze, not pale grey)
    #[test]
    fn mist_takes_background_color() {
        let lamp = [1.0, 0.92, 0.75];
        let red_carpet = [0.45, 0.07, 0.05];
        let near = mist_color(red_carpet, lamp, 0.0);
        assert_eq!(near, lamp, "near bulb preserves lamp color");
        let far = mist_color(red_carpet, lamp, 1.0);
        assert!(far[0] > far[1] * 1.8 && far[0] > far[2] * 1.8, "tail tints toward background: {:?}", far);
        let mid = mist_color(red_carpet, lamp, 0.5);
        assert!(mid[1] < lamp[1] && mid[1] > far[1], "continuous color transition: {:?}", mid);
        for tn in 0..=20 {
            let c = mist_color(red_carpet, lamp, tn as f32 / 20.0);
            assert!(c.iter().all(|v| v.is_finite() && (0.0..=1.0).contains(v)));
        }
        let black = mist_color([0.0, 0.0, 0.0], lamp, 1.0);
        assert!(black.iter().all(|v| v.is_finite() && *v >= 0.0 && *v <= 1.0), "black background: no NaN");
        let neg = mist_color([-1.0, f32::MIN_POSITIVE, 2.0], lamp, 0.7);
        assert!(neg.iter().all(|v| v.is_finite()));
    }
}
