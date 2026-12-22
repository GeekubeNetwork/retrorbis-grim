// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
//! standalone HD sprite (the pipe of mo_0_ddtws).
//! Some multi-image `.bm` assets are uploaded into dedicated standalone textures rather than the 640x480 background
//! (e.g. mo_tube_wo_canister 497x132 RGB565, glTexSubImage2D every frame) and draws them with the background shader
//! and rendered via the patched shader (`textured_quad_565_linear_p[PATCH-HD]`). Pure host-testable logic here:
//! MD5 -> (sprite, frame, flip) table, engine row stride handling, and HD frame color-key protection.
//! Policy: unknown MD5 = no change (caller passes through to the engine untouched).
use std::collections::BTreeMap;

/// Key colour of the .bm (0xF81F in RGB565) expanded to 8 bits: the patched shader compares it per HD texel.
pub const KEY_RGB: [u8; 3] = [255, 0, 255];
/// HD frames at 4x as the backgrounds and animations.
pub const SCALE: u32 = 4;
/// The patched shader native HD branch activates only on textures wider than 1024 px (`shaderfix.rs`).
pub const SHADER_MIN_W: u32 = 1025;
/// Maximum 640px sprite dimension accepted by the table.
pub const MAX_SIDE: u32 = 640;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpriteSet {
    pub bm: String,
    pub w: u32,
    pub h: u32,
    pub count: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hit {
    pub set: usize,
    pub frame: u32,
    pub flip: bool,
}

#[derive(Default, Debug)]
pub struct SpriteTable {
    pub sets: Vec<SpriteSet>,
    pub by_md5: BTreeMap<String, Hit>,
    pub rows: usize,
    /// Skipped rows (malformed format, inconsistent dimensions, conflicting MD5, or gapped sets).
    pub bad: usize,
}

fn is_md5(s: &str) -> bool {
    s.len() == 32 && s.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}

impl SpriteTable {
    /// Tab-separated format: `md5  flip  bm  frame  w  h`. Blank lines, `#` comments, and `md5` header are skipped.
    pub fn parse(text: &str) -> SpriteTable {
        let mut t = SpriteTable::default();
        let mut raw: Vec<(String, bool, String, u32, u32, u32)> = Vec::new();
        for l in text.lines() {
            let l = l.trim_end_matches('\r');
            if l.trim().is_empty() || l.starts_with('#') || l.starts_with("md5\t") {
                continue;
            }
            let f: Vec<&str> = l.split('\t').collect();
            let ok = (|| {
                if f.len() < 6 {
                    return None;
                }
                let md5 = f[0].trim().to_ascii_lowercase();
                if !is_md5(&md5) {
                    return None;
                }
                let flip = match f[1].trim() {
                    "0" => false,
                    "1" => true,
                    _ => return None,
                };
                let bm = f[2].trim().to_string();
                if bm.is_empty() || !bm.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_') {
                    return None;
                }
                let frame: u32 = f[3].trim().parse().ok().filter(|&k| k < 1000)?;
                let w: u32 = f[4].trim().parse().ok().filter(|&v| v > 0 && v <= MAX_SIDE)?;
                let h: u32 = f[5].trim().parse().ok().filter(|&v| v > 0 && v <= MAX_SIDE)?;
                Some((md5, flip, bm, frame, w, h))
            })();
            match ok {
                Some(r) => raw.push(r),
                None => t.bad += 1,
            }
        }
        // measurements for the .bm: the first wins, inconsistent ones are discarded
        let mut dims: BTreeMap<String, (u32, u32)> = BTreeMap::new();
        let mut frames: BTreeMap<String, Vec<u32>> = BTreeMap::new();
        let mut keep = Vec::new();
        for r in raw {
            let d = *dims.entry(r.2.clone()).or_insert((r.4, r.5));
            if d != (r.4, r.5) {
                t.bad += 1;
                continue;
            }
            frames.entry(r.2.clone()).or_default().push(r.3);
            keep.push(r);
        }
        // set without holes 0..count-1 (otherwise the animation would mix HD and 640): set with holes off
        let mut idx: BTreeMap<String, usize> = BTreeMap::new();
        for (bm, mut fr) in frames {
            fr.sort_unstable();
            fr.dedup();
            let count = fr.len() as u32;
            if fr.iter().enumerate().all(|(i, &k)| k == i as u32) {
                let (w, h) = dims[&bm];
                idx.insert(bm.clone(), t.sets.len());
                t.sets.push(SpriteSet { bm, w, h, count });
            }
        }
        // Conflicting MD5 (same hash mapped to different frame or flip) = ambiguous: drop entirely.
        let mut conflict: Vec<String> = Vec::new();
        for (md5, flip, bm, frame, _, _) in keep {
            let Some(&set) = idx.get(&bm) else {
                t.bad += 1;
                continue;
            };
            let hit = Hit { set, frame, flip };
            match t.by_md5.get(&md5) {
                Some(h) if *h != hit => {
                    conflict.push(md5);
                    t.bad += 1;
                }
                Some(_) => {}
                None => {
                    t.by_md5.insert(md5, hit);
                    t.rows += 1;
                }
            }
        }
        for m in conflict {
            if t.by_md5.remove(&m).is_some() {
                t.rows -= 1;
                t.bad += 1;
            }
        }
        // After conflict removal every frame must still have at least one MD5; otherwise keep the whole set 640px.
        let mut seen: Vec<Vec<bool>> = t.sets.iter().map(|s| vec![false; s.count as usize]).collect();
        for h in t.by_md5.values() {
            if let Some(v) = seen.get_mut(h.set).and_then(|v| v.get_mut(h.frame as usize)) {
                *v = true;
            }
        }
        let broken: Vec<usize> = seen.iter().enumerate().filter(|(_, v)| v.iter().any(|b| !b)).map(|(i, _)| i).collect();
        if !broken.is_empty() {
            let before = t.by_md5.len();
            t.by_md5.retain(|_, h| !broken.contains(&h.set));
            let gone = before - t.by_md5.len();
            t.rows -= gone;
            t.bad += gone;
        }
        t
    }
    pub fn is_empty(&self) -> bool {
        self.by_md5.is_empty()
    }
    pub fn len(&self) -> usize {
        self.by_md5.len()
    }
    /// Quick dimension pre-filter before computing MD5.
    pub fn has_size(&self, w: i32, h: i32) -> bool {
        w > 0 && h > 0 && self.sets.iter().any(|s| s.w == w as u32 && s.h == h as u32)
    }
    pub fn lookup(&self, md5: &str) -> Option<Hit> {
        self.by_md5.get(md5).copied()
    }
    pub fn set_of(&self, bm: &str) -> Option<usize> {
        self.sets.iter().position(|s| s.bm == bm)
    }
}

/// Name of the frame HD in the mod (Mods\...\spritehd_<bm>_NNN.png).
pub fn hd_name(bm: &str, frame: u32) -> String {
    format!("spritehd_{}_{:03}.png", bm, frame)
}

/// Verifies that an HD frame is exact 4x and wide enough for the native shader HD branch.
pub fn hd_dims_ok(set: &SpriteSet, w: u32, h: u32) -> bool {
    w == set.w * SCALE && h == set.h * SCALE && w >= SHADER_MIN_W
}

/// Computes row stride in bytes for engine upload data (`GL_UNPACK_ROW_LENGTH` and `GL_UNPACK_ALIGNMENT`).
pub fn row_stride(w: u32, bpp: u32, row_length: i32, align: i32) -> usize {
    let px = if row_length > 0 { row_length as u32 } else { w };
    let raw = (px as usize) * (bpp as usize);
    let a = match align {
        1 | 2 | 4 | 8 => align as usize,
        _ => 4,
    };
    raw.div_ceil(a) * a
}

/// Computes exact byte count to read from the engine pointer without reading past the last row.
pub fn src_len(w: u32, h: u32, bpp: u32, stride: usize) -> usize {
    if h == 0 {
        return 0;
    }
    stride * (h as usize - 1) + (w as usize) * (bpp as usize)
}

/// Extracts tightly packed rows (no stride padding) from engine upload data. Returns None if buffer/stride invalid.
pub fn tight_rows(data: &[u8], w: u32, h: u32, bpp: u32, stride: usize) -> Option<Vec<u8>> {
    let row = (w as usize) * (bpp as usize);
    if stride < row || data.len() < src_len(w, h, bpp, stride) {
        return None;
    }
    if stride == row {
        return Some(data[..row * h as usize].to_vec());
    }
    let mut out = Vec::with_capacity(row * h as usize);
    for r in 0..h as usize {
        out.extend_from_slice(&data[r * stride..r * stride + row]);
    }
    Some(out)
}

/// RGBA HD -> RGB with the key: alfa < 128 = KEY_RGB (transparent in the shader), otherwise the color.
/// An opaque colour that would fall within the key tolerance (8*|d| < 1 in the shader) is moved as soon as it is outside.
/// Returns (rgb, key pixels, opaque pixels moved).
pub fn bake_rgb(rgba: &[u8], w: u32, h: u32) -> Option<(Vec<u8>, usize, usize)> {
    let n = (w as usize) * (h as usize);
    if rgba.len() != n * 4 {
        return None;
    }
    let mut out = Vec::with_capacity(n * 3);
    let (mut keys, mut moved) = (0usize, 0usize);
    for p in rgba.chunks_exact(4) {
        if p[3] < 128 {
            out.extend_from_slice(&KEY_RGB);
            keys += 1;
        } else if near_key(p[0], p[1], p[2]) {
            // Green is the channel farthest from magenta key: nudge green until outside key tolerance.
            out.extend_from_slice(&[p[0], p[1].max(40), p[2]]);
            moved += 1;
        } else {
            out.extend_from_slice(&p[..3]);
        }
    }
    Some((out, keys, moved))
}

/// Same test as the shader: dot(8*|c-key|) < 1 (colours normalised 0..1).
pub fn near_key(r: u8, g: u8, b: u8) -> bool {
    let d = |a: u8, k: u8| 8.0 * ((a as f32 - k as f32).abs() / 255.0);
    let (x, y, z) = (d(r, KEY_RGB[0]), d(g, KEY_RGB[1]), d(b, KEY_RGB[2]));
    x * x + y * y + z * z < 1.0
}

/// Returns vertically flipped rows (for bottom-up engine uploads).
pub fn flip_rows(buf: &[u8], row_bytes: usize, h: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(buf.len());
    for r in (0..h).rev() {
        out.extend_from_slice(&buf[r * row_bytes..(r + 1) * row_bytes]);
    }
    out
}

/// Memory footprint in MB of a decoded RGB sprite set (for logging and memory guard).
pub fn set_bytes(set: &SpriteSet) -> usize {
    (set.w * SCALE) as usize * (set.h * SCALE) as usize * 3 * set.count as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(i: u32) -> String {
        format!("{:032x}", 0xabc000 + i)
    }
    fn table(n: u32) -> String {
        let mut s = String::from("md5\tflip\tbm\tframe\tw\th\n");
        for k in 0..n {
            s += &format!("{}\t0\tmo_tube_wo_canister\t{}\t497\t132\n", m(k), k);
            s += &format!("{}\t1\tmo_tube_wo_canister\t{}\t497\t132\n", m(100 + k), k);
        }
        s
    }

    #[test]
    fn parse_and_lookup_25_frames_both_orientations() {
        let t = SpriteTable::parse(&table(25));
        assert_eq!(t.sets.len(), 1);
        assert_eq!(t.sets[0], SpriteSet { bm: "mo_tube_wo_canister".into(), w: 497, h: 132, count: 25 });
        assert_eq!(t.len(), 50);
        assert_eq!(t.bad, 0);
        assert_eq!(t.lookup(&m(7)), Some(Hit { set: 0, frame: 7, flip: false }));
        assert_eq!(t.lookup(&m(124)), Some(Hit { set: 0, frame: 24, flip: true }));
        assert_eq!(t.lookup(&m(99)), None);
        assert!(t.has_size(497, 132) && !t.has_size(640, 480) && !t.has_size(132, 497) && !t.has_size(-497, 132));
        assert_eq!(t.set_of("mo_tube_wo_canister"), Some(0));
        assert_eq!(set_bytes(&t.sets[0]), 1988 * 528 * 3 * 25);
    }

    #[test]
    fn uppercase_md5_and_crlf_accepted_garbage_rejected() {
        let s = format!("{}\t0\tbm_a\t0\t497\t132\r\n# commento\n\nxx\t0\tbm_a\t1\t497\t132\n{}\t2\tbm_a\t1\t497\t132\n", m(1).to_uppercase(), m(2));
        let t = SpriteTable::parse(&s);
        assert_eq!(t.len(), 1);
        assert_eq!(t.bad, 2);
        assert_eq!(t.lookup(&m(1)), Some(Hit { set: 0, frame: 0, flip: false }));
    }

    #[test]
    fn set_with_a_gap_is_disabled() {
        let s = format!("{}\t0\tbm_a\t0\t100\t50\n{}\t0\tbm_a\t2\t100\t50\n", m(1), m(2));
        let t = SpriteTable::parse(&s);
        assert!(t.is_empty() && t.sets.is_empty());
        assert_eq!(t.bad, 2);
    }

    #[test]
    fn conflicting_md5_removed_and_inconsistent_size_rejected() {
        let s = format!("{a}\t0\tbm_a\t0\t100\t50\n{b}\t0\tbm_a\t1\t100\t50\n{a}\t0\tbm_a\t1\t100\t50\n{c}\t0\tbm_a\t1\t101\t50\n", a = m(1), b = m(2), c = m(3));
        let t = SpriteTable::parse(&s);
        assert_eq!(t.lookup(&m(1)), None, "ambiguous MD5: no match");
        assert_eq!(t.lookup(&m(3)), None);
        assert_eq!(t.sets[0].count, 2);
        // Frame 0 has no remaining MD5: whole set stays 640px (never mix HD and 640px frames).
        assert_eq!(t.lookup(&m(2)), None);
        assert!(t.is_empty());
        // without the conflict the set is complete
        let ok = SpriteTable::parse(&format!("{a}	0	bm_a	0	100	50
{b}	0	bm_a	1	100	50
", a = m(1), b = m(2)));
        assert_eq!(ok.lookup(&m(2)), Some(Hit { set: 0, frame: 1, flip: false }));
    }

    #[test]
    fn oversize_rows_rejected() {
        let s = format!("{}\t0\tbm_a\t0\t641\t50\n{}\t0\tbm b\t0\t10\t10\n", m(1), m(2));
        assert!(SpriteTable::parse(&s).is_empty());
    }

    #[test]
    fn stride_and_tight_rows_with_alignment_4() {
        // 497 px RGB565 = 994 byte, with GL_UNPACK_ALIGNMENT 4 the line occupa 996
        assert_eq!(row_stride(497, 2, 0, 4), 996);
        assert_eq!(row_stride(497, 2, 0, 1), 994);
        assert_eq!(row_stride(497, 2, 0, 2), 994);
        assert_eq!(row_stride(497, 2, 0, 8), 1000);
        assert_eq!(row_stride(497, 2, 512, 4), 1024);
        assert_eq!(row_stride(497, 2, 0, 3), 996, "invalid alignment defaults to 4");
        assert_eq!(src_len(497, 132, 2, 996), 996 * 131 + 994);
        let (w, h) = (3u32, 2u32);
        let data = [1u8, 2, 3, 4, 5, 6, 0xEE, 0xEE, 7, 8, 9, 10, 11, 12];
        assert_eq!(tight_rows(&data, w, h, 2, 8).unwrap(), vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]);
        assert!(tight_rows(&data[..13], w, h, 2, 8).is_none());
        assert!(tight_rows(&data, w, h, 2, 4).is_none());
        assert_eq!(tight_rows(&data[..12], w, h, 2, 6).unwrap().len(), 12);
    }

    #[test]
    fn bake_uses_key_for_transparent_and_moves_near_key() {
        let rgba = [10u8, 20, 30, 255, 1, 2, 3, 0, 250, 5, 250, 255, 200, 100, 50, 127];
        let (rgb, keys, moved) = bake_rgb(&rgba, 2, 2).unwrap();
        assert_eq!(&rgb[0..3], &[10, 20, 30]);
        assert_eq!(&rgb[3..6], &KEY_RGB);
        assert_eq!(&rgb[6..9], &[250, 40, 250]);
        assert!(!near_key(250, 40, 250));
        assert_eq!(&rgb[9..12], &KEY_RGB);
        assert_eq!((keys, moved), (2, 1));
        assert!(near_key(255, 0, 255) && !near_key(0, 0, 0));
        assert!(bake_rgb(&rgba[..15], 2, 2).is_none());
    }

    #[test]
    fn flip_rows_and_hd_dims() {
        assert_eq!(flip_rows(&[1, 2, 3, 4, 5, 6], 2, 3), vec![5, 6, 3, 4, 1, 2]);
        let s = SpriteSet { bm: "x".into(), w: 497, h: 132, count: 25 };
        assert!(hd_dims_ok(&s, 1988, 528));
        assert!(!hd_dims_ok(&s, 1491, 396));
        let small = SpriteSet { bm: "y".into(), w: 100, h: 50, count: 1 };
        assert!(!hd_dims_ok(&small, 400, 200), "below 1025 px the shader would decimate HD");
        assert_eq!(hd_name("mo_tube_wo_canister", 7), "spritehd_mo_tube_wo_canister_007.png");
    }
}

// ---- soft edge of the key, CPU mirror of the patched shader (for the tests) ----
// The edge of the HD frames of the pipeline is the 640 mask enlarged 4x (steps of 4 HD texels). The shader redoes the mask
// on the 640 grid (centres of the 4x4 blocks), filters it with a 5x5 gaussian (sigma 1 texel 640) and cuts at 0.5 with a
// Smoothstep across one screen pixel (fwidth): smooth silhouette, identical interior, zero extra RAM or files.
/// sigma of the gaussian in 640 texels
pub const SOFTKEY_SIGMA: f32 = 1.0;
/// Normalized 5-tap weights for 640px texels (offsets -2..2) at fractional distance `d` in [-0.5, 0.5].
pub fn softkey_w(d: f32) -> [f32; 5] {
    let mut w = [0f32; 5];
    let mut s = 0.0;
    for (i, x) in w.iter_mut().enumerate() {
        let o = i as f32 - 2.0;
        *x = (-0.5 * (o - d) * (o - d) / (SOFTKEY_SIGMA * SOFTKEY_SIGMA)).exp();
        s += *x;
    }
    for x in &mut w {
        *x /= s;
    }
    w
}
/// Filtered coverage (before the smoothstep) at point (gx, gy) in 640 texel coordinates (centre of texel i = i).
/// mask(x, y) = 1.0 opaque, 0.0 key (outside the edges: caller replicates the edge, as the clamp of the shader does).
pub fn softkey_m(mask: impl Fn(i32, i32) -> f32, gx: f32, gy: f32) -> f32 {
    let (ix, iy) = ((gx + 0.5).floor(), (gy + 0.5).floor());
    let (wx, wy) = (softkey_w(gx - ix), softkey_w(gy - iy));
    let mut m = 0.0;
    for (j, wyj) in wy.iter().enumerate() {
        for (i, wxi) in wx.iter().enumerate() {
            m += wxi * wyj * mask(ix as i32 + i as i32 - 2, iy as i32 + j as i32 - 2);
        }
    }
    m
}
pub fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
/// Final alpha coverage matching the shader: band +-e around 0.5, e = 0.75 * fwidth(m) clamped to [0.02, 0.5].
pub fn softkey_cov(m: f32, fwidth: f32) -> f32 {
    let e = (fwidth * 0.75).clamp(0.02, 0.5);
    smoothstep(0.5 - e, 0.5 + e, m)
}
/// HD texel sampled for 640px texel `g` (center of SCALE x SCALE block): g*4+2.
pub fn softkey_hd_texel(g: i32, scale: u32) -> i32 {
    ((g as f32 + 0.5) * scale as f32) as i32
}

// ---- HD frame retention and zone-entry preloading ----
/// HD frames of a sprite that can be freed: no texture shows them and not used for at least max_idle_ms.
/// Last use = ready time, last displayed frame, or zone entry. None = unknown use: never evict
/// (prevents preloaded sprites from being evicted immediately before first display).
pub fn idle_expired(since_use_ms: Option<u128>, in_use: bool, max_idle_ms: u128) -> bool {
    !in_use && since_use_ms.map(|t| t >= max_idle_ms).unwrap_or(false)
}
/// Retention used by the memory guard: 5 s only if memory is critical, otherwise the normal one (30 s).
pub fn shed_idle_ms(critical: bool, normal_ms: u128) -> u128 {
    if critical {
        5000
    } else {
        normal_ms
    }
}
/// Zone of a sprite or of a room: prefix before the first '_' ("mo_tube_wo_canister" -> "mo", "mo_0_ddtws" -> "mo").
pub fn zone_of(name: &str) -> &str {
    name.split('_').next().unwrap_or("")
}
/// Returns true if `room` belongs to the sprite zone (matching `xx_` prefix).
pub fn zone_match(bm: &str, room: &str) -> bool {
    let z = zone_of(bm);
    room.contains('_') && !z.is_empty() && z.eq_ignore_ascii_case(zone_of(room))
}

#[cfg(test)]
mod softkey_tests {
    use super::*;
    #[test]
    fn softkey_weights_normalised_and_symmetric() {
        for k in 0..=20 {
            let d = -0.5 + k as f32 * 0.05;
            let w = softkey_w(d);
            assert!((w.iter().sum::<f32>() - 1.0).abs() < 1e-5);
            let wm = softkey_w(-d);
            for i in 0..5 {
                assert!((w[i] - wm[4 - i]).abs() < 1e-5);
            }
        }
        let w = softkey_w(0.0);
        assert!(w[2] > w[1] && w[1] > w[0]);
        assert_eq!(softkey_hd_texel(0, 4), 2);
        assert_eq!(softkey_hd_texel(10, 4), 42);
    }
    #[test]
    fn softkey_interior_unchanged_and_key_transparent() {
        for k in 0..10 {
            let (x, y) = (3.0 + k as f32 * 0.37, 7.0 - k as f32 * 0.21);
            let m = softkey_m(|_, _| 1.0, x, y);
            assert!((m - 1.0).abs() < 1e-5);
            assert!(softkey_cov(m, 0.3) > 0.9999, "solid interior unchanged");
            assert!(softkey_cov(softkey_m(|_, _| 0.0, x, y), 0.3) == 0.0, "color key = transparent");
        }
        assert_eq!(smoothstep(0.0, 1.0, 0.5), 0.5);
    }
    #[test]
    fn softkey_straight_edge_stays_in_place() {
        // opaque half plane x <= 0: edge between texels 0 and 1 (x = 0.5)
        let m = softkey_m(|x, _| if x <= 0 { 1.0 } else { 0.0 }, 0.5, 3.0);
        assert!((m - 0.5).abs() < 0.02, "straight edge: 0.5 on true border ({m})");
        assert!(softkey_m(|x, _| if x <= 0 { 1.0 } else { 0.0 }, -1.0, 3.0) > 0.9);
        assert!(softkey_m(|x, _| if x <= 0 { 1.0 } else { 0.0 }, 2.0, 3.0) < 0.1);
        // Antialias band widens with fwidth and stays clamped.
        assert!((softkey_cov(0.5, 0.0) - 0.5).abs() < 1e-4 && softkey_cov(0.53, 0.0) == 1.0 && softkey_cov(0.51, 0.4) < 0.6 && softkey_cov(0.1, 0.4) == 0.0);
    }
    #[test]
    fn softkey_staircase_becomes_straighter() {
        // 640 scale as the pipeline edge: opaque if y >= floor(x/3) (1 texel every 3), average line y = x/3 - 5/6
        let mask = |x: i32, y: i32| if y >= x.div_euclid(3) { 1.0 } else { 0.0 };
        let (mut dev_bin, mut dev_soft) = (0f32, 0f32);
        for k in 0..240 {
            let x = 6.0 + k as f32 * 0.05;
            let ideal = x / 3.0 - 5.0 / 6.0;
            // edge binary: between texels floor(x/3)-1 and floor(x/3) (centre texel = integer, edge at -0.5)
            let xb = (x + 0.5).floor() as i32;
            let yb = xb.div_euclid(3) as f32 - 0.5;
            dev_bin = dev_bin.max((yb - ideal).abs());
            // soft edge: where m = 0.5 along y (bisection)
            let (mut lo, mut hi) = (ideal - 3.0, ideal + 3.0);
            for _ in 0..40 {
                let mid = 0.5 * (lo + hi);
                if softkey_m(mask, x, mid) < 0.5 {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            dev_soft = dev_soft.max((0.5 * (lo + hi) - ideal).abs());
        }
        eprintln!("softkey scale: max deviation from line binary {dev_bin:.3} 640-texels, soft {dev_soft:.3}");
        assert!(dev_soft < 0.5 * dev_bin, "binario {dev_bin} morbido {dev_soft}");
    }
    #[test]
    fn retention_and_zone() {
        // Ready for 7 ms, never shown yet, 5 s guard -> must NOT be evicted.
        assert!(!idle_expired(Some(7), false, shed_idle_ms(false, 30_000)));
        assert!(!idle_expired(Some(6_000), false, shed_idle_ms(false, 30_000)), "30 s as designed");
        assert!(idle_expired(Some(30_000), false, 30_000));
        assert!(idle_expired(Some(6_000), false, shed_idle_ms(true, 30_000)), "critical memory: 5 s");
        assert!(!idle_expired(Some(99_000), true, 30_000), "currently bound to a texture: never evict");
        assert!(!idle_expired(None, false, 30_000));
        assert_eq!(zone_of("mo_tube_wo_canister"), "mo");
        assert!(zone_match("mo_tube_wo_canister", "mo_0_ddtws") && zone_match("mo_tube_wo_canister", "MO_1_x"));
        assert!(!zone_match("mo_tube_wo_canister", "lx_0_dokla") && !zone_match("mo_tube_wo_canister", "mo") && !zone_match("", "mo_0"));
    }
}
