// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
//! tests of the HD animation logic on the real files (private, in ref-internal/, never in git).
//! Skips gracefully if private reference files are absent. Uses the same logic as the DLL (`crate::anim`).
use retrorbis_grim_loader::anim::{compose_region, explain, explain_on_base, flip_rgba, AnimTables, Frames640, Patch, KEY, SCALE};
use retrorbis_grim_loader::{md5_of, png};
use std::collections::BTreeMap;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}
fn bytes(v: &[u16]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}
fn paint(base: &[u16], f: &Frames640, k: usize) -> Vec<u16> {
    let g = f.geom;
    let mut c = base.to_vec();
    for r in 0..g.h as usize {
        for x in 0..g.w as usize {
            let v = f.frames[k][r * g.w as usize + x];
            if v != KEY {
                c[(g.y as usize + r) * 640 + g.x as usize + x] = v;
            }
        }
    }
    c
}
fn strip(t: &AnimTables, bm: &str) -> Frames640 {
    let p = root().join(format!("ref-internal/prove/step13/anim640/anim640_{bm}.png"));
    let im = png::decode(&std::fs::read(p).unwrap()).unwrap();
    Frames640::from_strip(t.bms[bm], im.width, im.height, &im.rgba).unwrap()
}

#[test]
fn anim_real_ha_0_elvos_doors() {
    let ext = root().join("ref-internal/prove/extracted/DATA001.LAB/bm");
    let Ok(bgb) = std::fs::read(ext.join("ha_0_elvos.bm")) else {
        eprintln!("SKIP: estratti privati assenti");
        return;
    };
    let Ok(ft) = std::fs::read_to_string(root().join("reports/step13/anim_frames.tsv")) else {
        eprintln!("SKIP: step13 tables absent");
        return;
    };
    let mut t = AnimTables::default();
    t.parse_frames(&ft);
    t.parse_composites(&std::fs::read_to_string(root().join("reports/step13/anim_composites.tsv")).unwrap());
    assert_eq!(t.bms.len(), 140, "multi-image .bm entries in table");
    let bg = retrorbis_grim_formats::bm::parse(&bgb).unwrap().images.remove(0).pixels;
    let door = strip(&t, "elev_door");
    let side = strip(&t, "garelev_door_close");
    let dom = strip(&t, "domino_door_open");
    // The 640px RGBA strip reproduces the exact RGB565 pixels of the original .bm (including color key).
    let orig = retrorbis_grim_formats::bm::parse(&std::fs::read(ext.join("elev_door.bm")).unwrap()).unwrap();
    for (k, im) in orig.images.iter().enumerate() {
        assert_eq!(im.pixels, door.frames[k], "frame {k}");
    }
    // Real composites captured from playtest logs
    for (m, k) in [("f16eb5c8dcdd8818e597019fea0f9e17", 0u32), ("a8da1a00b2e8c453c738d312ad8b1bb2", 1)] {
        let (b, fl, p) = t.composite(m).expect(m);
        assert_eq!(p.len(), 1);
        let p = &p[0];
        assert_eq!((b.as_str(), fl, p.bm.as_str(), p.frame), ("ha_0_elvos", false, "elev_door", k));
        assert_eq!(md5_of(&bytes(&paint(&bg, &door, k as usize))), m);
    }
    let cands: Vec<(&str, &Frames640)> = vec![("domino_door_open", &dom), ("garelev_door_close", &side), ("elev_door", &door)];
    let mut hint = BTreeMap::new();
    let t0 = std::time::Instant::now();
    let mut nonempty = 0;
    for k in 0..door.frames.len() {
        let v = paint(&bg, &door, k);
        let p = explain(&v, &bg, &cands, &hint).expect("frame explained");
        if v != bg {
            nonempty += 1;
            assert_eq!(p.len(), 1);
            // Pixel-identical: chosen .bm reproduces the engine frame exactly.
            let f = match p[0].bm.as_str() { "elev_door" => &door, "garelev_door_close" => &side, _ => &dom };
            assert_eq!(paint(&bg, f, p[0].frame as usize), v);
            hint.insert(p[0].bm.clone(), p[0].frame);
        }
    }
    eprintln!("elev_door: {} frames explained, {:.2} ms each (test build)", nonempty, t0.elapsed().as_secs_f64() * 1000.0 / door.frames.len() as f64);
    assert!(nonempty >= 30);
    // Two doors together
    let v2 = paint(&paint(&bg, &door, 20), &side, 5);
    assert_eq!(explain(&v2, &bg, &cands, &hint).unwrap().len(), 2);
    // HD: background 2560x1920 + frame ESRGAN, only in the rectangle
    let Ok(bgp) = std::fs::read(root().join("ref-internal/pack-step10h/Mods/step10-hd-4x3/assets/hd/ha_0_elvos.png")) else {
        eprintln!("SKIP: PNG HD assente");
        return;
    };
    let bghd = png::decode(&bgp).unwrap();
    let k = 19usize;
    let fh = png::decode(&std::fs::read(root().join(format!("ref-internal/prove/step13/hd/animhd_elev_door_{k:03}.png"))).unwrap()).unwrap();
    let p = t.patch("elev_door", k as u32).unwrap();
    let r = (p.x, p.y, p.w, p.h);
    let fr: Vec<(&Patch, u32, u32, &[u8])> = vec![(&p, fh.width, fh.height, &fh.rgba[..])];
    let (w, h, out) = compose_region(&bghd.rgba, bghd.width, bghd.height, false, SCALE, r, &fr).unwrap();
    assert_eq!((w, h), (p.w * 4, p.h * 4));
    // Downscaled 4x must closely match the engine 640px composite (ESRGAN has slight variance).
    let v = paint(&bg, &door, k);
    let mut sum = 0f64;
    for y in 0..p.h {
        for x in 0..p.w {
            let mut acc = [0f64; 3];
            for dy in 0..4 {
                for dx in 0..4 {
                    let i = (((y * 4 + dy) * w + x * 4 + dx) * 4) as usize;
                    for c in 0..3 {
                        acc[c] += out[i + c] as f64 / 16.0;
                    }
                }
            }
            let s = v[((p.y + y) * 640 + p.x + x) as usize];
            let rgb = [((s >> 11) & 31) as f64 * 255.0 / 31.0, ((s >> 5) & 63) as f64 * 255.0 / 63.0, (s & 31) as f64 * 255.0 / 31.0];
            sum += (0..3).map(|c| (acc[c] - rgb[c]).abs()).sum::<f64>() / 3.0;
        }
    }
    let mad = sum / (p.w * p.h) as f64;
    eprintln!("elev_door#{k}: mean diff downscaled HD vs 640 = {mad:.2}");
    assert!(mad < 10.0, "HD too far from 640 frame: {mad}");
    // Flipped texture: same region in .bm orientation.
    let mut fl = bghd.rgba.clone();
    flip_rgba(&mut fl, bghd.width, bghd.height);
    let (_, _, out2) = compose_region(&fl, bghd.width, bghd.height, true, SCALE, r, &fr).unwrap();
    assert_eq!(out, out2);
}

/// Two composite MD5s from ha_0_elvos that previously fell back to 640px:
/// background + garelev_door_close#11 (composite from the table = last explained state) + elev_door#0/#1 top.
#[test]
fn anim_real_two_bm_on_table_base() {
    let ext = root().join("ref-internal/prove/extracted/DATA001.LAB/bm");
    let Ok(bgb) = std::fs::read(ext.join("ha_0_elvos.bm")) else {
        eprintln!("SKIP: estratti privati assenti");
        return;
    };
    let Ok(ft) = std::fs::read_to_string(root().join("reports/step13/anim_frames.tsv")) else {
        eprintln!("SKIP: step13 tables absent");
        return;
    };
    let mut t = AnimTables::default();
    t.parse_frames(&ft);
    t.parse_composites(&std::fs::read_to_string(root().join("reports/step13/anim_composites.tsv")).unwrap());
    let bg = retrorbis_grim_formats::bm::parse(&bgb).unwrap().images.remove(0).pixels;
    let door = strip(&t, "elev_door");
    let side = strip(&t, "garelev_door_close");
    let dom = strip(&t, "domino_door_open");
    let base = paint(&bg, &side, 11);
    let base_md5 = md5_of(&bytes(&base));
    // the base is a known composite of the table (so the loader enters with orig_clean = false)
    let (b, _, p) = t.composite(&base_md5).expect("base in table");
    assert_eq!(p.len(), 1);
    let p = p[0].clone();
    assert_eq!((b.as_str(), p.bm.as_str(), p.frame), ("ha_0_elvos", "garelev_door_close", 11));
    let bp = vec![p.clone()];
    let cands: Vec<(&str, &Frames640)> = vec![("domino_door_open", &dom), ("garelev_door_close", &side), ("elev_door", &door)];
    let hint = BTreeMap::new();
    for (m, k) in [("3cb5cc16", 0usize), ("0cdd8e92", 1)] {
        let v = paint(&base, &door, k);
        let vm = md5_of(&bytes(&v));
        assert!(vm.starts_with(m), "{vm} vs {m}");
        assert!(t.composite(&vm).is_none(), "two-.bm composite is not in table");
        let out = explain_on_base(&v, &base, &bp, &cands, &hint).expect("explained on base");
        let names: Vec<(String, u32)> = out.iter().map(|p| (p.bm.clone(), p.frame)).collect();
        assert_eq!(names, vec![("garelev_door_close".to_string(), 11), ("elev_door".to_string(), k as u32)], "{m}");
        // Pixel-identical when recomposed from clean background.
        assert_eq!(paint(&paint(&bg, &side, 11), &door, k), v);
    }
}
