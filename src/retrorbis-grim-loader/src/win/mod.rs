// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
//! Starts the 32-bit Windows side: glu32 proxy, hooks, log. Our own code; FFI written by hand (no crate).
use crate::bgtable::BgTable;
use crate::config::Config;
use crate::diag;
use crate::modindex::{Fs, ModIndex};
use crate::{pattern, pe, png};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::panic::{catch_unwind, AssertUnwindSafe};
#[allow(unused_imports)]
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::JoinHandle;

type Handle = *mut c_void;

#[repr(C)]
struct SystemTime {
    y: u16,
    mo: u16,
    dow: u16,
    d: u16,
    h: u16,
    mi: u16,
    s: u16,
    ms: u16,
}
#[repr(C)]
struct FindData {
    attrs: u32,
    ct: [u32; 2],
    at: [u32; 2],
    wt: [u32; 2],
    hi: u32,
    lo: u32,
    r0: u32,
    r1: u32,
    name: [u8; 260],
    alt: [u8; 14],
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleA(n: *const c_char) -> Handle;
    fn GetModuleHandleExA(flags: u32, name: *const c_void, out: *mut Handle) -> i32;
    fn GetModuleFileNameA(m: Handle, buf: *mut u8, n: u32) -> u32;
    fn GetProcAddress(m: Handle, name: *const c_char) -> *mut c_void;
    fn VirtualProtect(a: *mut c_void, sz: usize, new: u32, old: *mut u32) -> i32;
    fn VirtualAlloc(a: *mut c_void, sz: usize, ty: u32, prot: u32) -> *mut c_void;
    fn FlushInstructionCache(p: Handle, a: *const c_void, sz: usize) -> i32;
    fn GetCurrentProcess() -> Handle;
    fn FindFirstFileA(p: *const c_char, d: *mut FindData) -> Handle;
    fn FindNextFileA(h: Handle, d: *mut FindData) -> i32;
    fn FindClose(h: Handle) -> i32;
    fn GetFileAttributesA(p: *const c_char) -> u32;
    fn GetLocalTime(t: *mut SystemTime);
    fn CreateFileW(name: *const u16, access: u32, share: u32, sa: *mut c_void, disp: u32, flags: u32, tmpl: Handle) -> Handle;
    fn WriteFile(h: Handle, buf: *const u8, n: u32, written: *mut u32, ov: *mut c_void) -> i32;
    fn CloseHandle(h: Handle) -> i32;
    fn GetModuleFileNameW(m: Handle, buf: *mut u16, n: u32) -> u32;
    fn GetTempPathW(n: u32, buf: *mut u16) -> u32;
    fn CreateDirectoryW(p: *const u16, sa: *mut c_void) -> i32;   // RetrOrbis\grim\logs
    fn CreateThread(sa: *mut c_void, stack: usize, f: unsafe extern "system" fn(*mut c_void) -> u32, p: *mut c_void, flags: u32, id: *mut u32) -> Handle;
    fn AddVectoredExceptionHandler(first: u32, h: unsafe extern "system" fn(*mut ExcPtrs) -> i32) -> *mut c_void;
    fn GetCurrentThreadId() -> u32;
    fn GetCurrentProcessId() -> u32;
    fn GetTickCount() -> u32; // look dissolve clock (ms)
    fn GlobalMemoryStatusEx(m: *mut MemStatusEx) -> i32;
    fn VirtualQuery(a: *const c_void, b: *mut MemBasicInfo, len: usize) -> usize;
    fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> Handle;
    fn Thread32First(h: Handle, e: *mut ThreadEntry32) -> i32;
    fn Thread32Next(h: Handle, e: *mut ThreadEntry32) -> i32;
    fn SetUnhandledExceptionFilter(f: unsafe extern "system" fn(*mut ExcPtrs) -> i32) -> usize;
}

// ---- memory diagnostics (32-bit address space, exe not LARGEADDRESSAWARE = 2 GB)
#[repr(C)]
struct MemStatusEx {
    len: u32,
    load: u32,
    total_phys: u64,
    avail_phys: u64,
    total_page: u64,
    avail_page: u64,
    total_virt: u64,
    avail_virt: u64,
    avail_ext: u64,
}
#[repr(C)]
struct MemBasicInfo {
    base: usize,
    alloc_base: usize,
    alloc_prot: u32,
    size: usize,
    state: u32,
    prot: u32,
    ty: u32,
}
#[repr(C)]
struct ThreadEntry32 {
    size: u32,
    usage: u32,
    tid: u32,
    owner_pid: u32,
    base_pri: i32,
    delta_pri: i32,
    flags: u32,
}

/// Returns (free_mb, largest_free_block_mb, total_mb, thread_count) without heap allocation.
fn mem_numbers() -> (u64, u64, u64, u32) {
    mem_numbers_x(true)
}

/// As mem_numbers; `want_threads` = false skips the thread snapshot (expensive): for frequent checks.
fn mem_numbers_x(want_threads: bool) -> (u64, u64, u64, u32) {
    unsafe {
        let mut m: MemStatusEx = std::mem::zeroed();
        m.len = std::mem::size_of::<MemStatusEx>() as u32;
        let (mut free, mut total) = (0u64, 0u64);
        if GlobalMemoryStatusEx(&mut m) != 0 {
            free = m.avail_virt >> 20;
            total = m.total_virt >> 20;
        }
        let mut largest = 0usize;
        let mut a: usize = 0x10000;
        let mut guard = 0;
        while guard < 200_000 {
            guard += 1;
            let mut b: MemBasicInfo = std::mem::zeroed();
            if VirtualQuery(a as *const c_void, &mut b, std::mem::size_of::<MemBasicInfo>()) == 0 || b.size == 0 {
                break;
            }
            if b.state == 0x10000 && b.size > largest {
                largest = b.size; // MEM_FREE
            }
            let next = b.base.wrapping_add(b.size);
            if next <= a {
                break;
            }
            a = next;
        }
        let mut threads = 0u32;
        let h = if want_threads { CreateToolhelp32Snapshot(0x4, 0) } else { std::ptr::null_mut() }; // TH32CS_SNAPTHREAD
        if !h.is_null() && h as isize != -1 {
            let pid = GetCurrentProcessId();
            let mut e: ThreadEntry32 = std::mem::zeroed();
            e.size = std::mem::size_of::<ThreadEntry32>() as u32;
            let mut ok = Thread32First(h, &mut e);
            while ok != 0 {
                if e.owner_pid == pid {
                    threads += 1;
                }
                ok = Thread32Next(h, &mut e);
            }
            CloseHandle(h);
        }
        (free, (largest >> 20) as u64, total, threads)
    }
}

/// Logs one memory diagnostic line (free space, largest free block, threads, decoded PNGs, cache).
fn diag(what: &str) {
    if !LOG_VERBOSE.load(Relaxed) && what != "startup" {
        return;
    }
    let (free, largest, total, threads) = mem_numbers();
    let jobs = JOBS.lock().map(|j| j.len()).unwrap_or(0);
    let cache = HD_CACHE.lock().map(|c| c.len()).unwrap_or(0);
    let snm = SNM_PLAY.lock().ok().and_then(|g| g.as_ref().map(|p| format!("{} ({} frames cached)", p.video, p.frames.len()))).unwrap_or_else(|| "none".into());
    let (commit, peak) = commit_mb();
    log(&format!("diag: {} | free address space {} MB of {} MB, largest free block {} MB, threads {} | decoded PNGs waiting {}, HD cache {} backgrounds, video decoder: {} | private commit {} MB (peak {} MB)", what, free, total, largest, threads, jobs, cache, snm, commit, peak));
}


// ---- memory guard and telemetry (32-bit exe not LARGEADDRESSAWARE = 2 GB of address space).
// Guard against 32-bit 2 GB address-space exhaustion during 4x HD movie decoding:
// 1.7 s later; the allocation of a 4x frame (19.66 MB) failed. The guard frees cache and waiting PNGs when the
// sheds caches as free space drops and falls back to 640x480 movie playback if memory becomes critical.
#[repr(C)]
struct ProcMemCounters {
    cb: u32,
    page_faults: u32,
    peak_ws: usize,
    ws: usize,
    qpp: usize,
    qp: usize,
    qpnp: usize,
    qnp: usize,
    pagefile: usize,
    peak_pagefile: usize,
}
/// Returns (private_commit_mb, peak_commit_mb), or (0, 0) if the Win32 API is unavailable.
fn commit_mb() -> (u64, u64) {
    unsafe {
        let k = GetModuleHandleA(b"kernel32.dll\0".as_ptr() as *const c_char);
        if k.is_null() {
            return (0, 0);
        }
        let f = GetProcAddress(k, b"K32GetProcessMemoryInfo\0".as_ptr() as *const c_char);
        if f.is_null() {
            return (0, 0);
        }
        let f: unsafe extern "system" fn(Handle, *mut ProcMemCounters, u32) -> i32 = std::mem::transmute(f);
        let mut c: ProcMemCounters = std::mem::zeroed();
        c.cb = std::mem::size_of::<ProcMemCounters>() as u32;
        if f(GetCurrentProcess(), &mut c, c.cb) != 0 {
            ((c.pagefile >> 20) as u64, (c.peak_pagefile >> 20) as u64)
        } else {
            (0, 0)
        }
    }
}

/// True while an HD movie decoder with large 4x frames (~18.75 MB each) is active.
static SNM_BIG: AtomicBool = AtomicBool::new(false);
static MEM_CHK: Mutex<(Option<std::time::Instant>, u64, u64)> = Mutex::new((None, 0, 0));
static MEM_LOG_AT: Mutex<Option<std::time::Instant>> = Mutex::new(None);
static SNM_MEM_BLOCK_MS: AtomicU64 = AtomicU64::new(0);
static SNM_MEM_REFUSED: AtomicU32 = AtomicU32::new(0);
static MEM_SHED_N: AtomicU32 = AtomicU32::new(0);
static MEM_CRIT_N: AtomicU32 = AtomicU32::new(0);
static MEM_VIDEO_STOPS: AtomicU32 = AtomicU32::new(0);
static MEM_EPOCH: OnceLock<std::time::Instant> = OnceLock::new();
/// Per-movie HD decode retry counter and low-memory suspension timestamp.
static SNM_RETRY: Mutex<BTreeMap<String, (u32, std::time::Instant)>> = Mutex::new(BTreeMap::new());
static MEM_TICK_MS: AtomicU64 = AtomicU64::new(0);
static MEM_LINE_MS: AtomicU64 = AtomicU64::new(0);
/// Reusable buffer pool for HD movie frames (avoids 19.66 MB heap allocations every frame).
static FRAME_POOL: Mutex<Vec<Vec<u8>>> = Mutex::new(Vec::new());

/// Returns (free_mb, largest_block_mb), cached for at most max_age_ms.
fn mem_sample(max_age_ms: u128) -> (u64, u64) {
    let Ok(mut g) = MEM_CHK.lock() else {
        let (f, l, _, _) = mem_numbers_x(false);
        return (f, l);
    };
    if let Some(t) = g.0 {
        if t.elapsed().as_millis() < max_age_ms {
            return (g.1, g.2);
        }
    }
    let (f, l, _, _) = mem_numbers_x(false);
    *g = (Some(std::time::Instant::now()), f, l);
    (f, l)
}

/// Frees non-essential memory: decoded PNGs never used older than `min_age_ms`, HD backgrounds in cache beyond `keep`.
/// Returns (PNGs freed, backgrounds freed).
fn mem_shed(min_age_ms: u128, keep: usize) -> (usize, usize) {
    let nj = jobs_evict_aged(min_age_ms, true);
    let dropped: Vec<(String, Arc<png::Image>)> = {
        let Ok(mut c) = HD_CACHE.lock() else { return (nj, 0) };
        let mut v = Vec::new();
        while c.len() > keep {
            v.push(c.remove(0));
        }
        v
    };
    let nc = dropped.len();
    drop(dropped); // the memory is freed outside the lock
    // Release idle HD sprite frames after 30 s (or 5 s under critical memory pressure).
    let ns = sprite_idle_drop(crate::sprite::shed_idle_ms(min_age_ms == 0, SPRITE_IDLE_MS));
    (nj, nc + ns)
}

/// Memory check. 0 = fine, 1 = caches freed, 2 = critical (also after freeing).
fn mem_guard(why: &str, max_age_ms: u128) -> u8 {
    let (free, largest) = mem_sample(max_age_ms);
    let big = SNM_BIG.load(Relaxed);
    let lvl = crate::snm::mem_level(free, largest, big);
    if lvl == 0 {
        return 0;
    }
    let crit = |f: u64, l: u64| crate::snm::mem_level(f, l, big) == 2;
    let was_crit = lvl == 2;
    let (nj, nc) = mem_shed(if was_crit { 0 } else { 1000 }, if was_crit { 1 } else { 2 });
    let (f2, l2) = mem_sample(0);
    let still = crit(f2, l2);
    if nj + nc == 0 && !was_crit {
        return 1; // little memory but nothing to free: no line and no counter every second
    }
    if was_crit {
        MEM_CRIT_N.fetch_add(1, Relaxed);
    } else {
        MEM_SHED_N.fetch_add(1, Relaxed);
    }
    let quiet = MEM_LOG_AT.lock().map(|mut t| {
        let q = t.map(|x| x.elapsed().as_millis() < 1500).unwrap_or(false);
        if !q {
            *t = Some(std::time::Instant::now());
        }
        q
    }).unwrap_or(false);
    if !quiet {
        log(&format!(
            "mem: {} {} ({}): free space {} MB (largest block {} MB); released {} waiting PNGs and {} HD backgrounds; now free {} MB, block {} MB{}",
            if was_crit { "CRITICA" } else { "bassa" },
            why,
            if big { "big video open" } else { "no big video" },
            free,
            largest,
            nj,
            nc,
            f2,
            l2,
            if still { "; still critical" } else { "" }
        ));
    }
    if still {
        2
    } else {
        1
    }
}

/// On MEM_CRIT, stops the active HD movie decoder and frees its frame buffers (falls back to 640x480).
fn snm_mem_stop(why: &str) {
    let mut stopped: Option<String> = None;
    let mut drop_frames: Vec<Arc<Vec<u8>>> = Vec::new();
    if let Ok(mut g) = SNM_PLAY.lock() {
        if let Some(p) = g.as_mut() {
            if p.failed.is_none() {
                p.failed = Some("low memory".to_string());
                stopped = Some(p.video.clone());
                if let Ok(mut r) = SNM_RETRY.lock() {
                    let e = r.entry(p.video.clone()).or_insert((0, std::time::Instant::now()));
                    e.1 = std::time::Instant::now();
                }
                drop_frames = std::mem::take(&mut p.frames).into_values().collect();
            }
        }
    }
    drop(drop_frames);
    if let Some(v) = stopped {
        MEM_VIDEO_STOPS.fetch_add(1, Relaxed);
        log(&format!("mem: HD of movie {} suspended for low memory ({}): its frames stay 640x480 until the end of the movie", v, why));
    }
}

/// A buffer of `n` bytes for a frame: from the pool if there is one, otherwise allocated without aborting if memory is missing.
fn frame_vec(n: usize) -> Option<Vec<u8>> {
    if let Some(v) = FRAME_POOL.lock().ok().and_then(|mut p| p.iter().position(|b| b.len() == n).map(|i| p.swap_remove(i))) {
        return Some(v);
    }
    let mut v: Vec<u8> = Vec::new();
    v.try_reserve_exact(n).ok()?;
    v.resize(n, 0);
    Some(v)
}
/// Returns expired movie frame buffers to the pool (keeping at most 1) when no longer referenced.
fn frame_recycle(a: Arc<Vec<u8>>) {
    if let Ok(v) = Arc::try_unwrap(a) {
        if let Ok(mut p) = FRAME_POOL.lock() {
            if p.len() < 1 {
                p.push(v);
            }
        }
    }
}

/// Telemetry: a `mem:` line every 10 s (also with a large video, before every 1 s) and the guard every 2 s (before 1 s). From the swap_hook.
fn mem_tick() {
    let epoch = *MEM_EPOCH.get_or_init(std::time::Instant::now);
    let now = epoch.elapsed().as_millis() as u64;
    if now < MEM_TICK_MS.load(Relaxed) + crate::snm::MEM_GUARD_MS {
        return;
    }
    MEM_TICK_MS.store(now, Relaxed);
    mem_guard("periodic check", 500);
    sprite_idle_drop(SPRITE_IDLE_MS);
    let big = SNM_BIG.load(Relaxed);
    if now < MEM_LINE_MS.load(Relaxed) + crate::snm::mem_line_ms(big) {
        return;
    }
    MEM_LINE_MS.store(now, Relaxed);
    let (free, largest, total, threads) = mem_numbers();
    let (commit, peak) = commit_mb();
    let jobs = JOBS.lock().map(|j| j.len()).unwrap_or(0);
    let cache = HD_CACHE.lock().map(|c| c.len()).unwrap_or(0);
    let (vid, fr) = SNM_PLAY.lock().ok().and_then(|g| g.as_ref().map(|p| (p.video.clone(), p.frames.len()))).unwrap_or_else(|| ("-".into(), 0));
    let pool = FRAME_POOL.lock().map(|p| p.len()).unwrap_or(0);
    log_verbose(&format!(
        "mem: free {} MB of {} MB, largest block {} MB, threads {}, private commit {} MB (peak {} MB) | PNGs waiting {}, HD cache {}, video {} ({} frames, pool {}), big video {} | guard: {} releases, {} critical, {} movies suspended | frame {}",
        free, total, largest, threads, commit, peak, jobs, cache, vid, fr, pool, big, MEM_SHED_N.load(Relaxed), MEM_CRIT_N.load(Relaxed), MEM_VIDEO_STOPS.load(Relaxed), FRAME.load(Relaxed)
    ));
}

/// Background memory thread state: 0 = not started, 1 = running, 2 = failed (fallback to per-frame check).
static MEM_THREAD: AtomicU32 = AtomicU32::new(0);
fn mem_thread_ensure() -> bool {
    match MEM_THREAD.load(Relaxed) {
        1 => return true,
        2 => return false,
        _ => {}
    }
    if MEM_THREAD.compare_exchange(0, 1, Relaxed, Relaxed).is_err() {
        return MEM_THREAD.load(Relaxed) == 1;
    }
    match std::thread::Builder::new().name("retrorbis-mem".into()).stack_size(256 * 1024).spawn(mem_thread_loop) {
        Ok(_) => {
            log("mem: address-space telemetry and guard active on background thread (250 ms interval, 100 ms during HD video)");
            true
        }
        Err(e) => {
            MEM_THREAD.store(2, Relaxed);
            log(&format!("mem: retrorbis-mem thread not started ({}): the check stays in the frame as before", e));
            false
        }
    }
}
fn mem_thread_loop() {
    loop {
        let _ = catch_unwind(AssertUnwindSafe(|| mem_tick()));
        let big = SNM_BIG.load(Relaxed);
        if big {
            // Compute fresh sample outside the lock so per-frame mem_guard hits the warm cache.
            let (f, l, _, _) = mem_numbers_x(false);
            if let Ok(mut g) = MEM_CHK.lock() {
                *g = (Some(std::time::Instant::now()), f, l);
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(if big { 100 } else { 250 }));
    }
}

// ---- a failed Rust allocation aborts the process without an exception (abort): we write it to the log first.
struct LogAlloc;
static ALLOC_FAIL_LOGGED: AtomicU32 = AtomicU32::new(0);
#[cold]
fn alloc_failed(size: usize) {
    if ALLOC_FAIL_LOGGED.fetch_add(1, Relaxed) < 3 {
        let (free, largest, total, threads) = mem_numbers();
        rlog(format_args!("OUT OF MEMORY: allocation of {} bytes ({} MB) failed; free address space {} MB of {} MB, largest free block {} MB, threads {}. The process is about to close.", size, size >> 20, free, total, largest, threads));
    }
}
unsafe impl std::alloc::GlobalAlloc for LogAlloc {
    unsafe fn alloc(&self, l: std::alloc::Layout) -> *mut u8 {
        let p = std::alloc::System.alloc(l);
        if p.is_null() {
            alloc_failed(l.size());
        }
        p
    }
    unsafe fn alloc_zeroed(&self, l: std::alloc::Layout) -> *mut u8 {
        let p = std::alloc::System.alloc_zeroed(l);
        if p.is_null() {
            alloc_failed(l.size());
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: std::alloc::Layout) {
        std::alloc::System.dealloc(p, l)
    }
    unsafe fn realloc(&self, p: *mut u8, l: std::alloc::Layout, n: usize) -> *mut u8 {
        let q = std::alloc::System.realloc(p, l, n);
        if q.is_null() {
            alloc_failed(n);
        }
        q
    }
}
#[global_allocator]
static GLOBAL_ALLOC: LogAlloc = LogAlloc;

unsafe fn fault_module_info(addr: usize, buf: &mut [u8; 260]) -> (&str, usize, usize) {
    let mut hmod: Handle = std::ptr::null_mut();
    // GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS (0x4) | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT (0x2)
    if addr != 0 && GetModuleHandleExA(0x6, addr as *const c_void, &mut hmod) != 0 && !hmod.is_null() {
        let base = hmod as usize;
        let n = GetModuleFileNameA(hmod, buf.as_mut_ptr(), buf.len() as u32) as usize;
        let full = std::str::from_utf8(&buf[..n.min(buf.len())]).unwrap_or("?");
        let name = full.rsplit('\\').next().unwrap_or(full);
        return (name, base, addr.saturating_sub(base));
    }
    ("?", 0, 0)
}

unsafe fn fault_regs_x86(ctx: *mut c_void) -> (u32, u32, u32) {
    if ctx.is_null() {
        return (0, 0, 0);
    }
    // Standard 32-bit x86 Win32 CONTEXT offsets: Ebp=0xB4, Eip=0xB8, Esp=0xC4.
    let p = ctx as *const u8;
    let ebp = std::ptr::read_unaligned(p.add(0xB4) as *const u32);
    let eip = std::ptr::read_unaligned(p.add(0xB8) as *const u32);
    let esp = std::ptr::read_unaligned(p.add(0xC4) as *const u32);
    (eip, esp, ebp)
}

unsafe extern "system" fn unhandled(p: *mut ExcPtrs) -> i32 {
    let rec = if p.is_null() { std::ptr::null_mut() } else { (*p).rec };
    let ctx = if p.is_null() { std::ptr::null_mut() } else { (*p).ctx };
    let (code, addr) = if rec.is_null() { (0, 0) } else { ((*rec).code, (*rec).addr as usize) };
    let mut mbuf = [0u8; 260];
    let (mname, mbase, rva) = fault_module_info(addr, &mut mbuf);
    let (eip, esp, ebp) = fault_regs_x86(ctx);
    let (free, largest, _, threads) = mem_numbers();
    rlog(format_args!("UNHANDLED EXCEPTION code={:#010x} address={:#x} ({}+{:#x}, base={:#x}) eip={:#x} esp={:#x} ebp={:#x}; free space {} MB, largest block {} MB, threads {}", code, addr, mname, rva, mbase, eip, esp, ebp, free, largest, threads));
    0
}

#[repr(C)]
struct ExcRecord {
    code: u32,
    flags: u32,
    next: *mut ExcRecord,
    addr: *mut c_void,
    nparams: u32,
    params: [usize; 15],
}
#[repr(C)]
struct ExcPtrs {
    rec: *mut ExcRecord,
    ctx: *mut c_void,
}

// ---------------------------------------------------------------- global been
struct State {
    cfg: Config,
    dir: String,
    index: OnceLock<ModIndex>,
    bg: BgTable,
    shnames: BTreeMap<String, String>,
}
static STATE: OnceLock<State> = OnceLock::new();
// ---- overlay: runtime switches, initialized from TOML values
static T_HD_IMAGES: AtomicBool = AtomicBool::new(false);
static T_SHADER_FIX: AtomicBool = AtomicBool::new(false);
static T_SAMPLER_FIX: AtomicBool = AtomicBool::new(false);
static T_GL_TRACE: AtomicBool = AtomicBool::new(false);
/// A/B comparison toggle: true shows the original 640x480 background.
static AB_ORIG: AtomicBool = AtomicBool::new(false);
static AB_ON: AtomicBool = AtomicBool::new(false);
static AB_KEY: AtomicU32 = AtomicU32::new(0x7A);
static AB_PREV: AtomicBool = AtomicBool::new(false);
static AB_FNS: [AtomicUsize; 3] = [const { AtomicUsize::new(0) }; 3];
/// last .snm movie opened (for the log of unknown frame sequences)
static LAST_SNM: Mutex<String> = Mutex::new(String::new());
/// Current streak of unknown 640x480 frames: (start_frame, count, tex_id, first_md5).
static UNK: Mutex<Option<(std::time::Instant, u32, u32, String)>> = Mutex::new(None);
static DRAWN: Mutex<String> = Mutex::new(String::new());
static DRAWN_FRAME: AtomicU32 = AtomicU32::new(0);
static REUSE_SKIPS: AtomicU32 = AtomicU32::new(0);
static ORIG_GENMIP: AtomicUsize = AtomicUsize::new(0);
/// Last seen 640x480 background stem and status (0=none, 1=HD, 2=missing, 3=HD off, 4=unlisted).
static ROOM: Mutex<(String, i32)> = Mutex::new((String::new(), 0));
static REPL_SET: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());
static ORIG_OPEN: AtomicUsize = AtomicUsize::new(0);
static ORIG_TEX: AtomicUsize = AtomicUsize::new(0);
static ORIG_SUB: AtomicUsize = AtomicUsize::new(0);
static OPEN_LOGGED: AtomicU32 = AtomicU32::new(0);
/// Last opened .bm stem (type 1); .zbm depth files do not overwrite this.
static LAST: Mutex<(String, u8)> = Mutex::new((String::new(), 0));
static SEEN: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());
type DecodeJob = JoinHandle<Result<png::Image, String>>;
static JOBS: Mutex<BTreeMap<String, (DecodeJob, std::time::Instant)>> = Mutex::new(BTreeMap::new());
/// at most 2 PNG decodes together (before 3-7 in parallel at every room change, ~47 MB each)
const DEC_MAX_PAR: u32 = 2;
/// Max wait time for prefetching neighbor PNGs while a large HD video is open.
const DEC_BIG_HOLD_MS: u128 = 30_000;
static DEC_RUNNING: AtomicU32 = AtomicU32::new(0);
/// Background stem currently requested by the engine (bypasses prefetch queue).
static DEC_WANTED: Mutex<String> = Mutex::new(String::new());
/// Discard prefetched PNGs that remain unused past this timeout to prevent memory buildup.
/// in the log of the crash 11-17 backgrounds = 216-334 MB fermi)
const JOB_TTL_MS: u128 = 8000;
static LAST_BURST: Mutex<Option<std::time::Instant>> = Mutex::new(None);

/// Evicts stale prefetched PNGs (finished worker threads only) and returns the evicted count.
fn jobs_evict() -> usize {
    jobs_evict_aged(JOB_TTL_MS, false)
}

/// as jobs_evict with a minimum age to choose (the memory guard uses 0-1000 ms).
fn jobs_evict_aged(min_age_ms: u128, quiet: bool) -> usize {
    let old: Vec<(String, DecodeJob)> = {
        let Ok(mut j) = JOBS.lock() else { return 0 };
        // min_age_ms 0 = all finished PNGs, any age (the age counts from the thread start, not from the end)
        let keys: Vec<String> = j.iter().filter(|(_, (h, t))| h.is_finished() && (min_age_ms == 0 || t.elapsed().as_millis() > min_age_ms)).map(|(k, _)| k.clone()).collect();
        keys.into_iter().filter_map(|k| j.remove(&k).map(|(h, _)| (k, h))).collect()
    };
    let n = old.len();
    if n > 0 {
        let names: Vec<String> = old.iter().map(|(k, _)| k.clone()).collect();
        for (_, h) in old {
            drop(h.join()); // frees i 20 MB outside from the lock
        }
        if !quiet {
            log_verbose(&format!("hd: released {} decoded PNGs never used ({})", n, names.join(",")));
        }
    }
    n
}

// ---- raw log via WinAPI (CreateFileW/WriteFile), without std::fs, without heap: each line opens, writes, and closes
static mut LOG_PATH: [u16; 600] = [0; 600];
static mut TEMP_PATH: [u16; 600] = [0; 600];
static EXC_LOGGED: AtomicU32 = AtomicU32::new(0);

struct LineBuf {
    b: [u8; 1024],
    n: usize,
}
impl std::fmt::Write for LineBuf {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        for &c in s.as_bytes() {
            if self.n < 1023 {
                self.b[self.n] = c;
                self.n += 1;
            }
        }
        Ok(())
    }
}

/// Total time spent writing logs across all threads since the last swap (for hitch diagnostics).
static HITCH_LOG_US: AtomicU64 = AtomicU64::new(0);
fn raw_append(data: &[u8]) {
    let t0 = qpc_us();
    raw_append_inner(data);
    HITCH_LOG_US.fetch_add(qpc_us().saturating_sub(t0), Relaxed);
}

/// Writes multiple log lines in a single file open/close batch.
fn log_block(lines: &[String]) {
    let mut t = SystemTime { y: 0, mo: 0, dow: 0, d: 0, h: 0, mi: 0, s: 0, ms: 0 };
    unsafe { GetLocalTime(&mut t) };
    let pre = format!("[{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03} t{}] ", t.y, t.mo, t.d, t.h, t.mi, t.s, t.ms, unsafe { GetCurrentThreadId() });
    let mut b: Vec<u8> = Vec::with_capacity(lines.len() * 160);
    for l in lines {
        b.extend_from_slice(pre.as_bytes());
        b.extend_from_slice(l.as_bytes());
        b.push(b'\n');
    }
    if !b.is_empty() {
        raw_append(&b);
    }
}

fn raw_append_inner(data: &[u8]) {
    unsafe {
        let paths = [std::ptr::addr_of!(LOG_PATH) as *const u16, std::ptr::addr_of!(TEMP_PATH) as *const u16];
        for p in paths {
            if *p == 0 {
                continue;
            }
            // FILE_APPEND_DATA, share read|write, OPEN_ALWAYS, FILE_ATTRIBUTE_NORMAL
            let h = CreateFileW(p, 0x4, 3, std::ptr::null_mut(), 4, 0x80, std::ptr::null_mut());
            if h as isize == -1 {
                continue;
            }
            let mut w = 0u32;
            let ok = WriteFile(h, data.as_ptr(), data.len() as u32, &mut w, std::ptr::null_mut());
            CloseHandle(h);
            if ok != 0 {
                return;
            }
        }
    }
}

fn rlog(args: std::fmt::Arguments) {
    use std::fmt::Write as _;
    let mut t = SystemTime { y: 0, mo: 0, dow: 0, d: 0, h: 0, mi: 0, s: 0, ms: 0 };
    unsafe { GetLocalTime(&mut t) };
    let mut b = LineBuf { b: [0; 1024], n: 0 };
    let _ = write!(b, "[{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03} t{}] ", t.y, t.mo, t.d, t.h, t.mi, t.s, t.ms, unsafe { GetCurrentThreadId() });
    let _ = b.write_fmt(args);
    if b.n < 1023 {
        b.b[b.n] = b'\n';
        b.n += 1;
    }
    raw_append(&b.b[..b.n]);
}

/// Verbose per-texture / per-animation / diagnostic logging: ON by default in Debug builds
/// (--features dev-tools), OFF by default in Release builds unless diag/diag_wide/diag_scene is enabled in TOML.
pub(super) static LOG_VERBOSE: AtomicBool = AtomicBool::new(false);

fn log(msg: &str) {
    rlog(format_args!("{}", msg));
}

fn log_verbose(msg: &str) {
    if LOG_VERBOSE.load(Relaxed) {
        log(msg);
    }
}

/// log paths: <game folder>\RetrOrbis\grim\logs\retrorbis_grim.log (folders created on demand) and, as fallback, %TEMP%\retrorbis_grim.log.
unsafe fn set_log_paths(hinst: Handle) {
    unsafe fn append(buf: *mut u16, at: usize, text: &str) -> usize {
        let mut k = 0;
        for c in text.encode_utf16() {
            *buf.add(at + k) = c;
            k += 1;
        }
        *buf.add(at + k) = 0;
        at + k
    }
    let lp = std::ptr::addr_of_mut!(LOG_PATH) as *mut u16;
    let n = GetModuleFileNameW(hinst, lp, 520) as usize;
    if n > 0 && n < 520 {
        let mut i = n;
        while i > 0 && *lp.add(i - 1) != b'\\' as u16 {
            i -= 1;
        }
        // i = end of the folder part, including the trailing backslash
        let mut end = i;
        for sub in ["RetrOrbis", "grim", "logs"] {
            if end > i {
                end = append(lp, end, "\\");
            }
            end = append(lp, end, sub);
            CreateDirectoryW(lp, std::ptr::null_mut());
        }
        append(lp, end, "\\retrorbis_grim.log");
    } else {
        *lp = 0;
    }
    let tp = std::ptr::addr_of_mut!(TEMP_PATH) as *mut u16;
    let m = GetTempPathW(560, tp) as usize;
    if m > 0 && m < 560 {
        append(tp, m, "retrorbis_grim.log");
    } else {
        *tp = 0;
    }
}

unsafe extern "system" fn veh(p: *mut ExcPtrs) -> i32 {
    let rec = (*p).rec;
    if !rec.is_null() {
        let code = (*rec).code;
        // Log only fatal/error NTSTATUS codes (0xC...), skipping C++/debug exceptions.
        if code & 0xF000_0000 == 0xC000_0000 && EXC_LOGGED.fetch_add(1, Relaxed) < 12 {
            let addr = (*rec).addr as usize;
            let mut mbuf = [0u8; 260];
            let (mname, mbase, rva) = fault_module_info(addr, &mut mbuf);
            let (eip, esp, ebp) = fault_regs_x86((*p).ctx);
            rlog(format_args!("EXCEPTION code={:#010x} address={:#x} ({}+{:#x}, base={:#x}) eip={:#x} esp={:#x} ebp={:#x} info0={:#x} info1={:#x}", code, addr, mname, rva, mbase, eip, esp, ebp, (*rec).params[0], (*rec).params[1]));
        }
    }
    0 // EXCEPTION_CONTINUE_SEARCH
}

fn cstr_path(s: &str) -> Option<CString> {
    CString::new(s).ok()
}
fn exists(p: &str) -> bool {
    match cstr_path(p) {
        Some(c) => unsafe { GetFileAttributesA(c.as_ptr()) != 0xFFFF_FFFF },
        None => false,
    }
}
fn module_path(m: Handle) -> String {
    let mut buf = [0u8; 520];
    let n = unsafe { GetModuleFileNameA(m, buf.as_mut_ptr(), 520) } as usize;
    String::from_utf8_lossy(&buf[..n.min(520)]).to_string()
}


mod hooks;
mod textures;
mod movies;
mod gl_hooks;
mod overlay;
mod scene;
#[cfg_attr(not(feature = "dev-tools"), allow(dead_code))]
mod probes;

#[allow(unused_imports)]
use hooks::*;
#[allow(unused_imports)]
use textures::*;
#[allow(unused_imports)]
use movies::*;
#[allow(unused_imports)]
use gl_hooks::*;
#[allow(unused_imports)]
use overlay::*;
#[allow(unused_imports)]
use scene::*;
#[allow(unused_imports)]
use probes::*;

// ---------------------------------------------------------------- startup
// ---------------------------------------------------------------- early wglGetProcAddress hook
/// where the early wglGetProcAddress hook was installed: 0 = not yet, 1 = DllMain, 2 = start of the startup thread.
static WGP_EARLY_WHERE: AtomicU32 = AtomicU32::new(0);
/// the early hook was undone by the startup thread because the config does not use the draw hooks.
static WGP_EARLY_UNDONE: AtomicBool = AtomicBool::new(false);
static GL_WARN_DONE: AtomicBool = AtomicBool::new(false);

fn toml_bool_early(text: &str, key: &str, default: bool) -> bool {
    let mut v = default;
    for line in text.lines() {
        let l = line.trim();
        if l.starts_with('#') {
            continue;
        }
        let Some((k, val)) = l.split_once('=') else { continue };
        if k.trim() != key {
            continue;
        }
        let val = val.split('#').next().unwrap_or("").trim().trim_matches('"').to_ascii_lowercase();
        v = match val.as_str() {
            "true" | "1" | "yes" | "on" | "si" => true,
            "false" | "0" | "no" | "off" => false,
            _ => v,
        };
    }
    v
}

/// hooks the exe IAT slot of wglGetProcAddress before the game can resolve its GL extension functions
/// (shader, draw and framebuffer hooks). Called in DllMain (DLL_PROCESS_ATTACH) and again as the first step of the
/// startup thread. Loader-lock safe: only already-loaded modules (GetModuleHandleA, never LoadLibrary), no waits,
/// no threads, small allocations only. Same guards as the startup thread: GrimFandango.exe, no retrorbis-grim-loader.disabled,
/// no other loader, enabled, observe or hd_images, gl_trace (or wide, which turns gl_trace on). Idempotent.
unsafe fn hook_wgl_early(hinst: Handle, where_: u32) {
    if ORIG_WGP.load(Relaxed) != 0 || WGP_EARLY_UNDONE.load(Relaxed) {
        return;
    }
    let exe_h = GetModuleHandleA(std::ptr::null());
    if exe_h.is_null() {
        return;
    }
    let exe_path = module_path(exe_h);
    if exe_path.rsplit('\\').next().unwrap_or("").to_lowercase() != "grimfandango.exe" {
        return;
    }
    let dll = module_path(hinst);
    let dir = dll.rsplit_once('\\').map(|x| x.0.to_string()).unwrap_or_default();
    if exists(&format!("{}\\retrorbis-grim-loader.disabled", dir)) || exists(&format!("{}\\grimmod.toml", dir)) || exists(&format!("{}\\GrimMod.toml", dir)) {
        return;
    }
    let text = crate::paths::read_config(&dir);   // RetrOrbis\grim\config.toml, else legacy retrorbis_grim.toml
    let wide = toml_bool_early(&text, "wide", false);
    if !toml_bool_early(&text, "enabled", true)
        || !(toml_bool_early(&text, "observe", true) || toml_bool_early(&text, "hd_images", false))
        || !(toml_bool_early(&text, "gl_trace", true) || wide)
    {
        return;
    }
    let gl = GetModuleHandleA(b"opengl32.dll\0".as_ptr() as *const c_char);
    if gl.is_null() {
        return; // opengl32.dll not loaded yet: nothing can have resolved GL extensions yet either
    }
    let real = GetProcAddress(gl, b"wglGetProcAddress\0".as_ptr() as *const c_char) as usize;
    if real == 0 {
        return;
    }
    let base = exe_h as usize;
    let head = std::slice::from_raw_parts(base as *const u8, 0x1000);
    let Ok(pe_info) = pe::parse(head) else { return };
    let mem = std::slice::from_raw_parts(base as *const u8, pe_info.size_of_image as usize);
    let Some(rva) = pe::find_import_slot(mem, &pe_info, true, "opengl32.dll", "wglGetProcAddress") else { return };
    let slot = (base + rva as usize) as *mut usize;
    let hook = wgl_get_proc_hook as *const () as usize;
    let cur = *slot;
    if cur == hook {
        return;
    }
    if cur != real {
        log(&format!("gl: early wglGetProcAddress hook: IAT slot {:#x} differs from GetProcAddress {:#x}: not modifying", cur, real));
        return;
    }
    if let Some(old) = patch_iat(slot, hook) {
        ORIG_WGP.store(old, Relaxed);
        WGP_EARLY_WHERE.store(where_, Relaxed);
        log(if where_ == 1 { "gl: wglGetProcAddress hooked early in DllMain (before the game can resolve GL extensions)" } else { "gl: wglGetProcAddress hooked early at the start of the startup thread" });
    }
}

/// after the config is read, undo the early hook when this configuration does not hook wglGetProcAddress
/// (same conditions as the IAT list of the startup thread). Only if the slot still holds our hook.
unsafe fn unhook_wgl_early_if_unused(cfg: &Config, base: usize, mem: &[u8], pe_info: &pe::Pe) {
    if WGP_EARLY_WHERE.load(Relaxed) == 0 || ORIG_WGP.load(Relaxed) == 0 {
        return;
    }
    if cfg.enabled && (cfg.observe || cfg.hd_images) && cfg.gl_trace {
        return;
    }
    if let Some(rva) = pe::find_import_slot(mem, pe_info, true, "opengl32.dll", "wglGetProcAddress") {
        let slot = (base + rva as usize) as *mut usize;
        if *slot == wgl_get_proc_hook as *const () as usize && patch_iat(slot, ORIG_WGP.load(Relaxed)).is_some() {
            ORIG_WGP.store(0, Relaxed);
            WGP_EARLY_UNDONE.store(true, Relaxed);
            log("gl: early wglGetProcAddress hook removed: this configuration does not use the GL draw hooks");
        }
    }
}

/// at the first swap, warn if the game never went through our wglGetProcAddress hook.
fn gl_wrapper_warning() {
    if GL_WARN_DONE.swap(true, Relaxed) || !T_GL_TRACE.load(Relaxed) {
        return;
    }
    let any = [&ORIG_SHSRC, &ORIG_COMPILE, &ORIG_ATTACH, &ORIG_USEPROG, &ORIG_BINDFBO, &ORIG_ACTTEX, &ORIG_DRAWEL, &ORIG_DRAWARR, &ORIG_DRAWRANGE, &ORIG_DRAWBV]
        .iter()
        .any(|o| o.load(Relaxed) != 0);
    if !any {
        log("gl: WARNING no GL wrapper installed by first swap: the game resolved its GL functions before our wglGetProcAddress hook; shader, draw, Z, 16:9 and effects passes may not run");
    }
}

fn init(hinst: Handle) {
    // first step, before the tables and the material archives (no-op if DllMain already hooked it)
    let _ = catch_unwind(AssertUnwindSafe(|| unsafe { hook_wgl_early(hinst, 2) }));
    let dll = module_path(hinst);
    let dir = dll.rsplit_once('\\').map(|x| x.0.to_string()).unwrap_or_default();
    log(&format!("phase 4: startup thread running, retrorbis-grim-loader {}; DLL: {}", crate::VERSION, dll));
    // a panic in one of our threads ends up in the log with file and line
    std::panic::set_hook(Box::new(|i| {
        let loc = i.location().map(|l| (l.file(), l.line())).unwrap_or(("?", 0));
        let msg = i.payload().downcast_ref::<&str>().copied().or_else(|| i.payload().downcast_ref::<String>().map(|s| s.as_str())).unwrap_or("?");
        rlog(format_args!("PANIC in {}:{}: {}", loc.0, loc.1, msg));
    }));
    diag("startup");
    if exists(&format!("{}\\retrorbis-grim-loader.disabled", dir)) {
        log("disabled by the retrorbis-grim-loader.disabled file: proxy only, no hooks");
        return;
    }
    let cfg_text = crate::paths::read_config(&dir);   // RetrOrbis\grim\config.toml, else legacy retrorbis_grim.toml
    let (mut cfg, warns) = Config::parse(&cfg_text);
    for w in warns {
        log(&format!("config: {}", w));
    }
    if let Some(kb_text) = crate::paths::read_keybinds(&dir) {
        let (kb_n, kb_warns) = cfg.apply_keybinds(&kb_text);
        for w in kb_warns {
            log(&format!("keybinds: {}", w));
        }
        log(&format!("keybinds: loaded overrides from keybinds.toml ({} key{})", kb_n, if kb_n == 1 { "" } else { "s" }));
    }
    if cfg.wide && !cfg.gl_trace {
        cfg.gl_trace = true;
        log("config: wide = true needs gl_trace: turned on automatically");
    }
    log(&format!("config: enabled={} observe={} hd_images={} allow_unknown_exe={} hd_mipmaps={} hd_target_height={}", cfg.enabled, cfg.observe, cfg.hd_images, cfg.allow_unknown_exe, cfg.hd_mipmaps, cfg.hd_target_height));
    if !cfg.enabled {
        log("enabled=false: proxy only, no hooks");
        return;
    }
    if exists(&format!("{}\\grimmod.toml", dir)) || exists(&format!("{}\\GrimMod.toml", dir)) {
        log("CONFLICT: another loader found (grimmod.toml) in the same folder: no hooks");
        return;
    }
    log("phase 5: config read, checking the exe");
    let exe_h = unsafe { GetModuleHandleA(std::ptr::null()) };
    let exe_path = module_path(exe_h);
    let exe_name = exe_path.rsplit('\\').next().unwrap_or("").to_lowercase();
    if exe_name != "grimfandango.exe" {
        log(&format!("process '{}' is not GrimFandango.exe: no hooks", exe_name));
        return;
    }
    let exe_bytes = match std::fs::read(&exe_path) {
        Ok(b) => b,
        Err(e) => {
            log(&format!("reading the exe failed ({}): no hooks", e));
            return;
        }
    };
    let md5 = crate::md5_of(&exe_bytes);
    let known = crate::KNOWN_EXE.iter().any(|(m, n)| *m == md5 && *n == exe_bytes.len() as u64);
    log(&format!("exe: {} byte, md5 {} ({})", exe_bytes.len(), md5, if known { "known version" } else { "version NOT known" }));
    if !known && !cfg.allow_unknown_exe {
        log("exe differs from the known one: no hooks (allow_unknown_exe=false)");
        return;
    }
    drop(exe_bytes);
    log("phase 6: exe signature ok, scanning patterns");
    // In-memory PE image
    let base = exe_h as usize;
    let head = unsafe { std::slice::from_raw_parts(base as *const u8, 0x1000) };
    let pe_info = match pe::parse(head) {
        Ok(p) => p,
        Err(e) => {
            log(&format!("in-memory PE not readable: {}", e));
            return;
        }
    };
    let mem = unsafe { std::slice::from_raw_parts(base as *const u8, pe_info.size_of_image as usize) };
    unsafe { unhook_wgl_early_if_unused(&cfg, base, mem, &pe_info) };
    let pat = pattern::Pattern::parse(crate::OPEN_FILE_PATTERN).expect("pattern");
    let mut found: Vec<usize> = Vec::new();
    for s in pe_info.sections.iter().filter(|s| s.exec) {
        let (a, b) = (s.va as usize, (s.va + s.vsize) as usize);
        for off in pattern::find_all(&mem[a..b.min(mem.len())], &pat) {
            found.push(a + off);
        }
    }
    let bg = BgTable::parse(&std::fs::read_to_string(crate::paths::data_file(&dir, "retrorbis_grim-bg.tsv")).unwrap_or_default());
    log(&format!("background table (retrorbis_grim-bg.tsv): {} fingerprints, {} aliases with 640 zone", bg.len(), bg.zone_rows()));
    let mut shnames: BTreeMap<String, String> = BTreeMap::new();
    for l in std::fs::read_to_string(crate::paths::data_file(&dir, "retrorbis_grim-shaders.tsv")).unwrap_or_default().lines() {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() >= 3 && f[1].len() == 32 {
            shnames.insert(f[1].to_lowercase(), f[0].to_string());
            shnames.insert(f[2].to_lowercase(), f[0].to_string());
        }
    }
    log(&format!("shader table (retrorbis_grim-shaders.tsv): {} names", shnames.len() / 2));
    let mut at = crate::anim::AnimTables::default();
    at.parse_frames(&std::fs::read_to_string(crate::paths::data_file(&dir, "retrorbis_grim-anim.tsv")).unwrap_or_default());
    at.parse_composites(&std::fs::read_to_string(crate::paths::data_file(&dir, "retrorbis_grim-anim-md5.tsv")).unwrap_or_default());
    let anim_ok = cfg.anim_hd && !at.bms.is_empty() && cfg.hd_target_height == 0;
    log(&format!(
        "HD animations: anim_hd={} -> {} (multi-image .bm in table {}, known composites {} distinct ({} lines){})",
        cfg.anim_hd,
        if anim_ok { "ON" } else { "off" },
        at.bms.len(),
        at.comp.len(),
        at.comp_rows,
        if cfg.hd_target_height != 0 { "; needs hd_target_height = 0 (HD frames at 4x)" } else { "" }
    ));
    ANIM_ON.store(anim_ok, Relaxed);
    let _ = ANIM_T.set(at);
    // standalone HD sprite (pipe of mo_0_ddtws)
    let spr_t = crate::sprite::SpriteTable::parse(&std::fs::read_to_string(crate::paths::data_file(&dir, "retrorbis_grim-sprite.tsv")).unwrap_or_default());
    let spr_ok = anim_ok && cfg.hd_images && !spr_t.is_empty();
    log(&format!(
        "HD sprites: {} (table retrorbis_grim-sprite.tsv: {} md5, {} sprites [{}], lines discarded {}; follows anim_hd and hd_images; soft edge in the shader, frames kept 30 s, preload on entering the zone)",
        if spr_ok { "ON" } else { "off" },
        spr_t.len(),
        spr_t.sets.len(),
        spr_t.sets.iter().map(|s| format!("{} {}x{} x{}", s.bm, s.w, s.h, s.count)).collect::<Vec<_>>().join(", "),
        spr_t.bad
    ));
    SPRITE_ON.store(spr_ok, Relaxed);
    log("film diag: logging movie open/texture/draw state (no visual changes)");
    let _ = SPRITE_T.set(spr_t);
    // HD .snm movies
    let snm_t = crate::snm::SnmTable::parse(&std::fs::read_to_string(crate::paths::data_file(&dir, "retrorbis_grim-snm.tsv")).unwrap_or_default());
    let mf = if cfg.snm_hd && !snm_t.is_empty() && cfg.hd_images { unsafe { retrorbis_mf_init() } } else { 0 };
    let snm_ok = cfg.snm_hd && cfg.hd_images && !snm_t.is_empty() && mf == 1;
    log(&format!(
        "HD movies: snm_hd={} -> {} (table retrorbis_grim-snm.tsv: {} distinct md5 ({} lines), {} videos; Media Foundation: {}); md5 of every sequence in the log: {}",
        cfg.snm_hd,
        if snm_ok { "ON" } else { "off" },
        snm_t.len(),
        snm_t.rows,
        snm_t.videos.len(),
        match mf { 1 => "ready", 0 => "not tried", -1 => "mfplat/mfreadwrite missing", -2 => "functions missing", _ => "MFStartup failed" },
        if cfg.snm_log_all && cfg.observe { "yes (snm_log_all = true)" } else { "no" }
    ));
    SNM_ON.store(snm_ok, Relaxed);
    SNM_LOG_ALL.store(cfg.snm_log_all && cfg.observe, Relaxed);
    let snm_dump_on = cfg!(feature = "dev-tools") && cfg.snm_dump_unknown && cfg.snm_log_all && cfg.observe;
    SNM_DUMP.store(snm_dump_on, Relaxed);
    if snm_dump_on {
        log(&format!("snm: unknown frames saved to RetrOrbis\\grim\\dumps\\snm\\ (snm_dump_unknown, max {})", SNM_DUMP_MAX));
    }
    let _ = SNM_T.set(snm_t);
    T_HD_IMAGES.store(cfg.hd_images, Relaxed);
    T_SHADER_FIX.store(cfg.hd_shader_fix, Relaxed);
    T_SAMPLER_FIX.store(cfg.hd_sampler_fix, Relaxed);
    T_GL_TRACE.store(cfg.gl_trace, Relaxed);
    T_DIAG.store(cfg.diag, Relaxed);
    T_WDIAG.store(cfg.diag_wide, Relaxed);
    T_SDIAG.store(cfg!(feature = "dev-tools") && cfg.diag_scene && cfg.diag && cfg.gl_trace, Relaxed);
    let verbose_log = cfg!(feature = "dev-tools") || cfg.diag || cfg.diag_wide || cfg.diag_scene;
    LOG_VERBOSE.store(verbose_log, Relaxed);
    log(&format!(
        "logging: {} ({})",
        if verbose_log { "verbose" } else { "minimal" },
        if cfg!(feature = "dev-tools") { "debug build" } else if verbose_log { "release build, diag enabled" } else { "release build" }
    ));
    // Teleport probe is only enabled when dev-tools and teleport_probe = true (off by default).
    TP_ON.store(cfg!(feature = "dev-tools") && cfg.teleport_probe, Relaxed);
    #[cfg(feature = "dev-tools")]
    if cfg.teleport_probe {
        log(&format!("teleport: probe and tour active (teleport_probe = true): mini-probe {} + {} entries, tour over {} backgrounds (End = stop); commands via SDL_PollEvent every {} ms; DO NOT SAVE", crate::teleport::MINI_N, crate::teleport::DESTS.len() - crate::teleport::MINI_N, crate::tour_list::BGS.len(), crate::teleport::MIN_GAP_MS));
        if !(cfg.diag_scene && cfg.diag && cfg.gl_trace) {
            log("teleport: WARNING: without diag_scene + diag + gl_trace the tour captures have no _mask16/_cov");
        }
    }
    T_HD_DEPTH.store(cfg.hd_depth, Relaxed);
    ZF_PATCH_ON.store(cfg.hd_depth && cfg.gl_trace, Relaxed);
    ZF_SOGLIA.store(cfg.hd_depth_soglia.to_bits(), Relaxed);
    log(&format!("diag: {} (diag key; requires gl_trace = true for FBO, draws and samplers)", if cfg.diag { "ON" } else { "off" }));
    log(&format!("diag 16:9: {} (diag_wide key; log only)", if cfg.diag_wide { "ON" } else { "off" }));
    log(&format!("scene diag: {} (diag_scene key{}; log only)", if T_SDIAG.load(Relaxed) { "ON" } else { "off" }, if cfg.diag_scene && !(cfg.diag && cfg.gl_trace) { ": IGNORED because diag = true and gl_trace = true are also needed" } else { "" }));
    // F8 = PNG screenshot; the diag capture has a key only if capture_key is different (default "none": button in F10)
    let shot_vk = crate::overlay::key_vk(&cfg.screenshot_key).unwrap_or(0);
    let cap_vk = crate::overlay::key_vk(&cfg.capture_key).unwrap_or(0);
    SHOT_VK.store(shot_vk, Relaxed);
    CAPTURE_VK.store(if cap_vk == shot_vk { 0 } else { cap_vk }, Relaxed);
    WELCOME_ON.store(cfg.welcome_on_start, Relaxed);
    log(&format!(
        "screenshot: key {} (screenshot_key) -> PNG in RetrOrbis\\grim\\screenshots\\; diag capture {}; welcome at startup {}",
        if shot_vk != 0 { cfg.screenshot_key.as_str() } else { "none" },
        if cap_vk != 0 && cap_vk != shot_vk { format!("on key {} (capture_key)", cfg.capture_key) } else if cap_vk != 0 { format!("no key ({} belongs to the screenshot): button in F10 > Debug", cfg.capture_key) } else { "no key: button in F10 > Debug".to_string() },
        if cfg.welcome_on_start { "yes (welcome_on_start)" } else { "no" }
    ));
    WIDE_VK.store(crate::overlay::resolve_key_vk(&cfg.wide_key, 0x78), Relaxed);
    WIDE_ON.store(cfg.wide, Relaxed);
    WIDE_CURSOR_FIX.store(cfg.wide_cursor_fix, Relaxed);
    WIDE_Q2.store(cfg.wide_p.q2 != 0, Relaxed);
    if let Ok(mut g) = WIDE_P.lock() {
        *g = Some(cfg.wide_p.clamped());
    }
    log(&format!(
        "fake 16:9: {} (wide key); Q2 {} key {} (wide_key), balance {:.2} (wide_balance), CRT on menus {}, on logos {}, playable side bars {} (wide_click_edges); CRT {} k {:.3} vignette {:.2} scanlines {:.2} mask {:.2} corners {:.2}; glass {} (reflection {:.2}, shadow {:.2}, glare {:.2}, aberration {:.2}); dithering {}; cursor {}; active only with a window within 1% of 16:9",
        if cfg.wide { "ON" } else { "off: no extra hooks" },
        if cfg.wide_p.q2 != 0 { "on" } else { "off" }, cfg.wide_key, cfg.wide_p.balance, cfg.wide_p.crt_menu != 0, cfg.wide_p.crt_intro != 0, cfg.wide_p.click_edges != 0,
        if cfg.wide_p.crt != 0 { "on" } else { "off" }, cfg.wide_p.crt_k, cfg.wide_p.crt_vignette, cfg.wide_p.crt_scan, cfg.wide_p.crt_mask, cfg.wide_p.crt_round,
        if cfg.wide_p.glass != 0 { "on" } else { "off" }, cfg.wide_p.glass_reflect, cfg.wide_p.glass_shadow, cfg.wide_p.glass_glare, cfg.wide_p.glass_ca,
        if cfg.wide_p.dither != 0 { "yes" } else { "no" }, if cfg.wide_cursor_fix { "heuristic active (wide_cursor_fix)" } else { "without correction" }
    ));
    AB_KEY.store(crate::overlay::resolve_key_vk(&cfg.ab_key, 0x7A), Relaxed);
    OVL_START[0].store(cfg.hd_shader_fix, Relaxed);
    OVL_START[1].store(cfg.gl_trace, Relaxed);
    OVL_KEY.store(crate::overlay::resolve_key_vk(&cfg.overlay_key, 0x79), Relaxed);
    CRT_VK.store(crate::overlay::resolve_key_vk(&cfg.crt_key, 0x74), Relaxed);
    DEGAUSS_VK.store(crate::overlay::resolve_key_vk(&cfg.degauss_key, 0x73), Relaxed);
    VSYNC_ON.store(cfg.vsync, Relaxed);
    SND_ON.store(cfg.degauss_sound, Relaxed);
    F12_DEGAUSS.store(cfg.f12_degauss, Relaxed);
    FPS_COUNTER.store(cfg.fps_counter, Relaxed);
    // Movie post-FX enabled by default; when movie_fx = false at startup, textured_quad_p stays untouched.
    MFX_ON.store(cfg.movie_fx, Relaxed);
    MFX_WIDE.store(cfg.movie_fx_wide, Relaxed);
    MFX_PATCH_ON.store(cfg.movie_fx, Relaxed);
    DEBUG_TOOLS.store(cfg!(feature = "dev-tools") && cfg.debug_tools, Relaxed);
    MFX_DEBAND.store(cfg.movie_deband, Relaxed);
    MFX_CAS.store(cfg.movie_cas, Relaxed);
    MFX_CAS_STR.store(cfg.movie_cas_strength.clamp(0.0, crate::moviefx::CAS_STRENGTH_MAX).to_bits(), Relaxed);
    MFX_DB_STR.store(cfg.movie_deband_strength.clamp(crate::moviefx::DB_STRENGTH_MIN, crate::moviefx::DB_STRENGTH_MAX).to_bits(), Relaxed);
    log(&format!("film fx: debanding {} (strength {:.2}), CAS sharpening {} (strength {:.2})", if cfg.movie_deband { "ON" } else { "off" }, cfg.movie_deband_strength, if cfg.movie_cas { "ON" } else { "off" }, cfg.movie_cas_strength));
    log(&format!("film fx: debanding {}, CAS {} (strength {:.2}), movie effects {}", if cfg.movie_deband { "ON" } else { "off" }, if cfg.movie_cas { "ON" } else { "off" }, cfg.movie_cas_strength, if cfg.movie_fx { "ON" } else { "off" }));
    // game CAS; with game_cas = false at startup the present shader is not prepared (shader)
    GCAS_ON.store(cfg.game_cas, Relaxed);
    GCAS_STR.store(crate::moviefx::game_cas_clamp(cfg.game_cas_strength).to_bits(), Relaxed);
    // (diagnostic): material-open log
    MATLOG_ON.store(cfg.log_materials, Relaxed);
    if cfg.log_materials {
        let a = crate::matlog::Archives::load(&dir);
        log(&format!(
            "matlog: material log ON (log_materials): every .mat / .mat.N.mcb request, one line per material per room: name, room, source (original LAB / Remastered HD MATERIALS mcb + size / Mods override), uploaded texture size; archives: {}",
            a.notes.join(", ")
        ));
        let _ = MATLOG_ARCH.set(a);
    }
    GCAS_PATCH_ON.store(cfg.game_cas, Relaxed);
    log(&format!(
        "game fx: game sharpening CAS {} (game_cas), strength {:.2} (game_cas_strength, 0..2), on the game scene (backgrounds + 3D) in the present quad, before the game's text/UI, subtitles, imgui, Look, grain, aberration and CRT; movie CAS default {:.2}, in use {:.2} (movie_cas_strength)",
        if cfg.game_cas { "ON" } else { "off" }, crate::moviefx::game_cas_clamp(cfg.game_cas_strength), crate::moviefx::CAS_STRENGTH_DEFAULT, cfg.movie_cas_strength
    ));
    if let Ok(mut o) = MFX_ONLY.lock() {
        *o = cfg.movie_fx_movies.clone();
    }
    if let Ok(mut o) = MFX_EXCL.lock() {
        *o = cfg.movie_fx_exclude.clone();
    }
    log(&format!("film fx: active={}, 16:9 curve={}, movies={}, excluded={}, degauss={}", if cfg.movie_fx { "ON" } else { "off" }, if cfg.movie_fx_wide { "on" } else { "off" }, cfg.movie_fx_movies, if cfg.movie_fx_exclude.is_empty() { "(none)" } else { cfg.movie_fx_exclude.as_str() }, crate::moviefx::DEGAUSS_MOVIE));
    log(&format!("film fx: debug_tools {} (Movies (test) list in F10 with a start button; only in the debug build)", if cfg.debug_tools { "ON" } else { "off" }));
    SND_VOL.store(crate::config::volume_step(cfg.degauss_volume).to_bits(), Relaxed);
    PACE_CAP.store(cfg.frame_cap, Relaxed);
    log(&format!("frame_cap {} (0 = unlimited), vsync {}, keys {} = CRT, {} = Degauss", cfg.frame_cap, cfg.vsync, cfg.crt_key, cfg.degauss_key));
    if let Ok(mut g) = FX.lock() {
        *g = Some(cfg.fx.clamped());
    }
    log(&format!(
        "effects: fx={} bloom={} colour={} sharpen={} vignette={} grain={} area_4_3={} (with fx=false no pass: as in the original game)",
        cfg.fx.master != 0, cfg.fx.bloom != 0, cfg.fx.grade != 0, cfg.fx.sharpen != 0, cfg.fx.vignette != 0, cfg.fx.grain != 0, cfg.fx.area43 != 0
    ));
    UI_SCALE.store(cfg.ui_scale.to_bits(), Relaxed);
    UI_LANG.store(crate::config::ui_lang_code(&cfg.ui_language), Relaxed);
    DEBUG_OPEN.store(cfg.ui_debug_open, Relaxed);
    UI_PALETTE.store(crate::config::palette_code(&cfg.ui_palette), Relaxed);
    UI_OPACITY.store(crate::config::clamp_opacity(cfg.ui_opacity).to_bits(), Relaxed);
    crate::fade::set_fade_ms(cfg.look_fade_ms);   // global Transition Speed
    UI_HUD_BUTTON.store(cfg.ui_hud_button, Relaxed);   // top-right pre-CRT HUD button
    playtime_init(&dir);   // RetrOrbis\grim\stats.toml
    log(&format!("overlay: Transition Speed {} ms (look_fade_ms 0..1000, default 500; Look, preset, Defaults, CRT On/Off, F12)", crate::fade::fade_ms()));
    if let Ok(mut l) = PRESET_LAST.lock() {
        *l = cfg.preset_last.clone();
    }
    let custom = cfg.preset_custom && !cfg.preset_last.is_empty();
    CUSTOM_ACTIVE.store(custom, Relaxed);
    log(&format!("overlay: palette {} (ui_palette: noir, calavera_cafe or calavera_royale), panel opacity {:.2} (ui_opacity 0.40..1.00, default 1.00), Custom look {} (preset_last '{}')", cfg.ui_palette, crate::config::clamp_opacity(cfg.ui_opacity), if custom { "active" } else { "off" }, cfg.preset_last));
    log(crate::config::HIDDEN_LOG_LINE);   // hidden easter egg line
    log(&format!("overlay: UI language {} (ui_language key: en or it, default en; EN/IT switch in F10; logs are always in English)", cfg.ui_language));
    log(&format!("overlay: text scale {:.2} (ui_scale key 0.6..1.5, default {:.2}; slider in F10)", cfg.ui_scale, crate::config::UI_SCALE_DEFAULT));
    log(&format!("effects: Look saved in the toml: {} (label only: the values are those of the fx_* keys)", crate::fx::LOOKS[cfg.fx.look.clamp(0, crate::fx::LOOKS.len() as i32 - 1) as usize].id));
    log(&format!(
        "colour effects: crt={} aberration={} zone_grading={} (global preset {}) lens_flare={} grain: size {:.1} midtones {:.2} (all off by default; no Z read)",
        cfg.fx.crt != 0, cfg.fx.ca != 0, cfg.fx.lut != 0, crate::fx::LUT_PRESETS[cfg.fx.lut_preset.clamp(0, 4) as usize].0, cfg.fx.flare != 0, cfg.fx.grain_size, cfg.fx.grain_mid
    ));
    {
        let zp = crate::paths::data_file(&dir, "retrorbis_grim-zones.tsv");
        let (z, w) = match std::fs::read_to_string(&zp) {
            Ok(t) => crate::fx::parse_zones(&t),
            Err(_) => (Vec::new(), Vec::new()),
        };
        for m in &w {
            log(&format!("effects: {}", m));
        }
        log(&format!("effects: zone grading table: {} lines ({})", z.len(), if exists(&zp) { "retrorbis_grim-zones.tsv" } else { "file missing: the global preset applies" }));
        let _ = ZONES.set(z);
    }
    {
        // character reflections. Without keys scenes* = off, no more GL calls
        let sp = crate::paths::data_file(&dir, "retrorbis_grim-scene.tsv");
        let (rows, w) = match std::fs::read_to_string(&sp) {
            Ok(t) => crate::scene::parse_scene(&t),
            Err(_) => (Vec::new(), Vec::new()),
        };
        for m in &w {
            log(&format!("scene: {}", m));
        }
        let n_rows = rows.len();
        if LOG_VERBOSE.load(Relaxed) {
            let names: Vec<String> = rows.iter().map(|r| format!("{} ({:?})", r.room, r.kind)).collect();
            log(&format!("scene: surface table: {} lines ({}){}", n_rows, if exists(&sp) { "retrorbis_grim-scene.tsv" } else { "file missing: no reflection" }, if names.is_empty() { String::new() } else { format!(": {}", names.join(", ")) }));
        }
        let _ = SCENE_ROWS.set(rows);
        // lamp/probe lines of the same file
        let (lamps, probes, lw) = match std::fs::read_to_string(&sp) {
            Ok(t) => crate::lights::parse_lights(&t),
            Err(_) => (Vec::new(), Vec::new(), Vec::new()),
        };
        for m in &lw {
            log(&format!("scene: {}", m));
        }
        let n_lamps = lamps.len();
        let n_probes = probes.len();
        if LOG_VERBOSE.load(Relaxed) {
            let mut lr: Vec<String> = Vec::new();
            for l in &lamps {
                if !lr.contains(&l.room) {
                    lr.push(l.room.clone());
                }
            }
            let lr: Vec<String> = lr.iter().map(|r| format!("{} ({})", r, lamps.iter().filter(|l| &l.room == r).count())).collect();
            log(&format!("scene: table lights: {} lamps{}, {} probes{}", n_lamps, if lr.is_empty() { String::new() } else { format!(" ({})", lr.join(", ")) }, n_probes, if probes.is_empty() { String::new() } else { format!(" ({})", probes.iter().map(|p| format!("{} line {:.3} strength {:.2}", p.room, p.v, p.strength)).collect::<Vec<_>>().join(", ")) }));
        }
        let _ = SCENE_LAMPS.set(lamps);
        let _ = SCENE_PROBES.set(probes);
        // part lines of the same file
        let (parts, pw) = match std::fs::read_to_string(&sp) {
            Ok(t) => crate::particles::parse_particles(&t),
            Err(_) => (Vec::new(), Vec::new()),
        };
        for m in &pw {
            log(&format!("scene: {}", m));
        }
        let ne = parts.len();
        let parts = crate::particles::group_by_room(parts);
        if LOG_VERBOSE.load(Relaxed) {
            let pr: Vec<String> = parts
                .iter()
                .map(|em| {
                    let (q, _, ms) = crate::particles::cost_estimate(em, 1.0, 1440.0);
                    format!("{} ({} emitters, {} quads, estimate {:.3} ms at 1440 lines)", em[0].room, em.len(), q, ms)
                })
                .collect();
            log(&format!("scene: table particles: {} emitters{}", ne, if pr.is_empty() { String::new() } else { format!(": {}", pr.join(", ")) }));
        }
        let _ = SCENE_PARTS.set(parts);
        // lines occl of the same file
        let (occl, ow) = match std::fs::read_to_string(&sp) {
            Ok(t) => crate::occl::parse_occl(&t),
            Err(_) => (Vec::new(), Vec::new()),
        };
        for m in &ow {
            log(&format!("scene: {}", m));
        }
        let n_occl = occl.len();
        if LOG_VERBOSE.load(Relaxed) {
            log(&format!("scene: fixed foreground objects (occl): {} lines{}", n_occl, if occl.is_empty() { String::new() } else { format!(": {}", occl.iter().map(|o| format!("{} {} ({} vertices)", o.room, o.name, o.poly.len())).collect::<Vec<_>>().join(", ")) }));
        } else {
            log(&format!("scene: tables loaded ({} surfaces, {} lamps, {} probes, {} particle emitters, {} occluders)", n_rows, n_lamps, n_probes, ne, n_occl));
        }
        let _ = SCENE_OCCL.set(occl);
        let p = cfg.scene_p.clamped();
        if let Ok(mut g) = SCENE_BASE.lock() {
            *g = Some(p);   // startup Scene values (built-in Looks / Reset)
        }
        SCENE_CFG.store(p.master != 0, Relaxed);
        SCENE_VK.store(crate::overlay::resolve_key_vk(&cfg.scene_key, 0x76), Relaxed);
        SCENE_ALL_VK.store(crate::overlay::resolve_key_vk(&cfg.scene_all_key, 0x75), Relaxed);
        MASTER_VK.store(crate::overlay::resolve_key_vk(&cfg.master_key, 0x7B), Relaxed);
        log(&format!("keys: {} = all Scene effects (scene_all_key, needs scene = true), {} = Master ON/OFF of the whole mod (master_key, also at the top of F10)", cfg.scene_all_key, cfg.master_key));
        if let Ok(mut g) = SCENE_P.lock() {
            *g = Some(p);
        }
        log(&format!("scene: {} (reflections {} x{:.2} blur x{:.2} key {}; glow {} x{:.2}, probe {} x{:.2}, flicker {} x{:.2}, occl {}, particles {} x{:.2}){}", if p.master != 0 { "ON" } else { "off" }, if p.reflect != 0 { "on" } else { "off" }, p.strength, p.blur, cfg.scene_key, if p.glow != 0 { "on" } else { "off" }, p.glow_strength, if p.probe != 0 { "on" } else { "off" }, p.probe_strength, if p.flicker != 0 { "on" } else { "off" }, p.flicker_strength, if p.occl != 0 { "on" } else { "off" }, if p.particles != 0 { "on" } else { "off" }, p.particles_strength, if cfg.gl_trace { "" } else { "; WARNING gl_trace = false: without the draw hooks the pass cannot run" }));
    }
    let _ = STATE.set(State { cfg: cfg.clone(), dir: dir.clone(), index: OnceLock::new(), bg, shnames });
    if found.len() != 1 {
        log(&format!("open_file pattern: {} results (exactly 1 needed): no file hook", found.len()));
    } else {
        let addr = base + found[0];
        log(&format!("open_file pattern found at RVA {:#x}", found[0]));
        match unsafe { install_detour(addr as *mut u8, crate::OPEN_FILE_STEAL, open_file_hook as *const () as usize) } {
            Some(t) => {
                ORIG_OPEN.store(t, Relaxed);
                log("open_file hook installed");
            }
            None => log("installing the open_file hook failed"),
        }
    }
    log("phase 7: file hook done, texture hooks next");
    if cfg.observe || cfg.hd_images {
        let mut list: Vec<(&str, &str, usize, &AtomicUsize)> = vec![
            ("opengl32.dll", "glTexImage2D", tex_image_2d_hook as *const () as usize, &ORIG_TEX),
            ("opengl32.dll", "glTexSubImage2D", tex_sub_image_2d_hook as *const () as usize, &ORIG_SUB),
            ("opengl32.dll", "glDeleteTextures", delete_textures_hook as *const () as usize, &ORIG_DEL),
            ("opengl32.dll", "glTexParameteri", tex_parameteri_hook as *const () as usize, &ORIG_TP),
        ];
        if cfg.gl_trace {
            list.push(("opengl32.dll", "glBindTexture", bind_texture_hook as *const () as usize, &ORIG_BINDTEX));
            list.push(("opengl32.dll", "glViewport", viewport_hook as *const () as usize, &ORIG_VIEWPORT));
            if cfg.diag_wide {
                list.push(("opengl32.dll", "glScissor", scissor_hook as *const () as usize, &ORIG_SCISSOR));
            }
            list.push(("opengl32.dll", "wglGetProcAddress", wgl_get_proc_hook as *const () as usize, &ORIG_WGP));
        }
        // the .ogv movies are opened with fopen/fopen_s of MSVCR100 (only the name is recorded, the result passes through intact)
        list.push(("msvcr100.dll", "fopen", fopen_hook as *const () as usize, &ORIG_FOPEN));
        list.push(("msvcr100.dll", "fopen_s", fopen_s_hook as *const () as usize, &ORIG_FOPEN_S));
        {
            list.push(("sdl2.dll", "SDL_GL_SwapWindow", swap_hook as *const () as usize, &ORIG_SWAP));
        }
        if cfg.wide {
            list.push(("sdl2.dll", "SDL_PollEvent", poll_event_hook as *const () as usize, &ORIG_POLL));
            list.push(("sdl2.dll", "SDL_GetMouseState", get_mouse_hook as *const () as usize, &ORIG_GETMOUSE));
        }
        if cfg.diag_scene && cfg.diag && cfg.gl_trace {
            // Hook SDL_PollEvent even without 16:9 when diagnostic keys need to be observed.
            if !cfg.wide {
                list.push(("sdl2.dll", "SDL_PollEvent", poll_event_hook as *const () as usize, &ORIG_POLL));
            }
            let has = |f: &str| if pe::find_import_slot(mem, &pe_info, true, "sdl2.dll", f).is_some() { "yes" } else { "no" };
            log(&format!("scene: exe SDL imports for the keyboard: SDL_PollEvent {}, SDL_PeepEvents {}, SDL_WaitEvent {}, SDL_PumpEvents {}, SDL_SetEventFilter {}, SDL_GetKeyboardState {} (the diag only sees the keys delivered by SDL_PollEvent)",
                has("SDL_PollEvent"), has("SDL_PeepEvents"), has("SDL_WaitEvent"), has("SDL_PumpEvents"), has("SDL_SetEventFilter"), has("SDL_GetKeyboardState")));
        }
        // SDL_PollEvent also without 16:9 and without diag, only with teleport_probe = true
        // Debug Mode (debug_tools, also switched on later with Ctrl+Shift+D) runs the background tools from SDL_PollEvent
        if (cfg.teleport_probe || cfg.overlay) && !cfg.wide && !(cfg.diag_scene && cfg.diag && cfg.gl_trace) {
            list.push(("sdl2.dll", "SDL_PollEvent", poll_event_hook as *const () as usize, &ORIG_POLL));
        }
        if cfg.diag_wide {
            let _ = catch_unwind(AssertUnwindSafe(|| wd_imports(mem, &pe_info)));
        }
        for (module, func, hook, store) in list {
            match pe::find_import_slot(mem, &pe_info, true, module, func) {
                Some(rva) => {
                    let slot = (base + rva as usize) as *mut usize;
                    let cur = unsafe { *slot };
                    let real = mod_proc(module, func);
                    if func == "wglGetProcAddress" && cur == hook && ORIG_WGP.load(Relaxed) != 0 {
 // already hooked early (DllMain or start of the startup thread): keep the original pointer
                        log_verbose("IAT: wglGetProcAddress already hooked early (DllMain or start of the startup thread)");
                        continue;
                    }
                    if real == 0 || cur != real {
                        log(&format!("IAT: {} slot {:#x} differs from GetProcAddress {:#x}: not modifying", func, cur, real));
                        continue;
                    }
                    match unsafe { patch_iat(slot, hook) } {
                        Some(old) => {
                            store.store(old, Relaxed);
                            log_verbose(&format!("IAT: {} hooked", func));
                        }
                        None => log(&format!("IAT: {} not writable", func)),
                    }
                }
                None => log(&format!("IAT: {} not imported by the exe", func)),
            }
        }
        if cfg.gl_trace {
            std::thread::spawn(key_thread);
            log(&format!("gl_trace active: diag capture of one frame {}; automatic capture after the HD replacement", if CAPTURE_VK.load(Relaxed) != 0 { format!("on key {}", cfg.capture_key) } else { "from the button in F10 > Debug".to_string() }));
        }
        if ORIG_SWAP.load(Relaxed) != 0 {
            AB_ON.store(true, Relaxed);
            log(&format!("hd: A/B ready, key {} = swap original/HD on the on-screen background", cfg.ab_key));
            log(&format!("hd: RetrOrbis for Grim Fandango {} ready (HD backgrounds, animations, sprites, movies, scene FX, CRT, Extended 16:9)", crate::VERSION));
        }
        if cfg.overlay && ORIG_SWAP.load(Relaxed) != 0 {
            OVL_ON.store(true, Relaxed);
            log(&format!("overlay: ready, key {} (initialises only on the first press)", cfg.overlay_key));
        } else if cfg.overlay {
            log("overlay: SDL_GL_SwapWindow not hooked, overlay not available");
        } else {
            log("overlay: off by config (overlay = false)");
        }
    }
    log("startup complete");
}

unsafe extern "system" fn init_thread(p: *mut c_void) -> u32 {
    if catch_unwind(AssertUnwindSafe(|| init(p))).is_err() {
        log("PANIC in the startup thread: no further hooks");
    }
    0
}

/// Minimal work under the Windows loader lock: raw log, exception handlers, and one startup thread.
#[no_mangle]
pub extern "system" fn DllMain(hinst: Handle, reason: u32, _reserved: *mut c_void) -> i32 {
    if reason == 1 {
        unsafe {
            set_log_paths(hinst);
            retrorbis_glu_set_self(hinst);
            rlog(format_args!("phase 1: DllMain attach, retrorbis-grim-loader {}", crate::VERSION));
            AddVectoredExceptionHandler(1, veh);
            SetUnhandledExceptionFilter(unhandled);
            rlog(format_args!("phase 2: exception handler installed (vectored + unhandled; failed allocations written to the log)"));
            // hook wglGetProcAddress before DllMain returns, so the game cannot resolve GL extensions first
            let _ = catch_unwind(AssertUnwindSafe(|| hook_wgl_early(hinst, 1)));
            let h = CreateThread(std::ptr::null_mut(), 0, init_thread, hinst, 0, std::ptr::null_mut());
            if h.is_null() {
                rlog(format_args!("CreateThread failed: no hooks"));
            } else {
                CloseHandle(h);
                rlog(format_args!("phase 3: startup thread created, DllMain returns"));
            }
        }
    } else if reason == 0 {
        let _ = catch_unwind(AssertUnwindSafe(playtime_flush));
    }
    1
}

#[allow(dead_code)]
fn _keep(_: Arc<()>) {}

