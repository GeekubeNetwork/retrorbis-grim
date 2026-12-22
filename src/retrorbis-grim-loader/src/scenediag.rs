// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
//! scene diagnostics for reflections, lights and particles.
//! Log only, no draw. Pure logic (testable without GL): character mask from the end-of-frame R32F (hypothesis H1),
//! per-character foot contact line, reading stability, engine light shader classification,
//! GPU time statistics per pass (timestamp), SDL event key functions (`scene_key` proposed F7).
//! Code all our.

/// Side of the cell of the reduced grid used to separate the characters (8-connected components).
pub const CELL: usize = 4;
/// Minimum area of a character in pixels (below = noise or isolated FXAA edge).
pub const BLOB_MIN_PX: usize = 200;
/// Maximum characters reported per row.
pub const BLOBS_MAX: usize = 6;
/// Time-based mask sampling (frame-based sampling at ~800 fps was too short): one sample every 250 ms for the first 3 s.
/// in room, then every 2 s, up to SAMPLES_PER_ROOM per room.
pub const SAMPLE_FAST_STEP_MS: u64 = 250;
pub const SAMPLE_FAST_UNTIL_MS: u64 = 3000;
pub const SAMPLE_SLOW_STEP_MS: u64 = 2000;
pub const SAMPLES_PER_ROOM: u32 = 40;
/// Safety caps (logged when reached): sampled rooms, total mask reads, F8 with mask.
pub const ROOMS_MAX: u32 = 500;
pub const MASKS_MAX: u32 = 4000;
pub const SHOTS_MAX: u32 = 50;
/// An actor is considered still if feet and bbox move <= STILL_PX (1920x1440 space) and area changes < STILL_AREA.
pub const STILL_PX: f32 = 2.0;
pub const STILL_AREA: f32 = 0.02;
/// Dump of the light programs: per room, at most N draws per program and T in total.
pub const LIGHT_DUMPS_PER_PROG: u32 = 4;
pub const LIGHT_DUMPS_PER_ROOM: u32 = 24;
pub const LIGHT_ROOMS_MAX: u32 = 12;
/// Periodic line of the counts and times: every N frames.
pub const PERIOD_FRAMES: u32 = 300;
/// Maximum `scenes:` log lines per session (log safety cap).
pub const LINE_MAX: u32 = 12000;

/// A character in the mask. Coordinate in pixel of the texture with y from top (line 0 = high of the screen),
/// already converted from the GL convention (row 0 of the texture = bottom).
#[derive(Debug, Clone, PartialEq)]
pub struct Blob {
    pub px: usize,
    pub x0: usize,
    pub y0: usize,
    pub x1: usize,
    pub y1: usize,
    /// Mean X of pixels in the bottom 3 rows (feet).
    pub foot_x: f32,
    /// lowest row (y from top) = contact row
    pub foot_y: usize,
    pub zmin: f32,
    pub zmax: f32,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct MaskStats {
    pub w: usize,
    pub h: usize,
    pub px: usize,
    pub nan: usize,
    pub bbox: Option<(usize, usize, usize, usize)>,
    pub blobs: Vec<Blob>,
    /// mask pixels not attributed to a character (blobs too small)
    pub stray_px: usize,
}

#[inline]
pub fn is_char(v: f32) -> bool {
    v.is_finite() && v > 0.0
}

/// Analysis of the R32F mask > 0. `buf` in GL order (row 0 = bottom), w*h values.
pub fn analyze(buf: &[f32], w: usize, h: usize) -> MaskStats {
    let mut st = MaskStats { w, h, ..Default::default() };
    if w == 0 || h == 0 || buf.len() < w * h {
        return st;
    }
    let (gw, gh) = (w.div_ceil(CELL), h.div_ceil(CELL));
    let mut grid = vec![0u32; gw * gh];
    let (mut bx0, mut by0, mut bx1, mut by1) = (usize::MAX, usize::MAX, 0usize, 0usize);
    for r in 0..h {
        let y = h - 1 - r;
        let row = &buf[r * w..r * w + w];
        for (x, v) in row.iter().enumerate() {
            if v.is_nan() {
                st.nan += 1;
                continue;
            }
            if is_char(*v) {
                st.px += 1;
                grid[(y / CELL) * gw + x / CELL] += 1;
                bx0 = bx0.min(x);
                bx1 = bx1.max(x);
                by0 = by0.min(y);
                by1 = by1.max(y);
            }
        }
    }
    if st.px == 0 {
        return st;
    }
    st.bbox = Some((bx0, by0, bx1, by1));
    // 8-connected components on the grid
    let mut label = vec![0u32; gw * gh];
    let mut next = 0u32;
    let mut stack: Vec<usize> = Vec::new();
    let mut comps: Vec<Vec<usize>> = Vec::new();
    for i in 0..grid.len() {
        if grid[i] == 0 || label[i] != 0 {
            continue;
        }
        next += 1;
        label[i] = next;
        stack.push(i);
        let mut cells = Vec::new();
        while let Some(c) = stack.pop() {
            cells.push(c);
            let (cx, cy) = ((c % gw) as i64, (c / gw) as i64);
            for dy in -1..=1i64 {
                for dx in -1..=1i64 {
                    let (nx, ny) = (cx + dx, cy + dy);
                    if nx < 0 || ny < 0 || nx >= gw as i64 || ny >= gh as i64 {
                        continue;
                    }
                    let n = ny as usize * gw + nx as usize;
                    if grid[n] != 0 && label[n] == 0 {
                        label[n] = next;
                        stack.push(n);
                    }
                }
            }
        }
        comps.push(cells);
    }
    let mut blobs = Vec::new();
    for (k, cells) in comps.iter().enumerate() {
        let lab = (k + 1) as u32;
        let cnt: usize = cells.iter().map(|c| grid[*c] as usize).sum();
        if cnt < BLOB_MIN_PX {
            st.stray_px += cnt;
            continue;
        }
        let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0usize, 0usize);
        let (mut zmin, mut zmax) = (f32::MAX, f32::MIN);
        for c in cells {
            let (gx, gy) = (c % gw, c / gw);
            for y in gy * CELL..((gy + 1) * CELL).min(h) {
                let r = h - 1 - y;
                for x in gx * CELL..((gx + 1) * CELL).min(w) {
                    let v = buf[r * w + x];
                    if is_char(v) {
                        x0 = x0.min(x);
                        x1 = x1.max(x);
                        y0 = y0.min(y);
                        y1 = y1.max(y);
                        zmin = zmin.min(v);
                        zmax = zmax.max(v);
                    }
                }
            }
        }
        // Feet: blob pixels in the bottom 3 rows (y1-2..y1), restricted to cells of this blob.
        let (mut sx, mut n) = (0f64, 0usize);
        for y in y1.saturating_sub(2)..=y1 {
            let r = h - 1 - y;
            for x in x0..=x1 {
                if label[(y / CELL) * gw + x / CELL] == lab && is_char(buf[r * w + x]) {
                    sx += x as f64;
                    n += 1;
                }
            }
        }
        blobs.push(Blob { px: cnt, x0, y0, x1, y1, foot_x: if n > 0 { (sx / n as f64) as f32 } else { (x0 + x1) as f32 / 2.0 }, foot_y: y1, zmin, zmax });
    }
    blobs.sort_by(|a, b| b.px.cmp(&a.px));
    st.blobs = blobs;
    st
}

/// Compact log line. `area` = 4:3 box inside the texture (x, y top-down, w, h) for normalized coords.
pub fn mask_text(s: &MaskStats) -> String {
    let tot = (s.w * s.h).max(1);
    let mut t = format!("{}x{} mask {} px ({:.2}%), NaN {}", s.w, s.h, s.px, 100.0 * s.px as f64 / tot as f64, s.nan);
    match s.bbox {
        Some((x0, y0, x1, y1)) => t.push_str(&format!(", bbox x {}..{} y {}..{} (y from the top)", x0, x1, y0, y1)),
        None => t.push_str(", no character"),
    }
    t.push_str(&format!(", characters {}, scattered {} px", s.blobs.len(), s.stray_px));
    for (i, b) in s.blobs.iter().take(BLOBS_MAX).enumerate() {
        t.push_str(&format!(
            "; P{} {} px bbox x {}..{} y {}..{} feet ({:.1}, {}) = u {:.4} v {:.4}, z {:.4}..{:.4}",
            i + 1,
            b.px,
            b.x0,
            b.x1,
            b.y0,
            b.y1,
            b.foot_x,
            b.foot_y,
            b.foot_x / s.w.max(1) as f32,
            b.foot_y as f32 / s.h.max(1) as f32,
            b.zmin,
            b.zmax
        ));
    }
    t
}

/// Stability between two reads of the same texture: (pixels with a different mask, pixels in the mask of both with |dz| > tol, max |dz|).
pub fn stability(a: &[f32], b: &[f32], tol: f32) -> (usize, usize, f32) {
    let (mut flip, mut dz, mut mx) = (0usize, 0usize, 0f32);
    for (x, y) in a.iter().zip(b.iter()) {
        let (ca, cb) = (is_char(*x), is_char(*y));
        if ca != cb {
            flip += 1;
        } else if ca {
            let d = (x - y).abs();
            if d > tol {
                dz += 1;
            }
            mx = mx.max(d);
        }
    }
    (flip, dz, mx)
}

/// Classifies an engine program from its shader name (`retrorbis_grim-shaders.tsv`). None = irrelevant.
/// Stable counter indices matching `KINDS`.
pub const KINDS: [&str; 12] = [
    "char_point", "char_spot", "char_dir", "char_gradient", "char_shadow", "char_ao", "char_resolve", "char_resolve_shadows", "bg_light", "bg_resolve", "smooth_lighting", "char_viz",
];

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

/// Counts per frame (average) of every category over `frames` frames.
pub fn kinds_text(counts: &[u32; 12], frames: u32) -> String {
    let f = frames.max(1) as f64;
    KINDS.iter().zip(counts.iter()).map(|(k, c)| format!("{} {:.2}", k, *c as f64 / f)).collect::<Vec<_>>().join(", ")
}

/// GPU pass timings measured via timestamp queries at frame end (0 = game frame).
/// previous one before our passes), then fx, 16:9 (wide), overlay F10.
pub const PASSES: [&str; 4] = ["game", "fx", "wide", "overlay"];

#[derive(Debug, Clone, Default)]
pub struct PassTimes {
    pub ns: [Vec<u64>; 4],
}

impl PassTimes {
    pub fn push(&mut self, pass: usize, ns: u64) {
        if pass < 4 && self.ns[pass].len() < 20000 {
            self.ns[pass].push(ns);
        }
    }
    pub fn text(&mut self) -> String {
        let mut out = Vec::new();
        for (i, v) in self.ns.iter_mut().enumerate() {
            if v.is_empty() {
                out.push(format!("{} -", PASSES[i]));
                continue;
            }
            v.sort_unstable();
            let q = |p: f64| v[((v.len() - 1) as f64 * p).round() as usize] as f64 / 1000.0;
            out.push(format!("{} med {:.1} us p95 {:.1} us max {:.1} us (n {})", PASSES[i], q(0.5), q(0.95), q(1.0), v.len()));
            v.clear();
        }
        out.join("; ")
    }
}

/// Differences of the 4 timestamps of a frame: t[0] = before our passes, t[1] after fx, t[2] after wide, t[3] after overlay;
/// `prev_end` = t[3] of the previous frame (0 = unknown). Returns the ns per pass (None if not monotonic).
pub fn pass_deltas(t: [u64; 4], prev_end: u64) -> [Option<u64>; 4] {
    let d = |a: u64, b: u64| if b >= a && a > 0 { Some(b - a) } else { None };
    [if prev_end > 0 { d(prev_end, t[0]) } else { None }, d(t[0], t[1]), d(t[1], t[2]), d(t[2], t[3])]
}

/// SDL2 keyboard event (SDL_KEYDOWN 0x300 / SDL_KEYUP 0x301): (down, scancode, sym, repeat). SDL_KeyboardEvent layout:
/// type u32 @0, timestamp @4, windowID @8, been u8 @12, repeat u8 @13, keysym.scancode i32 @16, keysym.sym i32 @20.
pub fn sdl_key(ev: &[u8]) -> Option<(bool, i32, i32, bool)> {
    if ev.len() < 24 {
        return None;
    }
    let t = u32::from_le_bytes([ev[0], ev[1], ev[2], ev[3]]);
    if t != 0x300 && t != 0x301 {
        return None;
    }
    let sc = i32::from_le_bytes([ev[16], ev[17], ev[18], ev[19]]);
    let sym = i32::from_le_bytes([ev[20], ev[21], ev[22], ev[23]]);
    Some((t == 0x300, sc, sym, ev[13] != 0))
}

/// Name of the key function for the scancode SDL F1..F12 (58..69). None for the other.
pub fn fkey_name(scancode: i32) -> Option<String> {
    if (58..=69).contains(&scancode) {
        Some(format!("F{}", scancode - 57))
    } else {
        None
    }
}

/// Timestamp (ms since room entry) of sample `k` (0 = first).
pub fn sample_due_ms(k: u32) -> u64 {
    let fast = (SAMPLE_FAST_UNTIL_MS / SAMPLE_FAST_STEP_MS) as u32;
    if k < fast {
        SAMPLE_FAST_STEP_MS * (k as u64 + 1)
    } else {
        SAMPLE_FAST_UNTIL_MS + SAMPLE_SLOW_STEP_MS * (k - fast + 1) as u64
    }
}

/// Returns true if sample `taken` is due based on elapsed ms and per-room cap.
pub fn sample_due(since_ms: u64, taken: u32) -> bool {
    taken < SAMPLES_PER_ROOM && since_ms >= sample_due_ms(taken)
}

/// Motion state of the primary actor between two consecutive mask samples.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Motion {
    /// No actor in either sample.
    Empty,
    /// Same actor count with feet and bbox within STILL_PX.
    Fermo,
    /// Same actor count, but displaced.
    Movimento,
    /// Actors entered or left (count changed).
    Changed,
}

/// Compares blobs (sorted by descending area, as returned by `analyze`) between previous and current samples.
/// Returns motion state and max displacement in px (feet and 4 sides of primary blob; 0 if incomparable).
pub fn motion(prev: &[Blob], cur: &[Blob]) -> (Motion, f32) {
    if prev.is_empty() && cur.is_empty() {
        return (Motion::Empty, 0.0);
    }
    if prev.len() != cur.len() || prev.is_empty() || cur.is_empty() {
        return (Motion::Changed, 0.0);
    }
    let (a, b) = (&prev[0], &cur[0]);
    let d = [
        (a.foot_x - b.foot_x).abs(),
        (a.foot_y as f32 - b.foot_y as f32).abs(),
        (a.x0 as f32 - b.x0 as f32).abs(),
        (a.x1 as f32 - b.x1 as f32).abs(),
        (a.y0 as f32 - b.y0 as f32).abs(),
        (a.y1 as f32 - b.y1 as f32).abs(),
    ];
    let m = d.iter().cloned().fold(0.0f32, f32::max);
    let area = (a.px as f32 - b.px as f32).abs() / (a.px.max(1) as f32);
    if m <= STILL_PX && area <= STILL_AREA {
        (Motion::Fermo, m)
    } else {
        (Motion::Movimento, m)
    }
}

pub fn motion_text(m: Motion, d: f32, age_ms: u64) -> String {
    let w = match m {
        Motion::Empty => "empty",
        Motion::Fermo => "fermo",
        Motion::Movimento => "in movimento",
        Motion::Changed => "changed (actors entered or left)",
    };
    format!("{} (max displacement {:.1} px in {} ms since the previous sample)", w, d, age_ms)
}

/// Encodes a 16-bit mask for F8 PNG output: 0 = no actor, else round(z * 65535) in 1..65535, top-down big-endian.
/// Input `buf` is in GL bottom-up order (row 0 = bottom).
pub fn mask16_be(buf: &[f32], w: usize, h: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(w * h * 2);
    for y in 0..h {
        let r = h - 1 - y;
        for v in &buf[r * w..r * w + w] {
            let q: u16 = if is_char(*v) { ((*v as f64 * 65535.0).round().clamp(1.0, 65535.0)) as u16 } else { 0 };
            out.extend_from_slice(&q.to_be_bytes());
        }
    }
    out
}

/// Binary coverage mask for F8 PNG output (255 = actor), top-down rows.
pub fn cover8(buf: &[f32], w: usize, h: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(w * h);
    for y in 0..h {
        let r = h - 1 - y;
        out.extend(buf[r * w..r * w + w].iter().map(|v| if is_char(*v) { 255u8 } else { 0 }));
    }
    out
}

/// Base filename for mask PNGs next to F8 screenshots: `grim_YYYYMMDD_HHMMSS`.
pub fn mask_stem(y: u16, mo: u16, d: u16, h: u16, mi: u16, s: u16) -> String {
    format!("grim_{:04}{:02}{:02}_{:02}{:02}{:02}", y, mo, d, h, mi, s)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// synthetic mask in GL order: rectangle [x0,x1]x[y0,y1] with y from top, value z
    fn mk(w: usize, h: usize, rects: &[(usize, usize, usize, usize, f32)]) -> Vec<f32> {
        let mut b = vec![0f32; w * h];
        for &(x0, y0, x1, y1, z) in rects {
            for y in y0..=y1 {
                let r = h - 1 - y;
                for x in x0..=x1 {
                    b[r * w + x] = z;
                }
            }
        }
        b
    }

    #[test]
    fn empty_mask() {
        let s = analyze(&vec![0f32; 64 * 48], 64, 48);
        assert_eq!(s.px, 0);
        assert!(s.bbox.is_none() && s.blobs.is_empty());
        assert!(mask_text(&s).contains("no character"));
    }

    #[test]
    fn one_character_feet_and_flip() {
        // character 20x60 with the feet at row 99 (y from top) in a 160x120 frame
        let b = mk(160, 120, &[(70, 40, 89, 99, 0.5)]);
        let s = analyze(&b, 160, 120);
        assert_eq!(s.px, 20 * 60);
        assert_eq!(s.blobs.len(), 1);
        let p = &s.blobs[0];
        assert_eq!((p.x0, p.x1, p.y0, p.y1, p.foot_y), (70, 89, 40, 99, 99));
        assert!((p.foot_x - 79.5).abs() < 1e-3);
        assert!((p.zmin - 0.5).abs() < 1e-6 && (p.zmax - 0.5).abs() < 1e-6);
        assert_eq!(s.bbox, Some((70, 40, 89, 99)));
    }

    #[test]
    fn two_characters_and_stray() {
        let mut b = mk(200, 100, &[(10, 20, 29, 79, 0.3), (150, 30, 169, 89, 0.7)]);
        // isolated pixel (noise / edge)
        b[(100 - 1 - 5) * 200 + 100] = 0.9;
        let s = analyze(&b, 200, 100);
        assert_eq!(s.blobs.len(), 2);
        assert_eq!(s.stray_px, 1);
        // Sorted by area (equal), then stable: both feet detected.
        let feet: Vec<usize> = s.blobs.iter().map(|b| b.foot_y).collect();
        assert!(feet.contains(&79) && feet.contains(&89));
        let t = mask_text(&s);
        assert!(t.contains("characters 2") && t.contains("P1") && t.contains("P2"));
    }

    #[test]
    fn nan_counted_not_char() {
        let mut b = vec![0f32; 16 * 16];
        b[3] = f32::NAN;
        b[4] = f32::INFINITY;
        let s = analyze(&b, 16, 16);
        assert_eq!(s.nan, 1);
        assert_eq!(s.px, 0);
    }

    #[test]
    fn stability_counts() {
        let a = mk(32, 32, &[(4, 4, 11, 11, 0.5)]);
        let mut b = a.clone();
        assert_eq!(stability(&a, &b, 0.001), (0, 0, 0.0));
        b[(31 - 4) * 32 + 4] = 0.0; // one pixel leaves the mask
        b[(31 - 5) * 32 + 5] = 0.6; // one pixel changes depth
        let (f, d, m) = stability(&a, &b, 0.01);
        assert_eq!((f, d), (1, 1));
        assert!((m - 0.1).abs() < 1e-5);
    }

    #[test]
    fn light_kinds() {
        assert_eq!(light_kind("deferred_char_light_point_v+deferred_char_light_point_p"), Some(0));
        assert_eq!(light_kind("deferred_char_light_spot_shadow_env_v+deferred_char_light_spot_shadow_env_p"), Some(4));
        assert_eq!(light_kind("deferred_char_light_directional_v+deferred_char_light_directional_p"), Some(2));
        assert_eq!(light_kind("x+deferred_char_light_gradient_p"), Some(3));
        assert_eq!(light_kind("deferred_char_ao_v+deferred_char_ao_p"), Some(5));
        assert_eq!(light_kind("deferred_char_resolve_v+deferred_char_resolve_shadows_p"), Some(7));
        assert_eq!(light_kind("deferred_char_resolve_v+deferred_char_resolve_p"), Some(6));
        assert_eq!(light_kind("deferred_char_resolve_viz_v+deferred_char_resolve_viz_p"), Some(11));
        assert_eq!(light_kind("deferred_light_omni_v+deferred_light_omni_p"), Some(8));
        assert_eq!(light_kind("deferred_resolve_v+deferred_resolve_p"), Some(9));
        assert_eq!(light_kind("smooth_lighting_resolve_v+smooth_lighting_resolve_p"), Some(10));
        assert_eq!(light_kind("textured_quad_565_linear_p[PATCH-HD]"), None);
        assert_eq!(light_kind("z_quad_v+z_quad_p[PATCH-Z]"), None);
        let mut c = [0u32; 12];
        c[0] = 30;
        assert!(kinds_text(&c, 10).starts_with("char_point 3.00"));
    }

    #[test]
    fn pass_times_and_deltas() {
        let d = pass_deltas([1_000, 1_500, 1_500, 2_000], 400);
        assert_eq!(d, [Some(600), Some(500), Some(0), Some(500)]);
        let d = pass_deltas([1_000, 900, 1_500, 2_000], 0);
        assert_eq!(d, [None, None, Some(600), Some(500)]);
        let mut p = PassTimes::default();
        for v in [1000u64, 2000, 3000, 4000, 100000] {
            p.push(1, v);
        }
        let t = p.text();
        assert!(t.contains("fx med 3.0 us") && t.contains("max 100.0 us") && t.contains("game -"), "{}", t);
        assert!(p.ns[1].is_empty(), "cleared after summary line");
    }

    #[test]
    fn sdl_keys() {
        let mut ev = [0u8; 56];
        ev[0..4].copy_from_slice(&0x300u32.to_le_bytes());
        ev[16..20].copy_from_slice(&64i32.to_le_bytes()); // SDL_SCANCODE_F7
        ev[20..24].copy_from_slice(&0x4000_0040i32.to_le_bytes()); // SDLK_F7
        assert_eq!(sdl_key(&ev), Some((true, 64, 0x4000_0040, false)));
        assert_eq!(fkey_name(64).as_deref(), Some("F7"));
        assert_eq!(fkey_name(58).as_deref(), Some("F1"));
        assert_eq!(fkey_name(69).as_deref(), Some("F12"));
        assert_eq!(fkey_name(4), None);
        ev[0..4].copy_from_slice(&0x301u32.to_le_bytes());
        ev[13] = 1;
        assert_eq!(sdl_key(&ev), Some((false, 64, 0x4000_0040, true)));
        ev[0..4].copy_from_slice(&0x400u32.to_le_bytes());
        assert_eq!(sdl_key(&ev), None);
        assert_eq!(sdl_key(&ev[..10]), None);
    }

    /// Synthetic buffer matching `synthetic()` in the offline numpy twin.
    fn synthetic() -> (Vec<f32>, usize, usize) {
        let (w, h) = (320usize, 180usize);
        let mut top = vec![0f32; w * h];
        for y in 50..150 {
            for x in 40..61 {
                top[y * w + x] = 0.3f32 + 0.001f32 * y as f32;
            }
        }
        for y in 80..171usize {
            for x in 200..241usize {
                if (x - 200) * 2 <= (y - 80) {
                    top[y * w + x] = 0.6;
                }
            }
        }
        for k in 0..8 {
            top[(5 + 11 * k) * w + 10 + 37 * k] = 0.9;
        }
        top[0] = f32::NAN;
        let mut gl = Vec::with_capacity(w * h);
        for r in 0..h {
            gl.extend_from_slice(&top[(h - 1 - r) * w..(h - r) * w]);
        }
        (gl, w, h)
    }

    /// Cross-check against numpy twin: log line and stability must match character for character.
    #[test]
    fn twin_golden_if_present() {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/mask_golden.txt");
        let (buf, w, h) = synthetic();
        let line = mask_text(&analyze(&buf, w, h));
        let mut b2 = buf.clone();
        b2[w * 79 + 45] += 0.002;
        let (f, d, m) = stability(&buf, &b2, 0.001);
        let got = format!("{}\nstability {} {} {:.4}\n", line, f, d, m);
        assert!(line.contains("characters 2, scattered 8 px"), "{}", line);
        let Ok(want) = std::fs::read_to_string(&p) else { return };
        assert_eq!(got, want, "numpy twin mismatch");
    }

    #[test]
    fn time_schedule() {
        assert_eq!(sample_due_ms(0), 250);
        assert_eq!(sample_due_ms(11), 3000);
        assert_eq!(sample_due_ms(12), 5000);
        assert_eq!(sample_due_ms(13), 7000);
        assert!(!sample_due(249, 0) && sample_due(250, 0) && sample_due(900, 0));
        assert!(!sample_due(2999, 11) && sample_due(3000, 11));
        assert!(!sample_due(4999, 12) && sample_due(5000, 12));
        assert!(!sample_due(10_000_000, SAMPLES_PER_ROOM), "per-room sample cap");
        // 40 samples span at least 59 s
        assert_eq!(sample_due_ms(SAMPLES_PER_ROOM - 1), 3000 + 2000 * 28);
        // monotone
        for k in 1..SAMPLES_PER_ROOM {
            assert!(sample_due_ms(k) > sample_due_ms(k - 1));
        }
        assert!(ROOMS_MAX >= 200 && SHOTS_MAX >= 50 && LINE_MAX > 4000);
    }

    fn blob(px: usize, x0: usize, x1: usize, y0: usize, y1: usize, fx: f32) -> Blob {
        Blob { px, x0, y0, x1, y1, foot_x: fx, foot_y: y1, zmin: 0.4, zmax: 0.5 }
    }

    #[test]
    fn motion_flags() {
        let a = [blob(60000, 500, 700, 500, 1000, 600.0)];
        assert_eq!(motion(&[], &[]).0, Motion::Empty);
        assert_eq!(motion(&a, &[]).0, Motion::Changed);
        assert_eq!(motion(&[], &a).0, Motion::Changed);
        let still = [blob(60100, 501, 701, 500, 1001, 601.5)];
        let (m, d) = motion(&a, &still);
        assert_eq!(m, Motion::Fermo);
        assert!(d <= STILL_PX);
        let walk = [blob(61000, 520, 722, 500, 1000, 622.0)];
        assert_eq!(motion(&a, &walk).0, Motion::Movimento);
        let grow = [blob(70000, 500, 700, 500, 1000, 600.0)];
        assert_eq!(motion(&a, &grow).0, Motion::Movimento, "area +16 %");
        let two = [blob(60000, 500, 700, 500, 1000, 600.0), blob(2000, 800, 840, 600, 700, 820.0)];
        assert_eq!(motion(&a, &two).0, Motion::Changed);
        assert!(motion_text(Motion::Fermo, 1.0, 250).starts_with("fermo"));
    }

    #[test]
    fn mask_images() {
        // 3x2 in order GL: line 0 = low
        let buf = [0.0, 0.5, f32::NAN, 1.0, -0.2, 0.25f32];
        let m = mask16_be(&buf, 3, 2);
        // first line from top = line GL 1 = [1.0, -0.2, 0.25]
        assert_eq!(&m[0..2], &65535u16.to_be_bytes());
        assert_eq!(&m[2..4], &[0, 0]);
        assert_eq!(&m[4..6], &((0.25f64 * 65535.0).round() as u16).to_be_bytes());
        // second row = [0.0, 0.5, NaN]
        assert_eq!(&m[6..8], &[0, 0]);
        assert_eq!(&m[8..10], &((0.5f64 * 65535.0).round() as u16).to_be_bytes());
        assert_eq!(&m[10..12], &[0, 0]);
        // Tiny values > 0 remain > 0
        let t = mask16_be(&[1e-9f32], 1, 1);
        assert_eq!(t, vec![0, 1]);
        assert_eq!(cover8(&buf, 3, 2), vec![255, 0, 255, 0, 255, 0]);
        assert_eq!(mask_stem(2026, 12, 6, 9, 5, 7), "grim_20261206_090507");
    }
}
