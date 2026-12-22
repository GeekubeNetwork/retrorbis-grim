// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
//! retrorbis-grim-probe: DLL probe `glu32.dll`, no_std, only kernel32, no CRT, no std, no heap.
//! Custom entry point (no CRT startup). Writes lines to `retrorbis-grim-probe.log` next to the DLL
//! (fallback in %TEMP%) and forwards gluErrorString to system glu32. Does not install hooks.
#![no_std]

use core::ffi::c_void;

type Handle = *mut c_void;

#[link(name = "kernel32")]
extern "system" {
    fn CreateFileW(name: *const u16, access: u32, share: u32, sa: *mut c_void, disp: u32, flags: u32, tmpl: Handle) -> Handle;
    fn WriteFile(h: Handle, buf: *const u8, n: u32, written: *mut u32, ov: *mut c_void) -> i32;
    fn CloseHandle(h: Handle) -> i32;
    fn GetModuleFileNameW(m: Handle, buf: *mut u16, n: u32) -> u32;
    fn GetTempPathW(n: u32, buf: *mut u16) -> u32;
    fn GetSystemDirectoryW(buf: *mut u16, n: u32) -> u32;
    fn LoadLibraryW(n: *const u16) -> Handle;
    fn GetProcAddress(m: Handle, name: *const u8) -> *mut c_void;
}

static mut LOG_PATH: [u16; 600] = [0; 600];
static mut TEMP_PATH: [u16; 600] = [0; 600];
static mut REAL: usize = 0;
static mut SYSBUF: [u16; 400] = [0; 400];

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

unsafe fn append(msg: &[u8]) {
    let paths = [core::ptr::addr_of!(LOG_PATH) as *const u16, core::ptr::addr_of!(TEMP_PATH) as *const u16];
    for p in paths {
        if *p == 0 {
            continue;
        }
        let h = CreateFileW(p, 0x4, 3, core::ptr::null_mut(), 4, 0x80, core::ptr::null_mut());
        if h as isize == -1 {
            continue;
        }
        let mut w = 0u32;
        let ok = WriteFile(h, msg.as_ptr(), msg.len() as u32, &mut w, core::ptr::null_mut());
        CloseHandle(h);
        if ok != 0 {
            return;
        }
    }
}

unsafe fn set_name(dst: *mut u16, mut i: usize) {
    let name = b"retrorbis-grim-probe.log";
    let mut k = 0;
    while k < name.len() {
        *dst.add(i) = name[k] as u16;
        i += 1;
        k += 1;
    }
    *dst.add(i) = 0;
}

/// Entry point of the DLL (instead of DllMainCRTStartup). Does not use the CRT.
#[no_mangle]
pub unsafe extern "system" fn probe_entry(hinst: Handle, reason: u32, _r: *mut c_void) -> i32 {
    if reason == 1 {
        let lp = core::ptr::addr_of_mut!(LOG_PATH) as *mut u16;
        let n = GetModuleFileNameW(hinst, lp, 560) as usize;
        if n > 0 && n < 560 {
            let mut i = n;
            while i > 0 && *lp.add(i - 1) != b'\\' as u16 {
                i -= 1;
            }
            set_name(lp, i);
        }
        let tp = core::ptr::addr_of_mut!(TEMP_PATH) as *mut u16;
        let m = GetTempPathW(560, tp) as usize;
        if m > 0 && m < 560 {
            set_name(tp, m);
        }
        append(b"retrorbis-grim-probe 0.10.1: entry reached (DLL_PROCESS_ATTACH). DLL loading works.\r\n");
    }
    1
}

#[no_mangle]
pub unsafe extern "system" fn gluErrorString(code: u32) -> *const u8 {
    if REAL == 0 {
        let buf = &mut *core::ptr::addr_of_mut!(SYSBUF);
        let n = GetSystemDirectoryW(buf.as_mut_ptr(), 300) as usize;
        if n > 0 && n < 300 {
            let tail = b"\\glu32.dll";
            let mut k = 0;
            while k < tail.len() {
                buf[n + k] = tail[k] as u16;
                k += 1;
            }
            buf[n + tail.len()] = 0;
            let m = LoadLibraryW(buf.as_ptr());
            if !m.is_null() {
                REAL = GetProcAddress(m, b"gluErrorString\0".as_ptr()) as usize;
            }
            append(b"retrorbis-grim-probe: gluErrorString called, system glu32 loaded.\r\n");
        }
        if REAL == 0 {
            REAL = 1;
        }
    }
    if REAL <= 1 {
        return b"retrorbis-grim-probe: glu32 not available\0".as_ptr();
    }
    let f: unsafe extern "system" fn(u32) -> *const u8 = core::mem::transmute(REAL);
    f(code)
}
