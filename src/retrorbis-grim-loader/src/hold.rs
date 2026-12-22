// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
//! HD background hold: keeps the HD background when the engine changes only a sub-region of 640x480
//! with pixels unknown to any table (e.g. garage during the limo sequence: 47 unrecognized MD5s on tex 15).
//! Instead of falling back to 640x480 for the whole screen, keeps HD and patches only pixels that changed
//! recognised 640 pixels are shown with the real 640 colour (enlarged). No heuristic on the content: it shows
//! since the previous frame, preserving crisp HD everywhere else. Pure host-testable logic.

pub const W: usize = 640;
pub const H: usize = 480;
/// Above this changed fraction of 640x480, do not hold HD (fall back to 640px).
pub const MAX_AREA_NUM: usize = 1;
pub const MAX_AREA_DEN: usize = 2;

/// Rectangle (x, y, w, h) of the pixels that differ between `view` and `base` (same toward rows). None if identical.
pub fn diff_bbox(view: &[u16], base: &[u16]) -> Option<(u32, u32, u32, u32)> {
    if view.len() != W * H || base.len() != W * H {
        return None;
    }
    let (mut x0, mut y0, mut x1, mut y1) = (W, H, 0usize, 0usize);
    for r in 0..H {
        let a = &view[r * W..(r + 1) * W];
        let b = &base[r * W..(r + 1) * W];
        if a == b {
            continue;
        }
        let first = a.iter().zip(b).position(|(p, q)| p != q).unwrap_or(0);
        let last = W - a.iter().rev().zip(b.iter().rev()).position(|(p, q)| p != q).unwrap_or(0);
        x0 = x0.min(first);
        x1 = x1.max(last);
        y0 = y0.min(r);
        y1 = r + 1;
    }
    (y1 > 0).then(|| (x0 as u32, y0 as u32, (x1 - x0) as u32, (y1 - y0) as u32))
}

pub fn union(a: Option<(u32, u32, u32, u32)>, b: Option<(u32, u32, u32, u32)>) -> Option<(u32, u32, u32, u32)> {
    match (a, b) {
        (None, x) | (x, None) => x,
        (Some(a), Some(b)) => {
            let x0 = a.0.min(b.0);
            let y0 = a.1.min(b.1);
            let x1 = (a.0 + a.2).max(b.0 + b.2);
            let y1 = (a.1 + a.3).max(b.1 + b.3);
            Some((x0, y0, x1 - x0, y1 - y0))
        }
    }
}

/// Counts how many 640px pixels actually changed (not the bounding box area).
pub fn diff_count(view: &[u16], base: &[u16]) -> usize {
    if view.len() != W * H || base.len() != W * H {
        return W * H;
    }
    view.iter().zip(base).filter(|(a, b)| a != b).count()
}

/// Sparse changes (two distant animated zones = large bbox, few changed pixels) still hold HD
/// as long as changed pixels stay below 40% of 640x480.
pub const SPARSE_MAX_NUM: usize = 2;
pub const SPARSE_MAX_DEN: usize = 5;
pub fn sparse_enough(view: &[u16], base: &[u16]) -> bool {
    diff_count(view, base) * SPARSE_MAX_DEN <= W * H * SPARSE_MAX_NUM
}

/// Anti-flicker 640<->HD hysteresis: after a forced fallback to 640, texture stays 640 for STICKY_FRAMES.
pub const STICKY_FRAMES: u32 = 90;
/// Tile side length (in 640px units) for fast tiled HD hold updates.
pub const TILE: u32 = 32;
pub fn sticky_active(until: Option<u32>, frame: u32) -> bool {
    match until {
        Some(u) => (u.wrapping_sub(frame) as i32) > 0,
        None => false,
    }
}

pub fn small_enough(r: (u32, u32, u32, u32)) -> bool {
    (r.2 as usize * r.3 as usize) * MAX_AREA_DEN <= W * H * MAX_AREA_NUM
}

/// Returns horizontal strips of t x t tiles (in 640px coords) inside `r` where `view` changed
/// relative to the previously held frame (`prev`). Only these strips need HD recomposition and upload.
pub fn dirty_tiles(view: &[u16], prev: &[u16], r: (u32, u32, u32, u32), t: u32) -> Vec<(u32, u32, u32, u32)> {
    if view.len() != W * H || prev.len() != W * H || t == 0 || r.0 + r.2 > W as u32 || r.1 + r.3 > H as u32 {
        return vec![r];
    }
    let (x0, y0, x1, y1) = (r.0, r.1, r.0 + r.2, r.1 + r.3);
    let mut out = Vec::new();
    let mut ty = y0 - y0 % t;
    while ty < y1 {
        let ys = ty.max(y0);
        let ye = (ty + t).min(y1);
        let mut run: Option<(u32, u32)> = None;
        let mut tx = x0 - x0 % t;
        while tx < x1 {
            let xs = tx.max(x0);
            let xe = (tx + t).min(x1);
            let dirty = (ys..ye).any(|y| {
                let a = y as usize * W + xs as usize;
                let b = y as usize * W + xe as usize;
                view[a..b] != prev[a..b]
            });
            if dirty {
                run = Some(match run { Some((s, _)) => (s, xe), None => (xs, xe) });
            } else if let Some((s, e)) = run.take() {
                out.push((s, ys, e - s, ye - ys));
            }
            tx += t;
        }
        if let Some((s, e)) = run {
            out.push((s, ys, e - s, ye - ys));
        }
        ty += t;
    }
    out
}

/// RGB888 from RGB565 (replica of the bit, as the driver)
pub fn rgb(v: u16) -> [u8; 3] {
    let (r, g, b) = ((v >> 11) & 31, (v >> 5) & 63, v & 31);
    [((r << 3) | (r >> 2)) as u8, ((g << 2) | (g >> 4)) as u8, ((b << 3) | (b >> 2)) as u8]
}

/// Paints engine 640px pixels where `view` differs from `base` into RGBA buffer `buf` (region `r` scaled by `s`).
/// Returns the number of 640px pixels painted.
pub fn paint_changed(buf: &mut [u8], r: (u32, u32, u32, u32), s: u32, view: &[u16], base: &[u16]) -> usize {
    let rw = (r.2 * s) as usize;
    if buf.len() != rw * (r.3 * s) as usize * 4 || view.len() != W * H || base.len() != W * H {
        return 0;
    }
    let mut n = 0;
    for yy in 0..r.3 as usize {
        let y = r.1 as usize + yy;
        for xx in 0..r.2 as usize {
            let x = r.0 as usize + xx;
            let v = view[y * W + x];
            if v == base[y * W + x] {
                continue;
            }
            n += 1;
            let c = rgb(v);
            for dy in 0..s as usize {
                let row = (yy * s as usize + dy) * rw;
                for dx in 0..s as usize {
                    let o = (row + xx * s as usize + dx) * 4;
                    buf[o..o + 3].copy_from_slice(&c);
                    buf[o + 3] = 255;
                }
            }
        }
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bbox_union_paint() {
        let base = vec![7u16; W * H];
        let mut v = base.clone();
        assert_eq!(diff_bbox(&v, &base), None);
        v[10 * W + 20] = 0xFFFF;
        v[12 * W + 25] = 0x0000;
        let r = diff_bbox(&v, &base).unwrap();
        assert_eq!(r, (20, 10, 6, 3));
        assert!(small_enough(r));
        assert!(!small_enough((0, 0, 640, 300)));
        assert_eq!(union(Some((0, 0, 2, 2)), Some((5, 5, 1, 1))), Some((0, 0, 6, 6)));
        assert_eq!(union(None, Some((1, 1, 1, 1))), Some((1, 1, 1, 1)));
        let s = 4;
        let mut buf = vec![1u8; (r.2 * s * r.3 * s * 4) as usize];
        assert_eq!(paint_changed(&mut buf, r, s, &v, &base), 2);
        // (20,10) -> first 4x4 block white; (21,10) unchanged
        assert_eq!(&buf[0..4], &[255, 255, 255, 255]);
        assert_eq!(&buf[(4 * 4)..(4 * 4 + 4)], &[1, 1, 1, 1]);
        // (25,12) -> black, row 8, col 20
        let o = ((8 * r.2 * s + 20) * 4) as usize;
        assert_eq!(&buf[o..o + 4], &[0, 0, 0, 255]);
        assert_eq!(rgb(0xF0F0), [247, 28, 132]);
    }

    #[test]
    fn dirty_tiles_are_tracked() {
        let prev = vec![0u16; W * H];
        let mut v = prev.clone();
        assert!(dirty_tiles(&v, &prev, (0, 0, 640, 480), 32).is_empty(), "nothing changed = no upload");
        v[5 * W + 5] = 1;
        v[5 * W + 40] = 1;
        v[470 * W + 630] = 1;
        let d = dirty_tiles(&v, &prev, (0, 0, 640, 480), 32);
        assert_eq!(d, vec![(0, 0, 64, 32), (608, 448, 32, 32)]);
        let area: u32 = d.iter().map(|r| r.2 * r.3).sum();
        assert!(area * 50 < 640 * 480, "two distant zones: 3 tiles instead of full 640x480");
        assert_eq!(dirty_tiles(&v, &prev, (3, 3, 10, 10), 32), vec![(3, 3, 10, 10)]);
        assert_eq!(dirty_tiles(&v[..10], &prev, (0, 0, 640, 480), 32), vec![(0, 0, 640, 480)]);
    }

    #[test]
    fn sparse_and_sticky() {
        let base = vec![0u16; W * H];
        let mut view = base.clone();
        for y in 0..40 { for x in 0..40 { view[y * W + x] = 1; view[(H - 1 - y) * W + (W - 1 - x)] = 1; } }
        let bb = diff_bbox(&view, &base).unwrap();
        assert!(!small_enough(bb), "huge bounding box");
        assert!(sparse_enough(&view, &base), "few changed pixels: keep HD");
        assert_eq!(diff_count(&view, &base), 3200);
        let full: Vec<u16> = vec![7u16; W * H];
        assert!(!sparse_enough(&full, &base));
        assert!(sticky_active(Some(100), 50) && !sticky_active(Some(100), 100) && !sticky_active(None, 5));
        assert!(sticky_active(Some(10), u32::MAX - 5), "wrapping");
    }
}
