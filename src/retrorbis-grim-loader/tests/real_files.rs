// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
//! Offline tests against real local files (game exe, HD PNGs). Skipped gracefully when private files are absent
//! (e.g. on machines where ref-internal/ is not mirrored).
use retrorbis_grim_loader::{md5_of, pattern, pe, png, KNOWN_EXE, OPEN_FILE_PATTERN};
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn memory_image(b: &[u8]) -> (pe::Pe, Vec<u8>) {
    let p = pe::parse(b).expect("parse");
    let mut mem = vec![0u8; p.size_of_image as usize];
    for s in &p.sections {
        let n = (s.rawsize.min(s.vsize)) as usize;
        mem[s.va as usize..s.va as usize + n].copy_from_slice(&b[s.raw as usize..s.raw as usize + n]);
    }
    (p, mem)
}

#[test]
fn exe_signature_pattern_and_imports() {
    let path = root().join("ref-internal/remastered/GrimFandango.exe");
    let Ok(b) = std::fs::read(&path) else {
        eprintln!("SKIP: private exe missing");
        return;
    };
    assert!(KNOWN_EXE.iter().any(|(m, n)| *m == md5_of(&b) && *n == b.len() as u64), "firma exe");
    let (p, mem) = memory_image(&b);
    assert_eq!(p.machine, 0x14c);
    let pat = pattern::Pattern::parse(OPEN_FILE_PATTERN).unwrap();
    let mut found = Vec::new();
    for s in p.sections.iter().filter(|s| s.exec) {
        for off in pattern::find_all(&mem[s.va as usize..(s.va + s.vsize) as usize], &pat) {
            found.push(s.va as usize + off);
        }
    }
    assert_eq!(found, vec![0x1ef80], "pattern must match exactly once at RVA 0x1ef80");
    for f in ["glTexImage2D", "glTexSubImage2D"] {
        assert!(pe::find_import_slot(&mem, &p, true, "opengl32.dll", f).is_some(), "import {f}");
    }
    assert!(pe::find_import_slot(&mem, &p, true, "glu32.dll", "gluErrorString").is_some());
}

#[test]
fn png_decode_matches_python_reference() {
    let tsv = root().join("reports/step10/png_ref_md5.tsv");
    let Ok(t) = std::fs::read_to_string(&tsv) else {
        eprintln!("SKIP: reference MD5 file absent");
        return;
    };
    let dir = root().join("ref-internal/prove/step8/esrgan43");
    let mut n = 0;
    for line in t.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() != 4 {
            continue;
        }
        let Ok(data) = std::fs::read(dir.join(format!("{}.png", f[0]))) else {
            eprintln!("SKIP: {} assente", f[0]);
            continue;
        };
        let img = png::decode(&data).expect("decode");
        assert_eq!((img.width, img.height), (2560, 1920));
        assert_eq!(img.width.to_string(), f[1]);
        assert_eq!(img.height.to_string(), f[2]);
        assert_eq!(md5_of(&img.rgba), f[3], "md5 RGBA di {}", f[0]);
        n += 1;
    }
    eprintln!("PNGs compared with Python: {n}");
}


#[test]
fn ident_real_garage_is_not_an_hd_source() {
    use retrorbis_grim_loader::animpatch as ap;
    use std::sync::Arc;
    let ext = root().join("ref-internal/prove/extracted/DATA001.LAB/bm");
    let hdd = root().join("ref-internal/prove/step8/esrgan43");
    let stems = ["ga_0_elerv", "ga_1_entha", "ga_2_wshms", "ga_3_rckha", "ga_4_ofcws", "ga_5_rckws", "ga_7_ofcha"];
    let mut cands: Vec<(String, Arc<ap::Sig>)> = Vec::new();
    for s in stems {
        let Ok(d) = std::fs::read(hdd.join(format!("{s}.png"))) else {
            eprintln!("SKIP: private HD PNGs missing");
            return;
        };
        let img = png::decode(&d).expect("png");
        cands.push((s.to_string(), Arc::new(ap::sig_from_rgba(&img.rgba, img.width as usize, img.height as usize))));
    }
    let to_bytes = |p: &[u16]| p.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>();
    for s in stems {
        let Ok(b) = std::fs::read(ext.join(format!("{s}.bm"))) else { eprintln!("SKIP: {s}.bm assente"); return; };
        let bm = retrorbis_grim_formats::bm::parse(&b).expect("bm");
        let orig = to_bytes(&bm.images[0].pixels);
        let mut fr = orig.clone();
        for (x0, y0, w, h, v) in [(270usize, 150usize, 100usize, 100usize, 0xFFE0u16), (560, 20, 60, 40, 0xF800)] {
            for y in y0..y0 + h {
                for x in x0..x0 + w {
                    let i = y * 640 + x;
                    fr[2 * i..2 * i + 2].copy_from_slice(&v.to_le_bytes());
                }
            }
        }
        let t0 = std::time::Instant::now();
        let id = ap::identify(&ap::sig_from_rgb565(&fr), &cands, 40, 15).unwrap_or_else(|| panic!("{s}: no match"));
        eprintln!("{s}: matched {} flip={} {}% (second {}%) in {} us", id.stem, id.flip, id.pct, id.second, t0.elapsed().as_micros());
        assert_eq!(id.stem, s);
        assert!(!id.flip);
        // the dirty frame is still recognisable: this is precisely why it is not used as an HD source
        assert_eq!(ap::bg_action(false, true), ap::BgAction::Fallback640);
        assert_eq!(ap::bg_action(false, false), ap::BgAction::EnginePass);
        assert_eq!(ap::bg_action(true, true), ap::BgAction::TableHd);
    }
    if let Ok(b) = std::fs::read(ext.join("ha_2_intls.bm")) {
        let bm = retrorbis_grim_formats::bm::parse(&b).expect("bm");
        assert!(ap::identify(&ap::sig_from_rgb565(&to_bytes(&bm.images[0].pixels)), &cands, 40, 15).is_none(), "ha_2_intls is not a ga_* room");
    }
}

#[test]
fn snm_pack_table_if_present() {
    // md5 -> (video, frame) table of the .snm movies of the private pack; skipped if missing
    let p = root().join("ref-internal/pack-v0.14.0/retrorbis_grim-snm.tsv");
    let Ok(t) = std::fs::read_to_string(&p) else {
        eprintln!("SKIP: private reference pack missing");
        return;
    };
    let t = retrorbis_grim_loader::snm::SnmTable::parse(&t);
    assert_eq!(t.rows, 204, "valid rows");
    assert_eq!(t.videos.len(), 6, "6 video");
    let e = t.by_md5.get("caf9ddf6c62ebc4647c9413be10baf90").expect("caf9ddf6 (gate 1) in table");
    assert!(e.full && e.video == "ga_limo2.mp4" && e.frame == 0);
    assert!(!t.by_md5.contains_key("39e0a591e73f2e90927c0ce6020038d4"), "empty F0F0 layer is not a frame");
    for (v, n) in [("ga_limo1.mp4", 16), ("ga_limo2.mp4", 34), ("ga_in.mp4", 42), ("ga_out.mp4", 42), ("eledown.mp4", 35), ("eleup.mp4", 35)] {
        assert_eq!(t.videos.get(v).copied(), Some(n), "{v}");
        let f = root().join(format!("ref-internal/pack-v0.14.0-mod/Mods/step13b-snm-hd/assets/video/snmhd_{v}"));
        assert!(f.is_file(), "mod video {v}");
    }
    for s in ["ga_limo1.snm", "GA_LIMO2.SNM", "ga_in.snm", "ga_out.snm", "eledown.snm", "eleup.snm"] {
        assert!(t.video_for_snm(s).is_some(), "{s}");
    }
    assert!(t.video_for_snm("dooropen.snm").is_none(), "dooropen esclusa (D4)");
}

#[test]
fn snm_real_vectors_if_present() {
    // 640x480 buffers built in Python (tools/step13b_vectors.py) from the real Bl16: the Rust recognition
    // Must match the exact (video, frame, position) from the Python pipeline table.
    let Ok(t) = std::fs::read_to_string(root().join("ref-internal/pack-v0.14.0/retrorbis_grim-snm.tsv")) else {
        eprintln!("SKIP: private reference pack missing");
        return;
    };
    let t = retrorbis_grim_loader::snm::SnmTable::parse(&t);
    let Ok(dir) = std::fs::read_dir(root().join("ref-internal/prove/step13b/vettori")) else {
        eprintln!("SKIP: vettori privati assenti");
        return;
    };
    let mut n = 0;
    for f in dir.flatten() {
        let name = f.file_name().to_string_lossy().to_string();
        let Some(stem) = name.strip_suffix(".raw") else { continue };
        let p: Vec<&str> = stem.rsplitn(4, '_').collect(); // y, x, k, video
        let (y, x, k, v): (i32, i32, u32, &str) = (p[0].parse().unwrap(), p[1].parse().unwrap(), p[2].parse().unwrap(), p[3]);
        let b = std::fs::read(f.path()).unwrap();
        let px: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        let h = retrorbis_grim_loader::snm::recognise(&t, &px, &md5_of(&b), md5_of).unwrap_or_else(|| panic!("{name} not recognised"));
        assert_eq!((h.e.video.as_str(), h.e.frame), (format!("{v}.mp4").as_str(), k), "{name}");
        if !h.e.full {
            assert_eq!((h.x, h.y), (x, y), "{name} position");
        }
        n += 1;
    }
    assert!(n >= 8, "vectors found: {n}");
}

/// (A6 offline): which SDL2/user32 functions for window and mouse the exe really imports.
/// Prints a summary (cargo test -- --nocapture) and verifies that the lists are consistent with the hooks already used.
#[test]
fn exe_sdl_imports_for_169() {
    use retrorbis_grim_loader::wdiag::{watch_report, SDL_WATCH, USER32_WATCH};
    let path = root().join("ref-internal/remastered/GrimFandango.exe");
    let Ok(b) = std::fs::read(&path) else {
        eprintln!("SKIP: private exe missing");
        return;
    };
    let (p, mem) = memory_image(&b);
    let dlls = pe::import_dlls(&mem, &p, true);
    let dll_sdl = dlls.iter().find(|d| d.eq_ignore_ascii_case("sdl2.dll")).cloned().unwrap_or_default();
    assert!(!dll_sdl.is_empty(), "the exe must import sdl2.dll: {:?}", dlls);
    let sdl = pe::import_names(&mem, &p, true, &dll_sdl);
    assert!(sdl.iter().any(|f| f == "SDL_GL_SwapWindow"), "SDL_GL_SwapWindow (already hooked)");
    for f in &sdl {
        assert_eq!(pe::find_import_slot(&mem, &p, true, &dll_sdl, f).is_some(), !f.starts_with('#'), "{f}");
    }
    let (y, n) = watch_report(&sdl, SDL_WATCH);
    let u32n = dlls.iter().find(|d| d.eq_ignore_ascii_case("user32.dll")).map(|d| pe::import_names(&mem, &p, true, d)).unwrap_or_default();
    let (uy, un) = watch_report(&u32n, USER32_WATCH);
    let gl = pe::import_names(&mem, &p, true, "opengl32.dll");
    eprintln!("WDIAG-IMPORT imported dlls ({}): {}", dlls.len(), dlls.join(", "));
    eprintln!("WDIAG-IMPORT sdl2.dll: {} functions: {}", sdl.len(), sdl.join(", "));
    eprintln!("WDIAG-IMPORT SDL functions useful for 16:9, present ({}): {}", y.len(), y.join(", "));
    eprintln!("WDIAG-IMPORT SDL functions useful for 16:9, absent ({}): {}", n.len(), n.join(", "));
    eprintln!("WDIAG-IMPORT user32 cursor functions present: {} | absent: {}", uy.join(", "), un.join(", "));
    eprintln!("WDIAG-IMPORT opengl32 ({}): glViewport={} glScissor={}", gl.len(), gl.iter().any(|f| f == "glViewport"), gl.iter().any(|f| f == "glScissor"));
}
