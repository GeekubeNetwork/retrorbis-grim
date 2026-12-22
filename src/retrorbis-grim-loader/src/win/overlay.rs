// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
#[allow(unused_imports)]
use super::*;

// ---------------------------------------------------------------- frame pacer + vsync , keys CRT/Degauss
pub(super) static PACE_CAP: AtomicU32 = AtomicU32::new(120);
pub(super) static VSYNC_ON: AtomicBool = AtomicBool::new(true);
pub(super) static PACE_NEXT: AtomicU64 = AtomicU64::new(0);
pub(super) static PACE_FNS: [AtomicUsize; 4] = [const { AtomicUsize::new(0) }; 4];
pub(super) static PACE_INIT: AtomicBool = AtomicBool::new(false);
pub(super) static VSYNC_LOGGED: AtomicBool = AtomicBool::new(false);
pub(super) static CRT_VK: AtomicU32 = AtomicU32::new(0x74);
pub(super) static DEGAUSS_VK: AtomicU32 = AtomicU32::new(0x73);
pub(super) static CRT_PREV: AtomicBool = AtomicBool::new(false);
pub(super) static DG_PREV: AtomicBool = AtomicBool::new(false);
pub(super) static DEGAUSS_AT: AtomicU32 = AtomicU32::new(u32::MAX);
pub(super) static CRT_WAS_ON: AtomicBool = AtomicBool::new(false);
pub(super) static CRT_FNS: [AtomicUsize; 3] = [const { AtomicUsize::new(0) }; 3];
pub(super) static LAST_UP_MD5: Mutex<BTreeMap<u32, String>> = Mutex::new(BTreeMap::new());
pub(super) static SAME_SKIPS: AtomicU32 = AtomicU32::new(0);
pub(super) static STICKY_640: Mutex<BTreeMap<u32, u32>> = Mutex::new(BTreeMap::new());
pub(super) static EXPLAIN_MISS: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

pub(super) fn sticky_640(tex: u32) -> bool {
    let until = STICKY_640.lock().ok().and_then(|m| m.get(&tex).copied());
    crate::hold::sticky_active(until, FRAME.load(Relaxed)) && !UPGRADED.lock().map(|u| u.contains_key(&tex)).unwrap_or(false)
}

pub(super) unsafe fn pace_frame() {
    if !PACE_INIT.swap(true, Relaxed) {
        let k = GetModuleHandleA(b"kernel32.dll\0".as_ptr() as *const c_char);
        if !k.is_null() {
            PACE_FNS[0].store(GetProcAddress(k, b"QueryPerformanceCounter\0".as_ptr() as *const c_char) as usize, Relaxed);
            PACE_FNS[1].store(GetProcAddress(k, b"QueryPerformanceFrequency\0".as_ptr() as *const c_char) as usize, Relaxed);
            PACE_FNS[2].store(GetProcAddress(k, b"Sleep\0".as_ptr() as *const c_char) as usize, Relaxed);
        }
        let wm = LoadLibraryA(b"winmm.dll\0".as_ptr() as *const c_char);
        if !wm.is_null() {
            let tbp = GetProcAddress(wm, b"timeBeginPeriod\0".as_ptr() as *const c_char) as usize;
            if tbp != 0 {
                let f: unsafe extern "system" fn(u32) -> u32 = std::mem::transmute(tbp);
                f(1);
            }
        }
        if PACE_FNS[1].load(Relaxed) != 0 {
            let qpf: unsafe extern "system" fn(*mut i64) -> i32 = std::mem::transmute(PACE_FNS[1].load(Relaxed));
            let mut fq = 0i64;
            qpf(&mut fq);
            PACE_FNS[3].store(fq.max(0) as usize, Relaxed);
        }
        log(&format!("frame pacer {} (QPC {} Hz, timeBeginPeriod 1), vsync {}", match PACE_CAP.load(Relaxed) { 0 => "off".to_string(), c => format!("{} fps", c) }, PACE_FNS[3].load(Relaxed), if VSYNC_ON.load(Relaxed) { "on" } else { "off" }));
    }
    let fr = FRAME.load(Relaxed);
    if VSYNC_ON.load(Relaxed) && (fr < 4 || fr % 600 == 0) {
        let wgp = gl_fn("wglGetProcAddress");
        if wgp != 0 {
            let w: WglGetProcAddress = std::mem::transmute(wgp);
            let si = w(b"wglSwapIntervalEXT\0".as_ptr() as *const c_char);
            if si > 3 && si != usize::MAX {
                let f: unsafe extern "system" fn(i32) -> i32 = std::mem::transmute(si);
                let ok = f(1);
                if !VSYNC_LOGGED.swap(true, Relaxed) {
                    log(&format!("vsync wglSwapIntervalEXT(1) = {}", ok));
                }
            }
        }
    }
    let cap = PACE_CAP.load(Relaxed);
    let (qa, sa, fq) = (PACE_FNS[0].load(Relaxed), PACE_FNS[2].load(Relaxed), PACE_FNS[3].load(Relaxed) as i64);
    if cap == 0 || qa == 0 || sa == 0 || fq <= 0 {
        return;
    }
    let qpc: unsafe extern "system" fn(*mut i64) -> i32 = std::mem::transmute(qa);
    let sleep: unsafe extern "system" fn(u32) = std::mem::transmute(sa);
    let period = crate::pacer::period_ticks(fq, cap);
    let next = PACE_NEXT.load(Relaxed) as i64;
    let mut now = 0i64;
    qpc(&mut now);
    if next != 0 && next - now <= period {
        loop {
            qpc(&mut now);
            let left = next - now;
            if left <= 0 {
                break;
            }
            match crate::pacer::sleep_ms(left, fq) {
                0 => std::hint::spin_loop(),
                ms => sleep(ms),
            }
        }
    }
    PACE_NEXT.store(crate::pacer::advance(next, now, period) as u64, Relaxed);
}

pub(super) unsafe fn keys_crt_poll() {
    if CRT_FNS[0].load(Relaxed) == 0 {
        CRT_FNS[0].store(user32_fn(b"GetAsyncKeyState\0"), Relaxed);
        CRT_FNS[1].store(user32_fn(b"GetForegroundWindow\0"), Relaxed);
        CRT_FNS[2].store(user32_fn(b"GetWindowThreadProcessId\0"), Relaxed);
    }
    if CRT_FNS.iter().any(|f| f.load(Relaxed) == 0) {
        return;
    }
    if OVL_TEXT_INPUT.load(Relaxed) {
        return;
    }
    let gaks: unsafe extern "system" fn(i32) -> i16 = std::mem::transmute(CRT_FNS[0].load(Relaxed));
    let cvk = CRT_VK.load(Relaxed) as i32;
    let dc = cvk != 0 && gaks(cvk) as u16 & 0x8000 != 0;
    let ec = dc && !CRT_PREV.swap(dc, Relaxed);
    if !dc { CRT_PREV.store(false, Relaxed); }
    let dvk = DEGAUSS_VK.load(Relaxed) as i32;
    let dd = dvk != 0 && gaks(dvk) as u16 & 0x8000 != 0;
    let ed = dd && !DG_PREV.swap(dd, Relaxed);
    if !dd { DG_PREV.store(false, Relaxed); }
    if !ec && !ed {
        return;
    }
    let gfw: unsafe extern "system" fn() -> Handle = std::mem::transmute(CRT_FNS[1].load(Relaxed));
    let gwtp: unsafe extern "system" fn(Handle, *mut u32) -> u32 = std::mem::transmute(CRT_FNS[2].load(Relaxed));
    let mut pid = 0u32;
    gwtp(gfw(), &mut pid);
    if pid != GetCurrentProcessId() {
        return;
    }
    if ec {
        if let Ok(mut g) = FX.lock() {
            if let Some(f) = g.as_mut() {
                look_fade_begin("CRT On/Off (F5)");   // same dissolve as a Look switch, before the toggle
                let on = f.toggle_crt();   // only the unified CRT (C2 + glass + render); film grain untouched
                CRT_FADE_PREV.store(f.crt, Relaxed);   // the F10 CRT watcher already knows this state (no duplicate fade 1 ms later)
                log(&format!("unified CRT {} (key)", if on { "ON + Degauss" } else { "off: fake 16:9 without CRT, grain and Look unchanged" }));
            }
        }
    }
    if ed {
        DEGAUSS_AT.store(FRAME.load(Relaxed), Relaxed);
        degauss_osd_note();   // Degauss OSD
        log("Degauss (key)");
    }
}

// ---- (stutter at the lighthouse): `stutter` line for frames over 30 ms between two swaps, with the timings we already know for free
pub(super) static HITCH_LAST: AtomicU64 = AtomicU64::new(0);
pub(super) static HITCH_HOOK_US: AtomicU64 = AtomicU64::new(0);
pub(super) static HITCH_SWAP_US: AtomicU64 = AtomicU64::new(0);
pub(super) static HITCH_MEM_US: AtomicU64 = AtomicU64::new(0);
pub(super) static HITCH_UP0: AtomicU64 = AtomicU64::new(0);
pub(super) static HITCH_N: AtomicU32 = AtomicU32::new(0);
pub(super) fn hitch_check(now: u64) {
    let last = HITCH_LAST.swap(now, Relaxed);
    let log_us = HITCH_LOG_US.swap(0, Relaxed);
    let up_now = PF[0].load(Relaxed);
    let up0 = HITCH_UP0.swap(up_now, Relaxed);
    let up = if up_now >= up0 { up_now - up0 } else { up_now };
    if last == 0 || now <= last {
        return;
    }
    let dt = now - last;
    if !crate::diag::hitch_due(dt, HITCH_N.load(Relaxed)) {
        return;
    }
    let n = HITCH_N.fetch_add(1, Relaxed) + 1;
    let (hook, swap, mem) = (HITCH_HOOK_US.load(Relaxed), HITCH_SWAP_US.load(Relaxed), HITCH_MEM_US.load(Relaxed));
    let ms = |v: u64| v as f64 / 1000.0;
    log_verbose(&format!(
        "hitch: frame {} room {}: {:.1} ms between two swaps (threshold 30 ms) | our swap_hook {:.2} ms (mem_tick {:.2}) | SwapBuffers {:.2} ms | background/movie upload {:.2} ms | log writing {:.2} ms | game+driver outside the hook ~{:.1} ms | big video {} | no.{}{}",
        FRAME.load(Relaxed), scene_room(), ms(dt), ms(hook), ms(mem), ms(swap), ms(up), ms(log_us), ms(dt.saturating_sub(hook + swap)), SNM_BIG.load(Relaxed), n,
        if n == crate::diag::HITCH_MAX { " (last hitch line of this session)" } else { "" }
    ));
}


/// renders the native-style pure-transparent RetrOrbis HUD icon pre-CRT (right before wide_frame)
/// so it receives identical CRT curvature, scanlines, and glass reflections as Z and Inventory.
pub(super) unsafe fn hud_pre_crt_draw(win: *mut c_void) {
    let (ww, wh) = win_size(win);
    let w = if ww > 0 { ww as i32 } else { VP_W.load(Relaxed) as i32 };
    let h = if wh > 0 { wh as i32 } else { VP_H.load(Relaxed) as i32 };
    let welcome_on = welcome_ready();
    let movie_on = FILM_ACTIVE.load(Relaxed) || MFX_ACTIVE.load(Relaxed);
    let hud_on = UI_HUD_BUTTON.load(Relaxed) && !movie_on && !welcome_on && w >= 64 && h >= 64;
    if !hud_on {
        retrorbis_ovl_hud_set_rect(0, w, h, 0.0, 0.0, 0.0, 0.0, 0.0);
        return;
    }
    let r = crate::overlay::hud_button_rect(w as f32, h as f32);
    let crt_k = WIDE_P.lock().ok().and_then(|g| *g).filter(|p| p.crt != 0).map(|p| p.crt_k).unwrap_or(0.0);
    retrorbis_ovl_hud_set_rect(1, w, h, r[0], r[1], r[2], r[3], crt_k);
    let tex = retrorbis_ovl_logo_tex();
    if tex == 0 {
        return;
    }
    let (mut lw, mut lh) = (400i32, 146i32);
    retrorbis_ovl_logo_dims(&mut lw, &mut lh);
    if lw <= 0 || lh <= 0 { lw = 400; lh = 146; }
    let u0 = 2.0 / lw as f32;
    let v0 = 2.0 / lh as f32;
    let u1 = 196.0 / lw as f32;
    let v1 = 144.0 / lh as f32;
    let hov = retrorbis_ovl_hud_hover() != 0;
    let vis = retrorbis_ovl_is_visible() != 0;
    let idle_ms = retrorbis_ovl_mouse_idle_ms();
    let now_us = qpc_us();
    let prev_us = HUD_LAST_US.swap(now_us, Relaxed);
    let dt_s = if prev_us == 0 || now_us <= prev_us {
        0.016
    } else {
        (now_us - prev_us) as f32 / 1_000_000.0
    };
    let (alpha, glow) = HUD_ANIM
        .lock()
        .map(|mut a| a.step(dt_s, idle_ms, hov, vis))
        .unwrap_or((if hov || vis { 1.0 } else { 0.88 }, if vis { 0.85 } else if hov { 0.68 } else { 0.0 }));
    let _ = retrorbis_wide_hud_icon(tex, w, h, r[0], r[1], r[2], r[3], u0, v0, u1, v1, alpha, glow, wide_log);
}

pub(super) unsafe extern "C" fn swap_hook(w: *mut c_void) {
    let orig: unsafe extern "C" fn(*mut c_void) = std::mem::transmute(ORIG_SWAP.load(Relaxed));
    let h0 = qpc_us();
    let _ = catch_unwind(AssertUnwindSafe(|| hitch_check(h0)));
    if T_DIAG.load(Relaxed) {
        let _ = catch_unwind(AssertUnwindSafe(|| zp_swap()));
        DG_FDRAW.store(0, Relaxed);
    }
    FRAME.fetch_add(1, Relaxed);
    if FRAME.load(Relaxed) == 1 {
        let _ = catch_unwind(AssertUnwindSafe(gl_wrapper_warning));
    }
    let _ = catch_unwind(AssertUnwindSafe(|| matlog_tick()));
    // Log window state changes (fullscreen <-> windowed, recreated GL context, size).
    if FRAME.load(Relaxed) % 10 == 0 {
        let _ = catch_unwind(AssertUnwindSafe(|| win_watch(w)));
    }
    // telemetry and memory guard. (playtest, lighthouse: 60-110 ms every 10 s in the frame): mem_tick runs
    // Runs on the background retrorbis-mem thread (or inline if thread startup failed).
    let mt = qpc_us();
    if !mem_thread_ensure() {
        let _ = catch_unwind(AssertUnwindSafe(|| mem_tick()));
    }
    HITCH_MEM_US.store(qpc_us().saturating_sub(mt), Relaxed);
    if T_DIAG.load(Relaxed) {
        let _ = catch_unwind(AssertUnwindSafe(|| dg_swap()));
    }
    if CAP_FRAMES.load(Relaxed) > 0 && CAP_FRAMES.fetch_sub(1, Relaxed) == 1 {
        CAP.store(0, Relaxed);
        log(&format!("cap: capture END at frame {}", FRAME.load(Relaxed)));
        if T_DIAG.load(Relaxed) {
            dg_summary("end of capture");
        }
    }
    if let Err(_) = catch_unwind(AssertUnwindSafe(|| ab_poll())) {
        AB_ON.store(false, Relaxed);
    }
    if T_WDIAG.load(Relaxed) {
        let _ = catch_unwind(AssertUnwindSafe(|| wd_swap(w)));
    }
    let sd = T_SDIAG.load(Relaxed);
    if sd {
        let _ = catch_unwind(AssertUnwindSafe(|| sd_ts(0)));
    }
    let _ = catch_unwind(AssertUnwindSafe(|| scene_poll()));
    let _ = catch_unwind(AssertUnwindSafe(|| keys_s31_poll()));
    let _ = catch_unwind(AssertUnwindSafe(|| keys_crt_poll()));
    let _ = catch_unwind(AssertUnwindSafe(|| film_frame())); // only log
    let pt = qpc_us();
    fx_frame();
    pf_add(1, qpc_us().saturating_sub(pt));
    let _ = catch_unwind(AssertUnwindSafe(|| snd_poll()));
    if sd {
        let _ = catch_unwind(AssertUnwindSafe(|| sd_ts(1)));
    }
    let _ = catch_unwind(AssertUnwindSafe(|| hud_pre_crt_draw(w)));
    let pt = qpc_us();
    wide_frame(w);
    pf_add(2, qpc_us().saturating_sub(pt));
    let _ = catch_unwind(AssertUnwindSafe(|| trans_frame()));   // F12 dissolve
    if sd {
        let _ = catch_unwind(AssertUnwindSafe(|| sd_ts(2)));
    }
    // Capture screenshot after post-FX and CRT/glass, before the F10 overlay is drawn.
    let _ = catch_unwind(AssertUnwindSafe(|| shot_frame(w)));
    let pt = qpc_us();
    overlay_frame();
    pf_add(3, qpc_us().saturating_sub(pt));
    if sd {
        // Take depth mask readback after overlay (our passes do not write to R32F).
        let _ = catch_unwind(AssertUnwindSafe(|| sd_ts(3)));
        let _ = catch_unwind(AssertUnwindSafe(|| sd_frame()));
    }
    let pt = qpc_us();
    let _ = catch_unwind(AssertUnwindSafe(|| pace_frame()));   // frame pacer immediately first of the present
    pf_add(4, qpc_us().saturating_sub(pt));
    let _ = catch_unwind(AssertUnwindSafe(|| perf_tick()));   // measurements
    if FRAME.load(Relaxed) % 30 == 0 {
        let _ = catch_unwind(AssertUnwindSafe(|| playtime_tick()));   // playtime tracker
    }
    let so = qpc_us();
    HITCH_HOOK_US.store(so.saturating_sub(h0), Relaxed);
    orig(w);
    HITCH_SWAP_US.store(qpc_us().saturating_sub(so), Relaxed);
}

// ---------------------------------------------------------------- screenshot PNG (screenshot_key, default F8)
pub(super) static SHOT_FNS: [AtomicUsize; 3] = [const { AtomicUsize::new(0) }; 3];

pub(super) unsafe fn shot_key_edge() -> bool {
    let vk = SHOT_VK.load(Relaxed) as i32;
    if vk == 0 || OVL_TEXT_INPUT.load(Relaxed) {
        return false;
    }
    if SHOT_FNS[0].load(Relaxed) == 0 {
        SHOT_FNS[0].store(user32_fn(b"GetAsyncKeyState\0"), Relaxed);
        SHOT_FNS[1].store(user32_fn(b"GetForegroundWindow\0"), Relaxed);
        SHOT_FNS[2].store(user32_fn(b"GetWindowThreadProcessId\0"), Relaxed);
        if SHOT_FNS.iter().any(|f| f.load(Relaxed) == 0) {
            SHOT_VK.store(0, Relaxed);
            log("screenshot: keyboard functions not found, key disabled (the F10 button remains)");
            return false;
        }
    }
    let gaks: unsafe extern "system" fn(i32) -> i16 = std::mem::transmute(SHOT_FNS[0].load(Relaxed));
    let down = gaks(vk) as u16 & 0x8000 != 0;
    let edge = down && !SHOT_KEY_PREV.swap(down, Relaxed);
    if !down {
        SHOT_KEY_PREV.store(false, Relaxed);
    }
    if !edge {
        return false;
    }
    let gfw: unsafe extern "system" fn() -> Handle = std::mem::transmute(SHOT_FNS[1].load(Relaxed));
    let gwtp: unsafe extern "system" fn(Handle, *mut u32) -> u32 = std::mem::transmute(SHOT_FNS[2].load(Relaxed));
    let mut pid = 0u32;
    gwtp(gfw(), &mut pid);
    pid == GetCurrentProcessId()
}

pub(super) unsafe fn shot_frame(win: *mut c_void) {
    LAST_WIN.store(win as usize, Relaxed);
    if shot_key_edge() {
        SHOT_REQ.store(true, Relaxed);
    }
    if !SHOT_REQ.swap(false, Relaxed) {
        return;
    }
    if SHOT_BUSY.load(Relaxed) {
        log("screenshot: the previous one is still being saved, request ignored");
        return;
    }
    // (GI4/WN4): a tour capture has a name for background and always re-reads the sizes (resizable window)
    #[cfg(feature = "dev-tools")] let tour_name = TOUR_SHOT_NAME.lock().ok().and_then(|mut g| g.take());
    #[cfg(not(feature = "dev-tools"))] let tour_name: Option<String> = None;
    if WIDE_W.load(Relaxed) == 0 || tour_name.is_some() {
        wide_win(win);
    }
    let (w, h) = (WIDE_W.load(Relaxed) as i32, WIDE_H.load(Relaxed) as i32);
    let Some(st) = STATE.get() else { return };
    if w < 16 || h < 16 || w > 16384 || h > 16384 {
        log(&format!("screenshot: invalid frame size ({}x{})", w, h));
        return;
    }
    let mut buf = vec![0u8; w as usize * h as usize * 4];
    let rc = retrorbis_wide_readback(wide_log, w, h, buf.as_mut_ptr());
    if rc != 0 {
        log(&format!("screenshot: frame read failed (code {})", rc));
        return;
    }
    let mut t = SystemTime { y: 0, mo: 0, dow: 0, d: 0, h: 0, mi: 0, s: 0, ms: 0 };
    GetLocalTime(&mut t);
    let dir = if tour_name.is_some() { format!("{}\\tour", crate::paths::screenshots(&st.dir)) } else { crate::paths::screenshots(&st.dir) };
    let f = FRAME.load(Relaxed);
    if SCENE_CFG.load(Relaxed) {
        scene_f8_note(f); // only log
    }
    #[cfg(feature = "dev-tools")]
    if let Some(n) = tour_name.as_ref() {
        if let Ok(mut b) = TOUR_SHOT_BASE.lock() {
            *b = format!("{}\\{}", dir, n);
        }
    }
    if T_SDIAG.load(Relaxed) {
        // Share screenshot timestamp with the depth mask dumper (when diag_scene is enabled).
        // During an automated tour, use the background stem as filename and bypass the 50-shot cap.
        sd_shot_note((t.y, t.mo, t.d, t.h, t.mi, t.s), &dir, tour_name.clone());
    } else if tour_name.is_some() {
        log("tour: mask not written: needs diag_scene = true, diag = true, gl_trace = true in the toml (see the README)");
    }
    // average luma and fingerprint of the capture (black capture or equal to the previous one = unknown), sizes
    #[cfg(not(feature = "dev-tools"))] let _tour_stats: Option<()> = None;
    #[cfg(feature = "dev-tools")]
    let tour_stats = tour_name.as_ref().map(|_| {
        let (luma, hash) = crate::teleport::shot_stats(&buf);
        let (ww, wh) = win_size(win);
        let dup = TOUR_LAST_HASH.lock().map(|mut g| { let d = *g == hash; *g = hash; d }).unwrap_or(false);
        let cur = (w as u32, h as u32, ww, wh);
        if let Ok(mut z) = TOUR_SIZE0.lock() {
            match *z {
                None => *z = Some(cur),
                Some(z0) if z0 != cur => log(&format!("tour: WARNING size changed mid-tour: now drawable {}x{} window {}x{}, at the start drawable {}x{} window {}x{} (captures are not comparable 1:1)", cur.0, cur.1, cur.2, cur.3, z0.0, z0.1, z0.2, z0.3)),
                _ => {}
            }
        }
        crate::teleport::ShotInfo { luma, dup, w: w as u32, h: h as u32, winw: ww, winh: wh, png: false, mask: false, mask_na: false }
    });
    SHOT_BUSY.store(true, Relaxed);
    std::thread::spawn(move || {
        let r = catch_unwind(AssertUnwindSafe(|| -> Result<(String, usize), String> {
            std::fs::create_dir_all(&dir).map_err(|e| format!("folder {} not created ({})", dir, e))?;
            let mut n = 1u32;
            let mut path;
            loop {
                // In tour mode, overwrite using the background stem so resuming refreshes the same shot.
                path = match tour_name.as_ref() {
                    Some(b) => format!("{}\\{}.png", dir, b),
                    None => format!("{}\\{}", dir, crate::png::screenshot_name(t.y, t.mo, t.d, t.h, t.mi, t.s, n)),
                };
                if tour_name.is_some() || !std::path::Path::new(&path).exists() || n > 50 {
                    break;
                }
                n += 1;
            }
            let png = crate::png::encode_rgb(w as u32, h as u32, &buf, true)?;
            std::fs::write(&path, &png).map_err(|e| format!("writing {} failed ({})", path, e))?;
            Ok((path, png.len()))
        }));
        match r {
            Ok(Ok((path, n))) => {
                log(&format!("screenshot: saved {} ({}x{}, {} bytes, frame {})", path, w, h, n, f));
                #[cfg(feature = "dev-tools")]
                if let Some(mut si) = tour_stats.clone() {
                    si.png = true;
                    log(&format!("tour: capture {} drawable {}x{} window {}x{} luma {:.4} same as the previous {}", path, si.w, si.h, si.winw, si.winh, si.luma, si.dup));
                    #[cfg(feature = "dev-tools")] if let Ok(mut g) = TOUR_SHOT_INFO.lock() {
                        *g = Some(si);
                    }
                }
                if let Ok(mut l) = SHOT_LAST.lock() {
                    *l = path;
                }
            }
            Ok(Err(e)) => log(&format!("screenshot: FAILED: {}", e)),
            Err(_) => log("screenshot: PANIC in the PNG encoding (game intact)"),
        }
        #[cfg(feature = "dev-tools")]
        if tour_stats.is_some() {
            #[cfg(feature = "dev-tools")] if let Ok(mut g) = TOUR_SHOT_INFO.lock() {
                if g.is_none() {
                    *g = tour_stats.clone();
                }
            }
        }
        SHOT_BUSY.store(false, Relaxed);
    });
}

// ---------------------------------------------------------------- welcome
/// The box appears when the game draws normally: after the startup logos (first text or first scene), with 1 s margin,
/// Shown once per session when welcome_on_start = true; auto-dismisses after 25 s.
pub(super) fn welcome_ready() -> bool {
    if !WELCOME_ON.load(Relaxed) || WELCOME_DONE.load(Relaxed) {
        return false;
    }
    let f = FRAME.load(Relaxed);
    let started = WIDE_TEXT_EVER.load(Relaxed) || SCENE_FRAME.load(Relaxed) != u32::MAX || f > 1800;
    if !started {
        return false;
    }
    let Ok(mut from) = WELCOME_T0.lock() else { return false };
    let t0 = *from.get_or_insert_with(|| {
        log(&format!("welcome: ready at frame {} (after the startup logos), appears in ~1 s", f));
        std::time::Instant::now()
    });
    // no auto-close; the box stays until Close, Open Panel or F10
    crate::overlay::welcome_phase(t0.elapsed().as_millis()) != 0
}

/// writes one boolean key in retrorbis_grim.toml right away (value replaced in place, other lines untouched).
pub(super) fn toml_save_bool(key: &str, on: bool) {
    let Some(st) = STATE.get() else { return };
    let path = crate::paths::config_write(&st.dir);   // RetrOrbis\grim\config.toml
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let out = crate::overlay::save_keys(&text, &[(key, on)]);
    if let Err(e) = std::fs::write(&path, out) {
        log(&format!("overlay: saving {} failed ({})", key, e));
    }
}

// ---------------------------------------------------------------- user presets
// one file per preset, retrorbis_grim-preset-<name>.toml next to the game (presets.rs does names, scan, files).
/// presets in RetrOrbis\grim\presets\*.toml, plus legacy retrorbis_grim-preset-*.toml next to the game as a
/// read-only fallback (a legacy preset whose name is already in the presets folder is skipped).
pub(super) fn presets_scan_all(d: &str) -> (Vec<crate::presets::Preset>, Vec<String>) {
    let (mut sl, mut w) = crate::presets::scan(d);
    if let Some(root) = presets_legacy_dir() {
        let (ll, lw) = crate::presets::scan_legacy(&root);
        let mut legacy_used = 0;
        for p in ll {
            if !sl.iter().any(|o| o.name == p.name) {
                sl.push(p);
                legacy_used += 1;
            }
        }
        for x in lw {
            w.push(format!("legacy {}", x));
        }
        if legacy_used > 0 {
            log(&format!("presets: {} legacy preset file(s) {}*{} next to the game read as fallback (save a preset again to store it in RetrOrbis\\grim\\presets)", legacy_used, crate::presets::FILE_PREFIX, crate::presets::FILE_SUFFIX));
        }
        sl.sort_by(|a, b| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()).then(a.name.cmp(&b.name)));
    }
    (sl, w)
}

pub(super) fn presets_dir() -> Option<String> {
    STATE.get().map(|st| crate::paths::presets(&st.dir))   // RetrOrbis\grim\presets
}
/// legacy preset files retrorbis_grim-preset-<name>.toml next to the game (read-only fallback).
pub(super) fn presets_legacy_dir() -> Option<String> {
    STATE.get().map(|st| st.dir.clone())
}

pub(super) static PRESETS_MIGRATED: AtomicBool = AtomicBool::new(false);

/// The preset list, scanned from the preset files the first time (after migrating the old single file).
pub(super) fn presets_list() -> Vec<crate::presets::Preset> {
    let Ok(mut g) = PRESETS.lock() else { return Vec::new() };
    if g.is_none() {
        let mut l = Vec::new();
        if let Some(d) = presets_dir() {
            if !PRESETS_MIGRATED.swap(true, Relaxed) {
                if let Some(root) = presets_legacy_dir() {
                    for line in crate::presets::migrate_to(&root, &d) {
                        log(&line);
                    }
                }
            }
            let (sl, w) = presets_scan_all(&d);
            log(&format!("presets: {} user presets in RetrOrbis\\grim\\presets\\*.toml{}", sl.len(), if w.is_empty() { String::new() } else { format!(", {} warnings", w.len()) }));
            for x in w.iter().take(8) {
                log(&format!("presets: {}", x));
            }
            l = sl;
        }
        *g = Some(l);
    }
    g.clone().unwrap_or_default()
}

pub(super) fn presets_refresh(l: Vec<crate::presets::Preset>) {
    if let Ok(mut g) = PRESETS.lock() {
        *g = Some(l);
    }
}

pub(super) fn preset_msg(code: i32, name: &str) {
    if let Ok(mut m) = PRESET_MSG.lock() {
        *m = (code, name.chars().take(60).collect(), Some(std::time::Instant::now()));
    }
}

pub(super) fn presets_to_ovl(s: &mut RetrOrbisOvl) {
    let names = crate::presets::names_nul(&presets_list(), s.preset_items.len());
    s.preset_items[..names.len()].copy_from_slice(&names);
    if let Ok(mut m) = PRESET_MSG.try_lock() {
        if let Some(t) = m.2 {
            let a = crate::overlay::msg_alpha(t.elapsed().as_millis().saturating_sub(1500));   // preset results stay ~3.5 s
            if a <= 0.0 {
                *m = (0, String::new(), None);
            } else {
                s.preset_msg_code = m.0;
                s.preset_msg_alpha = a;
                for (i, b) in m.1.bytes().take(63).enumerate() {
                    s.preset_msg_name[i] = b;
                }
            }
        }
    }
}

/// Look settings saved in a preset: the same values "Save to TOML" writes, filtered by presets::is_look_key.
pub(super) fn preset_current_pairs() -> Vec<(&'static str, String)> {
    let mut v: Vec<(&'static str, String)> = Vec::new();
    if let Some(fx) = FX.lock().ok().and_then(|g| *g) {
        v.extend(fx.toml_pairs());
    }
    if let Some(w) = wide_params() {
        v.extend(w.toml_pairs());
    }
    v.extend(crate::config::movie_post_save_pairs(MFX_DEBAND.load(Relaxed), MFX_CAS.load(Relaxed), f32::from_bits(MFX_CAS_STR.load(Relaxed)), f32::from_bits(MFX_DB_STR.load(Relaxed))));
    v.extend(crate::config::game_cas_save_pairs(GCAS_ON.load(Relaxed), f32::from_bits(GCAS_STR.load(Relaxed))));
    if let Some(p) = SCENE_P.lock().ok().and_then(|g| *g) {
        v.extend(p.toml_pairs());   // artistic Scene keys (presets::SCENE_LOOK_KEYS)
    }
    v.retain(|(k, _)| crate::presets::is_look_key(k));
    v
}

/// a user preset became the active look (saved or loaded): "Custom" is selected and remembers it (preset_last).
pub(super) fn custom_preset_set(name: &str) {
    CUSTOM_ACTIVE.store(true, Relaxed);
    let changed = PRESET_LAST.lock().map(|mut l| {
        let c = *l != name;
        *l = name.to_string();
        c
    }).unwrap_or(false);
    if changed {
        toml_save_kv("preset_last", format!("\"{}\"", name));
    }
    log(&format!("presets: Custom look = '{}' (preset_last)", name));
}

/// A built-in Look was chosen, or Reset to Built-in was clicked: "Custom" is no longer selected and every key a Custom
/// preset can save goes back to the built-in factory values (see presets::restore_builtin), never to the values read
/// from the config at startup. Color & Effects and the fx CRT fields come from the selected Look, the wide CRT & Glass
/// fields from the factory defaults (display keys kept), the Scene values and the movie / game sharpening from the
/// shipped reference configuration.
pub(super) fn builtin_look(reset: bool) {
    let was = CUSTOM_ACTIVE.swap(false, Relaxed);
    let mut look = 0;
    if let Ok(mut g) = FX.lock() {
        if let Some(f) = g.as_mut() {
            let wide_now = WIDE_P.lock().ok().and_then(|gw| *gw);
            let mut w = wide_now.unwrap_or_default();
            let scene = crate::presets::restore_builtin(f.look, f, &mut w);
            look = f.look;
            *f = f.clamped();
            if wide_now.is_some() {
                if let Ok(mut gw) = WIDE_P.lock() {
                    *gw = Some(w.clamped());
                }
            }
            if let Ok(mut gp) = SCENE_PENDING.lock() {
                *gp = Some(scene);
            }
        }
    }
    let (deband, cas, cas_s, db_s, gcas, gcas_s) = crate::presets::factory_movie();
    mfx_post_from_ovl(deband, cas, cas_s, db_s);
    gcas_from_ovl(gcas, gcas_s);
    log(&format!(
        "presets: {} '{}': Custom {}, Color & Effects, CRT & Glass, Scene and movie / game sharpening back to the built-in factory defaults",
        if reset { "Reset to Built-in, Look" } else { "built-in Look selected:" },
        crate::fx::LOOKS[look.max(0) as usize % crate::fx::LOOKS.len()].id,
        if was { "left" } else { "off" }
    ));
}

/// write one key = value into retrorbis_grim.toml right away (in place, comment kept; appended if missing).
pub(super) fn toml_save_kv(key: &str, val: String) {
    let Some(st) = STATE.get() else { return };
    let path = crate::paths::config_write(&st.dir);   // RetrOrbis\grim\config.toml
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let out = crate::overlay::save_kv(&text, &[(key, val)]);
    if let Err(e) = std::fs::write(&path, out) {
        log(&format!("overlay: saving {} failed ({})", key, e));
    }
}

/// source of the "Defaults" buttons of Color & Effects and CRT & Glass.
/// Custom active and its preset file present: the saved pairs of that preset (re-read from disk). Otherwise: no pairs,
/// so the built-in values of the active Look are used (wide CRT/glass values = WideParams defaults, which no Look changes).
pub(super) fn defaults_source(look: i32) -> (Vec<(String, String)>, String) {
    let li = look.clamp(0, crate::fx::LOOKS.len() as i32 - 1) as usize;
    let look_src = format!("the built-in Look '{}'", crate::fx::LOOKS[li].id);
    if !CUSTOM_ACTIVE.load(Relaxed) {
        return (Vec::new(), look_src);
    }
    let name = PRESET_LAST.lock().map(|l| l.clone()).unwrap_or_default();
    if name.is_empty() {
        return (Vec::new(), look_src);
    }
    let found = presets_dir().map(|d| presets_scan_all(&d).0).unwrap_or_default().into_iter().find(|p| p.name == name);
    match found {
        Some(p) => (p.pairs, format!("the Custom preset '{}'", name)),
        None => (Vec::new(), format!("{} (Custom preset '{}' file missing)", look_src, name)),
    }
}

/// F10 preset buttons: 1 = save, 2 = load, 3 = delete, 4 = reset to the built-in Look (already applied via req_look).
pub(super) fn preset_action(req: i32, name: &str) {
    match req {
        1 => {
            let mut l = presets_list();
            let pairs = preset_current_pairs();
            match crate::presets::validate_name(name) {
                Err(e) => {
                    preset_msg(4, name);
                    log(&format!("presets: not saved '{}' ({})", name, e));
                }
                Ok(n) => {
                    if let Some(other) = crate::presets::collision(&l, &n) {
                        preset_msg(9, &n);
                        log(&format!("presets: not saved '{}': '{}' uses the same file name {} (ignoring case)", n, other, crate::presets::file_name(&n)));
                    } else if l.len() >= crate::presets::MAX_PRESETS && !l.iter().any(|p| p.name == n) {
                        preset_msg(8, &n);
                        log(&format!("presets: not saved '{}' (preset list full)", n));
                    } else {
                        match crate::presets::upsert(&mut l, &n, &pairs) {
                            Ok(n) => {
                                let p = l.iter().find(|p| p.name == n).cloned();
                                let ok = match (presets_dir(), p) {
                                    (Some(d), Some(p)) => match std::fs::create_dir_all(&d).map_err(|e| e).and_then(|_| crate::presets::write_one(&d, &p)) {
                                        Ok(_) => true,
                                        Err(e) => {
                                            log(&format!("presets: writing {} failed ({})", crate::presets::file_name(&n), e));
                                            false
                                        }
                                    },
                                    _ => false,
                                };
                                if ok {
                                    presets_refresh(l);
                                    preset_msg(1, &n);
                                    custom_preset_set(&n);
                                    log(&format!("presets: saved '{}' ({} look keys) in {}", n, pairs.len(), crate::presets::file_name(&n)));
                                } else {
                                    preset_msg(6, &n);
                                }
                            }
                            Err(e) => {
                                preset_msg(if e == "preset list full" { 8 } else { 4 }, name);
                                log(&format!("presets: not saved '{}' ({})", name, e));
                            }
                        }
                    }
                }
            }
        }
        2 => {
            let l = presets_list();
            let Some(p) = l.iter().find(|p| p.name == name.trim()) else {
                preset_msg(5, name);
                return;
            };
            let get = |k: &str| p.pairs.iter().find(|(kk, _)| kk == k).map(|(_, v)| v.as_str());
            let mut bad = 0;
            if let Ok(mut g) = FX.lock() {
                if let Some(f) = g.as_mut() {
                    for (k, v) in &p.pairs {
                        if k == "fx" || k.starts_with("fx_") {
                            if !matches!(f.set_key(k, v), Ok(true)) {
                                bad += 1;
                            }
                        }
                    }
                    *f = f.clamped();
                }
            }
            if let Ok(mut g) = WIDE_P.lock() {
                if let Some(w) = g.as_mut() {
                    for (k, v) in &p.pairs {
                        if k.starts_with("wide_") && !matches!(w.set_key(k, v), Ok(true)) {
                            bad += 1;
                        }
                    }
                    *w = w.clamped();
                }
            }
            let fb = |k: &str, cur: bool| get(k).and_then(crate::config::parse_bool).unwrap_or(cur);
            let ff = |k: &str, cur: f32| get(k).and_then(|v| v.parse::<f32>().ok()).filter(|x| x.is_finite()).unwrap_or(cur);
            mfx_post_from_ovl(
                fb("movie_deband", MFX_DEBAND.load(Relaxed)),
                fb("movie_cas", MFX_CAS.load(Relaxed)),
                ff("movie_cas_strength", f32::from_bits(MFX_CAS_STR.load(Relaxed))),
                ff("movie_deband_strength", f32::from_bits(MFX_DB_STR.load(Relaxed))),
            );
            gcas_from_ovl(fb("game_cas", GCAS_ON.load(Relaxed)), ff("game_cas_strength", f32::from_bits(GCAS_STR.load(Relaxed))));
            let mut sc_n = 0;   // artistic Scene keys of the preset
            if let Some(mut c) = SCENE_P.lock().ok().and_then(|g| *g) {
                for (k, v) in &p.pairs {
                    if crate::presets::is_scene_look_key(k) {
                        if matches!(c.set_key(k, v), Ok(true)) {
                            sc_n += 1;
                        } else {
                            bad += 1;
                        }
                    }
                }
                if sc_n > 0 {
                    if let Ok(mut g) = SCENE_PENDING.lock() {
                        *g = Some(c.clamped());
                    }
                }
            }
            preset_msg(2, &p.name);
            custom_preset_set(&p.name);
            log(&format!("presets: loaded '{}' ({} keys{})", p.name, p.pairs.len(), if bad > 0 { format!(", {} values ignored", bad) } else { String::new() }));
        }
        3 => {
            let mut l = presets_list();
            let n = name.trim().to_string();
            if crate::presets::remove(&mut l, &n) {
                let res = presets_dir().map(|d| crate::presets::delete_one(&d, &n));
                match res {
                    Some(Ok(existed)) => {
                        presets_refresh(l);
                        preset_msg(3, &n);
                        if PRESET_LAST.lock().map(|l| *l == n).unwrap_or(false) {
                            // the deleted preset was the Custom one: nothing left to recall
                            if let Ok(mut l) = PRESET_LAST.lock() {
                                l.clear();
                            }
                            toml_save_kv("preset_last", "\"\"".to_string());
                        }
                        log(&format!("presets: deleted '{}' ({}){}", n, crate::presets::file_name(&n), if existed { "" } else { ": file already missing" }));
                    }
                    Some(Err(e)) => {
                        preset_msg(6, &n);
                        log(&format!("presets: deleting {} failed ({})", crate::presets::file_name(&n), e));
                    }
                    None => preset_msg(6, &n),
                }
            } else {
                preset_msg(5, name);
            }
        }
        4 => {
            let look = FX.lock().ok().and_then(|g| *g).map(|f| f.look).unwrap_or(0).max(0) as usize;
            preset_msg(7, crate::fx::look_label(look, UI_LANG.load(Relaxed)));
            log(&format!("presets: Look '{}' reset to its built-in values", crate::fx::LOOKS[look.min(crate::fx::LOOKS.len() - 1)].id));
        }
        _ => log(&format!("presets: unknown request {}", req)),
    }
}

/// Writes only welcome_on_start to the TOML config (preserving all other keys).
pub(super) fn welcome_save(on: bool) {
    let Some(st) = STATE.get() else { return };
    let path = crate::paths::config_write(&st.dir);   // RetrOrbis\grim\config.toml
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let out = crate::overlay::save_keys(&text, &[("welcome_on_start", on)]);
    if let Err(e) = std::fs::write(&path, out) {
        log(&format!("welcome: saving welcome_on_start failed ({})", e));
    }
}

pub(super) unsafe extern "system" fn wgl_get_proc_hook(name: *const c_char) -> usize {
    let orig: WglGetProcAddress = std::mem::transmute(ORIG_WGP.load(Relaxed));
    let p = orig(name);
    if p < 4 || p == usize::MAX || name.is_null() {
        return p;
    }
    let n = CStr::from_ptr(name).to_string_lossy().to_string();
    catch_unwind(AssertUnwindSafe(|| {
        let (store, hook): (&AtomicUsize, usize) = match n.as_str() {
            "glShaderSource" => (&ORIG_SHSRC, shader_source_hook as *const () as usize),
            "glCompileShader" => (&ORIG_COMPILE, compile_hook as *const () as usize),
            "glAttachShader" => (&ORIG_ATTACH, attach_hook as *const () as usize),
            "glUseProgram" => (&ORIG_USEPROG, use_program_hook as *const () as usize),
            "glBindFramebuffer" => (&ORIG_BINDFBO, bind_fbo_hook as *const () as usize),
            "glActiveTexture" => (&ORIG_ACTTEX, active_texture_hook as *const () as usize),
            "glBindSampler" => (&ORIG_BINDSAMP, bind_sampler_hook as *const () as usize),
            "glBindSamplers" => (&ORIG_BINDSAMPS, bind_samplers_hook as *const () as usize),
            "glSamplerParameteri" => (&ORIG_SAMPPAR, sampler_param_hook as *const () as usize),
            "glDrawElements" => (&ORIG_DRAWEL, draw_elements_hook as *const () as usize),
            "glDrawArrays" => (&ORIG_DRAWARR, draw_arrays_hook as *const () as usize),
            "glDrawRangeElements" => (&ORIG_DRAWRANGE, draw_range_hook as *const () as usize),
            "glDrawElementsBaseVertex" => (&ORIG_DRAWBV, draw_bv_hook as *const () as usize),
            "glCompressedTexImage2D" if MATLOG_ON.load(Relaxed) => (&ORIG_CTEX, compressed_tex_image_2d_hook as *const () as usize),
            "glCompressedTexImage2DARB" if MATLOG_ON.load(Relaxed) => (&ORIG_CTEX_ARB, compressed_tex_image_2d_arb_hook as *const () as usize),
            "glFramebufferTexture2D" if T_DIAG.load(Relaxed) => (&ORIG_FBTEX2D, fb_tex2d_hook as *const () as usize),
            "glFramebufferTexture" if T_DIAG.load(Relaxed) => (&ORIG_FBTEX, fb_tex_hook as *const () as usize),
            "glFramebufferRenderbuffer" if T_DIAG.load(Relaxed) => (&ORIG_FBRB, fb_rb_hook as *const () as usize),
            "glDrawBuffers" if T_DIAG.load(Relaxed) => (&ORIG_DRAWBUFS, draw_buffers_hook as *const () as usize),
            "glBlitFramebuffer" if T_DIAG.load(Relaxed) => (&ORIG_BLIT, blit_hook as *const () as usize),
            "glRenderbufferStorage" if T_DIAG.load(Relaxed) => (&ORIG_RBSTORE, rb_storage_hook as *const () as usize),
            _ => return p,
        };
        if store.load(Relaxed) == 0 {
            log_verbose(&format!("gl: wrapper installed for {}", n));
        }
        store.store(p, Relaxed);
        hook
    }))
    .unwrap_or(p)
}

/// Worker thread: capture_key (default F8) captures a frame.
pub(super) fn key_thread() {
    // GetAsyncKeyState is resolved at runtime (no new static import from user32)
    let f = unsafe {
        let m = LoadLibraryA(b"user32.dll\0".as_ptr() as *const c_char);
        if m.is_null() { 0 } else { GetProcAddress(m, b"GetAsyncKeyState\0".as_ptr() as *const c_char) as usize }
    };
    if f == 0 {
        log("gl: GetAsyncKeyState not found, capture key disabled (automatic capture remains)");
        return;
    }
    let get_key: unsafe extern "system" fn(i32) -> i16 = unsafe { std::mem::transmute(f) };
    let mut last = std::time::Instant::now() - std::time::Duration::from_secs(5);
    loop {
        std::thread::sleep(std::time::Duration::from_millis(40));
        let vk = CAPTURE_VK.load(Relaxed) as i32;
        if vk == 0 {
            continue;
        }
        let down = unsafe { get_key(vk) } as u16 & 0x8000 != 0;
        if down && last.elapsed().as_millis() > 1500 {
            last = std::time::Instant::now();
            start_capture("capture key");
        }
    }
}


// ---------------------------------------------------------------- overlay Dear ImGui (src/retrorbis-grim-loader/native/retrorbis_grim_ovl.cpp)
#[repr(C)]
pub(super) struct RetrOrbisOvl {
    version: *const c_char,
    room: [u8; 64],
    room_state: i32,
    replaced: u32,
    missing: u32,
    frame: u32,
    anim_frames: u32,
    key_vk: i32,
    start_shader_fix: i32,
    start_gl_trace: i32,
    save_status: i32,
    hd_images: i32,
    hd_shader_fix: i32,
    hd_sampler_fix: i32,
    gl_trace: i32,
    hd_anim_patch: i32,
    ab_orig: i32,
    req_capture: i32,
    req_save: i32,
    visible: i32,
    fx: *mut crate::fx::FxParams,
    fx_dead: i32,
    req_fx_reset: i32,
    snm_on: i32,
    snm_frames: u32,
    snm_video: [u8; 32],
    hd_depth: i32,
    hd_depth_state: i32,
    ui_scale: f32,
    diag_on: i32,
    zf_text: [u8; 200],
    req_look: i32,
    look_items: [u8; 400],
    wide: *mut WideParams,
    wide_state: i32,
    wide_mode: i32,
    wide_key_vk: i32,
    req_wide_reset: i32,
    // Input/cursor, welcome dialog, screenshot, and screen kind state.
    wide_cursor_fix: i32,
    welcome_show: i32,
    welcome_on: i32,
    welcome_close: i32,
    welcome_never: i32,
    req_shot: i32,
    shot_vk: i32,
    capture_vk: i32,
    screen_kind: i32,
    shot_path: [u8; 200],
    req_tut_reset: i32,
    req_welcome_now: i32,
    // category «Scene»
    scene: *mut crate::scene::SceneParams,
    scene_state: i32,
    scene_key_vk: i32,
    scene_row: [u8; 200],
    // teleport probe (only with teleport_probe = true)
    tp_on: i32,
    tp_req: i32,
    tp_items: [u8; 1024],
    tp_state: [u8; 200],
    // Master at the top of F10
    master_on: i32,
    master_key_vk: i32,
    // List of all 259 backgrounds for single-room jump in F10 > Debug (when teleport_probe = true).
    tp_bgs: [u8; 6144],
    // Degauss in the F12 dissolve (in/out)
    f12_degauss: i32,
    // FPS cap and Degauss audio volume (in/out).
    frame_cap: i32,
    degauss_volume: f32,
    // FPS counter (in/out: F10 checkbox; in: values shown)
    fps_counter: i32,
    fps_value: f32,
    fps_ms: f32,
    // effects on the movies (in/out) and state (in: 1 movie in progress, 2 curve to restart)
    movie_fx: i32,
    movie_fx_wide: i32,
    movie_state: i32,
    // list Movies (test) in F10 (in: debug_tools, list, last outcome; out: mv_req = index + 1)
    debug_tools: i32,
    mv_req: i32,
    mv_items: [u8; 800],
    mv_state: [u8; 200],
    // debanding / CAS sharpening on the movies (in/out)
    movie_deband: i32,
    movie_cas: i32,
    movie_cas_strength: f32,
    // deband strength (in/out)
    movie_deband_strength: f32,
    // game CAS (in/out: box, strength; in: been 0 ok / 2 restart / 3 shader failed)
    game_cas: i32,
    game_cas_strength: f32,
    game_cas_state: i32,
    // out: 1 on the frame the Game sharpness slider is released after an edit
    game_cas_released: i32,
    // in/out: overlay UI language, 0 = English (default), 1 = Italian (toml ui_language)
    ui_lang: i32,
    // welcome date, Debug open state, "Saved" fade, user presets (same order as retrorbis_grim_ovl.cpp)
    build_date: *const c_char,
    debug_open: i32,
    save_alpha: f32,
    preset_req: i32,
    preset_name: [u8; 64],
    preset_items: [u8; 1100],
    preset_msg_code: i32,
    preset_msg_name: [u8; 64],
    preset_msg_alpha: f32,
    // out: 1 on the frame Ctrl+Shift+D is pressed while F10 is open (toggle debug_tools)
    req_debug_toggle: i32,
    // palette, panel opacity, Custom look (same order as retrorbis_grim_ovl.cpp)
    ui_palette: i32,
    ui_opacity: f32,
    custom_active: i32,
    custom_last: [u8; 64],
    // global Transition Speed (same order as retrorbis_grim_ovl.cpp)
    look_fade_ms: i32,
    // playtime tracker, 1998 PS1 Demake Mode, top-right pre-CRT HUD button (same order as retrorbis_grim_ovl.cpp)
    playtime_session_sec: u32,
    playtime_total_sec: u32,
    playtime_launches: u32,
    demake_on: i32,
    noir_on: i32,
    ui_hud_button: i32,
    movie_playing: i32,
    want_text_input: i32,
    // formatted display labels for the 9 user hotkeys (same order as retrorbis_grim_ovl.cpp)
    key_overlay: [u8; 16],
    key_degauss: [u8; 16],
    key_crt: [u8; 16],
    key_scene_all: [u8; 16],
    key_scene: [u8; 16],
    key_wide: [u8; 16],
    key_ab: [u8; 16],
    key_screenshot: [u8; 16],
    key_master: [u8; 16],
}
extern "C" {
    pub(super) fn retrorbis_ovl_frame(s: *mut RetrOrbisOvl, logfn: extern "C" fn(*const c_char)) -> i32;
    // Degauss OSD and secret Degauss button (defined in native/retrorbis_grim_ovl.cpp)
    pub(super) fn retrorbis_ovl_degauss_note();
    pub(super) fn retrorbis_ovl_degauss_take() -> i32;
    pub(super) fn retrorbis_ovl_degauss_skip_on_take() -> i32;   // skip power-on Degauss wave once
    pub(super) fn retrorbis_ovl_shutdown_take() -> i32;          // flush stats.toml on WM_CLOSE / WM_DESTROY
    pub(super) fn retrorbis_ovl_logo_tex() -> u32;
    pub(super) fn retrorbis_ovl_hud_hover() -> i32;
    pub(super) fn retrorbis_ovl_mouse_idle_ms() -> u32;
    pub(super) fn retrorbis_ovl_is_visible() -> i32;
    pub(super) fn retrorbis_ovl_logo_dims(w: *mut i32, h: *mut i32);
    pub(super) fn retrorbis_ovl_hud_set_rect(active: i32, w: i32, h: i32, x0: f32, y0: f32, x1: f32, y1: f32, crt_k: f32);
    pub(super) fn retrorbis_wide_hud_icon(tex: u32, w: i32, h: i32, x0: f32, y0: f32, x1: f32, y1: f32, u0: f32, v0: f32, u1: f32, v1: f32, alpha: f32, glow: f32, logfn: extern "C" fn(*const c_char)) -> i32;
}

/// tells the overlay that a Degauss was triggered (F4, the secret F10 button), so it shows the Degauss OSD.
pub(super) fn degauss_osd_note() {
    unsafe { retrorbis_ovl_degauss_note() };
}
pub(super) static OVL_ON: AtomicBool = AtomicBool::new(false);
pub(super) static OVL_DEAD: AtomicBool = AtomicBool::new(false);
pub(super) static OVL_KEY: AtomicU32 = AtomicU32::new(0x79);
/// True while an F10 text input (search, preset name, BG filter) has keyboard focus.
pub(super) static OVL_TEXT_INPUT: AtomicBool = AtomicBool::new(false);
pub(super) static OVL_START: [AtomicBool; 2] = [AtomicBool::new(false), AtomicBool::new(false)];
pub(super) static OVL_SAVE: AtomicU32 = AtomicU32::new(0);
/// Overlay UI text scale (f32 bits), loaded from ui_scale in TOML and saved via Save to Config.
pub(super) static UI_SCALE: AtomicU32 = AtomicU32::new(0x3F30A3D7); // 0.69
/// overlay UI language (0 = English, 1 = Italian), from the toml ui_language, EN/IT switch in F10, saved with "Save to toml"
pub(super) static UI_LANG: AtomicU32 = AtomicU32::new(0);
/// last cost line of the Z (perf line), for the Depth section of F10 (only with diag)
pub(super) static ZF_LAST_TEXT: Mutex<String> = Mutex::new(String::new());
pub(super) static OVL_VERSION: OnceLock<CString> = OnceLock::new();
/// release date for the welcome box
pub(super) static OVL_DATE: OnceLock<CString> = OnceLock::new();
/// F10 Debug category open (toml ui_debug_open, written as soon as it changes)
pub(super) static DEBUG_OPEN: AtomicBool = AtomicBool::new(false);
/// when "Save to TOML" was pressed (the "Saved" text fades out after ~2 s)
pub(super) static OVL_SAVE_T: Mutex<Option<std::time::Instant>> = Mutex::new(None);
/// user presets (retrorbis_grim-presets.toml), read once at the first overlay frame
pub(super) static PRESETS: Mutex<Option<Vec<crate::presets::Preset>>> = Mutex::new(None);
/// last preset result shown in F10: (code, name, time); code = index + 1 in S::PRESET_MSGS
pub(super) static PRESET_MSG: Mutex<(i32, String, Option<std::time::Instant>)> = Mutex::new((0, String::new(), None));
/// F10 palette (0 = Noir & Gold, 1 = Muertos), toml ui_palette, saved with "Save to TOML"
pub(super) static UI_PALETTE: AtomicU32 = AtomicU32::new(1);   // Calavera Café by default
/// last CRT been (effects CRT flag) seen by the dissolve check, to catch the F10 CRT toggle and F5
pub(super) static CRT_FADE_PREV: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);
/// F10 panel opacity (f32 bits, 0.40..1.00, default 1.00 = opaque), toml ui_opacity, saved with "Save to TOML"
pub(super) static UI_OPACITY: AtomicU32 = AtomicU32::new(0x3F80_0000);
/// show top-right pre-CRT RetrOrbis HUD toggle button (toml ui_hud_button, default true)
pub(super) static UI_HUD_BUTTON: AtomicBool = AtomicBool::new(true);
/// PS1 1998 Demake Mode active for this session (never saved to toml, never overwrites Look)
pub(super) static DEMAKE_ON: AtomicBool = AtomicBool::new(false);
/// Calavera Silver Screen Noir Mode active for this session (never saved to toml, never overwrites Look)
pub(super) static NOIR_ON: AtomicBool = AtomicBool::new(false);
pub(super) static HUD_ANIM: std::sync::Mutex<crate::overlay::HudAnim> = std::sync::Mutex::new(crate::overlay::HudAnim { active_t: 1.0, hover_t: 0.0 });
pub(super) static HUD_LAST_US: AtomicU64 = AtomicU64::new(0);
/// playtime tracker (RetrOrbis\grim\stats.toml)
pub(super) static PLAYTIME_T0: OnceLock<std::time::Instant> = OnceLock::new();
pub(super) static PLAYTIME: Mutex<Option<(String, crate::stats::PlaytimeTracker)>> = Mutex::new(None);

pub(super) fn playtime_now_ms() -> u64 {
    PLAYTIME_T0.get_or_init(std::time::Instant::now).elapsed().as_millis() as u64
}

pub(super) fn playtime_init(dir: &str) {
    let path = crate::paths::stats(dir);
    let loaded = crate::stats::load_stats(std::path::Path::new(&path));
    let now = playtime_now_ms();
    let mut tracker = crate::stats::PlaytimeTracker::start(loaded, now);
    let snap = tracker.to_stats();
    if crate::stats::save_stats_atomic(std::path::Path::new(&path), &snap).is_ok() {
        tracker.mark_saved(now);
    }
    log(&format!(
        "stats: playtime tracker ready (total {}, launches {}; path {})",
        crate::stats::format_duration(snap.total_seconds),
        snap.launches,
        path
    ));
    if let Ok(mut g) = PLAYTIME.lock() {
        *g = Some((path, tracker));
    }
}

pub(super) fn playtime_tick() {
    let now = playtime_now_ms();
    let mut to_save: Option<(String, crate::stats::PlayStats)> = None;
    if let Ok(mut g) = PLAYTIME.try_lock() {
        if let Some((path, tracker)) = g.as_mut() {
            if tracker.tick(now) {
                to_save = Some((path.clone(), tracker.to_stats()));
                tracker.mark_saved(now);
            }
        }
    }
    if let Some((path, st)) = to_save {
        let _ = crate::stats::save_stats_atomic(std::path::Path::new(&path), &st);
    }
}

pub(super) fn playtime_flush() {
    let now = playtime_now_ms();
    let mut to_save: Option<(String, crate::stats::PlayStats)> = None;
    if let Ok(mut g) = PLAYTIME.try_lock() {
        if let Some((path, tracker)) = g.as_mut() {
            let _ = tracker.tick(now);
            if tracker.is_dirty() {
                to_save = Some((path.clone(), tracker.to_stats()));
                tracker.mark_saved(now);
            }
        }
    }
    if let Some((path, st)) = to_save {
        let _ = crate::stats::save_stats_atomic(std::path::Path::new(&path), &st);
    }
}

pub(super) fn playtime_snapshot() -> (u32, u32, u32) {
    let now = playtime_now_ms();
    if let Ok(mut g) = PLAYTIME.try_lock() {
        if let Some((_, tracker)) = g.as_mut() {
            let _ = tracker.tick(now);
            return (
                tracker.session_seconds().min(u32::MAX as u64) as u32,
                tracker.total_seconds().min(u32::MAX as u64) as u32,
                tracker.launches().min(u32::MAX as u64) as u32,
            );
        }
    }
    (0, 0, 0)
}
/// a user preset is the active look ("Custom"), toml preset_custom (saved with "Save to TOML")
pub(super) static CUSTOM_ACTIVE: AtomicBool = AtomicBool::new(false);
/// last used user preset for the "Custom" entry, toml preset_last (written as soon as it changes)
pub(super) static PRESET_LAST: Mutex<String> = Mutex::new(String::new());
/// Scene values read from retrorbis_grim.toml at startup (built-in Looks and Reset bring the preset Scene keys back to these)
pub(super) static SCENE_BASE: Mutex<Option<crate::scene::SceneParams>> = Mutex::new(None);
/// Scene values shown and applied at the next overlay frame (preset load, back to a built-in Look)
pub(super) static SCENE_PENDING: Mutex<Option<crate::scene::SceneParams>> = Mutex::new(None);
/// Builds the NUL-separated list of 259 backgrounds for F10 > Debug once.
#[cfg(feature = "dev-tools")] pub(super) static TP_BGS: OnceLock<Vec<u8>> = OnceLock::new();

pub(super) extern "C" fn ovl_log(s: *const c_char) {
    if !s.is_null() {
        log(&format!("overlay: {}", unsafe { CStr::from_ptr(s) }.to_string_lossy()));
    }
}

pub(super) fn overlay_save() -> bool {
    let Some(st) = STATE.get() else { return false };
    let path = crate::paths::config_write(&st.dir);   // RetrOrbis\grim\config.toml
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let keys = [
        ("hd_images", T_HD_IMAGES.load(Relaxed)),
        ("hd_sampler_fix", T_SAMPLER_FIX.load(Relaxed)),
        ("hd_shader_fix", T_SHADER_FIX.load(Relaxed)),
        ("gl_trace", T_GL_TRACE.load(Relaxed)),
        ("hd_depth", T_HD_DEPTH.load(Relaxed)),
        ("wide_cursor_fix", WIDE_CURSOR_FIX.load(Relaxed)),
        ("welcome_on_start", WELCOME_ON.load(Relaxed)),
        ("ui_debug_open", DEBUG_OPEN.load(Relaxed)),
    ];
    let mut out = crate::overlay::save_keys(&text, &keys);
    if let Some(fx) = FX.lock().ok().and_then(|g| *g) {
        out = crate::overlay::save_kv(&out, &fx.toml_pairs());
    }
    if let Some(w) = wide_params() {
        out = crate::overlay::save_kv(&out, &w.toml_pairs());
    }
    if let Some(p) = SCENE_P.lock().ok().and_then(|g| *g) {
        out = crate::overlay::save_kv(&out, &p.toml_pairs());
    }
    out = crate::overlay::save_kv(&out, &[("ui_scale", format!("{:.2}", f32::from_bits(UI_SCALE.load(Relaxed))))]);
    out = crate::overlay::save_kv(&out, &crate::config::ui_language_save_pairs(UI_LANG.load(Relaxed)));
    out = crate::overlay::save_kv(&out, &crate::config::ui_look_save_pairs(UI_PALETTE.load(Relaxed), f32::from_bits(UI_OPACITY.load(Relaxed)), CUSTOM_ACTIVE.load(Relaxed)));
    out = crate::overlay::save_kv(&out, &crate::config::look_fade_save_pairs(crate::fade::fade_ms()));
    out = crate::overlay::save_kv(&out, &crate::config::hud_button_save_pairs(UI_HUD_BUTTON.load(Relaxed)));
    out = crate::overlay::save_kv(&out, &crate::config::pacing_save_pairs(PACE_CAP.load(Relaxed), f32::from_bits(SND_VOL.load(Relaxed)), F12_DEGAUSS.load(Relaxed)));
    out = crate::overlay::save_kv(&out, &crate::config::r4afix_save_pairs(FPS_COUNTER.load(Relaxed)));
    out = crate::overlay::save_kv(&out, &crate::config::movie_fx_save_pairs(MFX_ON.load(Relaxed), MFX_WIDE.load(Relaxed), &MFX_ONLY.lock().map(|s| s.clone()).unwrap_or_default(), &MFX_EXCL.lock().map(|s| s.clone()).unwrap_or_default()));
    out = crate::overlay::save_kv(&out, &crate::config::movie_post_save_pairs(MFX_DEBAND.load(Relaxed), MFX_CAS.load(Relaxed), f32::from_bits(MFX_CAS_STR.load(Relaxed)), f32::from_bits(MFX_DB_STR.load(Relaxed))));   // (+ deband strength)
    out = crate::overlay::save_kv(&out, &crate::config::game_cas_save_pairs(GCAS_ON.load(Relaxed), f32::from_bits(GCAS_STR.load(Relaxed))));
    match std::fs::write(&path, out) {
        Ok(_) => {
            log("overlay: toml saved");
            true
        }
        Err(e) => {
            log(&format!("overlay: saving the toml failed ({})", e));
            false
        }
    }
}

/// Called every SDL_GL_SwapWindow; any error or panic disables the overlay for the rest of the session.
pub(super) fn overlay_frame() {
    if !OVL_ON.load(Relaxed) || OVL_DEAD.load(Relaxed) {
        return;
    }
    let r = catch_unwind(AssertUnwindSafe(|| {
        let mut s: RetrOrbisOvl = unsafe { std::mem::zeroed() };
        s.version = OVL_VERSION.get_or_init(|| CString::new(crate::VERSION).unwrap()).as_ptr();
        if let Ok(r) = ROOM.lock() {
            for (i, b) in r.0.bytes().take(63).enumerate() {
                s.room[i] = b;
            }
            s.room_state = if AB_ORIG.load(Relaxed) { 5 } else { r.1 };
        }
        // the background really drawn now (HD texture in use), not the last .bm opened
        if !AB_ORIG.load(Relaxed) && FRAME.load(Relaxed).wrapping_sub(DRAWN_FRAME.load(Relaxed)) < 30 {
            if let Ok(d) = DRAWN.lock() {
                if !d.is_empty() {
                    s.room = [0; 64];
                    for (i, b) in d.bytes().take(63).enumerate() {
                        s.room[i] = b;
                    }
                    if s.room_state != 7 {
                        s.room_state = 1;
                    }
                }
            }
        }
        s.replaced = REPL_SET.lock().map(|x| x.len() as u32).unwrap_or(0);
        s.missing = NO_PNG.lock().map(|x| x.len() as u32).unwrap_or(0);
        s.frame = FRAME.load(Relaxed);
        s.anim_frames = ANIM_FRAMES_N.load(Relaxed);
        s.snm_on = SNM_ON.load(Relaxed) as i32;
        s.snm_frames = SNM_HD_N.load(Relaxed);
        if let Ok(v) = SNM_LAST.lock() {
            for (i, b) in v.bytes().take(31).enumerate() {
                s.snm_video[i] = b;
            }
        }
        s.hd_anim_patch = if ANIM_ON.load(Relaxed) { 1 + ANIM_REGIONS_N.load(Relaxed).min(i32::MAX as u32 - 1) as i32 } else { 0 };
        s.ab_orig = AB_ORIG.load(Relaxed) as i32;
        s.key_vk = OVL_KEY.load(Relaxed) as i32;
        s.start_shader_fix = OVL_START[0].load(Relaxed) as i32;
        s.start_gl_trace = OVL_START[1].load(Relaxed) as i32;
        s.save_status = OVL_SAVE.load(Relaxed) as i32;
        // "Saved" / "Save Failed" fades out ~2 s after the click
        if s.save_status != 0 {
            let age = OVL_SAVE_T.lock().ok().and_then(|t| *t).map(|t| t.elapsed().as_millis()).unwrap_or(u128::MAX);
            s.save_alpha = crate::overlay::msg_alpha(age);
            if s.save_alpha <= 0.0 {
                OVL_SAVE.store(0, Relaxed);
                s.save_status = 0;
            }
        }
        s.build_date = OVL_DATE.get_or_init(|| CString::new(crate::RELEASE_DATE).unwrap()).as_ptr();
        s.debug_open = DEBUG_OPEN.load(Relaxed) as i32;
        presets_to_ovl(&mut s);
        s.ui_palette = UI_PALETTE.load(Relaxed) as i32;
        s.ui_opacity = f32::from_bits(UI_OPACITY.load(Relaxed));
        s.look_fade_ms = crate::fade::fade_ms() as i32;
        let (pt_sess, pt_tot, pt_launches) = playtime_snapshot();
        s.playtime_session_sec = pt_sess;
        s.playtime_total_sec = pt_tot;
        s.playtime_launches = pt_launches;
        s.demake_on = DEMAKE_ON.load(Relaxed) as i32;
        s.noir_on = NOIR_ON.load(Relaxed) as i32;
        s.ui_hud_button = UI_HUD_BUTTON.load(Relaxed) as i32;
        s.movie_playing = (FILM_ACTIVE.load(Relaxed) || MFX_ACTIVE.load(Relaxed)) as i32;
        let copy_key = |dst: &mut [u8; 16], raw: &str| {
            let lbl = crate::overlay::format_key_label(raw);
            for (i, b) in lbl.bytes().take(15).enumerate() {
                dst[i] = b;
            }
        };
        if let Some(st) = STATE.get() {
            copy_key(&mut s.key_overlay, &st.cfg.overlay_key);
            copy_key(&mut s.key_degauss, &st.cfg.degauss_key);
            copy_key(&mut s.key_crt, &st.cfg.crt_key);
            copy_key(&mut s.key_scene_all, &st.cfg.scene_all_key);
            copy_key(&mut s.key_scene, &st.cfg.scene_key);
            copy_key(&mut s.key_wide, &st.cfg.wide_key);
            copy_key(&mut s.key_ab, &st.cfg.ab_key);
            copy_key(&mut s.key_screenshot, &st.cfg.screenshot_key);
            copy_key(&mut s.key_master, &st.cfg.master_key);
        }
        s.custom_active = CUSTOM_ACTIVE.load(Relaxed) as i32;
        if let Ok(l) = PRESET_LAST.lock() {
            for (i, b) in l.bytes().take(63).enumerate() {
                s.custom_last[i] = b;
            }
        }
        s.hd_images = T_HD_IMAGES.load(Relaxed) as i32;
        s.hd_shader_fix = T_SHADER_FIX.load(Relaxed) as i32;
        s.hd_sampler_fix = T_SAMPLER_FIX.load(Relaxed) as i32;
        s.gl_trace = T_GL_TRACE.load(Relaxed) as i32;
        s.hd_depth = T_HD_DEPTH.load(Relaxed) as i32;
        s.ui_scale = f32::from_bits(UI_SCALE.load(Relaxed));
        s.ui_lang = UI_LANG.load(Relaxed) as i32;
        s.diag_on = T_DIAG.load(Relaxed) as i32;
        if let Ok(l) = ZF_LAST_TEXT.lock() {
            for (i, b) in l.bytes().take(199).enumerate() {
                s.zf_text[i] = b;
            }
        }
        // Look names in the overlay UI language (English names in EN mode)
        for (i, b) in crate::fx::look_items(UI_LANG.load(Relaxed)).into_iter().take(399).enumerate() {
            s.look_items[i] = b;
        }
        let has_z = ZF_PROGS.lock().map(|m| m.values().any(|v| v.is_some())).unwrap_or(false);
        s.hd_depth_state = if !ZF_ANY.load(Relaxed) || (!has_z && FRAME.load(Relaxed) > 600 && ZF_LOGN.load(Relaxed) == 0) {
            0
        } else if FRAME.load(Relaxed).wrapping_sub(ZF_STATE_FRAME.load(Relaxed)) > 30 {
            4
        } else {
            ZF_STATE.load(Relaxed) as i32
        };
        let mut fx = FX.lock().ok().and_then(|g| *g);
        if let Some(f) = fx.as_mut() {
            f.lut_cur = LUT_CUR.load(Relaxed);
            s.fx = f as *mut crate::fx::FxParams;
        }
        s.fx_dead = FX_DEAD.load(Relaxed) as i32;
        let mut wp = wide_params();
        if let Some(w) = wp.as_mut() {
            s.wide = w as *mut WideParams;
            let (ww, wh) = (WIDE_W.load(Relaxed) as i32, WIDE_H.load(Relaxed) as i32);
            s.wide_state = if !WIDE_ON.load(Relaxed) { 0 } else if WIDE_DEAD.load(Relaxed) { 5 } else if !crate::wide::aspect_ok(ww, wh) { 3 } else if w.q2 == 0 { 2 } else if WIDE_ACTIVE.load(Relaxed) && FRAME.load(Relaxed).wrapping_sub(WIDE_PRESENT_FRAME.load(Relaxed)) < 30 { 1 } else { 4 };
            s.wide_mode = WIDE_MODE.load(Relaxed) as i32;
            s.wide_key_vk = WIDE_VK.load(Relaxed) as i32;
        }
        s.wide_cursor_fix = WIDE_CURSOR_FIX.load(Relaxed) as i32;
        s.welcome_on = WELCOME_ON.load(Relaxed) as i32;
        s.welcome_show = welcome_ready() as i32;
        s.shot_vk = SHOT_VK.load(Relaxed) as i32;
        s.capture_vk = CAPTURE_VK.load(Relaxed) as i32;
        s.screen_kind = WIDE_KIND_NOW.load(Relaxed) as i32;
        if let Ok(pth) = SHOT_LAST.try_lock() {
            for (i, b) in pth.bytes().take(199).enumerate() {
                s.shot_path[i] = b;
            }
        }
        let mut scp = SCENE_P.lock().ok().and_then(|g| *g);
        if let Some(pd) = SCENE_PENDING.lock().ok().and_then(|mut g| g.take()) {
            // Scene values from a preset (or back to the startup values): shown now, applied after the frame like an F10 edit
            if scp.is_some() {
                scp = Some(pd);
            }
        }
        if let Some(p) = scp.as_mut() {
            s.scene = p as *mut crate::scene::SceneParams;
            s.scene_state = scene_state(p);
            s.scene_key_vk = if SCENE_CFG.load(Relaxed) { SCENE_VK.load(Relaxed) as i32 } else { 0 };
            if let Ok(t) = SCENE_ROW_TEXT.try_lock() {
                for (i, b) in t.bytes().take(199).enumerate() {
                    s.scene_row[i] = b;
                }
            }
        }
        #[cfg(feature = "dev-tools")]
        if TP_ON.load(Relaxed) || DEBUG_TOOLS.load(Relaxed) {
            s.tp_on = if TOUR.try_lock().map(|g| g.as_ref().map(|t| !t.done).unwrap_or(false)).unwrap_or(false) { 2 } else { 1 };
            // destination notes in the overlay UI language
            for (i, b) in crate::teleport::items_lang(1023, UI_LANG.load(Relaxed)).into_iter().enumerate() {
                s.tp_items[i] = b;
            }
            if let Ok(t) = TP_STATE.try_lock() {
                let shown = t.clone();
                for (i, b) in shown.bytes().take(199).enumerate() {
                    s.tp_state[i] = b;
                }
            }
            let bl = TP_BGS.get_or_init(|| crate::teleport::bg_items(6144));
            s.tp_bgs[..bl.len()].copy_from_slice(bl);
        }
        s.f12_degauss = F12_DEGAUSS.load(Relaxed) as i32;
        s.frame_cap = PACE_CAP.load(Relaxed) as i32;
        // FPS counter (measured only if on)
        fps_counter_tick();
        s.fps_counter = FPS_COUNTER.load(Relaxed) as i32;
        s.movie_fx = MFX_ON.load(Relaxed) as i32;
        s.movie_fx_wide = MFX_WIDE.load(Relaxed) as i32;
        s.movie_state = mfx_state();
        s.movie_deband = MFX_DEBAND.load(Relaxed) as i32;
        s.movie_cas = MFX_CAS.load(Relaxed) as i32;
        s.movie_cas_strength = f32::from_bits(MFX_CAS_STR.load(Relaxed));
        s.movie_deband_strength = f32::from_bits(MFX_DB_STR.load(Relaxed));
        s.game_cas = GCAS_ON.load(Relaxed) as i32;
        s.game_cas_strength = f32::from_bits(GCAS_STR.load(Relaxed));
        s.game_cas_state = gcas_state();
        s.debug_tools = DEBUG_TOOLS.load(Relaxed) as i32;
        #[cfg(feature = "dev-tools")]
        if DEBUG_TOOLS.load(Relaxed) {
            let it = mv_items();
            s.mv_items[..it.len().min(800)].copy_from_slice(&it[..it.len().min(800)]);
            if let Ok(t) = MV_STATE.try_lock() {
                // EN display of the Italian "started" status
                let shown = t.clone();
                for (i, b) in shown.bytes().take(199).enumerate() {
                    s.mv_state[i] = b;
                }
            }
        }
        let fm = f32::from_bits(FPS_EMA_MS.load(Relaxed));
        s.fps_ms = fm;
        s.fps_value = if fm > 0.0 { 1000.0 / fm } else { 0.0 };
        s.degauss_volume = f32::from_bits(SND_VOL.load(Relaxed));
        s.master_on = MASTER_ON.load(Relaxed) as i32;
        s.master_key_vk = MASTER_VK.load(Relaxed) as i32;
        let before_state = match (fx.as_ref(), wp.as_ref(), scp.as_ref()) {
            (Some(f0), Some(w0), Some(sp0)) => Some(crate::fade::ToggleSnapshot::capture(f0, w0, sp0, s.game_cas != 0)),
            _ => None,
        };
        let rc = unsafe { retrorbis_ovl_frame(&mut s, ovl_log) };
        OVL_TEXT_INPUT.store(s.want_text_input != 0, Relaxed);
        if rc != 0 {
            return rc;
        }
        // built-in Look, Custom preset load, Reset to Built-in, Defaults of Color & Effects / CRT & Glass:
        // dissolve from what is on screen (started before the new values are stored below)
        if s.req_look != 0 || s.req_fx_reset != 0 || s.req_wide_reset != 0 || s.preset_req == 2 || s.preset_req == 4 {
            let why = match (s.req_look != 0, s.preset_req) {
                (true, 4) => "Reset to Built-in",
                (true, _) => "a built-in Look",
                (false, 2) => "a Custom preset load",
                _ => "Defaults",
            };
            look_fade_begin(why);
        }
        // smooth transition (look_fade_ms) on ANY individual effect toggle in F10 (sliders stay instant/live).
        if let Some(f) = fx.as_ref() {
            CRT_FADE_PREV.store(f.crt, Relaxed);
        }
        if s.req_look == 0 && s.preset_req != 2 && s.preset_req != 4 && s.req_wide_reset == 0 && s.req_fx_reset == 0 {
            if let (Some(b0), Some(f1), Some(w1), Some(sp1)) = (before_state, fx.as_ref(), wp.as_ref(), scp.as_ref()) {
                let a1 = crate::fade::ToggleSnapshot::capture(f1, w1, sp1, s.game_cas != 0);
                if let Some(lbl) = b0.diff_label(&a1) {
                    look_fade_begin(lbl);
                }
            }
        }
        #[cfg(feature = "dev-tools")]
        if s.tp_req != 0 && (TP_ON.load(Relaxed) || DEBUG_TOOLS.load(Relaxed)) {   // Debug Mode accepts the background tools too
            match crate::teleport::cmd_of(s.tp_req) {
                Some(c) => {
                    log(&format!("teleport: request from F10: {} (run at the next SDL_PollEvent)", crate::teleport::label(c)));
                    TP_REQ.store(s.tp_req as u32, Relaxed);
                }
                None => log(&format!("teleport: unknown request {}: ignored", s.tp_req)),
            }
        }
        if s.mv_req != 0 {
            mv_request(s.mv_req);
        }
        let lang = if s.ui_lang == 1 { 1 } else { 0 };
        if lang != UI_LANG.load(Relaxed) {
            UI_LANG.store(lang, Relaxed);
            log(&format!("overlay: UI language {} from F10", crate::config::ui_lang_name(lang)));
        }
        if s.ui_scale.is_finite() {
            let u = crate::config::clamp_ui_scale(s.ui_scale);
            if u.to_bits() != UI_SCALE.load(Relaxed) {
                UI_SCALE.store(u.to_bits(), Relaxed);
            }
        }
        if let Some(mut f) = fx {
            if s.req_look != 0 {
                // Look chosen in F10: apply preset toggles and sliders (zone grading on except in Original).
                let idx = f.look;
                f.apply_look(idx);
                log(&format!("effects: Look '{}' ({})", crate::fx::LOOKS[f.look as usize].name, if f.lut != 0 { "zone grading active" } else { "all off" }));
            }
            if s.req_fx_reset != 0 {
                // "Defaults" of Color & Effects = the values of the active Look (built-in) or of the active Custom preset
                let (pairs, src) = defaults_source(f.look);
                crate::wide::reset_color(&mut f, &pairs);
                log(&format!("effects: Color & Effects back to the defaults of {}", src));
            }
            if let Ok(mut g) = FX.lock() {
                *g = Some(f.clamped());
            }
        }
        if let Some(mut w) = wp {
            if s.req_wide_reset != 0 {
                // "Defaults" of CRT & Glass = the values of the active Look (built-in) or of the active Custom preset;
                // display keys (q2, balance, crt_menu, crt_intro, click_edges) stay as they are.
                let look = FX.lock().ok().and_then(|g| *g).map(|f| f.look).unwrap_or(0);
                let (pairs, src) = defaults_source(look);
                let mut fx_now = FX.lock().ok().and_then(|g| *g);
                if let Some(fx0) = fx_now.as_mut() {
                    crate::wide::reset_crt(fx0, &mut w, &pairs);
                    if let Ok(mut g) = FX.lock() {
                        if let Some(cur) = g.as_mut() {
                            cur.crt = fx0.crt;
                            cur.crt_amount = fx0.crt_amount;
                            cur.crt_mask = fx0.crt_mask;
                            cur.crt_curve = fx0.crt_curve;
                        }
                    }
                } else {
                    let mut dummy = crate::fx::FxParams::default();
                    crate::wide::reset_crt(&mut dummy, &mut w, &pairs);
                }
                log(&format!("16:9: CRT & Glass back to the defaults of {}", src));
            }
            let mut w = w.clamped();
            let old_q2 = WIDE_Q2.load(Relaxed);
            let new_q2 = w.q2 != 0;
            if new_q2 != old_q2 {
                if wide_q2_request(new_q2, "F10") {
                    // Keep old q2 for one frame so trans_frame() captures the pre-toggle frame before flipping
                    w.q2 = old_q2 as i32;
                }
            } else {
                WIDE_Q2.store(new_q2, Relaxed);
            }
            if let Ok(mut g) = WIDE_P.lock() {
                *g = Some(w);
            }
        }
        if let Some(p) = scp {
            let p = p.clamped();
            let mut slider_changed = false;
            let mut lights_changed = false;
            let mut lights_toggle = false;
            let mut parts_changed = false;
            let mut parts_toggle = false;
            if let Ok(mut g) = SCENE_P.lock() {
                if let Some(old) = g.as_ref() {
                    if old.reflect_active() != p.reflect_active() {
                        log(&format!("scene: reflections {} from F10 (frame {})", if p.reflect_active() { "ON" } else { "OFF" }, FRAME.load(Relaxed)));
                    }
                    // every slider change (strength or blur) writes a line with the values
                    slider_changed = (old.strength - p.strength).abs() > 0.004 || (old.blur - p.blur).abs() > 0.004;
                    // every switch or slider change of glow, probe, flicker writes a line
                    lights_toggle = old.glow != p.glow || old.probe != p.probe || old.flicker != p.flicker || old.master != p.master;
                    lights_changed = lights_toggle
                        || (old.glow_strength - p.glow_strength).abs() > 0.004 || (old.probe_strength - p.probe_strength).abs() > 0.004
                        || (old.flicker_strength - p.flicker_strength).abs() > 0.004;
                    parts_toggle = old.particles != p.particles || old.master != p.master;
                    parts_changed = parts_toggle || (old.particles_strength - p.particles_strength).abs() > 0.004;
                    if old.occl != p.occl {
                        log(&format!("scene: occlusion {} from F10 (frame {})", if p.occl != 0 { "ON" } else { "OFF" }, FRAME.load(Relaxed)));
                    }
                }
                *g = Some(p);
            }
            // Throttle slider drag logs to at most one line every 250 ms plus the final settled value.
            let now_ms = MEM_EPOCH.get_or_init(std::time::Instant::now).elapsed().as_millis() as u64;
            if let Ok(mut l) = SCENE_LOG_LIM.lock() {
                slider_changed = l.0.tick(now_ms, slider_changed, false);
                lights_changed = l.1.tick(now_ms, lights_changed, lights_toggle);
                parts_changed = l.2.tick(now_ms, parts_changed, parts_toggle);
            }
            if parts_changed {
                let room = scene_room();
                log(&crate::particles::particles_slider_line(FRAME.load(Relaxed), &room, scene_parts_for(&room), &p));
                if let Ok(mut l) = SCENE_ROOM_LOG.try_lock() {
                    l.clear();
                }
            }
            if slider_changed {
                let room = scene_room();
                let rows = SCENE_ROWS.get().map(|v| v.as_slice()).unwrap_or(&[]);
                log(&crate::scene::slider_line(FRAME.load(Relaxed), &room, crate::scene::row_for(rows, &room), &p));
            }
            if lights_changed {
                let room = scene_room();
                let (lamps, probe) = scene_lights_for(&room);
                log(&crate::lights::lights_slider_line(FRAME.load(Relaxed), &room, &lamps, probe, &p));
                if let Ok(mut l) = SCENE_ROOM_LOG.try_lock() {
                    l.clear(); // the room row in F10 is rewritten with the new state at the next frame
                }
            }
        }
        T_HD_IMAGES.store(s.hd_images != 0, Relaxed);
        T_SHADER_FIX.store(s.hd_shader_fix != 0, Relaxed);
        T_SAMPLER_FIX.store(s.hd_sampler_fix != 0, Relaxed);
        T_GL_TRACE.store(s.gl_trace != 0, Relaxed);
        if T_HD_DEPTH.load(Relaxed) != (s.hd_depth != 0) {
            T_HD_DEPTH.store(s.hd_depth != 0, Relaxed);
            log(&format!("zfix: hd_depth {} from F10 (frame {})", if s.hd_depth != 0 { "ON" } else { "OFF" }, FRAME.load(Relaxed)));
        }
        if (s.master_on != 0) != MASTER_ON.load(Relaxed) {
            MASTER_REQ.store(s.master_on, Relaxed);
        }
        F12_DEGAUSS.store(s.f12_degauss != 0, Relaxed);
        let cap = crate::config::frame_cap_from_slider(s.frame_cap);
        if cap != PACE_CAP.load(Relaxed) {
            PACE_CAP.store(cap, Relaxed);
            PACE_NEXT.store(0, Relaxed);   // the grid restarts from now with the new cap
            log(&format!("frame_cap {} from F10 (0 = unlimited)", cap));
        }
        SND_VOL.store(crate::config::volume_step(s.degauss_volume).to_bits(), Relaxed);
        mfx_from_ovl(s.movie_fx != 0, s.movie_fx_wide != 0);
        mfx_post_from_ovl(s.movie_deband != 0, s.movie_cas != 0, s.movie_cas_strength, s.movie_deband_strength); // (+ deband strength)
        gcas_from_ovl(s.game_cas != 0, s.game_cas_strength);
        if s.game_cas_released != 0 {
            // one line when the "Game sharpness" slider is released
            log(&format!("game fx: game CAS strength {:.2} (Game sharpness slider released)", crate::moviefx::game_cas_clamp(s.game_cas_strength)));
        }
        if (s.fps_counter != 0) != FPS_COUNTER.load(Relaxed) {   // FPS counter toggle from F10
            FPS_COUNTER.store(s.fps_counter != 0, Relaxed);
            log(&format!("overlay: FPS counter {} from F10", if s.fps_counter != 0 { "ON" } else { "OFF" }));
        }
        let want = crate::overlay::ab_next(AB_ORIG.load(Relaxed), false, s.ab_orig != 0);
        if want != AB_ORIG.load(Relaxed) {
            unsafe { ab_set(want) };
        }
        if s.req_capture != 0 {
            start_capture("overlay");
        }
        if (s.wide_cursor_fix != 0) != WIDE_CURSOR_FIX.load(Relaxed) {
            WIDE_CURSOR_FIX.store(s.wide_cursor_fix != 0, Relaxed);
            log(&format!("16:9: cursor following the pointer {} from F10", if s.wide_cursor_fix != 0 { "ON" } else { "OFF" }));
        }
        if (s.welcome_on != 0) != WELCOME_ON.load(Relaxed) {
            WELCOME_ON.store(s.welcome_on != 0, Relaxed);
        }
        if s.welcome_close != 0 && !WELCOME_DONE.swap(true, Relaxed) {
            log(&format!("welcome: closed (frame {}){}", FRAME.load(Relaxed), if s.welcome_never != 0 { "; 'do not show again' -> welcome_on_start = false saved in the toml" } else { "" }));
            if s.welcome_never != 0 {
                WELCOME_ON.store(false, Relaxed);
                welcome_save(false);
            }
        }
        if s.req_shot != 0 {
            SHOT_REQ.store(true, Relaxed);
        }
        if s.req_tut_reset != 0 {
            // Reset Tutorial: re-enable the Welcome dialog and persist immediately to TOML.
            WELCOME_ON.store(true, Relaxed);
            welcome_save(true);
            log("welcome: tutorials reset (welcome_on_start = true saved in the toml)");
        }
        if s.req_welcome_now != 0 {
            WELCOME_DONE.store(false, Relaxed);
            if let Ok(mut t) = WELCOME_T0.lock() {
                *t = std::time::Instant::now().checked_sub(std::time::Duration::from_millis(crate::overlay::WELCOME_DELAY_MS as u64));
            }
            WELCOME_ON.store(true, Relaxed);
            log("welcome: shown now from F10");
        }
        if (s.debug_open != 0) != DEBUG_OPEN.load(Relaxed) {
            DEBUG_OPEN.store(s.debug_open != 0, Relaxed);
            toml_save_bool("ui_debug_open", s.debug_open != 0);
            log(&format!("overlay: Debug category {} (ui_debug_open saved in the toml)", if s.debug_open != 0 { "opened" } else { "closed" }));
        }
        let pal = match s.ui_palette { 0 => 0, 1 => 1, _ => 2 };   // 2 = Calavera Café Royale
        if pal != UI_PALETTE.load(Relaxed) {
            UI_PALETTE.store(pal, Relaxed);
            log(&format!("overlay: palette {} from F10 (ui_palette, kept with Save to TOML)", crate::config::palette_name(pal)));
        }
        let op = crate::config::clamp_opacity(s.ui_opacity);
        if op.to_bits() != UI_OPACITY.load(Relaxed) {
            UI_OPACITY.store(op.to_bits(), Relaxed);
        }
        let fm = s.look_fade_ms.clamp(0, 1000) as u32;   // global Transition Speed
        if fm != crate::fade::fade_ms() {
            crate::fade::set_fade_ms(fm);
            log(&format!("overlay: Transition Speed {} ms from F10 (look_fade_ms, kept with Save to TOML)", fm));
        }
        let dm = s.demake_on != 0;
        if dm != DEMAKE_ON.load(Relaxed) {
            look_fade_begin(if dm { "PS1 1998 Demake On" } else { "PS1 1998 Demake Off" });
            DEMAKE_ON.store(dm, Relaxed);
            log(&format!("effects: PS1 1998 Demake Mode {} (session toggle, saved Look untouched)", if dm { "ON" } else { "OFF" }));
        }
        let nr = s.noir_on != 0;
        if nr != NOIR_ON.load(Relaxed) {
            look_fade_begin(if nr { "Calavera Noir On" } else { "Calavera Noir Off" });
            NOIR_ON.store(nr, Relaxed);
            log(&format!("effects: Calavera Silver Screen Noir Mode {} (session toggle, saved Look untouched)", if nr { "ON" } else { "OFF" }));
        }
        let hb = s.ui_hud_button != 0;
        if hb != UI_HUD_BUTTON.load(Relaxed) {
            UI_HUD_BUTTON.store(hb, Relaxed);
            log(&format!("overlay: top-right HUD menu button {} (ui_hud_button, kept with Save to TOML)", if hb { "ON" } else { "OFF" }));
        }
        if unsafe { retrorbis_ovl_shutdown_take() } != 0 {
            playtime_flush();
        }
        if s.req_look != 0 {
            builtin_look(s.preset_req == 4);
        }
        if s.preset_req != 0 {
            let n = String::from_utf8_lossy(&s.preset_name[..s.preset_name.iter().position(|&b| b == 0).unwrap_or(s.preset_name.len())]).to_string();
            preset_action(s.preset_req, &n);
        }
        if unsafe { retrorbis_ovl_degauss_take() } != 0 {   // "Trigger Degauss" button of the secret F10 card = the F4 Degauss
            DEGAUSS_AT.store(FRAME.load(Relaxed), Relaxed);   // Degauss wave only; the centre OSD is shown only by the F4 key
            log("Degauss (secret F10 button)");
        }
        // Look, Custom preset load, Reset to Built-in and Defaults are applied after the CRT watcher above and may change
        // the CRT been: sync the watcher with the stored been so the next frame does not start a second "CRT On/Off (F10)" fade.
        if s.req_look != 0 || s.req_fx_reset != 0 || s.req_wide_reset != 0 || s.preset_req == 2 || s.preset_req == 4 {
            if let Some(c) = FX.lock().ok().and_then(|g| g.map(|f| f.crt)) {
                CRT_FADE_PREV.store(c, Relaxed);
            }
        }
        if s.req_debug_toggle != 0 {
            // secret Ctrl+Shift+D in F10: debug_tools on <-> off, written to the toml right away (in place)
            let on = !DEBUG_TOOLS.load(Relaxed);
            DEBUG_TOOLS.store(on, Relaxed);
            toml_save_bool("debug_tools", on);
            log(&format!("overlay: Debug Mode {} (Ctrl+Shift+D in F10, debug_tools = {} saved in the toml)", if on { "ON" } else { "OFF" }, on));
        }
        if s.req_save != 0 {
            OVL_SAVE.store(if overlay_save() { 1 } else { 2 }, Relaxed);
            if let Ok(mut t) = OVL_SAVE_T.lock() {
                *t = Some(std::time::Instant::now());
            }
        }
        0
    }));
    match r {
        Ok(0) => {}
        Ok(code) => {
            OVL_DEAD.store(true, Relaxed);
            log(&format!("overlay: INITIALISATION FAILED (code {}): overlay disabled, the game continues without it", code));
        }
        Err(_) => {
            OVL_DEAD.store(true, Relaxed);
            log("overlay: PANIC: overlay disabled for this session");
        }
    }
}

