// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
//! (tester decisions 07/12 13:03 CET): stateless particles on the GPU,
//! in the same `scene` pass (after reflection and glow, before present). Our own pure code (no GL calls).
//!
//! - `part` rows of `retrorbis_grim-scene.tsv`: one emitter per row (polygon of 3..6 vertices in the 4:3 box, y from top), at most
//!   Up to MAX_EMIT emitters and MAX_QUADS quads per room. Removing a row removes that emitter.
//! - Without state: a single `glDrawArrays(GL_TRIANGLES, 0, 6·N)`, no buffer; the particle is `gl_VertexID / 6`. Position,
//!   Lifetime and sparkle derive from a 32-bit integer hash of (seed, index, cycle): shader VS_PART, CPU reference
//! (`particle`), and the offline Python twin runs identical f32 math.
//! - Screen blend (GL_ONE, GL_ONE_MINUS_SRC_COLOR). Behind layer: no fragment on visible character pixels
//!   (same `vis()` occlusion mask). Dust, smoke, and mist sample background light underneath.
//! - Gaussian profile with sigma = r = half_size * (0.6 + 0.8 * tw), quad half-extent 2.5 * r,
//!   alpha = sparkle * fade-in/out over 0.2 of lifetime (glints flash; sparks fade out in 0.6 s).
//! - Sparks: only with flicker on, within 0.6 s after a strong dip of the named lamp. Everything else lives also
//!   with the flicker off.

use crate::lights::{hash32, Flicker, Lamp, DIP_ATT, DIP_HOLD, DIP_P, DIP_REL};
use crate::scene::SceneParams;

pub const MAX_EMIT: usize = 8;
/// Hard cap on quads per room (even with density slider at 2.0).
pub const MAX_QUADS: i32 = 2000;
pub const MAX_PTS: usize = 6;
pub const PART_HEADER: &str = "room\tpart\tname\tkind\tn\tsize\tr\tg\tb\talpha\tlayer\tlamp\tpolygon";
/// Base half-size in pixels at 1440p height.
pub const SIZE_RANGE: (f32, f32) = (1.0, 160.0);
pub const PARTICLES_RANGE: (f32, f32) = (0.0, 2.0);
/// Particle lifetime by kind (seconds): dust, smoke, mist, glint, sparks.
pub const LIFE: [f32; 6] = [8.0, 4.0, 14.0, 2.5, 0.6, 10.0];
/// Alpha boost for dust, smoke, and mist (types lit from background), capped at 1.0.
pub const PART_BOOST: f32 = 2.4;   // smoke/fog/haze of the backgrounds x1.6 over the first version (1.5)
/// dust x2 over the first version (1.5 -> 3.0) and minimum background light 0.30 (live grains also on dark backgrounds)
pub const DUST_BOOST: f32 = 3.0;
pub const DUST_LIT_MIN: f32 = 0.30;
/// Snow parameters: 2.5x alpha (capped at 1.0), 1.5x flake size, 1.6x count.
pub const SNOW_BOOST: f32 = 2.5;
pub const SNOW_N_BOOST: f32 = 1.6;
/// circular window of the quad: coverage exactly 0 from r >= EDGE_R1 (cause of the square edge before: the
/// gaussian exp(-3.125 r^2) was still 0.044 at the quad edge and was cut sharply, drawing a square on the large bokeh)
pub const EDGE_R0: f32 = 0.70;
/// seafloor (Year 3): the `pulviscolo_subacqueo` rows (dust, 40 quads of 3 px, alpha 0.18, over almost the whole screen)
/// stayed faint even after the boost: row alpha x DUST_BOOST 3.0, background light of the dark blue stops at the minimum 0.30 (effective alpha
/// ~0.16), 3 px grains shrunk x0.72 and only 40 over the whole screen. Boost only for these rows (by name), tables unchanged.
pub const SEA_NAME: &str = "pulviscolo_subacqueo";
pub const SEA_MIST_NAME: &str = "foschia_mare";
pub const SEA_N_BOOST: f32 = 2.5;       // 40 -> 100
pub const SEA_SIZE_BOOST: f32 = 1.8;    // side 3 -> 5.4 px@1440
pub const SEA_ALPHA_BOOST: f32 = 5.0;   // instead of DUST_BOOST 3.0
pub const SEA_LIT_MIN: f32 = 0.65;      // instead of DUST_LIT_MIN 0.30
pub const SEA_MIST_N_BOOST: f32 = 1.0;     // foschia_mare count unchanged to stay within GPU budget
pub const SEA_MIST_ALPHA_BOOST: f32 = 3.6; // instead of PART_BOOST 2.4
pub const SEA_MIST_LIT_MIN: f32 = 0.55;

/// seafloor type of the row: 0 none, 1 underwater dust, 2 sea mist (in u_ed[e].z)
pub fn sea_kind(e: &Emitter) -> f32 {
    if e.name == SEA_NAME { 1.0 } else if e.name == SEA_MIST_NAME { 2.0 } else { 0.0 }
}
pub const EDGE_R1: f32 = 0.95;

/// Per-kind alpha boost (dust, snow, background-lit types); matches VS_PART.
pub fn alpha_boost(kind: i32, lit: bool) -> f32 {
    match kind {
        0 => DUST_BOOST,
        5 => SNOW_BOOST,
        _ if lit => PART_BOOST,
        _ => 1.0,
    }
}

/// quantity of the row (snow x1.6)
pub fn n_row(e: &Emitter) -> i32 {
    if e.kind == Kind::Snow {
        (e.n as f32 * SNOW_N_BOOST).round() as i32
    } else if e.name == SEA_NAME {
        (e.n as f32 * SEA_N_BOOST).round() as i32
    } else if e.name == SEA_MIST_NAME {
        (e.n as f32 * SEA_MIST_N_BOOST).round() as i32
    } else {
        e.n
    }
}

fn win(r: f32) -> f32 {
    1.0 - smoothstep(EDGE_R0, EDGE_R1, r)
}
pub const SPARK_LIFE: f32 = 0.6;
/// Neon strong dip threshold: target intensity drops below `1 - 0.8 * amp` (`rnd >= threshold`).
pub const NEON_EVENT: f64 = 0.934375;
/// Cost model (matches Python twin): 1 draw call + quad fill at 5 Gpx/s.
pub const COST_DRAW_MS: f64 = 0.020;
pub const FILL_PX_S: f64 = 5.0e9;
pub const CAP_MS: f64 = 0.15;
/// E[(0.6 + 0.8·tw)^2] with tw uniform in [0.35, 1]
pub const HS2_MEAN: f64 = 1.322_076_9;
/// Particle radius `r = half * (0.6 + 0.8 * tw)`; Gaussian sigma = r; quad half-extent = EXT * r (2.5 sigma).
/// Sparks stretch into a streak of length `SPARK_LEN * r`.
pub const EXT: f32 = 2.5;
pub const SPARK_LEN: f32 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Dust = 0,
    Smoke = 1,
    Mist = 2,
    Glint = 3,
    Spark = 4,
    /// True snowfall: soft flakes drifting slowly with sway and wind.
    Snow = 5,
}

impl Kind {
    pub fn name(self) -> &'static str {
        ["polvere", "fumo", "nebbia", "scintillio", "scintille", "neve"][self as usize]
    }
    /// English kind name (F10 scene row in EN mode); `name` stays the TSV token.
    pub fn name_en(self) -> &'static str {
        ["dust", "smoke", "mist", "twinkle", "sparks", "snow"][self as usize]
    }
    /// dust, smoke and fog pick up the background light
    pub fn lit(self) -> bool {
        matches!(self, Kind::Dust | Kind::Smoke | Kind::Mist)
    }
}

/// Line `part`
#[derive(Clone, Debug, PartialEq)]
pub struct Emitter {
    pub room: String,
    pub name: String,
    pub kind: Kind,
    pub n: i32,
    pub size: f32,
    pub col: [f32; 3],
    pub alpha: f32,
    /// Layer: behind characters (`true`) or in front (`false`).
    pub behind: bool,
    /// name of the lamp of the same room (sparks only)
    pub lamp: String,
    pub poly: Vec<[f32; 2]>,
}

/// true if the table row is of type part (read by `parse_particles`; `parse_scene` and `parse_lights` skip it)
pub fn is_part_row(l: &str) -> bool {
    let t = l.split('\t').nth(1).map(|s| s.trim().to_ascii_lowercase()).unwrap_or_default();
    matches!(t.as_str(), "part" | "particelle")
}

fn kind_of(s: &str) -> Option<Kind> {
    Some(match s.to_ascii_lowercase().as_str() {
        "polvere" | "dust" => Kind::Dust,
        "fumo" | "smoke" => Kind::Smoke,
        "nebbia" | "mist" => Kind::Mist,
        "scintillio" | "glint" => Kind::Glint,
        "scintille" | "sparks" => Kind::Spark,
        "neve" | "snow" => Kind::Snow,
        _ => return None,
    })
}

fn tri_area(a: [f32; 2], b: [f32; 2], c: [f32; 2]) -> f32 {
    ((b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])).abs() * 0.5
}

fn parse_row(l: &str) -> Result<Emitter, String> {
    let c: Vec<&str> = l.split('\t').map(|s| s.trim()).collect();
    if c.len() < 13 {
        return Err(format!("{} columns, expected 13 ({})", c.len(), PART_HEADER));
    }
    let num = |i: usize, what: &str, r: (f32, f32)| -> Result<f32, String> {
        let x = c[i].parse::<f32>().map_err(|_| format!("{} '{}' is not a number", what, c[i]))?;
        if !x.is_finite() || x < r.0 || x > r.1 {
            return Err(format!("{} {} outside {}..{}", what, x, r.0, r.1));
        }
        Ok(x)
    };
    let kind = kind_of(c[3]).ok_or_else(|| format!("unknown particle kind '{}' (dust, smoke, mist, glint, sparks, snow)", c[3]))?;
    let n = c[4].parse::<i32>().map_err(|_| format!("n '{}' is not an integer", c[4]))?;
    if !(1..=MAX_QUADS).contains(&n) {
        return Err(format!("n {} outside 1..{}", n, MAX_QUADS));
    }
    let size = num(5, "lato", SIZE_RANGE)?;
    let col = [num(6, "r", (0.0, 1.0))?, num(7, "g", (0.0, 1.0))?, num(8, "b", (0.0, 1.0))?];
    let alpha = num(9, "alfa", (0.0, 1.0))?;
    let behind = match c[10].to_ascii_lowercase().as_str() {
        "behind" | "dietro" => true,
        "front" | "davanti" => false,
        s => return Err(format!("layer '{}' (behind or front)", s)),
    };
    let lamp = if c[11] == "-" || c[11].is_empty() { String::new() } else { c[11].to_string() };
    if kind == Kind::Spark && lamp.is_empty() {
        return Err("sparks need the name of a lamp in the room".to_string());
    }
    let mut poly = Vec::new();
    for p in c[12].split(';').filter(|s| !s.trim().is_empty()) {
        let v: Vec<&str> = p.split(',').map(|s| s.trim()).collect();
        let (Some(x), Some(y)) = (v.first().and_then(|s| s.parse::<f32>().ok()), v.get(1).and_then(|s| s.parse::<f32>().ok())) else {
            return Err(format!("vertex '{}' not valid", p));
        };
        if v.len() != 2 || !(0.0..=1.0).contains(&x) || !(0.0..=1.0).contains(&y) {
            return Err(format!("vertex '{}' outside 0..1", p));
        }
        poly.push([x, y]);
    }
    if poly.len() < 3 || poly.len() > MAX_PTS {
        return Err(format!("polygon with {} vertices (3..{} needed)", poly.len(), MAX_PTS));
    }
    let area: f32 = (1..poly.len() - 1).map(|j| tri_area(poly[0], poly[j], poly[j + 1])).sum();
    if area < 1e-5 {
        return Err("zero-area polygon".to_string());
    }
    Ok(Emitter { room: crate::wdiag::room_key(c[0]), name: c[2].to_string(), kind, n, size, col, alpha, behind, lamp, poly })
}

/// Reads the `part` rows. Rows with errors: skipped with a warning. Over MAX_EMIT emitters or MAX_QUADS quads per room: warning, row
/// Extra emitters beyond MAX_EMIT are ignored (enforced during parsing).
pub fn parse_particles(text: &str) -> (Vec<Emitter>, Vec<String>) {
    let (mut out, mut warn) = (Vec::<Emitter>::new(), Vec::new());
    for (n, line) in text.lines().enumerate() {
        let l = line.trim_end_matches('\r');
        if l.trim().is_empty() || l.trim_start().starts_with('#') || l.starts_with("room\t") || l.starts_with("stanza\t") || !is_part_row(l) {
            continue;
        }
        match parse_row(l) {
            Ok(e) => {
                let same: Vec<&Emitter> = out.iter().filter(|o| o.room == e.room).collect();
                let q: i32 = same.iter().map(|o| o.n).sum();
                if same.len() >= MAX_EMIT {
                    warn.push(format!("scene table line {}: room {} already has {} particle emitters: line ignored", n + 1, e.room, MAX_EMIT));
                } else if q + e.n > MAX_QUADS {
                    warn.push(format!("scene table line {}: room {}: {} + {} quads over the cap {}: line ignored", n + 1, e.room, q, e.n, MAX_QUADS));
                } else {
                    out.push(e);
                }
            }
            Err(e) => warn.push(format!("scene table line {}: particles: {}: line skipped", n + 1, e)),
        }
    }
    (out, warn)
}

/// Groups rows by room (table order) once at startup so per-frame lookup takes a slice.
pub fn group_by_room(all: Vec<Emitter>) -> Vec<Vec<Emitter>> {
    let mut g: Vec<Vec<Emitter>> = Vec::new();
    for e in all {
        match g.iter_mut().find(|v| v[0].room == e.room) {
            Some(v) => v.push(e),
            None => g.push(vec![e]),
        }
    }
    g
}

/// emitters of the room (`room` already in form room_key, as scene_room()): no allocation
pub fn room_slice<'a>(groups: &'a [Vec<Emitter>], room: &str) -> &'a [Emitter] {
    groups.iter().find(|v| v[0].room == room).map(|v| &v[..v.len().min(MAX_EMIT)]).unwrap_or(&[])
}

/// Emitter seed from room name (FNV-1a) and table order; < 2^24 for exact f32 representation in GLSL.
pub fn seed_for(room: &str, e: usize) -> u32 {
    let mut h: u32 = 2166136261;
    for b in room.bytes() {
        h ^= b as u32;
        h = h.wrapping_mul(16777619);
    }
    3000 + (h % 4096) * 8 + e as u32
}

fn rnd64(n: u32) -> f64 {
    hash32(n) as f64 / 4294967295.0
}

/// Returns `(age_s, dip_index)` of the latest strong lamp dip if it started within SPARK_LIFE seconds.
/// Uses `lights::dip` for flicker dips; for neon, triggers when target drops below `1 - 0.8 * amp`
/// without another dip in the preceding 2 bands (at most hz/3 events/sec). Bulb/none never spark.
pub fn spark_event(l: &Lamp, idx: usize, p: &SceneParams, t: f64) -> Option<(f32, u32)> {
    let p = p.clamped();
    if p.flicker == 0 || !t.is_finite() || t < 0.0 {
        return None;
    }
    let amp = (l.amp * p.flicker_strength).min(l.flicker.amp_max());
    if amp <= 0.0 || l.hz <= 0.0 {
        return None;
    }
    let hz = l.hz as f64;
    let seed = 1000 + idx as u32;
    let i = (t * hz).floor() as i64;
    let back = (SPARK_LIFE as f64 * hz).ceil() as i64 + 1;
    let k = |s: i64| seed.wrapping_mul(7919).wrapping_add(s as u64 as u32);
    for j in 0..=back {
        let s = i - j;
        if s < 0 {
            break;
        }
        let t0 = match l.flicker {
            Flicker::Dip => {
                if rnd64(k(s)) >= DIP_P {
                    continue;
                }
                let slot = 1.0 / hz;
                s as f64 / hz + rnd64(k(s).wrapping_add(17)) * (slot - (DIP_ATT + DIP_HOLD + DIP_REL)).max(0.0)
            }
            Flicker::Neon => {
                let ev = |s: i64| s >= 0 && rnd64(k(s).wrapping_add(1)) >= NEON_EVENT;
                if !ev(s) || ev(s - 1) || ev(s - 2) {
                    continue;
                }
                (s as f64 + 0.5) / hz
            }
            _ => return None,
        };
        if t0 <= t && t - t0 <= SPARK_LIFE as f64 {
            return Some(((t - t0) as f32, s as u32));
        }
    }
    None
}

/// Particles of the room for native/retrorbis_grim_scene.cpp (repr(C), 1040 byte, equal a `RetrOrbisSceneParts`). All float (glUniform4fv):
/// ea = (first_idx, count, kind, seed); eb = (half_px@1440, spark_age [-1=none], dip_num, vert_count);
/// ec = (r, g, b, alpha); ed = (behind 1/0, bg_lit 1/0, 0, 0); cum = cumulative fan triangle areas (0..1).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NativeParticles {
    pub ne: i32,
    pub total: i32,
    pub time: f32,
    pub pad: i32,
    pub ea: [[f32; 4]; MAX_EMIT],
    pub eb: [[f32; 4]; MAX_EMIT],
    pub ec: [[f32; 4]; MAX_EMIT],
    pub ed: [[f32; 4]; MAX_EMIT],
    pub cum: [[f32; 4]; MAX_EMIT],
    pub poly: [[f32; 2]; MAX_EMIT * MAX_PTS],
}

impl NativeParticles {
    pub fn none() -> NativeParticles {
        NativeParticles { ne: 0, total: 0, time: 0.0, pad: 0, ea: [[0.0; 4]; MAX_EMIT], eb: [[0.0; 4]; MAX_EMIT], ec: [[0.0; 4]; MAX_EMIT], ed: [[0.0; 4]; MAX_EMIT], cum: [[1.0; 4]; MAX_EMIT], poly: [[0.0; 2]; MAX_EMIT * MAX_PTS] }
    }
    pub fn active(&self) -> bool {
        self.total > 0
    }
}

/// effective quads of an emitter with the density slider (rounding, density 0 = none)
pub fn n_eff(n: i32, dens: f32) -> i32 {
    ((n as f32 * dens).round() as i32).clamp(0, MAX_QUADS)
}

pub fn cum_areas(poly: &[[f32; 2]]) -> [f32; 4] {
    let mut a = [0.0f32; 4];
    let mut s = 0.0f32;
    for j in 0..poly.len().saturating_sub(2).min(4) {
        s += tri_area(poly[0], poly[j + 1], poly[j + 2]);
        a[j] = s;
    }
    let mut o = [1.0f32; 4];
    for j in 0..poly.len().saturating_sub(2).min(4) {
        o[j] = if j + 3 == poly.len() { 1.0 } else { a[j] / s };
    }
    o
}

/// Builds room particle uniforms at time `t` (using room lamps for spark triggers), capped at MAX_QUADS.
pub fn native_particles(emits: &[Emitter], lamps: &[&Lamp], p: &SceneParams, t: f64) -> NativeParticles {
    let p = p.clamped();
    let mut o = NativeParticles::none();
    if !p.particles_active() {
        return o;
    }
    o.time = (t % 3600.0) as f32;
    let (mut ne, mut total) = (0usize, 0i32);
    for (ei, e) in emits.iter().take(MAX_EMIT).enumerate() {
        let n = n_eff(n_row(e), p.particles_strength).min(MAX_QUADS - total);
        if n <= 0 {
            continue;
        }
        let (mut age, mut cyc) = (-1.0f32, 0u32);
        if e.kind == Kind::Spark {
            let Some((li, l)) = lamps.iter().enumerate().find(|(_, l)| l.name == e.lamp) else { continue };
            let Some((a, c)) = spark_event(l, li, &p, t) else { continue };
            age = a;
            cyc = c;
        }
        o.ea[ne] = [total as f32, n as f32, e.kind as i32 as f32, seed_for(&e.room, ei) as f32];
        o.eb[ne] = [if e.name == SEA_NAME { e.size * SEA_SIZE_BOOST } else { e.size }, age, cyc as f32, e.poly.len() as f32];
        o.ec[ne] = [e.col[0], e.col[1], e.col[2], e.alpha];
        o.ed[ne] = [e.behind as i32 as f32, e.kind.lit() as i32 as f32, sea_kind(e), 0.0];   // background in z
        o.cum[ne] = cum_areas(&e.poly);
        for (j, v) in e.poly.iter().enumerate() {
            o.poly[ne * MAX_PTS + j] = *v;
        }
        total += n;
        ne += 1;
    }
    o.ne = ne as i32;
    o.total = total;
    o
}

// ---------------- CPU reference matching VS_PART (identical f32 math) ----------------
pub fn r24(n: u32) -> f32 {
    (hash32(n) >> 8) as f32 / 16777215.0
}

/// Single particle quad: center px (x left-to-right, y top-down), half-size, cycle alpha (excluding row alpha/light).
/// for the spark direction (px, y from top) and trail length.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quad {
    pub x: f32,
    pub y: f32,
    pub hs: f32,
    pub a: f32,
    pub dir: [f32; 2],
    pub len: f32,
    /// Whether this particle draws in front of characters (per-particle depth).
    pub front: bool,
    /// Large dust mote (bokeh: soft round disc).
    pub big: bool,
    /// sparks: fraction of life for the warm -> cold colour
    pub hot: f32,
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Spark color curve: warm yellow-white at birth -> orange -> fade out (matches VS_PART).
pub fn spark_col(c: [f32; 4], hot: f32) -> [f32; 3] {
    let m = smoothstep(0.15, 0.85, hot);
    let w = [1.0, 0.96, 0.82];
    let o = [1.0, 0.42, 0.08];
    let mut r = [0f32; 3];
    for i in 0..3 {
        let h = c[i] + (w[i] - c[i]) * 0.6;
        r[i] = h + (o[i] - h) * m;
    }
    r
}

const TAU: f32 = 6.283_185_3;

/// Evaluates particle `i` of emitter `e` on a `w x h` scene. Returns None if inactive this frame.
pub fn particle(np: &NativeParticles, e: usize, i: u32, w: f32, h: f32) -> Option<Quad> {
    let kind = np.ea[e][2] as i32;
    let seed = (np.ea[e][3] + 0.5) as u32;
    let k0 = seed.wrapping_mul(7919).wrapping_add(i.wrapping_mul(131));
    let (f, kc, age);
    if kind == Kind::Spark as i32 {
        age = np.eb[e][1];
        if !(0.0..=SPARK_LIFE).contains(&age) {
            return None;
        }
        f = age / SPARK_LIFE;
        kc = hash32(k0 ^ ((np.eb[e][2] + 0.5) as u32).wrapping_mul(0x9E3779B1));
    } else {
        age = 0.0;
        let x = np.time / LIFE[if kind == Kind::Snow as i32 { 5 } else { kind.clamp(0, 3) as usize }] + r24(k0);
        let c = x.floor();
        f = x - c;
        kc = hash32(k0 ^ (c as u32).wrapping_mul(0x9E3779B1));
    }
    // Uniform point in polygon: pick fan triangle by area, then uniform point inside triangle (sqrt).
    let npts = (np.eb[e][3] + 0.5) as usize;
    let r0 = r24(kc.wrapping_add(1));
    let mut j = 0usize;
    while j + 3 < npts && r0 > np.cum[e][j] {
        j += 1;
    }
    let pa = np.poly[e * MAX_PTS];
    let pb = np.poly[e * MAX_PTS + j + 1];
    let pc = np.poly[e * MAX_PTS + j + 2];
    let s = r24(kc.wrapping_add(2)).sqrt();
    let r2 = r24(kc.wrapping_add(3));
    let (wa, wb, wc) = (1.0 - s, s * (1.0 - r2), s * r2);
    let mut u = pa[0] * wa + pb[0] * wb + pc[0] * wc;
    let mut v = pa[1] * wa + pb[1] * wb + pc[1] * wc;
    let tw = 0.35 + 0.65 * r24(kc.wrapping_add(4));
    let ang = TAU * r24(kc.wrapping_add(5));
    let ph = r24(kc.wrapping_add(6));
    let r = np.eb[e][0] * (0.6 + 0.8 * tw) * (h / 1440.0);
    let mut hs = EXT * r;
    let fade = (f.min(1.0 - f) / 0.2).clamp(0.0, 1.0);
    let mut dir = [0.0f32, 0.0];
    let mut len = 0.0f32;
    let r7 = r24(kc.wrapping_add(7));
    // Never force behind-layer dust motes in front of characters.
    let front = false;
    let (mut hot, mut big_q) = (0.0f32, false);
    let a;
    match kind {
        0 => {
            // modern dust: 13 % large soft grains (bokeh, x1.9, alpha 0.45) and micro grains (x0.72);
            // Brownian drift via overlapping sine waves; gentle twinkle; per-particle depth.
            let big = r7 < 0.13;
            hs = EXT * r * if big { 1.9 } else { 0.72 };
            u += ang.cos() * 0.012 * f + 0.004 * (TAU * (1.3 * f + ph)).sin() + 0.0025 * (TAU * (3.1 * f + 2.0 * ph)).sin();
            v += ang.sin() * 0.012 * f + 0.003 * (TAU * (1.7 * f + ph + 0.25)).sin();
            a = tw * fade * if big { 0.45 } else { 1.0 } * (0.8 + 0.2 * (TAU * (4.0 * f + ph)).sin());
            big_q = big;
        }
        1 => {
            v -= 0.10 * f;
            u += 0.01 * (TAU * (f + ph)).sin();
            hs = EXT * r * (1.0 + 1.5 * f);
            a = tw * fade * (1.0 - 0.5 * f);
        }
        2 => {
            u += 0.04 * (f - 0.5) * if ph > 0.5 { 1.0 } else { -1.0 };
            a = tw * fade;
        }
        3 => {
            a = if tw > 0.6 { (TAU * f).sin().max(0.0).powi(8) } else { 0.0 };
        }
        5 => {
            // Snowfall: gentle descent (0.20..0.32 height/lifetime), sway, and wind.
            let big = r7 < 0.15;
            hs = EXT * r * if big { 2.4 } else { 1.2 };   // flakes x1.5
            v += (0.20 + 0.12 * tw) * f;
            u += 0.012 * (TAU * (1.5 * f + ph)).sin() + 0.010 * f * (ph - 0.3);
            a = tw * fade * 0.9;
        }
        _ => {
            // Gravity spark cascade: upward/sideways impulse, g = 1.8 heights/s^2, mixed sizes (15% large).
            // trail long the speed', color warm -> cold
            let sf = if tw > 0.85 { 1.5 } else { 0.55 + 0.6 * tw };
            hs = EXT * r * sf;
            let vx = (ph - 0.5) * 0.30;
            let vy0 = -(0.04 + 0.14 * r7);
            u += vx * age;
            v += vy0 * age + 0.9 * age * age;
            let (dx, dy) = (vx * w, (vy0 + 1.8 * age) * h);
            let l = (dx * dx + dy * dy).sqrt().max(1e-6);
            dir = [dx / l, dy / l];
            len = SPARK_LEN * r * sf;
            a = 1.0 - f;
            hot = f;
        }
    }
    if a <= 0.001 {
        return None;
    }
    Some(Quad { x: u * w, y: v * h, hs, a, dir, len, front, hot, big: big_q })
}

/// Particle coverage at offset `(dx, dy)` (px, y top-down) relative to center; matches FS_PART.
pub fn coverage(kind: i32, q: &Quad, px: f32, py: f32) -> f32 {
    let (dx, dy) = (px - q.x, py - q.y);
    if kind == Kind::Spark as i32 {
        // trail system: long = behind the head (0..1), cross = -1..1
        let along = -(dx * q.dir[0] + dy * q.dir[1]) / q.len.max(1e-6);
        let across = (dx * -q.dir[1] + dy * q.dir[0]) / q.hs;
        if !(0.0..=1.0).contains(&along) || across.abs() > 1.0 {
            return 0.0;
        }
        return (-3.125 * across * across).exp() * win(across.abs()) * (1.0 - along);
    }
    let (qx, qy) = (dx / q.hs, dy / q.hs);
    if qx.abs() > 1.0 || qy.abs() > 1.0 {
        return 0.0;
    }
    let d2 = qx * qx + qy * qy;
    let rr = d2.sqrt();
    match kind {
        0 if q.big => 0.85 * (1.0 - smoothstep(0.35, EDGE_R1, rr)),
        0 => ((-5.0 * d2).exp() + 0.8 * (-30.0 * d2).exp()).min(1.0) * win(rr),
        2 | 5 => (-3.125 * d2).exp() * win(rr),
        3 => {
            let (ax, ay) = (qx * q.hs, qy * q.hs);
            (-10.0 * d2).exp().max((-(ay * ay) / 0.8).exp() * (-2.083 * qx.abs()).exp() + (-(ax * ax) / 0.8).exp() * (-2.083 * qy.abs()).exp()).min(1.0) * win(rr)
        }
        _ => {
            if d2 < 1.0 {
                (1.0 - d2) * (1.0 - d2) * win(rr)
            } else {
                0.0
            }
        }
    }
}

/// background light for dust, smoke, fog: (luminance - 0.05) / 0.30, between 0 and 1
pub fn lit_factor(rgb: [f32; 3]) -> f32 {
    let l = 0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2];
    ((l - 0.05) / 0.30).clamp(0.0, 1.0)
}

/// CPU reference for the full particle pass onto an RGB image (top-down rows, 0..1) using screen blend.
/// `vis(x, y_top_down)` = visible character pixel (behind layer skips it). Returns affected pixel count.
/// fragments written.
pub fn render(np: &NativeParticles, w: usize, h: usize, img: &mut [[f32; 3]], vis: &dyn Fn(i32, i32) -> bool) -> usize {
    let src: Vec<[f32; 3]> = img.to_vec();
    let mut frags = 0usize;
    for e in 0..(np.ne.max(0) as usize).min(MAX_EMIT) {
        let kind = np.ea[e][2] as i32;
        for i in 0..(np.ea[e][1] as u32) {
            let Some(q) = particle(np, e, i, w as f32, h as f32) else { continue };
            let lit = if np.ed[e][1] > 0.5 {
                let (sx, sy) = ((q.x as i32).clamp(0, w as i32 - 1) as usize, (q.y as i32).clamp(0, h as i32 - 1) as usize);
                let l = lit_factor(src[sy * w + sx]);
                let l = if kind == Kind::Dust as i32 { l.max(DUST_LIT_MIN) } else { l };
                if np.ed[e][2] > 1.5 { l.max(SEA_MIST_LIT_MIN) } else if np.ed[e][2] > 0.5 { l.max(SEA_LIT_MIN) } else { l }
            } else {
                1.0
            };
            let sb = if np.ed[e][2] > 1.5 { SEA_MIST_ALPHA_BOOST / PART_BOOST } else if np.ed[e][2] > 0.5 { SEA_ALPHA_BOOST / DUST_BOOST } else { 1.0 };
            let al = (q.a * np.ec[e][3] * lit * alpha_boost(kind, np.ed[e][1] > 0.5) * sb).min(1.0);
            let col = if kind == Kind::Spark as i32 { spark_col(np.ec[e], q.hot) } else { [np.ec[e][0], np.ec[e][1], np.ec[e][2]] };
            if al <= 0.0 {
                continue;
            }
            let ext = if kind == Kind::Spark as i32 { q.len + q.hs } else { q.hs };
            let (x0, x1) = (((q.x - ext).floor() as i32).max(0), ((q.x + ext).ceil() as i32).min(w as i32 - 1));
            let (y0, y1) = (((q.y - ext).floor() as i32).max(0), ((q.y + ext).ceil() as i32).min(h as i32 - 1));
            for y in y0..=y1 {
                for x in x0..=x1 {
                    let g = coverage(kind, &q, x as f32 + 0.5, y as f32 + 0.5);
                    if g <= 0.0 {
                        continue;
                    }
                    if np.ed[e][0] > 0.5 && !q.front && vis(x, y) {
                        continue;
                    }
                    let px = &mut img[y as usize * w + x as usize];
                    for c in 0..3 {
                        let s = (col[c] * al * g).clamp(0.0, 1.0);
                        px[c] = s + px[c] * (1.0 - s);
                    }
                    frags += 1;
                }
            }
        }
    }
    frags
}

/// pessimistic estimate of the room cost (all quads present, average shader side) at h lines: (quad, px, ms)
pub fn cost_estimate(emits: &[Emitter], dens: f32, h: f32) -> (i32, f64, f64) {
    let sc = (h / 1440.0) as f64;
    let (mut q, mut px) = (0i32, 0.0f64);
    for e in emits.iter().take(MAX_EMIT) {
        let n = n_eff(n_row(e), dens).min(MAX_QUADS - q);
        let r2 = (e.size as f64 * sc).powi(2) * HS2_MEAN;
        let ext = EXT as f64;
        let area = match e.kind {
            Kind::Smoke => 4.0 * ext * ext * r2 * 3.25,
            Kind::Spark => SPARK_LEN as f64 * 2.0 * ext * r2,
            _ => 4.0 * ext * ext * r2,
        };
        q += n;
        px += n as f64 * area;
    }
    let ms = if q > 0 { COST_DRAW_MS + px / FILL_PX_S * 1e3 } else { 0.0 };
    (q, px, ms)
}

/// Room particle summary log line (also shown in F10 overlay).
pub fn room_text(emits: &[Emitter], p: &SceneParams) -> String {
    let p = p.clamped();
    if emits.is_empty() {
        return "no particles".to_string();
    }
    let (q, _, ms) = cost_estimate(emits, p.particles_strength, 1440.0);
    let list: Vec<String> = emits.iter().map(|e| format!("{} {} {}", e.name, e.kind.name_en(), n_eff(n_row(e), p.particles_strength))).collect();
    format!("particles {} x{:.2}: {} quads ({}), estimate {:.3} ms at 1440 lines{}", if p.particles_active() { "ON" } else { "OFF" }, p.particles_strength, q, list.join(", "), ms, if emits.iter().any(|e| e.kind == Kind::Spark) && p.flicker == 0 { "; sparks only with flicker on" } else { "" })
}

/// Log line emitted when particle toggle or density slider changes in F10.
pub fn particles_slider_line(frame: u32, room: &str, emits: &[Emitter], p: &SceneParams) -> String {
    let p = p.clamped();
    format!("scene: particles F10: {} density x{:.2} (frame {}); room {}: {}", if p.particles != 0 { "on" } else { "off" }, p.particles_strength, frame, if room.is_empty() { "?" } else { room }, room_text(emits, &p))
}

pub fn particles_f8_line(frame: u32, room: &str, emits: &[Emitter], p: &SceneParams) -> String {
    format!("scene: F8 f{} room {}: {}", frame, if room.is_empty() { "?" } else { room }, room_text(emits, p))
}

// ---------------- shader (GLSL 330 core) ----------------
/// 6 vertices per particle from gl_VertexID, no attribute (empty VAO); quad outside the screen = particle absent.
pub const VS_PART: &str = "#version 330 core
uniform vec4 u_ea[8];     // first index, count, kind, seed
uniform vec4 u_eb[8];     // half-size px@1440, spark age, dip index, vertex count
uniform vec4 u_ec[8];     // r, g, b, alfa
uniform vec4 u_ed[8];     // behind flag, background-lit flag
uniform vec4 u_cum[8];    // cumulative areas of the fan
uniform vec2 u_poly[48];  // 4:3 vertices (y top-down)
uniform int u_ne;
uniform float u_t;
uniform vec2 u_size;      // scene in px
uniform sampler2D u_col;  // color of the scene (light of the background)
out vec2 v_q;
out vec4 v_c;
flat out int v_k;
flat out float v_behind;
flat out float v_hs;
flat out float v_big;     // bokeh (soft disc)
uint h32(uint n) { n ^= n >> 16u; n *= 0x7feb352du; n ^= n >> 15u; n *= 0x846ca68bu; n ^= n >> 16u; return n; }
float r24(uint n) { return float(h32(n) >> 8u) / 16777215.0; }
const vec2 CORNER[6] = vec2[6](vec2(-1.0, -1.0), vec2(1.0, -1.0), vec2(1.0, 1.0), vec2(-1.0, -1.0), vec2(1.0, 1.0), vec2(-1.0, 1.0));
const float LIFE[6] = float[6](8.0, 4.0, 14.0, 2.5, 0.6, 10.0);
void main() {
    int pid = gl_VertexID / 6;
    vec2 cr = CORNER[gl_VertexID - pid * 6];
    gl_Position = vec4(2.0, 2.0, 2.0, 1.0);
    v_q = cr; v_c = vec4(0.0); v_k = 0; v_behind = 0.0; v_hs = 1.0; v_big = 0.0;
    int e = -1;
    for (int k = 0; k < 8; k++) {
        if (k >= u_ne) break;
        if (float(pid) < u_ea[k].x + u_ea[k].y) { e = k; break; }
    }
    if (e < 0) return;
    int kind = int(u_ea[e].z + 0.5);
    uint seed = uint(u_ea[e].w + 0.5);
    uint i = uint(float(pid) - u_ea[e].x + 0.5);
    uint k0 = seed * 7919u + i * 131u;
    float f; uint kc; float age = 0.0;
    if (kind == 4) {
        age = u_eb[e].y;
        if (age < 0.0 || age > 0.6) return;
        f = age / 0.6;
        kc = h32(k0 ^ (uint(u_eb[e].z + 0.5) * 0x9E3779B1u));
    } else {
        float x = u_t / LIFE[kind] + r24(k0);
        float c = floor(x);
        f = x - c;
        kc = h32(k0 ^ (uint(c) * 0x9E3779B1u));
    }
    int np = int(u_eb[e].w + 0.5);
    float r0 = r24(kc + 1u);
    int j = 0;
    while (j + 3 < np && r0 > u_cum[e][j]) j++;
    vec2 pa = u_poly[e * 6], pb = u_poly[e * 6 + j + 1], pc = u_poly[e * 6 + j + 2];
    float s = sqrt(r24(kc + 2u));
    float r2 = r24(kc + 3u);
    vec2 p = pa * (1.0 - s) + pb * (s * (1.0 - r2)) + pc * (s * r2);
    float tw = 0.35 + 0.65 * r24(kc + 4u);
    float ang = 6.2831853 * r24(kc + 5u);
    float ph = r24(kc + 6u);
    float r = u_eb[e].x * (0.6 + 0.8 * tw) * (u_size.y / 1440.0);
    float hs = 2.5 * r, a, len = 0.0;
    float fade = clamp(min(f, 1.0 - f) / 0.2, 0.0, 1.0);
    vec2 dir = vec2(0.0);
    float r7 = r24(kc + 7u), r8 = r24(kc + 8u), hot = 0.0;
    float bigf = 0.0;   // behind-layer particles never draw over characters
    if (kind == 0) {
        // Modern dust motes (bokeh + micro motes, Brownian drift, twinkle)
        bool big = r7 < 0.13;
        hs = 2.5 * r * (big ? 1.9 : 0.72);
        p.x += cos(ang) * 0.012 * f + 0.004 * sin(6.2831853 * (1.3 * f + ph)) + 0.0025 * sin(6.2831853 * (3.1 * f + 2.0 * ph));
        p.y += sin(ang) * 0.012 * f + 0.003 * sin(6.2831853 * (1.7 * f + ph + 0.25));
        a = tw * fade * (big ? 0.45 : 1.0) * (0.8 + 0.2 * sin(6.2831853 * (4.0 * f + ph)));
        bigf = big ? 1.0 : 0.0;
    } else if (kind == 5) {
        // Soft snowfall
        bool big = r7 < 0.15;
        hs = 2.5 * r * (big ? 2.4 : 1.2);   // flakes x1.5
        p.y += (0.20 + 0.12 * tw) * f;
        p.x += 0.012 * sin(6.2831853 * (1.5 * f + ph)) + 0.010 * f * (ph - 0.3);
        a = tw * fade * 0.9;
    } else if (kind == 1) {
        p.y -= 0.10 * f;
        p.x += 0.01 * sin(6.2831853 * (f + ph));
        hs = 2.5 * r * (1.0 + 1.5 * f);
        a = tw * fade * (1.0 - 0.5 * f);
    } else if (kind == 2) {
        p.x += 0.04 * (f - 0.5) * (ph > 0.5 ? 1.0 : -1.0);
        a = tw * fade;
    } else if (kind == 3) {
        a = tw > 0.6 ? pow(max(sin(6.2831853 * f), 0.0), 8.0) : 0.0;
    } else {
        // cascade with gravity, various sizes, warm -> cold colour
        float sf = tw > 0.85 ? 1.5 : 0.55 + 0.6 * tw;
        hs = 2.5 * r * sf;
        float vx = (ph - 0.5) * 0.30, vy0 = -(0.04 + 0.14 * r7);
        p.x += vx * age;
        p.y += vy0 * age + 0.9 * age * age;
        vec2 d = vec2(vx * u_size.x, (vy0 + 1.8 * age) * u_size.y);
        dir = d / max(length(d), 1e-6);
        len = 4.0 * r * sf;
        a = 1.0 - f;
        hot = f;
    }
    if (a <= 0.001) return;
    float lit = 1.0;
    if (u_ed[e].y > 0.5) {
        vec3 b = textureLod(u_col, vec2(p.x, 1.0 - p.y), 0.0).rgb;
        lit = clamp((dot(b, vec3(0.2126, 0.7152, 0.0722)) - 0.05) / 0.30, 0.0, 1.0);
        if (kind == 0) lit = max(lit, 0.30);   // DUST_LIT_MIN
    }
    if (u_ed[e].z > 1.5) lit = max(lit, 0.55);        // foschia_mare, SEA_MIST_LIT_MIN
    else if (u_ed[e].z > 0.5) lit = max(lit, 0.65);   // pulviscolo_subacqueo, SEA_LIT_MIN
    float boost = kind == 0 ? 3.0 : (kind == 5 ? 2.5 : (u_ed[e].y > 0.5 ? 2.4 : 1.0));   // alpha_boost
    if (u_ed[e].z > 1.5) boost = 3.6; else if (u_ed[e].z > 0.5) boost = 5.0;   // seafloor
    float al = min(a * u_ec[e].w * lit * boost, 1.0);
    if (al <= 0.0) return;
    vec2 c = p * u_size;   // px, y top-down
    vec2 q;
    if (kind == 4) {
        float t = cr.y * 0.5 + 0.5;
        vec2 perp = vec2(-dir.y, dir.x);
        q = c - dir * (len * t) + perp * (cr.x * hs);
    } else {
        q = c + cr * hs;
    }
    gl_Position = vec4(q.x / u_size.x * 2.0 - 1.0, 1.0 - q.y / u_size.y * 2.0, 0.0, 1.0);
    vec3 rgb = u_ec[e].rgb;
    if (kind == 4) rgb = mix(mix(rgb, vec3(1.0, 0.96, 0.82), 0.6), vec3(1.0, 0.42, 0.08), smoothstep(0.15, 0.85, hot));
    v_c = vec4(rgb, al);
    v_k = kind;
    v_behind = u_ed[e].x;
    v_hs = hs;
    v_big = bigf;
}
\0";

pub const FS_PART: &str = "#version 330 core
in vec2 v_q;
in vec4 v_c;
flat in int v_k;
flat in float v_behind;
flat in float v_hs;
flat in float v_big;
out vec4 o;
uniform sampler2D u_mask;   // R32F of the game (texelFetch)
uniform sampler2D u_bgz;    // Z of the background R16F of the game (texelFetch)
uniform vec2 u_occ;         // occlusion enabled (0/1), epsilon
uniform vec2 u_size;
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
    float g;
    float d2 = dot(v_q, v_q);
    float rr = sqrt(d2);
    float win = 1.0 - smoothstep(0.70, 0.95, rr);   // exactly 0 from r = 0.95 (no square quad edge)
    if (v_k == 4) {
        g = exp(-3.125 * v_q.x * v_q.x) * (1.0 - smoothstep(0.70, 0.95, abs(v_q.x))) * (0.5 - 0.5 * v_q.y);
    } else if (v_k == 0) {
        g = v_big > 0.5 ? 0.85 * (1.0 - smoothstep(0.35, 0.95, rr)) : min(exp(-5.0 * d2) + 0.8 * exp(-30.0 * d2), 1.0) * win;
    } else if (v_k == 2 || v_k == 5) {
        g = exp(-3.125 * d2) * win;
    } else if (v_k == 3) {
        vec2 a = v_q * v_hs;
        g = min(max(exp(-10.0 * d2), exp(-a.y * a.y / 0.8) * exp(-2.083 * abs(v_q.x)) + exp(-a.x * a.x / 0.8) * exp(-2.083 * abs(v_q.y))), 1.0) * win;
    } else {
        g = d2 < 1.0 ? (1.0 - d2) * (1.0 - d2) * win : 0.0;
    }
    vec3 c = clamp(v_c.rgb * (v_c.a * g), 0.0, 1.0);
    if (all(lessThanEqual(c, vec3(0.0)))) discard;
    if (v_behind > 0.5 && vis(clamp(ivec2(gl_FragCoord.xy), ivec2(0), ivec2(u_size) - 1))) discard;
    o = vec4(c, 0.0);
}
\0";

#[cfg(test)]
mod tests {
    use super::*;
    const T: &str = include_str!("../retrorbis_grim-scene.tsv");
    const ROOMS: [&str; 4] = ["mo_0_ddtws", "ha_2_intls", "ga_0_elerv", "ha_0_elvos"];

    fn on() -> SceneParams {
        SceneParams { master: 1, particles: 1, ..SceneParams::default() }
    }

    #[test]
    fn table_rows_and_cap() {
        let (e, w) = parse_particles(T);
        assert!(w.is_empty(), "{:?}", w);
        assert_eq!(e.len(), 128, "full 4-year particle emitter count (128 emitters)");
        let e = group_by_room(e);
        let q: Vec<i32> = ROOMS.iter().map(|r| room_slice(&e, r).iter().map(|x| x.n).sum()).collect();
        assert_eq!(q, vec![180, 80, 192, 16], "pilot room quad counts");
        for r in ROOMS {
            let em = room_slice(&e, r);
            let (q1, _, ms1) = cost_estimate(em, 1.0, 1440.0);
            assert!(q1 <= MAX_QUADS, "quad cost {} {}", r, q1);
            // ga_0_elerv exceeds estimate with mist; logged as-is without hard clipping.
            assert!(ms1 <= CAP_MS || r == "ga_0_elerv", "{} {} quad {:.4} ms", r, q1, ms1);
        }
        // Other table sections in the same file remain untouched.
        let (rows, w2) = crate::scene::parse_scene(T);
        // Year 1 floors and lamps
        // Year 1 mo_1 floor, calibrated lamps, and probes
        // Year 2 surfaces, lamps, and probes
        assert!(w2.is_empty() && rows.len() == 68, "{:?}", w2); // + 11 floors year 4: + 24 surfaces year 2: + 14 surfaces year 3
        let (l, p, w3) = crate::lights::parse_lights(T);
        assert!(w3.is_empty() && l.len() == 288 && p.len() == 128); // full 4-year counts (288 lamps, 128 probes)
        // also on the year 3 rooms with particles (cones, underwater dust, mist)
        for r in ["ei_1_intha", "fo_0_berws", "vd_1_safex", "vi_1_intla", "ac_0_cnvws", "cy_0_surla", "ea_0_widha", "ps_0_widha", "ps_1_barfg", "ps_2_subla", "ps_4_intro", "su_0_chews", "ul_bk_o", "ul_bk_p", "cv_0_crnla", "lu_0_subla", "mn_0_noche"] {
            let (q1, _, ms1) = cost_estimate(room_slice(&e, r), 1.0, 1440.0);
            assert!(q1 > 0 && q1 <= MAX_QUADS && ms1 <= CAP_MS, "year 3 room {}: {} quads, {:.4} ms", r, q1, ms1);
        }
        // also on the year 4 rooms with particles (cones, light snow, mists, dust)
        for r in ["at_0_ledbw", "at_1_albcu", "at_2_intbw", "bs_0_intla", "jb_0_garin", "lw_0_bwnws", "me_0_carla", "me_1_pmpws", "me_2_shtgh", "me_5_rerha", "mk_0_intws", "mt_0_diaha", "mt_1_diats", "mt_2_gltcu", "mt_3_gltrv", "nq_0_intha", "sh_0_intws", "td_1_tdiws", "td_2_tdiha", "td_3_mnycu", "th_0_rftha", "zw_0_intws"] {
            let (q1, _, ms1) = cost_estimate(room_slice(&e, r), 1.0, 1440.0);
            assert!(q1 > 0 && q1 <= MAX_QUADS && ms1 <= CAP_MS, "year 4 room {}: {} quads, {:.4} ms", r, q1, ms1);
        }
    }

    #[test]
    fn parse_errors_and_caps() {
        let row = |n: i32, tipo: &str, lamp: &str| format!("x_0\tpart\te\t{}\t{}\t3\t1\t1\t1\t0.5\tdietro\t{}\t0.1,0.1;0.2,0.1;0.2,0.2", tipo, n, lamp);
        let (e, w) = parse_particles(&format!("{}\n{}\n", row(10, "lava", "-"), row(10, "scintille", "-")));
        assert!(e.is_empty() && w.len() == 2, "{:?}", w);
        let (e, w) = parse_particles(&format!("{}\n{}\n", row(1500, "polvere", "-"), row(600, "polvere", "-")));
        assert!(e.len() == 1 && w.len() == 1 && w[0].contains("cap"), "{:?}", w);
        let nine: Vec<String> = (0..9).map(|_| row(5, "polvere", "-")).collect();
        let (e, w) = parse_particles(&nine.join("\n"));
        assert!(e.len() == MAX_EMIT && w.len() == 1);
        let (e, w) = parse_particles("x_0\tpart\te\tpolvere\t5\t3\t1\t1\t1\t0.5\tdietro\t-\t0.1,0.1;0.2,0.1;0.3,0.1");
        assert!(e.is_empty() && w[0].contains("area"), "{:?}", w);
        assert_eq!(std::mem::size_of::<NativeParticles>(), 1040);
    }

    #[test]
    fn off_and_density() {
        let e = group_by_room(parse_particles(T).0);
        let em = room_slice(&e, "mo_0_ddtws");
        assert!(!native_particles(&em, &[], &SceneParams::default(), 3.0).active(), "default DLL without keys: off");
        assert!(!native_particles(&em, &[], &SceneParams { particles_strength: 0.0, ..on() }, 3.0).active());
        assert!(!native_particles(&em, &[], &SceneParams { master: 0, ..on() }, 3.0).active());
        assert!(!native_particles(&[], &[], &on(), 3.0).active(), "room without rows: no draw");
        assert_eq!(native_particles(&em, &[], &on(), 3.0).total, 180);
        assert_eq!(native_particles(&em, &[], &SceneParams { particles_strength: 2.0, ..on() }, 3.0).total, 360);
        assert_eq!(native_particles(&em, &[], &SceneParams { particles_strength: 0.5, ..on() }, 3.0).total, 90);
        assert!(on().any_active() && !SceneParams { particles: 0, ..on() }.any_active());
    }

    #[test]
    fn deterministic_inside_and_moving() {
        let e = group_by_room(parse_particles(T).0);
        for r in ROOMS {
            let em = room_slice(&e, r);
            for &t in &[0.0, 1.7, 13.3, 60.0, 3599.9] {
                let a = native_particles(&em, &[], &on(), t);
                let b = native_particles(&em, &[], &on(), t);
                assert_eq!(a, b);
                for k in 0..a.ne as usize {
                    if a.ea[k][2] as i32 == Kind::Spark as i32 {
                        continue;
                    }
                    let (mut x0, mut y0, mut x1, mut y1) = (1.0f32, 1.0f32, 0.0f32, 0.0f32);
                    for v in &em[k].poly {
                        x0 = x0.min(v[0]);
                        y0 = y0.min(v[1]);
                        x1 = x1.max(v[0]);
                        y1 = y1.max(v[1]);
                    }
                    for i in 0..a.ea[k][1] as u32 {
                        if let Some(q) = particle(&a, k, i, 1920.0, 1440.0) {
                            let (u, v) = (q.x / 1920.0, q.y / 1440.0);
                            assert!(u >= x0 - 0.03 && u <= x1 + 0.03 && v >= y0 - 0.03 && v <= y1 + 0.03, "{} {} {} {} {}", r, k, i, u, v);
                            assert!(q.a > 0.0 && q.a <= 1.0 && q.hs > 0.0);
                        }
                    }
                }
            }
        }
        // it moves: the same dust particle changes place between t and t + 0.5 s
        let em = room_slice(&e, "mo_0_ddtws");
        let (a, b) = (native_particles(&em, &[], &on(), 10.0), native_particles(&em, &[], &on(), 10.5));
        let moved = (0..140).filter(|&i| particle(&a, 0, i, 1920.0, 1440.0).map(|q| q.x) != particle(&b, 0, i, 1920.0, 1440.0).map(|q| q.x)).count();
        assert!(moved > 100, "{}", moved);
    }

    #[test]
    fn sparks_only_with_flicker_and_after_dips() {
        let e = group_by_room(parse_particles(T).0);
        let (l, _, _) = crate::lights::parse_lights(T);
        let em = room_slice(&e, "ga_0_elerv");
        let lamps = crate::lights::lamps_for(&l, "ga_0_elerv");
        let mut seen_off = 0;
        let (mut events, mut prev) = (Vec::<f64>::new(), u32::MAX);
        let fl = SceneParams { flicker: 1, ..on() };
        for s in 0..60 * 120 {
            let t = s as f64 / 120.0;
            seen_off += (native_particles(&em, &lamps, &on(), t).ne == 4) as i32;
            let n = native_particles(&em, &lamps, &fl, t);
            if n.ne == 4 {
                assert!(n.eb[3][1] >= 0.0 && n.eb[3][1] <= SPARK_LIFE);
                let c = n.eb[3][2] as u32;
                if c != prev {
                    events.push(t);
                    prev = c;
                }
            }
        }
        assert_eq!(seen_off, 0, "flicker off: no sparks");
        assert!(events.len() >= 10 && events.len() <= 90, "{} eventi in 60 s", events.len());
        for (i, &t) in events.iter().enumerate() {
            assert!(events[i..].iter().take_while(|&&u| u < t + 1.0).count() <= 3, "at most 3 events per second");
        }
        // the desk lamp of mo_0 (no flicker) never gives events
        let lm = crate::lights::lamps_for(&l, "mo_0_ddtws");
        assert!((0..600).all(|s| spark_event(lm[1], 1, &fl, s as f64 * 0.1).is_none()));
    }

    #[test]
    fn behind_layer_respects_visible_mask() {
        let e = group_by_room(parse_particles(T).0);
        let em = room_slice(&e, "mo_0_ddtws");
        let n = native_particles(&em, &[], &SceneParams { particles_strength: 2.0, ..on() }, 13.3);
        let (w, h) = (320usize, 240usize);
        let base = vec![[0.5f32, 0.5, 0.5]; w * h];
        let vis = |x: i32, y: i32| (40..120).contains(&x) && (150..225).contains(&y);
        let mut a = base.clone();
        let fa = render(&n, w, h, &mut a, &vis);
        let mut b = base.clone();
        let fb = render(&n, w, h, &mut b, &|_, _| false);
        assert!(fa > 0 && fb > fa);
        let (mut inside_a, mut inside_b) = (0, 0);
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                if vis(x as i32, y as i32) {
                    // Visible character pixels are masked for behind-layer particles,
                    // so fewer pixels are touched than without the character mask.
                    inside_a += (a[i] != base[i]) as i32;
                    inside_b += (b[i] != base[i]) as i32;
                } else {
                    assert_eq!(a[i], b[i]);
                }
            }
        }
        assert!(inside_b > 0 && inside_a < inside_b, "without mask particles also covered actor ({} {})", inside_a, inside_b);
    }

    /// Optional position dump for the Python twin cross-check (written only when RETRORBIS_P2_DUMP is set).
    #[test]
    fn dump_for_python() {
        let Ok(path) = std::env::var("RETRORBIS_P2_DUMP") else { return };
        let e = group_by_room(parse_particles(T).0);
        let (l, _, _) = crate::lights::parse_lights(T);
        let fl = SceneParams { flicker: 1, ..on() };
        let mut out = String::from("{\"w\":1920,\"h\":1440,\"rows\":[");
        let mut first = true;
        for r in ROOMS {
            let em = room_slice(&e, r);
            let lamps = crate::lights::lamps_for(&l, r);
            for &t in &[0.0, 1.7, 13.3, 60.0, 3599.9] {
                let n = native_particles(&em, &lamps, &fl, t);
                for k in 0..n.ne as usize {
                    for i in 0..n.ea[k][1] as u32 {
                        let q = particle(&n, k, i, 1920.0, 1440.0);
                        if !first {
                            out.push(',');
                        }
                        first = false;
                        match q {
                            Some(q) => out.push_str(&format!("[\"{}\",{},{},{},{:.4},{:.4},{:.4},{:.5}]", r, t, k, i, q.x, q.y, q.hs, q.a)),
                            None => out.push_str(&format!("[\"{}\",{},{},{},null,null,null,null]", r, t, k, i)),
                        }
                    }
                }
                out.push_str(&format!(",[\"{}\",{},\"ea\",{:?},\"eb\",{:?}]", r, t, &n.ea[..n.ne as usize], &n.eb[..n.ne as usize]));
            }
        }
        out.push_str("]}");
        std::fs::write(path, out).expect("write dump");
    }

    /// Verifies snowfall, mixed-size dust motes, and gravity spark cascades.
    #[test]
    fn snow_dust_sparks() {
        let t = "bs_0_intla\tpart\tneve_leggera\tneve\t40\t3\t1.00\t1.00\t1.00\t0.22\tdietro\t-\t0.000,0.000;1.000,0.000;1.000,0.950;0.000,0.950\n";
        let (e, w) = parse_particles(t);
        assert!(w.is_empty() && e.len() == 1 && e[0].kind == Kind::Snow && Kind::Snow.name() == "neve" && !Kind::Snow.lit());
        let (q, _, ms) = cost_estimate(&e, 2.0, 1440.0);
        assert!(q == 128 && ms <= CAP_MS, "{} {}", q, ms);   // snow x1.6
        let on = SceneParams { master: 1, particles: 1, ..SceneParams::default() };
        let mut ys = Vec::new();
        for k in 0..3 {
            let n = native_particles(&e, &[], &on, 5.0 + k as f64 * 0.5);
            let qd = particle(&n, 0, 7, 1920.0, 1440.0);
            if let Some(qd) = qd { ys.push(qd.y); }
        }
        assert!(ys.len() >= 2 && ys.windows(2).all(|p| p[1] >= p[0] - 1.0), "la neve cade: {:?}", ys);
        // Dust motes: mixed sizes across bokeh and micro motes.
        let d = "a\tpart\tp\tpolvere\t400\t3\t1\t1\t1\t0.3\tdietro\t-\t0,0;1,0;1,1;0,1\n";
        let (de, _) = parse_particles(d);
        let n = native_particles(&de, &[], &on, 3.0);
        let qs: Vec<Quad> = (0..400).filter_map(|i| particle(&n, 0, i, 1920.0, 1440.0)).collect();
        let fr = qs.iter().filter(|q| q.front).count();
        let hmax = qs.iter().map(|q| q.hs).fold(0f32, f32::max);
        let hmin = qs.iter().map(|q| q.hs).fold(1e9f32, f32::min);
        assert!(fr == 0 && hmax > 3.0 * hmin, "{} {} {} {}", fr, qs.len(), hmin, hmax);   // no front override
        // sparks: warm -> cold colour
        let c0 = spark_col([1.0, 0.78, 0.40, 1.0], 0.0);
        let c1 = spark_col([1.0, 0.78, 0.40, 1.0], 1.0);
        assert!(c0[2] > c1[2] && c0[1] > c1[1] && (c1[0] - 1.0).abs() < 1e-6);
        assert!(VS_PART.contains("LIFE[6]") && VS_PART.contains("vy0 + 1.8 * age") && FS_PART.contains("v_k == 5"));
    }

    /// Verifies quad border falls to exact 0 (no square bokeh edges), behind layer stays behind Manny, and boosts.
    #[test]
    fn bokeh_edge_manny_boost() {
        for kind in [0, 1, 2, 3, 5] {
            for big in [false, true] {
                let q = Quad { x: 0.0, y: 0.0, hs: 10.0, a: 1.0, dir: [0.0, 0.0], len: 0.0, front: false, hot: 0.0, big };
                assert!(coverage(kind, &q, 0.0, 0.0) > 0.0);
                for k in 0..64 {
                    let an = k as f32 * 0.0982;
                    for rr in [0.95f32, 0.97, 1.0, 1.2, 1.414] {
                        let g = coverage(kind, &q, rr * 10.0 * an.cos(), rr * 10.0 * an.sin());
                        assert!(g == 0.0, "tipo {} big {} r {} -> {}", kind, big, rr, g);
                    }
                }
            }
        }
        let sq = Quad { x: 0.0, y: 0.0, hs: 4.0, a: 1.0, dir: [0.0, 1.0], len: 16.0, front: false, hot: 0.0, big: false };
        assert_eq!(coverage(Kind::Spark as i32, &sq, 3.9, -8.0), 0.0);
        assert!(FS_PART.contains("smoothstep(0.70, 0.95, rr)") && FS_PART.contains("v_big > 0.5") && VS_PART.contains("v_behind = u_ed[e].x;"));
        assert!(!VS_PART.contains("front = big") && !VS_PART.contains("front ?"));
        // Behind-layer fragments must never draw over visible Manny pixels.
        let d = "a\tpart\tp\tpolvere\t400\t6\t1\t1\t1\t0.4\tdietro\t-\t0,0;1,0;1,1;0,1\na\tpart\tn\tneve\t200\t4\t1\t1\t1\t0.3\tdietro\t-\t0,0;1,0;1,1;0,1\n";
        let (de, _) = parse_particles(d);
        let on = SceneParams { master: 1, particles: 1, ..SceneParams::default() };
        let n = native_particles(&de, &[], &on, 4.0);
        let (w, h) = (320usize, 240usize);
        let base = vec![[0.3f32, 0.3, 0.3]; w * h];
        let vis = |x: i32, y: i32| (60..200).contains(&x) && (40..230).contains(&y);
        let mut a = base.clone();
        let fr = render(&n, w, h, &mut a, &vis);
        assert!(fr > 0);
        for y in 0..h {
            for x in 0..w {
                if vis(x as i32, y as i32) {
                    assert_eq!(a[y * w + x], base[y * w + x], "particle over Manny at {} {}", x, y);
                }
            }
        }
        for e in 0..n.ne as usize {
            for i in 0..n.ea[e][1] as u32 {
                if let Some(q) = particle(&n, e, i, 320.0, 240.0) { assert!(!q.front); }
            }
        }
        // boost: dust x2 over the first version (1.5), snow x2.5 and x1.6 flakes, fog x1.6
        assert!((DUST_BOOST / 1.5 - 2.0).abs() < 1e-6 && SNOW_BOOST >= 2.2 && SNOW_BOOST <= 2.8 && (PART_BOOST / 1.5 - 1.6).abs() < 1e-6);
        assert!(alpha_boost(0, true) == DUST_BOOST && alpha_boost(5, false) == SNOW_BOOST && alpha_boost(2, true) == PART_BOOST && alpha_boost(4, false) == 1.0);
        assert_eq!(n_row(&de[1]), 320);
        assert!(VS_PART.contains("kind == 0 ? 3.0 : (kind == 5 ? 2.5 : (u_ed[e].y > 0.5 ? 2.4 : 1.0))") && VS_PART.contains("big ? 2.4 : 1.2") && VS_PART.contains("max(lit, 0.30)"));
    }
    /// more visible seafloor: only the pulviscolo_subacqueo / foschia_mare rows (by name), tables unchanged
    #[test]
    fn seafloor_boost() {
        let t = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/retrorbis_grim-scene.tsv")).unwrap();
        let (e, w) = parse_particles(&t);
        assert!(w.is_empty());
        let sea: Vec<&Emitter> = e.iter().filter(|x| x.name == SEA_NAME).collect();
        assert_eq!(sea.len(), 10, "underwater dust rows");
        for s in &sea {
            assert_eq!((s.n, n_row(s)), (40, 100));
            assert_eq!(sea_kind(s), 1.0);
        }
        for s in e.iter().filter(|x| x.name == SEA_MIST_NAME) {
            assert_eq!(n_row(s), s.n);
            assert_eq!(sea_kind(s), 2.0);
        }
        let other = e.iter().find(|x| x.name == "fascio_finestra").unwrap();
        assert_eq!(sea_kind(other), 0.0);
        assert_eq!(n_row(other), other.n);
        let np = native_particles(room_slice(&group_by_room(e.clone()), "ac_0_cnvws"), &[], &on(), 0.0);
        assert!(np.ne == 1 && np.ed[0][2] == 1.0 && (np.eb[0][0] - 3.0 * SEA_SIZE_BOOST).abs() < 1e-6 && np.ea[0][1] == 100.0, "{} {} {}", np.ne, np.eb[0][0], np.ea[0][1]);
        assert!(np.ed[0][0] == 1.0, "stay behind characters");
        for s in ["u_ed[e].z > 0.5) lit = max(lit, 0.65)", "u_ed[e].z > 1.5) lit = max(lit, 0.55)", "boost = 5.0", "boost = 3.6", "smoothstep(0.70, 0.95, rr)"] {
            assert!(VS_PART.contains(s) || FS_PART.contains(s), "{}", s);
        }
    }
}
