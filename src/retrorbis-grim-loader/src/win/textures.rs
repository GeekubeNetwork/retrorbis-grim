// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
#[allow(unused_imports)]
use super::*;

// ---------------------------------------------------------------- hook: texture
// Engine behavior: 640x480 backgrounds are RGB565 (fmt 0x1907, type 0x8363) uploaded via glTexSubImage2D
// into an already-allocated empty 640x480 texture.
// The background is recognised from the CONTENT (md5 of the 614400 bytes, table retrorbis_grim-bg.tsv), not from the
// Matching relies on content MD5 (the engine opens all room .bm files in a batch well before upload).
// The replacement reallocates the texture in use (GL_TEXTURE_BINDING_2D) at full RGBA8 size with
// Normalized GL_TEXTURE_2D UVs stay valid when we reallocate to 2560x1920 via glTexImage2D / BC7 DDS.
pub(super) type TexImage2D = unsafe extern "system" fn(i32, i32, i32, i32, i32, i32, u32, u32, *const c_void);
pub(super) type TexSubImage2D = unsafe extern "system" fn(i32, i32, i32, i32, i32, i32, u32, u32, *const c_void);
pub(super) type GetIntegerv = unsafe extern "system" fn(u32, *mut i32);
pub(super) type PixelStorei = unsafe extern "system" fn(u32, i32);
pub(super) type GetError = unsafe extern "system" fn() -> u32;
pub(super) type DeleteTextures = unsafe extern "system" fn(i32, *const u32);
pub(super) type TexParameteri = unsafe extern "system" fn(i32, i32, i32);
pub(super) type GetTexParameteriv = unsafe extern "system" fn(u32, u32, *mut i32);
pub(super) type GetTexLevelParameteriv = unsafe extern "system" fn(u32, i32, u32, *mut i32);
pub(super) type GenerateMipmap = unsafe extern "system" fn(u32);
pub(super) type WglGetProcAddress = unsafe extern "system" fn(*const c_char) -> usize;

/// State of an HD-upgraded texture: stem, original engine filters, and mipmap generation mode.
#[derive(Clone, Default)]
pub(super) struct Up {
    /// Row orientation relative to engine, decoded HD RGBA (when on CPU), and original 640x480 pixels.
    pub(super) flip: bool,
    /// A/B mode: true while showing the original 640x480 image (HD stays cached).
    pub(super) shown_orig: bool,
    pub(super) hd: Option<Arc<png::Image>>,
    pub(super) orig: Option<Arc<Vec<u8>>>,
    pub(super) stem: String,
    pub(super) min: i32,
    pub(super) mag: i32,
    pub(super) gen_flag: bool,
    pub(super) mips: bool,
    /// `orig` is the clean background (from the table); false = composite (background + door) from the md5 fallback
    pub(super) orig_clean: bool,
    /// Active .bm animation patches requested (want) and currently drawn onto the HD texture (drawn).
    pub(super) want: Vec<crate::anim::Patch>,
    pub(super) drawn: Vec<crate::anim::Patch>,
    /// .bm patches already contained in `orig` when `orig` is a composite (last explained state)
    pub(super) orig_patches: Vec<crate::anim::Patch>,
    /// 640-grid region currently holding engine pixels inside the HD texture (HD hold).
    pub(super) held: Option<(u32, u32, u32, u32)>,
    /// last explained 640 frame (towards .bm) with its complete stack of patches over the clean background,
    /// and the frames that arrived afterwards and are not explained yet (for example because the .bm was still loading)
    pub(super) last_view: Option<Arc<Vec<u16>>>,
    pub(super) last_stack: Vec<crate::anim::Patch>,
    pub(super) pending: Vec<Arc<Vec<u16>>>,
    /// 640-grid rectangles from retrorbis_grim-bg.tsv aliases (single-frame objects without HD art):
    /// keeps the HD background intact while showing engine 640 pixels inside those rectangles.
    pub(super) zone640: Vec<(u32, u32, u32, u32)>,
}

/// Max unexplained frames kept to reconstruct stacked door/elevator animations.
pub(super) const PENDING_MAX: usize = 32;

/// Updates the last-shown frame state for a texture: Some(stack) = explained frame;
/// None = unexplained (kept until a subsequent frame allows reconstructing the stack).
pub(super) fn track_state(tex: u32, data: &[u8], stack: Option<Vec<crate::anim::Patch>>) {
    let Ok(mut u) = UPGRADED.lock() else { return };
    let Some(e) = u.get_mut(&tex) else { return };
    if e.stem.is_empty() {
        return;
    }
    let mut v = crate::anim::u16s(data);
    if e.flip {
        v = crate::anim::flip_rows(&v);
    }
    match stack {
        Some(st) => {
            e.last_view = Some(Arc::new(v));
            e.last_stack = st;
            e.pending.clear();
        }
        None => {
            if e.last_view.is_some() {
                e.pending.push(Arc::new(v));
                if e.pending.len() > PENDING_MAX {
                    e.last_view = None;
                    e.last_stack.clear();
                    e.pending.clear();
                }
            }
        }
    }
}
pub(super) static ORIG_TP: AtomicUsize = AtomicUsize::new(0);
pub(super) static NO_PNG: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());
pub(super) static TP_LOGGED: AtomicU32 = AtomicU32::new(0);

pub(super) static ORIG_DEL: AtomicUsize = AtomicUsize::new(0);
pub(super) static OTHER_LOGGED: AtomicU32 = AtomicU32::new(0);
pub(super) static BG_LOGGED: AtomicU32 = AtomicU32::new(0);
/// Textures (GL IDs) currently upgraded to HD -> background stem.
pub(super) static UPGRADED: Mutex<BTreeMap<u32, Up>> = Mutex::new(BTreeMap::new());
pub(super) static SEEN_HASH: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());
pub(super) static RECENT_BM: Mutex<Vec<String>> = Mutex::new(Vec::new());
pub(super) static HD_CACHE: Mutex<Vec<(String, Arc<png::Image>)>> = Mutex::new(Vec::new());
/// 6 -> 4 decoded HD backgrounds in memory (20 MB each)
pub(super) const HD_CACHE_MAX: usize = 4;

// ---------------------------------------------------------------- HD .bm animations
pub(super) static ANIM_T: OnceLock<crate::anim::AnimTables> = OnceLock::new();
pub(super) static ANIM_ON: AtomicBool = AtomicBool::new(false);
pub(super) struct AnimSet {
    pub(super) f640: crate::anim::Frames640,
    pub(super) hd: Vec<Option<Arc<png::Image>>>,
}
pub(super) static ANIM_SETS: Mutex<Vec<(String, Arc<AnimSet>)>> = Mutex::new(Vec::new());
pub(super) static ANIM_SINGLE: Mutex<Vec<((String, u32), Arc<png::Image>)>> = Mutex::new(Vec::new());
pub(super) static ANIM_LOADING: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());
pub(super) static ANIM_RECENT: Mutex<Vec<String>> = Mutex::new(Vec::new());
pub(super) static ANIM_HINT: Mutex<BTreeMap<String, u32>> = Mutex::new(BTreeMap::new());
pub(super) static ANIM_FRAMES_N: AtomicU32 = AtomicU32::new(0);
pub(super) static ANIM_REGIONS_N: AtomicU32 = AtomicU32::new(0);
pub(super) static ANIM_LOGGED: AtomicU32 = AtomicU32::new(0);
pub(super) static ANIM_COMBOS: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());
pub(super) const ANIM_SETS_MAX: usize = 6;
/// Memory cap for decoded HD animation frames (RGBA): 192 MB.
pub(super) const ANIM_BUDGET: usize = 128 << 20; // 192 -> 128 MB

pub(super) fn anim_set(stem: &str) -> Option<Arc<AnimSet>> {
    ANIM_SETS.lock().ok()?.iter().find(|(s, _)| s == stem).map(|(_, a)| a.clone())
}

/// Asynchronously decodes the 640 strip and HD frames of a multi-frame .bm when opened by the engine.
pub(super) fn anim_preload(stem: &str, ix: &'static ModIndex) {
    if !ANIM_ON.load(Relaxed) || anim_set(stem).is_some() {
        return;
    }
    let Some(g) = ANIM_T.get().and_then(|t| t.bms.get(stem).copied()) else { return };
    if let Ok(mut r) = ANIM_RECENT.lock() {
        r.retain(|s| s != stem);
        if r.len() >= 16 {
            r.remove(0);
        }
        r.push(stem.to_string());
    }
    match ANIM_LOADING.lock() {
        Ok(mut l) => {
            if !l.insert(stem.to_string()) {
                return;
            }
        }
        Err(_) => return,
    }
    let p640 = ix.lookup(&format!("anim640_{}.png", stem)).map(|s| s.to_string());
    let hd: Vec<Option<String>> = (0..g.count).map(|k| ix.lookup(&format!("animhd_{}_{:03}.png", stem, k)).map(|s| s.to_string())).collect();
    let stem = stem.to_string();
    std::thread::spawn(move || {
        let t0 = std::time::Instant::now();
        let r = (|| -> Result<(AnimSet, usize), String> {
            let p = p640.ok_or_else(|| "640 strip missing in the mod".to_string())?;
            let im = png::decode(&std::fs::read(&p).map_err(|e| format!("reading {}: {}", p, e))?)?;
            let f640 = crate::anim::Frames640::from_strip(g, im.width, im.height, &im.rgba)?;
            let mut v = Vec::with_capacity(hd.len());
            let mut miss = 0;
            for (k, path) in hd.into_iter().enumerate() {
                let img = path.and_then(|p| std::fs::read(p).ok()).and_then(|d| png::decode(&d).ok());
                match img {
                    Some(i) if i.width == g.w * crate::anim::SCALE && i.height == g.h * crate::anim::SCALE => v.push(Some(Arc::new(i))),
                    _ => {
                        miss += 1;
                        let _ = k;
                        v.push(None)
                    }
                }
            }
            Ok((AnimSet { f640, hd: v }, miss))
        })();
        match r {
            Ok((set, miss)) => {
                log_verbose(&format!("anim: ready {} ({} frames, {} HD missing) in {} ms", stem, g.count, miss, t0.elapsed().as_millis()));
                if let Ok(mut s) = ANIM_SETS.lock() {
                    s.retain(|(n, _)| *n != stem);
                    // 32-bit process: enforce decoded HD frame memory cap by evicting oldest sets.
                    let size = |a: &AnimSet| a.hd.iter().flatten().map(|i| i.rgba.len()).sum::<usize>();
                    let new_b = size(&set);
                    while !s.is_empty() && (s.len() >= ANIM_SETS_MAX || s.iter().map(|(_, a)| size(a)).sum::<usize>() + new_b > ANIM_BUDGET) {
                        s.remove(0);
                    }
                    s.push((stem.clone(), Arc::new(set)));
                }
            }
            Err(e) => log(&format!("anim: {} not loaded ({}): animations stay at 640x480", stem, e)),
        }
        if let Ok(mut l) = ANIM_LOADING.lock() {
            l.remove(&stem);
        }
    });
}

/// maximum wait (ms) for a multi-image .bm that is still loading before explaining a frame
pub(super) const ANIM_WAIT_MS: u64 = 900;

/// Waits for the loading .bm to finish (at most ANIM_WAIT_MS in total). Returns true if it waited.
pub(super) fn anim_wait_loading() -> bool {
    let busy = || ANIM_LOADING.lock().map(|l| !l.is_empty()).unwrap_or(false);
    if !busy() {
        return false;
    }
    let t0 = std::time::Instant::now();
    while busy() && t0.elapsed().as_millis() < ANIM_WAIT_MS as u128 {
        std::thread::sleep(std::time::Duration::from_millis(4));
    }
    let n = ANIM_WAITS.fetch_add(1, Relaxed) + 1;
    if n <= 20 {
        log_verbose(&format!("anim: waited {} ms for .bm loading before resolving frame ({}, {} waits so far)", t0.elapsed().as_millis(), if busy() { "STILL LOADING" } else { "ready" }, n));
    }
    true
}
pub(super) static ANIM_WAITS: AtomicU32 = AtomicU32::new(0);
/// Count of 640-zone aliases applied.
pub(super) static ZONE_N: AtomicU32 = AtomicU32::new(0);

/// Fetches HD frame k of a .bm from preloaded set, or decodes the single PNG synchronously.
pub(super) fn anim_hd_frame(bm: &str, k: u32) -> Option<Arc<png::Image>> {
    if let Some(s) = anim_set(bm) {
        return s.hd.get(k as usize).cloned().flatten();
    }
    let key = (bm.to_string(), k);
    if let Some(i) = ANIM_SINGLE.lock().ok()?.iter().find(|(kk, _)| *kk == key).map(|(_, i)| i.clone()) {
        return Some(i);
    }
    let g = ANIM_T.get()?.bms.get(bm).copied()?;
    let path = index()?.lookup(&format!("animhd_{}_{:03}.png", bm, k))?.to_string();
    let img = png::decode(&std::fs::read(path).ok()?).ok()?;
    if img.width != g.w * crate::anim::SCALE || img.height != g.h * crate::anim::SCALE {
        return None;
    }
    let a = Arc::new(img);
    if let Ok(mut c) = ANIM_SINGLE.lock() {
        if c.len() >= 64 {
            c.remove(0);
        }
        c.push((key, a.clone()));
    }
    Some(a)
}

pub(super) static EXPLAIN_FAIL_N: AtomicU32 = AtomicU32::new(0);
/// Logs a diagnostic line when explain() fails (first 40, then every 200th).
pub(super) fn explain_fail(tex: u32, md5: &str, why: &str) {
    let n = EXPLAIN_FAIL_N.fetch_add(1, Relaxed) + 1;
    if n <= 40 || n % 200 == 0 {
        log_verbose(&format!("anim: explain failed on tex={} md5={} ({}; {} so far)", tex, md5, why, n));
    }
}

/// A 640x480 outside the table: is it background + .bm frames? (1) composites table; (2) exact comparison with the
/// Matches a 640x480 upload against the clean background plus recently opened multi-frame .bm files.
pub(super) fn anim_explain(tex: u32, data: &[u8], md5: &str) -> Option<(String, bool, Vec<crate::anim::Patch>, &'static str)> {
    let t = ANIM_T.get()?;
    let (bg, flip, patches, how) = if let Some((bg, fl, p)) = t.composite(md5) {
        (bg, fl, p, "md5 table")
    } else {
        // no HD background on this texture = nothing to explain (movies, menu): no line
        let up = UPGRADED.lock().ok()?.get(&tex).cloned()?;
        if up.stem.is_empty() {
            explain_fail(tex, md5, "the texture has no known background");
            return None;
        }
        let Some(orig) = up.orig.clone() else {
            explain_fail(tex, md5, "the reference 640 is missing");
            return None;
        };
        let mut view = crate::anim::u16s(data);
        let mut o = crate::anim::u16s(&orig);
        if up.flip {
            view = crate::anim::flip_rows(&view);
            o = crate::anim::flip_rows(&o);
        }
        // Preloaded door .bm may still be decoding when its first frame arrives;
        // finishes (282 ms of loading, frames after 170 ms = 3 frames at 640 in the door zone).
        // wait briefly (up to ANIM_WAIT_MS, once per .bm) for in-flight decodes to finish.
        // frame already not explainable with the same recent .bm = no new exact comparison (rooms animate in a loop)
        let miss_sig = format!("{}|{}|{}", md5, up.stem, ANIM_RECENT.lock().map(|r| r.join(",")).unwrap_or_default());
        if ANIM_LOADING.lock().map(|l| l.is_empty()).unwrap_or(false) && EXPLAIN_MISS.lock().map(|m| m.contains(&miss_sig)).unwrap_or(false) {
            return None;
        }
        anim_wait_loading();
        let recent: Vec<String> = ANIM_RECENT.lock().ok()?.iter().rev().cloned().collect();
        let sets: Vec<(String, Arc<AnimSet>)> = recent.iter().filter_map(|s| anim_set(s).map(|a| (s.clone(), a))).collect();
        if sets.is_empty() {
            explain_fail(tex, md5, &format!("no multi-image .bm ready in memory (recent: {})", recent.len()));
            return None;
        }
        let cands: Vec<(&str, &crate::anim::Frames640)> = sets.iter().map(|(s, a)| (s.as_str(), &a.f640)).collect();
        let hint = ANIM_HINT.lock().ok()?.clone();
        // base = last explained state (clean background, or composite from table + one more .bm)
        let (p, how) = if up.orig_clean {
            (crate::anim::explain(&view, &o, &cands, &hint), "exact match")
        } else {
            (crate::anim::explain_on_base(&view, &o, &up.orig_patches, &cands, &hint), "exact match over the last resolved state")
        };
        // The engine can composite a door over the previous displayed frame (transparent pixels reveal earlier frames).
        // Try matching on top of the last explained frame, then reconstruct the frame stack.
        // arrived afterwards (not explained before because the .bm was still loading).
        let (p, how) = match p {
            Some(p) => (Some(p), how),
            None => match &up.last_view {
                Some(lv) => {
                    let mut base: Arc<Vec<u16>> = lv.clone();
                    let mut st = up.last_stack.clone();
                    let mut ok = true;
                    for pv in &up.pending {
                        match crate::anim::explain_stacked(pv, &base, &st, &cands, &hint) {
                            Some(n) => {
                                st = n;
                                base = pv.clone();
                            }
                            None => {
                                ok = false;
                                break;
                            }
                        }
                    }
                    let r = if ok { crate::anim::explain_stacked(&view, &base, &st, &cands, &hint) } else { None };
                    let how = if up.pending.is_empty() { "stack over the last shown frame" } else { "stack rebuilt over the previous frames" };
                    (r, how)
                }
                None => (None, how),
            },
        };
        let Some(p) = p else {
            if ANIM_LOADING.lock().map(|l| l.is_empty()).unwrap_or(false) {
                if let Ok(mut m) = EXPLAIN_MISS.lock() {
                    if m.len() >= 2048 {
                        m.clear();
                    }
                    m.insert(miss_sig.clone());
                }
            }
            explain_fail(tex, md5, &format!("no exact combination of {} candidate .bm over {} {} (not even as a stack over the last shown frame{})", cands.len(), if up.orig_clean { "the clean background" } else { "the composite" }, up.stem, if up.last_view.is_none() { ": none" } else { "" }));
            return None;
        };
        if p.is_empty() {
            return None;
        }
        (up.stem.clone(), up.flip, p, how)
    };
    if patches.iter().any(|p| anim_hd_frame(&p.bm, p.frame).is_none()) {
        if ANIM_LOGGED.fetch_add(1, Relaxed) < 20 {
            log(&format!("anim: HD frame missing for {:?}: falling back to 640x480", patches.iter().map(|p| format!("{}#{}", p.bm, p.frame)).collect::<Vec<_>>()));
        }
        return None;
    }
    Some((bg, flip, patches, how))
}

/// HD background hold: keeps HD intact when only a small region changes. restore=true restores clean HD.
/// Returns true if the texture stays HD, false to fall back to 640x480.
pub(super) type HoldPrev = (Arc<Vec<u16>>, Option<(u32, u32, u32, u32)>, String);
/// Previous held 640 frame per texture (view, held rect, drawn .bm signature).
pub(super) static HOLD_PREV: Mutex<BTreeMap<u32, HoldPrev>> = Mutex::new(BTreeMap::new());
pub(super) static HOLD_CUR: Mutex<Option<(u32, Option<HoldPrev>)>> = Mutex::new(None);
pub(super) static HOLD_FAST_N: AtomicU32 = AtomicU32::new(0);

/// fast=true when called from the unreplaced branch (reuploads only changed 32x32 tiles).
pub(super) unsafe fn hold_apply(tex: u32, data: &[u8], restore: bool, fast: bool) -> bool {
    let Some(up) = UPGRADED.lock().ok().and_then(|u| u.get(&tex).cloned()) else { return false };
    let Some(orig) = up.orig.clone() else {
        log_bg(&format!("hd: tex={} ({}) hold skipped: no original frame stored", tex, up.stem), 200);
        return false;
    };
    if up.shown_orig {
        log_bg(&format!("hd: tex={} ({}) hold skipped: original is being shown", tex, up.stem), 200);
        return false;
    }
    let mut view = crate::anim::u16s(data);
    let mut base = crate::anim::u16s(&orig);
    if up.flip {
        view = crate::anim::flip_rows(&view);
        base = crate::anim::flip_rows(&base);
    }
    let diff = if restore { None } else { crate::hold::diff_bbox(&view, &base) };
    // Alias zones always display engine 640 pixels regardless of area threshold.
    let zones: Vec<(u32, u32, u32, u32)> = if restore { Vec::new() } else { up.zone640.clone() };
    let zr = zones.iter().fold(None, |a, &r| crate::hold::union(a, Some(r)));
    let changed = crate::hold::union(diff, zr);
    let too_big = diff.map(|r| !crate::hold::small_enough(r) && !crate::hold::sparse_enough(&view, &base)).unwrap_or(up.hd.is_some() && zones.is_empty());   // Sparse changes keep HD; an identical frame also keeps a BC7 base (PNG bases keep the original rule)
    if !restore && too_big {
        if let Ok(mut m) = STICKY_640.lock() {
            m.insert(tex, FRAME.load(Relaxed).wrapping_add(crate::hold::STICKY_FRAMES));   // Anti-flicker 640<->HD hysteresis
        }
        if let Some(r) = diff {
            log_bg(&format!("hd: tex={} changed area too large ({},{}) {}x{}: back to 640x480", tex, r.0, r.1, r.2, r.3), 200);
        }
        return false;
    }
    if !zones.is_empty() {
        for &(x, y, w, h) in &zones {
            for yy in y as usize..(y + h) as usize {
                for xx in x as usize..(x + w) as usize {
                    let i = yy * crate::anim::W + xx;
                    base[i] = !view[i];
                }
            }
        }
    }
    let Some(r) = crate::hold::union(changed, up.held) else { return !restore };
    let Some(hd) = ensure_hd_rgba(tex, &up) else {
        log_bg(&format!("hd: tex={} ({}) hold skipped: HD pixels not available", tex, up.stem), 200);
        return false;
    };
    if hd.width % 640 != 0 || hd.height != hd.width / 640 * 480 {
        log_bg(&format!("hd: tex={} ({}) hold skipped: unexpected HD size {}x{}", tex, up.stem, hd.width, hd.height), 200);
        return false;
    }
    let s = hd.width / 640;
    let mut frames: Vec<(crate::anim::Patch, Arc<png::Image>)> = Vec::new();
    for p in &up.drawn {
        match anim_hd_frame(&p.bm, p.frame) {
            Some(i) => frames.push((p.clone(), i)),
            None => {
                log_bg(&format!("hd: tex={} ({}) hold skipped: HD frame {}#{} missing", tex, up.stem, p.bm, p.frame), 200);
                return false;
            }
        }
    }
    let fr: Vec<(&crate::anim::Patch, u32, u32, &[u8])> = frames.iter().map(|(p, i)| (p, i.width, i.height, &i.rgba[..])).collect();
    // Fast path: when the held region matches the previous frame, recompose and upload only dirty 32x32 tiles
    // instead of the full rectangle (avoids 19.7 MB uploads + mipmaps every animated frame).
    let sig: String = up.drawn.iter().map(|p| format!("{}#{}@{},{}", p.bm, p.frame, p.x, p.y)).collect::<Vec<_>>().join(";");
    let prev = if fast && !restore { HOLD_CUR.lock().ok().and_then(|mut c| c.take()).and_then(|(t, p)| if t == tex { p } else { None }) } else { None };
    if let Some((pv, pheld, psig)) = prev {
        if pheld == up.held && psig == sig {
            let tiles = crate::hold::dirty_tiles(&view, &pv, r, crate::hold::TILE);
            let (gi_a, ps_a, ge_a) = (gl_fn("glGetIntegerv"), gl_fn("glPixelStorei"), gl_fn("glGetError"));
            if gi_a != 0 && ps_a != 0 && ge_a != 0 {
                let (gi, ps, ge): (GetIntegerv, PixelStorei, GetError) = (std::mem::transmute(gi_a), std::mem::transmute(ps_a), std::mem::transmute(ge_a));
                let sub: TexSubImage2D = match ORIG_SUB.load(Relaxed) {
                    0 => std::mem::transmute(gl_fn("glTexSubImage2D")),
                    a => std::mem::transmute(a),
                };
                while ge() != 0 {}
                let mut ok = true;
                let mut bytes = 0usize;
                for tr in &tiles {
                    let Some((tw, th, mut tb)) = crate::anim::compose_region(&hd.rgba, hd.width, hd.height, up.flip, s, *tr, &fr) else { ok = false; break };
                    crate::hold::paint_changed(&mut tb, *tr, s, &view, &base);
                    let tyy = if up.flip {
                        crate::anim::flip_rgba(&mut tb, tw, th);
                        hd.height - (tr.1 * s + th)
                    } else {
                        tr.1 * s
                    };
                    with_tight_unpack(gi, ps, || sub(0x0DE1, 0, (tr.0 * s) as i32, tyy as i32, tw as i32, th as i32, 0x1908, 0x1401, tb.as_ptr() as *const c_void));
                    bytes += tb.len();
                }
                if ok && ge() == 0 {
                    if !tiles.is_empty() {
                        let _ = regen_mips(&up);
                    }
                    if let Ok(mut u) = UPGRADED.lock() {
                        if let Some(e) = u.get_mut(&tex) {
                            e.held = changed;
                        }
                    }
                    pf_add(7, 1);
                    pf_add(8, 1);
                    pf_add(9, bytes as u64);
                    pf_add(11, tiles.len() as u64);
                    let n = HOLD_FAST_N.fetch_add(1, Relaxed) + 1;
                    if n <= 10 || n % 2000 == 0 {
                        log_verbose(&format!("hd: tex={} ({}) fast hold: {} tiles changed, {} KB instead of {} KB ({} so far)", tex, up.stem, tiles.len(), bytes / 1024, (r.2 * s * r.3 * s * 4) / 1024, n));
                    }
                    if let Ok(mut m) = HOLD_PREV.lock() {
                        m.insert(tex, (Arc::new(view), changed, sig));
                    }
                    return true;
                }
            }
        }
    }
    let Some((w, h, mut buf)) = crate::anim::compose_region(&hd.rgba, hd.width, hd.height, up.flip, s, r, &fr) else { return false };
    let painted = if restore { 0 } else { crate::hold::paint_changed(&mut buf, r, s, &view, &base) };
    let (gi_a, ps_a, ge_a) = (gl_fn("glGetIntegerv"), gl_fn("glPixelStorei"), gl_fn("glGetError"));
    if gi_a == 0 || ps_a == 0 || ge_a == 0 {
        return false;
    }
    let (gi, ps, ge): (GetIntegerv, PixelStorei, GetError) = (std::mem::transmute(gi_a), std::mem::transmute(ps_a), std::mem::transmute(ge_a));
    let sub: TexSubImage2D = match ORIG_SUB.load(Relaxed) {
        0 => std::mem::transmute(gl_fn("glTexSubImage2D")),
        a => std::mem::transmute(a),
    };
    let ty = if up.flip {
        crate::anim::flip_rgba(&mut buf, w, h);
        hd.height - (r.1 * s + h)
    } else {
        r.1 * s
    };
    while ge() != 0 {}
    with_tight_unpack(gi, ps, || sub(0x0DE1, 0, (r.0 * s) as i32, ty as i32, w as i32, h as i32, 0x1908, 0x1401, buf.as_ptr() as *const c_void));
    let err = ge();
    let _ = regen_mips(&up);
    if err != 0 {
        log(&format!("hd: HD hold on tex={} failed, GL error {:#x}: back to 640x480", tex, err));
        return false;
    }
    if let Ok(mut u) = UPGRADED.lock() {
        if let Some(e) = u.get_mut(&tex) {
            e.held = changed;
        }
    }
    pf_add(7, 1);
    pf_add(9, buf.len() as u64);
    if !restore {
        if let Ok(mut m) = HOLD_PREV.lock() {
            m.insert(tex, (Arc::new(view.clone()), changed, sig.clone()));
        }
    }
    let n = HOLD_N.fetch_add(1, Relaxed) + 1;
    if n <= 40 || n % 200 == 0 || restore {
        match changed {
            Some(c) => log_verbose(&format!("hd: tex={} ({}) stays HD: only the zone ({},{}) {}x{} changed, {} engine 640 pixels shown, rest HD ({} so far)", tex, up.stem, c.0, c.1, c.2, c.3, painted, n)),
            None => log_verbose(&format!("hd: tex={} ({}) kept area ({},{}) {}x{} back to clean HD", tex, up.stem, r.0, r.1, r.2, r.3)),
        }
    }
    true
}

/// Redraws only dirty rectangles on the bound HD texture: HD background + alpha-blended HD animation frames.
/// Uses one real glTexSubImage2D per dirty rectangle without on-the-fly upscaling.
type CompressedTexImage2D = unsafe extern "system" fn(i32, i32, u32, i32, i32, i32, i32, *const c_void);
type GetTexImage = unsafe extern "system" fn(u32, i32, u32, u32, *mut c_void);
type BindBuffer = unsafe extern "system" fn(u32, u32);

/// Converts a BC7 DDS-backed HD background to RGBA8 on demand when CPU compositing is actually needed.
/// Explicitly binds tex, unbinds pack/unpack PBOs, resets GL_TEXTURE_BASE_LEVEL/GL_TEXTURE_MAX_LEVEL,
/// and regenerates the full RGBA8 mipmap chain so no stale BC7 mip levels remain mixed with RGBA8 level 0.
unsafe fn ensure_hd_rgba(tex: u32, up: &Up) -> Option<Arc<png::Image>> {
    if let Some(hd) = &up.hd {
        return Some(hd.clone());
    }
    let ti_a = match ORIG_TEX.load(Relaxed) {
        0 => gl_fn("glTexImage2D"),
        a => a,
    };
    let (gti_a, gi_a, ps_a, ge_a, tp_a, bt_a) = (
        gl_fn("glGetTexImage"),
        gl_fn("glGetIntegerv"),
        gl_fn("glPixelStorei"),
        gl_fn("glGetError"),
        gl_fn("glTexParameteri"),
        gl_fn("glBindTexture"),
    );
    if gti_a == 0 || ti_a == 0 || gi_a == 0 || ps_a == 0 || ge_a == 0 {
        return None;
    }
    let (w, h) = TEXDIM.lock().ok().and_then(|d| d.get(&tex).map(|&(w, h, _)| (w, h)))?;
    if w <= 0 || h <= 0 {
        return None;
    }
    let gti: GetTexImage = std::mem::transmute(gti_a);
    let ti: TexImage2D = std::mem::transmute(ti_a);
    let gi: GetIntegerv = std::mem::transmute(gi_a);
    let ps: PixelStorei = std::mem::transmute(ps_a);
    let ge: GetError = std::mem::transmute(ge_a);
    let bb_a = real_gl("glBindBuffer");
    let bb: Option<BindBuffer> = if bb_a != 0 { Some(std::mem::transmute(bb_a)) } else { None };

    // Ensure tex is bound on the active unit; restore previous binding on exit.
    let mut prev_tex = 0i32;
    gi(0x8069, &mut prev_tex); // GL_TEXTURE_BINDING_2D
    let rebound = bt_a != 0 && (prev_tex as u32) != tex;
    if rebound {
        let bt: U32U32Fn = std::mem::transmute(bt_a);
        bt(0x0DE1, tex);
    }
    let restore_tex = || {
        if rebound {
            let bt: U32U32Fn = std::mem::transmute(bt_a);
            bt(0x0DE1, prev_tex as u32);
        }
    };

    // Unbind pack and unpack PBOs so glGetTexImage / glTexImage2D always target client memory.
    let (mut prev_pbo_pack, mut prev_pbo_unpack) = (0i32, 0i32);
    if let Some(bind_buf) = bb {
        gi(0x88ED, &mut prev_pbo_pack);   // GL_PIXEL_PACK_BUFFER_BINDING
        gi(0x88EF, &mut prev_pbo_unpack); // GL_PIXEL_UNPACK_BUFFER_BINDING
        if prev_pbo_pack != 0 { bind_buf(0x88EB, 0); }   // GL_PIXEL_PACK_BUFFER
        if prev_pbo_unpack != 0 { bind_buf(0x88EC, 0); } // GL_PIXEL_UNPACK_BUFFER
    }
    let restore_pbos = || {
        if let Some(bind_buf) = bb {
            if prev_pbo_pack != 0 { bind_buf(0x88EB, prev_pbo_pack as u32); }
            if prev_pbo_unpack != 0 { bind_buf(0x88EC, prev_pbo_unpack as u32); }
        }
    };

    let mut rgba = vec![0u8; (w as usize) * (h as usize) * 4];
    while ge() != 0 {}
    let (mut palign, mut prow, mut pskipr, mut pskipx, mut pswap) = (4i32, 0i32, 0i32, 0i32, 0i32);
    gi(0x0D05, &mut palign); // GL_PACK_ALIGNMENT
    gi(0x0D02, &mut prow);   // GL_PACK_ROW_LENGTH
    gi(0x0D03, &mut pskipr); // GL_PACK_SKIP_ROWS
    gi(0x0D04, &mut pskipx); // GL_PACK_SKIP_PIXELS
    gi(0x0D00, &mut pswap);  // GL_PACK_SWAP_BYTES
    ps(0x0D05, 1);
    ps(0x0D02, 0);
    ps(0x0D03, 0);
    ps(0x0D04, 0);
    ps(0x0D00, 0);
    gti(0x0DE1, 0, 0x1908, 0x1401, rgba.as_mut_ptr() as *mut c_void);
    ps(0x0D05, palign);
    ps(0x0D02, prow);
    ps(0x0D03, pskipr);
    ps(0x0D04, pskipx);
    ps(0x0D00, pswap);
    if ge() != 0 {
        restore_pbos();
        restore_tex();
        return None;
    }

    // Clamp MAX_LEVEL to 0 before replacing level 0 so no stale BC7 mip levels (1..3) are ever reachable.
    if tp_a != 0 {
        let tp: TexParameteri = std::mem::transmute(tp_a);
        tp(0x0DE1, 0x813C, 0); // GL_TEXTURE_BASE_LEVEL
        tp(0x0DE1, 0x813D, 0); // GL_TEXTURE_MAX_LEVEL
    }
    with_tight_unpack(gi, ps, || {
        ti(0x0DE1, 0, 0x8058, w, h, 0, 0x1908, 0x1401, rgba.as_ptr() as *const c_void);
    });
    let err = ge();
    restore_pbos();
    if err != 0 {
        restore_tex();
        return None;
    }

    // Rebuild a consistent RGBA8 mipmap chain so the texture never mixes RGBA8 level 0 with BC7 levels 1..3.
    let mut mips_ok = false;
    if up.mips {
        if tp_a != 0 {
            let tp: TexParameteri = std::mem::transmute(tp_a);
            tp(0x0DE1, 0x813D, 1000); // restore OpenGL default GL_TEXTURE_MAX_LEVEL
        }
        mips_ok = regen_mips(up);
        if !mips_ok && tp_a != 0 {
            let tp: TexParameteri = std::mem::transmute(tp_a);
            tp(0x0DE1, 0x813D, 0);
            tp(0x0DE1, 0x2801, 0x2601); // GL_LINEAR fallback
        }
    }
    restore_tex();

    let arc = Arc::new(png::Image { width: w as u32, height: h as u32, rgba });
    if let Ok(mut u) = UPGRADED.lock() {
        if let Some(e) = u.get_mut(&tex) {
            e.hd = Some(arc.clone());
            if up.mips && !mips_ok {
                e.mips = false;
            }
        }
    }
    if let Ok(mut d) = TEXDIM.lock() {
        d.insert(tex, (w, h, 0x8058));
    }
    log_verbose(&format!("hd: GPU-decoded BC7 tex={} ({}x{}) to RGBA8 for dynamic patch (mips={})", tex, w, h, if mips_ok { "regenerated" } else { "level0-only" }));
    Some(arc)
}

pub(super) unsafe fn anim_apply(tex: u32, want: Vec<crate::anim::Patch>) -> bool {
    let Some(up) = UPGRADED.lock().ok().and_then(|u| u.get(&tex).cloned()) else { return false };
    let rects = crate::anim::dirty(&up.drawn, &want);
    let store = |drawn: Vec<crate::anim::Patch>| {
        if let Ok(mut u) = UPGRADED.lock() {
            if let Some(e) = u.get_mut(&tex) {
                e.want = want.clone();
                e.drawn = drawn;
            }
        }
    };
    if rects.is_empty() {
        store(up.drawn.clone());
        return true;
    }
    let Some(hd) = ensure_hd_rgba(tex, &up) else { return false };
    let s = crate::anim::SCALE;
    let (gi_a, ps_a, ge_a) = (gl_fn("glGetIntegerv"), gl_fn("glPixelStorei"), gl_fn("glGetError"));
    if gi_a == 0 || ps_a == 0 || ge_a == 0 {
        return false;
    }
    let (gi, ps, ge): (GetIntegerv, PixelStorei, GetError) = (std::mem::transmute(gi_a), std::mem::transmute(ps_a), std::mem::transmute(ge_a));
    let sub: TexSubImage2D = match ORIG_SUB.load(Relaxed) {
        0 => std::mem::transmute(gl_fn("glTexSubImage2D")),
        a => std::mem::transmute(a),
    };
    let mut frames: Vec<(crate::anim::Patch, Arc<png::Image>)> = Vec::new();
    for p in &want {
        match anim_hd_frame(&p.bm, p.frame) {
            Some(i) => frames.push((p.clone(), i)),
            None => {
                log(&format!("anim: HD frame {}#{} gone: no redraw", p.bm, p.frame));
                return false;
            }
        }
    }
    let fr: Vec<(&crate::anim::Patch, u32, u32, &[u8])> = frames.iter().map(|(p, i)| (p, i.width, i.height, &i.rgba[..])).collect();
    while ge() != 0 {}
    for r in &rects {
        let Some((w, h, mut buf)) = crate::anim::compose_region(&hd.rgba, hd.width, hd.height, up.flip, s, *r, &fr) else {
            log(&format!("anim: composition failed on tex={} (background {}x{}, needs 2560x1920)", tex, hd.width, hd.height));
            return false;
        };
        let ty = if up.flip {
            crate::anim::flip_rgba(&mut buf, w, h);
            hd.height - (r.1 * s + h)
        } else {
            r.1 * s
        };
        with_tight_unpack(gi, ps, || sub(0x0DE1, 0, (r.0 * s) as i32, ty as i32, w as i32, h as i32, 0x1908, 0x1401, buf.as_ptr() as *const c_void));
    }
    let err = ge();
    let mips_ok = regen_mips(&up);
    if err != 0 || !mips_ok {
        log(&format!("anim: GL error {:#x} in the redraw on tex={} (mipmap ok={})", err, tex, mips_ok));
    }
    ANIM_REGIONS_N.fetch_add(rects.len() as u32, Relaxed);
    if let Ok(mut h) = ANIM_HINT.lock() {
        for p in &want {
            h.insert(p.bm.clone(), p.frame);
        }
    }
    store(want.clone());
    err == 0
}



// ---- standalone HD sprite (pipe of mo_0_ddtws, src/sprite.rs) ----
// Standalone sprite (e.g. pneumatic tube): 497x132 RGB565 texture reuploaded via glTexSubImage2D every frame
// and drawn with the patched background shader. Matched by MD5 (retrorbis_grim-sprite.tsv) -> upgraded to 1988x528.
// RGB8 with the HD frame (key 0xF81F per texel, as for the wide HD backgrounds). Unknown md5 = returns 640 as before.
pub(super) static SPRITE_T: OnceLock<crate::sprite::SpriteTable> = OnceLock::new();
pub(super) static SPRITE_ON: AtomicBool = AtomicBool::new(false);
pub(super) struct SpriteFrames {
    pub(super) w: u32,
    pub(super) h: u32,
    pub(super) rgb: Vec<Vec<u8>>,
}
pub(super) enum SpriteLoad {
    Loading,
    Ready(Arc<SpriteFrames>),
    /// (when, final): final = file missing or wrong; otherwise retry after SPRITE_RETRY_MS
    Failed(std::time::Instant, bool),
    /// too many unknown uploads while it was HD: off for the session (nothing flickers)
    Off,
}
pub(super) static SPRITE_CACHE: Mutex<BTreeMap<usize, SpriteLoad>> = Mutex::new(BTreeMap::new());
pub(super) struct SpriteShown {
    pub(super) set: usize,
    pub(super) frame: u32,
    pub(super) flip: bool,
    pub(super) ew: i32,
    pub(super) eh: i32,
    pub(super) eifmt: i32,
    /// Last tight 640-grid engine pixels (used to skip identical frames and restore 640 on fallback).
    pub(super) last: Vec<u8>,
}
pub(super) static SPRITE_TEX: Mutex<BTreeMap<u32, SpriteShown>> = Mutex::new(BTreeMap::new());
/// Last use timestamp per HD sprite set (for idle eviction).
pub(super) static SPRITE_USE: Mutex<BTreeMap<usize, std::time::Instant>> = Mutex::new(BTreeMap::new());
pub(super) fn sprite_used(set: usize) {
    if let Ok(mut m) = SPRITE_USE.lock() {
        m.insert(set, std::time::Instant::now());
    }
}
/// Prefetches HD sprite frames immediately upon entering a room in the sprite zone.
pub(super) fn sprite_zone_enter(room: &str) {
    if !SPRITE_ON.load(Relaxed) || !T_HD_IMAGES.load(Relaxed) || !ANIM_ON.load(Relaxed) || !hd_on() {
        return;
    }
    let Some(tab) = SPRITE_T.get() else { return };
    for (i, s) in tab.sets.iter().enumerate() {
        if !crate::sprite::zone_match(&s.bm, room) {
            continue;
        }
        let st = SPRITE_CACHE.lock().ok().map(|c| match c.get(&i) {
            Some(SpriteLoad::Ready(_)) => "already ready",
            Some(SpriteLoad::Loading) => "loading",
            Some(SpriteLoad::Off) => "off for this session",
            _ => "",
        });
        match st {
            Some("") => {
                log_verbose(&format!("sprite: preloading {} on entering zone {} (room {})", s.bm, crate::sprite::zone_of(room), room));
                sprite_preload(i);
            }
            Some(x) => {
                sprite_used(i);
                log_verbose(&format!("sprite: zone {} (room {}): HD frames of {} {}", crate::sprite::zone_of(room), room, s.bm, x));
            }
            None => {}
        }
    }
}
pub(super) static SPRITE_LAST_HIT: Mutex<Option<std::time::Instant>> = Mutex::new(None);
pub(super) static SPRITE_UNK: Mutex<BTreeMap<usize, u32>> = Mutex::new(BTreeMap::new());
pub(super) static SPRITE_HD_N: AtomicU32 = AtomicU32::new(0);
pub(super) static SPRITE_SAME_N: AtomicU32 = AtomicU32::new(0);
pub(super) static SPRITE_BACK_N: AtomicU32 = AtomicU32::new(0);
pub(super) static SPRITE_UNK_LOGGED: AtomicU32 = AtomicU32::new(0);
pub(super) static SPRITE_WAIT_LOGGED: AtomicU32 = AtomicU32::new(0);
pub(super) const SPRITE_RETRY_MS: u128 = 10_000;
/// unknown uploads tolerated on a texture that is already HD before switching the sprite off for the session
pub(super) const SPRITE_UNK_MAX: u32 = 3;
/// Idle timeout (ms) before evicting unused HD sprite frames.
pub(super) const SPRITE_IDLE_MS: u128 = 30_000;

/// Asynchronously decodes all HD frames of a sprite set (color-keyed RGB); ready only when complete.
/// never mixed HD and 640 frames in the same animation.
pub(super) fn sprite_preload(set: usize) {
    let Some(tab) = SPRITE_T.get() else { return };
    let Some(s) = tab.sets.get(set).cloned() else { return };
    let Some(ix) = index() else { return };
    {
        let Ok(mut c) = SPRITE_CACHE.lock() else { return };
        match c.get(&set) {
            Some(SpriteLoad::Loading) | Some(SpriteLoad::Ready(_)) | Some(SpriteLoad::Off) => return,
            Some(SpriteLoad::Failed(t, def)) if *def || t.elapsed().as_millis() < SPRITE_RETRY_MS => return,
            _ => {}
        }
        let (free, largest) = mem_sample(1000);
        if crate::snm::mem_level(free, largest, SNM_BIG.load(Relaxed)) != 0 {
            c.insert(set, SpriteLoad::Failed(std::time::Instant::now(), false));
            log(&format!("sprite: {} stays 640 for now: low memory (free {} MB, block {} MB); retrying in {} s", s.bm, free, largest, SPRITE_RETRY_MS / 1000));
            return;
        }
        c.insert(set, SpriteLoad::Loading);
    }
    let paths: Vec<Option<String>> = (0..s.count).map(|k| ix.lookup(&crate::sprite::hd_name(&s.bm, k)).map(|p| p.to_string())).collect();
    let spawned = std::thread::Builder::new().name("retrorbis-sprite".into()).spawn(move || {
        let t0 = std::time::Instant::now();
        let r = (|| -> Result<(SpriteFrames, usize, usize), String> {
            let mut v = Vec::with_capacity(paths.len());
            let (mut keys, mut moved) = (0usize, 0usize);
            for (k, p) in paths.into_iter().enumerate() {
                let p = p.ok_or_else(|| format!("{} missing in the mod", crate::sprite::hd_name(&s.bm, k as u32)))?;
                let im = png::decode(&std::fs::read(&p).map_err(|e| format!("reading {}: {}", p, e))?)?;
                if !crate::sprite::hd_dims_ok(&s, im.width, im.height) {
                    return Err(format!("{} is {}x{}, expected {}x{}", p, im.width, im.height, s.w * crate::sprite::SCALE, s.h * crate::sprite::SCALE));
                }
                let (rgb, kk, mm) = crate::sprite::bake_rgb(&im.rgba, im.width, im.height).ok_or_else(|| format!("{}: incomplete RGBA data", p))?;
                keys += kk;
                moved += mm;
                v.push(rgb);
            }
            Ok((SpriteFrames { w: s.w * crate::sprite::SCALE, h: s.h * crate::sprite::SCALE, rgb: v }, keys, moved))
        })();
        let ms = t0.elapsed().as_millis();
        match r {
            Ok((f, keys, moved)) => {
                log_verbose(&format!("sprite: {} ready: {} HD frames {}x{} RGB with key ({} MB, {} ms; key pixels {}, colours moved off the key {})", s.bm, f.rgb.len(), f.w, f.h, crate::sprite::set_bytes(&s) >> 20, ms, keys, moved));
                if let Ok(mut c) = SPRITE_CACHE.lock() {
                    if matches!(c.get(&set), Some(SpriteLoad::Loading)) {
                        c.insert(set, SpriteLoad::Ready(Arc::new(f)));
                        sprite_used(set); // ready = used now (before: `never seen` = releasable immediately)
                    }
                }
            }
            Err(e) => {
                let def = !e.contains("reading");
                log(&format!("sprite: {} stays 640: {} ({} ms){}", s.bm, e, ms, if def { "" } else { "; retrying later" }));
                if let Ok(mut c) = SPRITE_CACHE.lock() {
                    c.insert(set, SpriteLoad::Failed(std::time::Instant::now(), def));
                }
            }
        }
    });
    if spawned.is_err() {
        if let Ok(mut c) = SPRITE_CACHE.lock() {
            c.insert(set, SpriteLoad::Failed(std::time::Instant::now(), false));
        }
    }
}

/// Evicts HD sprite sets idle longer than max_idle_ms (unless actively bound). Returns evicted count.
pub(super) fn sprite_idle_drop(max_idle_ms: u128) -> usize {
    let in_use: Vec<usize> = match SPRITE_TEX.try_lock() {
        Ok(m) => m.values().map(|e| e.set).collect(),
        Err(_) => return 0,
    };
    // Check per-set idle expiry since last use (crate::sprite::idle_expired).
    let uses: BTreeMap<usize, u128> = match SPRITE_USE.try_lock() {
        Ok(m) => m.iter().map(|(k, t)| (*k, t.elapsed().as_millis())).collect(),
        Err(_) => return 0,
    };
    let dropped: Vec<SpriteLoad> = {
        let Ok(mut c) = SPRITE_CACHE.lock() else { return 0 };
        let ks: Vec<usize> = c
            .iter()
            .filter(|(k, v)| matches!(v, SpriteLoad::Ready(_)) && crate::sprite::idle_expired(uses.get(k).copied(), in_use.contains(k), max_idle_ms))
            .map(|(k, _)| *k)
            .collect();
        ks.iter().filter_map(|k| c.remove(k)).collect()
    };
    let n = dropped.len();
    drop(dropped);
    if n > 0 {
        log_verbose(&format!("sprite: released the HD frames of {} sprites unused for {} s", n, max_idle_ms / 1000));
    }
    n
}

/// Restores a sprite texture back to 640-grid engine dimensions while preserving engine unpack state.
pub(super) unsafe fn sprite_back(tex: u32, sh: &SpriteShown, px: *const c_void, fmt: u32, ty: u32, orig_img: TexImage2D, why: &str) {
    orig_img(0x0DE1, 0, sh.eifmt, sh.ew, sh.eh, 0, fmt, ty, px);
    if let Ok(mut d) = TEXDIM.lock() {
        d.insert(tex, (sh.ew, sh.eh, sh.eifmt));
    }
    let n = SPRITE_BACK_N.fetch_add(1, Relaxed) + 1;
    if n <= 20 || n % 200 == 0 {
        let bm = SPRITE_T.get().and_then(|t| t.sets.get(sh.set)).map(|s| s.bm.as_str()).unwrap_or("?");
        log_verbose(&format!("sprite: tex={} {} (last HD #{}{}) back to {}x{} ({}; {} returns so far)", tex, bm, sh.frame, if sh.flip { " flipped" } else { "" }, sh.ew, sh.eh, why, n));
    }
}

/// Handles non-640x480 sprite texture uploads. Returns true if handled (caller skips original GL call).
pub(super) unsafe fn sprite_upload(is_image: bool, t: i32, level: i32, x: i32, y: i32, w: i32, h: i32, ifmt: i32, fmt: u32, ty: u32, px: *const c_void, tex: u32, gi: GetIntegerv, ps: PixelStorei, orig_img: TexImage2D) -> bool {
    if t != 0x0DE1 || level != 0 || tex == 0 {
        return false;
    }
    let shown = SPRITE_TEX.lock().map(|mut m| m.remove(&tex)).unwrap_or(None);
    if !SPRITE_ON.load(Relaxed) && shown.is_none() {
        return false;
    }
    let Some(tab) = SPRITE_T.get() else {
        if let Some(sh) = shown {
            if let Ok(mut m) = SPRITE_TEX.lock() {
                m.insert(tex, sh);
            }
        }
        return false;
    };
    let edims = if is_image { Some((w, h, ifmt)) } else { shown.as_ref().map(|s| (s.ew, s.eh, s.eifmt)).or_else(|| TEXDIM.lock().ok().and_then(|d| d.get(&tex).cloned())) };
    // Fast filter before querying GL: most uploads (fonts, cursors, HUD) exit immediately here.
    let quick = fmt == 0x1907 && ty == 0x8363 && !px.is_null() && x == 0 && y == 0 && tab.has_size(w, h) && edims.map(|(ew, eh, _)| ew == w && eh == h).unwrap_or(false);
    let (mut pbo, mut rl, mut sp, mut sr, mut al) = (0i32, 0i32, 0i32, 0i32, 4i32);
    if quick || shown.is_some() {
        gi(0x88EF, &mut pbo);
        gi(0x0CF2, &mut rl);
        gi(0x0CF4, &mut sp);
        gi(0x0CF3, &mut sr);
        gi(0x0CF5, &mut al);
    }
    let candidate = quick && pbo == 0 && sp == 0 && sr == 0;
    if !candidate {
        if let Some(sh) = shown {
            if !is_image && pbo != 0 {
                // If a PBO is bound, client pointers would be treated as offsets; let the engine handle it.
                log(&format!("sprite: tex={} upload with PBO {} on an HD texture: left to the engine", tex, pbo));
            } else if !is_image {
                // Engine writes different dimensions/format to a texture it thinks is 640-grid: restore 640 first,
                // then let the engine upload proceed normally.
                with_tight_unpack(gi, ps, || orig_img(0x0DE1, 0, sh.eifmt, sh.ew, sh.eh, 0, 0x1907, 0x8363, sh.last.as_ptr() as *const c_void));
                if let Ok(mut d) = TEXDIM.lock() {
                    d.insert(tex, (sh.ew, sh.eh, sh.eifmt));
                }
                SPRITE_BACK_N.fetch_add(1, Relaxed);
                log(&format!("sprite: tex={} different upload {}x{} at ({},{}) fmt={:#x} type={:#x}: back to {}x{} and left to the engine", tex, w, h, x, y, fmt, ty, sh.ew, sh.eh));
            }
            // Engine glTexImage2D reallocates the texture itself.
        }
        return false;
    }
    let stride = crate::sprite::row_stride(w as u32, 2, rl, al);
    let src = std::slice::from_raw_parts(px as *const u8, crate::sprite::src_len(w as u32, h as u32, 2, stride));
    let Some(tight) = crate::sprite::tight_rows(src, w as u32, h as u32, 2, stride) else {
        if let Some(sh) = shown {
            sprite_back(tex, &sh, px, fmt, ty, orig_img, "data not readable");
            return true;
        }
        return false;
    };
    let allowed = hd_on() && ANIM_ON.load(Relaxed) && SPRITE_ON.load(Relaxed);
    // Same frame already displayed in HD: skip MD5 and upload.
    if let Some(sh) = shown.as_ref() {
        if allowed && sh.last == tight {
            SPRITE_SAME_N.fetch_add(1, Relaxed);
            if let Ok(mut g) = SPRITE_LAST_HIT.lock() {
                *g = Some(std::time::Instant::now());
            }
            sprite_used(sh.set);
            if let Ok(mut m) = SPRITE_TEX.lock() {
                m.insert(tex, shown.unwrap());
            }
            return true;
        }
    }
    let md5 = crate::md5_of(&tight);
    let hit = tab.lookup(&md5);
    let (ew, eh, eifmt) = edims.unwrap_or((w, h, 0x1907));
    if let (Some(hit), true) = (hit, allowed) {
        if let Ok(mut g) = SPRITE_LAST_HIT.lock() {
            *g = Some(std::time::Instant::now());
        }
        sprite_used(hit.set);
        let st = SPRITE_CACHE.lock().ok().map(|c| match c.get(&hit.set) {
            Some(SpriteLoad::Ready(f)) => (Some(f.clone()), false),
            Some(SpriteLoad::Off) => (None, true),
            _ => (None, false),
        });
        let (frames, off) = st.unwrap_or((None, true));
        if frames.is_none() && !off {
            sprite_preload(hit.set);
            if SPRITE_WAIT_LOGGED.fetch_add(1, Relaxed) < 3 {
                log_verbose(&format!("sprite: tex={} {} #{} recognised (md5={}), HD frames not ready yet: stays 640 for now", tex, tab.sets[hit.set].bm, hit.frame, md5));
            }
        }
        if let Some(f) = frames.filter(|f| (hit.frame as usize) < f.rgb.len()) {
            let ge_a = gl_fn("glGetError");
            if ge_a != 0 {
                let ge: GetError = std::mem::transmute(ge_a);
                let data = &f.rgb[hit.frame as usize];
                let flipped;
                let ptr = if hit.flip {
                    flipped = crate::sprite::flip_rows(data, f.w as usize * 3, f.h as usize);
                    flipped.as_ptr()
                } else {
                    data.as_ptr()
                };
                while ge() != 0 {}
                let same = TEXDIM.lock().ok().and_then(|d| d.get(&tex).cloned()) == Some((f.w as i32, f.h as i32, 0x8051)) && shown.is_some();
                let sub_ptr = ORIG_SUB.load(Relaxed);
                let mut ok = false;
                if same && sub_ptr != 0 {
                    let sub: TexSubImage2D = std::mem::transmute(sub_ptr);
                    with_tight_unpack(gi, ps, || sub(0x0DE1, 0, 0, 0, f.w as i32, f.h as i32, 0x1907, 0x1401, ptr as *const c_void));
                    ok = ge() == 0;
                    while ge() != 0 {}
                }
                if !ok {
                    with_tight_unpack(gi, ps, || orig_img(0x0DE1, 0, 0x8051, f.w as i32, f.h as i32, 0, 0x1907, 0x1401, ptr as *const c_void));
                    let err = ge();
                    ok = err == 0;
                    if !ok {
                        while ge() != 0 {}
                        log(&format!("sprite: HD load of {} #{} on tex={} failed, GL error {:#x}: stays 640", tab.sets[hit.set].bm, hit.frame, tex, err));
                    }
                }
                if ok {
                    if let Ok(mut d) = TEXDIM.lock() {
                        d.insert(tex, (f.w as i32, f.h as i32, 0x8051));
                    }
                    if let Ok(mut m) = SPRITE_TEX.lock() {
                        m.insert(tex, SpriteShown { set: hit.set, frame: hit.frame, flip: hit.flip, ew, eh, eifmt, last: tight });
                    }
                    let n = SPRITE_HD_N.fetch_add(1, Relaxed) + 1;
                    if n <= 5 || n % 500 == 0 {
                        log_verbose(&format!("sprite: tex={} {} #{} in HD {}x{}{} (md5={}; {} HD frames so far, {} identical reloads skipped)", tex, tab.sets[hit.set].bm, hit.frame, f.w, f.h, if hit.flip { " flipped" } else { "" }, md5, n, SPRITE_SAME_N.load(Relaxed)));
                    }
                    return true;
                }
                // On GL error, reload the engine 640-grid data so the texture is never left inconsistent.
                let sh = SpriteShown { set: hit.set, frame: hit.frame, flip: hit.flip, ew, eh, eifmt, last: Vec::new() };
                sprite_back(tex, &sh, px, fmt, ty, orig_img, "GL error");
                if let Ok(mut c) = SPRITE_CACHE.lock() {
                    c.insert(hit.set, SpriteLoad::Off);
                }
                return true;
            }
        }
    } else if hit.is_none() {
        if SPRITE_UNK_LOGGED.fetch_add(1, Relaxed) < 20 {
            log_verbose(&format!("sprite: tex={} {}x{} RGB565 md5={} not in the table (alignment {}, stride {}){}", tex, w, h, md5, al, stride, if shown.is_some() { ": was HD" } else { "" }));
        }
        if let Some(sh) = shown.as_ref() {
            if !is_image {
                let n = SPRITE_UNK.lock().map(|mut m| {
                    let e = m.entry(sh.set).or_insert(0);
                    *e += 1;
                    *e
                }).unwrap_or(SPRITE_UNK_MAX);
                if n >= SPRITE_UNK_MAX {
                    if let Ok(mut c) = SPRITE_CACHE.lock() {
                        c.insert(sh.set, SpriteLoad::Off);
                    }
                    log(&format!("sprite: {} off for this session: {} unknown uploads while HD (stays 640, no flashing)", tab.sets[sh.set].bm, n));
                }
            }
        }
    }
    // Not served in HD: if previously HD, restore 640 with this upload; otherwise pass through.
    if let Some(sh) = shown {
        if is_image {
            return false;
        }
        sprite_back(tex, &sh, px, fmt, ty, orig_img, if hit.is_some() { "HD off or not ready" } else { "frame not in the table" });
        return true;
    }
    false
}

/// Returns true if the upload was handled (caller skips the original GL call).
pub(super) unsafe fn handle_upload(is_image: bool, t: i32, level: i32, x: i32, y: i32, w: i32, h: i32, ifmt: i32, fmt: u32, ty: u32, px: *const c_void, orig_img: TexImage2D) -> bool {
    if is_image {
        matlog_upload(t, level, w, h, ifmt);
    }
    let Some(st) = STATE.get() else { return false };
    let name = if is_image { "glTexImage2D" } else { "glTexSubImage2D" };
    let gi_a = gl_fn("glGetIntegerv");
    let ps_a = gl_fn("glPixelStorei");
    if gi_a == 0 || ps_a == 0 {
        return false;
    }
    let gi: GetIntegerv = std::mem::transmute(gi_a);
    let ps: PixelStorei = std::mem::transmute(ps_a);
    let mut tex = 0i32;
    if t == 0x0DE1 {
        gi(0x8069, &mut tex); // GL_TEXTURE_BINDING_2D (respects the active unit)
    }
    let tex = tex as u32;
    film_upload(is_image, t, level, w, h, fmt, ty, tex); // only log
    if is_image && t == 0x0DE1 && level == 0 {
        let mut new96 = false;
        if let Ok(mut d) = TEXDIM.lock() {
            let prev = d.insert(tex, (w, h, ifmt));
            new96 = (w, h) == (96, 96) && !matches!(prev, Some((96, 96, _)));
        }
        // Crosshair cursor is the 9th 96x96 texture created (ID varies across runs).
        if new96 {
            let n = WIDE_TEX96_N.fetch_add(1, Relaxed) + 1;
            if crate::wide::is_crosshair_order(n) {
                WIDE_CROSSHAIR_TEX.store(tex, Relaxed);
            }
            if n <= 16 {
                log_verbose(&format!("16:9: texture 96x96 n.{} = tex {}{}", n, tex, if crate::wide::is_crosshair_order(n) { " (crosshair, by creation order)" } else { "" }));
            }
        }
    }
    let is_bg = t == 0x0DE1 && level == 0 && w == 640 && h == 480 && fmt == 0x1907 && ty == 0x8363;
    if !is_bg {
        if T_DIAG.load(Relaxed) {
            if diag::is_zbm_upload(t, level, w, h, fmt, ty) && (is_image || (x == 0 && y == 0)) {
                let mut md5 = "(no data)".to_string();
                if !px.is_null() {
                    let (mut pbo, mut rl) = (0i32, 0i32);
                    gi(0x88EF, &mut pbo);
                    gi(0x0CF2, &mut rl);
                    md5 = if pbo == 0 && (rl == 0 || rl == 640) {
                        crate::md5_of(std::slice::from_raw_parts(px as *const u8, 640 * 480 * 2))
                    } else {
                        "(non-standard unpack)".to_string()
                    };
                }
                dg_zbm_upload(name, tex, ifmt, &md5);
            } else if !is_image && tex != 0 && tex == DG_ZBM_TEX.load(Relaxed) {
                if ZT_SUBLOG.fetch_add(1, Relaxed) < 200 {
                    log(&format!("diag: PARTIAL zbm upload f{} tex={} {}x{} at ({},{}) fmt={:#x} type={:#x} last .zbm opened={}", FRAME.load(Relaxed), tex, w, h, x, y, fmt, ty, DG_ZBM_NAME.lock().map(|n| n.clone()).unwrap_or_default()));
                }
                zt_zbm_upload("partial zbm upload");
            } else if is_image && t == 0x0DE1 && level == 0 && diag::interesting(ifmt) && DG_TEXLOG.fetch_add(1, Relaxed) < 300 {
                log(&format!("diag: depth texture tex={} {}x{} ifmt={:#x} ({}) intercepted {} (fmt={:#x} type={:#x}, data={})", tex, w, h, ifmt, diag::ifmt_name(ifmt), name, fmt, ty, if px.is_null() { "no" } else { "yes" }));
            }
        }
        if st.cfg.observe && (w >= 64 || h >= 64) && OTHER_LOGGED.fetch_add(1, Relaxed) < st.cfg.max_other_tex_log {
            log_verbose(&format!("tex: {} target={:#x} tex={} level={} {}x{} fmt={:#x} type={:#x}{}", name, t, tex, level, w, h, fmt, ty, if is_image { format!(" ifmt={:#x}", ifmt) } else { String::new() }));
        }
        if t == 0x0DE1 && level == 0 && is_image {
            if let Ok(mut m) = SNM_TEX.lock() {
                m.remove(&tex); // Engine reallocated the movie texture; release our tracking.
            }
        }
        if t == 0x0DE1 && level == 0 {
            if let Ok(mut u) = UPGRADED.lock() {
                if u.contains_key(&tex) {
                    if is_image {
                        if let Some(up) = u.remove(&tex) {
                            restore_up(&up); // Engine reallocated the texture; restore filters.
                        }
                    } else {
                        log(&format!("hd: WARNING partial update {}x{} at ({},{}) on tex={} already HD (not handled)", w, h, x, y, tex));
                    }
                }
            }
        }
        // standalone sprite (pipe of mo_0_ddtws) recognised by md5; unknown = as before
        if sprite_upload(is_image, t, level, x, y, w, h, ifmt, fmt, ty, px, tex, gi, ps, orig_img) {
            return true;
        }
        return false;
    }
    let max = st.cfg.max_tex_log;
    if px.is_null() {
        log_bg(&format!("tex: {} 640x480 RGB565 without data (allocation) tex={}", name, tex), max);
        if let Ok(mut u) = UPGRADED.lock() {
            u.remove(&tex);
        }
        if let Ok(mut m) = SNM_TEX.lock() {
            m.remove(&tex);
        }
        return false;
    }
    if !is_image && (x != 0 || y != 0) {
        log_bg(&format!("tex: {} 640x480 RGB565 at ({},{}) tex={}: partial, ignored", name, x, y, tex), max);
        return false;
    }
    let (mut pbo, mut rl, mut sp, mut sr) = (0i32, 0i32, 0i32, 0i32);
    gi(0x88EF, &mut pbo);
    gi(0x0CF2, &mut rl);
    gi(0x0CF4, &mut sp);
    gi(0x0CF3, &mut sr);
    if pbo != 0 || (rl != 0 && rl != 640) || sp != 0 || sr != 0 {
        log_bg(&format!("tex: {} 640x480 RGB565 tex={}: non-standard unpack (pbo={} rowlen={} skip={},{}), ignored", name, tex, pbo, rl, sp, sr), max);
        return false;
    }
    let data = std::slice::from_raw_parts(px as *const u8, 640 * 480 * 2);
    // Engine reuploads the same 640x480 movie frame every render frame (120 Hz for 15 fps video):
    // if bytes match the last recognized frame and the texture still holds it, skip MD5 and lookup.
    if !AB_ORIG.load(Relaxed) && hd_on() && SNM_ON.load(Relaxed) {
        let key = SNM_TEX.lock().ok().and_then(|m| m.get(&tex).cloned());
        if let Some(key) = key {
            let same = SNM_LAST_DATA.lock().ok().map(|g| g.as_ref().map(|(t, d, k)| *t == tex && *k == key && d.as_slice() == data).unwrap_or(false)).unwrap_or(false);
            if same {
                SNM_REUSE_N.fetch_add(1, Relaxed);
                pf_add(12, 1);
                return true;
            }
        }
    }
    let md5 = crate::md5_of(data);
    // (lighthouse, Rubacava bridge): same content reloaded onto the texture that is already HD = nothing to redo
    if !AB_ORIG.load(Relaxed) && hd_on() && LAST_UP_MD5.lock().map(|m| m.get(&tex).map(|v| *v == md5).unwrap_or(false)).unwrap_or(false)
        && UPGRADED.lock().map(|u| u.get(&tex).map(|e| e.hd.is_some() && !e.shown_orig).unwrap_or(false)).unwrap_or(false)
    {
        let n = SAME_SKIPS.fetch_add(1, Relaxed) + 1;
        if n <= 3 || n % 1000 == 0 {
            log_verbose(&format!("hd: tex={} same content already in HD: upload skipped ({} so far)", tex, n));
        }
        return true;
    }
    if let Ok(mut m) = LAST_UP_MD5.lock() {
        m.remove(&tex);
    }
    // Previous frame hold is valid only if nothing else modified this texture in between.
    pf_add(6, 1);
    let hp = HOLD_PREV.lock().ok().and_then(|mut m| m.remove(&tex));
    if let Ok(mut c) = HOLD_CUR.lock() {
        *c = Some((tex, hp));
    }
    let mut found = st.bg.lookup(&md5).map(|(s, f)| (s.to_string(), f));
    // frame outside the table = background + door/elevator .bm? (only with HD on and anim_hd)
    let mut anim: Option<Vec<crate::anim::Patch>> = None;
    if found.is_none() && T_HD_IMAGES.load(Relaxed) && ANIM_ON.load(Relaxed) {
        if let Some((bg, fl, p, how)) = anim_explain(tex, data, &md5) {
            let n = ANIM_FRAMES_N.fetch_add(1, Relaxed) + 1;
            // Log first 40, first occurrence of each background+.bm pair, then every 200th.
            let combo = format!("{}|{}", bg, p.iter().map(|q| q.bm.as_str()).collect::<Vec<_>>().join("+"));
            let new_combo = ANIM_COMBOS.lock().map(|mut c| c.insert(combo)).unwrap_or(false);
            if n <= 40 || new_combo || n % 200 == 0 {
                log_verbose(&format!("anim: tex={} md5={} = {} + {} ({}; {} frames resolved so far)", tex, md5, bg, p.iter().map(|q| format!("{}#{}", q.bm, q.frame)).collect::<Vec<_>>().join(" + "), how, n));
            }
            found = Some((bg, fl));
            anim = Some(p);
        }
    }
    // Check if upload is an .snm movie frame (full 640x480 or non-0xF0F0 crop).
    let mut snm_hit: Option<crate::snm::Hit> = None;
    if found.is_none() && anim.is_none() {
        if let Some(t) = SNM_T.get() {
            let log_all = SNM_LOG_ALL.load(Relaxed);
            if (SNM_ON.load(Relaxed) && !t.is_empty()) || log_all {
                let px16 = crate::anim::u16s(data);
                let ctx = snm_ctx(t);
                snm_hit = crate::snm::recognise_ctx(t, &px16, &md5, crate::md5_of, &ctx);
                if SNM_ON.load(Relaxed) {
                    match &snm_hit {
                        Some(h) => {
                            let first = t.by_md5.get(&h.key).map(|e| e.frame != h.e.frame || e.video != h.e.video).unwrap_or(false);
                            snm_cov(&h.e.video, |c| {
                                c.recognised += 1;
                                if first {
                                    c.dup_moved += 1;
                                }
                            });
                            // Track the active movie texture for unknown-frame dump filtering.
                            if let Ok(mut ft) = SNM_FILM_TEX.lock() {
                                *ft = Some((h.e.video.clone(), tex));
                            }
                        }
                        None => {
                            // Unlisted frame while the open .snm video is decoding.
                            if let Some(v) = ctx.open_video.as_ref().filter(|v| SNM_PLAY.lock().ok().map(|g| g.as_ref().map(|p| &p.video == *v).unwrap_or(false)).unwrap_or(false)) {
                                snm_cov(v, |c| c.unknown += 1);
                            }
                        }
                    }
                }
                if log_all {
                    snm_log_md5(tex, &md5, &px16, snm_hit.as_ref());
                }
            }
        }
    }
    let unk_n = unk_track(found.is_some() || snm_hit.is_some(), tex, &md5);
    // A/B original mode: let the game upload its own pixels while keeping HD metadata updated.
    if AB_ORIG.load(Relaxed) {
        if let Ok(mut u) = UPGRADED.lock() {
            if let Some(e) = u.get_mut(&tex) {
                if e.shown_orig {
                    match &found {
                        Some((s, fl)) => {
                            let changed = e.stem != *s || e.flip != *fl;
                            if changed {
                                e.stem = s.clone();
                                e.flip = *fl;
                                e.hd = None;
                                e.drawn.clear();
                            }
                            // Keep the clean background as the original reference during animations.
                            if anim.is_none() || changed {
                                e.orig = Some(Arc::new(data.to_vec()));
                                e.orig_clean = anim.is_none();
                                e.orig_patches = anim.clone().unwrap_or_default();
                            }
                            e.want = anim.clone().unwrap_or_default();
                        }
                        None => {
                            e.stem.clear();
                            e.hd = None;
                        }
                    }
                    return false;
                }
            }
        }
    }
    // for the tour, last 640x480 upload of the recognised or unknown (to the table) background (counter + state)
    if found.is_some() {
        TP_HD_UNK.store(false, Relaxed);
        TP_HD_EVT.fetch_add(1, Relaxed);
    } else if snm_hit.is_none() {
        TP_HD_UNK.store(true, Relaxed);
        TP_HD_EVT.fetch_add(1, Relaxed);
    }
    let first = SEEN_HASH.lock().map(|mut s| s.insert(md5.clone())).unwrap_or(false);
    if first && (found.is_some() || unk_n <= 2) {
        let recent = RECENT_BM.lock().map(|r| r.join(",")).unwrap_or_default();
        log_bg(
            &format!(
                "hd: candidate texture {} tex={} 640x480 RGB565 md5={} -> {} (recent .bm opened: {})",
                name,
                tex,
                md5,
                match &found {
                    Some((s, f)) => format!("{}{}{}", if anim.is_some() { "HD animation on background " } else { "background " }, s, if *f { " (rows flipped)" } else { "" }),
                    None => match &snm_hit {
                        Some(h) => format!(".snm movie {} #{} (table retrorbis_grim-snm.tsv)", h.e.video, h.e.frame),
                        None => "unknown to the table".to_string(),
                    },
                },
                recent
            ),
            max,
        );
    }
    if let Some(h) = &snm_hit {
        if hd_on() && SNM_ON.load(Relaxed) && snm_apply(tex, h, orig_img, gi, ps) {
            if let Ok(mut m) = SNM_HIT_AT.lock() {
                m.insert(tex, (h.clone(), std::time::Instant::now()));
            }
            // remember the bytes of this frame for the repeated ones
            let k2 = SNM_TEX.lock().ok().and_then(|m| m.get(&tex).cloned()).filter(|_| !SNM_HELD.load(Relaxed));
            if let (Some(k2), Ok(mut g)) = (k2, SNM_LAST_DATA.lock()) {
                match g.as_mut() {
                    Some((t, d, k)) => {
                        *t = tex;
                        d.clear();
                        d.extend_from_slice(data);
                        *k = k2;
                    }
                    None => *g = Some((tex, data.to_vec(), k2)),
                }
            }
            return true;
        }
    }
    let mut replaced = false;
    let found_stem = found.as_ref().map(|f| f.0.clone());
    // alias with 640 zone (empty for clean backgrounds and for .bm composites)
    let zones640: Vec<(u32, u32, u32, u32)> = if anim.is_none() { st.bg.zones(&md5).to_vec() } else { Vec::new() };
    if hd_on() {
        if let Some((stem, flip)) = found {
            // prefer BC7 .dds direct GPU upload when available (non-flipped clean background); automatic PNG fallback.
            // Animation composites use the same BC7 path, unless this texture already holds this room's HD base.
            // An explained animation frame also ignores the 640 hold, so it can re-apply the HD base.
            let already_hd = UPGRADED.lock().ok().map(|u| u.get(&tex).map(|e| e.stem == stem && !e.flip).unwrap_or(false)).unwrap_or(false);
            let dds_allowed = if anim.is_some() { !already_hd } else { !sticky_640(tex) };
            // A recognised animation frame on a texture that already holds this room's BC7 base reuses it:
            // no upload, the held zone is restored and the HD door frames are composited afterwards.
            let dds_reuse = anim.is_some() && !flip && UPGRADED.lock().ok().map(|u| u.get(&tex).map(|e| e.stem == stem && !e.flip && e.hd.is_none()).unwrap_or(false)).unwrap_or(false);
            if dds_reuse {
                if UPGRADED.lock().ok().and_then(|u| u.get(&tex).map(|e| e.held.is_some())).unwrap_or(false) {
                    hold_apply(tex, data, true, false);
                }
                replaced = true;
                log_bg(&format!("hd: tex={} md5={} reuses the BC7 base of {} for an animation frame", tex, md5, stem), max);
            }
            if !replaced && dds_allowed && !flip && zones640.is_empty() {
                if let Some(dds) = get_hd_dds(&stem) {
                    let cti_a = real_gl("glCompressedTexImage2D");
                    let ge_a = gl_fn("glGetError");
                    if cti_a != 0 && ge_a != 0 {
                        let cti: CompressedTexImage2D = std::mem::transmute(cti_a);
                        let ge: GetError = std::mem::transmute(ge_a);
                        let tpa = gl_fn("glTexParameteri");
                        let gtp = gl_fn("glGetTexParameteriv");
                        let prev_filters = UPGRADED.lock().ok().and_then(|u| u.get(&tex).filter(|p| p.mips).map(|p| (p.min, p.mag)));
                        let mut up = Up { stem: stem.clone(), min: -1, mag: -1, flip: false, hd: None, orig: Some(Arc::new(data.to_vec())), orig_clean: anim.is_none(), orig_patches: anim.clone().unwrap_or_default(), zone640: Vec::new(), ..Default::default() };
                        if tpa != 0 && gtp != 0 {
                            let g: GetTexParameteriv = std::mem::transmute(gtp);
                            g(0x0DE1, 0x2801, &mut up.min);
                            g(0x0DE1, 0x2800, &mut up.mag);
                            if let Some((a, b)) = prev_filters { up.min = a; up.mag = b; }
                        }
                        let gi_a = gl_fn("glGetIntegerv");
                        let bb_a = real_gl("glBindBuffer");
                        let mut prev_pbo = 0i32;
                        if gi_a != 0 && bb_a != 0 {
                            let gi: GetIntegerv = std::mem::transmute(gi_a);
                            let bb: BindBuffer = std::mem::transmute(bb_a);
                            gi(0x88EF, &mut prev_pbo); // GL_PIXEL_UNPACK_BUFFER_BINDING
                            if prev_pbo != 0 { bb(0x88EC, 0); }
                        }
                        while ge() != 0 {}
                        if tpa != 0 {
                            let tp: TexParameteri = std::mem::transmute(tpa);
                            tp(0x0DE1, 0x813C, 0); // GL_TEXTURE_BASE_LEVEL
                            tp(0x0DE1, 0x813D, (dds.mips.len().saturating_sub(1)) as i32); // GL_TEXTURE_MAX_LEVEL
                        }
                        with_tight_unpack(gi, ps, || {
                            for (lvl, mip) in dds.mips.iter().enumerate() {
                                cti(0x0DE1, lvl as i32, dds.gl_internal_format, mip.width as i32, mip.height as i32, 0, mip.data.len() as i32, mip.data.as_ptr() as *const c_void);
                            }
                        });
                        let err = ge();
                        if prev_pbo != 0 && bb_a != 0 {
                            let bb: BindBuffer = std::mem::transmute(bb_a);
                            bb(0x88EC, prev_pbo as u32);
                        }
                        if err == 0 {
                            if tpa != 0 {
                                let tp: TexParameteri = std::mem::transmute(tpa);
                                if dds.mips.len() > 1 {
                                    tp(0x0DE1, 0x2801, 0x2703); // GL_LINEAR_MIPMAP_LINEAR
                                    tp(0x0DE1, 0x2800, 0x2601); // GL_LINEAR
                                    up.mips = true;
                                } else {
                                    tp(0x0DE1, 0x2801, 0x2601); // GL_LINEAR
                                    tp(0x0DE1, 0x2800, 0x2601); // GL_LINEAR
                                }
                            }
                            if let Ok(mut d) = TEXDIM.lock() {
                                d.insert(tex, (dds.width as i32, dds.height as i32, dds.gl_internal_format as i32));
                            }
                            if let Ok(mut u) = UPGRADED.lock() {
                                u.insert(tex, up);
                            }
                            if first {
                                log_verbose(&format!("hd: replaced {} tex={} with BC7 DDS {}x{} ({} mips, intercepted {})", stem, tex, dds.width, dds.height, dds.mips.len(), name));
                            }
                            replaced = true;
                        } else {
                            log(&format!("hd: BC7 DDS upload failed on {} tex={} (GL error {:#x}), falling back to PNG", stem, tex, err));
                        }
                    }
                }
            }
            if !replaced {
            if let Some(img) = (!sticky_640(tex)).then(|| get_hd(&stem)).flatten() {
                let reused = same_hd_reuse(tex, &stem, flip, &img) == Some(true);
                if reused && UPGRADED.lock().ok().and_then(|u| u.get(&tex).map(|e| e.held.is_some())).unwrap_or(false) {
                    hold_apply(tex, data, true, false); // Held region: restore clean HD.
                }
                if reused {
                    replaced = true;
                    if anim.is_none() {
                        if let Ok(mut u) = UPGRADED.lock() {
                            if let Some(e) = u.get_mut(&tex) {
                                e.orig = Some(Arc::new(data.to_vec()));
                                e.orig_clean = true;
                                e.orig_patches.clear();
                                e.zone640 = zones640.clone();
                            }
                        }
                    }
                }
                let prev_filters = UPGRADED.lock().ok().and_then(|u| u.get(&tex).filter(|p| p.mips).map(|p| (p.min, p.mag)));
                let hd_arc: Arc<png::Image> = if reused || !flip { img.clone() } else { Arc::new(img.flipped()) };
                let im: &png::Image = &hd_arc;
                let ge_a = gl_fn("glGetError");
                if ge_a != 0 && !reused {
                    let ge: GetError = std::mem::transmute(ge_a);
                    let tpa = gl_fn("glTexParameteri");
                    let gtp = gl_fn("glGetTexParameteriv");
                    let gtl = gl_fn("glGetTexLevelParameteriv");
                    let wgp = gl_fn("wglGetProcAddress");
                    let mut up = Up { stem: stem.clone(), min: -1, mag: -1, flip, hd: Some(hd_arc.clone()), orig: Some(Arc::new(data.to_vec())), orig_clean: anim.is_none(), orig_patches: anim.clone().unwrap_or_default(), zone640: if anim.is_none() { zones640.clone() } else { Vec::new() }, ..Default::default() };
                    let want_mips = st.cfg.hd_mipmaps && tpa != 0 && gtp != 0;
                    let mut gm: usize = 0;
                    if want_mips {
                        let g: GetTexParameteriv = std::mem::transmute(gtp);
                        g(0x0DE1, 0x2801, &mut up.min);
                        g(0x0DE1, 0x2800, &mut up.mag);
                        if let Some((a, b)) = prev_filters {
                            up.min = a; // Texture was already HD: preserve original engine filters.
                            up.mag = b;
                        }
                        if wgp != 0 {
                            let w: WglGetProcAddress = std::mem::transmute(wgp);
                            gm = w(b"glGenerateMipmap\0".as_ptr() as *const c_char);
                            if gm == 1 || gm == 2 || gm == 3 || gm == usize::MAX {
                                gm = 0;
                            }
                        }
                    }
                    while ge() != 0 {}
                    if tpa != 0 {
                        let tp: TexParameteri = std::mem::transmute(tpa);
                        tp(0x0DE1, 0x813C, 0);    // GL_TEXTURE_BASE_LEVEL
                        tp(0x0DE1, 0x813D, 1000); // GL_TEXTURE_MAX_LEVEL (clear any prior BC7 clamp)
                    }
                    if want_mips && gm == 0 {
                        let tp: TexParameteri = std::mem::transmute(tpa);
                        tp(0x0DE1, 0x8191, 1); // GL_GENERATE_MIPMAP (compatibility profile): driver generates chain on upload
                        up.gen_flag = true;
                    }
                    with_tight_unpack(gi, ps, || {
                        orig_img(0x0DE1, 0, 0x8058, im.width as i32, im.height as i32, 0, 0x1908, 0x1401, im.rgba.as_ptr() as *const c_void);
                    });
                    let err = ge();
                    if err == 0 {
                        let mut mip_msg = "mipmaps not requested".to_string();
                        if want_mips {
                            let mut e2 = 0;
                            if gm != 0 {
                                let g: GenerateMipmap = std::mem::transmute(gm);
                                g(0x0DE1);
                                e2 = ge();
                            }
                            if e2 == 0 {
                                let tp: TexParameteri = std::mem::transmute(tpa);
                                tp(0x0DE1, 0x2801, 0x2703); // LINEAR_MIPMAP_LINEAR
                                tp(0x0DE1, 0x2800, 0x2601); // LINEAR
                                e2 = ge();
                            }
                            if e2 == 0 {
                                up.mips = true;
                                mip_msg = format!("mipmap {} + trilinear (previous filters min={:#x} mag={:#x})", if gm != 0 { "glGenerateMipmap" } else { "GL_GENERATE_MIPMAP" }, up.min, up.mag);
                            } else {
                                restore_up(&Up { mips: true, ..up.clone() });
                                mip_msg = format!("mipmaps FAILED (GL error {:#x}), filters restored", e2);
                            }
                        }
                        if gtl != 0 {
                            let g: GetTexLevelParameteriv = std::mem::transmute(gtl);
                            let (mut f, mut tw, mut th, mut r, mut gg, mut b, mut a) = (0i32, 0i32, 0i32, 0i32, 0i32, 0i32, 0i32);
                            g(0x0DE1, 0, 0x1003, &mut f); // GL_TEXTURE_INTERNAL_FORMAT
                            g(0x0DE1, 0, 0x1000, &mut tw);
                            g(0x0DE1, 0, 0x1001, &mut th);
                            g(0x0DE1, 0, 0x805C, &mut r);
                            g(0x0DE1, 0, 0x805D, &mut gg);
                            g(0x0DE1, 0, 0x805E, &mut b);
                            g(0x0DE1, 0, 0x805F, &mut a);
                            log_verbose(&format!("hd: check tex={}: internal format {:#x}, {}x{}, bits R{} G{} B{} A{}; {}", tex, f, tw, th, r, gg, b, a, mip_msg));
                        } else {
                            log_verbose(&format!("hd: tex={}: {}", tex, mip_msg));
                        }
                        if let Ok(mut u) = UPGRADED.lock() {
                            u.insert(tex, up);
                        }
                        if let Ok(mut d) = TEXDIM.lock() {
                            d.insert(tex, (im.width as i32, im.height as i32, 0x8058));
                        }
                        log_verbose(&format!("hd: replaced {} tex={} with PNG {}x{}{} (intercepted {}, reallocated with glTexImage2D RGBA8)", stem, tex, im.width, im.height, if flip { " flipped" } else { "" }, name));
                        replaced = true;
                        if T_GL_TRACE.load(Relaxed) && AUTO_CAPS.fetch_add(1, Relaxed) < 2 {
                            start_capture("after the HD replacement");
                        }
                    } else {
                        if up.gen_flag {
                            restore_up(&up);
                        }
                        log(&format!("hd: replacement of {} tex={} failed, GL error {:#x}: restoring 640x480", stem, tex, err));
                    }
                }
            }
            }
        }
    }
    // Composite HD door/elevator frames (or restore clean HD where an animation ended).
    let mut anim_ok = false;
    if replaced && ANIM_ON.load(Relaxed) {
        anim_ok = anim_apply(tex, anim.clone().unwrap_or_default()) && anim.as_ref().map(|a| !a.is_empty()).unwrap_or(false);
    }
    if replaced && !zones640.is_empty() {
        let ok = hd_on() && !AB_ORIG.load(Relaxed) && hold_apply(tex, data, false, false);
        let n = ZONE_N.fetch_add(1, Relaxed) + 1;
        if n <= 40 || n % 200 == 0 {
            log_verbose(&format!("hd: tex={} md5={} alias of {} with 640 zone {:?}: {} ({} so far)", tex, md5, found_stem.as_deref().unwrap_or("?"), zones640, if ok { "HD + engine 640 pixels in the zone" } else { "zone NOT applied (the clean HD stays)" }, n));
        }
    }
    if replaced {
        track_state(tex, data, Some(anim.clone().unwrap_or_default()));
        if T_DIAG.load(Relaxed) {
            dg_note_bg(found_stem.as_deref().unwrap_or("?"));
        }
        if T_WDIAG.load(Relaxed) || T_SDIAG.load(Relaxed) {
            wd_room(found_stem.as_deref().unwrap_or("?"));
        }
    }
    // Update room status for the overlay.
    if let Ok(mut r) = ROOM.lock() {
        match &found_stem {
            Some(s) => {
                if r.0 != *s {
                    ROOM_GEN.fetch_add(1, Relaxed);
                }
                r.0 = s.clone();
                r.1 = if replaced && anim_ok {
                    7
                } else if replaced {
                    1
                } else if !T_HD_IMAGES.load(Relaxed) {
                    3
                } else if NO_PNG.lock().map(|n| n.contains(s)).unwrap_or(false) {
                    2
                } else {
                    0
                };
                if replaced {
                    if let Ok(mut rs) = REPL_SET.lock() {
                        rs.insert(s.clone());
                    }
                }
            }
            None => {
                // Keep the actual active background stem in F10, never a door .bm stem.
                if let Some(s) = UPGRADED.lock().ok().and_then(|u| u.get(&tex).map(|e| e.stem.clone())).filter(|s| !s.is_empty()) {
                    r.0 = s;
                }
                r.1 = 4;
            }
        }
    }
    if replaced {
        if let Ok(mut m) = SNM_TEX.lock() {
            m.remove(&tex);
        }
        if let Ok(mut m) = LAST_UP_MD5.lock() {
            m.insert(tex, md5.clone());
        }
        return true;
    }
    // Texture previously held an HD .snm movie frame and now receives other data: restore 640x480.
    let was_snm = SNM_TEX.lock().ok().and_then(|mut m| m.remove(&tex));
    // safety net. Frame that the table does not know while the HD movie is in progress on this
    // Avoid a 640 flash by presenting the HD frame matching elapsed time since last recognized frame.
    if was_snm.is_some() && hd_on() && SNM_ON.load(Relaxed) {
        if let Some((h0, t0)) = SNM_HIT_AT.lock().ok().and_then(|m| m.get(&tex).cloned()) {
            let el = t0.elapsed().as_millis();
            let px16 = crate::anim::u16s(data);
            let empty = px16[0] == crate::snm::EMPTY && crate::snm::crop_rect(&px16).is_none() && px16.iter().all(|&v| v == crate::snm::EMPTY);
            let geom_ok = if h0.e.full {
                crate::snm::crop_rect(&px16).is_none()
            } else {
                crate::snm::crop_rect(&px16).map(|r| r.2 as u32 <= h0.e.w && r.3 as u32 <= h0.e.h).unwrap_or(false)
            };
            let total = SNM_T.get().and_then(|t| t.videos.get(&h0.e.video).copied()).unwrap_or(0);
            if !empty && geom_ok && el <= SNM_NET_MS && total > 0 {
                let k = (h0.e.frame + ((el * crate::snm::FPS_NET as u128 + 500) / 1000) as u32).min(total - 1);
                let mut h = h0.clone();
                h.e.frame = k;
                if snm_apply(tex, &h, orig_img, gi, ps) {
                    let n = SNM_NET_N.fetch_add(1, Relaxed) + 1;
                    if n <= 40 || n % 100 == 0 {
                        log_verbose(&format!("snm: safety net tex={} md5={} not in the table -> stays HD with {} #{} ({} ms after #{} recognised; {} so far)", tex, md5, h.e.video, k, el, h0.e.frame, n));
                    }
                    return true;
                }
            }
        }
    }
    if let Some(k) = was_snm {
        let n = SNM_MISS_N.load(Relaxed);
        if n <= 20 || BG_LOGGED.load(Relaxed) < max {
            log_bg(&format!("snm: tex={} back to 640x480 after {} (new content md5={})", tex, k, md5), max);
        }
        if !is_image {
            orig_img(0x0DE1, 0, 0x1907, 640, 480, 0, fmt, ty, px);
            if let Ok(mut d) = TEXDIM.lock() {
                d.insert(tex, (640, 480, 0x1907));
            }
            return true;
        }
        return false;
    }
    // Unreplaced upload on an HD texture: resize back to 640x480 unless HD hold keeps it HD.
    // If only a small region changed, keep the HD background and paint engine pixels in that zone.
    if found_stem.is_none() {
        track_state(tex, data, None);
    }
    if hd_on() && !AB_ORIG.load(Relaxed) && hold_apply(tex, data, false, true) {
        if let Ok(mut m) = LAST_UP_MD5.lock() {
            m.insert(tex, md5.clone());
        }
        return true;
    }
    let was_up = UPGRADED.lock().ok().and_then(|mut u| u.remove(&tex));
    if let Some(up) = was_up {
        log_verbose(&format!("hd: tex={} back to 640x480 (new content md5={}), original filters restored", tex, md5));
        restore_up(&up);
        orig_img(0x0DE1, 0, 0x1907, 640, 480, 0, fmt, ty, px);
        if let Ok(mut d) = TEXDIM.lock() {
            d.insert(tex, (640, 480, 0x1907));
        }
        return true;
    }
    false
}

pub(super) unsafe extern "system" fn tex_image_2d_hook(t: i32, level: i32, ifmt: i32, w: i32, h: i32, border: i32, fmt: u32, ty: u32, px: *const c_void) {
    let orig: TexImage2D = std::mem::transmute(ORIG_TEX.load(Relaxed));
    let pt = qpc_us();
    let done = catch_unwind(AssertUnwindSafe(|| handle_upload(true, t, level, 0, 0, w, h, ifmt, fmt, ty, px, orig))).unwrap_or(false);
    pf_add(0, qpc_us().saturating_sub(pt));
    if !done {
        orig(t, level, ifmt, w, h, border, fmt, ty, px);
    }
}

pub(super) unsafe extern "system" fn tex_sub_image_2d_hook(t: i32, level: i32, x: i32, y: i32, w: i32, h: i32, fmt: u32, ty: u32, px: *const c_void) {
    let orig: TexSubImage2D = std::mem::transmute(ORIG_SUB.load(Relaxed));
    let orig_img: TexImage2D = match ORIG_TEX.load(Relaxed) {
        0 => std::mem::transmute(gl_fn("glTexImage2D")),
        a => std::mem::transmute(a),
    };
    let pt = qpc_us();
    let done = catch_unwind(AssertUnwindSafe(|| handle_upload(false, t, level, x, y, w, h, 0, fmt, ty, px, orig_img))).unwrap_or(false);
    pf_add(0, qpc_us().saturating_sub(pt));
    if !done {
        orig(t, level, x, y, w, h, fmt, ty, px);
    }
}

/// Keeps trilinear filtering when the engine resets minification filter on a mipmapped HD texture.
pub(super) unsafe extern "system" fn tex_parameteri_hook(t: i32, pname: i32, val: i32) {
    let orig: TexParameteri = std::mem::transmute(ORIG_TP.load(Relaxed));
    let mut v = val;
    if T_DIAG.load(Relaxed) && t == 0x0DE1 && (0x2800..=0x2803).contains(&pname) {
        let bound = BOUND[CUR_UNIT.load(Relaxed).min(15) as usize].load(Relaxed);
        if let Ok(mut m) = DG_TEXPAR.try_lock() {
            let e = m.entry(bound).or_insert([0; 4]);
            e[(pname - 0x2800) as usize] = val;
        }
    }
    if t == 0x0DE1 && pname == 0x2801 {
        let r = catch_unwind(AssertUnwindSafe(|| {
            let gi_a = gl_fn("glGetIntegerv");
            if gi_a == 0 {
                return None;
            }
            let gi: GetIntegerv = std::mem::transmute(gi_a);
            let mut tex = 0i32;
            gi(0x8069, &mut tex);
            let mut u = UPGRADED.lock().ok()?;
            let up = u.get_mut(&(tex as u32))?;
            if !up.mips || val == 0x2703 {
                return None;
            }
            up.min = val;
            if TP_LOGGED.fetch_add(1, Relaxed) < 20 {
                log_verbose(&format!("hd: the engine sets MIN_FILTER={:#x} on HD tex={} ({}): keeping LINEAR_MIPMAP_LINEAR", val, tex, up.stem));
            }
            Some(0x2703)
        }))
        .unwrap_or(None);
        if let Some(nv) = r {
            v = nv;
        }
    }
    orig(t, pname, v);
}

pub(super) unsafe extern "system" fn delete_textures_hook(n: i32, ids: *const u32) {
    let orig: DeleteTextures = std::mem::transmute(ORIG_DEL.load(Relaxed));
    if n > 0 && n < 4096 && !ids.is_null() {
        let _ = catch_unwind(AssertUnwindSafe(|| {
            if let Ok(mut u) = UPGRADED.lock() {
                for i in 0..n as usize {
                    u.remove(&*ids.add(i));
                }
            }
            if let Ok(mut m) = SNM_TEX.lock() {
                for i in 0..n as usize {
                    m.remove(&*ids.add(i));
                }
            }
            // HD sprite deleted by the engine.
            if let Ok(mut m) = SPRITE_TEX.lock() {
                for i in 0..n as usize {
                    m.remove(&*ids.add(i));
                }
            }
            for i in 0..n as usize {
                film_deleted(*ids.add(i)); // only log
            }
            // Never read back a deleted texture (prevents crash on fullscreen <-> windowed R32F recreate).
            let del: Vec<u32> = (0..n as usize).map(|i| *ids.add(i)).collect();
            if let Ok(mut d) = TEXDIM.lock() {
                for id in &del {
                    d.remove(id);
                }
            }
            if let Ok(mut m) = DG_R32_LAST.lock() {
                m.retain(|_, t| !del.contains(t));
            }
            if let Ok(mut m) = DG_R32_FRAME.lock() {
                for id in &del {
                    m.remove(id);
                }
            }
        }));
    }
    orig(n, ids);
}

