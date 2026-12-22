// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
//! Offline test of the sprite hook pipeline on real local files (private in ref-internal/ and tmp/, never in git).
//! Same logic as the DLL (`crate::sprite`): 4-byte-aligned engine rows -> tight rows -> MD5 -> frame
//! -> 4x HD frame with color key. Skips gracefully if local reference files are absent.
use retrorbis_grim_loader::anim::{AnimTables, Frames640, KEY};
use retrorbis_grim_loader::sprite::{bake_rgb, flip_rows, hd_dims_ok, hd_name, row_stride, src_len, tight_rows, Hit, SpriteTable, KEY_RGB};
use retrorbis_grim_loader::{md5_of, png};
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}
fn bytes(v: &[u16]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}
/// Builds an engine-style buffer: w*2 byte rows padded to `align` stride.
fn padded(tight: &[u8], row: usize, h: usize, stride: usize) -> Vec<u8> {
    let mut b = vec![0xEEu8; stride * (h - 1) + row];
    for r in 0..h {
        b[r * stride..r * stride + row].copy_from_slice(&tight[r * row..(r + 1) * row]);
    }
    b
}

#[test]
fn sprite_real_tube_md5_table_and_hd_frames() {
    let bm = "mo_tube_wo_canister";
    let (Ok(text), Ok(strip), Ok(ft)) = (
        std::fs::read_to_string(root().join("tmp/r5d/tab/retrorbis_grim-sprite.tsv")),
        std::fs::read(root().join(format!("ref-internal/prove/step13/anim640/anim640_{bm}.png"))),
        std::fs::read_to_string(root().join("reports/step13/anim_frames.tsv")),
    ) else {
        eprintln!("SKIP: file privati assenti");
        return;
    };
    let mut at = AnimTables::default();
    at.parse_frames(&ft);
    let g = at.bms[bm];
    let im = png::decode(&strip).unwrap();
    let f = Frames640::from_strip(g, im.width, im.height, &im.rgba).unwrap();
    let t = SpriteTable::parse(&text);
    assert_eq!((t.len(), t.sets.len(), t.bad), (50, 1, 0));
    let s = &t.sets[0];
    assert_eq!((s.bm.as_str(), s.w, s.h, s.count), (bm, 497, 132, 25));
    assert!(t.has_size(497, 132));
    let (w, h) = (497usize, 132usize);
    let row = w * 2;
    for k in 0..25usize {
        let raw = bytes(&f.frames[k]);
        for (align, flip) in [(4, false), (1, false), (4, true), (8, true)] {
            let data = if flip { flip_rows(&raw, row, h) } else { raw.clone() };
            let stride = row_stride(497, 2, 0, align);
            let buf = padded(&data, row, h, stride);
            assert_eq!(buf.len(), src_len(497, 132, 2, stride));
            let tight = tight_rows(&buf, 497, 132, 2, stride).unwrap();
            assert_eq!(tight, data);
            assert_eq!(t.lookup(&md5_of(&tight)), Some(Hit { set: 0, frame: k as u32, flip }), "frame {k} align {align} flip {flip}");
        }
        // a single different pixel = unknown = no change
        let mut bad = raw.clone();
        bad[row * 60 + 200] ^= 1;
        assert_eq!(t.lookup(&md5_of(&bad)), None);
    }
    // any 640x480 image (background) is never a sprite
    assert!(!t.has_size(640, 480));
    // HD frames: 4x scale, native shader branch, per-texel key consistent with 640px key.
    let mut agree_min = 1.0f64;
    for k in [0u32, 7, 12, 24] {
        let p = root().join("tmp/r5d/sprite").join(hd_name(bm, k));
        let hd = png::decode(&std::fs::read(&p).unwrap()).unwrap();
        assert!(hd_dims_ok(s, hd.width, hd.height), "{}: {}x{}", p.display(), hd.width, hd.height);
        let (rgb, keys, moved) = bake_rgb(&hd.rgba, hd.width, hd.height).unwrap();
        assert_eq!(rgb.len(), 1988 * 528 * 3);
        let (mut same, mut tot) = (0u64, 0u64);
        for y in 0..528usize {
            for x in 0..1988usize {
                let k640 = f.frames[k as usize][(y / 4) * w + x / 4] == KEY;
                let khd = rgb[(y * 1988 + x) * 3..(y * 1988 + x) * 3 + 3] == KEY_RGB;
                same += (k640 == khd) as u64;
                tot += 1;
            }
        }
        let agree = same as f64 / tot as f64;
        agree_min = agree_min.min(agree);
        eprintln!("sprite_real: #{k} HD key pixels {keys}, shifted colors {moved}, HD/640 key agreement {:.4}", agree);
        assert!(agree > 0.97, "#{k}: HD and 640 keys diverge too much ({agree})");
        assert!(moved < 1000, "#{k}: too many opaque colors near key ({moved})");
    }
    eprintln!("sprite_real: 25 frames x 4 orientations/alignments recognized; min key agreement {:.4}", agree_min);
}
