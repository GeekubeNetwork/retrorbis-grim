// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
#[allow(unused_imports)]
use super::*;

// ---------------------------------------------------------------- filesystem mod index
pub(super) struct WinFs;
pub(super) fn list(path: &str, want_dirs: bool) -> Vec<String> {
    let mut out = Vec::new();
    let Some(pat) = cstr_path(&format!("{}\\*", path)) else { return out };
    unsafe {
        let mut fd: FindData = std::mem::zeroed();
        let h = FindFirstFileA(pat.as_ptr(), &mut fd);
        if h as isize == -1 {
            return out;
        }
        loop {
            let end = fd.name.iter().position(|&c| c == 0).unwrap_or(260);
            let name = String::from_utf8_lossy(&fd.name[..end]).to_string();
            let is_dir = fd.attrs & 0x10 != 0;
            if name != "." && name != ".." && is_dir == want_dirs {
                out.push(name);
            }
            if FindNextFileA(h, &mut fd) == 0 {
                break;
            }
        }
        FindClose(h);
    }
    out
}
impl Fs for WinFs {
    fn dirs(&self, p: &str) -> Vec<String> {
        list(p, true)
    }
    fn files(&self, p: &str) -> Vec<String> {
        list(p, false)
    }
}

pub(super) fn index() -> Option<&'static ModIndex> {
    let st = STATE.get()?;
    Some(st.index.get_or_init(|| {
        let mods = format!("{}\\Mods", st.dir);
        // HD content in RetrOrbis\grim\assets first, legacy Mods\ as fallback for files not found there
        let assets = crate::paths::assets(&st.dir);
        let ix_new = ModIndex::default().add_assets_root(&WinFs, &assets, '\\');
        let n_new = ix_new.len();
        let ix_old = ModIndex::build(&WinFs, &mods, '\\');
        let n_old = ix_old.len();
        let ix = ix_new.merge_fallback(ix_old);
        log(&format!("mod index: {} files ({} in {}, {} in legacy {})", ix.len(), n_new, assets, n_old, mods));
        for c in &ix.conflicts {
            log(&format!("mod index: conflict {}", c));
        }
        ix
    }))
}

// ---------------------------------------------------------------- custom 5-byte detour
pub(super) unsafe fn install_detour(target: *mut u8, steal: usize, hook: usize) -> Option<usize> {
    let tramp = VirtualAlloc(std::ptr::null_mut(), 64, 0x3000, 0x40) as *mut u8;
    if tramp.is_null() || steal < 5 {
        return None;
    }
    std::ptr::copy_nonoverlapping(target, tramp, steal);
    *tramp.add(steal) = 0xE9;
    let back = (target as usize + steal).wrapping_sub(tramp as usize + steal + 5) as u32;
    std::ptr::copy_nonoverlapping(back.to_le_bytes().as_ptr(), tramp.add(steal + 1), 4);
    let mut old = 0u32;
    if VirtualProtect(target as *mut c_void, steal, 0x40, &mut old) == 0 {
        return None;
    }
    *target = 0xE9;
    let rel = hook.wrapping_sub(target as usize + 5) as u32;
    std::ptr::copy_nonoverlapping(rel.to_le_bytes().as_ptr(), target.add(1), 4);
    for i in 5..steal {
        *target.add(i) = 0x90;
    }
    let mut tmp = 0u32;
    VirtualProtect(target as *mut c_void, steal, old, &mut tmp);
    FlushInstructionCache(GetCurrentProcess(), target as *const c_void, steal);
    Some(tramp as usize)
}

/// Replaces a slot IAT; returns the value previous.
pub(super) unsafe fn patch_iat(slot: *mut usize, new: usize) -> Option<usize> {
    let old_val = *slot;
    let mut old = 0u32;
    if VirtualProtect(slot as *mut c_void, 4, 0x04, &mut old) == 0 {
        return None;
    }
    *slot = new;
    let mut tmp = 0u32;
    VirtualProtect(slot as *mut c_void, 4, old, &mut tmp);
    Some(old_val)
}

// ---------------------------------------------------------------- hook: file open
pub(super) fn basename_lower(name: &str) -> String {
    name.rsplit(['/', '\\']).next().unwrap_or(name).to_lowercase()
}

pub(super) fn on_open(name: *const c_char, mode: *const c_char) -> Option<CString> {
    if name.is_null() || mode.is_null() {
        return None;
    }
    let st = STATE.get()?;
    let name_s = unsafe { CStr::from_ptr(name) }.to_string_lossy().to_string();
    let mode_s = unsafe { CStr::from_ptr(mode) }.to_string_lossy().to_string();
    if !mode_s.starts_with('r') {
        return None;
    }
    let base = basename_lower(&name_s);
    // Remember the last opened background / z-buffer so texture uploads can be matched by name.
    let kind = if base.ends_with(".zbm") { 2 } else if base.ends_with(".bm") { 1 } else { 0 };
    if kind == 2 && T_DIAG.load(Relaxed) {
        dg_zbm_opened(&base);
    }
    if kind == 2 && (T_WDIAG.load(Relaxed) || T_SDIAG.load(Relaxed)) && !T_HD_IMAGES.load(Relaxed) {
        wd_room(&base);
    }
    if kind > 0 && T_DIAG.load(Relaxed) {
        zt_opened(&base);
    }
    if kind == 1 {
        if let Ok(mut l) = LAST.lock() {
            let stem = base.rsplit_once('.').map(|x| x.0).unwrap_or(&base).to_string();
            *l = (stem.clone(), kind);
            if let Ok(mut r) = RECENT_BM.lock() {
                if r.len() >= 8 {
                    r.remove(0);
                }
                r.push(stem);
            }
        }
    }
    if base.ends_with(".snm") {
        if let Ok(mut s) = LAST_SNM.lock() {
            *s = base.clone();
        }
        // Preload initial frames of the HD movie as soon as the engine opens the .snm file.
        if T_HD_IMAGES.load(Relaxed) && SNM_ON.load(Relaxed) {
            if let Some(v) = SNM_T.get().and_then(|t| t.video_for_snm(&base)) {
                let was = SNM_PLAY.lock().ok().map(|g| g.as_ref().map(|p| p.video == v && p.failed.is_none()).unwrap_or(false)).unwrap_or(false);
                snm_cov(&v, |c| c.opened += 1);
                if snm_start(&v, 0) && !was {
                    log_verbose(&format!("snm: opening {} -> preload {}", base, v));
                    diag(&format!("opening video {}", v));
                }
            }
        }
    }
    if st.cfg.observe {
        if let Ok(mut seen) = SEEN.lock() {
            if seen.insert(base.clone()) && OPEN_LOGGED.fetch_add(1, Relaxed) < 4000 {
                log_verbose(&format!("open: {} (mode {})", name_s, mode_s));
            }
        }
    }
    let ix = index()?;
    // Multi-frame .bm (doors, elevators): decode 640 and HD frames on a worker thread.
    if kind == 1 && T_HD_IMAGES.load(Relaxed) && ANIM_ON.load(Relaxed) {
        let stem = base.trim_end_matches(".bm");
        if ANIM_T.get().map(|t| t.bms.contains_key(stem)).unwrap_or(false) {
            anim_preload(stem, ix);
        }
        // Standalone HD sprite: prefetch HD frames on a worker thread as soon as the .bm opens.
        if SPRITE_ON.load(Relaxed) {
            if let Some(set) = SPRITE_T.get().and_then(|t| t.set_of(stem)) {
                sprite_preload(set);
            }
        }
    }
    // Prefetch the HD background PNG on a background thread.
    if kind == 1 && T_HD_IMAGES.load(Relaxed) {
        let stem = base.trim_end_matches(".bm").to_string();
        if let Some(p) = ix.lookup(&format!("{}.png", stem)) {
            let path = p.to_string();
            let cached = HD_CACHE.lock().map(|c| c.iter().any(|(s, _)| *s == stem)).unwrap_or(false);
            let pending = JOBS.lock().map(|j| j.contains_key(&stem)).unwrap_or(true);
            if !cached && !pending {
                // First .bm of a new room batch: run cache cleanup and log memory diagnostics.
                let burst = LAST_BURST.lock().map(|mut b| {
                    let new = b.map(|t| t.elapsed().as_millis() > 1500).unwrap_or(true);
                    *b = Some(std::time::Instant::now());
                    new
                }).unwrap_or(false);
                if burst {
                    jobs_evict();
                    diag(&format!("room change (first .bm {})", stem));
                }
                log_verbose(&format!("hd: start decoding {} -> {}", stem, path));
                let st2 = stem.clone();
                let h = std::thread::spawn(move || {
                    let t0 = std::time::Instant::now();
                    // queue with at most DEC_MAX_PAR decodes together (the background that is needed now goes first)
                    let mut counted = false;
                    let mut held = false;
                    loop {
                        if DEC_WANTED.lock().map(|w| *w == st2).unwrap_or(false) {
                            break;
                        }
                        // While a large HD movie is open, delay neighbor PNG prefetches (up to 30 s).
                        if SNM_BIG.load(Relaxed) && t0.elapsed().as_millis() < DEC_BIG_HOLD_MS {
                            if !held {
                                held = true;
                                log_verbose(&format!("hd: (thread) {} waiting: big video open", st2));
                            }
                            std::thread::sleep(std::time::Duration::from_millis(5));
                            continue;
                        }
                        let cur = DEC_RUNNING.load(Relaxed);
                        if cur < DEC_MAX_PAR && DEC_RUNNING.compare_exchange(cur, cur + 1, Relaxed, Relaxed).is_ok() {
                            counted = true;
                            break;
                        }
                        std::thread::sleep(std::time::Duration::from_millis(2));
                    }
                    let waited = t0.elapsed().as_millis();
                    let r = decode_file(&path);
                    if counted {
                        DEC_RUNNING.fetch_sub(1, Relaxed);
                    }
                    match &r {
                        Ok(i) => log_verbose(&format!("hd: (thread) decode ready {} {}x{} in {} ms ({} of it queued)", st2, i.width, i.height, t0.elapsed().as_millis(), waited)),
                        Err(e) => log(&format!("hd: (thread) decode failed {} ({})", st2, e)),
                    }
                    r
                });
                if let Ok(mut jobs) = JOBS.lock() {
                    jobs.insert(stem, (h, std::time::Instant::now()));
                }
            }
        }
    }
    if base.ends_with(".png") {
        return None; // HD assets are consumed by the texture hook, never passed directly to the engine.
    }
    let path = ix.lookup(&base)?;
    log(&format!("override: {} -> {}", name_s, path));
    CString::new(path).ok()
}

pub(super) type OpenFn = unsafe extern "C" fn(*const c_char, *const c_char) -> c_int;
pub(super) unsafe extern "C" fn open_file_hook(name: *const c_char, mode: *const c_char) -> c_int {
    let orig: OpenFn = std::mem::transmute(ORIG_OPEN.load(Relaxed));
    let rep = catch_unwind(AssertUnwindSafe(|| on_open(name, mode))).unwrap_or(None);
    if let Some(p) = rep {
        let r = orig(p.as_ptr(), mode);
        if r != 0 {
            let _ = catch_unwind(AssertUnwindSafe(|| matlog_open(name, mode, Some(p.to_string_lossy().as_ref()), true)));
            return r;
        }
        log("override: opening the mod file failed, using the original");
    }
    let r = orig(name, mode);
    let _ = catch_unwind(AssertUnwindSafe(|| matlog_open(name, mode, None, r != 0)));
    r
}

// ---------------------------------------------------------------- (diagnostic): material-open log
pub(super) static MATLOG_ON: AtomicBool = AtomicBool::new(false);
pub(super) static MATLOG: Mutex<crate::matlog::MatLog> = Mutex::new(crate::matlog::MatLog::new());
pub(super) static MATLOG_ARCH: OnceLock<crate::matlog::Archives> = OnceLock::new();

/// room/set of the current background (stem), empty if unknown
pub(super) fn matlog_room() -> String {
    let r = ROOM.lock().map(|r| r.0.clone()).unwrap_or_default();
    if !r.is_empty() {
        return r;
    }
    WD_ROOM.lock().map(|r| r.trim_end_matches(".zbm").to_string()).unwrap_or_default()
}

pub(super) fn matlog_write(lines: Vec<String>) {
    for l in lines {
        log(&l);
    }
}

/// called by the open_file hook after the open (observation only)
pub(super) fn matlog_open(name: *const c_char, mode: *const c_char, mods: Option<&str>, ok: bool) {
    if !MATLOG_ON.load(Relaxed) || name.is_null() || mode.is_null() {
        return;
    }
    let mode_s = unsafe { CStr::from_ptr(mode) }.to_string_lossy().to_string();
    if !mode_s.starts_with('r') {
        return;
    }
    let name_s = unsafe { CStr::from_ptr(name) }.to_string_lossy().to_string();
    let base = basename_lower(&name_s);
    let Some((mat, mcb)) = crate::matlog::split_material(&base) else { return };
    let room = matlog_room();
    let frame = FRAME.load(Relaxed);
    if let Ok(mut m) = MATLOG.lock() {
        m.on_request(&mat, mcb, &room, frame, mods, ok);
    }
}

/// level-0 texture upload (glTexImage2D / glCompressedTexImage2D), observation only
pub(super) fn matlog_upload(t: i32, level: i32, w: i32, h: i32, ifmt: i32) {
    if !MATLOG_ON.load(Relaxed) || t != 0x0DE1 || level != 0 {
        return;
    }
    if let Ok(mut m) = MATLOG.try_lock() {
        m.on_upload(FRAME.load(Relaxed), w, h, ifmt as u32);
    }
}

/// once per frame (swap): write the materials whose requests are finished
pub(super) fn matlog_tick() {
    if !MATLOG_ON.load(Relaxed) {
        return;
    }
    let lines = match MATLOG.try_lock() {
        Ok(mut m) => {
            if m.is_empty() {
                return;
            }
            let a = MATLOG_ARCH.get_or_init(|| crate::matlog::Archives::default());
            m.lines_for(FRAME.load(Relaxed), false, a)
        }
        Err(_) => return,
    };
    matlog_write(lines);
}

pub(super) type CompressedTexImage2D = unsafe extern "system" fn(i32, i32, u32, i32, i32, i32, i32, *const c_void);
pub(super) static ORIG_CTEX: AtomicUsize = AtomicUsize::new(0);
pub(super) static ORIG_CTEX_ARB: AtomicUsize = AtomicUsize::new(0);

pub(super) unsafe extern "system" fn compressed_tex_image_2d_hook(t: i32, level: i32, ifmt: u32, w: i32, h: i32, border: i32, size: i32, data: *const c_void) {
    let orig: CompressedTexImage2D = std::mem::transmute(ORIG_CTEX.load(Relaxed));
    let _ = catch_unwind(AssertUnwindSafe(|| matlog_upload(t, level, w, h, ifmt as i32)));
    orig(t, level, ifmt, w, h, border, size, data);
}

pub(super) unsafe extern "system" fn compressed_tex_image_2d_arb_hook(t: i32, level: i32, ifmt: u32, w: i32, h: i32, border: i32, size: i32, data: *const c_void) {
    let orig: CompressedTexImage2D = std::mem::transmute(ORIG_CTEX_ARB.load(Relaxed));
    let _ = catch_unwind(AssertUnwindSafe(|| matlog_upload(t, level, w, h, ifmt as i32)));
    orig(t, level, ifmt, w, h, border, size, data);
}

