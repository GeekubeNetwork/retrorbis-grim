// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
//! offline test of the soft edge on the real HD frames of the pipeline (private, in tmp/r5d/sprite, never in git).
//! Emulates 2.25x screen scaling (640 -> 1440 in a 1920x1080 window) comparing the hard HD color-key path
//! soft edge (crate::sprite::softkey_*: mask on the 640 grid, gaussian 5x5, smoothstep with band from fwidth) and measurement
//! against soft-key edge smoothing (roughness = mean |second difference| of the top edge profile in screen px).
use retrorbis_grim_loader::png;
use retrorbis_grim_loader::sprite::{softkey_cov, softkey_hd_texel, softkey_m, SCALE};
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

struct Em {
    sw: usize,
    sh: usize,
    old: Vec<f32>,
    new: Vec<f32>,
    cols: Vec<usize>,
}

fn emulate(rgba: &[u8], w: usize, h: usize, s: f32) -> Em {
    let op = |x: i64, y: i64| -> f32 {
        let (x, y) = (x.clamp(0, w as i64 - 1) as usize, y.clamp(0, h as i64 - 1) as usize);
        if rgba[(y * w + x) * 4 + 3] >= 128 { 1.0 } else { 0.0 }
    };
    let (w6, h6) = (w / SCALE as usize, h / SCALE as usize);
    let (sw, sh) = ((w6 as f32 * s).round() as usize, (h6 as f32 * s).round() as usize);
    let m640 = |gx: i32, gy: i32| -> f32 {
        let (gx, gy) = (gx.clamp(0, w6 as i32 - 1), gy.clamp(0, h6 as i32 - 1));
        op(softkey_hd_texel(gx, SCALE) as i64, softkey_hd_texel(gy, SCALE) as i64)
    };
    let mut old = vec![0f32; sw * sh];
    let mut mm = vec![0f32; sw * sh];
    for y in 0..sh {
        for x in 0..sw {
            let (u, v) = ((x as f32 + 0.5) / sw as f32, (y as f32 + 0.5) / sh as f32);
            let (hx, hy) = (u * w as f32 - 0.5, v * h as f32 - 0.5);
            let (ix, iy) = (hx.floor(), hy.floor());
            let (fx, fy) = (hx - ix, hy - iy);
            let (ix, iy) = (ix as i64, iy as i64);
            old[y * sw + x] = (op(ix, iy) * (1.0 - fx) + op(ix + 1, iy) * fx) * (1.0 - fy) + (op(ix, iy + 1) * (1.0 - fx) + op(ix + 1, iy + 1) * fx) * fy;
            mm[y * sw + x] = softkey_m(m640, u * w6 as f32 - 0.5, v * h6 as f32 - 0.5);
        }
    }
    let mut new = vec![0f32; sw * sh];
    for y in 0..sh {
        for x in 0..sw {
            let m = mm[y * sw + x];
            let dx = (mm[y * sw + (x + 1).min(sw - 1)] - m).abs();
            let dy = (mm[(y + 1).min(sh - 1) * sw + x] - m).abs();
            new[y * sw + x] = softkey_cov(m, dx + dy);
        }
    }
    let cols = (0..sw).filter(|&x| (0..h).any(|y| op((((x as f32 + 0.5) / sw as f32) * w as f32) as i64, y as i64) > 0.5)).collect();
    Em { sw, sh, old, new, cols }
}

fn roughness(al: &[f32], e: &Em) -> f32 {
    let p: Vec<f32> = e.cols.iter().map(|&x| (0..e.sh / 2).map(|y| 1.0 - al[y * e.sw + x]).sum()).collect();
    let d2: Vec<f32> = p.windows(3).map(|q| (q[2] - 2.0 * q[1] + q[0]).abs()).collect();
    d2.iter().sum::<f32>() / d2.len() as f32
}

#[test]
fn softkey_real_tube_top_edge_smoother() {
    let mut done = 0;
    for k in [0u32, 12, 24] {
        let p = root().join(format!("tmp/r5d/sprite/spritehd_mo_tube_wo_canister_{k:03}.png"));
        let Ok(b) = std::fs::read(&p) else {
            eprintln!("SKIP: {} assente", p.display());
            continue;
        };
        let im = png::decode(&b).unwrap();
        let e = emulate(&im.rgba, im.width as usize, im.height as usize, 2.25);
        let (ro, rn) = (roughness(&e.old, &e), roughness(&e.new, &e));
        let n = e.sw * e.sh;
        let changed = (0..n).filter(|&i| (e.old[i] > 0.5) != (e.new[i] > 0.5)).count();
        let inner = (0..n).filter(|&i| e.old[i] > 0.999).count();
        let inner_kept = (0..n).filter(|&i| e.old[i] > 0.999 && e.new[i] > 0.999).count();
        eprintln!(
            "softkey_real: frame {k}: top-edge roughness {ro:.3} -> {rn:.3} (-{:.0}%), side-changed pixels {changed}/{n} ({:.2}%), solid interior kept {:.2}%",
            100.0 * (1.0 - rn / ro),
            100.0 * changed as f32 / n as f32,
            100.0 * inner_kept as f32 / inner as f32
        );
        assert!(rn < 0.5 * ro, "edge roughness reduced by at least half ({ro} -> {rn})");
        assert!((changed as f32) < 0.01 * n as f32, "tube shape unchanged (only the steps)");
        assert!(inner_kept as f32 > 0.99 * inner as f32, "solid interior preserved");
        done += 1;
    }
    if done == 0 {
        eprintln!("SKIP: private reference frames absent");
    }
}
