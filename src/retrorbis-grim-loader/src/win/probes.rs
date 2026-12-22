// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
#[allow(unused_imports)]
use super::*;

// ---------------- teleport probe, src/teleport.rs ----------------
pub(super) static TP_ON: AtomicBool = AtomicBool::new(false);
/// Pending teleport command (0 = none; codes from crate::teleport::cmd_of), written by overlay, read in SDL_PollEvent.
// ---------------------------------------------------------------- movie test launcher from F10 > Color ed effects > Movies (test)
// (debug_tools = true in the toml; only available in the debug build). Same mechanism as the teleport: lua_dostring from the game thread
// (SDL_PollEvent) with start_script(retrorbis_mv_go); the safety gate is moviefx::test_gate + one command every 2 s (TP_GATE shared with the teleport).
pub(super) static DEBUG_TOOLS: AtomicBool = AtomicBool::new(false);
/// Pending movie test request from F10: index in MOVIE_STEMS + 1 (0 = none).
pub(super) static TP_REQ: AtomicU32 = AtomicU32::new(0);
pub(super) static TP_HD_UNK: AtomicBool = AtomicBool::new(false);
pub(super) static TP_HD_EVT: AtomicU32 = AtomicU32::new(0);
#[cfg(feature = "dev-tools")]
mod dev_tp {
    use super::*;
    pub(crate) static MV_REQ: AtomicU32 = AtomicU32::new(0);
    pub(crate) static MV_SEQ: AtomicU32 = AtomicU32::new(0);
    /// Active movie test launch (Lua script started, awaiting final status).
    pub(crate) static MV_BUSY: AtomicBool = AtomicBool::new(false);
    pub(crate) static MV_STATE: Mutex<String> = Mutex::new(String::new());
    /// Status watch window: (deadline_ms, last_check_ms, last_status).
    pub(crate) static MV_WATCH: Mutex<(u64, u64, String)> = Mutex::new((0, 0, String::new()));
    pub(crate) static MV_ITEMS: OnceLock<Vec<u8>> = OnceLock::new();
    /// credits.ogv lasts 525 s, so allow up to 15 minutes for completion.
    pub(crate) const MV_WATCH_MS: u64 = 900_000;
    
    pub(crate) fn mv_set_state(t: &str) {
        if let Ok(mut s) = MV_STATE.lock() {
            *s = t.to_string();
        }
    }
    
    pub(crate) fn mv_items() -> &'static Vec<u8> {
        MV_ITEMS.get_or_init(|| {
            let o = MFX_ONLY.lock().map(|s| s.clone()).unwrap_or_default();
            let e = MFX_EXCL.lock().map(|s| s.clone()).unwrap_or_default();
            crate::moviefx::test_items(&o, &e)
        })
    }
    
    pub(crate) fn mv_read_status(l: &TpLua) -> Option<String> {
        unsafe {
            (l.begin)();
            let o = (l.getglobal)(b"retrorbis_mv_status\0".as_ptr() as *const c_char);
            let r = if (l.isstring)(o) != 0 {
                let p = (l.getstring)(o);
                if p.is_null() { None } else { Some(CStr::from_ptr(p).to_string_lossy().chars().take(190).collect::<String>()) }
            } else {
                None
            };
            (l.end)();
            r
        }
    }
    
    /// Called from F10 on the game thread: queues the request for execution on the next SDL_PollEvent.
    pub(crate) fn mv_request(idx1: i32) {
        if !DEBUG_TOOLS.load(Relaxed) || idx1 < 1 || idx1 as usize > crate::moviefx::MOVIE_STEMS.len() {
            return;
        }
        MV_REQ.store(idx1 as u32, Relaxed);
    }
    
    /// Called from SDL_PollEvent: executes the queued F10 movie request and polls Lua status.
    pub(crate) fn mv_tick() {
        if LUA_OFF.load(Relaxed) || !DEBUG_TOOLS.load(Relaxed) {
            return;
        }
        let req = MV_REQ.swap(0, Relaxed);
        if req > 0 {
            mv_run(req as usize - 1, tp_ms());
        }
        if !MV_BUSY.load(Relaxed) {
            return;
        }
        let now = tp_ms();
        let Ok(mut w) = MV_WATCH.try_lock() else { return };
        if now >= w.0 {
            MV_BUSY.store(false, Relaxed);
            log("film fx: movie test: no final result within 15 minutes, no longer following the Lua");
            return;
        }
        if now.saturating_sub(w.1) < 500 {
            return;
        }
        w.1 = now;
        let Some(l) = tp_lua() else { return };
        let e = mv_read_status(&l).unwrap_or_default();
        if e != w.2 {
            let seq = MV_SEQ.load(Relaxed);
            if e.starts_with(&format!("#{} ", seq)) {
                log(&format!("film fx: movie test: Lua result: {} (frame {})", e, FRAME.load(Relaxed)));
                mv_set_state(&e);
                if crate::moviefx::mv_final(&e, seq) {
                    MV_BUSY.store(false, Relaxed);
                }
            }
            w.2 = e;
        }
    }
    
    pub(crate) fn mv_run(i: usize, now: u64) {
        let stem = crate::moviefx::MOVIE_STEMS[i];
        let room = scene_room();
        let kind = WIDE_KIND_NOW.load(Relaxed);
        let f = FRAME.load(Relaxed);
        let tour = TOUR.lock().map(|g| g.as_ref().map(|t| !t.done).unwrap_or(false)).unwrap_or(false);
        if let Err(m) = crate::moviefx::test_gate(&room, WIDE_ON.load(Relaxed), kind, scene_now(f), FILM_ACTIVE.load(Relaxed), MFX_ACTIVE.load(Relaxed), MV_BUSY.load(Relaxed), tour) {
            log(&format!("film fx: ▶ test of {}.ogv from F10 {} (room '{}', screen {}, frame {})", stem, m, room, kind, f));
            mv_set_state(m);
            return;
        }
        if !TP_GATE.lock().map(|mut g| g.allow(now)).unwrap_or(false) {
            log(&format!("film fx: ▶ test of {}.ogv from F10 refused: less than {} ms since the previous Lua command", stem, crate::teleport::MIN_GAP_MS));
            mv_set_state("refused: one command every 2 s");
            return;
        }
        let Some(l) = tp_lua() else {
            mv_set_state("refused: Lua.dll without the exports (see the log)");
            return;
        };
        let seq = MV_SEQ.fetch_add(1, Relaxed) + 1;
        let Some(src) = crate::moviefx::lua_for_movie(stem, seq) else { return };
        let Ok(cs) = CString::new(src.clone()) else { return };
        log(&format!("film fx: ▶ test start {}.ogv from F10 (room {}, frame {}, screen {}, in-game name {}.snm{}): lua_dostring of {} bytes",
            stem, room, f, kind, stem, if crate::moviefx::script_known(stem) { "" } else { ", NOT present in the game scripts: may not start" }, src.len()));
        let rc = unsafe { (l.dostring)(cs.as_ptr()) };
        log(&format!("film fx: movie test #{} lua_dostring -> {} ({})", seq, rc, if rc == 0 { "executed" } else { "Lua ERROR: the command did not start" }));
        if rc != 0 {
            mv_set_state(&format!("lua_dostring returned {} (Lua error)", rc));
            return;
        }
        mv_set_state(&format!("#{} started {}.snm", seq, stem));
        MV_BUSY.store(true, Relaxed);
        if let Ok(mut w) = MV_WATCH.lock() {
            *w = (now + MV_WATCH_MS, 0, String::new());
        }
    }
    
    pub(crate) static TP_STATE: Mutex<String> = Mutex::new(String::new());
    pub(crate) static TP_GATE: Mutex<crate::teleport::Gate> = Mutex::new(crate::teleport::Gate::new());
    pub(crate) static TP_T0: OnceLock<std::time::Instant> = OnceLock::new();
    /// Status watch window: (deadline_ms, last_check_ms, last_status).
    pub(crate) static TP_WATCH: Mutex<(u64, u64, String)> = Mutex::new((0, 0, String::new()));
    #[derive(Clone, Copy)]
    pub(crate) struct TpLua {
        pub(crate) dostring: unsafe extern "C" fn(*const c_char) -> c_int,
        pub(crate) begin: unsafe extern "C" fn(),
        pub(crate) end: unsafe extern "C" fn(),
        pub(crate) getglobal: unsafe extern "C" fn(*const c_char) -> u32,
        pub(crate) isstring: unsafe extern "C" fn(u32) -> c_int,
        pub(crate) getstring: unsafe extern "C" fn(u32) -> *const c_char,
    }
    pub(crate) static TP_LUA: OnceLock<Option<TpLua>> = OnceLock::new();
    
    pub(crate) fn tp_ms() -> u64 {
        TP_T0.get_or_init(std::time::Instant::now).elapsed().as_millis() as u64
    }
    
    pub(crate) fn tp_set_state(t: &str) {
        if let Ok(mut s) = TP_STATE.lock() {
            *s = t.to_string();
        }
    }
    
    /// Probe 0: Lua.dll export (already loaded by the game: only GetModuleHandleA, no LoadLibrary)
    pub(crate) fn tp_lua() -> Option<TpLua> {
        *TP_LUA.get_or_init(|| unsafe {
            let m = GetModuleHandleA(b"lua.dll\0".as_ptr() as *const c_char);
            if m.is_null() {
                log("teleport: Probe 0: Lua.dll not loaded in the process: probe impossible");
                return None;
            }
            let names: [&[u8]; 6] = [b"lua_dostring\0", b"lua_beginblock\0", b"lua_endblock\0", b"lua_getglobal\0", b"lua_isstring\0", b"lua_getstring\0"];
            let mut f = [0usize; 6];
            for (i, n) in names.iter().enumerate() {
                f[i] = GetProcAddress(m, n.as_ptr() as *const c_char) as usize;
            }
            let txt: Vec<String> = names.iter().zip(f.iter()).map(|(n, a)| format!("{} {}", String::from_utf8_lossy(&n[..n.len() - 1]), if *a != 0 { "found" } else { "MISSING" })).collect();
            log(&format!("teleport: Probe 0: Lua.dll loaded; exports: {}", txt.join(", ")));
            if f.iter().any(|a| *a == 0) {
                return None;
            }
            Some(TpLua {
                dostring: std::mem::transmute::<usize, unsafe extern "C" fn(*const c_char) -> c_int>(f[0]),
                begin: std::mem::transmute::<usize, unsafe extern "C" fn()>(f[1]),
                end: std::mem::transmute::<usize, unsafe extern "C" fn()>(f[2]),
                getglobal: std::mem::transmute::<usize, unsafe extern "C" fn(*const c_char) -> u32>(f[3]),
                isstring: std::mem::transmute::<usize, unsafe extern "C" fn(u32) -> c_int>(f[4]),
                getstring: std::mem::transmute::<usize, unsafe extern "C" fn(u32) -> *const c_char>(f[5]),
            })
        })
    }
    
    /// outcome written by our Lua (global retrorbis_tp_status), read between beginblock/endblock
    pub(crate) fn tp_read_status(l: &TpLua) -> Option<String> {
        unsafe {
            (l.begin)();
            let o = (l.getglobal)(b"retrorbis_tp_status\0".as_ptr() as *const c_char);
            let r = if (l.isstring)(o) != 0 {
                let p = (l.getstring)(o);
                if p.is_null() { None } else { Some(CStr::from_ptr(p).to_string_lossy().chars().take(190).collect::<String>()) }
            } else {
                None
            };
            (l.end)();
            r
        }
    }
    
    /// Sequence number of the last command sent to Lua.
    pub(crate) static TP_SEQ: AtomicU32 = AtomicU32::new(0);
    /// Active automated background tour state.
    pub(crate) static TOUR: Mutex<Option<crate::teleport::Tour>> = Mutex::new(None);
    /// Base filename for the next tour capture (consumed by shot_frame) and capture result from PNG worker.
    pub(crate) static TOUR_SHOT_NAME: Mutex<Option<String>> = Mutex::new(None);
    pub(crate) static TOUR_SHOT_INFO: Mutex<Option<crate::teleport::ShotInfo>> = Mutex::new(None);
    pub(crate) static TOUR_SHOT_BASE: Mutex<String> = Mutex::new(String::new());
    pub(crate) static TOUR_SHOT_T: AtomicU32 = AtomicU32::new(0);
    /// Hash of the last tour capture (duplicate detection) and initial capture dimensions.
    pub(crate) static TOUR_LAST_HASH: Mutex<u64> = Mutex::new(0);
    pub(crate) static TOUR_SIZE0: Mutex<Option<(u32, u32, u32, u32)>> = Mutex::new(None);
    /// SDL window pointer seen at the last swap (flags queried from SDL_PollEvent hook).
    pub(crate) static LAST_WIN: AtomicUsize = AtomicUsize::new(0);
    pub(crate) static TOUR_END_PREV: AtomicBool = AtomicBool::new(false);
    pub(crate) static TP_WINFLAGS_LOGGED: AtomicU32 = AtomicU32::new(u32::MAX);
    
    pub(crate) fn tour_dir() -> Option<String> {
        STATE.get().map(|st| format!("{}\\tour", crate::paths::screenshots(&st.dir)))
    }
    
    pub(crate) fn tour_write_progress(pos: usize, list: &str) {
        let Some(d) = tour_dir() else { return };
        let _ = std::fs::create_dir_all(&d);
        // Persist counters as well so resumed tours accumulate totals.
        let counts = TOUR.try_lock().ok().and_then(|g| g.as_ref().map(|t| t.counts()));
        if let Err(e) = std::fs::write(format!("{}\\tour_status.txt", d), crate::teleport::progress_text(list, pos, counts)) {
            log(&format!("tour: state not written ({})", e));
        }
    }
    
    pub(crate) fn tour_append_row(row: &str) {
        let Some(d) = tour_dir() else { return };
        let _ = std::fs::create_dir_all(&d);
        let p = format!("{}\\tour_results.tsv", d);
        let new = !std::path::Path::new(&p).exists();
        use std::io::Write;
        match std::fs::OpenOptions::new().create(true).append(true).open(&p) {
            Ok(mut f) => {
                if new {
                    let _ = writeln!(f, "{}", crate::teleport::TSV_HEAD);
                }
                let _ = writeln!(f, "{}", row);
            }
            Err(e) => log(&format!("tour: TSV line not written ({})", e)),
        }
    }
    
    /// (minimised or hidden, keyboard focus), from the SDL flag of the game window
    pub(crate) fn tour_win_flags() -> (bool, bool) {
        let w = LAST_WIN.load(Relaxed);
        let p = wd_sdl("SDL_GetWindowFlags");
        if w == 0 || p == 0 {
            return (false, true);
        }
        let f: unsafe extern "C" fn(*mut c_void) -> u32 = unsafe { std::mem::transmute(p) };
        let fl = unsafe { f(w as *mut c_void) };
        if TP_WINFLAGS_LOGGED.swap(fl, Relaxed) != fl {
            log(&format!("tour: SDL window flags 0x{:08X} (minimised {}, hidden {}, keyboard focus {}, fullscreen {})", fl, fl & 0x40 != 0, fl & 0x8 != 0, fl & 0x200 != 0, fl & 0x1 != 0));
        }
        (fl & 0x48 != 0, fl & 0x200 != 0)
    }
    
    /// End key (VK 0x23) with the game in the foreground = stops the tour
    pub(crate) fn tour_end_key() -> bool {
        unsafe {
            let gaks = user32_fn(b"GetAsyncKeyState\0");
            let gfw = user32_fn(b"GetForegroundWindow\0");
            let gwtp = user32_fn(b"GetWindowThreadProcessId\0");
            if gaks == 0 || gfw == 0 || gwtp == 0 {
                return false;
            }
            let gaks: unsafe extern "system" fn(i32) -> i16 = std::mem::transmute(gaks);
            let down = gaks(0x23) as u16 & 0x8000 != 0;
            let edge = down && !TOUR_END_PREV.swap(down, Relaxed);
            if !down {
                TOUR_END_PREV.store(false, Relaxed);
            }
            if !edge {
                return false;
            }
            let gfw: unsafe extern "system" fn() -> Handle = std::mem::transmute(gfw);
            let gwtp: unsafe extern "system" fn(Handle, *mut u32) -> u32 = std::mem::transmute(gwtp);
            let mut pid = 0u32;
            gwtp(gfw(), &mut pid);
            pid == GetCurrentProcessId()
        }
    }
    
    pub(crate) fn tour_start(year: u8, pos: usize, counts: Option<[u32; 5]>) {
        let Ok(mut g) = TOUR.lock() else { return };
        if g.as_ref().map(|t| !t.done).unwrap_or(false) {
            log("tour: already running: request ignored (first «Stop the tour»)");
            return;
        }
        let mut t = crate::teleport::Tour::new(year, pos, TP_SEQ.load(Relaxed));
        if let Some(c) = counts {
            t.add_counts(c);
            log(&format!("tour: resumed with the saved counters: ok {}, no {}, ? {}, to check {}, skipped {} (they add up)", c[0], c[1], c[2], c[3], c[4]));
        }
        if let Ok(mut h) = TOUR_LAST_HASH.lock() {
            *h = 0;
        }
        if let Ok(mut z) = TOUR_SIZE0.lock() {
            *z = None;
        }
        log(&format!("tour: START list {} from {} of {} backgrounds (one command every >= {} ms, wait {} ms + {} frames, timeout {} s per background); captures in {}; DO NOT SAVE; End = stop",
            crate::teleport::list_name(year), pos, t.list.len(), crate::teleport::MIN_GAP_MS, crate::teleport::SETTLE_MS, crate::teleport::SETTLE_FRAMES, crate::teleport::BG_TIMEOUT_MS / 1000, tour_dir().unwrap_or_default()));
        tp_set_state(&t.status());
        *g = Some(t);
    }
    
    pub(crate) fn tour_cmd(c: crate::teleport::Cmd) {
        use crate::teleport::Cmd;
        match c {
            // also the recovery list (5) always starts from 0, never from a legacy pos
            Cmd::Tour(a) => tour_start(a, 0, None),
            Cmd::Resume => {
                let t = tour_dir().and_then(|d| std::fs::read_to_string(format!("{}\\tour_status.txt", d)).ok());
                match t.as_deref().and_then(crate::teleport::parse_progress) {
                    Some((a, pos)) => tour_start(a, pos, t.as_deref().and_then(crate::teleport::parse_counts)),
                    None => {
                        log("tour: nothing to resume (tour_status.txt missing or unreadable)");
                        tp_set_state("nothing to resume: start a tour");
                    }
                }
            }
            Cmd::Stop => {
                let acts = TOUR.lock().ok().and_then(|mut g| g.as_mut().map(|t| t.stop("button")));
                if let Some(a) = acts {
                    tour_apply(a);
                }
            }
            _ => {}
        }
    }
    
    pub(crate) fn tour_apply(acts: Vec<crate::teleport::Act>) {
        use crate::teleport::Act;
        for a in acts {
            match a {
                Act::Go(i, seq, force) => {
                    TP_SEQ.store(seq, Relaxed);
                    TP_FORCE.store(force, Relaxed);
                    TP_ALT.store(-1, Relaxed);
                    tp_send(crate::teleport::Cmd::Bg(i), tp_ms(), true);
                }
                Act::GoAlt(i, seq, force, alt) => {
                    // Retry the same room jump with an alternate setup index.
                    TP_SEQ.store(seq, Relaxed);
                    TP_FORCE.store(force, Relaxed);
                    TP_ALT.store(alt, Relaxed);
                    tp_send(crate::teleport::Cmd::Bg(i), tp_ms(), true);
                }
                Act::Shot(name) => {
                    if let Ok(mut i) = TOUR_SHOT_INFO.lock() {
                        *i = None;
                    }
                    if let Ok(mut n) = TOUR_SHOT_NAME.lock() {
                        *n = Some(name);
                    }
                    TOUR_SHOT_T.store(tp_ms() as u32, Relaxed);
                    SHOT_REQ.store(true, Relaxed);
                }
                Act::Log(l) => log(&l),
                Act::Row(r) => tour_append_row(&r),
                Act::Progress(p, l) => tour_write_progress(p, &l),
                Act::Back => {
                    let seq = TP_SEQ.fetch_add(1, Relaxed) + 1;
                    let _ = seq;
                    // Return command bypasses rate limit; defer only if immediately after previous command.
                    TP_BACK_PENDING.store(true, Relaxed);
                }
                Act::Finished => {}
            }
        }
    }
    pub(crate) static TP_BACK_PENDING: AtomicBool = AtomicBool::new(false);
    /// Log counter for unexpected texture dimensions.
    pub(crate) static ZP_MISMATCH_LOGS: AtomicU32 = AtomicU32::new(0);
    /// Last background upload status (true = unknown MD5, kept at 640x480) and upload counter.
    /// alternative setup index for the next tour command (-1 = key/index of the table)
    pub(crate) static TP_ALT: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);
    /// movie unlock level for the next tour command (0, 1, 2)
    pub(crate) static TP_FORCE: AtomicU8 = AtomicU8::new(0);
    /// True once SDL_QUIT or window close starts: never call into Lua after shutdown begins.
    pub(crate) static LUA_OFF: AtomicBool = AtomicBool::new(false);
    
    /// True while a movie is playing (recognized .snm frame within 2 s or active HD movie texture).
    pub(crate) fn tour_video() -> bool {
        let recent = SNM_HIT_AT.try_lock().map(|m| m.values().any(|(_, t)| t.elapsed().as_millis() < 2000)).unwrap_or(false);
        recent || SNM_TEX.try_lock().map(|m| !m.is_empty()).unwrap_or(false)
    }
    
    pub(crate) fn tour_tick(now: u64) {
        if tour_end_key() {
            let acts = TOUR.lock().ok().and_then(|mut g| g.as_mut().filter(|t| !t.done).map(|t| t.stop("End key")));
            if let Some(a) = acts {
                tour_apply(a);
                return;
            }
        }
        let (minimized, focus) = tour_win_flags();
        let room = scene_room();
        let ok = crate::teleport::scene_ok(&room, WIDE_ON.load(Relaxed), WIDE_KIND_NOW.load(Relaxed));
        let status = TP_WATCH.try_lock().ok().map(|w| w.2.clone()).unwrap_or_default();
        let since_shot = (now as u32).wrapping_sub(TOUR_SHOT_T.load(Relaxed)) as u64;
        let busy = SHOT_REQ.load(Relaxed) || SHOT_BUSY.load(Relaxed) || SD_DUMP_BUSY.load(Relaxed) || (SD_SHOT_REQ.load(Relaxed) && since_shot < 2000);
        let mut info = if busy { None } else { TOUR_SHOT_INFO.lock().ok().and_then(|g| g.clone()) };
        if let Some(i) = info.as_mut() {
            let base = TOUR_SHOT_BASE.lock().map(|b| b.clone()).unwrap_or_default();
            i.mask = std::path::Path::new(&format!("{}_mask16.png", base)).exists() && std::path::Path::new(&format!("{}_cov.png", base)).exists();
            i.mask_na = !i.mask && std::path::Path::new(&format!("{}_mask_na.txt", base)).exists();
        }
        let gate = TP_GATE.lock().map(|g| g.ready(now)).unwrap_or(false);
        let acts = {
            let Ok(mut g) = TOUR.try_lock() else { return };
            let Some(t) = g.as_mut() else { return };
            if t.done {
                return;
            }
            let tick = crate::teleport::Tick { now_ms: now, frame: FRAME.load(Relaxed), room: &room, scene_ok: ok, minimized, focus, gate_ready: gate, shot_busy: busy, status: Some(&status), shot_info: info, hd_evt: TP_HD_EVT.load(Relaxed), hd_unknown: TP_HD_UNK.load(Relaxed), video: tour_video() };
            let a = t.tick(&tick);
            tp_set_state(&t.status());
            a
        };
        if acts.iter().any(|a| matches!(a, crate::teleport::Act::Row(_))) {
            if let Ok(mut i) = TOUR_SHOT_INFO.lock() {
                *i = None;
            }
        }
        tour_apply(acts);
    }
    
    /// Must be called ONLY from the SDL_PollEvent hook on the game thread outside any Lua script.
    pub(crate) fn tp_tick() {
        if LUA_OFF.load(Relaxed) {
            return;
        }
        let now = tp_ms();
        let req = TP_REQ.swap(0, Relaxed) as i32;
        if req != 0 {
            if let Some(c) = crate::teleport::cmd_of(req) {
                tp_run(c, now);
            }
        }
        let _ = catch_unwind(AssertUnwindSafe(|| tour_tick(now)));
        if TP_BACK_PENDING.load(Relaxed) && TP_GATE.lock().map(|g| g.ready(now)).unwrap_or(false) {
            TP_BACK_PENDING.store(false, Relaxed);
            tp_send(crate::teleport::Cmd::Back, now, false);
        }
        let Ok(mut w) = TP_WATCH.try_lock() else { return };
        if now < w.0 && now.saturating_sub(w.1) >= 250 {
            w.1 = now;
            if let Some(l) = tp_lua() {
                let e = tp_read_status(&l).unwrap_or_else(|| "(no result: retrorbis_tp_status is not a string)".to_string());
                if e != w.2 {
                    // only outcomes with the number of the command in progress; the others are stale and are not written
                    let cur = TP_SEQ.load(Relaxed);
                    match crate::teleport::status_seq(&e) {
                        Some((n, _)) if n == cur => {
                            log(&format!("teleport: Lua result: {} (room seen by the loader: {}, frame {})", e, scene_room(), FRAME.load(Relaxed)));
                            if TOUR.try_lock().map(|g| g.as_ref().map(|t| t.done).unwrap_or(true)).unwrap_or(true) {
                                tp_set_state(&e);
                            }
                        }
                        _ => {}
                    }
                    if crate::teleport::status_final(&e) && crate::teleport::status_seq(&e).map(|(n, _)| n == TP_SEQ.load(Relaxed)).unwrap_or(false) {
                        w.0 = 0; // final outcome: no further Lua reads for this command
                    }
                    w.2 = e;
                }
            }
        }
    }
    
    pub(crate) fn tp_run(c: crate::teleport::Cmd, now: u64) {
        use crate::teleport::Cmd;
        match c {
            Cmd::Resolve => {
                let ok = tp_lua().is_some();
                tp_set_state(if ok { "Probe 0 ok: Lua.dll exports found (see the log)" } else { "Probe 0: Lua.dll exports NOT found (see the log)" });
                return;
            }
            Cmd::Tour(_) | Cmd::Resume | Cmd::Stop => {
                tour_cmd(c);
                return;
            }
            _ => {}
        }
        if TOUR.lock().map(|g| g.as_ref().map(|t| !t.done).unwrap_or(false)).unwrap_or(false) {
            log(&format!("teleport: {} refused: tour running (first «Stop the tour»)", crate::teleport::label(c)));
            tp_set_state("refused: tour running");
            return;
        }
        let seq = TP_SEQ.fetch_add(1, Relaxed) + 1;
        let _ = seq;
        tp_send(c, now, false);
    }
    
    /// sends a command to Lua (only from SDL_PollEvent, 2 s limiter, only in a scene or in a room without Z)
    pub(crate) fn tp_send(c: crate::teleport::Cmd, now: u64, from_tour: bool) -> bool {
        if !TP_GATE.lock().map(|mut g| g.allow(now)).unwrap_or(false) {
            log(&format!("teleport: {} refused: less than {} ms since the previous command", crate::teleport::label(c), crate::teleport::MIN_GAP_MS));
            tp_set_state("refused: one command every 2 s");
            return false;
        }
        let room = scene_room();
        let kind = WIDE_KIND_NOW.load(Relaxed);
        // After 20 s without a 3D scene, the tour sends a single forced jump.
        let any_screen = from_tour && TP_FORCE.load(Relaxed) == 3;
        if !any_screen && !crate::teleport::scene_ok(&room, WIDE_ON.load(Relaxed), kind) {
            log(&format!("teleport: {} refused: not in a 3D scene (room '{}', screen {}, room without Z {})", crate::teleport::label(c), room, kind, crate::teleport::is_noz(&room)));
            tp_set_state("refused: not in a 3D scene (close menu/inventory and retry)");
            return false;
        }
        let Some(l) = tp_lua() else {
            tp_set_state("refused: Lua.dll without the exports (see the log)");
            return false;
        };
        let seq = TP_SEQ.load(Relaxed);
        let force = TP_FORCE.swap(0, Relaxed);
        let alt = if from_tour { TP_ALT.swap(-1, Relaxed) } else { -1 };
        let Some(src) = crate::teleport::lua_for_fa(c, seq, force, alt) else { return false };
        let Ok(cs) = CString::new(src.clone()) else { return false };
        log(&format!("teleport: #{} {} from {} (frame {}, screen {}{}): lua_dostring of {} bytes", seq, crate::teleport::label(c), room, FRAME.load(Relaxed), kind, if from_tour { ", tour" } else { "" }, src.len()));
        let rc = unsafe { (l.dostring)(cs.as_ptr()) };
        log(&format!("teleport: #{} lua_dostring -> {} ({})", seq, rc, if rc == 0 { "executed" } else { "Lua ERROR: the command did not start" }));
        if let Ok(mut w) = TP_WATCH.lock() {
            *w = (now + crate::teleport::WATCH_MS, 0, String::new());
        }
        if rc != 0 {
            tp_set_state(&format!("lua_dostring returned {} (Lua error)", rc));
        }
        rc == 0
    }
    
}
#[cfg(feature = "dev-tools")]
pub(super) use dev_tp::*;

#[cfg(not(feature = "dev-tools"))]
pub(super) static LUA_OFF: AtomicBool = AtomicBool::new(false);
#[cfg(not(feature = "dev-tools"))]
pub(super) static LAST_WIN: AtomicUsize = AtomicUsize::new(0);
#[cfg(not(feature = "dev-tools"))]
pub(super) static ZP_MISMATCH_LOGS: AtomicU32 = AtomicU32::new(0);
#[cfg(not(feature = "dev-tools"))]
#[derive(Clone, Copy)]
pub(super) struct TpLua {
pub(super) dostring: unsafe extern "C" fn(*const c_char) -> c_int,
pub(super) begin: unsafe extern "C" fn(),
pub(super) end: unsafe extern "C" fn(),
pub(super) getglobal: unsafe extern "C" fn(*const c_char) -> u32,
pub(super) isstring: unsafe extern "C" fn(u32) -> c_int,
pub(super) getstring: unsafe extern "C" fn(u32) -> *const c_char,
}
#[cfg(not(feature = "dev-tools"))]
pub(super) fn tp_ms() -> u64 {
    unsafe { GetTickCount() as u64 }
}
#[cfg(not(feature = "dev-tools"))]
pub(super) fn tp_lua() -> Option<TpLua> { None }

#[cfg(not(feature = "dev-tools"))]
#[inline] pub(super) fn tp_tick() {}
#[cfg(not(feature = "dev-tools"))]
#[inline] pub(super) fn mv_tick() {}
#[cfg(not(feature = "dev-tools"))]
#[inline] pub(super) fn mv_request(_idx1: i32) {}
pub(super) unsafe extern "C" fn poll_event_hook(ev: *mut u8) -> i32 {
    let orig: unsafe extern "C" fn(*mut u8) -> i32 = std::mem::transmute(ORIG_POLL.load(Relaxed));
    let _ = catch_unwind(AssertUnwindSafe(|| film_lua_tick())); // only log (IsMoviePlaying, only during a movie)
    if TP_ON.load(Relaxed) || DEBUG_TOOLS.load(Relaxed) {   // Debug Mode runs the background tools too
        let _ = catch_unwind(AssertUnwindSafe(tp_tick));
    }
    let _ = catch_unwind(AssertUnwindSafe(mv_tick)); // Movie test launcher (dev-tools only, on F10 request).
    let r = orig(ev);
    let _ = catch_unwind(AssertUnwindSafe(|| film_poll_after(r, ev)));
    #[cfg(feature = "dev-tools")]
    if r != 0 && !ev.is_null() && (TP_ON.load(Relaxed) || DEBUG_TOOLS.load(Relaxed)) && !LUA_OFF.load(Relaxed) {
        let _ = catch_unwind(AssertUnwindSafe(|| {
            // SDL_QUIT 0x100; SDL_WINDOWEVENT 0x200 with event 14 (CLOSE) at +12
            let t = *(ev as *const u32);
            if t == 0x100 || (t == 0x200 && *ev.add(12) == 14) {
                LUA_OFF.store(true, Relaxed);
                log("teleport: the game is closing (SDL_QUIT or window close): Lua is no longer touched, tour stopped");
                let acts = TOUR.lock().ok().and_then(|mut g| g.as_mut().filter(|t| !t.done).map(|t| t.stop("game closing")));
                if let Some(a) = acts {
                    for x in a {
                        if let crate::teleport::Act::Log(l) = x {
                            log(&l);
                        } else if let crate::teleport::Act::Progress(p, l) = x {
                            tour_write_progress(p, &l);
                        }
                    }
                }
            }
        }));
    }
    #[cfg(feature = "dev-tools")]
    if r != 0 && !ev.is_null() && T_SDIAG.load(Relaxed) {
        let _ = catch_unwind(AssertUnwindSafe(|| {
            let b = std::slice::from_raw_parts(ev as *const u8, 24);
            if let Some((down, sc, sym, rep)) = crate::scenediag::sdl_key(b) {
                if let Some(k) = crate::scenediag::fkey_name(sc) {
                    if !rep && SD_KEY_LINES.fetch_add(1, Relaxed) < 300 {
                        sd_log(&format!("scene: SDL_PollEvent delivers to the game {} {} (scancode {}, sym {:#x}) f{} room {}", k, if down { "DOWN" } else { "up" }, sc, sym, FRAME.load(Relaxed), wd_room_name()));
                    }
                }
            }
        }));
    }
    if r != 0 && !ev.is_null() && WIDE_ON.load(Relaxed) {
        let _ = catch_unwind(AssertUnwindSafe(|| {
            let t = *(ev as *const u32);
            // SDL_MOUSEMOTION 0x400, SDL_MOUSEBUTTONDOWN 0x401, SDL_MOUSEBUTTONUP 0x402: x a +20, y a +24
            if (0x400..=0x402).contains(&t) {
                let (px, py) = (ev.add(20) as *mut i32, ev.add(24) as *mut i32);
                let (mut x, mut y) = (*px, *py);
                wide_map_mouse(&mut x, &mut y, (t - 0x400) as u8);
                *px = x;
                *py = y;
            }
        }));
    }
    r
}

pub(super) unsafe extern "C" fn get_mouse_hook(px: *mut i32, py: *mut i32) -> u32 {
    let orig: unsafe extern "C" fn(*mut i32, *mut i32) -> u32 = std::mem::transmute(ORIG_GETMOUSE.load(Relaxed));
    let r = orig(px, py);
    if WIDE_ON.load(Relaxed) && !px.is_null() && !py.is_null() {
        let _ = catch_unwind(AssertUnwindSafe(|| {
            let (rx, ry) = (*px, *py);
            let (mut x, mut y) = (rx, ry);
            wide_map_mouse(&mut x, &mut y, 0);
            *px = x;
            *py = y;
            WIDE_GMS[0].store(WIDE_TGT[0].load(Relaxed), Relaxed);
            WIDE_GMS[1].store(WIDE_TGT[1].load(Relaxed), Relaxed);
            WIDE_GMS[2].store(x, Relaxed);
            WIDE_GMS[3].store(y, Relaxed);
            WIDE_GMS[4].store(1, Relaxed);
            // Log actual cursor coordinates read back by the game (60 frames per mode).
            let f = FRAME.load(Relaxed);
            let mode = WIDE_MODE.load(Relaxed);
            if WIDE_DIAG_GM_MODE.swap(mode, Relaxed) != mode {
                WIDE_DIAG_GM_N.store(0, Relaxed);
            }
            if wide_click_map().map(|m| m.q2.is_some()).unwrap_or(false) && WIDE_DIAG_GM_F.swap(f, Relaxed) != f && WIDE_DIAG_GM_N.fetch_add(1, Relaxed) < 60 {
                let (dw, ww) = (WIDE_W.load(Relaxed) as f32, WIDE_WINW.load(Relaxed) as f32);
                let sc = if ww > 0.0 && dw > 0.0 { dw / ww } else { 1.0 };
                log(&format!(
                    "16:9: GetMouseState f{} mode {}: real {},{} -> returned to the game {},{} (scene x640 {:.0}){}",
                    f, mode, rx, ry, *px, *py, wd_col640(*px, sc), if (*px, *py) == (rx, ry) { " = real" } else { "" }
                ));
            }
        }));
    }
    r
}

/// Dedicated key (wide_key): turns Q2 on/off on the fly, only if the game window is in the foreground.
pub(super) unsafe fn wide_poll() {
    if !WIDE_ON.load(Relaxed) {
        return;
    }
    if WIDE_FNS[0].load(Relaxed) == 0 {
        WIDE_FNS[0].store(user32_fn(b"GetAsyncKeyState\0"), Relaxed);
        WIDE_FNS[1].store(user32_fn(b"GetForegroundWindow\0"), Relaxed);
        WIDE_FNS[2].store(user32_fn(b"GetWindowThreadProcessId\0"), Relaxed);
        if WIDE_FNS.iter().any(|f| f.load(Relaxed) == 0) {
            WIDE_ON.store(false, Relaxed);
            log("16:9: keyboard functions not found: dedicated key disabled (the F10 checkbox remains)");
            return;
        }
    }
    let vk = WIDE_VK.load(Relaxed) as i32;
    if vk == 0 || OVL_TEXT_INPUT.load(Relaxed) {
        return;
    }
    let gaks: unsafe extern "system" fn(i32) -> i16 = std::mem::transmute(WIDE_FNS[0].load(Relaxed));
    let down = gaks(vk) as u16 & 0x8000 != 0;
    let edge = down && !WIDE_KEY_PREV.swap(down, Relaxed);
    if !down {
        WIDE_KEY_PREV.store(false, Relaxed);
    }
    if !edge {
        return;
    }
    let gfw: unsafe extern "system" fn() -> Handle = std::mem::transmute(WIDE_FNS[1].load(Relaxed));
    let gwtp: unsafe extern "system" fn(Handle, *mut u32) -> u32 = std::mem::transmute(WIDE_FNS[2].load(Relaxed));
    let mut pid = 0u32;
    gwtp(gfw(), &mut pid);
    if pid != GetCurrentProcessId() {
        return;
    }
    let cur = WIDE_P.lock().ok().and_then(|g| g.map(|p| p.q2 != 0)).unwrap_or_else(|| WIDE_Q2.load(Relaxed));
    wide_q2_request(!cur, "the dedicated key");
}

/// (WN4): sizes of the window SDL (points), for the lines of the tour
pub(super) unsafe fn win_size(win: *mut c_void) -> (u32, u32) {
    let p = wd_sdl("SDL_GetWindowSize");
    if win.is_null() || p == 0 {
        return (0, 0);
    }
    let f: unsafe extern "C" fn(*mut c_void, *mut i32, *mut i32) = std::mem::transmute(p);
    let (mut w, mut h) = (0i32, 0i32);
    f(win, &mut w, &mut h);
    (w.max(0) as u32, h.max(0) as u32)
}

/// Sizes of the drawable and of the window, every frame (drawable) and every 30 (window).
pub(super) unsafe fn wide_win(win: *mut c_void) {
    if win.is_null() {
        return;
    }
    type Size = unsafe extern "C" fn(*mut c_void, *mut i32, *mut i32);
    let p = wd_sdl("SDL_GL_GetDrawableSize");
    if p != 0 {
        let f: Size = std::mem::transmute(p);
        let (mut w, mut h) = (0i32, 0i32);
        f(win, &mut w, &mut h);
        if w > 0 && h > 0 {
            WIDE_W.store(w as u32, Relaxed);
            WIDE_H.store(h as u32, Relaxed);
        }
    }
    if FRAME.load(Relaxed) % 30 == 1 || WIDE_WINW.load(Relaxed) == 0 {
        let p = wd_sdl("SDL_GetWindowSize");
        if p != 0 {
            let f: Size = std::mem::transmute(p);
            let (mut w, mut h) = (0i32, 0i32);
            f(win, &mut w, &mut h);
            if w > 0 {
                WIDE_WINW.store(w as u32, Relaxed);
            }
        }
    }
}

/// Called every SDL_GL_SwapWindow after post-FX and before the overlay.
pub(super) fn wide_frame(win: *mut c_void) {
    WIDE_R3_ON.store(false, Relaxed);
    if !WIDE_ON.load(Relaxed) {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| unsafe {
        wide_poll();
        wide_win(win);
    }));
    // UI sprites of the frame as soon as it finishes -> for the clicks of the next one; inspection budget reset
    if let (Ok(mut cur), Ok(mut last)) = (WIDE_RECTS_CUR.try_lock(), WIDE_RECTS_LAST.try_lock()) {
        *last = std::mem::take(&mut *cur);
    }
    WIDE_INSPECT.store(0, Relaxed);
    let f = FRAME.load(Relaxed);
    let scene = scene_now(f);
    if scene != WIDE_SCENE_PREV.swap(scene, Relaxed) && WIDE_SCENE_LOGN.fetch_add(1, Relaxed) < 300 {
        log_verbose(&format!("16:9: state f{} room {}: {} (last Z draw at frame {}; Q2 {}; CRT k {:.3})", f, wd_room_name(), if scene { "3D SCENE (Q2 remap on clicks)" } else { "MENU/ESC or screen without a room (no Q2 remap)" }, SCENE_FRAME.load(Relaxed) as i64, if WIDE_ACTIVE.load(Relaxed) { "on" } else { "off" }, f32::from_bits(WIDE_CRT_K.load(Relaxed))));
    }
    if f % 600 == 0 && WIDE_ACTIVE.load(Relaxed) && WIDE_PTR[0].load(Relaxed) != WIDE_PTR[2].load(Relaxed) && WIDE_CURSOR_SEEN.load(Relaxed) == 0 && WIDE_CURSOR_LOGN.load(Relaxed) < 20 {
        log_verbose("16:9: cursor: no sprite recognised on the game pointer so far (with the pointer in the stretched quarters the cursor drawn by the game may look shifted)");
    }
    if WIDE_DEAD.load(Relaxed) {
        WIDE_CRT_K.store(0, Relaxed);
        return;
    }
    // single CRT: the F10 checkbox and F5 are the same state (fx.crt); the saved parameter of the 16:9 CRT follows it
    if let Some(q) = FX.lock().ok().and_then(|g| *g) {
        if q.master != 0 {
            let want = (q.crt != 0) as i32;
            if let Ok(mut g) = WIDE_P.lock() {
                if let Some(wp) = g.as_mut() {
                    if wp.crt != want {
                        wp.crt = want;
                    }
                }
            }
        }
    }
    let Some(mut p) = wide_params() else { return };
    let (w, h) = (WIDE_W.load(Relaxed) as i32, WIDE_H.load(Relaxed) as i32);
    // Per-screen CRT rules: startup logos skip CRT, menus follow wide_crt_menu, scenes always apply CRT.
    let kind = crate::wide::screen_kind(scene, SCENE_FRAME.load(Relaxed) != u32::MAX, WIDE_TEXT_EVER.load(Relaxed));
    let kcode = match kind {
        crate::wide::ScreenKind::Intro => 0,
        crate::wide::ScreenKind::Menu => 1,
        crate::wide::ScreenKind::Scene => 2,
    };
    if WIDE_KIND_NOW.swap(kcode, Relaxed) != kcode || f == 1 {
        if WIDE_KIND_LOGN.fetch_add(1, Relaxed) < 300 {
            log_verbose(&format!("16:9: screen f{} room {}: {} -> CRT {}", f, wd_room_name(), ["INTRO (startup logos)", "MENU (ESC, main, inventory, movie)", "SCENE"][kcode as usize], if crate::wide::crt_on_screen(&p, kind) { "yes" } else { "no" }));
        }
    }
    if !crate::wide::crt_on_screen(&p, kind) {
        // Glass pass only fills CRT corner curvature; skip when CRT is off on this screen.
        p.crt = 0;
        p.glass = 0;
    }
    // unified CRT = the 2 stacked CRTs as before (effects pass then C2 + glass), a single switch: F5 / Look off = no C2 and no glass
    let fxp = FX.lock().ok().and_then(|g| *g);
    let fx_crt = fxp.map(|q| q.master != 0 && q.crt != 0).unwrap_or(false);
    p = crate::wide::unified_crt(p, fx_crt);   // Per-frame copy; saved WIDE_P parameters remain unchanged.
    // look dissolve of the CRT/glass pass (target = this frame's values) and of the CRT strengths of the effects
    let now = tick_ms();
    if let Ok(mut g) = WIDE_FADE.lock() {
        p = g.shown(p, now);
        g.note(p, now);
    }
    let fxp = fxp.map(|q| FX_FADE.lock().map(|g| g.shown(q, now)).unwrap_or(q));
    let fx_crt = fxp.map(|q| q.master != 0 && q.crt != 0).unwrap_or(false);
    let r3: [f32; 4] = match fxp {
        Some(q) if fx_crt => [q.crt_amount, q.crt_mask, crate::fx::degauss_level(f, DEGAUSS_AT.load(Relaxed)), (f % 100_000) as f32],
        _ => [0.0; 4],
    };
    let ok = crate::wide::aspect_ok(w, h) && p.pass_active();
    WIDE_CRT_K.store(if ok && p.crt != 0 { p.crt_k.to_bits() } else { 0 }, Relaxed);
    if !ok {
        return;
    }
    let src = RetrOrbisWideSrc { vs: crate::wide::VS.as_ptr() as *const c_char, fs: crate::wide::FS_WIDE.as_ptr() as *const c_char };
    match catch_unwind(AssertUnwindSafe(|| unsafe { retrorbis_wide_frame(&p, r3.as_ptr(), &src, wide_log, w, h) })) {
        Ok(0) => WIDE_R3_ON.store(p.crt != 0, Relaxed),
        Ok(code) => {
            WIDE_DEAD.store(true, Relaxed);
            WIDE_CRT_K.store(0, Relaxed);
            log(&format!("16:9: CRT/glass pass FAILED (code {}): off for this session; Q2 at present continues", code));
        }
        Err(_) => {
            WIDE_DEAD.store(true, Relaxed);
            WIDE_CRT_K.store(0, Relaxed);
            log("16:9: PANIC in the CRT/glass pass: off for this session");
        }
    }
}

// ---------------------------------------------------------------- per-room measurements (lighthouse lx_*), F12 transition, Degauss sound
pub(super) static QPC_FN: [AtomicUsize; 2] = [const { AtomicUsize::new(0) }; 2];
/// Microseconds from high-resolution performance counter (0 if unavailable).
pub(super) fn qpc_us() -> u64 {
    unsafe {
        if QPC_FN[0].load(Relaxed) == 0 {
            let k = GetModuleHandleA(b"kernel32.dll\0".as_ptr() as *const c_char);
            if k.is_null() {
                return 0;
            }
            let q = GetProcAddress(k, b"QueryPerformanceCounter\0".as_ptr() as *const c_char) as usize;
            let f = GetProcAddress(k, b"QueryPerformanceFrequency\0".as_ptr() as *const c_char) as usize;
            if q == 0 || f == 0 {
                return 0;
            }
            let qpf: unsafe extern "system" fn(*mut i64) -> i32 = std::mem::transmute(f);
            let mut fq = 0i64;
            qpf(&mut fq);
            if fq <= 0 {
                return 0;
            }
            QPC_FN[1].store(fq as usize, Relaxed);
            QPC_FN[0].store(q, Relaxed);
        }
        let qpc: unsafe extern "system" fn(*mut i64) -> i32 = std::mem::transmute(QPC_FN[0].load(Relaxed));
        let mut n = 0i64;
        qpc(&mut n);
        let fq = QPC_FN[1].load(Relaxed) as i128;
        if fq <= 0 { 0 } else { (n as i128 * 1_000_000 / fq).max(0) as u64 }
    }
}
/// Perf slots: 0=upload, 1=FX, 2=CRT 16:9, 3=overlay, 4=pacer wait, 5=scene, 6=640 upload, 7=HD holds, 8=fast holds, 9=hold bytes, 10=mipmaps, 11=tiles.
/// Slots: 12=skipped identical 640 uploads, 13=not-ready movie frames held on previous HD frame.
pub(super) static PF: [AtomicU64; 14] = [const { AtomicU64::new(0) }; 14];
pub(super) static PF_LAST: AtomicU64 = AtomicU64::new(0);
pub(super) static PF_FR0: AtomicU32 = AtomicU32::new(0);
pub(super) static PF_LOGN: AtomicU32 = AtomicU32::new(0);
pub(super) fn pf_add(i: usize, v: u64) {
    PF[i].fetch_add(v, Relaxed);
}
/// every 120 frames: `perf ` line in the log if the room is the lighthouse (lx_*) or if it drops below 50 fps (max 400 lines)
pub(super) fn perf_tick() {
    let f = FRAME.load(Relaxed);
    if f % 120 != 0 {
        return;
    }
    let now = qpc_us();
    let last = PF_LAST.swap(now, Relaxed);
    let f0 = PF_FR0.swap(f, Relaxed);
    let v: Vec<u64> = PF.iter().map(|a| a.swap(0, Relaxed)).collect();
    if last == 0 || now <= last || f <= f0 {
        return;
    }
    let frames = (f - f0) as f64;
    let el = (now - last) as f64;
    let fps = frames * 1e6 / el;
    let room = scene_room().to_string();
    let ms = |i: usize| v[i] as f64 / 1000.0 / frames;
    if (room.starts_with("lx_") || fps < 50.0) && PF_LOGN.fetch_add(1, Relaxed) < 400 {
        log(&format!("perf: room {} {:.1} fps ({:.2} ms/frame) | CPU ms/frame: upload {:.2}, scene (lights/cones/particles/nextgen) {:.2}, effects {:.2}, 16:9 CRT {:.2}, overlay {:.2}, pacer wait {:.2} | in {} frames: 640 uploads {}, HD holds {} (fast {}, tiles {}), {:.1} MB reloaded, mipmaps {} | r3c: identical uploads skipped {}, movie not ready held {}, early movie loops {}",
            room, fps, el / 1000.0 / frames, ms(0), ms(5), ms(1), ms(2), ms(3), ms(4), frames as u32, v[6], v[7], v[8], v[11], v[9] as f64 / 1048576.0, v[10], v[12], v[13], SNM_WRAP_N.load(Relaxed)));
    }
}

/// Degauss (wave + sound) also in the F12 dissolve; off by default (f12_degauss)
pub(super) static F12_DEGAUSS: AtomicBool = AtomicBool::new(false);
/// FPS counter at the top right (fps_counter, off by default); FPS_LAST_US / FPS_EMA_MS used only if on
pub(super) static FPS_COUNTER: AtomicBool = AtomicBool::new(false);
pub(super) static FPS_LAST_US: AtomicU64 = AtomicU64::new(0);
pub(super) static FPS_EMA_MS: AtomicU32 = AtomicU32::new(0);

/// Records one FPS sample per presented frame (single atomic load when counter is off).
pub(super) fn fps_counter_tick() {
    if !FPS_COUNTER.load(Relaxed) {
        FPS_LAST_US.store(0, Relaxed);
        FPS_EMA_MS.store(0, Relaxed);
        return;
    }
    let now = qpc_us();
    if now == 0 {
        return;
    }
    let last = FPS_LAST_US.swap(now, Relaxed);
    if last == 0 || now <= last {
        return;
    }
    let dt = (now - last) as f32 / 1000.0;
    let prev = f32::from_bits(FPS_EMA_MS.load(Relaxed));
    FPS_EMA_MS.store(crate::pacer::fps_smooth(prev, dt).to_bits(), Relaxed);
}
pub(super) const TRANS_NONE: i32 = -1;
pub(super) const TRANS_MASTER_OFF: i32 = 0;
pub(super) const TRANS_MASTER_ON: i32 = 1;
pub(super) const TRANS_WIDE_OFF: i32 = 2;
pub(super) const TRANS_WIDE_ON: i32 = 3;
pub(super) static TRANS_PEND: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(TRANS_NONE);
pub(super) static TRANS_T0: AtomicU64 = AtomicU64::new(0);
pub(super) static TRANS_IS_MASTER: AtomicBool = AtomicBool::new(true);
pub(super) static TRANS_DEAD: AtomicBool = AtomicBool::new(false);
pub(super) static WIDE_R3_ON: AtomicBool = AtomicBool::new(false);
pub(super) static HOT_LOGGED: AtomicBool = AtomicBool::new(false);
/// Applies the Extended 16:9 (Q2) toggle immediately.
pub(super) fn wide_q2_apply(on: bool, source: &str) {
    if let Ok(mut g) = WIDE_P.lock() {
        if let Some(p) = g.as_mut() {
            p.q2 = on as i32;
        }
    }
    WIDE_Q2.store(on, Relaxed);
    log(&format!("16:9: Extended 16:9 (Q2) {} from {} (frame {})", if on { "ON" } else { "OFF" }, source, FRAME.load(Relaxed)));
}
/// F9 / F10 Extended 16:9 toggle: starts a smooth screenshot dissolve (like F12) when available,
/// returning true if deferred to trans_frame() or false if applied immediately.
pub(super) fn wide_q2_request(on: bool, source: &str) -> bool {
    let fade_ms = crate::fade::fade_ms();
    if fade_ms > 0 && !TRANS_DEAD.load(Relaxed) && WIDE_W.load(Relaxed) >= 16 && WIDE_H.load(Relaxed) >= 16 {
        TRANS_PEND.store(if on { TRANS_WIDE_ON } else { TRANS_WIDE_OFF }, Relaxed);
        true
    } else {
        wide_q2_apply(on, source);
        false
    }
}
/// F12 / F10 Master toggle: starts a smooth dissolve in scenes, or switches immediately in menus.
pub(super) fn master_request(on: bool) {
    let in_scene = scene_now(FRAME.load(Relaxed));
    if in_scene && !TRANS_DEAD.load(Relaxed) && WIDE_W.load(Relaxed) >= 16 && WIDE_H.load(Relaxed) >= 16 {
        TRANS_PEND.store(if on { TRANS_MASTER_ON } else { TRANS_MASTER_OFF }, Relaxed);
    } else {
        master_apply(on);
    }
}
/// Runs after effects and CRT, before screenshot and overlay: handles smooth dissolve for F12 and F9.
pub(super) fn trans_frame() {
    let pend = TRANS_PEND.swap(TRANS_NONE, Relaxed);
    let (w, h) = (WIDE_W.load(Relaxed) as i32, WIDE_H.load(Relaxed) as i32);
    let src = RetrOrbisWideSrc { vs: crate::wide::VS.as_ptr() as *const c_char, fs: crate::wide::FS_TRANS.as_ptr() as *const c_char };
    let fade_ms = crate::fade::fade_ms();   // F12 and F9 follow the global Transition Speed
    if pend >= 0 && fade_ms == 0 {
        let is_master = pend == TRANS_MASTER_OFF || pend == TRANS_MASTER_ON;
        let on = pend == TRANS_MASTER_ON || pend == TRANS_WIDE_ON;
        if is_master {
            master_apply(on);
            log(&format!("F12 transition {} instant (Transition Speed 0 ms)", if on { "Original -> Remaster" } else { "Remaster -> Original" }));
        } else {
            wide_q2_apply(on, "F9/F10");
        }
        TRANS_T0.store(0, Relaxed);
        return;
    }
    if pend >= 0 {
        let is_master = pend == TRANS_MASTER_OFF || pend == TRANS_MASTER_ON;
        let on = pend == TRANS_MASTER_ON || pend == TRANS_WIDE_ON;
        let rc = if TRANS_DEAD.load(Relaxed) { -1 } else { catch_unwind(AssertUnwindSafe(|| unsafe { retrorbis_trans_frame(0, 1.0, if is_master { 1.0 } else { 0.0 }, &src, wide_log, w, h) })).unwrap_or(-2) };
        if is_master {
            master_apply(on);
        } else {
            wide_q2_apply(on, "F9/F10");
        }
        if rc == 0 {
            TRANS_IS_MASTER.store(is_master, Relaxed);
            TRANS_T0.store(qpc_us().max(1), Relaxed);
            if is_master {
                let dg_on = F12_DEGAUSS.load(Relaxed);
                if dg_on {
                    snd_degauss();
                }
                log(&format!("F12 transition {} (dissolve {} ms{})", if on { "Original -> Remaster" } else { "Remaster -> Original" }, fade_ms, if dg_on { " + Degauss" } else { ", without Degauss" }));
            } else {
                log(&format!("F9 Extended 16:9 transition {} (dissolve {} ms)", if on { "4:3 -> 16:9" } else { "16:9 -> 4:3" }, fade_ms));
            }
        } else {
            TRANS_T0.store(0, Relaxed);
            if rc != -1 {
                TRANS_DEAD.store(true, Relaxed);
                log(&format!("screenshot transition not available (code {}): instant switch from now on", rc));
            }
        }
        return;
    }
    let t0 = TRANS_T0.load(Relaxed);
    if t0 == 0 {
        return;
    }
    let now = qpc_us();
    let (a, dg, done) = crate::wide::trans_curve_ms(now.saturating_sub(t0), fade_ms);
    if done || now < t0 {
        TRANS_T0.store(0, Relaxed);
        return;
    }
    let use_dg = TRANS_IS_MASTER.load(Relaxed) && F12_DEGAUSS.load(Relaxed);
    match catch_unwind(AssertUnwindSafe(|| unsafe { retrorbis_trans_frame(1, a, if use_dg { dg } else { 0.0 }, &src, wide_log, w, h) })) {
        Ok(0) => {}
        Ok(2) => TRANS_T0.store(0, Relaxed),
        _ => {
            TRANS_T0.store(0, Relaxed);
            TRANS_DEAD.store(true, Relaxed);
            log("F12 transition failed: off for this session (the switch stays instant)");
        }
    }
}

pub(super) static SND_ON: AtomicBool = AtomicBool::new(true);
pub(super) static SND_VOL: AtomicU32 = AtomicU32::new(0x3F19999A);
pub(super) static SND_AT: AtomicU32 = AtomicU32::new(u32::MAX);
pub(super) static SND_FN: AtomicUsize = AtomicUsize::new(0);
pub(super) static SND_DEAD: AtomicBool = AtomicBool::new(false);
/// one WAV per volume step (21 at most, 0.05), alive for the whole session (asynchronous PlaySound reads from memory)
pub(super) static SND_WAV: std::sync::Mutex<Vec<(u32, &'static [u8])>> = std::sync::Mutex::new(Vec::new());
/// Plays the Degauss sound via PlaySoundA(SND_MEMORY | SND_ASYNC | SND_NODEFAULT) from lazily loaded winmm.dll.
pub(super) fn snd_degauss() {
    if !SND_ON.load(Relaxed) || SND_DEAD.load(Relaxed) {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| unsafe {
        if SND_FN.load(Relaxed) == 0 {
            let wm = LoadLibraryA(b"winmm.dll\0".as_ptr() as *const c_char);
            let f = if wm.is_null() { 0 } else { GetProcAddress(wm, b"PlaySoundA\0".as_ptr() as *const c_char) as usize };
            if f == 0 {
                SND_DEAD.store(true, Relaxed);
                log("Degauss sound not available (winmm/PlaySoundA)");
                return;
            }
            SND_FN.store(f, Relaxed);
        }
        let vb = SND_VOL.load(Relaxed);
        let wav: &'static [u8] = {
            let mut g = match SND_WAV.lock() { Ok(g) => g, Err(_) => return };
            match g.iter().find(|(k, _)| *k == vb) {
                Some((_, w)) => w,
                None => {
                    if g.len() >= 24 {
                        return;
                    }
                    let w: &'static [u8] = Box::leak(crate::sound::degauss_wav(f32::from_bits(vb)).into_boxed_slice());
                    g.push((vb, w));
                    w
                }
            }
        };
        let ps: unsafe extern "system" fn(*const c_char, Handle, u32) -> i32 = std::mem::transmute(SND_FN.load(Relaxed));
        let ok = ps(wav.as_ptr() as *const c_char, std::ptr::null_mut(), 0x0004 | 0x0001 | 0x0002);
        if ok == 0 && !SND_DEAD.swap(true, Relaxed) {
            log("Degauss PlaySound failed: sound off for this session");
        }
    }));
}
/// Plays the Degauss sound once per new trigger (startup, F5 enable, F4).
pub(super) fn snd_poll() {
    let at = DEGAUSS_AT.load(Relaxed);
    if at != u32::MAX && SND_AT.swap(at, Relaxed) != at {
        snd_degauss();
    }
}

// The 52 glu* proxy exports live in glu32_forward.c (linked into the DLL).
extern "C" {
    pub(super) fn retrorbis_glu_set_self(h: Handle);
}


// ---------------------------------------------------------------- scenes diagnostics (only log)
// Scene diagnostics (gated behind diag_scene + diag + gl_trace): observation only, no draws or mutations.
// visible GL state: reads (glGetTexImage of the R32F, uniform/UBO via wd_dump) and timestamp queries.
pub(super) static T_SDIAG: AtomicBool = AtomicBool::new(false);
pub(super) static SD_LINES: AtomicU32 = AtomicU32::new(0);
pub(super) static SD_KIND: Mutex<BTreeMap<u32, Option<usize>>> = Mutex::new(BTreeMap::new());
pub(super) static SD_COUNTS: [AtomicU32; 12] = [const { AtomicU32::new(0) }; 12];
pub(super) static SD_DUMPS: Mutex<(u32, u32, BTreeMap<u32, u32>)> = Mutex::new((u32::MAX, 0, BTreeMap::new()));
pub(super) static SD_DUMP_ROOMS: AtomicU32 = AtomicU32::new(0);
pub(super) static SD_SHOT_REQ: AtomicBool = AtomicBool::new(false);
pub(super) static SD_SHOT_STAMP: Mutex<Option<((u16, u16, u16, u16, u16, u16), String, Option<String>)>> = Mutex::new(None);
pub(super) static SD_DUMP_BUSY: AtomicBool = AtomicBool::new(false);
pub(super) static SD_SHOT_N: AtomicU32 = AtomicU32::new(0);
pub(super) static SD_KEY_LINES: AtomicU32 = AtomicU32::new(0);
pub(super) static SD_F7_PREV: AtomicBool = AtomicBool::new(false);
pub(super) static SD_GAKS: AtomicUsize = AtomicUsize::new(0);
pub(super) static SD_PERIOD: Mutex<(u32, u32, u32)> = Mutex::new((0, 0, 0)); // (start_frame, scene_frames, mask_reads)

#[cfg(feature = "dev-tools")]
mod dev_sd {
    use super::*;
    pub(crate) struct SdSample {
        pub(crate) seq: u32,
        pub(crate) room_t0: Option<std::time::Instant>,
        pub(crate) n: u32,
        pub(crate) rooms: u32,
        pub(crate) total: u32,
        pub(crate) want_pair: bool,
        pub(crate) prev: Option<(u32, Vec<f32>)>,
        pub(crate) last: Option<(std::time::Instant, Vec<crate::scenediag::Blob>)>,
        pub(crate) cap_room_logged: bool,
        pub(crate) cap_rooms_logged: bool,
        pub(crate) cap_total_logged: bool,
    }
    pub(crate) static SD_SAMPLE: Mutex<SdSample> = Mutex::new(SdSample { seq: u32::MAX, room_t0: None, n: 0, rooms: 0, total: 0, want_pair: false, prev: None, last: None, cap_room_logged: false, cap_rooms_logged: false, cap_total_logged: false });
    
    pub(crate) struct SdQ {
        pub(crate) ids: [[u32; 4]; 4],
        pub(crate) busy: [bool; 4],
        pub(crate) slot_frame: [u32; 4],
        pub(crate) cur: Option<usize>,
        pub(crate) prev: Option<(u32, u64)>,
        pub(crate) dead: bool,
        pub(crate) times: crate::scenediag::PassTimes,
    }
    pub(crate) static SD_Q: Mutex<Option<SdQ>> = Mutex::new(None);
    
    pub(crate) fn sd_log(msg: &str) {
        let n = SD_LINES.fetch_add(1, Relaxed);
        if n < crate::scenediag::LINE_MAX {
            log(msg);
        } else if n == crate::scenediag::LINE_MAX {
            log("scene: line cap reached, the scene diagnostics stay silent until the next session");
        }
    }
    
    /// Tracks engine character-lighting programs and dumps initial uniforms/PSConstants per room.
    pub(crate) fn sd_draw(kind: &str, mode: u32, count: i32) {
        use crate::scenediag::*;
        let prog = CUR_PROG.load(Relaxed);
        if prog == 0 {
            return;
        }
        let cached = SD_KIND.try_lock().ok().and_then(|m| m.get(&prog).cloned());
        let k = match cached {
            Some(k) => k,
            None => {
                let name = prog_name(prog);
                if name.is_empty() {
                    return; // names not known yet: retry at the next draw
                }
                let k = light_kind(&name);
                if let Ok(mut m) = SD_KIND.try_lock() {
                    m.insert(prog, k);
                }
                if let Some(i) = k {
                    sd_log(&format!("scene: light program {} = {} ({})", prog, KINDS[i], name));
                }
                k
            }
        };
        let Some(k) = k else { return };
        SD_COUNTS[k].fetch_add(1, Relaxed);
        if k == 11 {
            return;
        }
        let seq = WD_ROOM_SEQ.load(Relaxed);
        let nth = {
            let Ok(mut d) = SD_DUMPS.try_lock() else { return };
            if d.0 != seq {
                d.0 = seq;
                d.2.clear();
                d.1 = if SD_DUMP_ROOMS.fetch_add(1, Relaxed) >= LIGHT_ROOMS_MAX { u32::MAX } else { 0 };
            }
            if d.1 >= LIGHT_DUMPS_PER_ROOM {
                return;
            }
            let c = d.2.entry(prog).or_insert(0);
            if *c >= LIGHT_DUMPS_PER_PROG {
                return;
            }
            *c += 1;
            let nth = *c;
            d.1 += 1;
            nth
        };
        sd_log(&format!("scene: light {} prog {} room {} f{} draw no.{} of the room for this program (wdiag lines with uniforms and PSConstants follow)", KINDS[k], prog, wd_room_name(), FRAME.load(Relaxed), nth));
        unsafe { wd_dump(prog, kind, mode, count) };
    }
    
    /// GPU timestamp at the end of the frame: point 0 before our passes, 1 after fx, 2 after 16:9, 3 after overlay. Ring of 4 frames, reads without waiting.
    pub(crate) unsafe fn sd_ts(point: usize) {
        let Ok(mut g) = SD_Q.try_lock() else { return };
        if g.is_none() {
            let (gen, qc, giv, g64) = (wd_gl("glGenQueries"), wd_gl("glQueryCounter"), wd_gl("glGetQueryObjectiv"), wd_gl("glGetQueryObjectui64v"));
            if gen == 0 || qc == 0 || giv == 0 || g64 == 0 {
                *g = Some(SdQ { ids: [[0; 4]; 4], busy: [false; 4], slot_frame: [0; 4], cur: None, prev: None, dead: true, times: Default::default() });
                sd_log("scene: GPU timestamp queries not available (glQueryCounter): per-pass times not measured");
                return;
            }
            let gen: unsafe extern "system" fn(i32, *mut u32) = std::mem::transmute(gen);
            let mut ids = [0u32; 16];
            gen(16, ids.as_mut_ptr());
            let mut q = SdQ { ids: [[0; 4]; 4], busy: [false; 4], slot_frame: [0; 4], cur: None, prev: None, dead: false, times: Default::default() };
            for s in 0..4 {
                for p in 0..4 {
                    q.ids[s][p] = ids[s * 4 + p];
                }
            }
            *g = Some(q);
            sd_log("scene: GPU timestamps active (glQueryCounter, 4x4 queries, read 4 frames late without waits)");
        }
        let Some(q) = g.as_mut() else { return };
        if q.dead {
            return;
        }
        let qc: unsafe extern "system" fn(u32, u32) = std::mem::transmute(wd_gl("glQueryCounter"));
        if point == 0 {
            let f = FRAME.load(Relaxed);
            let s = (f % 4) as usize;
            if q.busy[s] {
                let giv: unsafe extern "system" fn(u32, u32, *mut i32) = std::mem::transmute(wd_gl("glGetQueryObjectiv"));
                let g64: unsafe extern "system" fn(u32, u32, *mut u64) = std::mem::transmute(wd_gl("glGetQueryObjectui64v"));
                let mut avail = 0i32;
                giv(q.ids[s][3], 0x8867, &mut avail);
                if avail == 0 {
                    q.cur = None;
                    return; // still in flight: this frame is not measured
                }
                let mut t = [0u64; 4];
                for p in 0..4 {
                    g64(q.ids[s][p], 0x8866, &mut t[p]);
                }
                let fr = q.slot_frame[s];
                let prev_end = match q.prev {
                    Some((pf, e)) if pf.wrapping_add(1) == fr => e,
                    _ => 0,
                };
                for (i, d) in crate::scenediag::pass_deltas(t, prev_end).iter().enumerate() {
                    if let Some(ns) = d {
                        q.times.push(i, *ns);
                    }
                }
                q.prev = Some((fr, t[3]));
                q.busy[s] = false;
            }
            qc(q.ids[s][0], 0x8E28);
            q.cur = Some(s);
            q.slot_frame[s] = f;
        } else if let Some(s) = q.cur {
            qc(q.ids[s][point.min(3)], 0x8E28);
            if point >= 3 {
                q.busy[s] = true;
                q.cur = None;
            }
        }
    }
    
    /// End-of-frame scene diagnostics: samples R32F mask, polls F7, and emits periodic summaries.
    pub(crate) unsafe fn sd_frame() {
        use crate::scenediag::*;
        let f = FRAME.load(Relaxed);
        let scene = scene_now(f);
        // Poll F7 via GetAsyncKeyState to compare with SDL keyboard events.
        if SD_GAKS.load(Relaxed) == 0 {
            SD_GAKS.store(user32_fn(b"GetAsyncKeyState\0"), Relaxed);
        }
        let gaks = SD_GAKS.load(Relaxed);
        if gaks != 0 {
            let gk: unsafe extern "system" fn(i32) -> i16 = std::mem::transmute(gaks);
            let down = gk(0x76) as u16 & 0x8000 != 0;
            if down && !SD_F7_PREV.swap(true, Relaxed) && SD_KEY_LINES.fetch_add(1, Relaxed) < 300 {
                sd_log(&format!("scene: F7 key pressed (keyboard, GetAsyncKeyState) f{} room {} scene={}; F7 is not used by the loader in this version", f, wd_room_name(), scene));
            }
            if !down {
                SD_F7_PREV.store(false, Relaxed);
            }
        }
        // ---- periodic lines: counts of the light programs and times per pass
        let period_line = {
            let Ok(mut p) = SD_PERIOD.try_lock() else { return };
            if p.0 == 0 {
                p.0 = f;
            }
            if scene {
                p.1 += 1;
            }
            if f.wrapping_sub(p.0) >= PERIOD_FRAMES {
                let r = (f.wrapping_sub(p.0), p.1, p.2);
                *p = (f, 0, 0);
                Some(r)
            } else {
                None
            }
        };
        if let Some((frames, scene_frames, reads)) = period_line {
            let mut c = [0u32; 12];
            for (i, a) in SD_COUNTS.iter().enumerate() {
                c[i] = a.swap(0, Relaxed);
            }
            sd_log(&format!("scene: engine lights, average per frame over {} frames ({} of scene) room {}: {}", frames, scene_frames, wd_room_name(), kinds_text(&c, frames)));
            let t = SD_Q.try_lock().ok().and_then(|mut g| g.as_mut().filter(|q| !q.dead).map(|q| q.times.text()));
            if let Some(t) = t {
                sd_log(&format!("scene: GPU times per pass (timestamp) over {} frames, mask reads in the period {} (frames with a read lengthen 'game'): {}; fx={} wide={}", frames, reads, t,
                    FX.lock().ok().and_then(|g| g.map(|p| p.active())).unwrap_or(false), WIDE_ON.load(Relaxed)));
            }
        }
        // Periodic character depth mask sampling (end-of-frame R32F).
        if !scene {
            // Handle F8 mask dump even outside 3D scenes (closeups, photos, scripted screens).
            // if in this frame there is a character R32F the mask is written, otherwise a `not applicable` file
            if SD_SHOT_REQ.swap(false, Relaxed) {
                sd_shot_offscene(f);
            }
            return;
        }
        let seq = WD_ROOM_SEQ.load(Relaxed);
        let shot = SD_SHOT_REQ.swap(false, Relaxed);
        let Ok(mut st) = SD_SAMPLE.try_lock() else { return };
        let now = std::time::Instant::now();
        if st.seq != seq {
            st.seq = seq;
            st.room_t0 = Some(now);
            st.n = 0;
            st.prev = None;
            st.last = None;
            st.want_pair = false;
            st.cap_room_logged = false;
            st.rooms += 1;
            if st.rooms == ROOMS_MAX + 1 && !st.cap_rooms_logged {
                st.cap_rooms_logged = true;
                sd_log(&format!("scene: cap of {} sampled rooms reached (f{}): from the next room no periodic samples (F8 remains)", ROOMS_MAX, f));
            }
        }
        let since_ms = now.duration_since(st.room_t0.unwrap_or(now)).as_millis() as u64;
        let pair_due = st.want_pair && st.prev.as_ref().map(|(pf, _)| pf.wrapping_add(1) == f).unwrap_or(false);
        let periodic = st.rooms <= ROOMS_MAX && st.total < MASKS_MAX && sample_due(since_ms, st.n);
        if st.n >= SAMPLES_PER_ROOM && !st.cap_room_logged {
            st.cap_room_logged = true;
            sd_log(&format!("scene: room {} f{}: cap of {} samples per room reached (t+{} ms): no more periodic samples in this visit", wd_room_name(), f, SAMPLES_PER_ROOM, since_ms));
        }
        if st.total >= MASKS_MAX && !st.cap_total_logged {
            st.cap_total_logged = true;
            sd_log(&format!("scene: cap of {} periodic mask reads reached (f{}): from here only F8", MASKS_MAX, f));
        }
        if !(shot || pair_due || periodic) {
            if st.want_pair && !pair_due {
                st.want_pair = false;
                st.prev = None;
            }
            return;
        }
        // only the R32F attached in this frame (or the previous one), not the largest ever seen
        let fr = DG_R32_FRAME.try_lock().ok().map(|m| m.clone()).unwrap_or_default();
        let fnow = FRAME.load(Relaxed);
        let r32 = DG_R32_LAST.try_lock().ok().and_then(|m| m.iter().filter(|(_, t)| fr.get(*t).map(|af| fnow.wrapping_sub(*af) <= 1).unwrap_or(false)).max_by_key(|((w, h), _)| (*w as i64) * (*h as i64)).map(|((w, h), t)| (*t, *w, *h)));
        let Some((t, w, h)) = r32 else {
            if st.n == 0 && !st.cap_room_logged {
                sd_log(&format!("scene: room {} f{}: no R32F texture seen among the attachments (needs diag = true): mask not read", wd_room_name(), f));
                st.cap_room_logged = true;
            }
            return;
        };
        let Some(buf) = zp_read(t, w, h) else {
            sd_log(&format!("scene: room {} f{}: R32F read tex{} {}x{} failed", wd_room_name(), f, t, w, h));
            st.n += 1;
            return;
        };
        if let Ok(mut p) = SD_PERIOD.try_lock() {
            p.2 += 1;
        }
        let s = analyze(&buf, w as usize, h as usize);
        let why = if shot { "F8 screenshot (same frame as PNG)".to_string() } else if pair_due { "pair (next frame)".to_string() } else { format!("periodic t+{} ms", since_ms) };
        let n = st.n + 1;
        // Measure movement since the previous sample in the same room visit (skipping paired frames).
        let mv = if pair_due {
            String::new()
        } else {
            let txt = match st.last.as_ref() {
                Some((t0, blobs)) => {
                    let age = now.duration_since(*t0).as_millis() as u64;
                    let (m, d) = motion(blobs, &s.blobs);
                    format!("; moto: {}", motion_text(m, d, age))
                }
                None => "; motion: n/a (first sample of the visit)".to_string(),
            };
            st.last = Some((now, s.blobs.clone()));
            txt
        };
        sd_log(&format!("scene: mask #{} room {} f{} {} tex{}: {}{}", n, wd_room_name(), f, why, t, mask_text(&s), mv));
        if shot {
            let stamp = SD_SHOT_STAMP.lock().ok().and_then(|mut g| g.take());
            if let Some((tm, dir, base)) = stamp {
                let wp = wide_params();
                sd_log(&format!("scene: F8 f{} presentation for the analysis: window {}x{}, wide_on {}, q2 {}, balance {:.3}, crt {} k {:.3}, quad mode {}, mask {}x{} (scene)",
                    f, WIDE_W.load(Relaxed), WIDE_H.load(Relaxed), WIDE_ON.load(Relaxed), wp.map(|p| p.q2).unwrap_or(-1), wp.map(|p| p.balance).unwrap_or(f32::NAN),
                    wp.map(|p| p.crt).unwrap_or(-1), wp.map(|p| p.crt_k).unwrap_or(f32::NAN), WIDE_MODE.load(Relaxed), w, h));
                sd_dump_mask(&buf, w as usize, h as usize, tm, dir, f, base);
            }
        }
        if pair_due {
            if let Some((pf, a)) = st.prev.take() {
                if a.len() == buf.len() {
                    let (flip, dz, mx) = stability(&a, &buf, 0.001);
                    sd_log(&format!("scene: mask stability room {} f{} -> f{}: pixels with a different mask {} ({:.3}% of the frame), pixels with |dz| > 0.001 {}, max |dz| {:.5} (characters still: expected ~0)", wd_room_name(), pf, f, flip, 100.0 * flip as f64 / buf.len().max(1) as f64, dz, mx));
                }
            }
            st.want_pair = false;
        } else if periodic && st.n % 2 == 0 {
            st.prev = Some((f, buf));
            st.want_pair = true;
        }
        if periodic {
            st.n += 1;
            st.total += 1;
        }
    }
    
    /// F8 outside the 3D scene. R32F attached in this frame (or the previous one) = mask as in the scene;
    /// no R32F = no 3D character drawn: `<base>_mask_na.txt` (the tour writes `mask not applicable`).
    pub(crate) unsafe fn sd_shot_offscene(f: u32) {
        use crate::scenediag::{analyze, mask_text};
        let Some((tm, dir, base)) = SD_SHOT_STAMP.lock().ok().and_then(|mut g| g.take()) else { return };
        let fr = DG_R32_FRAME.try_lock().ok().map(|m| m.clone()).unwrap_or_default();
        let fnow = FRAME.load(Relaxed);
        let r32 = DG_R32_LAST.try_lock().ok().and_then(|m| m.iter().filter(|(_, t)| fr.get(*t).map(|af| fnow.wrapping_sub(*af) <= 1).unwrap_or(false)).max_by_key(|((w, h), _)| (*w as i64) * (*h as i64)).map(|((w, h), t)| (*t, *w, *h)));
        let read = r32.and_then(|(t, w, h)| zp_read(t, w, h).map(|b| (b, w, h)));
        match read {
            Some((buf, w, h)) => {
                let s = analyze(&buf, w as usize, h as usize);
                sd_log(&format!("scene: F8 f{} OUTSIDE the 3D scene (room {}): R32F {}x{} present, mask written anyway: {}", f, wd_room_name(), w, h, mask_text(&s)));
                sd_dump_mask(&buf, w as usize, h as usize, tm, dir, f, base);
            }
            None => {
                let stem = base.unwrap_or_else(|| crate::scenediag::mask_stem(tm.0, tm.1, tm.2, tm.3, tm.4, tm.5));
                let p = format!("{}\\{}_mask_na.txt", dir, stem);
                let txt = format!("mask not applicable: F8 outside the 3D scene (room {}, frame {}), no character R32F in this frame (no 3D character drawn)\r\n", wd_room_name(), f);
                let _ = std::fs::create_dir_all(&dir);
                match std::fs::write(&p, txt) {
                    Ok(()) => sd_log(&format!("scene: F8 f{} outside the 3D scene (room {}): no R32F, mask not applicable -> {}", f, wd_room_name(), p)),
                    Err(e) => sd_log(&format!("scene: F8 f{} outside the scene: {} not written ({})", f, p, e)),
                }
            }
        }
    }
    
    /// Records the F8 screenshot timestamp (YYYYMMDD_HHMMSS) and requests a matching depth mask dump.
    pub(crate) fn sd_shot_note(tm: (u16, u16, u16, u16, u16, u16), dir: &str, base: Option<String>) {
        let n = if base.is_some() { 0 } else { SD_SHOT_N.fetch_add(1, Relaxed) };
        if n < crate::scenediag::SHOTS_MAX {
            if let Ok(mut g) = SD_SHOT_STAMP.lock() {
                *g = Some((tm, dir.to_string(), base));
            }
            SD_SHOT_REQ.store(true, Relaxed);
        } else if n == crate::scenediag::SHOTS_MAX {
            sd_log(&format!("scene: cap of {} F8 with mask reached: the next screenshots have no mask dump", crate::scenediag::SHOTS_MAX));
        }
    }
    
    /// Writes F8 depth masks next to the screenshot: <stem>_mask16.png (16-bit gray) and
    /// <stem>_cov.png (8-bit coverage), encoded asynchronously on a worker thread.
    pub(crate) fn sd_dump_mask(buf: &[f32], w: usize, h: usize, tm: (u16, u16, u16, u16, u16, u16), dir: String, f: u32, over: Option<String>) {
        if SD_DUMP_BUSY.swap(true, Relaxed) {
            sd_log(&format!("scene: mask dump f{}: the previous one is still being written, skipped", f));
            return;
        }
        let m16 = crate::scenediag::mask16_be(buf, w, h);
        let c8 = crate::scenediag::cover8(buf, w, h);
        // In tour mode, overwrite using the background stem so resuming refreshes the same capture.
        let fixed = over.is_some();
        let base = over.unwrap_or_else(|| crate::scenediag::mask_stem(tm.0, tm.1, tm.2, tm.3, tm.4, tm.5));
        std::thread::spawn(move || {
            let r = catch_unwind(AssertUnwindSafe(|| -> Result<(String, usize, String, usize), String> {
                std::fs::create_dir_all(&dir).map_err(|e| format!("folder {} not created ({})", dir, e))?;
                let mut n = 1u32;
                let (mut p16, mut pc);
                loop {
                    let stem = if n <= 1 { base.clone() } else { format!("{}_{}", base, n) };
                    p16 = format!("{}\\{}_mask16.png", dir, stem);
                    pc = format!("{}\\{}_cov.png", dir, stem);
                    if fixed || !std::path::Path::new(&p16).exists() || n > 50 {
                        break;
                    }
                    n += 1;
                }
                let a = crate::png::encode_gray(w as u32, h as u32, 16, &m16)?;
                let b = crate::png::encode_gray(w as u32, h as u32, 8, &c8)?;
                std::fs::write(&p16, &a).map_err(|e| format!("writing {} failed ({})", p16, e))?;
                std::fs::write(&pc, &b).map_err(|e| format!("writing {} failed ({})", pc, e))?;
                Ok((p16, a.len(), pc, b.len()))
            }));
            match r {
                Ok(Ok((p16, n16, pc, nc))) => sd_log(&format!("scene: mask dump F8 f{}: {} ({}x{}, 16 bit, {} bytes) and {} (8 bit, {} bytes); same moment as the screenshot", f, p16, w, h, n16, pc, nc)),
                Ok(Err(e)) => sd_log(&format!("scene: mask dump F8 f{} FAILED: {}", f, e)),
                Err(_) => sd_log("scene: mask dump F8: PANIC in the PNG encoding (game intact)"),
            }
            SD_DUMP_BUSY.store(false, Relaxed);
        });
    }
}
#[cfg(feature = "dev-tools")]
pub(super) use dev_sd::*;
#[cfg(not(feature = "dev-tools"))]
#[inline] pub(super) fn sd_draw(_kind: &str, _mode: u32, _count: i32) {}
#[cfg(not(feature = "dev-tools"))]
#[inline] pub(super) unsafe fn sd_ts(_point: usize) {}
#[cfg(not(feature = "dev-tools"))]
#[inline] pub(super) unsafe fn sd_frame() {}
#[cfg(not(feature = "dev-tools"))]
#[inline] pub(super) fn sd_shot_note(_tm: (u16, u16, u16, u16, u16, u16), _dir: &str, _base: Option<String>) {}
#[cfg(not(feature = "dev-tools"))]
#[inline] pub(super) unsafe fn sd_shot_offscene(_f: u32) {}
