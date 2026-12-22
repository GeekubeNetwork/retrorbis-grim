// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
#[allow(unused_imports)]
use super::*;

// ---------------------------------------------------------------- HD .snm movies from our H.264 video
// Recognition: crate::snm (MD5 of full 640x480 frame or non-0xF0F0 crop for small movies).
// Decoding: native/retrorbis_grim_mf.cpp (Windows Media Foundation loaded at runtime) on a worker thread,
// prefetching upcoming frames (4 at 3x, 3 at 4x; 128 MiB cap, see crate::snm::buffer_policy).
extern "C" {
    pub(super) fn retrorbis_mf_init() -> i32;
    pub(super) fn retrorbis_mf_thread_init() -> i32;
    pub(super) fn retrorbis_mf_open(path: *const u16, w: *mut i32, h: *mut i32, hr: *mut i32) -> *mut c_void;
    pub(super) fn retrorbis_mf_read(m: *mut c_void, dst: *mut u8, cap: i32, ts: *mut i64, w: *mut i32, h: *mut i32) -> i32;
    pub(super) fn retrorbis_mf_seek(m: *mut c_void, t: i64) -> i32;
    pub(super) fn retrorbis_mf_close(m: *mut c_void);
}
pub(super) static SNM_T: OnceLock<crate::snm::SnmTable> = OnceLock::new();
pub(super) static SNM_ON: AtomicBool = AtomicBool::new(false);
pub(super) static SNM_LOG_ALL: AtomicBool = AtomicBool::new(false);
pub(super) static SNM_GEN: AtomicU32 = AtomicU32::new(0);
pub(super) static SNM_HD_N: AtomicU32 = AtomicU32::new(0);
/// Count of HD movie frames uploaded via glTexSubImage2D (reusing existing GPU storage).
pub(super) static SNM_SUB_N: AtomicU32 = AtomicU32::new(0);
pub(super) static SNM_MISS_N: AtomicU32 = AtomicU32::new(0);
pub(super) static SNM_REUSE_N: AtomicU32 = AtomicU32::new(0);
/// Last 640x480 movie frame (tex, bytes, HD key) used to skip MD5 on repeated uploads.
pub(super) static SNM_LAST_DATA: Mutex<Option<(u32, Vec<u8>, String)>> = Mutex::new(None);
/// Consecutive not-ready frames held on the previous HD frame (up to SNM_HOLD_MAX).
pub(super) static SNM_HOLD_RUN: AtomicU32 = AtomicU32::new(0);
/// Consecutive not-ready frame streak per video for crate::snm::frame_wait_ms.
pub(super) static SNM_MISS_RUN: Mutex<(String, u32)> = Mutex::new((String::new(), 0));
pub(super) const SNM_HOLD_MAX: u32 = 90;
/// True if the last snm_apply held the previous frame while awaiting decode.
pub(super) static SNM_HELD: AtomicBool = AtomicBool::new(false);
/// Count of movie loops that started with frame 0 already prefetched.
pub(super) static SNM_WRAP_N: AtomicU32 = AtomicU32::new(0);
pub(super) static SNM_MD5_LOGGED: AtomicU32 = AtomicU32::new(0);
/// Per-video MD5 log throttling: first 30 lines, then 1 every 100.
pub(super) static SNM_MD5_VID: Mutex<(String, u32)> = Mutex::new((String::new(), 0));
pub(super) static SNM_LAST_MD5: Mutex<BTreeMap<u32, String>> = Mutex::new(BTreeMap::new());
pub(super) static SNM_TEX: Mutex<BTreeMap<u32, String>> = Mutex::new(BTreeMap::new());
pub(super) static SNM_LAST: Mutex<String> = Mutex::new(String::new());
pub(super) static SNM_NOFILE: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());
pub(super) const SNM_FPS: u32 = 15;
/// Total decoder seeks performed this session (for diagnostics).
pub(super) static SNM_SEEK_N: AtomicU32 = AtomicU32::new(0);
// Prefetch / keep-behind window scaled by frame size (crate::snm::buffer_policy):
// up to 1920x1440 (3x) = 4/2; 2560x1920 (4x, 18.75 MiB) = 3/1 (~94 MiB).
/// Idle timeout (ms) before closing the decoder and freeing buffers (EOF uses SNM_IDLE_EOF_MS).
pub(super) const SNM_IDLE_MS: u128 = 2500;
pub(super) const SNM_IDLE_EOF_MS: u128 = 600;
pub(super) const SNM_MD5_LOG_MAX: u32 = 20000;

pub(super) struct SnmPlay {
    pub(super) video: String,
    pub(super) gen: u32,
    pub(super) want: u32,
    pub(super) w: u32,
    pub(super) h: u32,
    pub(super) frames: BTreeMap<u32, Arc<Vec<u8>>>,
    pub(super) failed: Option<String>,
    pub(super) eof_at: Option<u32>,
    /// Timestamp of the last engine frame request (used to close idle or finished decoders).
    pub(super) touched: std::time::Instant,
}
pub(super) static SNM_PLAY: Mutex<Option<SnmPlay>> = Mutex::new(None);
/// Worker thread join handle so a previous decoder is fully closed before opening a new one.
pub(super) static SNM_JOIN: Mutex<Option<std::thread::JoinHandle<()>>> = Mutex::new(None);
/// texture on which we recognised an HD frame of the open movie (video, tex)
pub(super) static SNM_FILM_TEX: Mutex<Option<(String, u32)>> = Mutex::new(None);
pub(super) static SNM_DUMP_SKIP: AtomicU32 = AtomicU32::new(0);
/// Last recognized .snm frame per texture (timed fallback safety net).
pub(super) static SNM_HIT_AT: Mutex<BTreeMap<u32, (crate::snm::Hit, std::time::Instant)>> = Mutex::new(BTreeMap::new());
pub(super) static SNM_NET_N: AtomicU32 = AtomicU32::new(0);
pub(super) static SNM_DUMP: AtomicBool = AtomicBool::new(false);
pub(super) static SNM_DUMP_N: AtomicU32 = AtomicU32::new(0);
pub(super) const SNM_DUMP_MAX: u32 = 48;
/// Max duration (ms) covered by the timed fallback safety net.
pub(super) const SNM_NET_MS: u128 = 2000;
pub(super) static HOLD_N: AtomicU32 = AtomicU32::new(0);
/// Last HD .snm frame shown (video, index) to disambiguate repeated MD5s in the same video.
pub(super) static SNM_SHOWN: Mutex<Option<(String, u32)>> = Mutex::new(None);
/// Per-video HD coverage counters logged when the decoder closes.
#[derive(Default, Clone)]
pub(super) struct SnmCov {
    pub(super) opened: u32,
    pub(super) recognised: u32,
    pub(super) hd: u32,
    pub(super) not_ready: u32,
    pub(super) unknown: u32,
    pub(super) dup_moved: u32,
}
pub(super) static SNM_COV: Mutex<BTreeMap<String, SnmCov>> = Mutex::new(BTreeMap::new());
pub(super) fn snm_cov(video: &str, f: impl FnOnce(&mut SnmCov)) {
    if let Ok(mut m) = SNM_COV.lock() {
        f(m.entry(video.to_string()).or_default());
    }
}
/// Disambiguation context for repeated MD5s (open .snm video and last displayed HD frame).
pub(super) fn snm_ctx(t: &crate::snm::SnmTable) -> crate::snm::Ctx {
    let snm = LAST_SNM.lock().map(|s| s.clone()).unwrap_or_default();
    crate::snm::Ctx { open_video: if snm.is_empty() { None } else { t.video_for_snm(&snm) }, last: SNM_SHOWN.lock().ok().and_then(|s| s.clone()) }
}

/// Starts or seeks decoding of `video` (e.g. ga_limo2.mp4) at frame `at`.
/// Closes and frees any previously running video decoder before opening a new one.
pub(super) fn snm_stop_if_other(next: &str) {
    let cur = SNM_PLAY.lock().ok().and_then(|g| g.as_ref().map(|p| p.video.clone()));
    if crate::snm::switch_action(cur.as_deref(), next) != crate::snm::Switch::StopThenStart {
        return;
    }
    let prev = cur.unwrap_or_default();
    if let Ok(mut g) = SNM_PLAY.lock() {
        if let Some(p) = g.as_mut() {
            if p.video != next {
                p.frames.clear();
            }
        }
    }
    SNM_GEN.fetch_add(1, Relaxed);
    let handle = SNM_JOIN.lock().ok().and_then(|mut j| j.take());
    if let Some(h) = handle {
        let _ = h.join();
    }
    log_verbose(&format!("snm: previous decoder ({}) closed before opening {}", prev, next));
    diag(&format!("previous decoder closed before opening {}", next));
}

pub(super) fn snm_start(video: &str, at: u32) -> bool {
    let mut retry = false;
    {
        let Ok(mut g) = SNM_PLAY.lock() else { return false };
        if let Some(p) = g.as_mut() {
            if p.video == video {
                if p.failed.is_none() {
                    p.want = at;
                    p.touched = std::time::Instant::now();
                    return true;
                }
                if p.failed.as_deref() != Some("low memory") {
                    return false;
                }
                // Retry HD decode after >= 1000 ms once memory pressure returns to level 0 (max 2 retries).
                let (n, since) = SNM_RETRY.lock().ok().and_then(|r| r.get(video).map(|e| (e.0, e.1.elapsed().as_millis() as u64))).unwrap_or((crate::snm::RETRY_MAX, 0));
                if since < crate::snm::RETRY_AFTER_MS || n >= crate::snm::RETRY_MAX {
                    return false;
                }
                let (free, largest) = mem_sample(300);
                if !crate::snm::retry_hd(since, n, free, largest) {
                    return false;
                }
                if let Ok(mut r) = SNM_RETRY.lock() {
                    if let Some(e) = r.get_mut(video) {
                        e.0 += 1;
                    }
                }
                log_verbose(&format!("mem: new HD attempt for movie {} ({}/{}) {} ms after the suspension: free {} MB, largest block {} MB", video, n + 1, crate::snm::RETRY_MAX, since, free, largest));
                p.frames.clear();
                retry = true;
            }
        }
    }
    if retry {
        // the suspended decoder has already exited (failed): close its handle before opening a new one
        SNM_GEN.fetch_add(1, Relaxed);
        if let Some(h) = SNM_JOIN.lock().ok().and_then(|mut j| j.take()) {
            let _ = h.join();
        }
    }
    let file = format!("snmhd_{}", video);
    let Some(path) = index().and_then(|ix| ix.lookup(&file).map(|s| s.to_string())) else {
        if SNM_NOFILE.lock().map(|mut n| n.insert(file.clone())).unwrap_or(false) {
            log_verbose(&format!("snm: {} is not in the mods: the frames of {} stay 640x480", file, video));
        }
        return false;
    };
    snm_stop_if_other(video);
 // before any HD decoder, free all decoded PNGs that were never used (any age) and the HD cache down to 1
    {
        let (nj, nc) = mem_shed(0, 1);
        if nj + nc > 0 {
            let (f, l) = mem_sample(0);
            log_verbose(&format!("mem: before the decoder of {}: released {} waiting PNGs and {} HD backgrounds; free {} MB, largest block {} MB", video, nj, nc, f, l));
        }
    }
    // with critical memory (even after freeing the cache) do not open a new HD decoder
    let now_ms = MEM_EPOCH.get_or_init(std::time::Instant::now).elapsed().as_millis() as u64;
    if now_ms < SNM_MEM_BLOCK_MS.load(Relaxed) {
        return false; // refused recently: do not check again every frame
    }
    if mem_guard("opening the decoder", 300) == 2 {
        SNM_MEM_BLOCK_MS.store(now_ms + 2000, Relaxed);
        let n = SNM_MEM_REFUSED.fetch_add(1, Relaxed) + 1;
        if n <= 5 || n % 100 == 0 {
            log(&format!("mem: decoder of {} not opened for low memory ({} refusals): its frames stay 640x480", video, n));
        }
        return false;
    }
    // recovers the handle of a decoder that already closed on its own (video finished / abandoned)
    if let Some(h) = SNM_JOIN.lock().ok().and_then(|mut j| j.take()) {
        let _ = h.join();
    }
    let gen = SNM_GEN.fetch_add(1, Relaxed) + 1;
    if let Ok(mut g) = SNM_PLAY.lock() {
        *g = Some(SnmPlay { video: video.to_string(), gen, want: at, w: 0, h: 0, frames: BTreeMap::new(), failed: None, eof_at: None, touched: std::time::Instant::now() });
    }
    let v = video.to_string();
    let h = std::thread::spawn(move || {
        if catch_unwind(AssertUnwindSafe(|| snm_thread(gen, &v, &path))).is_err() {
            log(&format!("snm: PANIC in the decode thread of {}: its frames stay 640x480", v));
            snm_fail(gen, "panic");
        }
    });
    if let Ok(mut j) = SNM_JOIN.lock() {
        *j = Some(h);
    }
    true
}

pub(super) fn snm_fail(gen: u32, why: &str) {
    if let Ok(mut g) = SNM_PLAY.lock() {
        if let Some(p) = g.as_mut() {
            if p.gen == gen {
                p.failed = Some(why.to_string());
                p.frames.clear();
            }
        }
    }
}

pub(super) fn snm_thread(gen: u32, video: &str, path: &str) {
    unsafe {
        retrorbis_mf_thread_init();
    }
    let wpath: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    let (mut w, mut h, mut hr) = (0i32, 0i32, 0i32);
    let t0 = std::time::Instant::now();
    let m = unsafe { retrorbis_mf_open(wpath.as_ptr(), &mut w, &mut h, &mut hr) };
    if m.is_null() {
        log(&format!("snm: {} not decodable (Media Foundation, open failed hr={:#x}): its frames stay 640x480", video, hr as u32));
        snm_fail(gen, "open failed");
        return;
    }
    log_verbose(&format!("snm: decoding of {} opened ({}x{}, {} ms; Media Foundation H.264 -> BGRA)", video, w, h, t0.elapsed().as_millis()));
    // a video with only key frames = instant seek, the decoder skips the frames already passed
    let sync = crate::snm::mp4_sync_info_file(path);
    let fast_seek = crate::snm::all_sync(sync);
    log(&format!(
        "snm: {}: {} -> {}",
        video,
        match sync {
            Some((n, s)) => format!("{} frames, {} key", n, s),
            None => "key frames not read".to_string(),
        },
        if fast_seek { "instant seek (if the decoder falls behind it jumps straight to the requested frame)" } else { "seek only backwards or for big jumps, as before" }
    ));
    let set_dims = |w: i32, h: i32| {
        if let Ok(mut g) = SNM_PLAY.lock() {
            if let Some(p) = g.as_mut().filter(|p| p.gen == gen) {
                p.w = w as u32;
                p.h = h as u32;
                p.frames.clear();
            }
        }
    };
    set_dims(w, h);
    // Reuse pooled frame buffers or fallible allocation so low memory never terminates the process.
    let Some(mut buf) = frame_vec((w.max(1) * h.max(1) * 4) as usize) else {
        log(&format!("mem: {}: buffer of {} MB cannot be allocated: its frames stay 640x480", video, (w.max(1) * h.max(1) * 4) as usize >> 20));
        snm_fail(gen, "out of memory");
        unsafe { retrorbis_mf_close(m) };
        return;
    };
    // Buffer depth scaled by frame weight (4x uses 2 ahead, 1 behind).
    let (mut snm_ahead, mut snm_keep_behind) = crate::snm::buffer_policy(buf.len());
    let scale = SNM_T.get().and_then(|t| t.dims.get(video).copied()).and_then(|(w6, h6)| crate::snm::scale_of(w as u32, h as u32, w6, h6));
    log_verbose(&format!("snm: {}: scale {} (video {}x{}), buffer {} frames ahead and {} behind ({} MB each)", video, scale.map(|s| format!("{}x", s)).unwrap_or_else(|| "not valid: stays 640".into()), w, h, snm_ahead, snm_keep_behind, buf.len() >> 20));
    let big_video = buf.len() > crate::snm::BIG_FRAME_BYTES;
    if big_video {
        SNM_BIG.store(true, Relaxed);
        // Large 4x buffers: shed old caches before allocating 4-5 x 18.75 MB frames.
        // Evict stale prefetches regardless of age and trim HD background cache to 1.
        let (nj, nc) = mem_shed(0, 1);
        let (f, l) = mem_sample(0);
        log_verbose(&format!("mem: big video {} opened: released {} waiting PNGs and {} HD backgrounds; free {} MB, largest block {} MB", video, nj, nc, f, l));
    }
    let mut next: u32 = 0;
    let mut eof = false;
    let (mut n_dec, mut sum_ms, mut max_ms, mut seeks, mut logged_eof) = (0u32, 0f64, 0f64, 0u32, false);
    let mut idle_exit: Option<&str> = None;
    let mut after_change = false;
    // Seamless movie looping: on EOF, seek to 0 and prefetch frame 0 before the engine loops
    // (eliminates 45-150 ms loop stalls).
    let (mut wrap_pre, mut wrap_tried, mut eof_n) = (false, false, 0u32);
    loop {
        if SNM_GEN.load(Relaxed) != gen {
            break;
        }
        let mut recycle: Vec<Arc<Vec<u8>>> = Vec::new();
        let (want, have) = {
            let Ok(mut g) = SNM_PLAY.lock() else { break };
            let Some(p) = g.as_mut().filter(|p| p.gen == gen) else { break };
            if p.failed.is_some() {
                idle_exit = Some("suspended (low memory or error)");
                break;
            }
            // Close finished or abandoned decoders immediately to release memory.
            let idle = p.touched.elapsed().as_millis();
            if (eof && idle > SNM_IDLE_EOF_MS) || idle > SNM_IDLE_MS {
                idle_exit = Some(if eof { "video finished" } else { "no request from the engine" });
                break;
            }
            let want = p.want;
            let stale: Vec<u32> = p.frames.keys().copied().filter(|k| !(*k + snm_keep_behind >= want && *k <= want + snm_ahead + 1) && !(wrap_pre && *k == 0)).collect();
            for k in stale {
                if let Some(a) = p.frames.remove(&k) {
                    recycle.push(a);
                }
            }
            (want, p.frames.contains_key(&want))
        };
        for a in recycle {
            frame_recycle(a);
        }
        if wrap_pre && have && want < 4 {
            // Engine restarted from frame 0: continue decoding from frame 1 without seeking.
            wrap_pre = false;
            wrap_tried = false;
            eof = false;
            if let Ok(mut g) = SNM_PLAY.lock() {
                if let Some(p) = g.as_mut().filter(|p| p.gen == gen) {
                    p.eof_at = None;
                }
            }
        }
        if let Some(target) = crate::snm::seek_target(want, next, have, snm_ahead, fast_seek) {
            // rule in crate::snm::seek_target (first: only behind o over next + 2*ahead)
            wrap_pre = false;
            let r = unsafe { retrorbis_mf_seek(m, crate::snm::time_of_frame(target, SNM_FPS)) };
            seeks += 1;
            let ns = SNM_SEEK_N.fetch_add(1, Relaxed) + 1;
            if crate::snm::seek_line_due(ns) {
                log_verbose(&format!("snm: {} seek to #{} (decoder at #{}, {}; {} seeks so far)", video, target, next, if target < next { "backward" } else { "was backward" }, ns));
            }
            if r < 0 {
                log(&format!("snm: {}: seek to frame {} failed hr={:#x}", video, want, r as u32));
            }
            next = want;
            eof = false;
            if let Ok(mut g) = SNM_PLAY.lock() {
                if let Some(p) = g.as_mut().filter(|p| p.gen == gen) {
                    p.eof_at = None;
                }
            }
        }
        if eof && !wrap_pre && !wrap_tried && eof_n > 4 && want + snm_ahead + 2 >= eof_n {
            wrap_tried = true;
            let mut ok = false;
            if unsafe { retrorbis_mf_seek(m, crate::snm::time_of_frame(0, SNM_FPS)) } >= 0 {
                let (mut ts2, mut nw2, mut nh2) = (0i64, w, h);
                let r2 = unsafe { retrorbis_mf_read(m, buf.as_mut_ptr(), buf.len() as i32, &mut ts2, &mut nw2, &mut nh2) };
                if (r2 == 1 || r2 == 3) && crate::snm::frame_of_time(ts2, SNM_FPS) == 0 && (nw2 * nh2 * 4) as usize == buf.len() {
                    if let Some(nb) = frame_vec(buf.len()) {
                        let full = std::mem::replace(&mut buf, nb);
                        if let Ok(mut g) = SNM_PLAY.lock() {
                            if let Some(p) = g.as_mut().filter(|p| p.gen == gen) {
                                p.frames.insert(0, Arc::new(full));
                                ok = true;
                            }
                        }
                    }
                }
            }
            if ok {
                next = 1;
                wrap_pre = true;
                let n = SNM_WRAP_N.fetch_add(1, Relaxed) + 1;
                if n <= 3 || n % 50 == 0 {
                    log_verbose(&format!("snm: {}: early loop ({}): frame 0 already decoded, no wait on restart", video, n));
                }
            } else {
                next = eof_n;
            }
            continue;
        }
        if eof || next > want + snm_ahead {
            std::thread::sleep(std::time::Duration::from_millis(3));
            continue;
        }
        // Check memory guard before decoding each frame (150 ms cached sample).
        if mem_guard("decoder", 150) == 2 {
            snm_mem_stop("decoder");
            break;
        }
        let (mut ts, mut nw, mut nh) = (0i64, w, h);
        let t1 = std::time::Instant::now();
        let r = unsafe { retrorbis_mf_read(m, buf.as_mut_ptr(), buf.len() as i32, &mut ts, &mut nw, &mut nh) };
        match r {
            1 | 3 => {
                if r == 3 {
                    // Handle format change that also delivers a decoded frame without losing it.
                    if nw != w || nh != h || (nw * nh * 4) as usize != buf.len() {
                        log_verbose(&format!("snm: {}: format changed to {}x{} with the frame inside, but the buffer is {}x{}: frame discarded", video, nw, nh, w, h));
                        w = nw;
                        h = nh;
                        let Some(nb) = frame_vec((w.max(1) * h.max(1) * 4) as usize) else {
                            log(&format!("mem: {}: buffer for the new format cannot be allocated", video));
                            snm_fail(gen, "out of memory");
                            break;
                        };
                        buf = nb;
                        (snm_ahead, snm_keep_behind) = crate::snm::buffer_policy(buf.len());
                        set_dims(w, h);
                        continue;
                    }
                    log_verbose(&format!("snm: {}: format confirmed {}x{} (frame delivered together with the change)", video, w, h));
                }
                if after_change {
                    after_change = false;
                    log_verbose(&format!("snm: {}: first frame after the format change read ({} bytes)", video, buf.len()));
                }
                let ms = t1.elapsed().as_secs_f64() * 1000.0;
                n_dec += 1;
                sum_ms += ms;
                max_ms = max_ms.max(ms);
                let idx = crate::snm::frame_of_time(ts, SNM_FPS);
                if idx + snm_keep_behind >= want {
                    // no buf.clone (19.66 MB new at every frame): the buffer read goes into the map and
                    // Take a buffer from the pool or fallibly reserve; on failure suspend HD movie only.
                    match frame_vec(buf.len()) {
                        Some(nb) => {
                            let full = std::mem::replace(&mut buf, nb);
                            if let Ok(mut g) = SNM_PLAY.lock() {
                                if let Some(p) = g.as_mut().filter(|p| p.gen == gen) {
                                    p.frames.insert(idx, Arc::new(full));
                                }
                            }
                        }
                        None => {
                            log(&format!("mem: {}: allocation of {} MB failed (frame {}): movie HD suspended, stays 640x480", video, buf.len() >> 20, idx));
                            snm_mem_stop("allocation failed");
                            break;
                        }
                    }
                }
                next = idx + 1;
            }
            2 => {
                w = nw;
                h = nh;
                let Some(nb) = frame_vec((w.max(1) * h.max(1) * 4) as usize) else {
                    log(&format!("mem: {}: buffer for the new format cannot be allocated", video));
                    snm_fail(gen, "out of memory");
                    break;
                };
                buf = nb;
                (snm_ahead, snm_keep_behind) = crate::snm::buffer_policy(buf.len());
                set_dims(w, h);
                after_change = true;
                log_verbose(&format!("snm: {}: format changed to {}x{} (buffer {} bytes)", video, w, h, buf.len()));
            }
            0 => {
                eof = true;
                eof_n = next;
                if let Ok(mut g) = SNM_PLAY.lock() {
                    if let Some(p) = g.as_mut().filter(|p| p.gen == gen) {
                        p.eof_at = Some(next);
                    }
                }
                if !logged_eof {
                    logged_eof = true;
                    log_verbose(&format!("snm: {}: end of the video, {} frames decoded, {:.1} ms average and {:.1} ms max per frame, {} seeks", video, n_dec, if n_dec > 0 { sum_ms / n_dec as f64 } else { 0.0 }, max_ms, seeks));
                }
            }
            e => {
                log(&format!("snm: {}: decode error {} (hr={:#x}): the remaining frames stay 640x480", video, e, ts as u32));
                snm_fail(gen, "decode error");
                break;
            }
        }
    }
    log_verbose(&format!("snm: {}: closing the Media Foundation decoder ({}; {} seeks)", video, idle_exit.unwrap_or("other video or error"), seeks));
    unsafe {
        retrorbis_mf_close(m);
    }
    drop(buf);
    if big_video {
        SNM_BIG.store(false, Relaxed);
    }
    if let Ok(mut p) = FRAME_POOL.lock() {
        p.clear(); // the pool does not outlive the decoder
    }
    // Free HD frame buffers immediately when the decoder thread exits.
    if let Ok(mut g) = SNM_PLAY.lock() {
        if g.as_ref().map(|p| p.gen == gen).unwrap_or(false) {
            *g = None;
        }
    }
    if let Ok(mut t) = SNM_FILM_TEX.lock() {
        if t.as_ref().map(|(v, _)| v == video).unwrap_or(false) {
            *t = None;
        }
    }
    if !logged_eof && n_dec > 0 {
        log_verbose(&format!("snm: {}: decoding closed, {} frames decoded, {:.1} ms average and {:.1} ms max per frame, {} seeks", video, n_dec, sum_ms / n_dec as f64, max_ms, seeks));
    }
    // coverage line (one per open video), counters reset
    let c = SNM_COV.lock().ok().and_then(|mut m| m.remove(video)).unwrap_or_default();
    let (free, largest, _, _) = mem_numbers();
    log_verbose(&format!(
        "snm: coverage {}: opened {} times, {} uploads recognised, {} HD frames loaded, {} not in the table, {} not ready (640), {} repeated md5 picked after the last shown; scale {}; decoded {} frames, {:.1} ms average, {:.1} ms max; free memory {} MB, largest block {} MB",
        video,
        c.opened,
        c.recognised,
        c.hd,
        c.unknown,
        c.not_ready,
        c.dup_moved,
        scale.map(|s| format!("{}x", s)).unwrap_or_else(|| "-".into()),
        n_dec,
        if n_dec > 0 { sum_ms / n_dec as f64 } else { 0.0 },
        max_ms,
        free,
        largest
    ));
    diag(&format!("decoder of {} closed", video));
}

/// Fetches HD frame `k` of `video` (top-down BGRA, w, h), waiting at most `wait_ms`.
pub(super) fn snm_get(video: &str, k: u32, wait_ms: u64) -> Option<(Arc<Vec<u8>>, u32, u32)> {
    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(wait_ms);
    let mut started = false;
    loop {
        let need_start = {
            let mut g = SNM_PLAY.lock().ok()?;
            match g.as_mut() {
                Some(p) if p.video == video => {
                    if p.failed.is_some() {
                        return None;
                    }
                    p.want = k;
                    p.touched = std::time::Instant::now();
                    if let Some(f) = p.frames.get(&k) {
                        return Some((f.clone(), p.w, p.h));
                    }
                    if p.eof_at.map(|e| k >= e).unwrap_or(false) {
                        return None;
                    }
                    false
                }
                _ => true,
            }
        };
        if need_start {
            if started || !snm_start(video, k) {
                return None;
            }
            started = true;
        }
        if std::time::Instant::now() >= deadline {
            return None;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

/// one line for every new md5 on every texture during sequences outside the table (also compressed frames).
pub(super) fn snm_log_md5(tex: u32, md5: &str, px: &[u16], hit: Option<&crate::snm::Hit>) {
    let changed = SNM_LAST_MD5.lock().map(|mut m| m.insert(tex, md5.to_string()).as_deref() != Some(md5)).unwrap_or(false);
    if !changed {
        return;
    }
    let snm = LAST_SNM.lock().map(|s| s.clone()).unwrap_or_default();
    let k = SNM_MD5_VID.lock().map(|mut g| {
        if g.0 != snm {
            g.0 = snm.clone();
            g.1 = 0;
        }
        g.1 += 1;
        g.1
    }).unwrap_or(1);
    if k == 31 {
        log_verbose(&format!("snm: md5 lines of {} reduced from here to 1 every 100", if snm.is_empty() { "-" } else { &snm }));
    }
    if crate::snm::md5_line_due(k) {
    let n = SNM_MD5_LOGGED.fetch_add(1, Relaxed) + 1;
    if n > SNM_MD5_LOG_MAX {
        if n == SNM_MD5_LOG_MAX + 1 {
            log_verbose(&format!("snm: cap of {} md5 lines reached, no more md5 lines from here", SNM_MD5_LOG_MAX));
        }
        return;
    }
    let crop = crate::snm::crop_rect(px).map(|r| format!(" non-F0F0 crop ({},{}) {}x{} md5={}", r.0, r.1, r.2, r.3, crate::md5_of(&crate::snm::crop_bytes(px, r)))).unwrap_or_default();
    let what = match hit {
        Some(h) => format!("{} #{}{}", h.e.video, h.e.frame, if h.e.full { String::new() } else { format!(" in ({},{})", h.x, h.y) }),
        None => "not in the table".to_string(),
    };
    log_verbose(&format!("snm: md5 tex={} no.{} md5={}{} -> {} (last .snm opened: {})", tex, n, md5, crop, what, if snm.is_empty() { "-" } else { &snm }));
    }
    // Dump only frames belonging to the open movie texture (skip empty 0xF0F0 layers).
    if hit.is_none() && SNM_DUMP.load(Relaxed) {
        let film_tex = SNM_FILM_TEX.lock().ok().and_then(|g| g.as_ref().map(|(_, tx)| *tx));
        if crate::snm::dump_unknown_ok(tex, px, film_tex) {
            let k = SNM_DUMP_N.fetch_add(1, Relaxed);
            if k < SNM_DUMP_MAX {
                if let Some(st) = STATE.get() {
                    let dir = format!("{}\\snm", crate::paths::dumps(&st.dir));
                    let _ = std::fs::create_dir_all(&dir);
                    let bytes: Vec<u8> = px.iter().flat_map(|v| v.to_le_bytes()).collect();
                    let name = format!("{}\\{:03}_tex{}_{}_{}.rgb565", dir, k, tex, if snm.is_empty() { "none" } else { snm.trim_end_matches(".snm") }, md5);
                    match std::fs::write(&name, &bytes) {
                        Ok(()) => log_verbose(&format!("snm: saved frame not in the table {} ({} of {})", name, k + 1, SNM_DUMP_MAX)),
                        Err(e) => log(&format!("snm: saving {} failed ({})", name, e)),
                    }
                }
            }
        } else if px.len() == 640 * 480 {
            let n = SNM_DUMP_SKIP.fetch_add(1, Relaxed) + 1;
            if n <= 8 || n % 50 == 0 {
                let why = if crate::snm::is_empty_f0f0_layer(px) {
                    "empty 0xF0F0 layer"
                } else {
                    "texture not from the open movie"
                };
                log_verbose(&format!("snm: dump skipped tex={} md5={} ({}; {} skipped, the cap stays for the movie frames)", tex, md5, why, n));
            }
        }
    }
}

/// Uploads the HD movie frame to the bound texture (full 1920x1440 or 3x/4x cropped overlay).
pub(super) unsafe fn snm_apply(tex: u32, h: &crate::snm::Hit, orig_img: TexImage2D, gi: GetIntegerv, ps: PixelStorei) -> bool {
    let key = format!("{}#{}@{},{}", h.e.video, h.e.frame, h.x, h.y);
    if SNM_TEX.lock().ok().and_then(|m| m.get(&tex).cloned()).as_deref() == Some(key.as_str()) {
        SNM_REUSE_N.fetch_add(1, Relaxed);
        return true;
    }
    let ge_a = gl_fn("glGetError");
    if ge_a == 0 {
        return false;
    }
    let ge: GetError = std::mem::transmute(ge_a);
    // Under critical memory pressure, leave this movie at 640x480 so the game stays stable.
    if SNM_BIG.load(Relaxed) && mem_guard("frame", 150) == 2 {
        snm_mem_stop("frame");
        return false;
    }
    SNM_HELD.store(false, Relaxed);
    let t0 = std::time::Instant::now();
    // If the texture already displays an HD frame of this movie, hold it while the next frame decodes
    // instead of blocking the render thread or flashing 640x480.
    let prev_hd = SNM_TEX.lock().ok().and_then(|m| m.get(&tex).map(|k| k.starts_with(&format!("{}#", h.e.video)))).unwrap_or(false);
    let hold_ok = prev_hd && SNM_HOLD_RUN.load(Relaxed) < SNM_HOLD_MAX;
    // After a not-ready frame, consecutive misses for the same video use adaptive wait times.
    // maximum crate::snm::SNM_WAIT_AGAIN_MS (before: 45 ms each = 8 frames from ~60 ms, and they were still 640x480)
    let miss_run = SNM_MISS_RUN.lock().ok().map(|g| if g.0 == h.e.video { g.1 } else { 0 }).unwrap_or(0);
    let wait = crate::snm::frame_wait_ms(hold_ok, h.e.frame, miss_run);
    let Some((buf, fw, fh)) = snm_get(&h.e.video, h.e.frame, wait) else {
        if hold_ok {
            SNM_HOLD_RUN.fetch_add(1, Relaxed);
            SNM_HELD.store(true, Relaxed);
            pf_add(13, 1);
            return true;
        }
        snm_cov(&h.e.video, |c| c.not_ready += 1);
        if let Ok(mut g) = SNM_MISS_RUN.lock() {
            if g.0 != h.e.video {
                *g = (h.e.video.clone(), 0);
            }
            g.1 += 1;
        }
        let n = SNM_MISS_N.fetch_add(1, Relaxed) + 1;
        if n <= 20 || n % 100 == 0 {
            log_verbose(&format!("snm: {} #{} not ready within {} ms: this frame stays 640x480 ({} so far)", h.e.video, h.e.frame, wait, n));
        }
        return false;
    };
    SNM_HOLD_RUN.store(0, Relaxed);
    if let Ok(mut g) = SNM_MISS_RUN.lock() {
        g.1 = 0;
    }
    let waited = t0.elapsed().as_millis();
    // Read scale factor dynamically from the decoded video (3x or 4x).
    let Some(s) = crate::snm::scale_of(fw, fh, h.e.w, h.e.h).filter(|_| buf.len() == (fw * fh * 4) as usize) else {
        let n = SNM_MISS_N.fetch_add(1, Relaxed) + 1;
        snm_cov(&h.e.video, |c| c.not_ready += 1);
        if n <= 20 {
            log(&format!("snm: {} is {}x{}, expected {}x{} for an integer scale from {} to {}: stays 640x480", h.e.video, fw, fh, h.e.w, h.e.h, crate::snm::SCALE_MIN, crate::snm::SCALE_MAX));
        }
        return false;
    };
    let composed;
    let (ptr, tw, th) = if h.e.full {
        (buf.as_ptr(), fw, fh)
    } else {
        composed = crate::snm::compose_partial(&buf, fw, fh, h.x, h.y, s);
        (composed.as_ptr(), crate::snm::W as u32 * s, crate::snm::H as u32 * s)
    };
    if let Some(up) = UPGRADED.lock().ok().and_then(|mut u| u.remove(&tex)) {
        restore_up(&up);
    }
    while ge() != 0 {}
    // Reuse existing texture storage via glTexSubImage2D when dimensions and format match
    // (avoids 14-19 MB driver reallocations every frame in a 32-bit process).
    let same = TEXDIM.lock().ok().and_then(|d| d.get(&tex).cloned()) == Some((tw as i32, th as i32, 0x8051));
    let sub_ptr = ORIG_SUB.load(Relaxed);
    let mut sub_ok = false;
    if same && sub_ptr != 0 {
        let sub: TexSubImage2D = std::mem::transmute(sub_ptr);
        with_tight_unpack(gi, ps, || sub(0x0DE1, 0, 0, 0, tw as i32, th as i32, 0x80E1, 0x1401, ptr as *const c_void));
        if ge() == 0 {
            sub_ok = true;
            SNM_SUB_N.fetch_add(1, Relaxed);
        } else {
            while ge() != 0 {}
        }
    }
    if !sub_ok {
        with_tight_unpack(gi, ps, || orig_img(0x0DE1, 0, 0x8051, tw as i32, th as i32, 0, 0x80E1, 0x1401, ptr as *const c_void));
    }
    let err = ge();
    if err != 0 {
        log(&format!("snm: HD load of {} #{} on tex={} failed, GL error {:#x}", h.e.video, h.e.frame, tex, err));
        return false;
    }
    if let Ok(mut m) = SNM_TEX.lock() {
        m.insert(tex, key);
    }
    if let Ok(mut d) = TEXDIM.lock() {
        d.insert(tex, (tw as i32, th as i32, 0x8051));
    }
    if let Ok(mut l) = SNM_LAST.lock() {
        if *l != h.e.video {
            *l = h.e.video.clone();
        }
    }
    if let Ok(mut s) = SNM_SHOWN.lock() {
        *s = Some((h.e.video.clone(), h.e.frame));
    }
    snm_cov(&h.e.video, |c| c.hd += 1);
    let n = SNM_HD_N.fetch_add(1, Relaxed) + 1;
    if n <= 5 || h.e.frame == 0 || n % 100 == 0 {
        log(&format!(
            "snm: tex={} {} #{} in HD {}x{} ({}; waited {} ms; {} HD frames so far, {} repeated uploads without reloading)",
            tex,
            h.e.video,
            h.e.frame,
            tw,
            th,
            if h.e.full { "full frame".to_string() } else { format!("movie {}x{} at ({},{}) on layer 0xF0F0", h.e.w, h.e.h, h.x, h.y) },
            waited,
            n,
            SNM_REUSE_N.load(Relaxed)
        ));
    }
    true
}

pub(super) unsafe fn gl_fn(name: &str) -> usize {
    let m = GetModuleHandleA(b"opengl32.dll\0".as_ptr() as *const c_char);
    if m.is_null() {
        return 0;
    }
    let c = CString::new(name).unwrap();
    GetProcAddress(m, c.as_ptr()) as usize
}

/// An HD background PNG needs ~20 MB contiguous memory; below this threshold shed caches first
/// and fall back to 640x480 if still insufficient instead of aborting the process.
pub(super) const DECODE_NEED_MB: u64 = 28;

pub(super) fn decode_file(path: &str) -> Result<png::Image, String> {
    let (_, largest) = mem_sample(200);
    if largest < DECODE_NEED_MB {
        let (nj, nc) = mem_shed(0, 1);
        let (f2, l2) = mem_sample(0);
        log_verbose(&format!("mem: decoding {} with low memory (largest block {} MB): released {} PNGs and {} backgrounds; now free {} MB, block {} MB", path, largest, nj, nc, f2, l2));
        if l2 < DECODE_NEED_MB {
            return Err(format!("low memory: largest free block {} MB", l2));
        }
    }
    let data = std::fs::read(path).map_err(|e| format!("reading: {}", e))?;
    let img = png::decode(&data)?;
    let th = STATE.get().map(|s| s.cfg.hd_target_height).unwrap_or(0);
    if th > 0 && th < img.height {
        let nw = ((img.width as u64 * th as u64 + img.height as u64 / 2) / img.height as u64) as u32;
        let t0 = std::time::Instant::now();
        let r = img.resized_lanczos(nw, th);
        log_verbose(&format!("hd: PNG downscaled {}x{} -> {}x{} (Lanczos3, {} ms)", img.width, img.height, r.width, r.height, t0.elapsed().as_millis()));
        return Ok(r);
    }
    Ok(img)
}

/// HD background lookup: LRU cache -> in-flight prefetch -> synchronous decode.
pub(super) static HD_DDS_CACHE: Mutex<Vec<(String, Arc<crate::dds::DdsImage>)>> = Mutex::new(Vec::new());
pub(super) static NO_DDS: Mutex<std::collections::BTreeSet<String>> = Mutex::new(std::collections::BTreeSet::new());

/// BC7 .dds HD background lookup (LRU cache, synchronous read, automatic PNG fallback when absent).
pub(super) fn get_hd_dds(stem: &str) -> Option<Arc<crate::dds::DdsImage>> {
    {
        let mut c = HD_DDS_CACHE.lock().ok()?;
        if let Some(pos) = c.iter().position(|(s, _)| s == stem) {
            let e = c.remove(pos);
            let a = e.1.clone();
            c.push(e);
            return Some(a);
        }
    }
    if NO_DDS.lock().ok()?.contains(stem) {
        return None;
    }
    let path = index().and_then(|ix| ix.lookup(&format!("{}.dds", stem)).map(|p| p.to_string()));
    let Some(p) = path else {
        if let Ok(mut n) = NO_DDS.lock() { n.insert(stem.to_string()); }
        return None;
    };
    let t0 = std::time::Instant::now();
    match std::fs::read(&p).map_err(|e| format!("reading {}: {}", p, e)).and_then(|b| crate::dds::decode_bc7(&b)) {
        Ok(img) => {
            log_verbose(&format!("hd: BC7 DDS loaded {} {}x{} ({} mips, {} ms)", stem, img.width, img.height, img.mips.len(), t0.elapsed().as_millis()));
            let a = Arc::new(img);
            if let Ok(mut c) = HD_DDS_CACHE.lock() {
                if c.len() >= HD_CACHE_MAX {
                    c.remove(0);
                }
                c.push((stem.to_string(), a.clone()));
            }
            Some(a)
        }
        Err(e) => {
            log(&format!("hd: BC7 DDS {} failed ({}), falling back to PNG", stem, e));
            if let Ok(mut n) = NO_DDS.lock() { n.insert(stem.to_string()); }
            None
        }
    }
}

pub(super) fn get_hd(stem: &str) -> Option<Arc<png::Image>> {
    {
        // LRU cache (most recently used at the back).
        let mut c = HD_CACHE.lock().ok()?;
        if let Some(pos) = c.iter().position(|(s, _)| s == stem) {
            let e = c.remove(pos);
            let a = e.1.clone();
            c.push(e);
            return Some(a);
        }
    }
    if NO_PNG.lock().ok()?.contains(stem) {
        return None;
    }
    let job = JOBS.lock().ok().and_then(|mut j| j.remove(stem));
    let t0 = std::time::Instant::now();
    let res: Result<png::Image, String> = match job {
        Some((h, _)) => {
            if let Ok(mut w) = DEC_WANTED.lock() {
                *w = stem.to_string();
            }
            let r = h.join().unwrap_or_else(|_| Err("panic in the decode thread".to_string()));
            if let Ok(mut w) = DEC_WANTED.lock() {
                w.clear();
            }
            r
        }
        None => {
            let path = index().and_then(|ix| ix.lookup(&format!("{}.png", stem)).map(|p| p.to_string()));
            match path {
                Some(p) => {
                    log_verbose(&format!("hd: synchronous decode {} -> {}", stem, p));
                    decode_file(&p)
                }
                None => Err("no PNG with this name in the mods".to_string()),
            }
        }
    };
    match res {
        Ok(img) => {
            log_verbose(&format!("hd: decode finished {} {}x{} (waited {} ms)", stem, img.width, img.height, t0.elapsed().as_millis()));
            let a = Arc::new(img);
            if let Ok(mut c) = HD_CACHE.lock() {
                if c.len() >= HD_CACHE_MAX {
                    c.remove(0);
                }
                c.push((stem.to_string(), a.clone()));
            }
            Some(a)
        }
        Err(e) => {
            // A missing PNG is expected when the HD background ships as DDS: do not poison the stem.
            if e.starts_with("no PNG") && index().map(|ix| ix.lookup(&format!("{}.dds", stem)).is_some()).unwrap_or(false) {
                return None;
            }
            if !e.starts_with("low memory") {
                if let Ok(mut n) = NO_PNG.lock() {
                    n.insert(stem.to_string()); // Log missing asset once per stem.
                }
            }
            log(&format!("hd: decode failed {} ({}); not retrying", stem, e));
            None
        }
    }
}

/// Restores original engine texture filters and mipmap bounds when reverting to 640x480.
pub(super) unsafe fn restore_up(up: &Up) {
    let tp = gl_fn("glTexParameteri");
    if tp == 0 {
        return;
    }
    let tp: TexParameteri = std::mem::transmute(tp);
    if up.mips {
        if up.min >= 0 {
            tp(0x0DE1, 0x2801, up.min);
        }
        if up.mag >= 0 {
            tp(0x0DE1, 0x2800, up.mag);
        }
    }
    tp(0x0DE1, 0x813C, 0);    // GL_TEXTURE_BASE_LEVEL
    tp(0x0DE1, 0x813D, 1000); // GL_TEXTURE_MAX_LEVEL
    if up.gen_flag {
        tp(0x0DE1, 0x8191, 0);
    }
}

/// Runs `f` with tight pixel unpack state (alignment 1, no row/pixel skip) and restores it.
pub(super) unsafe fn with_tight_unpack<R>(gi: GetIntegerv, ps: PixelStorei, f: impl FnOnce() -> R) -> R {
    let (mut rl, mut sp, mut sr, mut al) = (0i32, 0i32, 0i32, 4i32);
    gi(0x0CF2, &mut rl);
    gi(0x0CF4, &mut sp);
    gi(0x0CF3, &mut sr);
    gi(0x0CF5, &mut al);
    ps(0x0CF2, 0);
    ps(0x0CF4, 0);
    ps(0x0CF3, 0);
    ps(0x0CF5, 1);
    let r = f();
    ps(0x0CF2, rl);
    ps(0x0CF4, sp);
    ps(0x0CF3, sr);
    ps(0x0CF5, al);
    r
}

pub(super) fn log_bg(msg: &str, max: u32) {
    if !LOG_VERBOSE.load(Relaxed) {
        return;
    }
    if BG_LOGGED.fetch_add(1, Relaxed) < max {
        log(msg);
    }
}

#[inline]
pub(super) fn hd_on() -> bool {
    T_HD_IMAGES.load(Relaxed) && !AB_ORIG.load(Relaxed)
}

/// Summarizes streaks of unknown 640x480 frames (movies, fades, fullscreen animations).
pub(super) fn unk_track(clean: bool, tex: u32, md5: &str) -> u32 {
    let Ok(mut u) = UNK.lock() else { return 0 };
    if clean {
        if let Some((t0, n, tx, m)) = u.take() {
            if n >= 3 {
                let snm = LAST_SNM.lock().map(|s| s.clone()).unwrap_or_default();
                log_verbose(&format!("hd: end of a sequence of {} unknown frames on tex={} in {} ms (first md5 {}; last .snm movie opened: {}): no HD PNG for these frames, they stay 640x480", n, tx, t0.elapsed().as_millis(), m, if snm.is_empty() { "-" } else { &snm }));
            }
        }
        return 0;
    }
    match u.as_mut() {
        Some(e) => {
            e.1 += 1;
            e.1
        }
        None => {
            *u = Some((std::time::Instant::now(), 1, tex, md5.to_string()));
            1
        }
    }
}

pub(super) unsafe fn user32_fn(name: &[u8]) -> usize {
    let m = LoadLibraryA(b"user32.dll\0".as_ptr() as *const c_char);
    if m.is_null() {
        0
    } else {
        GetProcAddress(m, name.as_ptr() as *const c_char) as usize
    }
}

/// Displays the cached original 640x480 pixels on the bound texture.
pub(super) unsafe fn ab_show_orig(tex: u32, up: &Up) -> bool {
    let Some(orig) = up.orig.clone() else { return false };
    let (gi_a, ps_a, ge_a) = (gl_fn("glGetIntegerv"), gl_fn("glPixelStorei"), gl_fn("glGetError"));
    if gi_a == 0 || ps_a == 0 || ge_a == 0 {
        return false;
    }
    let (gi, ps, ge): (GetIntegerv, PixelStorei, GetError) = (std::mem::transmute(gi_a), std::mem::transmute(ps_a), std::mem::transmute(ge_a));
    let orig_img: TexImage2D = match ORIG_TEX.load(Relaxed) {
        0 => std::mem::transmute(gl_fn("glTexImage2D")),
        a => std::mem::transmute(a),
    };
    while ge() != 0 {}
    with_tight_unpack(gi, ps, || orig_img(0x0DE1, 0, 0x1907, 640, 480, 0, 0x1907, 0x8363, orig.as_ptr() as *const c_void));
    restore_up(up);
    if let Ok(mut d) = TEXDIM.lock() {
        d.insert(tex, (640, 480, 0x1907));
    }
    ge() == 0
}

/// Uploads a BC7 DDS image with full mip chain onto the currently bound GL_TEXTURE_2D,
/// safely saving/resetting GL_PIXEL_UNPACK_BUFFER and GL_UNPACK_* pixel-store state.
pub(super) unsafe fn upload_bc7_dds(tex: u32, dds: &crate::dds::DdsImage) -> Result<bool, u32> {
    let cti_a = real_gl("glCompressedTexImage2D");
    let ge_a = gl_fn("glGetError");
    let gi_a = gl_fn("glGetIntegerv");
    let ps_a = gl_fn("glPixelStorei");
    if cti_a == 0 || ge_a == 0 || gi_a == 0 || ps_a == 0 {
        return Err(0xFFFFFFFF);
    }
    let cti: CompressedTexImage2D = std::mem::transmute(cti_a);
    let ge: GetError = std::mem::transmute(ge_a);
    let gi: GetIntegerv = std::mem::transmute(gi_a);
    let ps: PixelStorei = std::mem::transmute(ps_a);
    type BindBuffer = unsafe extern "system" fn(u32, u32);
    let tpa = gl_fn("glTexParameteri");
    let bb_a = real_gl("glBindBuffer");
    let mut prev_pbo = 0i32;
    if bb_a != 0 {
        let bb: BindBuffer = std::mem::transmute(bb_a);
        gi(0x88EF, &mut prev_pbo); // GL_PIXEL_UNPACK_BUFFER_BINDING
        if prev_pbo != 0 {
            bb(0x88EC, 0);
        }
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
    if err != 0 {
        return Err(err);
    }
    let has_mips = dds.mips.len() > 1;
    if tpa != 0 {
        let tp: TexParameteri = std::mem::transmute(tpa);
        if has_mips {
            tp(0x0DE1, 0x2801, 0x2703); // GL_LINEAR_MIPMAP_LINEAR
            tp(0x0DE1, 0x2800, 0x2601); // GL_LINEAR
        } else {
            tp(0x0DE1, 0x2801, 0x2601); // GL_LINEAR
            tp(0x0DE1, 0x2800, 0x2601); // GL_LINEAR
        }
    }
    if let Ok(mut d) = TEXDIM.lock() {
        d.insert(tex, (dds.width as i32, dds.height as i32, dds.gl_internal_format as i32));
    }
    Ok(has_mips)
}

/// Result of restoring an HD background during A/B toggle.
pub(super) enum AbHdRestored {
    /// Restored from RGBA8 PNG image (cached in Up.hd).
    Rgba(Arc<png::Image>),
    /// Restored directly from BC7 DDS (Up.hd stays None).
    Bc7(bool),
}

/// Restores the cached HD background on the bound texture (BC7 DDS when available, else RGBA8 PNG).
pub(super) unsafe fn ab_show_hd(tex: u32, up: &Up) -> Option<AbHdRestored> {
    if up.hd.is_none() && !up.stem.is_empty() && !up.flip {
        if let Some(dds) = get_hd_dds(&up.stem) {
            match upload_bc7_dds(tex, &dds) {
                Ok(has_mips) => return Some(AbHdRestored::Bc7(has_mips)),
                Err(err) => {
                    log(&format!("hd: A/B: BC7 DDS restore failed on {} tex={} (GL error {:#x}), trying PNG fallback", up.stem, tex, err));
                }
            }
        }
    }
    let hd = match (&up.hd, up.stem.is_empty()) {
        (Some(h), _) => h.clone(),
        (None, false) => {
            let img = get_hd(&up.stem)?;
            if up.flip {
                Arc::new(img.flipped())
            } else {
                img
            }
        }
        _ => return None,
    };
    let (gi_a, ps_a, ge_a, tp_a) = (gl_fn("glGetIntegerv"), gl_fn("glPixelStorei"), gl_fn("glGetError"), gl_fn("glTexParameteri"));
    if gi_a == 0 || ps_a == 0 || ge_a == 0 || tp_a == 0 {
        return None;
    }
    let (gi, ps, ge, tp): (GetIntegerv, PixelStorei, GetError, TexParameteri) = (std::mem::transmute(gi_a), std::mem::transmute(ps_a), std::mem::transmute(ge_a), std::mem::transmute(tp_a));
    let orig_img: TexImage2D = match ORIG_TEX.load(Relaxed) {
        0 => std::mem::transmute(gl_fn("glTexImage2D")),
        a => std::mem::transmute(a),
    };
    while ge() != 0 {}
    if up.mips && up.gen_flag {
        tp(0x0DE1, 0x8191, 1);
    }
    with_tight_unpack(gi, ps, || orig_img(0x0DE1, 0, 0x8058, hd.width as i32, hd.height as i32, 0, 0x1908, 0x1401, hd.rgba.as_ptr() as *const c_void));
    if ge() != 0 {
        return None;
    }
    if up.mips {
        if !regen_mips(up) {
            return None;
        }
        tp(0x0DE1, 0x2801, 0x2703);
        tp(0x0DE1, 0x2800, 0x2601);
    }
    if let Ok(mut d) = TEXDIM.lock() {
        d.insert(tex, (hd.width as i32, hd.height as i32, 0x8058));
    }
    if ge() != 0 {
        return None;
    }
    Some(AbHdRestored::Rgba(hd))
}

/// A/B toggle: swaps all HD background textures between original and HD in one frame.
pub(super) unsafe fn ab_set(orig: bool) {
    if AB_ORIG.swap(orig, Relaxed) == orig {
        return;
    }
    let entries: Vec<(u32, Up)> = UPGRADED.lock().map(|u| u.iter().map(|(k, v)| (*k, v.clone())).collect()).unwrap_or_default();
    let (gi_a, bt_a) = (gl_fn("glGetIntegerv"), gl_fn("glBindTexture"));
    if entries.is_empty() || gi_a == 0 || bt_a == 0 {
        log(&format!("hd: A/B: {} (no texture with an HD background on screen: applies from the next background)", if orig { "original" } else { "HD" }));
        return;
    }
    let gi: GetIntegerv = std::mem::transmute(gi_a);
    let bt: unsafe extern "system" fn(u32, u32) = std::mem::transmute(bt_a);
    let mut prev = 0i32;
    gi(0x8069, &mut prev);
    let t0 = std::time::Instant::now();
    let mut n_ok = 0;
    for (tex, up) in entries {
        bt(0x0DE1, tex);
        if orig {
            if ab_show_orig(tex, &up) {
                n_ok += 1;
                if let Ok(mut u) = UPGRADED.lock() {
                    if let Some(e) = u.get_mut(&tex) {
                        e.shown_orig = true;
                    }
                }
            } else {
                log(&format!("hd: A/B: error showing the original on tex={}", tex));
            }
        } else {
            match ab_show_hd(tex, &up) {
                Some(restored) => {
                    n_ok += 1;
                    let mut want = Vec::new();
                    if let Ok(mut u) = UPGRADED.lock() {
                        if let Some(e) = u.get_mut(&tex) {
                            e.shown_orig = false;
                            match restored {
                                AbHdRestored::Rgba(hd) => { e.hd = Some(hd); }
                                AbHdRestored::Bc7(has_mips) => {
                                    e.hd = None;
                                    if has_mips { e.mips = true; }
                                }
                            }
                            e.drawn.clear();
                            want = e.want.clone();
                        }
                    }
                    if !want.is_empty() && ANIM_ON.load(Relaxed) {
                        anim_apply(tex, want);
                    }
                }
                None => {
                    log(&format!("hd: A/B: HD not available for tex={} ({}): stays 640x480 until the next background", tex, up.stem));
                    if let Ok(mut u) = UPGRADED.lock() {
                        u.remove(&tex);
                    }
                }
            }
        }
    }
    bt(0x0DE1, prev as u32);
    log(&format!("hd: A/B: now showing {} ({} textures in {} ms)", if orig { "ORIGINAL 640x480" } else { "HD" }, n_ok, t0.elapsed().as_millis()));
}

/// A/B key (polled every frame, only with the game window in the foreground).
pub(super) unsafe fn ab_poll() {
    if !AB_ON.load(Relaxed) {
        return;
    }
    if AB_FNS[0].load(Relaxed) == 0 {
        AB_FNS[0].store(user32_fn(b"GetAsyncKeyState\0"), Relaxed);
        AB_FNS[1].store(user32_fn(b"GetForegroundWindow\0"), Relaxed);
        AB_FNS[2].store(user32_fn(b"GetWindowThreadProcessId\0"), Relaxed);
        if AB_FNS.iter().any(|f| f.load(Relaxed) == 0) {
            AB_ON.store(false, Relaxed);
            log("hd: A/B: keyboard functions not found, A/B key disabled (the panel checkbox remains)");
            return;
        }
    }
    let vk = AB_KEY.load(Relaxed) as i32;
    if vk == 0 || OVL_TEXT_INPUT.load(Relaxed) {
        return;
    }
    let gaks: unsafe extern "system" fn(i32) -> i16 = std::mem::transmute(AB_FNS[0].load(Relaxed));
    let down = gaks(vk) as u16 & 0x8000 != 0;
    let edge = down && !AB_PREV.swap(down, Relaxed);
    if !down {
        AB_PREV.store(false, Relaxed);
    }
    if !edge {
        return;
    }
    let gfw: unsafe extern "system" fn() -> Handle = std::mem::transmute(AB_FNS[1].load(Relaxed));
    let gwtp: unsafe extern "system" fn(Handle, *mut u32) -> u32 = std::mem::transmute(AB_FNS[2].load(Relaxed));
    let mut pid = 0u32;
    gwtp(gfw(), &mut pid);
    if pid == GetCurrentProcessId() {
        let r = catch_unwind(AssertUnwindSafe(|| ab_set(crate::overlay::ab_next(AB_ORIG.load(Relaxed), true, false))));
        if r.is_err() {
            log("hd: A/B: PANIC, A/B key disabled");
            AB_ON.store(false, Relaxed);
        }
    }
}

/// Uploads an RGBA8 rectangle into the bound HD texture via real glTexSubImage2D.
/// Regenerates the mipmaps after a partial load (if the texture uses them and there is no GL_GENERATE_MIPMAP).
pub(super) unsafe fn regen_mips(up: &Up) -> bool {
    if !up.mips || up.gen_flag {
        return true;
    }
    let mut g = ORIG_GENMIP.load(Relaxed);
    if g == 0 {
        g = real_gl("glGenerateMipmap");
        ORIG_GENMIP.store(g, Relaxed);
    }
    if g == 0 {
        return false;
    }
    let ge_a = gl_fn("glGetError");
    let f: GenerateMipmap = std::mem::transmute(g);
    f(0x0DE1);
    pf_add(10, 1);
    if ge_a == 0 {
        return true;
    }
    let ge: GetError = std::mem::transmute(ge_a);
    ge() == 0
}

/// The texture already has the same HD background: no 20 MB re-allocation.
/// Returns Some(true) if reused in place, or None to perform a full reallocation.
pub(super) unsafe fn same_hd_reuse(tex: u32, stem: &str, flip: bool, img: &Arc<png::Image>) -> Option<bool> {
    let p = UPGRADED.lock().ok().and_then(|u| u.get(&tex).cloned())?;
    let hd = p.hd.clone()?;
    if p.stem != stem || p.flip != flip || hd.width != img.width || hd.height != img.height {
        return None;
    }
    let n = REUSE_SKIPS.fetch_add(1, Relaxed) + 1;
    if n <= 3 || n % 200 == 0 {
        log_verbose(&format!("hd: {} tex={} already has the same HD background: no reallocation (skipped {})", stem, tex, n));
    }
    Some(true)
}


// ---------------------------------------------------------------- (starts 0): diagnostics of the movies MoviesHD (.ogv)
// Movie observation diagnostics: logs .ogv opens (fopen/fopen_s), 1920x1080 RGBA uploads,
// textured_quad_p draws on FBO 0, subtitle text draws, and periodic IsMoviePlaying() polls.
// Observation only: never alters draws or shaders.
pub(super) static FILM_T: Mutex<crate::moviediag::Tracker> = Mutex::new(crate::moviediag::Tracker { cur: None, movies: 0, lines_total: 0, ogv_n: 0, last_ogv: String::new(), last_ogv_frame: 0 });
pub(super) static FILM_ACTIVE: AtomicBool = AtomicBool::new(false);
pub(super) static FILM_FINAL_Q: AtomicBool = AtomicBool::new(false);
pub(super) static ORIG_FOPEN: AtomicUsize = AtomicUsize::new(0);
pub(super) static ORIG_FOPEN_S: AtomicUsize = AtomicUsize::new(0);
pub(super) static FILM_LUA: OnceLock<Option<TpLua>> = OnceLock::new();
pub(super) static FILM_LUA_DEAD: AtomicBool = AtomicBool::new(false);
pub(super) static FILM_LUA_LAST: AtomicU64 = AtomicU64::new(0);
pub(super) static FILM_LUA_N: AtomicU32 = AtomicU32::new(0);
pub(super) static FILM_LUA_PREV: AtomicU32 = AtomicU32::new(0);
pub(super) static FILM_LABELS: Mutex<BTreeMap<u32, String>> = Mutex::new(BTreeMap::new());

// ---------------------------------------------------------------- effects on the movies in the list (src/moviefx.rs)
// Intro (movie_fx_only = "intro.ogv"): recognised from the fopen of the name + first movie texture allocated right after; until the texture is deleted,
// other .ogv opened or not used for moviefx::END_GAP frames. Effects: the fx_frame pass also runs in the movie frame (global Look,
// Movie post-FX: global Look (no zone grading), optional Degauss at start, and 16:9 curve on textured_quad_p
// (uniforms retrorbis_mva/b/c enabled ONLY on the movie quad draw, reset on the next draw).
pub(super) static MFX_ON: AtomicBool = AtomicBool::new(false);
pub(super) static MFX_WIDE: AtomicBool = AtomicBool::new(false);
/// True if textured_quad_p was patched at startup (requires movie_fx = true and wide = true).
pub(super) static MFX_PATCH_ON: AtomicBool = AtomicBool::new(false);
pub(super) static MFX_PATCHED: AtomicBool = AtomicBool::new(false);
pub(super) static MFX_ONLY: Mutex<String> = Mutex::new(String::new());
/// excluded movies (movie_fx_exclude); MFX_ONLY now = movie_fx_movies ("all" or list)
pub(super) static MFX_EXCL: Mutex<String> = Mutex::new(String::new());
pub(super) static MFX_T: Mutex<crate::moviefx::IntroTrack> = Mutex::new(crate::moviefx::IntroTrack { pending: None, name: String::new(), tex: 0, start: 0, last: 0 });
pub(super) static MFX_ACTIVE: AtomicBool = AtomicBool::new(false);
pub(super) static MFX_TEX: AtomicU32 = AtomicU32::new(0);
/// program with the curve uniform now on (0 = none)
pub(super) static MFX_UNI_PROG: AtomicU32 = AtomicU32::new(0);
pub(super) static MFX_LOC: Mutex<BTreeMap<u32, (i32, i32, i32, i32)>> = Mutex::new(BTreeMap::new());
/// Last frame the 16:9 movie curve was applied to the Intro quad (u32::MAX = never).
pub(super) static MFX_CURVE_FRAME: AtomicU32 = AtomicU32::new(u32::MAX);
pub(super) static MFX_CURVE_PREV: AtomicU32 = AtomicU32::new(u32::MAX);
pub(super) static MFX_FX_PREV: AtomicBool = AtomicBool::new(false);
pub(super) static MFX_LOGN: AtomicU32 = AtomicU32::new(0);
/// debanding / CAS sharpening on the movie quad (toml movie_deband, movie_cas, movie_cas_strength; F10 boxes + slider)
pub(super) static MFX_DEBAND: AtomicBool = AtomicBool::new(true);
pub(super) static MFX_CAS: AtomicBool = AtomicBool::new(true);
pub(super) static MFX_CAS_STR: AtomicU32 = AtomicU32::new(0);
/// Deband strength (movie_deband_strength, f32 bits), initialized at startup.
pub(super) static MFX_DB_STR: AtomicU32 = AtomicU32::new(0);

pub(super) fn mfx_post() -> crate::moviefx::PostCfg {
    crate::moviefx::PostCfg { deband: MFX_DEBAND.load(Relaxed), cas: MFX_CAS.load(Relaxed), cas_strength: f32::from_bits(MFX_CAS_STR.load(Relaxed)), deband_strength: f32::from_bits(MFX_DB_STR.load(Relaxed)) }
}

pub(super) fn mfx_cfg() -> crate::moviefx::MovieCfg {
    crate::moviefx::MovieCfg { on: MFX_ON.load(Relaxed), wide: MFX_WIDE.load(Relaxed) }
}

/// lines "film fx:" (to the maximum 400 in the sessione, many movies)
pub(super) fn mfx_log(msg: &str) {
    if MFX_LOGN.fetch_add(1, Relaxed) < 400 {
        log(msg);
    }
}

pub(super) fn mfx_event(ev: crate::moviefx::Ev) {
    match ev {
        crate::moviefx::Ev::None => {}
        crate::moviefx::Ev::Started(t) => {
            MFX_TEX.store(t, Relaxed);
            MFX_ACTIVE.store(true, Relaxed);
            MFX_CURVE_PREV.store(u32::MAX, Relaxed);
            let c = mfx_cfg();
            let name = MFX_T.lock().map(|t| t.name.clone()).unwrap_or_default();
            let fxq = FX.try_lock().ok().and_then(|g| *g);
            let fx_crt = fxq.map(|q| q.active() && q.crt != 0).unwrap_or(false);
            mfx_log(&format!(
                "film fx: {} recognised (tex {}, f{}) -> effects {} (movie_fx), 16:9 curve {} (movie_fx_wide{}), effects pass {}, effects CRT {}",
                name, t, FRAME.load(Relaxed), if c.on { "ON" } else { "off: movie unchanged" }, if c.on && c.wide { "requested" } else { "no" },
                if MFX_PATCHED.load(Relaxed) { ", shader patched" } else { ", shader NOT patched: curve not available" },
                fxq.map(|q| if q.active() { "on" } else { "off (master/Look)" }).unwrap_or("n/d"), if fx_crt { "on" } else { "off" }
            ));
            let pc = mfx_post();
            mfx_log(&format!(
                "film fx: {} debanding {} (movie_deband), CAS sharpening {} (movie_cas, strength {:.2}); passes on the quad: {}",
                name, if pc.deband { "ON" } else { "off" }, if pc.cas { "ON" } else { "off" }, pc.cas_strength,
                if !c.on { "no (movie_fx off)" } else if !crate::moviefx::post_wanted(c, pc) { "no (boxes off)" } else if MFX_PATCHED.load(Relaxed) { "si" } else { "NO: shader not patched (restart)" }
            ));
            if crate::moviefx::degauss_at_start(c, true, fx_crt, crate::moviefx::degauss_movie(&name)) {
                DEGAUSS_AT.store(FRAME.load(Relaxed), Relaxed);
                mfx_log("film fx: Degauss at the start of the movie");
            } else if c.on && !crate::moviefx::degauss_movie(&name) {
                mfx_log(&format!("film fx: {} starts clean (Degauss at the start only for {})", name, crate::moviefx::DEGAUSS_MOVIE));
            }
        }
        crate::moviefx::Ev::Ended(t, why) => {
            MFX_ACTIVE.store(false, Relaxed);
            MFX_TEX.store(0, Relaxed);
            mfx_log(&format!("film fx: end of the listed movie (tex {}, {}, f{}): effects and curve back as before", t, why, FRAME.load(Relaxed)));
        }
    }
}

pub(super) fn mfx_open(base: &str, f: u32) {
    let only = MFX_ONLY.lock().map(|s| s.clone()).unwrap_or_default();
    let excl = MFX_EXCL.lock().map(|s| s.clone()).unwrap_or_default();
    let ev = match MFX_T.lock() {
        Ok(mut t) => {
            let ev = t.on_open(base, &only, &excl, f);
            if t.pending.is_some() {
                mfx_log(&format!("film fx: fopen of {} (selected: movie_fx_movies/movie_fx_exclude) at f{}: waiting for the movie texture", base, f));
            } else if crate::moviefx::name_listed(&excl, base) {
                mfx_log(&format!("film fx: fopen of {} (in movie_fx_exclude, not 4:3 pillarbox) at f{}: stays as before", base, f));
            }
            ev
        }
        Err(_) => return,
    };
    mfx_event(ev);
}

pub(super) fn mfx_upload(is_image: bool, tex: u32) {
    let f = FRAME.load(Relaxed);
    let ev = match MFX_T.lock() {
        Ok(mut t) => {
            if is_image {
                t.on_alloc(tex, f)
            } else {
                t.on_use(tex, f);
                crate::moviefx::Ev::None
            }
        }
        Err(_) => return,
    };
    mfx_event(ev);
}

pub(super) fn mfx_deleted(tex: u32) {
    if !MFX_ACTIVE.load(Relaxed) || tex != MFX_TEX.load(Relaxed) {
        return;
    }
    let ev = MFX_T.lock().map(|mut t| t.on_delete(tex)).unwrap_or(crate::moviefx::Ev::None);
    mfx_event(ev);
}

pub(super) fn mfx_tick() {
    let ev = match MFX_T.try_lock() {
        Ok(mut t) => {
            if t.tex == 0 && t.pending.is_none() {
                return;
            }
            t.tick(FRAME.load(Relaxed))
        }
        Err(_) => return,
    };
    mfx_event(ev);
}

pub(super) fn mfx_use(tex: u32, f: u32) {
    if MFX_ACTIVE.load(Relaxed) && tex == MFX_TEX.load(Relaxed) {
        if let Ok(mut t) = MFX_T.try_lock() {
            t.on_use(tex, f);
        }
    }
}

pub(super) fn mfx_locs(prog: u32) -> (i32, i32, i32, i32) {
    if let Ok(m) = MFX_LOC.try_lock() {
        if let Some(l) = m.get(&prog) {
            return *l;
        }
    }
    let p = wd_gl("glGetUniformLocation");
    if p == 0 {
        return (-1, -1, -1, -1);
    }
    let f: unsafe extern "system" fn(u32, *const c_char) -> i32 = unsafe { std::mem::transmute(p) };
    let l = unsafe {
        (
            f(prog, b"retrorbis_mva\0".as_ptr() as *const c_char),
            f(prog, b"retrorbis_mvb\0".as_ptr() as *const c_char),
            f(prog, b"retrorbis_mvc\0".as_ptr() as *const c_char),
            f(prog, b"retrorbis_mvd\0".as_ptr() as *const c_char),
        )
    };
    if let Ok(mut m) = MFX_LOC.try_lock() {
        m.insert(prog, l);
    }
    l
}

pub(super) unsafe fn mfx_set(loc: (i32, i32, i32, i32), u: ([f32; 4], [f32; 4], [f32; 4]), d: [f32; 4]) {
    let p = wd_gl("glUniform4f");
    if p == 0 || loc.0 < 0 || loc.1 < 0 || loc.2 < 0 || loc.3 < 0 {
        return;
    }
    let f: unsafe extern "system" fn(i32, f32, f32, f32, f32) = std::mem::transmute(p);
    f(loc.0, u.0[0], u.0[1], u.0[2], u.0[3]);
    f(loc.1, u.1[0], u.1[1], u.1[2], u.1[3]);
    f(loc.2, u.2[0], u.2[1], u.2[2], u.2[3]);
    f(loc.3, d[0], d[1], d[2], d[3]);
}

pub(super) unsafe fn mfx_off(prog: u32) {
    let p = wd_gl("glUniform4f");
    let loc = mfx_locs(prog);
    if p != 0 && loc.0 >= 0 {
        let f: unsafe extern "system" fn(i32, f32, f32, f32, f32) = std::mem::transmute(p);
        f(loc.0, 0.0, 0.0, 0.0, 0.0);
        if loc.3 >= 0 {
            f(loc.3, 0.0, 0.0, 0.0, 0.0); // post passes off too
        }
    }
}

/// Called at the start of wide_pre (after film_draw): enables movie curve on the movie quad and clears it next draw.
/// Without an Intro in progress and without a uniform on: two atomic reads are enough.
pub(super) unsafe fn mfx_pre() {
    let up = MFX_UNI_PROG.load(Relaxed);
    if up == 0 && !MFX_ACTIVE.load(Relaxed) {
        return;
    }
    let prog = CUR_PROG.load(Relaxed);
    let quad = MFX_ACTIVE.load(Relaxed) && prog != 0 && CUR_FBO.load(Relaxed) == 0 && BOUND[0].load(Relaxed) == MFX_TEX.load(Relaxed) && wide_prog_kind(prog) == 2;
    if !quad {
        if up != 0 && up == prog {
            mfx_off(prog);
            MFX_UNI_PROG.store(0, Relaxed);
        }
        return;
    }
    let vp = wd_ints(0x0BA2, 4);
    let loc = mfx_locs(prog);
    let patched = loc.0 >= 0 && loc.1 >= 0 && loc.2 >= 0 && loc.3 >= 0;
    let q2 = WIDE_ON.load(Relaxed) && WIDE_Q2.load(Relaxed);
    let asp = crate::wide::aspect_ok(vp[2], vp[3]);
    let on = crate::moviefx::curve_on(mfx_cfg(), true, q2, asp, patched);
    // debanding / CAS on this quad (independent of the curve; needs the patched shader and movie_fx on)
    let pc = mfx_post();
    let post = crate::moviefx::post_uniform(mfx_cfg(), pc, FRAME.load(Relaxed));
    let post_on = patched && (post[0] > 0.5 || post[1] > 0.0);
    let any = on || post_on;
    let code = (on as u32) | ((q2 as u32) << 1) | ((asp as u32) << 2) | ((patched as u32) << 3) | ((MFX_WIDE.load(Relaxed) as u32) << 4) | ((MFX_ON.load(Relaxed) as u32) << 5) | ((post[0] > 0.5) as u32) << 6 | ((post[1] > 0.0) as u32) << 7;
    if MFX_CURVE_PREV.swap(code, Relaxed) != code {
        mfx_log(&format!(
            "film fx: 16:9 curve on the quad {} (program {}, viewport {}x{}: 16:9 {}, Q2 {}, shader patched {}, movie_fx {}, movie_fx_wide {}, balance {:.2}, sampling columns {:.1}..{:.1})",
            if on { "ON" } else { "off" }, prog, vp[2], vp[3], asp, q2, patched, MFX_ON.load(Relaxed), MFX_WIDE.load(Relaxed),
            wide_params().map(|p| p.balance).unwrap_or(crate::wide::BALANCE_DEFAULT), crate::moviefx::SAMPLE_LO, crate::moviefx::SAMPLE_HI
        ));
        mfx_log(&format!("film fx: debanding {} / CAS sharpening {} (strength {:.2}) on the quad (program {}, shader patched {})", if post[0] > 0.5 { "ON" } else { "off" }, if post[1] > 0.0 { "ON" } else { "off" }, post[1], prog, patched));
    }
    if up != 0 && up != prog {
        // another program had the curve on: off first (uniforms are per program)
        let cur = prog;
        let p_use = wd_gl("glUseProgram");
        if p_use != 0 {
            let fu: unsafe extern "system" fn(u32) = std::mem::transmute(p_use);
            fu(up);
            mfx_off(up);
            fu(cur);
        }
        MFX_UNI_PROG.store(0, Relaxed);
    }
    if any {
        let bal = wide_params().map(|p| p.balance).unwrap_or(crate::wide::BALANCE_DEFAULT);
        let q = crate::wide::Q2::new(vp[2] as f32, vp[3] as f32);
        mfx_set(loc, crate::moviefx::uniforms(&q, bal, on), if post_on { post } else { [0.0; 4] });
        MFX_UNI_PROG.store(prog, Relaxed);
        if on {
            MFX_CURVE_FRAME.store(FRAME.load(Relaxed), Relaxed);
        }
    } else if MFX_UNI_PROG.load(Relaxed) == prog {
        mfx_off(prog);
        MFX_UNI_PROG.store(0, Relaxed);
    }
}

/// state for F10: 0 nothing, 1 movie in the list in progress, 2 16:9 curve not available in this session (restart)
pub(super) fn mfx_state() -> i32 {
    if (MFX_WIDE.load(Relaxed) || MFX_DEBAND.load(Relaxed) || MFX_CAS.load(Relaxed)) && MFX_ON.load(Relaxed) && !MFX_PATCHED.load(Relaxed) && !MFX_PATCH_ON.load(Relaxed) {
        return 2;
    }
    if MFX_ACTIVE.load(Relaxed) { 1 } else { 0 }
}

/// F10 checkboxes
pub(super) fn mfx_post_from_ovl(deband: bool, cas: bool, strength: f32, db_strength: f32) {
    if deband != MFX_DEBAND.load(Relaxed) {
        MFX_DEBAND.store(deband, Relaxed);
        log(&format!("film fx: movie debanding (movie_deband) {} from F10", if deband { "ON" } else { "OFF" }));
    }
    if cas != MFX_CAS.load(Relaxed) {
        MFX_CAS.store(cas, Relaxed);
        log(&format!("film fx: movie CAS sharpening (movie_cas) {} from F10", if cas { "ON" } else { "OFF" }));
    }
    let s = if strength.is_finite() { strength.clamp(0.0, crate::moviefx::CAS_STRENGTH_MAX) } else { crate::moviefx::CAS_STRENGTH_DEFAULT };
    if (s - f32::from_bits(MFX_CAS_STR.load(Relaxed))).abs() > 0.004 {
        MFX_CAS_STR.store(s.to_bits(), Relaxed);
    }
    // deband strength from the F10 slider
    let d = if db_strength.is_finite() { db_strength.clamp(crate::moviefx::DB_STRENGTH_MIN, crate::moviefx::DB_STRENGTH_MAX) } else { crate::moviefx::DB_STRENGTH_DEFAULT };
    if (d - f32::from_bits(MFX_DB_STR.load(Relaxed))).abs() > 0.004 {
        MFX_DB_STR.store(d.to_bits(), Relaxed);
    }
}

// ---------------------------------------------------------------- CAS sharpening on the game scene
// The uniform retrorbis_gcas of the patched present quad (src/wide.rs + src/moviefx.rs) carries the strength on the game's present draw only
// (textured_gamma_quad_p on the backbuffer, recognised quad): the gamiss text/UI sprites, subtitles and imgui as after it, and our
// Look / grain / aberration / CRT pass runs at the swap. Box off: retrorbis_gcas = 0, the shader returns the game's sample (path).
pub(super) static GCAS_ON: AtomicBool = AtomicBool::new(true);
pub(super) static GCAS_STR: AtomicU32 = AtomicU32::new(0);
/// game_cas at startup: the present shader gets the CAS variant only then (otherwise it stays the one)
pub(super) static GCAS_PATCH_ON: AtomicBool = AtomicBool::new(false);
pub(super) static GCAS_PATCHED: AtomicBool = AtomicBool::new(false);
pub(super) static GCAS_FAILED: AtomicBool = AtomicBool::new(false);
pub(super) static GCAS_SH: AtomicU32 = AtomicU32::new(0);
pub(super) static GCAS_LOC: Mutex<BTreeMap<u32, i32>> = Mutex::new(BTreeMap::new());
pub(super) static GCAS_PREV: AtomicU32 = AtomicU32::new(u32::MAX);
pub(super) static GCAS_LOGN: AtomicU32 = AtomicU32::new(0);

pub(super) fn gcas_loc(prog: u32) -> i32 {
    if let Ok(m) = GCAS_LOC.try_lock() {
        if let Some(l) = m.get(&prog) {
            return *l;
        }
    }
    let p = wd_gl("glGetUniformLocation");
    if p == 0 {
        return -1;
    }
    let f: unsafe extern "system" fn(u32, *const c_char) -> i32 = unsafe { std::mem::transmute(p) };
    let l = unsafe { f(prog, b"retrorbis_gcas\0".as_ptr() as *const c_char) };
    if let Ok(mut m) = GCAS_LOC.try_lock() {
        m.insert(prog, l);
    }
    l
}

/// in wide_pre, before the 16:9 code: sets retrorbis_gcas on every draw of the patched present program (strength or 0).
/// Without the patched shader: one atomic read.
pub(super) unsafe fn gcas_pre(count: i32, base: i32) {
    if !GCAS_PATCHED.load(Relaxed) {
        return;
    }
    let prog = CUR_PROG.load(Relaxed);
    if wide_prog_kind(prog) != 1 {
        return;
    }
    let loc = gcas_loc(prog);
    if loc < 0 {
        return;
    }
    let p = wd_gl("glUniform4f");
    if p == 0 {
        return;
    }
    let fbo = CUR_FBO.load(Relaxed);
    let on = GCAS_ON.load(Relaxed);
    let s = f32::from_bits(GCAS_STR.load(Relaxed));
    let vp = if on && fbo == 0 { wd_ints(0x0BA2, 4) } else { vec![0; 4] };
    let quad = on
        && fbo == 0
        && wide_quad_bbox(base, count).filter(|b| b.1 <= -0.95 && b.3 >= 0.95).map(|b| crate::wide::quad_mode(b.0, b.2, vp[2], vp[3]) != QuadMode::Unknown).unwrap_or(false);
    let v = crate::moviefx::game_cas_for_draw(1, fbo, quad, true, on, s);
    let f: unsafe extern "system" fn(i32, f32, f32, f32, f32) = std::mem::transmute(p);
    f(loc, v, 0.0, 0.0, 0.0);
    if fbo != 0 {
        return;
    }
    // the been only (ON / off / quad not recognised), not the strength: dragging the slider no longer logs every step
    let _ = s;
    let code = (on as u32) | ((quad as u32) << 1) | (((v > 0.0) as u32) << 2);
    if GCAS_PREV.swap(code, Relaxed) != code && GCAS_LOGN.fetch_add(1, Relaxed) < 400 {
        log(&format!(
            "game fx: game CAS {} on the present quad (program {}, viewport {}x{}, quad {}, strength {:.2})",
            if v > 0.0 { "ON" } else { "off" }, prog, vp[2], vp[3], if quad { "recognised" } else if on { "NOT recognised: not applied" } else { "-" }, v
        ));
    }
}

/// F10 checkbox + slider
pub(super) fn gcas_from_ovl(on: bool, strength: f32) {
    let s = crate::moviefx::game_cas_clamp(strength);
    if (s - f32::from_bits(GCAS_STR.load(Relaxed))).abs() > 0.004 {
        GCAS_STR.store(s.to_bits(), Relaxed);
    }
    if on != GCAS_ON.load(Relaxed) {
        GCAS_ON.store(on, Relaxed);
        log(&format!(
            "game fx: game sharpening CAS (game_cas) {} from F10, strength {:.2}{}",
            if on { "ON" } else { "OFF" }, s,
            if on && !GCAS_PATCHED.load(Relaxed) { " (the present shader was not prepared at startup: restart the game to apply)" } else { "" }
        ));
    }
}

/// for F10: 0 ok, 2 box on but the shader was not prepared at startup (restart), 3 the CAS shader did not compile
pub(super) fn gcas_state() -> i32 {
    if GCAS_FAILED.load(Relaxed) {
        3
    } else if GCAS_ON.load(Relaxed) && !GCAS_PATCH_ON.load(Relaxed) {
        2
    } else {
        0
    }
}

pub(super) fn mfx_from_ovl(on: bool, wide: bool) {
    if on != MFX_ON.load(Relaxed) {
        MFX_ON.store(on, Relaxed);
        log(&format!("film fx: movie effects (movie_fx) {} from F10{}", if on { "ON" } else { "OFF" }, if on && !MFX_PATCH_ON.load(Relaxed) { " (the 16:9 curve needs a restart: it was off at startup)" } else { "" }));
    }
    if wide != MFX_WIDE.load(Relaxed) {
        MFX_WIDE.store(wide, Relaxed);
        log(&format!("film fx: movie 16:9 curve (movie_fx_wide) {} from F10", if wide { "ON" } else { "OFF" }));
    }
}

/// Writes one movie log line respecting per-movie and per-session caps (never call while holding FILM_T).
pub(super) fn film_log(msg: &str) {
    let ok = FILM_T.lock().map(|mut t| t.allow_line()).unwrap_or(false);
    if ok {
        log_verbose(msg);
    }
}

pub(super) fn film_room() -> String {
    match WD_ROOM.try_lock() {
        Ok(r) if !r.is_empty() => r.clone(),
        Ok(_) => "(none: startup/menu)".to_string(),
        Err(_) => "?".to_string(),
    }
}

/// Formats current screen kind and post-FX state as seen by wide_frame and fx_frame.
pub(super) fn film_state() -> String {
    let f = FRAME.load(Relaxed);
    let scene = scene_now(f);
    let kind = crate::wide::screen_kind(scene, SCENE_FRAME.load(Relaxed) != u32::MAX, WIDE_TEXT_EVER.load(Relaxed));
    let kname = match kind {
        crate::wide::ScreenKind::Intro => "INTRO (logos)",
        crate::wide::ScreenKind::Menu => "MENU (ESC/main/inventory/movie)",
        crate::wide::ScreenKind::Scene => "SCENE",
    };
    let crt = wide_params()
        .map(|p| format!("{} (wide_crt {}, crt_menu {}, crt_intro {}, k {:.3}, glass {})", if crate::wide::crt_on_screen(&p, kind) { "yes" } else { "no" }, p.crt, p.crt_menu, p.crt_intro, p.crt_k, p.glass))
        .unwrap_or_else(|| "n/d".to_string());
    let fx = FX
        .try_lock()
        .ok()
        .and_then(|g| *g)
        .map(|q| format!("master {} active {} crt_fx {}", q.master, q.active(), q.crt))
        .unwrap_or_else(|| "n/d".to_string());
    format!(
        "scene_now {} | screen {} | 16:9 CRT {} | fx {}, pass suspended {} | Q2 {} (mode {}) | window {}x{} (SDL {})",
        scene, kname, crt, fx, FX_MENU_PAUSED.load(Relaxed), WIDE_ACTIVE.load(Relaxed), WIDE_MODE.load(Relaxed), WIDE_W.load(Relaxed), WIDE_H.load(Relaxed), WIDE_WINW.load(Relaxed)
    )
}

pub(super) fn film_label(p: u32) -> String {
    if let Ok(m) = FILM_LABELS.try_lock() {
        if let Some(s) = m.get(&p) {
            return s.clone();
        }
    }
    let Some(st) = STATE.get() else { return p.to_string() };
    let (Ok(progs), Ok(shs)) = (PROGS.try_lock(), SHADERS.try_lock()) else { return p.to_string() };
    let Some(v) = progs.get(&p) else { return p.to_string() };
    let names: Vec<String> = v.iter().filter_map(|s| shs.get(s)).map(|i| st.shnames.get(&i.md5).cloned().unwrap_or_else(|| format!("md5:{}", &i.md5[..8]))).collect();
    drop(shs);
    drop(progs);
    let s = format!("{}({})", p, names.join("+"));
    if !names.is_empty() {
        if let Ok(mut m) = FILM_LABELS.try_lock() {
            m.insert(p, s.clone());
        }
    }
    s
}

pub(super) fn film_start_log(tex: u32, via: &str) {
    let (ogv, ogvf) = FILM_T.lock().map(|t| (t.last_ogv.clone(), t.last_ogv_frame)).unwrap_or_default();
    let f = FRAME.load(Relaxed);
    let o = if ogv.is_empty() { "none seen (fopen/fopen_s never opened an .ogv)".to_string() } else { format!("{} (f{}, {} frames before)", ogv, ogvf, f.wrapping_sub(ogvf)) };
    film_log(&format!("film: START tex={} (via {}) f{} room {} | latest .ogv opened: {} | {}", tex, via, f, film_room(), o, film_state()));
}

pub(super) fn film_end_log(m: crate::moviediag::Movie, why: &str) {
    let f = FRAME.load(Relaxed);
    let ms = tp_ms().saturating_sub(m.start_ms);
    let secs = (ms as f64 / 1000.0).max(0.001);
    let others = if m.other.is_empty() { "none".to_string() } else { m.other.iter().map(|(l, n)| format!("{} x{}", l, n)).collect::<Vec<_>>().join(", ") };
    film_log(&format!(
        "film: END tex={} ({}) f{}..f{} ({} frames, {} ms) | {} uploads (~{:.1}/s), {} quad draws, {} text draws in {} frames | other draws on fbo 0: {} | room {} | last state during the movie: {} | now: {}",
        m.tex, why, m.start_frame, m.last_frame, m.last_frame.wrapping_sub(m.start_frame), ms, m.uploads, m.uploads as f64 / secs, m.quads, m.text_draws, m.text_frames, others, film_room(),
        if m.last_state.is_empty() { "(none)" } else { &m.last_state }, film_state()
    ));
    let _ = f;
}

/// upload into a movie texture (from handle_upload)
pub(super) fn film_upload(is_image: bool, t: i32, level: i32, w: i32, h: i32, fmt: u32, ty: u32, tex: u32) {
    if tex == 0 || !crate::moviediag::is_movie_upload(t, level, w, h, fmt, ty) {
        return;
    }
    mfx_upload(is_image, tex);
    let (b, prev, n) = match FILM_T.lock() {
        Ok(mut tr) => tr.on_upload(FRAME.load(Relaxed), tp_ms(), tex),
        Err(_) => return,
    };
    if let Some(p) = prev {
        film_end_log(p, "replaced by a new movie texture");
    }
    if b == crate::moviediag::Begin::Started {
        FILM_ACTIVE.store(true, Relaxed);
        film_start_log(tex, if is_image { "glTexImage2D" } else { "glTexSubImage2D" });
    }
    if is_image || n <= 2 {
        film_log(&format!("film: upload #{} {} tex={} {}x{} fmt={:#x} type={:#x} f{}", n, if is_image { "glTexImage2D (alloc)" } else { "glTexSubImage2D (frame)" }, tex, w, h, fmt, ty, FRAME.load(Relaxed)));
    }
}

pub(super) fn film_deleted(tex: u32) {
    mfx_deleted(tex);
    let ended = FILM_T.lock().ok().and_then(|mut t| t.on_delete(tex));
    if let Some(m) = ended {
        FILM_ACTIVE.store(false, Relaxed);
        FILM_FINAL_Q.store(true, Relaxed);
        film_end_log(m, "texture deleted by the engine");
    }
}

/// Called once per frame in swap_hook: detects movie end when uploads and draws stop.
pub(super) fn film_frame() {
    mfx_tick();
    if !FILM_ACTIVE.load(Relaxed) {
        return;
    }
    let ended = FILM_T.lock().ok().and_then(|mut t| t.tick(FRAME.load(Relaxed)));
    if let Some(m) = ended {
        FILM_ACTIVE.store(false, Relaxed);
        FILM_FINAL_Q.store(true, Relaxed);
        film_end_log(m, &format!("no upload or quad draw for more than {} frames", crate::moviediag::END_GAP_FRAMES));
    }
}

/// Reads the first 6 vertices of an arbitrary attribute index from the current draw.
pub(super) unsafe fn film_attr(attr: u32, base: i32, count: i32) -> Option<Vec<Vec<f32>>> {
    let (gva, gvp) = (wd_gl("glGetVertexAttribiv"), wd_gl("glGetVertexAttribPointerv"));
    if gva == 0 || gvp == 0 || count < 3 {
        return None;
    }
    let get_va: unsafe extern "system" fn(u32, u32, *mut i32) = std::mem::transmute(gva);
    let get_vp: unsafe extern "system" fn(u32, u32, *mut *mut c_void) = std::mem::transmute(gvp);
    let (mut en, mut sz, mut st, mut ty, mut buf) = (0i32, 0i32, 0i32, 0i32, 0i32);
    get_va(attr, 0x8622, &mut en);
    if en == 0 {
        return None;
    }
    get_va(attr, 0x8623, &mut sz);
    get_va(attr, 0x8624, &mut st);
    get_va(attr, 0x8625, &mut ty);
    get_va(attr, 0x889F, &mut buf);
    let mut ptr: *mut c_void = std::ptr::null_mut();
    get_vp(attr, 0x8645, &mut ptr);
    let comp = match ty as u32 {
        0x1406 | 0x1404 | 0x1405 => 4,
        0x1402 | 0x1403 | 0x140B => 2,
        _ => 1,
    };
    let stride = if st > 0 { st as usize } else { comp * sz.max(1) as usize };
    let n = (count as usize).min(6);
    let off = ptr as usize + (base.max(0) as usize) * stride;
    let b = wd_read_buffer(buf.max(0) as u32, off, stride * n)?;
    Some(crate::wdiag::decode_attr(&b, ty as u32, sz.max(1) as usize, stride, 0, n))
}

pub(super) fn film_verts(v: &Option<Vec<Vec<f32>>>) -> String {
    match v {
        None => "n/d".to_string(),
        Some(v) if v.is_empty() => "n/d".to_string(),
        Some(v) => {
            let pts = v.iter().take(6).map(|p| format!("({})", p.iter().take(2).map(|x| format!("{:.3}", x)).collect::<Vec<_>>().join(",")) ).collect::<Vec<_>>().join(" ");
            match crate::wdiag::bbox2(v) {
                Some(b) => format!("{} bbox {:.3},{:.3}..{:.3},{:.3}", pts, b.0, b.1, b.2, b.3),
                None => pts,
            }
        }
    }
}

pub(super) unsafe fn film_sampler() -> String {
    let s = SAMPL[0].load(Relaxed);
    if s == 0 {
        return "none (texture filters)".to_string();
    }
    let p = wd_gl("glGetSamplerParameteriv");
    if p == 0 {
        return s.to_string();
    }
    let f: unsafe extern "system" fn(u32, u32, *mut i32) = std::mem::transmute(p);
    let (mut mn, mut mg, mut ws, mut wt) = (0i32, 0i32, 0i32, 0i32);
    f(s, 0x2801, &mut mn);
    f(s, 0x2800, &mut mg);
    f(s, 0x2802, &mut ws);
    f(s, 0x2803, &mut wt);
    format!("{} (min {:#x}, mag {:#x}, wrap {:#x}/{:#x})", s, mn, mg, ws, wt)
}

/// Tracks movie quad draws (textured_quad_p on FBO 0 with 1920x1080 texture on unit 0).
pub(super) unsafe fn film_quad(prog: u32, tex: u32, dims: (i32, i32), count: i32, base: i32) {
    let f = FRAME.load(Relaxed);
    mfx_use(tex, f);
    let (b, prev, n) = match FILM_T.lock() {
        Ok(mut tr) => tr.on_quad(f, tp_ms(), tex),
        Err(_) => return,
    };
    if let Some(p) = prev {
        film_end_log(p, "replaced by a new movie texture");
    }
    if b == crate::moviediag::Begin::Started {
        FILM_ACTIVE.store(true, Relaxed);
        film_start_log(tex, "quad draw");
    }
    if !crate::moviediag::due(n, crate::moviediag::QUAD_FIRST, crate::moviediag::QUAD_EVERY) {
        return;
    }
    let vp = wd_ints(0x0BA2, 4);
    let sc = wd_ints(0x0C10, 4);
    let sc_on = wd_gl("glIsEnabled");
    let sc_on = if sc_on != 0 {
        let fe: unsafe extern "system" fn(u32) -> u8 = std::mem::transmute(sc_on);
        fe(0x0C11) != 0
    } else {
        false
    };
    let pos = film_attr(0, base, count);
    let uv = film_attr(1, base, count);
    let (ups, ms0, f0) = FILM_T.lock().ok().and_then(|t| t.cur.as_ref().map(|m| (m.uploads, m.start_ms, m.start_frame))).unwrap_or((0, 0, f));
    let state = if n == 1 || n % crate::moviediag::QUAD_EVERY == 0 { format!(" | {}", film_state()) } else { String::new() };
    if n % crate::moviediag::QUAD_EVERY == 0 {
        if let Ok(mut t) = FILM_T.lock() {
            if let Some(m) = t.cur.as_mut() {
                m.last_state = film_state();
            }
        }
    }
    film_log(&format!(
        "film: quad f{} #{} prog {} fbo 0 | viewport {},{} {}x{}, scissor {} (box {},{} {}x{}) | draw n={} base={} | NDC position {} | uv {} | tex {} {}x{} | sampler {} | since the start {} frames, {} uploads, {} ms{}",
        f, n, film_label(prog), vp[0], vp[1], vp[2], vp[3], if sc_on { "ON" } else { "off" }, sc[0], sc[1], sc[2], sc[3], count, base, film_verts(&pos), film_verts(&uv), tex, dims.0, dims.1, film_sampler(),
        f.wrapping_sub(f0), ups, tp_ms().saturating_sub(ms0), state
    ));
}

/// Tracks game subtitle text draws during movies (text_p on FBO 0).
pub(super) unsafe fn film_text(count: i32, base: i32) {
    let f = FRAME.load(Relaxed);
    let (n, fr) = match FILM_T.lock() {
        Ok(mut t) => {
            let n = t.on_text(f);
            (n, t.cur.as_ref().map(|m| m.text_frames).unwrap_or(0))
        }
        Err(_) => return,
    };
    if n == 0 || !crate::moviediag::due(n, crate::moviediag::TEXT_FIRST, crate::moviediag::TEXT_EVERY) {
        return;
    }
    if n <= crate::moviediag::TEXT_FIRST {
        let bb = wide_quad_bbox(base, count).map(|b| format!("{:.3},{:.3}..{:.3},{:.3}", b.0, b.1, b.2, b.3)).unwrap_or_else(|| "n/d".to_string());
        film_log(&format!("film: text f{} text_p draw #{} n={} base={} NDC bbox of the first quad {} (first 6 vertices of the draw) during the movie", f, n, count, base, bb));
    } else {
        film_log(&format!("film: text summary: {} text draws in {} frames so far (f{})", n, fr, f));
    }
}

pub(super) fn film_other(prog: u32) {
    let l = film_label(prog);
    if let Ok(mut t) = FILM_T.lock() {
        t.on_other(&l);
    }
}

/// at the top of a wide_pre: classifies the draw (log only, never an effect)
pub(super) unsafe fn film_draw(count: i32, base: i32) {
    if CUR_FBO.load(Relaxed) != 0 {
        return;
    }
    let prog = CUR_PROG.load(Relaxed);
    if prog == 0 {
        return;
    }
    let kind = wide_prog_kind(prog);
    if kind == 2 {
        let tex = BOUND[0].load(Relaxed);
        if tex != 0 {
            let d = TEXDIM.try_lock().ok().and_then(|m| m.get(&tex).cloned());
            if let Some((w, h, _)) = d {
                if (w, h) == (crate::moviediag::MOVIE_W, crate::moviediag::MOVIE_H) {
                    film_quad(prog, tex, (w, h), count, base);
                    return;
                }
            }
        }
    }
    if !FILM_ACTIVE.load(Relaxed) {
        return;
    }
    if kind == 3 {
        film_text(count, base);
    } else {
        film_other(prog);
    }
}

/// .ogv open with fopen / fopen_s (IAT of MSVCR100): name, mode, outcome, frame and room
pub(super) unsafe fn film_open(api: &str, name: *const c_char, mode: *const c_char, ok: bool) {
    if name.is_null() {
        return;
    }
    let b = CStr::from_ptr(name).to_bytes();
    if !crate::moviediag::is_ogv(b) {
        return;
    }
    let n = String::from_utf8_lossy(b).to_string();
    let m = if mode.is_null() { String::new() } else { CStr::from_ptr(mode).to_string_lossy().to_string() };
    let f = FRAME.load(Relaxed);
    let (log_it, idx) = match FILM_T.lock() {
        Ok(mut t) => {
            let ok2 = t.note_ogv(crate::moviediag::base_name(&n), f);
            (ok2, t.ogv_n)
        }
        Err(_) => return,
    };
    mfx_open(crate::moviediag::base_name(&n), f);
    if log_it {
        log(&format!("film: {} {} (mode {}) -> {} | open #{} f{} room {} | movie playing: {}", api, n, m, if ok { "open" } else { "FAILED" }, idx, f, film_room(), FILM_ACTIVE.load(Relaxed)));
    }
}

pub(super) unsafe extern "C" fn fopen_hook(name: *const c_char, mode: *const c_char) -> *mut c_void {
    let orig: unsafe extern "C" fn(*const c_char, *const c_char) -> *mut c_void = std::mem::transmute(ORIG_FOPEN.load(Relaxed));
    let r = orig(name, mode);
    let _ = catch_unwind(AssertUnwindSafe(|| film_open("fopen", name, mode, !r.is_null())));
    r
}

pub(super) unsafe extern "C" fn fopen_s_hook(pf: *mut *mut c_void, name: *const c_char, mode: *const c_char) -> c_int {
    let orig: unsafe extern "C" fn(*mut *mut c_void, *const c_char, *const c_char) -> c_int = std::mem::transmute(ORIG_FOPEN_S.load(Relaxed));
    let r = orig(pf, name, mode);
    let _ = catch_unwind(AssertUnwindSafe(|| film_open("fopen_s", name, mode, r == 0)));
    r
}

/// Resolves Lua.dll exports already loaded by the game for IsMoviePlaying() polling.
pub(super) fn film_lua() -> Option<TpLua> {
    *FILM_LUA.get_or_init(|| unsafe {
        let m = GetModuleHandleA(b"lua.dll\0".as_ptr() as *const c_char);
        if m.is_null() {
            log("film: Lua.dll not loaded in the process: no IsMoviePlaying");
            return None;
        }
        let names: [&[u8]; 6] = [b"lua_dostring\0", b"lua_beginblock\0", b"lua_endblock\0", b"lua_getglobal\0", b"lua_isstring\0", b"lua_getstring\0"];
        let mut f = [0usize; 6];
        for (i, n) in names.iter().enumerate() {
            f[i] = GetProcAddress(m, n.as_ptr() as *const c_char) as usize;
        }
        if f.iter().any(|a| *a == 0) {
            log("film: Lua.dll without all the exports: no IsMoviePlaying");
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

/// Called from SDL_PollEvent on the game thread: polls IsMoviePlaying() once per second during movies
/// (and once after movie end). Fixed chunk only; disables itself on the first Lua error.
pub(super) fn film_lua_tick() {
    let fin = FILM_FINAL_Q.load(Relaxed);
    if !(FILM_ACTIVE.load(Relaxed) || fin) || FILM_LUA_DEAD.load(Relaxed) || LUA_OFF.load(Relaxed) || TP_ON.load(Relaxed) {
        return;
    }
    let now = tp_ms();
    let last = FILM_LUA_LAST.load(Relaxed);
    if !fin && last != 0 && now.saturating_sub(last) < crate::moviediag::LUA_EVERY_MS {
        return;
    }
    let n = FILM_LUA_N.fetch_add(1, Relaxed) + 1;
    if n > crate::moviediag::LUA_MAX {
        FILM_LUA_DEAD.store(true, Relaxed);
        return;
    }
    FILM_LUA_LAST.store(now.max(1), Relaxed);
    if fin {
        FILM_FINAL_Q.store(false, Relaxed);
    }
    let Some(l) = film_lua() else {
        FILM_LUA_DEAD.store(true, Relaxed);
        return;
    };
    let rc = unsafe { (l.dostring)(b"if IsMoviePlaying() then retrorbis_mp = \"si\" else retrorbis_mp = \"no\" end\0".as_ptr() as *const c_char) };
    if rc != 0 {
        FILM_LUA_DEAD.store(true, Relaxed);
        log(&format!("film: IsMoviePlaying(): lua_dostring returned {} (Lua error): the probe turns off for this session", rc));
        return;
    }
    let v = unsafe {
        (l.begin)();
        let o = (l.getglobal)(b"retrorbis_mp\0".as_ptr() as *const c_char);
        let r = if (l.isstring)(o) != 0 {
            let p = (l.getstring)(o);
            if p.is_null() { None } else { Some(CStr::from_ptr(p).to_string_lossy().chars().take(8).collect::<String>()) }
        } else {
            None
        };
        (l.end)();
        r
    };
    let code = match v.as_deref() {
        Some("si") => 1,
        Some("no") => 2,
        _ => 3,
    };
    let prev = FILM_LUA_PREV.swap(code, Relaxed);
    if prev != code || n % crate::moviediag::LUA_LOG_EVERY == 1 || fin {
        let secs = FILM_T.lock().ok().and_then(|t| t.cur.as_ref().map(|m| now.saturating_sub(m.start_ms) as f64 / 1000.0));
        film_log(&format!(
            "film: IsMoviePlaying() -> {} (call #{}, f{}{}{})",
            v.as_deref().unwrap_or("(no value)"),
            n,
            FRAME.load(Relaxed),
            match secs { Some(s) => format!(", {:.1} s from the start of the movie", s), None => String::new() },
            if fin { ", after the end of the movie" } else if prev != code && prev != 0 { ", CHANGED" } else { "" }
        ));
    }
}

/// after SDL_PollEvent: if the game is closing, never run Lua again
pub(super) unsafe fn film_poll_after(r: i32, ev: *mut u8) {
    if r != 0 && !ev.is_null() {
        let t = *(ev as *const u32);
        if t == 0x100 || (t == 0x200 && *ev.add(12) == 14) {
            FILM_LUA_DEAD.store(true, Relaxed);
        }
    }
}

pub(super) unsafe fn wide_pre(count: i32, base: i32) -> WideAct {
    film_draw(count, base); // only log
    mfx_pre(); // Apply 16:9 movie curve on the Intro quad (no-op when no listed movie is active).
    gcas_pre(count, base); // game CAS uniform on the present quad (also without 16:9)
    if !WIDE_ON.load(Relaxed) {
        return WideAct::None;
    }
    let prog = CUR_PROG.load(Relaxed);
    let kind = wide_prog_kind(prog);
    if kind == 0 {
        return WideAct::None;
    }
    let fbo = CUR_FBO.load(Relaxed);
    if kind == 3 {
        // First game text drawn on backbuffer marks the end of startup logos.
        if fbo == 0 && !WIDE_TEXT_EVER.swap(true, Relaxed) {
            log_verbose(&format!("16:9: first game text at frame {} (room {}): end of the startup logos", FRAME.load(Relaxed), wd_room_name()));
        }
        return WideAct::None;
    }
    if kind == 1 {
        if fbo != 0 {
            // Same program on an offscreen FBO: never apply Q2.
            if WIDE_UNI_ON.load(Relaxed) {
                wide_set_uniforms(wide_locs(prog), false, &crate::wide::Q2::new(1.0, 1.0));
            }
            return WideAct::None;
        }
        return wide_present(prog, count, base);
    }
    if fbo != 0 || !WIDE_ACTIVE.load(Relaxed) || WIDE_PRESENT_FRAME.load(Relaxed) != FRAME.load(Relaxed) {
        return WideAct::None;
    }
    wide_sprite(count, base)
}

pub(super) unsafe fn wide_present(prog: u32, count: i32, base: i32) -> WideAct {
    let vp = wd_ints(0x0BA2, 4);
    let (w, h) = (vp[2], vp[3]);
    let bb = wide_quad_bbox(base, count);
    let mode = bb.filter(|b| b.1 <= -0.95 && b.3 >= 0.95).map(|b| crate::wide::quad_mode(b.0, b.2, w, h)).unwrap_or(QuadMode::Unknown);
    let loc = wide_locs(prog);
    let q = crate::wide::Q2::new(w as f32, h as f32);
    let patched = loc.0 >= 0 && loc.1 >= 0;
    let want = WIDE_Q2.load(Relaxed) && crate::wide::aspect_ok(w, h) && mode != QuadMode::Unknown && patched;
    wide_set_uniforms(loc, want, &q);
    let mcode = match mode {
        QuadMode::FourThree => 1,
        QuadMode::Native => 2,
        QuadMode::Unknown => 0,
    };
    WIDE_MODE.store(mcode, Relaxed);
    WIDE_ACTIVE.store(want, Relaxed);
    WIDE_PRESENT_FRAME.store(FRAME.load(Relaxed), Relaxed);
    let key = format!("{}x{} mode={} quad={:?} patch={} q2={}", w, h, mcode, bb.map(|b| (b.0, b.2)), patched, want);
    if let Ok(mut k) = WIDE_STATE_KEY.try_lock() {
        if *k != key {
            *k = key.clone();
            wide_log_n(format!("16:9: present f{} room {}: window {}x{} ({}), quad {} -> {}{}", FRAME.load(Relaxed), wd_room_name(), w, h, crate::wdiag::aspect_name(w, h), match mode { QuadMode::FourThree => "4:3 (+-0.75)", QuadMode::Native => "native 16:9 (+-1)", QuadMode::Unknown => "NOT recognised" }, if want { "Q2 ON" } else { "as the game" }, if !patched { " (present shader not patched: no Q2)" } else { "" }));
        }
    }
    if want && mode == QuadMode::FourThree {
        let a = bb.map(|b| b.2).unwrap_or(0.75);
        let (vx, vw) = crate::wide::present_viewport(w, a);
        let sc = wide_scissor_off();
        wide_viewport(vx, vp[1], vw, vp[3]);
        return WideAct::Restore([vp[0], vp[1], vp[2], vp[3]], sc);
    }
    WideAct::None
}

pub(super) unsafe fn wide_viewport(x: i32, y: i32, w: i32, h: i32) {
    let p = gl_fn("glViewport");
    if p != 0 {
        let f: unsafe extern "system" fn(i32, i32, i32, i32) = std::mem::transmute(p);
        f(x, y, w, h);
    }
}

/// turns the scissor off if on; returns whether it was on
pub(super) unsafe fn wide_scissor_off() -> bool {
    let (pe, pd) = (gl_fn("glIsEnabled"), gl_fn("glDisable"));
    if pe == 0 || pd == 0 {
        return false;
    }
    let fe: unsafe extern "system" fn(u32) -> u8 = std::mem::transmute(pe);
    if fe(0x0C11) == 0 {
        return false;
    }
    let fd: unsafe extern "system" fn(u32) = std::mem::transmute(pd);
    fd(0x0C11);
    true
}

pub(super) unsafe fn wide_sprite(count: i32, base: i32) -> WideAct {
    // Skip decorative 256x1080 pillarbox border (Q2 replaces it); gold inventory arrows draw separately.
    let tex = BOUND[0].load(Relaxed);
    if tex != 0 {
        let d = TEXDIM.try_lock().ok().and_then(|m| m.get(&tex).cloned());
        if let Some((tw, th, _)) = d {
            if (tw, th) == crate::wide::BAND_TEX {
                return WideAct::Skip;
            }
        }
    }
    // the cursor is recognised from the TEXTURE (the game cursor images are all 96x96: cursor00..07.png and the pool
    // Cursor sprite identification uses texture + dimensions without pointer heuristics,
    // avoiding frame-to-frame cursor/UI misclassification.
    // point that RECEIVES (the remapped pointer, WIDE_PTR[2..3]); before, it drew on the real pointer only because the remapped point
    // did not arrive (row missing in wide_map_mouse). The offset is now target - game.
    let dims = if tex != 0 { TEXDIM.try_lock().ok().and_then(|m| m.get(&tex).cloned()) } else { None };
    let cursor_tex = matches!(dims, Some((tw, th, _)) if crate::wide::is_cursor_texture(tw, th));
    // High safety cap on UI quads so late-drawn HUD icons are never missed.
    if !cursor_tex && WIDE_INSPECT.fetch_add(1, Relaxed) >= WIDE_INSPECT_MAX {
        return WideAct::None;
    }
    let Some(bb) = wide_quad_bbox(base, count) else { return WideAct::None };
    let (w, h) = (WIDE_W.load(Relaxed) as f32, WIDE_H.load(Relaxed) as f32);
    if w < 16.0 || h < 16.0 {
        return WideAct::None;
    }
    let (x0, x1) = ((bb.0 + 1.0) / 2.0 * w, (bb.2 + 1.0) / 2.0 * w);
    let (y0, y1) = ((1.0 - bb.3) / 2.0 * h, (1.0 - bb.1) / 2.0 * h);
    if !(x1 - x0 < 0.30 * w && y1 - y0 < 0.35 * h && x1 > x0 && y1 > y0) {
        return WideAct::None;
    }
    let ww = WIDE_WINW.load(Relaxed) as f32;
    let sc = if ww > 0.0 { w / ww } else { 1.0 };
    // real pointer, point received by the game (where it draws the cursor) and target (CRT inverse of the real pointer)
    let (rx, ry) = (WIDE_PTR[0].load(Relaxed), WIDE_PTR[1].load(Relaxed));
    // Last GetMouseState target/game pair (exact point where the game draws the cursor).
    let ((gx, gy), (tx, ty)) = if WIDE_GMS[4].load(Relaxed) != 0 {
        ((WIDE_GMS[2].load(Relaxed), WIDE_GMS[3].load(Relaxed)), (WIDE_GMS[0].load(Relaxed), WIDE_GMS[1].load(Relaxed)))
    } else {
        ((WIDE_PTR[2].load(Relaxed), WIDE_PTR[3].load(Relaxed)), (WIDE_TGT[0].load(Relaxed), WIDE_TGT[1].load(Relaxed)))
    };
    let real = (rx as f32 * sc, ry as f32 * sc);
    let game = (gx as f32 * sc, gy as f32 * sc);
    // target - game point
    let (dx0, dy0) = crate::wide::cursor_shift((tx, ty), (gx, gy));
    let (dx, dy) = ((dx0 as f32 * sc).round() as i32, (dy0 as f32 * sc).round() as i32);
    let mut is_cursor = false;
    if cursor_tex && crate::wide::cursor_quad_size_ok([x0, y0, x1, y1], h) {
        // Static sprite while real pointer moves = HUD element, not cursor (safety check).
        let hud = WIDE_CURSOR_TRACK
            .try_lock()
            .ok()
            .map(|mut m| {
                let t = crate::wide::track_step(m.get(&tex).copied(), ((x0 + x1) / 2.0, (y0 + y1) / 2.0), game);
                m.insert(tex, t);
                t.hud
            })
            .unwrap_or(false);
        if hud {
            if WIDE_CURSOR_LOGN.fetch_add(1, Relaxed) < 20 {
                log_verbose(&format!("16:9: fixed sprite of texture {} (96x96) while the pointer moves: HUD, not moved", tex));
            }
        } else {
            is_cursor = true;
        }
    }
    if is_cursor {
        if tex != 0 && WIDE_CURSOR_TEX.swap(tex, Relaxed) != tex && WIDE_DIAG_CUR.fetch_add(1, Relaxed) < 300 {
            // (diagnostics): every cursor sprite change with position, real pointer, target and game pointer
            log(&format!(
                "16:9: cursor f{}: texture {} ({}) (sprite {:.0},{:.0}..{:.0},{:.0}, {:.0}x{:.0}, centre-game {:+.0},{:+.0}, centre-real {:+.0},{:+.0}); real {},{} target {},{} game {},{}; displacement {},{} px",
                FRAME.load(Relaxed), tex, wide_cur_label(tex), x0, y0, x1, y1, x1 - x0, y1 - y0, (x0 + x1) / 2.0 - game.0, (y0 + y1) / 2.0 - game.1,
                (x0 + x1) / 2.0 - real.0, (y0 + y1) / 2.0 - real.1, rx, ry, tx, ty, gx, gy, dx, dy
            ));
        }
        // Periodic cursor alignment diagnostic (every 120 frames, max 150):
        // compares sprite center against target pointer position.
        let f = FRAME.load(Relaxed);
        if f % 120 == 0 && WIDE_DIAG_CS_F.swap(f, Relaxed) != f && WIDE_DIAG_CS_N.fetch_add(1, Relaxed) < 150 {
            let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
            log_verbose(&format!(
                "16:9: sample cursor f{} mode {}: texture {} centre {:.0},{:.0}; game {:.0},{:.0} (centre-game {:+.0},{:+.0}); after the move {:+},{:+} -> {:.0},{:.0}, target {:.0},{:.0} (real {:.0},{:.0}){}",
                f, WIDE_MODE.load(Relaxed), tex, cx, cy, game.0, game.1, cx - game.0, cy - game.1, dx, dy, cx + dx as f32, cy + dy as f32,
                tx as f32 * sc, ty as f32 * sc, real.0, real.1, if WIDE_CURSOR_FIX.load(Relaxed) { "" } else { " (wide_cursor_fix off: not moved)" }
            ));
        }
        if tex != 0 && WIDE_BAND[0].load(Relaxed) != 0 && WIDE_LAST_BAND_TEX.swap(tex, Relaxed) != tex && WIDE_DIAG_BAND.fetch_add(1, Relaxed) < 300 {
            // Log when cursor changes from crosshair to another icon inside the sideband.
            // (Crosshair is identified by creation order rather than a hardcoded texture ID.)
            log_verbose(&format!(
                "16:9: {} bar f{}: cursor texture {} ({}) with the game at {},{}; sprite drawn by the game {:.0},{:.0}",
                if WIDE_BAND[0].load(Relaxed) < 0 { "left" } else { "right" }, FRAME.load(Relaxed), tex, wide_cur_label(tex),
                WIDE_BAND[1].load(Relaxed), WIDE_BAND[2].load(Relaxed), (x0 + x1) / 2.0, (y0 + y1) / 2.0
            ));
        }
        WIDE_CURSOR_SEEN.fetch_add(1, Relaxed);
        if WIDE_CURSOR_FIX.load(Relaxed) && (dx != 0 || dy != 0) {
            let vp = wd_ints(0x0BA2, 4);
            wide_viewport(vp[0] + dx, vp[1] - dy, vp[2], vp[3]);
            return WideAct::Restore([vp[0], vp[1], vp[2], vp[3]], false);
        }
        return WideAct::None;
    }
    // a quad as large as the cursor at the game point (where the game draws the cursor) is never a
    // UI sprite (does not block the remap itself); also on the real pointer (menu without Q2: the two coincide)
    if crate::wide::cursor_like_rect([x0, y0, x1, y1], game, h) || crate::wide::cursor_like_rect([x0, y0, x1, y1], real, h) {
        return WideAct::None;
    }
    if let Ok(mut r) = WIDE_RECTS_CUR.try_lock() {
        if r.len() < 128 {
            r.push([x0, y0, x1, y1]);
        }
    }
    WideAct::None
}

pub(super) unsafe fn wide_post(a: WideAct) {
    if let WideAct::Restore(vp, sc) = a {
        wide_viewport(vp[0], vp[1], vp[2], vp[3]);
        if sc {
            let pe = gl_fn("glEnable");
            if pe != 0 {
                let f: unsafe extern "system" fn(u32) = std::mem::transmute(pe);
                f(0x0C11);
            }
        }
    }
}

/// Returns a log label for the cursor texture (crosshair identified by creation order).
pub(super) fn wide_cur_label(t: u32) -> &'static str {
    let m = WIDE_CROSSHAIR_TEX.load(Relaxed);
    if m == 0 {
        "crosshair not recognised yet"
    } else if t == m {
        "crosshair"
    } else {
        "other cursor: arrow/exit or object"
    }
}

/// Current click-mapping state; None when no coordinate transformation is needed.
pub(super) fn wide_click_map() -> Option<crate::wide::ClickMap> {
    if !WIDE_ON.load(Relaxed) {
        return None;
    }
    let (w, h) = (WIDE_W.load(Relaxed) as i32, WIDE_H.load(Relaxed) as i32);
    if w <= 0 || h <= 0 {
        return None;
    }
    let f = FRAME.load(Relaxed);
    let scene = scene_now(f);
    let recent = WIDE_ACTIVE.load(Relaxed) && f.wrapping_sub(WIDE_PRESENT_FRAME.load(Relaxed)) <= 3;
    let q2 = if recent && scene {
        match WIDE_MODE.load(Relaxed) {
            1 => Some(QuadMode::FourThree),
            2 => Some(QuadMode::Native),
            _ => None,
        }
    } else {
        None
    };
    let crt_k = f32::from_bits(WIDE_CRT_K.load(Relaxed));
    if q2.is_none() && crt_k <= 0.0 {
        return None;
    }
    let p = wide_params().unwrap_or_default();
    // switch on = playable bands; off = fallback on the scene edge. Every change is logged.
    let e = (p.click_edges != 0) as u32;
    let pe = WIDE_EDGES_PREV.swap(e, Relaxed);
    if pe != e {
        log(&format!(
            "16:9: side bars {} (wide_click_edges = {}, frame {})",
            if e != 0 { "PLAYABLE: the game receives the point of the stretched scene" } else { "on the scene EDGE (fallback: outermost pixel x0 / x0+ws-1)" },
            e != 0, f
        ));
    }
    Some(crate::wide::ClickMap { w, h, crt_k, q2, bal: p.balance, clamp_edge: p.click_edges == 0 })
}

/// Remaps a mouse position (window px) and updates the real / game pointer. `button` = key event (logged).
pub(super) unsafe fn wide_map_mouse(x: &mut i32, y: &mut i32, kind: u8) {
    let button = kind != 0;
    let (rx, ry) = (*x, *y);
    let (dw, ww) = (WIDE_W.load(Relaxed) as f32, WIDE_WINW.load(Relaxed) as f32);
    let sc = if ww > 0.0 && dw > 0.0 { dw / ww } else { 1.0 };
    let map = wide_click_map();
    let (mut nx, mut ny) = (rx, ry);
    let (mut tx, mut ty) = (rx, ry);
    let mut uihit = String::new();
    let mut band = 0i8;
    if let Some(m) = map {
        let ui = WIDE_RECTS_LAST.try_lock().map(|r| r.clone()).unwrap_or_default();
        let o = crate::wide::remap_click_full(&m, (rx as f32 * sc).round() as i32, (ry as f32 * sc).round() as i32, &ui);
        nx = (o.game.0 as f32 / sc).round() as i32;
        ny = (o.game.1 as f32 / sc).round() as i32;
        tx = (o.target.0 as f32 / sc).round() as i32;
        ty = (o.target.1 as f32 / sc).round() as i32;
        band = o.band;
        if let Some(i) = o.ui {
            let r = ui[i];
            uihit = format!(", over the UI sprite {:.0},{:.0}..{:.0},{:.0} (no Q2 remap)", r[0], r[1], r[2], r[3]);
        }
    }
    // Hold click coordinates on UI sprites (clapperboard, icons) so press and release share the same point.
    let (pre_x, pre_y) = (nx, ny);
    if let Ok(mut l) = WIDE_LATCH.try_lock() {
        let (nl, g) = crate::wide::latch_step(*l, kind, (rx, ry), (nx, ny), !uihit.is_empty());
        if kind == 2 && l.is_some() && g != (pre_x, pre_y) && WIDE_DIAG_LATCH.fetch_add(1, Relaxed) < 100 {
            log_verbose(&format!(
                "16:9: click held f{}: press over a UI sprite, real release {},{} delivered at {},{} (without hold {},{})",
                FRAME.load(Relaxed), rx, ry, g.0, g.1, pre_x, pre_y
            ));
        }
        *l = nl;
        nx = g.0;
        ny = g.1;
    }
    // Log sideband entry/exit along with the coordinates delivered to the game.
    if !button && map.is_some() {
        let prev = WIDE_BAND[0].swap(band as i32, Relaxed);
        WIDE_BAND[1].store(nx, Relaxed);
        WIDE_BAND[2].store(ny, Relaxed);
        if prev != band as i32 && band != 0 && WIDE_DIAG_BAND.fetch_add(1, Relaxed) < 300 {
            let t = WIDE_CURSOR_TEX.load(Relaxed);
            log_verbose(&format!(
                "16:9: {} bar f{} room {}: real {},{} -> game {},{} ({}; scene x640 {:.0} y {}); cursor now texture {} ({})",
                if band < 0 { "left" } else { "right" }, FRAME.load(Relaxed), wd_room_name(), rx, ry, nx, ny,
                if map.map(|m| m.clamp_edge).unwrap_or(false) { "scene edge, fallback" } else { "stretched scene, playable bar" },
                wd_col640(nx, sc), (ny as f32 * 480.0 / (WIDE_H.load(Relaxed).max(1) as f32 / sc)).round(), t, wide_cur_label(t)
            ));
        }
    }
    WIDE_TGT[0].store(tx, Relaxed);
    WIDE_TGT[1].store(ty, Relaxed);
    if !button && !uihit.is_empty() && WIDE_UIHIT_LOGN.fetch_add(1, Relaxed) < 40 {
        log_verbose(&format!("16:9: pointer {},{}{}", rx, ry, uihit));
    }
    // Log UI sprite list whenever the pointer enters or leaves a UI sprite.
    if !button && map.is_some() {
        let key = if uihit.is_empty() { String::from("-") } else { uihit.clone() };
        let changed = WIDE_DIAG_UIKEY.try_lock().map(|mut k| if *k != key { *k = key.clone(); true } else { false }).unwrap_or(false);
        if changed && WIDE_DIAG_UI.fetch_add(1, Relaxed) < 300 {
            let ui = WIDE_RECTS_LAST.try_lock().map(|r| r.clone()).unwrap_or_default();
            let list: Vec<String> = ui.iter().take(16).map(|r| format!("{:.0},{:.0}..{:.0},{:.0}", r[0], r[1], r[2], r[3])).collect();
            log_verbose(&format!(
                "16:9: hover f{}: real {},{} -> game {},{} {}; UI sprite {} [{}]",
                FRAME.load(Relaxed), rx, ry, nx, ny, if uihit.is_empty() { "outside the UI sprites" } else { "over a UI sprite" }, ui.len(), list.join(" ")
            ));
        }
    }
    WIDE_PTR[0].store(rx, Relaxed);
    WIDE_PTR[1].store(ry, Relaxed);
    WIDE_PTR[2].store(nx, Relaxed);
    WIDE_PTR[3].store(ny, Relaxed);
    if button && WIDE_CLICKS.fetch_add(1, Relaxed) < 600 {
        let f = FRAME.load(Relaxed);
        let scene = scene_now(f);
        let nui = WIDE_RECTS_LAST.try_lock().map(|r| r.len()).unwrap_or(0);
        log_verbose(&format!(
            "16:9: click f{} room {}: real {},{} -> game {},{} (scene x640 {:.0}{}; 3D scene {}, last Z f{}, Q2 {}, mode {}, CRT k {:.3}, UI sprite {}, window {}x{}){}",
            f, wd_room_name(), rx, ry, nx, ny, wd_col640(nx, sc), if band < 0 { ", former left bar" } else if band > 0 { ", former right bar" } else { "" },
            if scene { "yes" } else { "no (menu/ESC)" }, SCENE_FRAME.load(Relaxed) as i64,
            if WIDE_ACTIVE.load(Relaxed) { "on" } else { "off" }, WIDE_MODE.load(Relaxed), f32::from_bits(WIDE_CRT_K.load(Relaxed)), nui, WIDE_W.load(Relaxed), WIDE_H.load(Relaxed), uihit
        ));
    }
    // Deliver the mapped cursor coordinates to the game.
    // real pointer (the log and WIDE_PTR had the converted point, the game did not), hence the dead band at 4:3 (x < x0 outside its 4:3).
    *x = nx;
    *y = ny;
}

/// Returns the 640-grid scene column for a window x coordinate in the current mode (-1 if none).
pub(super) fn wd_col640(x: i32, sc: f32) -> f32 {
    let (w, h) = (WIDE_W.load(Relaxed) as f32, WIDE_H.load(Relaxed) as f32);
    let mode = match WIDE_MODE.load(Relaxed) {
        1 => QuadMode::FourThree,
        2 => QuadMode::Native,
        _ => QuadMode::Unknown,
    };
    if w <= 0.0 || h <= 0.0 {
        return -1.0;
    }
    crate::wide::scene_col_640(mode, (x as f32 * sc).round() as i32, w, h)
}

