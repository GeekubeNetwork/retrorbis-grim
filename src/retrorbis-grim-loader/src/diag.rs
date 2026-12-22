// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
//! Depth-pass diagnostic helpers (pure host-testable logic, no OpenGL calls).
//! Tracks when the engine draws background Z (`z_quad_p`), which FBO/texture/sampler it uses,
//! whether the HD background is already ready, and which programs read or write depth textures.
//! of depth (R32F, R16F, R16, depth) and how much a frame costs. All our own code.

use std::collections::BTreeMap;

/// md5 of the source of `z_quad_p` and `z_quad_565_p` (identical, from an offline report).
pub const Z_SHADER_MD5: &str = "2bcdbbfaec3aae8cbc1d15ed0281ea48";

pub const IFMT_R16: i32 = 0x822a;
pub const IFMT_R16F: i32 = 0x822d;
pub const IFMT_R32F: i32 = 0x822e;

/// Returns true for depth/height formats: R16 (.zbm), R16F, R32F, and depth/stencil formats.
pub fn interesting(ifmt: i32) -> bool {
    matches!(ifmt, 0x822a | 0x822d | 0x822e | 0x81a5 | 0x81a6 | 0x81a7 | 0x8cac | 0x88f0 | 0x8cad)
}

pub fn ifmt_name(ifmt: i32) -> &'static str {
    match ifmt {
        0x822a => "R16",
        0x822d => "R16F",
        0x822e => "R32F",
        0x81a5 => "DEPTH16",
        0x81a6 => "DEPTH24",
        0x81a7 => "DEPTH32",
        0x8cac => "DEPTH32F",
        0x88f0 => "DEPTH24_STENCIL8",
        0x8cad => "DEPTH32F_STENCIL8",
        0x8058 => "RGBA8",
        0x881a => "RGBA16F",
        0x822f => "RG16F",
        0x1907 => "RGB",
        _ => "",
    }
}

/// Matches an engine `.zbm` upload: 640x480, GL_RED, GL_UNSIGNED_SHORT, mip level 0.
pub fn is_zbm_upload(target: i32, level: i32, w: i32, h: i32, fmt: u32, ty: u32) -> bool {
    target == 0x0DE1 && level == 0 && w == 640 && h == 480 && fmt == 0x1903 && ty == 0x1403
}

pub fn att_name(a: u32) -> String {
    match a {
        0x8CE0..=0x8CEF => format!("C{}", a - 0x8CE0),
        0x8D00 => "DEPTH".to_string(),
        0x8D20 => "STENCIL".to_string(),
        0x821A => "DEPTH_STENCIL".to_string(),
        _ => format!("{:#x}", a),
    }
}

/// Compares readiness order of HD background vs Z upload (`bg_ms_ago` vs `z_ms_ago`; larger = earlier).
/// Returns a short label describing which arrived first.
pub fn order_text(bg_ms_ago: Option<u128>, z_ms_ago: Option<u128>) -> &'static str {
    match (bg_ms_ago, z_ms_ago) {
        (None, _) => "HD background never ready",
        (Some(_), None) => "HD background ready, Z not loaded yet",
        (Some(b), Some(z)) => {
            if b > z {
                "HD background ready BEFORE the Z"
            } else if b < z {
                "HD background ready AFTER the Z"
            } else {
                "HD background and Z at the same moment"
            }
        }
    }
}

/// Registry of depth texture readers/writers: kind 0 = read, 1 = FBO write, 2 = .zbm read.
#[derive(Default)]
pub struct UseBook {
    map: BTreeMap<(u8, u32, u32, u32), (u32, u32, u32)>,
    pub max_entries: usize,
}

impl UseBook {
    pub fn new(max_entries: usize) -> Self {
        UseBook { map: BTreeMap::new(), max_entries }
    }
    /// Records one usage; returns true on the first sighting of (program, fbo, texture, kind).
    pub fn note(&mut self, kind: u8, prog: u32, fbo: u32, tex: u32, frame: u32) -> bool {
        let k = (kind, prog, fbo, tex);
        if let Some(v) = self.map.get_mut(&k) {
            v.0 += 1;
            v.2 = frame;
            return false;
        }
        if self.map.len() >= self.max_entries {
            return false;
        }
        self.map.insert(k, (1, frame, frame));
        true
    }
    pub fn len(&self) -> usize {
        self.map.len()
    }
    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }
    /// Summary lines; `name` translates a program into the shader name, `tex_desc` describes a texture.
    pub fn summary(&self, name: &dyn Fn(u32) -> String, tex_desc: &dyn Fn(u32) -> String) -> Vec<String> {
        self.map
            .iter()
            .map(|((kind, prog, fbo, tex), (n, first, last))| {
                format!(
                    "diag: riepilogo {} prog={}({}) fbo={} tex={} {} x{} (frame {}..{})",
                    match kind {
                        0 => "LEGGE",
                        1 => "SCRIVE",
                        _ => "LEGGE-ZBM",
                    },
                    prog,
                    name(*prog),
                    fbo,
                    tex,
                    tex_desc(*tex),
                    n,
                    first,
                    last
                )
            })
            .collect()
    }
}

/// Measurement window of the frame for the `perf:` line.
#[derive(Default)]
pub struct Perf {
    ms: Vec<f32>,
    sum_ms: f64,
}

#[derive(Debug, PartialEq)]
pub struct PerfStats {
    pub frames: u32,
    pub window_ms: f64,
    pub avg_ms: f64,
    pub p99_ms: f64,
    pub max_ms: f64,
    pub fps: f64,
}

impl Perf {
    /// Accumulates one frame duration (ms); returns window stats and resets once `window_ms` elapses.
    pub fn push(&mut self, dt_ms: f64, window_ms: f64) -> Option<PerfStats> {
        if !(0.0..60_000.0).contains(&dt_ms) {
            return None; // long pauses (window lost, loading): they must not pollute the average
        }
        if self.ms.len() < 20_000 {
            self.ms.push(dt_ms as f32);
        }
        self.sum_ms += dt_ms;
        if self.sum_ms < window_ms {
            return None;
        }
        let n = self.ms.len() as u32;
        let mut v = self.ms.clone();
        v.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let idx = ((v.len() as f64 * 0.99).ceil() as usize).saturating_sub(1).min(v.len() - 1);
        let st = PerfStats {
            frames: n,
            window_ms: self.sum_ms,
            avg_ms: self.sum_ms / n as f64,
            p99_ms: v[idx] as f64,
            max_ms: *v.last().unwrap() as f64,
            fps: n as f64 * 1000.0 / self.sum_ms,
        };
        self.ms.clear();
        self.sum_ms = 0.0;
        Some(st)
    }
}

/// (lighthouse): `stutter` line in the log for frames over 30 ms (between two swaps), up to HITCH_MAX lines per session
pub const HITCH_US: u64 = 30_000;
pub const HITCH_MAX: u32 = 600;
pub fn hitch_due(dt_us: u64, logged: u32) -> bool {
    dt_us > HITCH_US && logged < HITCH_MAX
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hitch_threshold() {
        assert!(!hitch_due(30_000, 0) && hitch_due(30_001, 0) && hitch_due(127_000, 599) && !hitch_due(127_000, 600));
    }

    #[test]
    fn zbm_upload_shape() {
        assert!(is_zbm_upload(0x0DE1, 0, 640, 480, 0x1903, 0x1403));
        assert!(!is_zbm_upload(0x0DE1, 0, 640, 480, 0x1907, 0x8363), "RGB565 background is not a zbm");
        assert!(!is_zbm_upload(0x0DE1, 1, 640, 480, 0x1903, 0x1403));
        assert!(!is_zbm_upload(0x0DE1, 0, 1440, 1080, 0x1903, 0x1406), "R32F target is not a zbm");
    }

    #[test]
    fn interesting_formats() {
        assert!(interesting(IFMT_R32F) && interesting(IFMT_R16F) && interesting(IFMT_R16) && interesting(0x88f0));
        assert!(!interesting(0x8058) && !interesting(0x881a), "RGBA8 and RGBA16F are not depth formats");
        assert_eq!(ifmt_name(IFMT_R32F), "R32F");
    }

    #[test]
    fn attachment_names() {
        assert_eq!(att_name(0x8CE0), "C0");
        assert_eq!(att_name(0x8CE3), "C3");
        assert_eq!(att_name(0x8D00), "DEPTH");
        assert_eq!(att_name(0x1234), "0x1234");
    }

    #[test]
    fn order_before_after() {
        assert_eq!(order_text(None, Some(5)), "HD background never ready");
        assert_eq!(order_text(Some(5), None), "HD background ready, Z not loaded yet");
        assert_eq!(order_text(Some(900), Some(10)), "HD background ready BEFORE the Z");
        assert_eq!(order_text(Some(10), Some(900)), "HD background ready AFTER the Z");
        assert_eq!(order_text(Some(7), Some(7)), "HD background and Z at the same moment");
    }

    #[test]
    fn book_first_seen_and_cap() {
        let mut b = UseBook::new(2);
        assert!(b.note(0, 27, 0, 14, 1), "first sighting");
        assert!(!b.note(0, 27, 0, 14, 2), "second sighting: count only");
        assert!(b.note(1, 27, 1, 14, 2), "different kind = new entry");
        assert!(!b.note(1, 99, 1, 14, 3), "cap of 2 entries reached: not recorded");
        assert_eq!(b.len(), 2);
        let lines = b.summary(&|p| format!("p{}", p), &|t| format!("t{}", t));
        assert_eq!(lines.len(), 2);
        assert!(lines[0].contains("LEGGE prog=27(p27) fbo=0 tex=14 t14 x2 (frame 1..2)"), "{}", lines[0]);
        assert!(lines[1].contains("SCRIVE"));
    }

    #[test]
    fn perf_window_stats() {
        let mut p = Perf::default();
        let mut out = None;
        for i in 0..400 {
            let dt = if i == 100 { 40.0 } else { 16.0 };
            if let Some(s) = p.push(dt, 5000.0) {
                out = Some(s);
            }
        }
        let s = out.expect("window closes at 5000 ms threshold");
        assert!(s.frames >= 300 && s.frames <= 320, "{}", s.frames);
        assert_eq!(s.max_ms, 40.0);
        assert!((s.p99_ms - 16.0).abs() < 1e-9 || s.p99_ms == 40.0);
        assert!((s.avg_ms - 16.0).abs() < 0.2);
        assert!((s.fps - 62.0).abs() < 1.5, "{}", s.fps);
        // long pause ignored
        assert!(p.push(120_000.0, 5000.0).is_none());
    }
}
