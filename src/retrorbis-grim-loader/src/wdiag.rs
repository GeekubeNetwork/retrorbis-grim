// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
//! Widescreen diagnostic helpers (pure host-testable logic, no OpenGL or SDL calls).
//! Formats window/drawable/display dimensions, projection uniforms, viewport summaries, and mouse
//! viewport and scissor of the game per frame, uniforms and uniform blocks of the programs (projection), vertices of the quad
//! coordinates (raw, 4:3 box, equivalent Q2 position). Active only when `diag_wide = true`.
//! Code all our.

use std::collections::{BTreeMap, BTreeSet};

/// SDL2 functions that matter for 16:9 (window, events, mouse): what the exe imports decides how to hook the mouse.
pub const SDL_WATCH: &[&str] = &[
    "SDL_CreateWindow",
    "SDL_SetWindowSize",
    "SDL_GetWindowSize",
    "SDL_SetWindowFullscreen",
    "SDL_GetWindowFlags",
    "SDL_GL_GetDrawableSize",
    "SDL_GetDesktopDisplayMode",
    "SDL_GetCurrentDisplayMode",
    "SDL_GetWindowDisplayMode",
    "SDL_SetWindowDisplayMode",
    "SDL_PollEvent",
    "SDL_PeepEvents",
    "SDL_WaitEvent",
    "SDL_PumpEvents",
    "SDL_SetEventFilter",
    "SDL_AddEventWatch",
    "SDL_GetMouseState",
    "SDL_GetGlobalMouseState",
    "SDL_GetRelativeMouseState",
    "SDL_SetRelativeMouseMode",
    "SDL_GetRelativeMouseMode",
    "SDL_WarpMouseInWindow",
    "SDL_WarpMouseGlobal",
    "SDL_ShowCursor",
    "SDL_SetCursor",
    "SDL_CaptureMouse",
    "SDL_SetWindowGrab",
    "SDL_RenderSetLogicalSize",
];

/// user32 functions that read or move the cursor without going through SDL.
pub const USER32_WATCH: &[&str] = &[
    "GetCursorPos",
    "SetCursorPos",
    "ClipCursor",
    "ScreenToClient",
    "ClientToScreen",
    "ShowCursor",
    "GetRawInputData",
    "RegisterRawInputDevices",
    "GetAsyncKeyState",
];

/// Caps of the 16:9 diag log (<= 3000 new lines in 10 minutes).
pub const LINE_MAX: u32 = 6000;
pub const MOUSE_MAX: u32 = 5000;
pub const ROOMS_MAX: u32 = 20;
pub const PROGS_PER_ROOM: u32 = 24;
pub const VP_SUMMARIES_MAX: u32 = 80;
/// maximum length of a line (the loader log truncates at 1023 bytes)
pub const LINE_LEN: usize = 900;

/// Returns (present, missing) names from `watch` in `imported` (exact match).
pub fn watch_report(imported: &[String], watch: &[&'static str]) -> (Vec<&'static str>, Vec<&'static str>) {
    let set: BTreeSet<&str> = imported.iter().map(|s| s.as_str()).collect();
    let mut yes = Vec::new();
    let mut no = Vec::new();
    for w in watch {
        if set.contains(w) {
            yes.push(*w);
        } else {
            no.push(*w);
        }
    }
    (yes, no)
}

/// Mode of the window from the flag SDL2 (SDL_WINDOW_FULLSCREEN = 0x1, FULLSCREEN_DESKTOP = 0x1001, BORDERLESS = 0x10).
pub fn window_mode(flags: u32) -> &'static str {
    if flags & 0x1001 == 0x1001 {
        "desktop full screen (FULLSCREEN_DESKTOP)"
    } else if flags & 0x1 != 0 {
        "exclusive full screen (FULLSCREEN)"
    } else if flags & 0x10 != 0 {
        "borderless window (BORDERLESS)"
    } else {
        "window (windowed)"
    }
}

/// Formats additional useful SDL2 window flags as readable names.
pub fn window_extra(flags: u32) -> String {
    let names = [
        (0x8u32, "hidden"),
        (0x20, "resizable"),
        (0x40, "minimised"),
        (0x80, "maximised"),
        (0x100, "input_grabbed"),
        (0x200, "keyboard_focus"),
        (0x400, "focus_mouse"),
        (0x2000, "allow_highdpi"),
        (0x4000, "mouse_capture"),
    ];
    let v: Vec<&str> = names.iter().filter(|(b, _)| flags & b != 0).map(|(_, n)| *n).collect();
    if v.is_empty() {
        "-".to_string()
    } else {
        v.join(",")
    }
}

/// Formats an aspect ratio label (16:9, 4:3, 16:10, 21:9, or decimal ratio).
pub fn aspect_name(w: i32, h: i32) -> String {
    if w <= 0 || h <= 0 {
        return "?".to_string();
    }
    let (w, h) = (w as i64, h as i64);
    if w * 9 == h * 16 {
        "16:9".to_string()
    } else if w * 3 == h * 4 {
        "4:3".to_string()
    } else if w * 10 == h * 16 {
        "16:10".to_string()
    } else if w * 9 == h * 21 || w * 27 == h * 64 {
        "21:9".to_string()
    } else {
        format!("{:.4}:1", w as f64 / h as f64)
    }
}

/// State of the window read from SDL and GL at the end of the frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WinInfo {
    pub win_w: i32,
    pub win_h: i32,
    pub draw_w: i32,
    pub draw_h: i32,
    pub flags: u32,
    /// display mode of the window (exclusive full screen) and of the desktop
    pub mode_w: i32,
    pub mode_h: i32,
    pub mode_hz: i32,
    pub desk_w: i32,
    pub desk_h: i32,
    pub desk_hz: i32,
    pub display: i32,
    /// Cursor visibility (SDL_ShowCursor(-1)) and relative mouse mode.
    pub cursor: i32,
    pub relative: i32,
}

impl WinInfo {
    pub fn line(&self) -> String {
        let (ax, ay, aw, ah) = crate::fx::area_43(self.draw_w, self.draw_h);
        format!(
            "window {}x{} ({}) drawable/backbuffer {}x{} ({}); {} [{}]; display {} mode {}x{}@{} desktop {}x{}@{}; cursor {} relative_mouse {}; expected 4:3 box {},{} {}x{} (bars {} px per side, {} px top/bottom)",
            self.win_w,
            self.win_h,
            aspect_name(self.win_w, self.win_h),
            self.draw_w,
            self.draw_h,
            aspect_name(self.draw_w, self.draw_h),
            window_mode(self.flags),
            window_extra(self.flags),
            self.display,
            self.mode_w,
            self.mode_h,
            self.mode_hz,
            self.desk_w,
            self.desk_h,
            self.desk_hz,
            match self.cursor {
                1 => "visible",
                0 => "hidden",
                _ => "?",
            },
            match self.relative {
                1 => "yes",
                0 => "no",
                _ => "?",
            },
            ax,
            ay,
            aw,
            ah,
            ax,
            ay
        )
    }
}

/// Q2 widescreen curve: central two quarters of 4:3 stay 1:1, while each outer quarter
/// (0.25 of width) expands to 0.41667 (360 -> 600 px on 1440), with slope growing linearly from 1.0 at the seam.
/// a 2,333 on the edge. `u` in [0,1] on the width 4:3 -> `v` in [0,1] on the width 16:9 (= 4/3 of the 4:3).
pub fn q2_forward(u: f64) -> f64 {
    let u = u.clamp(0.0, 1.0);
    const L: f64 = 0.25; // external quarter, unit of the 4:3 width
    const OUT: f64 = L * (1.0 + 2.0 / 3.0); // 0,41667
    let o = if u < L {
        let s = (L - u) / L;
        OUT - L * (s + 2.0 / 3.0 * s * s)
    } else if u > 1.0 - L {
        let s = (u - (1.0 - L)) / L;
        OUT + 0.5 + L * (s + 2.0 / 3.0 * s * s)
    } else {
        OUT + (u - L)
    };
    o / (4.0 / 3.0)
}

/// Inverse of `q2_forward` (the mouse remap will use it): `v` on the 16:9 -> `u` on the 4:3.
pub fn q2_inverse(v: f64) -> f64 {
    let o = v.clamp(0.0, 1.0) * (4.0 / 3.0);
    const L: f64 = 0.25;
    const OUT: f64 = L * (1.0 + 2.0 / 3.0);
    // s + 2/3 s^2 = d  ->  s = (-1 + sqrt(1 + 8/3 d)) / (4/3)
    let solve = |d: f64| ((-1.0 + (1.0 + 8.0 / 3.0 * d.max(0.0)).sqrt()) / (4.0 / 3.0)).min(1.0);
    if o < OUT {
        L - L * solve((OUT - o) / L)
    } else if o > OUT + 0.5 {
        1.0 - L + L * solve((o - OUT - 0.5) / L)
    } else {
        L + (o - OUT)
    }
}

/// 4:3 zone where x falls (drawable pixels, origin on the left) and 640x480 coordinates of the game.
pub fn mouse_map(mx: i32, my: i32, win_w: i32, win_h: i32, draw_w: i32, draw_h: i32) -> String {
    if win_w <= 0 || win_h <= 0 || draw_w <= 0 || draw_h <= 0 {
        return "unknown window".to_string();
    }
    let dx = mx as f64 * draw_w as f64 / win_w as f64;
    let dy = my as f64 * draw_h as f64 / win_h as f64;
    let (ax, ay, aw, ah) = crate::fx::area_43(draw_w, draw_h);
    // area_43 has its origin at the bottom (as glScissor): for the mouse y (origin at top) the box is symmetric
    let u = (dx - ax as f64) / aw.max(1) as f64;
    let w = (dy - ay as f64) / ah.max(1) as f64;
    let zone = if u < 0.0 {
        "left bar (outside the 4:3)"
    } else if u >= 1.0 {
        "right bar (outside the 4:3)"
    } else if u < 0.25 {
        "outer left quarter"
    } else if u >= 0.75 {
        "outer right quarter"
    } else {
        "central core"
    };
    let q2 = if (0.0..1.0).contains(&u) { format!("{:.1}", q2_forward(u) * draw_w as f64) } else { "-".to_string() };
    format!(
        "drawable {:.1},{:.1}; 4:3 u={:.4} w={:.4} -> game 640x480 {:.1},{:.1}; zone: {}; x on the 16:9 Q2 (same height) {}",
        dx,
        dy,
        u,
        w,
        u * 640.0,
        w * 480.0,
        zone,
        q2
    )
}

/// Viewport and scissor of the game per frame: (type 0 = viewport, 1 = scissor; FBO; x, y, w, h) -> frame in which it appears.
#[derive(Default, Debug)]
pub struct VpBook {
    cur: BTreeSet<(u8, u32, i32, i32, i32, i32)>,
    agg: BTreeMap<(u8, u32, i32, i32, i32, i32), u32>,
    pub frames: u32,
    pub calls: u64,
}

impl VpBook {
    pub fn note(&mut self, kind: u8, fbo: u32, x: i32, y: i32, w: i32, h: i32) {
        self.calls += 1;
        if self.cur.len() < 64 {
            self.cur.insert((kind, fbo, x, y, w, h));
        }
    }
    pub fn end_frame(&mut self) {
        for k in std::mem::take(&mut self.cur) {
            *self.agg.entry(k).or_insert(0) += 1;
        }
        self.frames += 1;
    }
    /// Summarizes and resets counts: "viewport fbo=F x,y wxh in N/M frames; ..." (up to 24 most frequent).
    pub fn take_summary(&mut self) -> String {
        let mut v: Vec<_> = std::mem::take(&mut self.agg).into_iter().collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        let n = v.len();
        let s: Vec<String> = v
            .iter()
            .take(24)
            .map(|((k, f, x, y, w, h), c)| format!("{} fbo={} {},{} {}x{} ({}) in {}/{}", if *k == 0 { "viewport" } else { "scissor" }, f, x, y, w, h, aspect_name(*w, *h), c, self.frames))
            .collect();
        let out = format!("{} distinct entries in {} frames, {} calls: {}{}", n, self.frames, self.calls, s.join("; "), if n > 24 { "; ..." } else { "" });
        self.frames = 0;
        self.calls = 0;
        out
    }
}

/// Returns GLSL type name (from glGetActiveUniform) and component count (float or int).
pub fn utype(t: u32) -> (&'static str, usize, bool) {
    match t {
        0x1406 => ("float", 1, false),
        0x8B50 => ("vec2", 2, false),
        0x8B51 => ("vec3", 3, false),
        0x8B52 => ("vec4", 4, false),
        0x1404 => ("int", 1, true),
        0x8B53 => ("ivec2", 2, true),
        0x8B54 => ("ivec3", 3, true),
        0x8B55 => ("ivec4", 4, true),
        0x8B56 => ("bool", 1, true),
        0x8B5A => ("mat2", 4, false),
        0x8B5B => ("mat3", 9, false),
        0x8B5C => ("mat4", 16, false),
        0x8B5D..=0x8B64 | 0x8DC0..=0x8DD8 | 0x9001..=0x900F => ("sampler", 1, true),
        _ => ("?", 0, false),
    }
}

/// Byte size of an std140 UBO member (arrays: first element; matrices: 16-byte vec4 columns).
pub fn std140_floats(t: u32) -> Vec<usize> {
    // Indices of floats within the member (in 4-byte units) to read.
    match t {
        0x1406 | 0x1404 | 0x8B56 => vec![0],
        0x8B50 | 0x8B53 => vec![0, 1],
        0x8B51 | 0x8B54 => vec![0, 1, 2],
        0x8B52 | 0x8B55 => vec![0, 1, 2, 3],
        0x8B5A => vec![0, 1, 4, 5],
        0x8B5B => vec![0, 1, 2, 4, 5, 6, 8, 9, 10],
        0x8B5C => (0..16).collect(),
        _ => vec![],
    }
}

pub fn fmt_vals(v: &[f32]) -> String {
    let s: Vec<String> = v
        .iter()
        .map(|x| {
            if !x.is_finite() {
                format!("{}", x)
            } else if *x == 0.0 {
                "0".to_string()
            } else if x.abs() >= 1e5 || x.abs() < 1e-3 {
                format!("{:.3e}", x)
            } else {
                let t = format!("{:.4}", x);
                t.trim_end_matches('0').trim_end_matches('.').to_string()
            }
        })
        .collect();
    format!("({})", s.join(","))
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-3
}

/// Detects a 4x4 perspective projection matrix (column-major as passed to GL, or transposed).
/// derives the aspect (m[5]/m[0]): Some((aspect, transposed)). A full MVP is not recognised (None).
pub fn perspective_aspect(m: &[f32]) -> Option<(f32, bool)> {
    if m.len() < 16 || m.iter().any(|x| !x.is_finite()) || m[0] == 0.0 || m[5] == 0.0 {
        return None;
    }
    let zero = |i: &[usize]| i.iter().all(|&k| near(m[k], 0.0));
    // Column-major: m[11] = -1 (or 1), m[15] = 0, off-diagonal terms zero (except m[8], m[9] for asymmetric frustums).
    if (near(m[11], -1.0) || near(m[11], 1.0)) && near(m[15], 0.0) && zero(&[1, 2, 3, 4, 6, 7, 12, 13]) {
        return Some((m[5] / m[0], false));
    }
    if (near(m[14], -1.0) || near(m[14], 1.0)) && near(m[15], 0.0) && zero(&[1, 4, 8, 12, 9, 13, 3, 7]) {
        return Some((m[5] / m[0], true));
    }
    None
}

/// Searches perspective projections inside a block of floats (UBO) at every offset multiple of 4 floats.
pub fn scan_perspective(f: &[f32]) -> Vec<(usize, f32, bool)> {
    let mut out = Vec::new();
    let mut o = 0;
    while o + 16 <= f.len() {
        if let Some((a, t)) = perspective_aspect(&f[o..o + 16]) {
            out.push((o * 4, a, t));
        }
        o += 4;
    }
    out
}

/// Decodes a vertex attribute (first `n` vertices) from raw buffer bytes.
pub fn decode_attr(b: &[u8], ty: u32, size: usize, stride: usize, offset: usize, n: usize) -> Vec<Vec<f32>> {
    let comp = match ty {
        0x1406 | 0x1404 | 0x1405 => 4,
        0x1402 | 0x1403 | 0x140B => 2,
        0x1400 | 0x1401 => 1,
        _ => return Vec::new(),
    };
    let size = size.clamp(1, 4);
    let stride = if stride == 0 { comp * size } else { stride };
    let mut out = Vec::new();
    for i in 0..n {
        let base = offset + i * stride;
        if base + comp * size > b.len() {
            break;
        }
        let mut v = Vec::with_capacity(size);
        for c in 0..size {
            let o = base + c * comp;
            let x = match ty {
                0x1406 => f32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]),
                0x1404 => i32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]) as f32,
                0x1405 => u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]) as f32,
                0x1402 => i16::from_le_bytes([b[o], b[o + 1]]) as f32,
                0x1403 => u16::from_le_bytes([b[o], b[o + 1]]) as f32,
                0x140B => half_to_f32(u16::from_le_bytes([b[o], b[o + 1]])),
                0x1400 => b[o] as i8 as f32,
                _ => b[o] as f32,
            };
            v.push(x);
        }
        out.push(v);
    }
    out
}

fn half_to_f32(h: u16) -> f32 {
    let s = if h & 0x8000 != 0 { -1.0 } else { 1.0 };
    let e = ((h >> 10) & 0x1f) as i32;
    let m = (h & 0x3ff) as f32;
    if e == 0 {
        s * m * 2f32.powi(-24)
    } else if e == 31 {
        if m == 0.0 {
            s * f32::INFINITY
        } else {
            f32::NAN
        }
    } else {
        s * (1.0 + m / 1024.0) * 2f32.powi(e - 15)
    }
}

/// Bounding box of vertices (first two components): (min x, min y, max x, max y).
pub fn bbox2(v: &[Vec<f32>]) -> Option<(f32, f32, f32, f32)> {
    let mut it = v.iter().filter(|p| p.len() >= 2);
    let f = it.next()?;
    let mut r = (f[0], f[1], f[0], f[1]);
    for p in it {
        r.0 = r.0.min(p[0]);
        r.1 = r.1.min(p[1]);
        r.2 = r.2.max(p[0]);
        r.3 = r.3.max(p[1]);
    }
    Some(r)
}

/// Splits a list of items into lines of at most `max` bytes, each with its prefix and "(k/n)".
pub fn chunk_lines(prefix: &str, items: &[String], max: usize) -> Vec<String> {
    let mut rows: Vec<String> = Vec::new();
    let mut cur = String::new();
    for it in items {
        let it = if it.len() > max.saturating_sub(prefix.len() + 16) { format!("{}...", &it[..floor_char(it, max.saturating_sub(prefix.len() + 20))]) } else { it.clone() };
        if !cur.is_empty() && prefix.len() + cur.len() + it.len() + 16 > max {
            rows.push(std::mem::take(&mut cur));
        }
        if !cur.is_empty() {
            cur.push_str("; ");
        }
        cur.push_str(&it);
    }
    if !cur.is_empty() || rows.is_empty() {
        rows.push(cur);
    }
    let n = rows.len();
    rows.into_iter().enumerate().map(|(i, r)| format!("{} ({}/{}) {}", prefix, i + 1, n, r)).collect()
}

fn floor_char(s: &str, mut i: usize) -> usize {
    i = i.min(s.len());
    while i > 0 && !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

/// Extracts lowercase room stem without extension from a background or .zbm filename.
pub fn room_key(name: &str) -> String {
    let b = name.rsplit(['\\', '/']).next().unwrap_or(name).to_ascii_lowercase();
    for ext in [".zbm", ".bm", ".png"] {
        if let Some(s) = b.strip_suffix(ext) {
            return s.to_string();
        }
    }
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modes_and_flags() {
        assert_eq!(window_mode(0x1001 | 0x2), "desktop full screen (FULLSCREEN_DESKTOP)");
        assert_eq!(window_mode(0x1 | 0x4), "exclusive full screen (FULLSCREEN)");
        assert_eq!(window_mode(0x10), "borderless window (BORDERLESS)");
        assert_eq!(window_mode(0x4 | 0x20), "window (windowed)");
        assert_eq!(window_extra(0x80 | 0x200), "maximised,keyboard_focus");
        assert_eq!(window_extra(0), "-");
    }

    #[test]
    fn aspects() {
        assert_eq!(aspect_name(1920, 1080), "16:9");
        assert_eq!(aspect_name(1440, 1080), "4:3");
        assert_eq!(aspect_name(1920, 1200), "16:10");
        assert_eq!(aspect_name(2560, 1080), "21:9");
        assert_eq!(aspect_name(1366, 768), "1.7786:1");
        assert_eq!(aspect_name(0, 5), "?");
    }

    #[test]
    fn win_line_has_bands() {
        let w = WinInfo { win_w: 1920, win_h: 1080, draw_w: 1920, draw_h: 1080, flags: 0x4, ..Default::default() };
        let l = w.line();
        assert!(l.contains("16:9") && l.contains("expected 4:3 box 240,0 1440x1080") && l.contains("bars 240 px"), "{}", l);
        assert!(l.len() < LINE_LEN);
    }

    #[test]
    fn q2_numbers() {
        // edges and cuts
        assert!((q2_forward(0.0) - 0.0).abs() < 1e-12);
        assert!((q2_forward(1.0) - 1.0).abs() < 1e-12);
        assert!((q2_forward(0.25) * 1920.0 - 600.0).abs() < 1e-9, "taglio sinistro a 600 px su 1920");
        assert!((q2_forward(0.75) * 1920.0 - 1320.0).abs() < 1e-9);
        assert!((q2_forward(0.5) - 0.5).abs() < 1e-12);
        // Identical core: slope 1 relative to 4:3 width (1440 -> 1440 px)
        let d = 1e-6;
        let r = |u: f64| (q2_forward(u + d) - q2_forward(u - d)) / (2.0 * d) * 1920.0 / 1440.0;
        assert!((r(0.5) - 1.0).abs() < 1e-6);
        assert!((r(0.2500001) - 1.0).abs() < 1e-3 && (r(0.2499999) - 1.0).abs() < 1e-3, "continuous slope at seam");
        assert!((r(1e-6) - 7.0 / 3.0).abs() < 1e-3, "2.333x at outer edge");
        // Average 1.667x across outer quarter
        assert!(((q2_forward(0.25) - q2_forward(0.0)) * 1920.0 / 360.0 - 5.0 / 3.0).abs() < 1e-9);
    }

    #[test]
    fn q2_roundtrip_mouse() {
        // mouse remap: round-trip error <= 0.5 px at 1920 (here ~1e-9)
        for x in 0..=1920 {
            let v = x as f64 / 1920.0;
            let back = q2_forward(q2_inverse(v)) * 1920.0;
            assert!((back - x as f64).abs() < 1e-6, "x={} back={}", x, back);
        }
        let mut last = -1.0;
        for i in 0..=1000 {
            let u = q2_inverse(i as f64 / 1000.0);
            assert!(u >= last, "monotona");
            last = u;
        }
    }

    #[test]
    fn mouse_zones() {
        let m = mouse_map(100, 540, 1920, 1080, 1920, 1080);
        assert!(m.contains("left bar"), "{}", m);
        let m = mouse_map(960, 540, 1920, 1080, 1920, 1080);
        assert!(m.contains("central core") && m.contains("game 640x480 320.0,240.0") && m.contains("Q2 (same height) 960.0"), "{}", m);
        let m = mouse_map(300, 0, 1920, 1080, 1920, 1080);
        assert!(m.contains("outer left quarter"), "{}", m);
        let m = mouse_map(1679, 10, 1920, 1080, 1920, 1080);
        assert!(m.contains("outer right quarter"), "{}", m);
        // window reduced with a larger drawable (HiDPI)
        let m = mouse_map(480, 270, 960, 540, 1920, 1080);
        assert!(m.contains("drawable 960.0,540.0"), "{}", m);
        assert_eq!(mouse_map(1, 1, 0, 0, 0, 0), "unknown window");
    }

    #[test]
    fn vpbook() {
        let mut b = VpBook::default();
        for _ in 0..3 {
            b.note(0, 1, 0, 0, 1440, 1080);
            b.note(0, 1, 0, 0, 1440, 1080);
            b.note(0, 0, 0, 0, 1920, 1080);
            b.end_frame();
        }
        b.note(1, 0, 240, 0, 1440, 1080);
        b.end_frame();
        let s = b.take_summary();
        assert!(s.starts_with("3 distinct entries in 4 frames, 10 calls"), "{}", s);
        assert!(s.contains("viewport fbo=1 0,0 1440x1080 (4:3) in 3/4") && s.contains("scissor fbo=0 240,0 1440x1080 (4:3) in 1/4"), "{}", s);
        assert_eq!(b.frames, 0);
        assert!(b.take_summary().starts_with("0 distinct"));
    }

    #[test]
    fn uniform_types() {
        assert_eq!(utype(0x8B5C), ("mat4", 16, false));
        assert_eq!(utype(0x8B5E).0, "sampler");
        assert_eq!(std140_floats(0x8B5B), vec![0, 1, 2, 4, 5, 6, 8, 9, 10]);
        assert_eq!(fmt_vals(&[1.0, 0.0, -0.5, 1.33333, 1e-6]), "(1,0,-0.5,1.3333,1.000e-6)");
    }

    #[test]
    fn perspective_detect() {
        // gluPerspective(fovy 60, aspect 4/3) column-major
        let f = 1.0 / (30f32.to_radians()).tan();
        let a = 4.0 / 3.0;
        let (n, fa) = (0.1f32, 100.0f32);
        let m = [f / a, 0.0, 0.0, 0.0, 0.0, f, 0.0, 0.0, 0.0, 0.0, (fa + n) / (n - fa), -1.0, 0.0, 0.0, 2.0 * fa * n / (n - fa), 0.0];
        let (asp, t) = perspective_aspect(&m).unwrap();
        assert!((asp - a).abs() < 1e-4 && !t);
        // transposed
        let mut tr = [0f32; 16];
        for r in 0..4 {
            for c in 0..4 {
                tr[r * 4 + c] = m[c * 4 + r];
            }
        }
        let (asp, t) = perspective_aspect(&tr).unwrap();
        assert!((asp - a).abs() < 1e-4 && t);
        // identity and full MVP: no
        let id = [1.0f32, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
        assert!(perspective_aspect(&id).is_none());
        // inside a UBO at offset 64 bytes
        let mut u = vec![0.5f32; 16];
        u.extend_from_slice(&m);
        let s = scan_perspective(&u);
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].0, 64);
    }

    #[test]
    fn attrs() {
        // full-screen quad: 4 vertices vec3 + vec2 (stride 20)
        let verts: [[f32; 5]; 4] = [[-1.0, -1.0, 0.0, 0.0, 0.0], [1.0, -1.0, 0.0, 1.0, 0.0], [-1.0, 1.0, 0.0, 0.0, 1.0], [1.0, 1.0, 0.0, 1.0, 1.0]];
        let mut b = Vec::new();
        for v in verts.iter() {
            for x in v {
                b.extend_from_slice(&x.to_le_bytes());
            }
        }
        let p = decode_attr(&b, 0x1406, 3, 20, 0, 6);
        assert_eq!(p.len(), 4);
        assert_eq!(p[3], vec![1.0, 1.0, 0.0]);
        let t = decode_attr(&b, 0x1406, 2, 20, 12, 4);
        assert_eq!(t[1], vec![1.0, 0.0]);
        assert_eq!(bbox2(&p), Some((-1.0, -1.0, 1.0, 1.0)));
        assert!(decode_attr(&b, 0x9999, 2, 0, 0, 4).is_empty());
        let h = decode_attr(&[0x00, 0x3c, 0x00, 0xbc], 0x140B, 2, 0, 0, 1);
        assert_eq!(h[0], vec![1.0, -1.0]);
    }

    #[test]
    fn chunks() {
        let items: Vec<String> = (0..50).map(|i| format!("voce_{}=(1,2,3,4)", i)).collect();
        let rows = chunk_lines("wdiag: test", &items, 200);
        assert!(rows.len() > 3);
        assert!(rows.iter().all(|r| r.len() <= 200), "{:?}", rows);
        assert!(rows[0].starts_with("wdiag: test (1/"));
        let long = vec!["x".repeat(5000)];
        let r = chunk_lines("p", &long, LINE_LEN);
        assert!(r[0].len() <= LINE_LEN);
        assert_eq!(chunk_lines("p", &[], 100), vec!["p (1/1) ".to_string()]);
    }

    #[test]
    fn watch_and_rooms() {
        let imp = vec!["SDL_PollEvent".to_string(), "SDL_GetMouseState".to_string(), "SDL_GL_SwapWindow".to_string()];
        let (y, n) = watch_report(&imp, SDL_WATCH);
        assert_eq!(y, vec!["SDL_PollEvent", "SDL_GetMouseState"]);
        assert_eq!(n.len(), SDL_WATCH.len() - 2);
        assert_eq!(room_key("MO_0_DDTWS.zbm"), "mo_0_ddtws");
        assert_eq!(room_key("x\\y\\ga_0_elerv.png"), "ga_0_elerv");
        assert_eq!(room_key("mo_0_ddtws"), "mo_0_ddtws");
    }
}
