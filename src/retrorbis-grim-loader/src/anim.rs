// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
//! multi-image `.bm` animations in HD (doors, elevators, ...). Our own code.
//!
//! Facts verified offline on real tester logs (offline Python scripts):
//! During an animation the engine re-uploads the full 640x480 background with the `.bm` frame composited
//! at the `(x, y)` offset stored in the `.bm` header (0x14, 0x18), treating 0xF81F as transparent.
//! Most previously unknown background MD5s are explained by these `.bm` composites.
//!
//! Pure host-testable logic here: tables, exact frame explanation as clean background + `.bm` frames,
//! dirty rectangles to redraw, and HD sub-region compositing.
use std::collections::BTreeMap;

pub const KEY: u16 = 0xF81F;
pub const W: usize = 640;
pub const H: usize = 480;
/// The HD frames are ESRGAN x4: they are composed only on 4x HD backgrounds (2560x1920).
pub const SCALE: u32 = 4;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Patch {
    pub bm: String,
    pub frame: u32,
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BmGeom {
    pub count: u32,
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

/// Pack tables: `retrorbis_grim-anim.tsv` (multi-image `.bm` geometry) and
/// `retrorbis_grim-anim-md5.tsv` (precomputed background + frame composites: fallback when the clean background is not known).
#[derive(Debug, Default, Clone)]
pub struct AnimTables {
    pub bms: BTreeMap<String, BmGeom>,
    /// md5 -> (background, flipped, [(bm, frame)]) — supports multiple patches per row (`bm:k+bm:k`).
    pub comp: BTreeMap<String, (String, bool, Vec<(String, u32)>)>,
    /// Valid rows loaded from `retrorbis_grim-anim-md5.tsv`.
    pub comp_rows: usize,
}

impl AnimTables {
    /// rows `bm frame x y w h ...` (one per frame; first row `bm...` and `#` skipped)
    pub fn parse_frames(&mut self, text: &str) {
        for line in text.lines() {
            let l = line.trim();
            if l.is_empty() || l.starts_with('#') || l.starts_with("bm\t") {
                continue;
            }
            let f: Vec<&str> = l.split('\t').collect();
            if f.len() < 6 {
                continue;
            }
            let n = |i: usize| f[i].parse::<u32>().ok();
            let (Some(k), Some(x), Some(y), Some(w), Some(h)) = (n(1), n(2), n(3), n(4), n(5)) else { continue };
            if w == 0 || h == 0 || x + w > W as u32 || y + h > H as u32 {
                continue;
            }
            let e = self.bms.entry(f[0].to_lowercase()).or_insert(BmGeom { count: 0, x, y, w, h });
            if e.x == x && e.y == y && e.w == w && e.h == h {
                e.count = e.count.max(k + 1);
            }
        }
    }
    /// Rows: `md5 background flip bm frame [rest]`; `bm` column also accepts `bm:k+bm:k+...` (up to 6 patches
    /// drawn in order; the `frame` column is kept for compatibility and ignored when `+` syntax is used).
    pub fn parse_composites(&mut self, text: &str) {
        for line in text.lines() {
            let l = line.trim();
            if l.is_empty() || l.starts_with('#') || l.starts_with("md5\t") {
                continue;
            }
            let f: Vec<&str> = l.split('\t').collect();
            if f.len() < 5 || f[0].len() != 32 {
                continue;
            }
            let (Ok(fl), Ok(k)) = (f[2].parse::<u32>(), f[4].parse::<u32>()) else { continue };
            let col = f[3].to_lowercase();
            let list: Vec<(String, u32)> = if col.contains('+') || col.contains(':') {
                col.split('+').filter_map(|e| e.split_once(':').and_then(|(b, n)| n.parse::<u32>().ok().map(|n| (b.to_string(), n)))).collect()
            } else {
                vec![(col.clone(), k)]
            };
            let n_parts = col.split('+').count();
            if list.is_empty() || list.len() != n_parts || list.len() > 6 || list.iter().any(|(b, n)| self.bms.get(b).map(|g| *n < g.count) != Some(true)) {
                continue;
            }
            self.comp_rows += 1;
            self.comp.entry(f[0].to_lowercase()).or_insert((f[1].to_lowercase(), fl != 0, list));
        }
    }
    pub fn patch(&self, bm: &str, frame: u32) -> Option<Patch> {
        let g = self.bms.get(bm)?;
        (frame < g.count).then(|| Patch { bm: bm.to_string(), frame, x: g.x, y: g.y, w: g.w, h: g.h })
    }
    /// Known composite -> (background, flipped, patches in draw order).
    pub fn composite(&self, md5: &str) -> Option<(String, bool, Vec<Patch>)> {
        let (bg, fl, list) = self.comp.get(md5)?;
        let v: Vec<Patch> = list.iter().filter_map(|(b, k)| self.patch(b, *k)).collect();
        (v.len() == list.len()).then(|| (bg.clone(), *fl, v))
    }
}

/// 640px frames of a `.bm` (RGB565, 0xF81F = transparent) decoded from its RGBA strip.
#[derive(Debug, Clone)]
pub struct Frames640 {
    pub geom: BmGeom,
    pub frames: Vec<Vec<u16>>,
}

#[inline]
pub fn to565(r: u8, g: u8, b: u8) -> u16 {
    ((r as u16 >> 3) << 11) | ((g as u16 >> 2) << 5) | (b as u16 >> 3)
}

impl Frames640 {
    /// Vertical RGBA8 strip `w x (h*count)`; alpha 0 = color key. RGB888 bit-replicated from RGB565 round-trips exactly.
    pub fn from_strip(geom: BmGeom, sw: u32, sh: u32, rgba: &[u8]) -> Result<Frames640, String> {
        if sw != geom.w || sh != geom.h * geom.count || rgba.len() != (sw * sh * 4) as usize {
            return Err(format!("strip {}x{} inconsistent with {}x{} x {}", sw, sh, geom.w, geom.h, geom.count));
        }
        let n = (geom.w * geom.h) as usize;
        let mut frames = Vec::with_capacity(geom.count as usize);
        for k in 0..geom.count as usize {
            let mut f = Vec::with_capacity(n);
            for i in 0..n {
                let p = &rgba[(k * n + i) * 4..(k * n + i) * 4 + 4];
                f.push(if p[3] == 0 { KEY } else { to565(p[0], p[1], p[2]) });
            }
            frames.push(f);
        }
        Ok(Frames640 { geom, frames })
    }
}

/// rows flipped of a 640x480 u16 image
pub fn flip_rows(d: &[u16]) -> Vec<u16> {
    let mut o = Vec::with_capacity(d.len());
    for r in (0..H).rev() {
        o.extend_from_slice(&d[r * W..(r + 1) * W]);
    }
    o
}

pub fn u16s(b: &[u8]) -> Vec<u16> {
    b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect()
}

fn frame_matches(view: &[u16], under: &[u16], g: &BmGeom, f: &[u16]) -> bool {
    let (x, y, w, h) = (g.x as usize, g.y as usize, g.w as usize, g.h as usize);
    for r in 0..h {
        let o = (y + r) * W + x;
        let fr = &f[r * w..(r + 1) * w];
        let vr = &view[o..o + w];
        let ur = &under[o..o + w];
        for c in 0..w {
            let e = if fr[c] == KEY { ur[c] } else { fr[c] };
            if vr[c] != e {
                return false;
            }
        }
    }
    true
}

fn paint(dst: &mut [u16], g: &BmGeom, f: &[u16]) {
    let (x, y, w, h) = (g.x as usize, g.y as usize, g.w as usize, g.h as usize);
    for r in 0..h {
        for c in 0..w {
            let v = f[r * w + c];
            if v != KEY {
                dst[(y + r) * W + x + c] = v;
            }
        }
    }
}

/// Explains `view` (640x480, towards the `.bm`) as `orig` (clean background) + candidate frames, EXACTLY.
/// `hint`: last frame seen per `.bm` (tested first with its neighbours). None = not explained.
pub fn explain(view: &[u16], orig: &[u16], cands: &[(&str, &Frames640)], hint: &BTreeMap<String, u32>) -> Option<Vec<Patch>> {
    if view.len() != W * H || orig.len() != W * H {
        return None;
    }
    let (mut x0, mut y0, mut x1, mut y1) = (W, H, 0usize, 0usize);
    for r in 0..H {
        let a = &view[r * W..(r + 1) * W];
        let b = &orig[r * W..(r + 1) * W];
        if a == b {
            continue;
        }
        y0 = y0.min(r);
        y1 = r + 1;
        if let Some(c) = (0..W).find(|&c| a[c] != b[c]) {
            x0 = x0.min(c);
        }
        if let Some(c) = (0..W).rev().find(|&c| a[c] != b[c]) {
            x1 = x1.max(c + 1);
        }
    }
    if y1 == 0 {
        return Some(Vec::new());
    }
    let mut expected = orig.to_vec();
    let mut patches = Vec::new();
    let mut done: Vec<&str> = Vec::new();
    for (name, f) in cands {
        if done.contains(name) {
            continue;
        }
        let g = &f.geom;
        let (gx0, gy0, gx1, gy1) = (g.x as usize, g.y as usize, (g.x + g.w) as usize, (g.y + g.h) as usize);
        if gx1 <= x0 || gx0 >= x1 || gy1 <= y0 || gy0 >= y1 {
            continue;
        }
        // Rectangle must contain at least one pixel differing from the current expected composite.
        let differs = (gy0..gy1).any(|r| view[r * W + gx0..r * W + gx1] != expected[r * W + gx0..r * W + gx1]);
        if !differs {
            continue;
        }
        let n = f.frames.len() as u32;
        let mut order: Vec<u32> = Vec::with_capacity(n as usize);
        if let Some(&k) = hint.get(*name) {
            for d in [0u32, 1, n.saturating_sub(1)] {
                let kk = (k + d) % n.max(1);
                if !order.contains(&kk) {
                    order.push(kk);
                }
            }
        }
        order.extend((0..n).filter(|k| !order.contains(k)).collect::<Vec<_>>());
        if let Some(&k) = order.iter().find(|&&k| frame_matches(view, &expected, g, &f.frames[k as usize])) {
            paint(&mut expected, g, &f.frames[k as usize]);
            patches.push(Patch { bm: name.to_string(), frame: k, x: g.x, y: g.y, w: g.w, h: g.h });
            done.push(name);
        }
    }
    (expected == view).then_some(patches)
}

/// Explains `view` starting from the last explained state `base` (e.g. a table composite
/// background + `base_patches`) plus one additional `.bm` frame on top. Returns the full patch stack
/// (updating an already-present `.bm` in place), or None if unexplained.
pub fn explain_on_base(view: &[u16], base: &[u16], base_patches: &[Patch], cands: &[(&str, &Frames640)], hint: &BTreeMap<String, u32>) -> Option<Vec<Patch>> {
    let extra = explain(view, base, cands, hint)?;
    let mut out: Vec<Patch> = base_patches.iter().filter(|p| !extra.iter().any(|e| e.bm == p.bm)).cloned().collect();
    out.extend(extra);
    Some(out)
}

/// Computes the ordered patch stack after placing `extra` on top of `base` (the engine draws some doors
/// OVER the previous frame rather than over the clean background, so transparent pixels reveal earlier frames).
/// Deduplicates identical top entries and prunes patches fully covered by higher layers.
pub fn stack(base: &[Patch], extra: &[Patch], cands: &[(&str, &Frames640)]) -> Vec<Patch> {
    let mut out: Vec<Patch> = base.to_vec();
    for e in extra {
        if out.last().map(|l| l.bm == e.bm && l.frame == e.frame).unwrap_or(false) {
            continue;
        }
        out.push(e.clone());
    }
    let pixels = |p: &Patch| -> Option<&Vec<u16>> { cands.iter().find(|(n, _)| *n == p.bm).and_then(|(_, f)| f.frames.get(p.frame as usize)) };
    let mut keep = vec![true; out.len()];
    let mut cover = vec![false; W * H];
    for i in (0..out.len()).rev() {
        let p = &out[i];
        let (x, y, w, h) = (p.x as usize, p.y as usize, p.w as usize, p.h as usize);
        if x + w > W || y + h > H || w == 0 || h == 0 {
            continue;
        }
        // Keep a patch only if at least one of its opaque pixels remains visible beneath higher patches.
        // (before: only if ALL the rectangle was covered, and the stack of a door that opens and closes grew
        // If frame pixel data is unavailable, conservatively keep the patch.
        match pixels(p).filter(|f| f.len() == w * h) {
            Some(f) => {
                let mut visible = false;
                for r in 0..h {
                    for c in 0..w {
                        if f[r * w + c] != KEY {
                            let k = (y + r) * W + x + c;
                            if !cover[k] {
                                visible = true;
                                cover[k] = true;
                            }
                        }
                    }
                }
                if !visible {
                    keep[i] = false;
                }
            }
            None => {
                if (0..h).all(|r| cover[(y + r) * W + x..(y + r) * W + x + w].iter().all(|&c| c)) {
                    keep[i] = false;
                }
            }
        }
    }
    out.into_iter().zip(keep).filter_map(|(p, k)| k.then_some(p)).collect()
}

/// Explains `view` as `base` (previous frame whose full stack is `base_patches`) plus `.bm` frames drawn on top.
/// Returns the updated ordered stack (see `stack`), or None if unexplained.
pub fn explain_stacked(view: &[u16], base: &[u16], base_patches: &[Patch], cands: &[(&str, &Frames640)], hint: &BTreeMap<String, u32>) -> Option<Vec<Patch>> {
    let extra = explain(view, base, cands, hint)?;
    Some(stack(base_patches, &extra, cands))
}

/// Computes 640px dirty rectangles (in `.bm` orientation) when transitioning from `old` to `new` patch stack.
/// Patch lists are ordered stacks (last on top): keeps the matching prefix and redraws everything after it
/// in both lists, avoiding stale pixels when z-order changes.
/// (bm, frame): a frame already present lower in the stack (door that closes: #11, #10, ...) is not
/// (set-based comparison missed reordered stacks and left HD textures frozen).
pub fn dirty(old: &[Patch], new: &[Patch]) -> Vec<(u32, u32, u32, u32)> {
    let mut out: Vec<(u32, u32, u32, u32)> = Vec::new();
    let mut add = |p: &Patch| {
        let r = (p.x, p.y, p.w, p.h);
        if !out.contains(&r) {
            out.push(r);
        }
    };
    let n = old.iter().zip(new.iter()).take_while(|(a, b)| a.bm == b.bm && a.frame == b.frame && (a.x, a.y, a.w, a.h) == (b.x, b.y, b.w, b.h)).count();
    for p in &old[n..] {
        add(p);
    }
    for p in &new[n..] {
        add(p);
    }
    out
}

/// Composites an HD region (`.bm` row order) from HD background + HD patch frames using frame alpha.
/// `bg`: texture RGBA (`bg_flipped` = vertically flipped relative to `.bm`), width `640 * s`.
/// `frames`: `(patch, w, h, rgba)` with `w = patch.w * s`, `h = patch.h * s`. Returns `(w, h, rgba)` for `r * s`.
pub fn compose_region(bg: &[u8], bg_w: u32, bg_h: u32, bg_flipped: bool, s: u32, r: (u32, u32, u32, u32), frames: &[(&Patch, u32, u32, &[u8])]) -> Option<(u32, u32, Vec<u8>)> {
    if bg_w != W as u32 * s || bg_h != H as u32 * s || bg.len() != (bg_w * bg_h * 4) as usize {
        return None;
    }
    let (rx, ry, rw, rh) = (r.0 * s, r.1 * s, r.2 * s, r.3 * s);
    if rx + rw > bg_w || ry + rh > bg_h {
        return None;
    }
    let mut out = vec![0u8; (rw * rh * 4) as usize];
    for yy in 0..rh {
        let sy = ry + yy;
        let src_row = if bg_flipped { bg_h - 1 - sy } else { sy };
        let so = ((src_row * bg_w + rx) * 4) as usize;
        let d = (yy * rw * 4) as usize;
        out[d..d + (rw * 4) as usize].copy_from_slice(&bg[so..so + (rw * 4) as usize]);
    }
    for (p, fw, fh, px) in frames {
        if *fw != p.w * s || *fh != p.h * s || px.len() != (fw * fh * 4) as usize {
            return None;
        }
        let (px0, py0) = (p.x * s, p.y * s);
        let ix0 = px0.max(rx);
        let iy0 = py0.max(ry);
        let ix1 = (px0 + fw).min(rx + rw);
        let iy1 = (py0 + fh).min(ry + rh);
        if ix0 >= ix1 || iy0 >= iy1 {
            continue;
        }
        for yy in iy0..iy1 {
            for xx in ix0..ix1 {
                let si = (((yy - py0) * fw + (xx - px0)) * 4) as usize;
                let di = (((yy - ry) * rw + (xx - rx)) * 4) as usize;
                let a = px[si + 3] as u32;
                if a == 255 {
                    out[di..di + 3].copy_from_slice(&px[si..si + 3]);
                } else if a > 0 {
                    for c in 0..3 {
                        out[di + c] = ((px[si + c] as u32 * a + out[di + c] as u32 * (255 - a) + 127) / 255) as u8;
                    }
                }
                out[di + 3] = 255;
            }
        }
    }
    Some((rw, rh, out))
}

/// rows flipped of an RGBA w x h
pub fn flip_rgba(px: &mut [u8], w: u32, h: u32) {
    let rb = (w * 4) as usize;
    for r in 0..(h as usize / 2) {
        let (a, b) = px.split_at_mut((h as usize - 1 - r) * rb);
        a[r * rb..r * rb + rb].swap_with_slice(&mut b[..rb]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bg() -> Vec<u16> {
        (0..W * H).map(|i| ((i * 7919) % 0xF000) as u16 | 1).collect()
    }
    fn set(x: u32, y: u32, w: u32, h: u32, n: u32, seed: u16) -> Frames640 {
        let frames = (0..n)
            .map(|k| (0..w * h).map(|i| if i % 5 == 0 { KEY } else { seed.wrapping_add((k * 31 + i) as u16) & 0xEFFF }).collect())
            .collect();
        Frames640 { geom: BmGeom { count: n, x, y, w, h }, frames }
    }
    fn comp(base: &[u16], f: &Frames640, k: usize) -> Vec<u16> {
        let mut c = base.to_vec();
        paint(&mut c, &f.geom, &f.frames[k]);
        c
    }

    #[test]
    fn tables_parse() {
        let mut t = AnimTables::default();
        t.parse_frames("bm\tframe\tx\ty\tw\th\nElev_Door\t0\t325\t155\t115\t161\nelev_door\t1\t325\t155\t115\t161\nfuori\t0\t600\t0\t100\t10\n");
        assert_eq!(t.bms.len(), 1);
        assert_eq!(t.bms["elev_door"], BmGeom { count: 2, x: 325, y: 155, w: 115, h: 161 });
        let m = "f16eb5c8dcdd8818e597019fea0f9e17";
        t.parse_composites(&format!("md5\tsfondo\tflip\tbm\tframe\trest\n{m}\tha_0_elvos\t0\telev_door\t1\t0\n{}\tx\t0\telev_door\t9\t0\n", "a".repeat(32)));
        assert_eq!(t.comp.len(), 1, "frame 9 out of range dropped");
        let (bg, fl, p) = t.composite(m).unwrap();
        assert_eq!(p.len(), 1);
        let p = &p[0];
        assert_eq!((bg.as_str(), fl, p.bm.as_str(), p.frame, p.x, p.w), ("ha_0_elvos", false, "elev_door", 1, 325, 115));
    }

    #[test]
    fn composites_multi_patch() {
        let mut t = AnimTables::default();
        t.parse_frames("bm\tframe\tx\ty\tw\th\nlr_man\t0\t350\t66\t33\t34\nlr_man\t1\t350\t66\t33\t34\nlr_women\t0\t69\t65\t48\t50\nlr_women\t1\t69\t65\t48\t50\n");
        let (a, b, c) = ("a".repeat(32), "b".repeat(32), "c".repeat(32));
        t.parse_composites(&format!("md5\tsfondo\tflip\tbm\tframe\trest\n{a}\tlr_0_rstbg\t0\tlr_man:0+lr_women:1\t0\t-\n{b}\tlr_0_rstbg\t0\tlr_man:0+lr_women:7\t0\t-\n{c}\tlr_0_rstbg\t0\tlr_man:0+:x\t0\t-\n"));
        assert_eq!(t.comp.len(), 1, "out-of-range frame or malformed entry dropped");
        let (bg, fl, p) = t.composite(&a).unwrap();
        assert_eq!((bg.as_str(), fl), ("lr_0_rstbg", false));
        assert_eq!(p.iter().map(|q| (q.bm.as_str(), q.frame, q.x)).collect::<Vec<_>>(), vec![("lr_man", 0, 350), ("lr_women", 1, 69)]);
        assert!(t.composite(&b).is_none());
    }

    #[test]
    fn strip_roundtrip_565_and_key() {
        let g = BmGeom { count: 2, x: 0, y: 0, w: 2, h: 1 };
        let vals = [0x1234u16, KEY, 0xFFFF, 0x0841];
        let mut rgba = Vec::new();
        for v in vals {
            let r = ((v >> 11) & 31) as u8;
            let gg = ((v >> 5) & 63) as u8;
            let b = (v & 31) as u8;
            rgba.extend_from_slice(&[(r << 3) | (r >> 2), (gg << 2) | (gg >> 4), (b << 3) | (b >> 2), if v == KEY { 0 } else { 255 }]);
        }
        let f = Frames640::from_strip(g, 2, 2, &rgba).unwrap();
        assert_eq!(f.frames, vec![vec![0x1234, KEY], vec![0xFFFF, 0x0841]]);
        assert!(Frames640::from_strip(g, 2, 3, &rgba).is_err());
    }

    #[test]
    fn explain_single_and_two_and_reject() {
        let base = bg();
        let door = set(325, 155, 115, 161, 38, 100);
        let side = set(169, 112, 36, 266, 12, 9000);
        let hint = BTreeMap::new();
        // Identical to clean background
        assert_eq!(explain(&base, &base, &[("elev_door", &door)], &hint), Some(vec![]));
        // a frame (with transparent key pixels)
        let v = comp(&base, &door, 17);
        let p = explain(&v, &base, &[("garelev_door_close", &side), ("elev_door", &door)], &hint).unwrap();
        assert_eq!(p.len(), 1);
        assert_eq!((p[0].bm.as_str(), p[0].frame), ("elev_door", 17));
        // Two objects together
        let v2 = comp(&comp(&base, &door, 3), &side, 11);
        let p2 = explain(&v2, &base, &[("elev_door", &door), ("garelev_door_close", &side)], &hint).unwrap();
        assert_eq!(p2.len(), 2);
        // Extra pixel outside candidate rectangles: unexplained -> None (fallback)
        let mut v3 = v.clone();
        v3[5] ^= 0x0101;
        assert_eq!(explain(&v3, &base, &[("elev_door", &door)], &hint), None);
        // Missing candidate
        assert_eq!(explain(&v, &base, &[("garelev_door_close", &side)], &hint), None);
        // Hint produces identical result
        let mut h = BTreeMap::new();
        h.insert("elev_door".to_string(), 16u32);
        assert_eq!(explain(&v, &base, &[("elev_door", &door)], &h).unwrap()[0].frame, 17);
    }

    #[test]
    fn stacked_door_over_last_state() {
        // Opening door: each frame has a wider transparent cutout drawn over the previous frame.
        let base = bg();
        let g = BmGeom { count: 3, x: 95, y: 160, w: 20, h: 20 };
        let mut frames = Vec::new();
        for k in 0..3usize {
            frames.push((0..400).map(|i| if k > 0 && (i % 20) < 5 * k && (i / 20) < 5 * k { KEY } else { 0x1000 + (k as u16) * 0x100 + i as u16 }).collect::<Vec<u16>>());
        }
        let door = Frames640 { geom: g, frames };
        let hint = BTreeMap::new();
        let s0 = comp(&base, &door, 0); // closed opaque door
        let s1 = comp(&s0, &door, 1); // frame 1 top the state 0
        let s2 = comp(&s1, &door, 2); // frame 2 top the state 1
        // over the clean background it is not explained (under the hole there is the previous door, not the background)
        assert_eq!(explain(&s2, &base, &[("ga_ele_dr", &door)], &hint), None);
        let p0 = explain(&s0, &base, &[("ga_ele_dr", &door)], &hint).unwrap();
        let p1 = explain_stacked(&s1, &s0, &p0, &[("ga_ele_dr", &door)], &hint).unwrap();
        let p2 = explain_stacked(&s2, &s1, &p1, &[("ga_ele_dr", &door)], &hint).unwrap();
        assert_eq!(p2.iter().map(|p| p.frame).collect::<Vec<_>>(), vec![0, 1, 2]);
        // the stack redrawn over the clean background redoes the screen exactly
        let mut c = base.clone();
        for p in &p2 {
            paint(&mut c, &door.geom, &door.frames[p.frame as usize]);
        }
        assert_eq!(c, s2);
        // an opaque patch on top covers everything: those below are removed
        let p3 = stack(&p2, &p0, &[("ga_ele_dr", &door)]);
        assert_eq!(p3.iter().map(|p| p.frame).collect::<Vec<_>>(), vec![0]);
    }

    #[test]
    fn door_open_close_sequence_redraws_and_stays_short() {
        // door with 13 frames (transparent holes always wider), open 1 -> 12 and closed again 11 -> 2 as in the tester log
        let base = bg();
        let g = BmGeom { count: 13, x: 95, y: 160, w: 20, h: 20 };
        let frames: Vec<Vec<u16>> = (0..13usize).map(|k| (0..400).map(|i| if k > 0 && (i % 20) < k + 2 && (i / 20) < 2 * k + 1 { KEY } else { 0x2000 + (k as u16) * 0x100 + (i % 251) as u16 }).collect()).collect();
        let door = Frames640 { geom: g, frames };
        let cands = [("ga_ele_dr", &door)];
        let seq: Vec<u32> = (0..=12).chain((2..=11).rev()).collect();
        let mut truth = base.clone();
        let mut stk: Vec<Patch> = Vec::new();
        let mut max_len = 0;
        let mut skipped = 0;
        for &k in &seq {
            truth = comp(&truth, &door, k as usize);
            let prev = stk.clone();
            let extra = vec![Patch { bm: "ga_ele_dr".into(), frame: k, x: 95, y: 160, w: 20, h: 20 }];
            stk = stack(&stk, &extra, &cands);
            max_len = max_len.max(stk.len());
            if dirty(&prev, &stk).is_empty() {
                skipped += 1;
            }
            // Replaying the stack onto clean background reproduces the exact engine frame.
            let mut c = base.clone();
            for p in &stk {
                paint(&mut c, &door.geom, &door.frames[p.frame as usize]);
            }
            assert_eq!(c, truth, "frame {}", k);
        }
        assert_eq!(skipped, 0, "no redraw skipped");
        assert!(max_len <= 13, "pila lunga {}", max_len);
        // Two consecutive cycles: stack does not grow.
        for &k in seq.iter().chain(seq.iter()) {
            let extra = vec![Patch { bm: "ga_ele_dr".into(), frame: k, x: 95, y: 160, w: 20, h: 20 }];
            stk = stack(&stk, &extra, &cands);
            assert!(stk.len() <= 13);
        }
    }

    #[test]
    fn dirty_is_ordered() {
        let p = |k: u32| Patch { bm: "d".into(), frame: k, x: 0, y: 0, w: 10, h: 10 };
        // [1,2,11] -> [1,2,11,2]: frame 2 moved to top, must redraw.
        assert_eq!(dirty(&[p(1), p(2), p(11)], &[p(1), p(2), p(11), p(2)]).len(), 1);
        // same list: nothing
        assert!(dirty(&[p(1), p(2)], &[p(1), p(2)]).is_empty());
        // Same set, different order: must redraw.
        assert_eq!(dirty(&[p(1), p(2)], &[p(2), p(1)]).len(), 1);
    }

    #[test]
    fn dirty_rects() {
        let p = |bm: &str, k: u32, x: u32| Patch { bm: bm.into(), frame: k, x, y: 0, w: 10, h: 10 };
        assert!(dirty(&[p("a", 1, 0)], &[p("a", 1, 0)]).is_empty());
        assert_eq!(dirty(&[p("a", 1, 0)], &[p("a", 2, 0)]), vec![(0, 0, 10, 10)]);
        assert_eq!(dirty(&[p("a", 1, 0)], &[]), vec![(0, 0, 10, 10)]);
        assert_eq!(dirty(&[], &[p("a", 1, 0), p("b", 0, 20)]).len(), 2);
    }

    #[test]
    fn compose_region_alpha_and_flip() {
        let s = 1;
        // background 640x480 RGBA: R = line % 256 (in the toward .bm)
        let mut bgpx = vec![0u8; W * H * 4];
        for r in 0..H {
            for c in 0..W {
                let i = (r * W + c) * 4;
                bgpx[i] = (r % 256) as u8;
                bgpx[i + 3] = 255;
            }
        }
        let p = Patch { bm: "d".into(), frame: 0, x: 10, y: 20, w: 2, h: 2 };
        let fr = vec![200, 0, 0, 255, 200, 0, 0, 0, 200, 0, 0, 128, 200, 0, 0, 255];
        let (w, h, out) = compose_region(&bgpx, 640, 480, false, s, (10, 20, 2, 2), &[(&p, 2, 2, &fr)]).unwrap();
        assert_eq!((w, h), (2, 2));
        assert_eq!(out[0], 200); // opaque
        assert_eq!(out[4], 20); // alfa 0: background (line 20)
        assert_eq!(out[8], ((200 * 128 + 21 * 127 + 127) / 255) as u8); // 50% alpha
        // Flipped background texture yields identical output in `.bm` orientation.
        let mut fl = vec![0u8; W * H * 4];
        for r in 0..H {
            fl[r * W * 4..(r + 1) * W * 4].copy_from_slice(&bgpx[(H - 1 - r) * W * 4..(H - r) * W * 4]);
        }
        let (_, _, out2) = compose_region(&fl, 640, 480, true, s, (10, 20, 2, 2), &[(&p, 2, 2, &fr)]).unwrap();
        assert_eq!(out, out2);
        // Invalid dimensions
        assert!(compose_region(&bgpx, 640, 480, false, s, (10, 20, 2, 2), &[(&p, 3, 2, &fr)]).is_none());
        let mut v = vec![1u8, 0, 0, 0, 2, 0, 0, 0, 3, 0, 0, 0];
        flip_rgba(&mut v, 1, 3);
        assert_eq!((v[0], v[4], v[8]), (3, 2, 1));
    }
}
