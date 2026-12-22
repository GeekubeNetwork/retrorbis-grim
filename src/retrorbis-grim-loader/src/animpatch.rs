// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
//! Background replacement policy: only the MD5 table activates HD.
//! The composition/patch and the recognition as an HD source have been removed
//! (signature helpers remain available for unit tests and diagnostic logging).
//! Perceptual block signatures are never used to trigger HD replacement directly.

use std::sync::Arc;

pub const W: usize = 640;
pub const H: usize = 480;
pub const GW: usize = 40;
pub const GH: usize = 30;
pub type Sig = Vec<[u8; 3]>;
pub const SIG_TOL: u32 = 24;

#[inline]
pub fn px(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[2 * i], b[2 * i + 1]])
}

/// RGB565 -> RGB 8 bit (replicating the high bits, as the driver does).
#[inline]
pub fn rgb(v: u16) -> [f32; 3] {
    let r = ((v >> 11) & 31) as u32;
    let g = ((v >> 5) & 63) as u32;
    let b = (v & 31) as u32;
    [((r << 3) | (r >> 2)) as f32, ((g << 2) | (g >> 4)) as f32, ((b << 3) | (b >> 2)) as f32]
}

/// Computes a 16x16 block signature of an RGB565 640x480 frame.
pub fn sig_from_rgb565(frame: &[u8]) -> Sig {
    let (bw, bh) = (W / GW, H / GH);
    let mut out = Vec::with_capacity(GW * GH);
    for by in 0..GH {
        for bx in 0..GW {
            let mut s = [0f32; 3];
            for y in by * bh..(by + 1) * bh {
                for x in bx * bw..(bx + 1) * bw {
                    let c = rgb(px(frame, y * W + x));
                    s[0] += c[0];
                    s[1] += c[1];
                    s[2] += c[2];
                }
            }
            let n = (bw * bh) as f32;
            out.push([(s[0] / n + 0.5) as u8, (s[1] / n + 0.5) as u8, (s[2] / n + 0.5) as u8]);
        }
    }
    out
}

/// Computes a 16x16 block signature of an HD RGBA PNG.
pub fn sig_from_rgba(rgba: &[u8], w: usize, h: usize) -> Sig {
    let mut out = Vec::with_capacity(GW * GH);
    if w < GW || h < GH || rgba.len() < w * h * 4 {
        return out;
    }
    for by in 0..GH {
        let (y0, y1) = (by * h / GH, (by + 1) * h / GH);
        for bx in 0..GW {
            let (x0, x1) = (bx * w / GW, (bx + 1) * w / GW);
            let mut s = [0u64; 3];
            for y in y0..y1 {
                let row = &rgba[(y * w + x0) * 4..(y * w + x1) * 4];
                for p in row.chunks_exact(4) {
                    s[0] += p[0] as u64;
                    s[1] += p[1] as u64;
                    s[2] += p[2] as u64;
                }
            }
            let n = ((y1 - y0) * (x1 - x0)) as u64;
            out.push([((s[0] + n / 2) / n) as u8, ((s[1] + n / 2) / n) as u8, ((s[2] + n / 2) / n) as u8]);
        }
    }
    out
}

pub fn sig_vflip(s: &Sig) -> Sig {
    let mut o = Vec::with_capacity(s.len());
    for by in (0..GH).rev() {
        o.extend_from_slice(&s[by * GW..(by + 1) * GW]);
    }
    o
}

/// Percentage of matching blocks (per-channel diff sum <= tol).
pub fn sig_match_pct(a: &Sig, b: &Sig, tol: u32) -> u32 {
    if a.len() != GW * GH || b.len() != GW * GH {
        return 0;
    }
    let n = a.iter().zip(b).filter(|(x, y)| (0..3).map(|c| (x[c] as i32 - y[c] as i32).unsigned_abs()).sum::<u32>() <= tol).count();
    (n * 100 / (GW * GH)) as u32
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ident {
    pub stem: String,
    pub flip: bool,
    pub pct: u32,
    pub second: u32,
}

/// Picks the best candidate with match >= `min_pct` and margin >= `margin` over runner-up.
/// Not an HD trigger source; kept for unit tests and diagnostics.
pub fn identify(frame: &Sig, cands: &[(String, Arc<Sig>)], min_pct: u32, margin: u32) -> Option<Ident> {
    let mut scores: Vec<(u32, bool, &str)> = Vec::new();
    for (stem, s) in cands {
        let a = sig_match_pct(frame, s, SIG_TOL);
        let b = sig_match_pct(frame, &sig_vflip(s), SIG_TOL);
        if b > a {
            scores.push((b, true, stem));
        } else {
            scores.push((a, false, stem));
        }
    }
    scores.sort_by(|x, y| y.0.cmp(&x.0));
    let best = scores.first()?;
    let second = scores.get(1).map(|s| s.0).unwrap_or(0);
    if best.0 >= min_pct && best.0 >= second + margin {
        Some(Ident { stem: best.2.to_string(), flip: best.1, pct: best.0, second })
    } else {
        None
    }
}

/// Decides how to handle a 640x480 frame. Only an MD5 table match enables HD.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BgAction {
    TableHd,
    Fallback640,
    EnginePass,
}

pub fn bg_action(table_hit: bool, tex_is_hd: bool) -> BgAction {
    if table_hit {
        BgAction::TableHd
    } else if tex_is_hd {
        BgAction::Fallback640
    } else {
        BgAction::EnginePass
    }
}

/// A/B toggle shows the clean table original rather than the current animation frame.
pub fn ab_pick_orig<'a>(orig: Option<&'a [u8]>) -> Option<&'a [u8]> {
    orig
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(v: u16) -> Vec<u8> {
        let mut b = Vec::with_capacity(W * H * 2);
        for _ in 0..W * H {
            b.extend_from_slice(&v.to_le_bytes());
        }
        b
    }
    fn grad(seed: u32) -> Vec<u8> {
        let mut b = Vec::with_capacity(W * H * 2);
        for y in 0..H {
            for x in 0..W {
                let r = (((x as u32 * 7 + seed * 31) / 11) & 31) as u16;
                let g = (((y as u32 * 5 + x as u32 + seed * 17) / 5) & 63) as u16;
                let bl = (((x as u32 + y as u32 * 3 + seed * 13) / 13) & 31) as u16;
                b.extend_from_slice(&((r << 11) | (g << 5) | bl).to_le_bytes());
            }
        }
        b
    }
    fn to_rgba_hd(f: &[u8], k: usize) -> Vec<u8> {
        let (hw, hh) = (W * k, H * k);
        let mut o = Vec::with_capacity(hw * hh * 4);
        for y in 0..hh {
            for x in 0..hw {
                let c = rgb(px(f, (y / k) * W + x / k));
                o.extend_from_slice(&[c[0] as u8, c[1] as u8, c[2] as u8, 255]);
            }
        }
        o
    }

    #[test]
    fn sig_identify_with_animated_region_and_margin() {
        let (a, b, c) = (grad(1), grad(2), grad(3));
        let cands: Vec<(String, Arc<Sig>)> = [("ga_a", &a), ("ga_b", &b), ("ga_c", &c)]
            .iter()
            .map(|(n, f)| (n.to_string(), Arc::new(sig_from_rgba(&to_rgba_hd(f, 4), W * 4, H * 4))))
            .collect();
        let mut fr = b.clone();
        for y in 100..180 {
            for x in 300..396 {
                let i = y * W + x;
                fr[2 * i..2 * i + 2].copy_from_slice(&0xF81Fu16.to_le_bytes());
            }
        }
        let id = identify(&sig_from_rgb565(&fr), &cands, 40, 15).expect("identified");
        assert_eq!((id.stem.as_str(), id.flip), ("ga_b", false));
        assert!(id.pct >= 90, "{:?}", id);
        // a `dirty` frame is still recognised: it must not become an HD source
        assert_eq!(bg_action(false, true), BgAction::Fallback640);
        assert_eq!(bg_action(false, false), BgAction::EnginePass);
        let mut fl = Vec::new();
        for y in (0..H).rev() {
            fl.extend_from_slice(&b[y * W * 2..(y + 1) * W * 2]);
        }
        let id2 = identify(&sig_from_rgb565(&fl), &cands, 40, 15).expect("identified flipped");
        assert_eq!((id2.stem.as_str(), id2.flip), ("ga_b", true));
        assert!(identify(&sig_from_rgb565(&flat(0)), &cands, 40, 15).is_none());
        let twin = vec![cands[1].clone(), ("ga_b2".to_string(), cands[1].1.clone())];
        assert!(identify(&sig_from_rgb565(&b), &twin, 40, 15).is_none());
        assert!(identify(&sig_from_rgb565(&b), &[], 40, 15).is_none());
    }

    #[test]
    fn table_anim_does_not_stay_hd_static_and_ab_uses_clean_orig() {
        // MD5 in table -> HD
        assert_eq!(bg_action(true, false), BgAction::TableHd);
        assert_eq!(bg_action(true, true), BgAction::TableHd);
        // Animated background (e.g. door): unknown frame while texture is HD -> fall back to 640px, never keep stale HD.
        assert_eq!(bg_action(false, true), BgAction::Fallback640);
        // Subsequent frames after fallback pass through to engine; signature match must not re-enable HD.
        assert_eq!(bg_action(false, false), BgAction::EnginePass);
        // F11 A/B shows clean original, not current animation frame.
        assert_eq!(ab_pick_orig(Some(b"orig_pulito")).unwrap(), b"orig_pulito");
        assert!(ab_pick_orig(None).is_none());
    }
}
