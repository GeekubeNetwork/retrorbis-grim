// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
#[allow(unused_imports)]
use super::*;

// ---------------------------------------------------------------- hook: modern OpenGL (shaders, programs, FBOs, draws)
// The Remastered gets these functions with wglGetProcAddress (GLEW): we hook the IAT of wglGetProcAddress
// Intercepts GL entry points resolved by the executable to inspect draws and apply shader patches
// (crate::shaderfix, crate::depthfix, crate::wide, crate::moviefx), falling back to original source on error.
// Debug shader dumps are written to RetrOrbis\grim\dumps\shaders\ only when dev-tools + gl_trace are enabled.
#[link(name = "kernel32")]
extern "system" {
    pub(super) fn LoadLibraryA(name: *const c_char) -> Handle;
}

pub(super) static ORIG_WGP: AtomicUsize = AtomicUsize::new(0);
pub(super) static ORIG_SWAP: AtomicUsize = AtomicUsize::new(0);
pub(super) static ORIG_BINDTEX: AtomicUsize = AtomicUsize::new(0);
pub(super) static ORIG_VIEWPORT: AtomicUsize = AtomicUsize::new(0);
pub(super) static ORIG_SHSRC: AtomicUsize = AtomicUsize::new(0);
pub(super) static ORIG_COMPILE: AtomicUsize = AtomicUsize::new(0);
pub(super) static ORIG_ATTACH: AtomicUsize = AtomicUsize::new(0);
pub(super) static ORIG_USEPROG: AtomicUsize = AtomicUsize::new(0);
pub(super) static ORIG_BINDFBO: AtomicUsize = AtomicUsize::new(0);
pub(super) static ORIG_ACTTEX: AtomicUsize = AtomicUsize::new(0);
pub(super) static ORIG_BINDSAMP: AtomicUsize = AtomicUsize::new(0);
pub(super) static ORIG_SAMPPAR: AtomicUsize = AtomicUsize::new(0);
pub(super) static ORIG_DRAWEL: AtomicUsize = AtomicUsize::new(0);
pub(super) static ORIG_DRAWARR: AtomicUsize = AtomicUsize::new(0);
pub(super) static ORIG_DRAWRANGE: AtomicUsize = AtomicUsize::new(0);
pub(super) static ORIG_DRAWBV: AtomicUsize = AtomicUsize::new(0);
pub(super) static CUR_UNIT: AtomicU32 = AtomicU32::new(0);
pub(super) static CUR_PROG: AtomicU32 = AtomicU32::new(0);
pub(super) static CUR_FBO: AtomicU32 = AtomicU32::new(0);
pub(super) static CUR_RFBO: AtomicU32 = AtomicU32::new(0);
pub(super) static VP_W: AtomicU32 = AtomicU32::new(0);
pub(super) static VP_H: AtomicU32 = AtomicU32::new(0);
pub(super) static BOUND: [AtomicU32; 16] = [const { AtomicU32::new(0) }; 16];
pub(super) static SAMPL: [AtomicU32; 16] = [const { AtomicU32::new(0) }; 16];
pub(super) static CAP: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
pub(super) static CAP_FRAMES: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
pub(super) static FRAME: AtomicU32 = AtomicU32::new(0);
pub(super) static AUTO_CAPS: AtomicU32 = AtomicU32::new(0);
pub(super) static SAMP_LOGGED: AtomicU32 = AtomicU32::new(0);
pub(super) static ORIG_BINDSAMPS: AtomicUsize = AtomicUsize::new(0);
pub(super) static HD_SAMP: [AtomicU32; 2] = [AtomicU32::new(0), AtomicU32::new(0)];
pub(super) static HD_BINDSAMP: AtomicUsize = AtomicUsize::new(0);
pub(super) static HD_SAMP_LOGGED: AtomicU32 = AtomicU32::new(0);

/// Real pointer to a modern GL function (from the real wglGetProcAddress, not from our wrapper).
pub(super) unsafe fn real_gl(name: &str) -> usize {
    let wgp = gl_fn("wglGetProcAddress");
    if wgp == 0 {
        return 0;
    }
    let w: WglGetProcAddress = std::mem::transmute(wgp);
    let c = CString::new(name).unwrap();
    let p = w(c.as_ptr());
    if p < 4 || p == usize::MAX {
        0
    } else {
        p
    }
}

/// uniform retrorbis_SoftKey of the patched background programs: program -> (position, value 1 active)
pub(super) static SK_PROGS: Mutex<BTreeMap<u32, (i32, bool)>> = Mutex::new(BTreeMap::new());
/// programs with retrorbis_SoftKey = 1 now (0 = fast path: no GL call on a draw without a sprite)
pub(super) static SK_ON_N: AtomicU32 = AtomicU32::new(0);
pub(super) static SK_LOGGED: AtomicU32 = AtomicU32::new(0);
pub(super) static SK_DRAWS: AtomicU32 = AtomicU32::new(0);

/// Updates retrorbis_SoftKey on the current program: 1 when drawing an HD sprite, 0 otherwise.
pub(super) unsafe fn softkey_pre(spr_bound: bool) {
    if !spr_bound && SK_ON_N.load(Relaxed) == 0 {
        return;
    }
    let prog = CUR_PROG.load(Relaxed);
    if prog == 0 {
        return;
    }
    let Ok(mut m) = SK_PROGS.try_lock() else { return };
    let (loc, on) = match m.get(&prog) {
        Some(e) => *e,
        None => {
            if !spr_bound {
                return;
            }
            let mut loc = -1;
            // Check if current program is a patched background shader (blocking lock once per program).
            let is_bg = match PROGS.lock().ok().and_then(|p| p.get(&prog).cloned()) {
                Some(v) => SHADERS.lock().map(|sh| v.iter().any(|s| sh.get(s).map(|i| i.patched).unwrap_or(false))).unwrap_or(false),
                None => false,
            };
            if is_bg {
                let gul = real_gl("glGetUniformLocation");
                if gul != 0 {
                    let gul: GetUniformLocation = std::mem::transmute(gul);
                    loc = gul(prog, b"retrorbis_SoftKey\0".as_ptr() as *const c_char);
                }
            }
            if SK_LOGGED.fetch_add(1, Relaxed) < 8 {
                log(&format!(
                    "sprite: soft edge {} (program {} {}, uniform retrorbis_SoftKey={})",
                    if loc >= 0 { "ON: key filtered on the 640 grid + smoothstep" } else { "not available on this program: edge as before" },
                    prog,
                    prog_name(prog),
                    loc
                ));
            }
            m.insert(prog, (loc, false));
            (loc, false)
        }
    };
    if loc < 0 || on == spr_bound {
        return;
    }
    let u = real_gl("glUniform1f");
    if u == 0 {
        return;
    }
    let u: unsafe extern "system" fn(i32, f32) = std::mem::transmute(u);
    u(loc, if spr_bound { 1.0 } else { 0.0 });
    m.insert(prog, (loc, spr_bound));
    if spr_bound {
        SK_ON_N.fetch_add(1, Relaxed);
        let n = SK_DRAWS.fetch_add(1, Relaxed) + 1;
        if n <= 3 || n % 500 == 0 {
            log(&format!("sprite: soft edge on for the tube draw (program {}, {} activations so far)", prog, n));
        }
    } else {
        SK_ON_N.fetch_sub(1, Relaxed);
    }
}

/// Lazily creates HD sampler objects (0 = trilinear mipmap, 1 = linear without mipmaps).
pub(super) unsafe fn hd_sampler(mips: bool) -> u32 {
    let i = if mips { 0 } else { 1 };
    let cur = HD_SAMP[i].load(Relaxed);
    if cur != 0 {
        return cur;
    }
    let (gen, par) = (real_gl("glGenSamplers"), real_gl("glSamplerParameteri"));
    if gen == 0 || par == 0 {
        return 0;
    }
    let gen: unsafe extern "system" fn(i32, *mut u32) = std::mem::transmute(gen);
    let par: SamplerParam = std::mem::transmute(par);
    let mut id = 0u32;
    gen(1, &mut id);
    if id == 0 {
        return 0;
    }
    par(id, 0x2801, if mips { 0x2703 } else { 0x2601 });
    par(id, 0x2800, 0x2601);
    par(id, 0x2802, 0x812F);
    par(id, 0x2803, 0x812F);
    HD_SAMP[i].store(id, Relaxed);
    log_verbose(&format!("hd: created HD sampler {} ({}), wrap CLAMP_TO_EDGE", id, if mips { "LINEAR_MIPMAP_LINEAR/LINEAR" } else { "LINEAR/LINEAR" }));
    id
}

/// Before a draw: on the unit with an HD texture set our sampler. Returns the mask of the units touched.
pub(super) unsafe fn pre_draw() -> u32 {
    if !T_SAMPLER_FIX.load(Relaxed) {
        return 0;
    }
    // soft edge only on draws that have the HD sprite bound
    if let Ok(sm) = SPRITE_TEX.try_lock() {
        let b = !sm.is_empty() && (0..16usize).any(|u| {
            let id = BOUND[u].load(Relaxed);
            id != 0 && sm.contains_key(&id)
        });
        drop(sm);
        softkey_pre(b);
    }
    let Ok(u) = UPGRADED.try_lock() else { return 0 };
    let snm: Vec<u32> = SNM_TEX.try_lock().map(|m| m.keys().copied().collect()).unwrap_or_default();
    // HD sprite uses linear filtering without mipmaps (frames change dynamically).
    let spr: Vec<u32> = SPRITE_TEX.try_lock().map(|m| m.keys().copied().collect()).unwrap_or_default();
    if u.is_empty() && snm.is_empty() && spr.is_empty() {
        return 0;
    }
    let mut bs = HD_BINDSAMP.load(Relaxed);
    if bs == 0 {
        bs = real_gl("glBindSampler");
        HD_BINDSAMP.store(bs, Relaxed);
        if bs == 0 {
            return 0;
        }
    }
    let bs: U32U32Fn = std::mem::transmute(bs);
    let mut mask = 0u32;
    for unit in 0..16usize {
        let id = BOUND[unit].load(Relaxed);
        if id == 0 {
            continue;
        }
        if let Some(up) = u.get(&id).filter(|e| !e.shown_orig) {
            if let Ok(mut d) = DRAWN.try_lock() {
                if *d != up.stem {
                    *d = up.stem.clone();
                }
                DRAWN_FRAME.store(FRAME.load(Relaxed), Relaxed);
            }
            let s = hd_sampler(up.mips);
            if s != 0 {
                bs(unit as u32, s);
                mask |= 1 << unit;
                if HD_SAMP_LOGGED.fetch_add(1, Relaxed) < 3 {
                    log_verbose(&format!("hd: HD sampler {} applied to unit {} (texture {}, engine sampler {})", s, unit, id, SAMPL[unit].load(Relaxed)));
                }
            }
        } else if snm.contains(&id) || spr.contains(&id) {
            // HD movies and HD sprites use linear filtering (no mipmaps, updated every frame).
            let s = hd_sampler(false);
            if s != 0 {
                bs(unit as u32, s);
                mask |= 1 << unit;
            }
        }
    }
    mask
}

pub(super) unsafe fn post_draw(mask: u32) {
    if mask == 0 {
        return;
    }
    let bs: U32U32Fn = std::mem::transmute(HD_BINDSAMP.load(Relaxed));
    for unit in 0..16usize {
        if mask & (1 << unit) != 0 {
            bs(unit as u32, SAMPL[unit].load(Relaxed));
        }
    }
}
pub(super) struct ShInfo {
    pub(super) md5: String,
    pub(super) original: String,
    pub(super) patched: bool,
    /// patched Z shader (src/depthfix.rs)
    pub(super) zfix: bool,
    /// True if textured_gamma_quad_p was patched with the Q2 widescreen curve (src/wide.rs).
    pub(super) wfix: bool,
}
pub(super) static SHADERS: Mutex<BTreeMap<u32, ShInfo>> = Mutex::new(BTreeMap::new());
pub(super) static PROGS: Mutex<BTreeMap<u32, Vec<u32>>> = Mutex::new(BTreeMap::new());
pub(super) static DUMPED: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());
pub(super) static TEXDIM: Mutex<BTreeMap<u32, (i32, i32, i32)>> = Mutex::new(BTreeMap::new());

pub(super) type ShaderSource = unsafe extern "system" fn(u32, i32, *const *const c_char, *const i32);
pub(super) type U32Fn = unsafe extern "system" fn(u32);
pub(super) type U32U32Fn = unsafe extern "system" fn(u32, u32);
pub(super) type SamplerParam = unsafe extern "system" fn(u32, u32, i32);
pub(super) type GetShaderiv = unsafe extern "system" fn(u32, u32, *mut i32);
pub(super) type GetShaderInfoLog = unsafe extern "system" fn(u32, i32, *mut i32, *mut c_char);

pub(super) fn mod_proc(module: &str, name: &str) -> usize {
    unsafe {
        let m = GetModuleHandleA(CString::new(module).unwrap().as_ptr());
        if m.is_null() {
            return 0;
        }
        GetProcAddress(m, CString::new(name).unwrap().as_ptr()) as usize
    }
}

pub(super) fn start_capture(reason: &str) {
    let Some(st) = STATE.get() else { return };
    if CAP_FRAMES.load(Relaxed) > 0 {
        return;
    }
    CAP.store(st.cfg.cap_lines as i32, Relaxed);
    CAP_FRAMES.store(2, Relaxed);
    log(&format!("cap: capture START ({}), frame {}; known programs: {}", reason, FRAME.load(Relaxed), prog_summary()));
}

pub(super) fn prog_name(p: u32) -> String {
    let Some(st) = STATE.get() else { return String::new() };
    let progs = PROGS.lock().ok();
    let shs = SHADERS.lock().ok();
    let (Some(progs), Some(shs)) = (progs, shs) else { return String::new() };
    match progs.get(&p) {
        Some(v) => v
            .iter()
            .filter_map(|s| shs.get(s))
            .map(|i| {
                let n = st.shnames.get(&i.md5).cloned().unwrap_or_else(|| format!("md5:{}", &i.md5[..8]));
                if i.patched {
                    format!("{}[PATCH-HD]", n)
                } else if i.zfix {
                    format!("{}[PATCH-Z]", n)
                } else if i.wfix {
                    format!("{}[PATCH-W]", n)
                } else {
                    n
                }
            })
            .collect::<Vec<_>>()
            .join("+"),
        None => String::new(),
    }
}

pub(super) fn prog_summary() -> String {
    let ids: Vec<u32> = PROGS.lock().map(|p| p.keys().cloned().collect()).unwrap_or_default();
    ids.iter().map(|p| format!("{}={}", p, prog_name(*p))).collect::<Vec<_>>().join("; ")
}

pub(super) fn cap_draw(kind: &str, mode: u32, count: i32) {
    if CAP.load(Relaxed) <= 0 {
        return;
    }
    if CAP.fetch_sub(1, Relaxed) <= 0 {
        return;
    }
    let prog = CUR_PROG.load(Relaxed);
    let up: BTreeSet<u32> = UPGRADED.lock().map(|u| u.keys().cloned().collect()).unwrap_or_default();
    let dims = TEXDIM.lock().ok();
    let mut tx = String::new();
    let mut hd = false;
    for u in 0..16 {
        let id = BOUND[u].load(Relaxed);
        if id == 0 {
            continue;
        }
        let d = dims.as_ref().and_then(|d| d.get(&id).cloned());
        let is_hd = up.contains(&id);
        hd |= is_hd;
        tx.push_str(&format!(" u{}={}{}{}", u, id, match d { Some((w, h, f)) => format!("({}x{} ifmt={:#x})", w, h, f), None => String::new() }, if is_hd { "[HD]" } else { "" }));
        let sm = SAMPL[u].load(Relaxed);
        if sm != 0 {
            tx.push_str(&format!("/samp{}", sm));
        }
    }
    log(&format!(
        "cap: f{} {} mode={:#x} n={} prog={}({}) fbo={} vp={}x{}{}{}",
        FRAME.load(Relaxed),
        kind,
        mode,
        count,
        prog,
        prog_name(prog),
        CUR_FBO.load(Relaxed),
        VP_W.load(Relaxed),
        VP_H.load(Relaxed),
        tx,
        if hd { "  <<< uses the HD background" } else { "" }
    ));
    if T_DIAG.load(Relaxed) {
        let a = dg_fbo_att(CUR_FBO.load(Relaxed));
        if !a.is_empty() {
            log(&format!("cap:   ^ FBO {} attachments: [{}]", CUR_FBO.load(Relaxed), a));
        }
    }
}


// ---------------------------------------------------------------- diagnostics (src/diag.rs)
// Observation-only diagnostics: never modifies depth or game data. Gated behind diag = true.
pub(super) static T_DIAG: AtomicBool = AtomicBool::new(false);
pub(super) static ORIG_FBTEX2D: AtomicUsize = AtomicUsize::new(0);
pub(super) static ORIG_FBTEX: AtomicUsize = AtomicUsize::new(0);
pub(super) static ORIG_FBRB: AtomicUsize = AtomicUsize::new(0);
pub(super) static ORIG_DRAWBUFS: AtomicUsize = AtomicUsize::new(0);
pub(super) static ORIG_BLIT: AtomicUsize = AtomicUsize::new(0);
pub(super) static ORIG_RBSTORE: AtomicUsize = AtomicUsize::new(0);
/// FBO attachment map: fbo -> (attachment -> (tex_or_rb_id, mip_level; -1 = renderbuffer)).
pub(super) static DG_FBO: Mutex<BTreeMap<u32, BTreeMap<u32, (u32, i32)>>> = Mutex::new(BTreeMap::new());
pub(super) static DG_DRAWBUF: Mutex<BTreeMap<u32, Vec<u32>>> = Mutex::new(BTreeMap::new());
/// Sampler state set by the engine: [MAG, MIN, WRAP_S, WRAP_T] indexed by pname - 0x2800.
pub(super) static DG_SAMP: Mutex<BTreeMap<u32, [i32; 4]>> = Mutex::new(BTreeMap::new());
pub(super) static DG_TEXPAR: Mutex<BTreeMap<u32, [i32; 4]>> = Mutex::new(BTreeMap::new());
pub(super) static DG_BOOK: Mutex<Option<diag::UseBook>> = Mutex::new(None);
pub(super) static DG_PROG_Z: Mutex<BTreeMap<u32, bool>> = Mutex::new(BTreeMap::new());
pub(super) static DG_ZBM_TEX: AtomicU32 = AtomicU32::new(0);
pub(super) static DG_ZBM_NAME: Mutex<String> = Mutex::new(String::new());
pub(super) static DG_LAST_BG: Mutex<Option<(std::time::Instant, String)>> = Mutex::new(None);
pub(super) static DG_LAST_Z: Mutex<Option<std::time::Instant>> = Mutex::new(None);
pub(super) static DG_LAST_ZD: Mutex<Option<std::time::Instant>> = Mutex::new(None);
pub(super) static DG_PERF: Mutex<Option<(std::time::Instant, diag::Perf)>> = Mutex::new(None);
pub(super) static DG_TEXLOG: AtomicU32 = AtomicU32::new(0);
pub(super) static DG_LOGN: AtomicU32 = AtomicU32::new(0);
pub(super) static DG_ZBM_N: AtomicU32 = AtomicU32::new(0);
pub(super) static DG_ZBM_OPEN_N: AtomicU32 = AtomicU32::new(0);
pub(super) static DG_ZBM_CAPS: AtomicU32 = AtomicU32::new(0);
pub(super) static DG_ZD_N: AtomicU32 = AtomicU32::new(0);
pub(super) static DG_ZD_FRAMES: AtomicU32 = AtomicU32::new(0);
pub(super) static DG_ZD_LAST_FRAME: AtomicU32 = AtomicU32::new(u32::MAX);
pub(super) static DG_DRAWS: AtomicU32 = AtomicU32::new(0);
pub(super) static DG_RENDERER_DONE: AtomicBool = AtomicBool::new(false);
pub(super) static DG_SUMMARIES: AtomicU32 = AtomicU32::new(0);
pub(super) static DG_ATT_LOGGED: AtomicU32 = AtomicU32::new(0);
pub(super) static DG_BLIT_LOGGED: AtomicU32 = AtomicU32::new(0);
pub(super) const DG_LOG_MAX: u32 = 700;

/// Short description of a texture from the loader's TEXDIM registry.
pub(super) fn dg_tex_desc(tex: u32) -> String {
    match TEXDIM.try_lock().ok().and_then(|d| d.get(&tex).cloned()) {
        Some((w, h, f)) => {
            let n = diag::ifmt_name(f);
            format!("({}x{} {})", w, h, if n.is_empty() { format!("{:#x}", f) } else { n.to_string() })
        }
        None => "(unknown size)".to_string(),
    }
}

/// List `C0=tex14(1440x1080 R32F),DEPTH=rb5` of the known attachments of an FBO (empty string if unknown).
pub(super) fn dg_fbo_att(fbo: u32) -> String {
    let Ok(m) = DG_FBO.try_lock() else { return String::new() };
    match m.get(&fbo) {
        Some(a) => a
            .iter()
            .map(|(att, (id, lvl))| if *lvl < 0 { format!("{}=rb{}", diag::att_name(*att), id) } else { format!("{}=tex{}{}", diag::att_name(*att), id, dg_tex_desc(*id)) })
            .collect::<Vec<_>>()
            .join(","),
        None => String::new(),
    }
}

pub(super) fn dg_prog_is_z(prog: u32) -> bool {
    if let Ok(m) = DG_PROG_Z.try_lock() {
        if let Some(v) = m.get(&prog) {
            return *v;
        }
    }
    let shs: Vec<u32> = match PROGS.try_lock().ok().and_then(|p| p.get(&prog).cloned()) {
        Some(v) => v,
        None => return false,
    };
    let Ok(sh) = SHADERS.try_lock() else { return false };
    let is_z = shs.iter().any(|s| sh.get(s).map(|i| i.md5 == diag::Z_SHADER_MD5).unwrap_or(false));
    drop(sh);
    if let Ok(mut m) = DG_PROG_Z.try_lock() {
        m.insert(prog, is_z);
    }
    is_z
}

pub(super) fn dg_samp_desc(unit: usize) -> String {
    let s = SAMPL[unit].load(Relaxed);
    let h = |a: &[i32; 4]| format!("mag={:#x},min={:#x},wrapS={:#x},wrapT={:#x}", a[0], a[1], a[2], a[3]);
    if s != 0 {
        match DG_SAMP.try_lock().ok().and_then(|m| m.get(&s).cloned()) {
            Some(a) => format!("sampler{}[{}]", s, h(&a)),
            None => format!("sampler{}[parameters not seen]", s),
        }
    } else {
        let t = BOUND[unit].load(Relaxed);
        match DG_TEXPAR.try_lock().ok().and_then(|m| m.get(&t).cloned()) {
            Some(a) => format!("sampler0->texture filters[{}]", h(&a)),
            None => "sampler0->texture filters not seen".to_string(),
        }
    }
}

pub(super) fn dg_zbm_opened(base: &str) {
    if let Ok(mut n) = DG_ZBM_NAME.lock() {
        *n = base.to_string();
    }
    if DG_ZBM_OPEN_N.fetch_add(1, Relaxed) < 400 {
        log(&format!("diag: the engine opens {} (frame {})", base, FRAME.load(Relaxed)));
    }
}

pub(super) fn dg_note_bg(stem: &str) {
    if let Ok(mut g) = DG_LAST_BG.lock() {
        *g = Some((std::time::Instant::now(), stem.to_string()));
    }
}

pub(super) fn dg_bg_info() -> (Option<u128>, String) {
    match DG_LAST_BG.lock().ok().and_then(|g| g.as_ref().map(|(t, s)| (t.elapsed().as_millis(), s.clone()))) {
        Some((ms, s)) => (Some(ms), s),
        None => (None, String::new()),
    }
}

/// Logs .zbm (640x480 R16) depth uploads relative to HD backgrounds and triggers optional frame capture.
pub(super) fn dg_zbm_upload(name: &str, tex: u32, ifmt: i32, md5: &str) {
    DG_ZBM_TEX.store(tex, Relaxed);
    let prev_ms = DG_LAST_Z.lock().ok().and_then(|mut g| g.replace(std::time::Instant::now()).map(|t| t.elapsed().as_millis()));
    let (bg_ms, bg_stem) = dg_bg_info();
    let zname = DG_ZBM_NAME.lock().map(|n| n.clone()).unwrap_or_default();
    let hd: Vec<String> = UPGRADED.try_lock().map(|u| u.values().map(|e| e.stem.clone()).collect()).unwrap_or_default();
    let n = DG_ZBM_N.fetch_add(1, Relaxed) + 1;
    if n <= 400 {
        log(&format!(
            "diag: zbm upload #{} f{} {} tex={} 640x480 ifmt={:#x} md5={} last .zbm opened={} | HD background: last {} ({} ms ago), HD texture now: [{}] | {} | previous zbm upload {} ms ago | active unit {}, engine sampler on that unit {}",
            n,
            FRAME.load(Relaxed),
            name,
            tex,
            ifmt,
            md5,
            if zname.is_empty() { "(none)" } else { &zname },
            if bg_stem.is_empty() { "(none)" } else { &bg_stem },
            bg_ms.map(|m| m.to_string()).unwrap_or_else(|| "never".into()),
            hd.join(","),
            diag::order_text(bg_ms, Some(0)),
            prev_ms.map(|m| m.to_string()).unwrap_or_else(|| "never".into()),
            CUR_UNIT.load(Relaxed),
            SAMPL[CUR_UNIT.load(Relaxed).min(15) as usize].load(Relaxed)
        ));
    }
    if T_GL_TRACE.load(Relaxed) && DG_ZBM_CAPS.fetch_add(1, Relaxed) < 1 {
        start_capture("zbm upload");
    }
    zt_zbm_upload("full zbm upload");
}

/// Tracks FBO color/depth attachment reassignments across the Z pass and G-buffer pass.
/// therefore at the time of the probe the R32F is detached. The last R32F attached is remembered per size (w, h) -> tex.
pub(super) static DG_R32_LAST: Mutex<BTreeMap<(i32, i32), u32>> = Mutex::new(BTreeMap::new());
/// Last frame each R32F texture was attached (masks only read R32F textures from the current frame).
pub(super) static DG_R32_FRAME: Mutex<BTreeMap<u32, u32>> = Mutex::new(BTreeMap::new());
/// Suppresses depth readbacks (zp_read) until this frame after a window or resolution change.
pub(super) static ZP_SKIP_UNTIL: AtomicU32 = AtomicU32::new(0);
/// frames to wait after a window change
pub(super) const ZP_SKIP_FRAMES: u32 = 30;

/// window change (full screen <-> window, sizes, context): the R32F are forgotten and zp_read is skipped for some frames
pub(super) fn zp_window_changed(why: &str) {
    if let Ok(mut m) = DG_R32_LAST.lock() {
        m.clear();
    }
    if let Ok(mut m) = DG_R32_FRAME.lock() {
        m.clear();
    }
    let f = FRAME.load(Relaxed);
    ZP_SKIP_UNTIL.store(f.wrapping_add(ZP_SKIP_FRAMES), Relaxed);
    log(&format!("zprobe: {} at f{}: R32F forgotten, depth reads suspended for {} frames", why, f, ZP_SKIP_FRAMES));
}

pub(super) fn dg_attach(target: u32, att: u32, id: u32, lvl: i32, rb: bool) {
    if id != 0 && !rb && lvl >= 0 {
        if let Ok(d) = TEXDIM.try_lock() {
            if let Some(v) = d.get(&id).filter(|v| v.2 == 0x822E) {
                let k = (v.0, v.1);
                drop(d);
                if let Ok(mut m) = DG_R32_LAST.try_lock() {
                    m.insert(k, id);
                }
                if let Ok(mut m) = DG_R32_FRAME.try_lock() {
                    m.insert(id, FRAME.load(Relaxed));
                }
            }
        }
    }
    let fbo = if target == 0x8CA8 { CUR_RFBO.load(Relaxed) } else { CUR_FBO.load(Relaxed) };
    let Ok(mut m) = DG_FBO.try_lock() else { return };
    let e = m.entry(fbo).or_default();
    let new = if id == 0 { None } else { Some((id, if rb { -1 } else { lvl })) };
    let old = e.get(&att).cloned();
    if old == new {
        return;
    }
    match new {
        Some(v) => {
            e.insert(att, v);
        }
        None => {
            e.remove(&att);
        }
    }
    drop(m);
    if DG_ATT_LOGGED.fetch_add(1, Relaxed) < 500 {
        log(&format!(
            "diag: FBO {} attachment {} = {} (f{})",
            fbo,
            diag::att_name(att),
            match new {
                None => "(detached)".to_string(),
                Some((i, l)) if l < 0 => format!("renderbuffer {}", i),
                Some((i, l)) => format!("tex {} {} level {}", i, dg_tex_desc(i), l),
            },
            FRAME.load(Relaxed)
        ));
    }
}

pub(super) unsafe extern "system" fn fb_tex2d_hook(t: u32, att: u32, tt: u32, tex: u32, lvl: i32) {
    let orig: unsafe extern "system" fn(u32, u32, u32, u32, i32) = std::mem::transmute(ORIG_FBTEX2D.load(Relaxed));
    let _ = catch_unwind(AssertUnwindSafe(|| dg_attach(t, att, tex, lvl, false)));
    orig(t, att, tt, tex, lvl);
}
pub(super) unsafe extern "system" fn fb_tex_hook(t: u32, att: u32, tex: u32, lvl: i32) {
    let orig: unsafe extern "system" fn(u32, u32, u32, i32) = std::mem::transmute(ORIG_FBTEX.load(Relaxed));
    let _ = catch_unwind(AssertUnwindSafe(|| dg_attach(t, att, tex, lvl, false)));
    orig(t, att, tex, lvl);
}
pub(super) unsafe extern "system" fn fb_rb_hook(t: u32, att: u32, rbt: u32, rb: u32) {
    let orig: unsafe extern "system" fn(u32, u32, u32, u32) = std::mem::transmute(ORIG_FBRB.load(Relaxed));
    let _ = catch_unwind(AssertUnwindSafe(|| dg_attach(t, att, rb, 0, true)));
    orig(t, att, rbt, rb);
}
pub(super) unsafe extern "system" fn draw_buffers_hook(n: i32, bufs: *const u32) {
    let orig: unsafe extern "system" fn(i32, *const u32) = std::mem::transmute(ORIG_DRAWBUFS.load(Relaxed));
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if !bufs.is_null() && n > 0 && n <= 16 {
            let v: Vec<u32> = (0..n as usize).map(|i| *bufs.add(i)).collect();
            let fbo = CUR_FBO.load(Relaxed);
            if let Ok(mut m) = DG_DRAWBUF.try_lock() {
                if m.get(&fbo) != Some(&v) {
                    m.insert(fbo, v.clone());
                    if DG_ATT_LOGGED.fetch_add(1, Relaxed) < 500 {
                        log(&format!("diag: FBO {} glDrawBuffers [{}] (f{})", fbo, v.iter().map(|b| diag::att_name(*b)).collect::<Vec<_>>().join(","), FRAME.load(Relaxed)));
                    }
                }
            }
        }
    }));
    orig(n, bufs);
}
pub(super) unsafe extern "system" fn blit_hook(sx0: i32, sy0: i32, sx1: i32, sy1: i32, dx0: i32, dy0: i32, dx1: i32, dy1: i32, mask: u32, filter: u32) {
    let orig: unsafe extern "system" fn(i32, i32, i32, i32, i32, i32, i32, i32, u32, u32) = std::mem::transmute(ORIG_BLIT.load(Relaxed));
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if DG_BLIT_LOGGED.fetch_add(1, Relaxed) < 150 {
            let (r, d) = (CUR_RFBO.load(Relaxed), CUR_FBO.load(Relaxed));
            log(&format!(
                "diag: glBlitFramebuffer f{} read FBO {} [{}] -> write FBO {} [{}] mask={:#x}{} filter={:#x} src=({},{})-({},{}) dst=({},{})-({},{})",
                FRAME.load(Relaxed), r, dg_fbo_att(r), d, dg_fbo_att(d), mask, if mask & 0x100 != 0 { " (copies the DEPTH)" } else { "" }, filter, sx0, sy0, sx1, sy1, dx0, dy0, dx1, dy1
            ));
        }
    }));
    orig(sx0, sy0, sx1, sy1, dx0, dy0, dx1, dy1, mask, filter);
}
pub(super) unsafe extern "system" fn rb_storage_hook(t: u32, f: u32, w: i32, h: i32) {
    let orig: unsafe extern "system" fn(u32, u32, i32, i32) = std::mem::transmute(ORIG_RBSTORE.load(Relaxed));
    if DG_ATT_LOGGED.fetch_add(1, Relaxed) < 500 {
        log(&format!("diag: glRenderbufferStorage format {:#x} ({}) {}x{} (f{})", f, diag::ifmt_name(f as i32), w, h, FRAME.load(Relaxed)));
    }
    orig(t, f, w, h);
}

/// For every draw with diag on: who reads/writes depth textures and, if the program is `z_quad_p`, the `diag: zdraw` line.
pub(super) fn diag_draw(kind: &str, count: i32) {
    if !T_DIAG.load(Relaxed) {
        return;
    }
    DG_DRAWS.fetch_add(1, Relaxed);
    let prog = CUR_PROG.load(Relaxed);
    let fbo = CUR_FBO.load(Relaxed);
    let frame = FRAME.load(Relaxed);
    let is_z = dg_prog_is_z(prog);
    zs_draw(prog, is_z);
    let atts: Vec<(u32, u32, i32)> = DG_FBO.try_lock().ok().and_then(|m| m.get(&fbo).map(|a| a.iter().map(|(k, (t, l))| (*k, *t, *l)).collect())).unwrap_or_default();
    let fmts: BTreeMap<u32, (i32, i32, i32)> = match TEXDIM.try_lock() {
        Ok(d) => {
            let mut m = BTreeMap::new();
            for (_, t, l) in &atts {
                if *l >= 0 {
                    if let Some(v) = d.get(t) {
                        m.insert(*t, *v);
                    }
                }
            }
            for u in 0..16 {
                let id = BOUND[u].load(Relaxed);
                if let Some(v) = d.get(&id) {
                    m.insert(id, *v);
                }
            }
            m
        }
        Err(_) => BTreeMap::new(),
    };
    let zbm = DG_ZBM_TEX.load(Relaxed);
    let name = || prog_name(prog); // lazy: costs only when a line is needed
    let mut firsts: Vec<String> = Vec::new();
    if let Ok(mut g) = DG_BOOK.try_lock() {
        let book = g.get_or_insert_with(|| diag::UseBook::new(400));
        for (att, t, l) in &atts {
            if *l >= 0 {
                if let Some((w, h, f)) = fmts.get(t) {
                    if diag::interesting(*f) && book.note(1, prog, fbo, *t, frame) {
                        firsts.push(format!("diag: WRITES prog={}({}) on FBO {} attachment {} tex={} ({}x{} {}) f{}", prog, name(), fbo, diag::att_name(*att), t, w, h, diag::ifmt_name(*f), frame));
                    }
                }
            }
        }
        for u in 0..16usize {
            let id = BOUND[u].load(Relaxed);
            if id == 0 {
                continue;
            }
            if id == zbm && book.note(2, prog, fbo, id, frame) {
                firsts.push(format!("diag: READS-ZBM prog={}({}) unit {} tex={} (the 640x480 R16 zbm) write FBO {} [{}] f{}", prog, name(), u, id, fbo, dg_fbo_att(fbo), frame));
            }
            if let Some((w, h, f)) = fmts.get(&id) {
                if diag::interesting(*f) && id != zbm && book.note(0, prog, fbo, id, frame) {
                    firsts.push(format!("diag: READS prog={}({}) unit {} tex={} ({}x{} {}) write FBO {} f{}", prog, name(), u, id, w, h, diag::ifmt_name(*f), fbo, frame));
                }
            }
        }
    }
    for l in firsts {
        if DG_LOGN.fetch_add(1, Relaxed) < DG_LOG_MAX {
            log(&l);
        }
    }
    if is_z {
        if DG_ZD_LAST_FRAME.swap(frame, Relaxed) != frame {
            DG_ZD_FRAMES.fetch_add(1, Relaxed);
        }
        let last_zd = DG_LAST_ZD.lock().ok().and_then(|mut g| g.replace(std::time::Instant::now()).map(|t| t.elapsed().as_millis()));
        let n = DG_ZD_N.fetch_add(1, Relaxed) + 1;
        if n <= 500 {
            let mut units = String::new();
            for u in 0..8usize {
                let id = BOUND[u].load(Relaxed);
                if id == 0 {
                    continue;
                }
                let d = fmts.get(&id).map(|(w, h, f)| format!("({}x{} {})", w, h, if diag::ifmt_name(*f).is_empty() { format!("{:#x}", f) } else { diag::ifmt_name(*f).to_string() })).unwrap_or_default();
                units.push_str(&format!(" u{}={}{}{}/{}", u, id, d, if id == zbm { "[ZBM]" } else { "" }, dg_samp_desc(u)));
            }
            let (bg_ms, bg_stem) = dg_bg_info();
            let z_ms = DG_LAST_Z.lock().ok().and_then(|g| g.map(|t| t.elapsed().as_millis()));
            let att: Vec<String> = atts.iter().map(|(a, t, l)| if *l < 0 { format!("{}=rb{}", diag::att_name(*a), t) } else { format!("{}=tex{}{}", diag::att_name(*a), t, fmts.get(t).map(|(w, h, f)| format!("({}x{} {})", w, h, diag::ifmt_name(*f))).unwrap_or_default()) }).collect();
            log(&format!(
                "diag: zdraw #{} f{} {} prog={}({}) n={} fbo={} attachments=[{}] vp={}x{} units:{} | last .zbm opened={} | HD background: last {} ({} ms ago); zbm upload {} ms ago; {}; previous Z draw {} ms ago",
                n,
                frame,
                kind,
                prog,
                name(),
                count,
                fbo,
                att.join(","),
                VP_W.load(Relaxed),
                VP_H.load(Relaxed),
                units,
                DG_ZBM_NAME.lock().map(|s| s.clone()).unwrap_or_default(),
                if bg_stem.is_empty() { "(none)" } else { &bg_stem },
                bg_ms.map(|m| m.to_string()).unwrap_or_else(|| "never".into()),
                z_ms.map(|m| m.to_string()).unwrap_or_else(|| "never".into()),
                diag::order_text(bg_ms, z_ms),
                last_zd.map(|m| m.to_string()).unwrap_or_else(|| "never".into())
            ));
        }
    }
}

pub(super) fn dg_summary(why: &str) {
    let lines = {
        let Ok(g) = DG_BOOK.lock() else { return };
        match g.as_ref() {
            Some(b) if !b.is_empty() => b.summary(&|p| prog_name(p), &|t| dg_tex_desc(t)),
            _ => Vec::new(),
        }
    };
    let mut block = vec![format!(
        "diag: summary ({}) frame {}: {} depth read/write entries; total Z draws {} over {} frames; zbm uploads {} (a single block in the log)",
        why,
        FRAME.load(Relaxed),
        lines.len(),
        DG_ZD_N.load(Relaxed),
        DG_ZD_FRAMES.load(Relaxed),
        DG_ZBM_N.load(Relaxed)
    )];
    block.extend(lines);
    log_block(&block);
}

/// Logs GL_RENDERER/VENDOR/VERSION once and periodic 5-second perf windows.
pub(super) fn dg_swap() {
    if !DG_RENDERER_DONE.swap(true, Relaxed) {
        let gs = unsafe { gl_fn("glGetString") };
        if gs != 0 {
            let f: unsafe extern "system" fn(u32) -> *const c_char = unsafe { std::mem::transmute(gs) };
            let g = |n: u32| -> String {
                let p = unsafe { f(n) };
                if p.is_null() {
                    "(empty)".to_string()
                } else {
                    unsafe { CStr::from_ptr(p) }.to_string_lossy().to_string()
                }
            };
            log(&format!("gl: renderer={} vendor={} version={} glsl={} (frame {})", g(0x1F01), g(0x1F00), g(0x1F02), g(0x8B8C), FRAME.load(Relaxed)));
        } else {
            log("gl: glGetString not found: renderer not read");
        }
    }
    let now = std::time::Instant::now();
    let stats = {
        let Ok(mut g) = DG_PERF.lock() else { return };
        let e = g.get_or_insert_with(|| (now, diag::Perf::default()));
        let dt = now.duration_since(e.0).as_secs_f64() * 1000.0;
        e.0 = now;
        e.1.push(dt, 5000.0)
    };
    if let Some(s) = stats {
        let fx_on = FX.lock().ok().and_then(|g| g.map(|p| p.active())).unwrap_or(false);
        let draws = DG_DRAWS.swap(0, Relaxed);
        let zf = DG_ZD_FRAMES.load(Relaxed);
        log(&format!(
            "perf: {} frames in {:.0} ms: average {:.2} ms ({:.1} fps), p99 {:.2} ms, max {:.2} ms; {:.0} draws/frame; frames with a Z draw (total) {}; fx_effects={} hd_images={}; vp={}x{}; {}",
            s.frames,
            s.window_ms,
            s.avg_ms,
            s.fps,
            s.p99_ms,
            s.max_ms,
            draws as f64 / s.frames.max(1) as f64,
            zf,
            fx_on,
            T_HD_IMAGES.load(Relaxed),
            VP_W.load(Relaxed),
            VP_H.load(Relaxed),
            {
                let z = zf_perf_text();
                if let Ok(mut l) = ZF_LAST_TEXT.lock() {
                    *l = z.clone();
                }
                z
            }
        ));
    }
    let f = FRAME.load(Relaxed);
    if f % 1500 == 0 && DG_SUMMARIES.fetch_add(1, Relaxed) < 12 {
        dg_summary("periodic");
    }
}

pub(super) unsafe fn read_sources(count: i32, strs: *const *const c_char, lens: *const i32) -> String {
    let mut out: Vec<u8> = Vec::new();
    for i in 0..count.max(0) as usize {
        let p = *strs.add(i);
        if p.is_null() {
            continue;
        }
        let l = if lens.is_null() { -1 } else { *lens.add(i) };
        if l < 0 {
            out.extend_from_slice(CStr::from_ptr(p).to_bytes());
        } else {
            out.extend_from_slice(std::slice::from_raw_parts(p as *const u8, l as usize));
        }
    }
    String::from_utf8_lossy(&out).to_string()
}

pub(super) unsafe extern "system" fn shader_source_hook(sh: u32, count: i32, strs: *const *const c_char, lens: *const i32) {
    let orig: ShaderSource = std::mem::transmute(ORIG_SHSRC.load(Relaxed));
    let r = catch_unwind(AssertUnwindSafe(|| -> Option<CString> {
        let st = STATE.get()?;
        let src = read_sources(count, strs, lens);
        let md5 = crate::md5_of(src.as_bytes());
        let name = st.shnames.get(&md5).cloned();
        let patched = if T_SHADER_FIX.load(Relaxed) { crate::shaderfix::patch_565_linear(&src) } else { None };
        let zp = if patched.is_none() && ZF_PATCH_ON.load(Relaxed) { crate::depthfix::patch_z_quad(&src, &md5) } else { None };
        // the present quad is patched for Q2 (wide) and/or the game CAS (game_cas on at startup); retrorbis_gcas = 0 -> sample
        let gq = GCAS_PATCH_ON.load(Relaxed);
        let wp = if patched.is_none() && zp.is_none() && (WIDE_ON.load(Relaxed) || gq) { crate::wide::patch_gamma_quad(&src, &md5, gq) } else { None };
        if wp.is_some() {
            if WIDE_ON.load(Relaxed) {
                log_verbose(&format!("shader: id={} md5={} -> Q2 PATCH (textured_gamma_quad_p, fake 16:9)", sh, md5));
            }
            if gq {
                GCAS_PATCHED.store(true, Relaxed);
                GCAS_SH.store(sh, Relaxed);
                log_verbose(&format!("shader: id={} md5={} -> game CAS patch (textured_gamma_quad_p: uniform retrorbis_gcas, 0 = the game's own sample)", sh, md5));
            }
        }
        // Patch textured_quad_p for 16:9 movie curve, debanding, and CAS (uniform 0 = identical to original).
        let mp = if patched.is_none() && zp.is_none() && wp.is_none() && MFX_PATCH_ON.load(Relaxed) { crate::moviefx::patch_movie_quad(&src, &md5) } else { None };
        if mp.is_some() {
            MFX_PATCHED.store(true, Relaxed);
            log_verbose(&format!("shader: id={} md5={} -> movie PATCH (textured_quad_p, 16:9 curve + debanding + CAS only on the movie quad)", sh, md5));
        }
        if zp.is_some() {
            ZF_ANY.store(true, Relaxed);
            log_verbose(&format!("shader: id={} md5={} -> PATCH Z HD (z_quad, hd_depth)", sh, md5));
        }
        if DUMPED.lock().ok()?.insert(md5.clone()) {
            #[cfg(feature = "dev-tools")]
            if T_GL_TRACE.load(Relaxed) {
                let d = format!("{}\\shaders", crate::paths::dumps(&st.dir));
                let _ = std::fs::create_dir_all(&d);
                let _ = std::fs::write(format!("{}\\{}.glsl", d, md5), src.as_bytes());
            }
            log_verbose(&format!("shader: id={} md5={} {} bytes, name={}{}", sh, md5, src.len(), name.as_deref().unwrap_or("(not in table)"), if patched.is_some() { " -> HD background PATCH" } else { "" }));
        }
        SHADERS.lock().ok()?.insert(sh, ShInfo { md5, original: src, patched: patched.is_some(), zfix: zp.is_some(), wfix: wp.is_some() || mp.is_some() });
        patched.or(zp).or(wp).or(mp).and_then(|p| CString::new(p).ok())
    }))
    .unwrap_or(None);
    match r {
        Some(cs) => {
            let p = cs.as_ptr();
            orig(sh, 1, &p, std::ptr::null());
        }
        None => orig(sh, count, strs, lens),
    }
}

pub(super) unsafe extern "system" fn compile_hook(sh: u32) {
    let orig: U32Fn = std::mem::transmute(ORIG_COMPILE.load(Relaxed));
    orig(sh);
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let was = SHADERS.lock().ok().map(|s| s.get(&sh).map(|i| i.patched || i.zfix || i.wfix).unwrap_or(false)).unwrap_or(false);
        if !was {
            return;
        }
        let wgp = gl_fn("wglGetProcAddress");
        if wgp == 0 {
            return;
        }
        let w: WglGetProcAddress = std::mem::transmute(wgp);
        let gsi = w(b"glGetShaderiv\0".as_ptr() as *const c_char);
        if gsi < 4 {
            return;
        }
        let gsi: GetShaderiv = std::mem::transmute(gsi);
        let mut ok = 0i32;
        gsi(sh, 0x8B81, &mut ok);
        if ok != 0 {
            log_verbose(&format!("shader: id={} HD patch compiled fine", sh));
            return;
        }
        let gil = w(b"glGetShaderInfoLog\0".as_ptr() as *const c_char);
        if gil >= 4 {
            let gil: GetShaderInfoLog = std::mem::transmute(gil);
            let mut buf = vec![0 as c_char; 2048];
            let mut n = 0i32;
            gil(sh, 2047, &mut n, buf.as_mut_ptr());
            log(&format!("shader: id={} HD patch does NOT compile: {}", sh, CStr::from_ptr(buf.as_ptr()).to_string_lossy().trim()));
        }
        // the present shader with the game CAS does not compile: game CAS off for the session, and with 16:9 on
        // the shader is rebuilt with the patch (Q2 only) so the 16:9 view is not lost; otherwise the original source below
        if GCAS_SH.load(Relaxed) == sh && GCAS_PATCHED.swap(false, Relaxed) {
            GCAS_FAILED.store(true, Relaxed);
            log(&format!("game fx: shader id={} with the game CAS does not compile: game sharpening off for this session", sh));
            if WIDE_ON.load(Relaxed) {
                let q2 = SHADERS.lock().ok().and_then(|s| s.get(&sh).map(|i| (i.original.clone(), i.md5.clone()))).and_then(|(o, m)| crate::wide::patch_gamma_quad(&o, &m, false));
                if let Some(cs) = q2.and_then(|s| CString::new(s).ok()) {
                    let ss: ShaderSource = std::mem::transmute(ORIG_SHSRC.load(Relaxed));
                    let p = cs.as_ptr();
                    ss(sh, 1, &p, std::ptr::null());
                    orig(sh);
                    let mut ok2 = 0i32;
                    gsi(sh, 0x8B81, &mut ok2);
                    if ok2 != 0 {
                        log(&format!("game fx: shader id={} rebuilt with the Q2 patch only", sh));
                        return;
                    }
                }
            }
        }
        // Fallback: original shader source.
        let orig_src = SHADERS.lock().ok().and_then(|mut s| s.get_mut(&sh).map(|i| { i.patched = false; i.zfix = false; i.wfix = false; i.original.clone() }));
        if let Some(src) = orig_src {
            if let Ok(cs) = CString::new(src) {
                let ss: ShaderSource = std::mem::transmute(ORIG_SHSRC.load(Relaxed));
                let p = cs.as_ptr();
                ss(sh, 1, &p, std::ptr::null());
                orig(sh);
                log(&format!("shader: id={} original source restored", sh));
            }
        }
    }));
}

pub(super) unsafe extern "system" fn attach_hook(p: u32, s: u32) {
    let orig: U32U32Fn = std::mem::transmute(ORIG_ATTACH.load(Relaxed));
    if let Ok(mut m) = PROGS.lock() {
        m.entry(p).or_default().push(s);
    }
    orig(p, s);
}
pub(super) unsafe extern "system" fn use_program_hook(p: u32) {
    let orig: U32Fn = std::mem::transmute(ORIG_USEPROG.load(Relaxed));
    CUR_PROG.store(p, Relaxed);
    // the ESC menu must not be graded. A scene frame (room, also without characters) draws the Z quad (z_quad_p)
    // at every frame; the menu does not (3 measured runs: 0 Z draws in the windows with 19-22 draws/frame). The last frame with that program is remembered.
    if p != 0 && catch_unwind(AssertUnwindSafe(|| dg_prog_is_z(p))).unwrap_or(false) {
        SCENE_FRAME.store(FRAME.load(Relaxed), Relaxed);
        Z_ROOM_GEN.store(ROOM_GEN.load(Relaxed), Relaxed);
    } else if p != 0 && catch_unwind(AssertUnwindSafe(|| prog_is_char_light(p))).unwrap_or(false) {
        CHAR_FRAME.store(FRAME.load(Relaxed), Relaxed);   // animated scene without Z (su_0)
    }
    orig(p);
}
pub(super) unsafe extern "system" fn bind_fbo_hook(t: u32, f: u32) {
    let orig: U32U32Fn = std::mem::transmute(ORIG_BINDFBO.load(Relaxed));
    if t == 0x8D40 || t == 0x8CA9 {
        CUR_FBO.store(f, Relaxed);
    }
    if t == 0x8D40 || t == 0x8CA8 {
        CUR_RFBO.store(f, Relaxed);
    }
    if T_DIAG.load(Relaxed) && CAP.load(Relaxed) > 0 && CAP.fetch_sub(1, Relaxed) > 0 {
        log(&format!("cap: f{} glBindFramebuffer target={:#x} fbo={} att=[{}] (current prog {})", FRAME.load(Relaxed), t, f, dg_fbo_att(f), CUR_PROG.load(Relaxed)));
    }
    orig(t, f);
}
pub(super) unsafe extern "system" fn active_texture_hook(t: u32) {
    let orig: U32Fn = std::mem::transmute(ORIG_ACTTEX.load(Relaxed));
    CUR_UNIT.store(t.wrapping_sub(0x84C0).min(15), Relaxed);
    orig(t);
}
pub(super) unsafe extern "system" fn bind_sampler_hook(u: u32, s: u32) {
    let orig: U32U32Fn = std::mem::transmute(ORIG_BINDSAMP.load(Relaxed));
    if (u as usize) < 16 {
        SAMPL[u as usize].store(s, Relaxed);
    }
    if s != 0 && SAMP_LOGGED.fetch_add(1, Relaxed) < 40 {
        log_verbose(&format!("gl: glBindSampler unit {} sampler {} (sampler objects ignore the texture parameters!)", u, s));
    }
    orig(u, s);
}
pub(super) unsafe extern "system" fn bind_samplers_hook(first: u32, count: i32, ids: *const u32) {
    let orig: unsafe extern "system" fn(u32, i32, *const u32) = std::mem::transmute(ORIG_BINDSAMPS.load(Relaxed));
    if !ids.is_null() && count > 0 && count <= 16 {
        for i in 0..count as usize {
            let u = first as usize + i;
            if u < 16 {
                SAMPL[u].store(*ids.add(i), Relaxed);
            }
        }
    }
    orig(first, count, ids);
}
pub(super) unsafe extern "system" fn sampler_param_hook(s: u32, p: u32, v: i32) {
    let orig: SamplerParam = std::mem::transmute(ORIG_SAMPPAR.load(Relaxed));
    if T_DIAG.load(Relaxed) && (0x2800..=0x2803).contains(&p) {
        if let Ok(mut m) = DG_SAMP.try_lock() {
            let e = m.entry(s).or_insert([0; 4]);
            e[(p - 0x2800) as usize] = v;
        }
    }
    if SAMP_LOGGED.fetch_add(1, Relaxed) < 80 {
        log_verbose(&format!("gl: glSamplerParameteri sampler {} pname={:#x} value={:#x}", s, p, v));
    }
    orig(s, p, v);
}
pub(super) unsafe extern "system" fn draw_elements_hook(mode: u32, count: i32, ty: u32, idx: *const c_void) {
    let orig: unsafe extern "system" fn(u32, i32, u32, *const c_void) = std::mem::transmute(ORIG_DRAWEL.load(Relaxed));
    let _ = catch_unwind(AssertUnwindSafe(|| diag_draw("glDrawElements", count)));
    if T_WDIAG.load(Relaxed) {
        let _ = catch_unwind(AssertUnwindSafe(|| wd_draw("glDrawElements", mode, count)));
    }
    if T_SDIAG.load(Relaxed) {
        let _ = catch_unwind(AssertUnwindSafe(|| sd_draw("glDrawElements", mode, count)));
    }
    cap_draw("glDrawElements", mode, count);
    let wa = catch_unwind(AssertUnwindSafe(|| wide_pre(count, 0))).unwrap_or(WideAct::None);
    if matches!(wa, WideAct::Skip) {
        return;
    }
    let m = catch_unwind(AssertUnwindSafe(|| pre_draw())).unwrap_or(0);
    let zm = catch_unwind(AssertUnwindSafe(|| zfix_pre())).unwrap_or(0);
    let sc = catch_unwind(AssertUnwindSafe(|| scene_pre())).unwrap_or(false);
    orig(mode, count, ty, idx);
    if sc {
        unsafe { retrorbis_scene_post() };
    }
    let _ = catch_unwind(AssertUnwindSafe(|| zfix_post(zm)));
    post_draw(m);
    unsafe { wide_post(wa) };
}
pub(super) unsafe extern "system" fn draw_arrays_hook(mode: u32, first: i32, count: i32) {
    let orig: unsafe extern "system" fn(u32, i32, i32) = std::mem::transmute(ORIG_DRAWARR.load(Relaxed));
    let _ = catch_unwind(AssertUnwindSafe(|| diag_draw("glDrawArrays", count)));
    if T_WDIAG.load(Relaxed) {
        let _ = catch_unwind(AssertUnwindSafe(|| wd_draw("glDrawArrays", mode, count)));
    }
    if T_SDIAG.load(Relaxed) {
        let _ = catch_unwind(AssertUnwindSafe(|| sd_draw("glDrawArrays", mode, count)));
    }
    cap_draw("glDrawArrays", mode, count);
    let wa = catch_unwind(AssertUnwindSafe(|| wide_pre(count, first))).unwrap_or(WideAct::None);
    if matches!(wa, WideAct::Skip) {
        return;
    }
    let m = catch_unwind(AssertUnwindSafe(|| pre_draw())).unwrap_or(0);
    let zm = catch_unwind(AssertUnwindSafe(|| zfix_pre())).unwrap_or(0);
    let sc = catch_unwind(AssertUnwindSafe(|| scene_pre())).unwrap_or(false);
    orig(mode, first, count);
    if sc {
        unsafe { retrorbis_scene_post() };
    }
    let _ = catch_unwind(AssertUnwindSafe(|| zfix_post(zm)));
    post_draw(m);
    unsafe { wide_post(wa) };
}
pub(super) unsafe extern "system" fn draw_range_hook(mode: u32, a: u32, b: u32, count: i32, ty: u32, idx: *const c_void) {
    let orig: unsafe extern "system" fn(u32, u32, u32, i32, u32, *const c_void) = std::mem::transmute(ORIG_DRAWRANGE.load(Relaxed));
    let _ = catch_unwind(AssertUnwindSafe(|| diag_draw("glDrawRangeElements", count)));
    if T_WDIAG.load(Relaxed) {
        let _ = catch_unwind(AssertUnwindSafe(|| wd_draw("glDrawRangeElements", mode, count)));
    }
    if T_SDIAG.load(Relaxed) {
        let _ = catch_unwind(AssertUnwindSafe(|| sd_draw("glDrawRangeElements", mode, count)));
    }
    cap_draw("glDrawRangeElements", mode, count);
    let wa = catch_unwind(AssertUnwindSafe(|| wide_pre(count, 0))).unwrap_or(WideAct::None);
    if matches!(wa, WideAct::Skip) {
        return;
    }
    let m = catch_unwind(AssertUnwindSafe(|| pre_draw())).unwrap_or(0);
    let zm = catch_unwind(AssertUnwindSafe(|| zfix_pre())).unwrap_or(0);
    let sc = catch_unwind(AssertUnwindSafe(|| scene_pre())).unwrap_or(false);
    orig(mode, a, b, count, ty, idx);
    if sc {
        unsafe { retrorbis_scene_post() };
    }
    let _ = catch_unwind(AssertUnwindSafe(|| zfix_post(zm)));
    post_draw(m);
    unsafe { wide_post(wa) };
}
pub(super) unsafe extern "system" fn draw_bv_hook(mode: u32, count: i32, ty: u32, idx: *const c_void, base: i32) {
    let orig: unsafe extern "system" fn(u32, i32, u32, *const c_void, i32) = std::mem::transmute(ORIG_DRAWBV.load(Relaxed));
    let _ = catch_unwind(AssertUnwindSafe(|| diag_draw("glDrawElementsBaseVertex", count)));
    if T_WDIAG.load(Relaxed) {
        let _ = catch_unwind(AssertUnwindSafe(|| wd_draw("glDrawElementsBaseVertex", mode, count)));
    }
    if T_SDIAG.load(Relaxed) {
        let _ = catch_unwind(AssertUnwindSafe(|| sd_draw("glDrawElementsBaseVertex", mode, count)));
    }
    cap_draw("glDrawElementsBaseVertex", mode, count);
    let wa = catch_unwind(AssertUnwindSafe(|| wide_pre(count, base))).unwrap_or(WideAct::None);
    if matches!(wa, WideAct::Skip) {
        return;
    }
    let m = catch_unwind(AssertUnwindSafe(|| pre_draw())).unwrap_or(0);
    let zm = catch_unwind(AssertUnwindSafe(|| zfix_pre())).unwrap_or(0);
    let sc = catch_unwind(AssertUnwindSafe(|| scene_pre())).unwrap_or(false);
    orig(mode, count, ty, idx, base);
    if sc {
        unsafe { retrorbis_scene_post() };
    }
    let _ = catch_unwind(AssertUnwindSafe(|| zfix_post(zm)));
    post_draw(m);
    unsafe { wide_post(wa) };
}
pub(super) unsafe extern "system" fn bind_texture_hook(t: u32, id: u32) {
    let orig: U32U32Fn = std::mem::transmute(ORIG_BINDTEX.load(Relaxed));
    if t == 0x0DE1 {
        BOUND[CUR_UNIT.load(Relaxed).min(15) as usize].store(id, Relaxed);
    }
    orig(t, id);
}
// ---------------------------------------------------------------- diagnostics (fake 16:9; src/wdiag.rs)
// Observation-only 16:9 diagnostics (gated behind diag_wide = true).
// Read: window/drawable/full screen (SDL), viewport and scissor of the game per frame, uniforms and uniform blocks
// Logs per-room program projections, quad vertices, and mouse state.
pub(super) static T_WDIAG: AtomicBool = AtomicBool::new(false);
pub(super) static ORIG_SCISSOR: AtomicUsize = AtomicUsize::new(0);
pub(super) static WD_VP: Mutex<Option<crate::wdiag::VpBook>> = Mutex::new(None);
pub(super) static WD_ROOM: Mutex<String> = Mutex::new(String::new());
pub(super) static WD_ROOM_SEQ: AtomicU32 = AtomicU32::new(0);
pub(super) static WD_ROOM_FRAME: AtomicU32 = AtomicU32::new(0);
pub(super) static WD_ROOM_PROGS: AtomicU32 = AtomicU32::new(0);
pub(super) static WD_ROOMS_DUMPED: AtomicU32 = AtomicU32::new(0);
pub(super) static WD_DONE: Mutex<BTreeMap<u32, u32>> = Mutex::new(BTreeMap::new());
pub(super) static WD_LINES: AtomicU32 = AtomicU32::new(0);
pub(super) static WD_VP_SEQ: AtomicU32 = AtomicU32::new(0);
pub(super) static WD_VP_LASTF: AtomicU32 = AtomicU32::new(0);
pub(super) static WD_VP_SUMS: AtomicU32 = AtomicU32::new(0);
pub(super) static WD_WIN_LAST: Mutex<Option<crate::wdiag::WinInfo>> = Mutex::new(None);
pub(super) static WD_WIN_N: AtomicU32 = AtomicU32::new(0);
pub(super) static WD_MOUSE_LAST: Mutex<Option<(i32, i32, u32)>> = Mutex::new(None);
pub(super) static WD_MOUSE_LASTF: AtomicU32 = AtomicU32::new(0);
pub(super) static WD_MOUSE_N: AtomicU32 = AtomicU32::new(0);
pub(super) static WD_SDL: Mutex<BTreeMap<&'static str, usize>> = Mutex::new(BTreeMap::new());
pub(super) static WD_GL: Mutex<BTreeMap<&'static str, usize>> = Mutex::new(BTreeMap::new());

#[repr(C)]
pub(super) struct SdlDisplayMode {
    pub(super) format: u32,
    pub(super) w: i32,
    pub(super) h: i32,
    pub(super) refresh_rate: i32,
    pub(super) driverdata: *mut c_void,
}

/// Writes 16:9 diagnostic lines up to wdiag::LINE_MAX, logging a notice when the cap is reached.
pub(super) fn wd_emit(lines: &[String]) {
    for l in lines {
        let n = WD_LINES.fetch_add(1, Relaxed);
        if n < crate::wdiag::LINE_MAX {
            log(l);
        } else if n == crate::wdiag::LINE_MAX {
            log("wdiag: line cap reached, the 16:9 diagnostics stay silent until the next session");
        }
    }
}

pub(super) fn wd_sdl(name: &'static str) -> usize {
    let Ok(mut m) = WD_SDL.lock() else { return 0 };
    *m.entry(name).or_insert_with(|| mod_proc("sdl2.dll", name))
}

pub(super) fn wd_gl(name: &'static str) -> usize {
    let Ok(mut m) = WD_GL.lock() else { return 0 };
    if let Some(p) = m.get(name) {
        if *p != 0 {
            return *p;
        }
    }
    let p = unsafe { real_gl(name) };
    m.insert(name, p);
    p
}

pub(super) fn wd_room_name() -> String {
    let r = WD_ROOM.lock().map(|r| r.clone()).unwrap_or_default();
    if r.is_empty() {
        "(no room: startup/menu)".to_string()
    } else {
        r
    }
}

/// Current room name (from HD background or .zbm); resets per-room diagnostic summaries on change.
pub(super) fn wd_room(name: &str) {
    let k = crate::wdiag::room_key(name);
    if k.is_empty() || k == "?" {
        return;
    }
    let changed = {
        let Ok(mut r) = WD_ROOM.lock() else { return };
        if *r == k {
            false
        } else {
            *r = k.clone();
            true
        }
    };
    if changed {
        let s = WD_ROOM_SEQ.fetch_add(1, Relaxed) + 1;
        WD_ROOM_PROGS.store(0, Relaxed);
        WD_ROOM_FRAME.store(FRAME.load(Relaxed), Relaxed);
        wd_emit(&[format!("wdiag: room -> {} (frame {}, change no. {})", k, FRAME.load(Relaxed), s)]);
        sprite_zone_enter(&k);
    }
}

pub(super) fn wd_vp_note(kind: u8, x: i32, y: i32, w: i32, h: i32) {
    if let Ok(mut g) = WD_VP.try_lock() {
        g.get_or_insert_with(Default::default).note(kind, CUR_FBO.load(Relaxed), x, y, w, h);
    }
}

pub(super) unsafe extern "system" fn scissor_hook(x: i32, y: i32, w: i32, h: i32) {
    let orig: unsafe extern "system" fn(i32, i32, i32, i32) = std::mem::transmute(ORIG_SCISSOR.load(Relaxed));
    if T_WDIAG.load(Relaxed) {
        wd_vp_note(1, x, y, w, h);
    }
    orig(x, y, w, h);
}

/// End-of-frame diagnostic hook: logs viewport, window (every 30 frames), and mouse (every 15 frames).
pub(super) fn wd_swap(win: *mut c_void) {
    let f = FRAME.load(Relaxed);
    if let Ok(mut g) = WD_VP.try_lock() {
        g.get_or_insert_with(Default::default).end_frame();
    }
    let seq = WD_ROOM_SEQ.load(Relaxed);
    let since = f.wrapping_sub(WD_ROOM_FRAME.load(Relaxed));
    let periodic = f.wrapping_sub(WD_VP_LASTF.load(Relaxed)) >= 1800;
    if (seq != WD_VP_SEQ.load(Relaxed) && since >= 90) || periodic {
        WD_VP_SEQ.store(seq, Relaxed);
        WD_VP_LASTF.store(f, Relaxed);
        if WD_VP_SUMS.fetch_add(1, Relaxed) < crate::wdiag::VP_SUMMARIES_MAX {
            let s = WD_VP.lock().ok().map(|mut g| g.get_or_insert_with(Default::default).take_summary()).unwrap_or_default();
            let items: Vec<String> = s.split("; ").map(|x| x.to_string()).collect();
            wd_emit(&crate::wdiag::chunk_lines(&format!("wdiag: game viewport/scissor f{} room {} ({})", f, wd_room_name(), if periodic { "periodic" } else { "new room" }), &items, crate::wdiag::LINE_LEN));
        }
    }
    if !win.is_null() && f % 30 == 0 {
        unsafe { wd_window(win) };
    }
    if f % 15 == 0 {
        unsafe { wd_mouse() };
    }
}

pub(super) unsafe fn wd_window(win: *mut c_void) {
    type Size = unsafe extern "C" fn(*mut c_void, *mut i32, *mut i32);
    let mut i = crate::wdiag::WinInfo { cursor: -1, relative: -1, display: -1, ..Default::default() };
    let p = wd_sdl("SDL_GetWindowSize");
    if p != 0 {
        let f: Size = std::mem::transmute(p);
        f(win, &mut i.win_w, &mut i.win_h);
    }
    let p = wd_sdl("SDL_GL_GetDrawableSize");
    if p != 0 {
        let f: Size = std::mem::transmute(p);
        f(win, &mut i.draw_w, &mut i.draw_h);
    }
    let p = wd_sdl("SDL_GetWindowFlags");
    if p != 0 {
        let f: unsafe extern "C" fn(*mut c_void) -> u32 = std::mem::transmute(p);
        i.flags = f(win);
    }
    let p = wd_sdl("SDL_GetWindowDisplayIndex");
    if p != 0 {
        let f: unsafe extern "C" fn(*mut c_void) -> i32 = std::mem::transmute(p);
        i.display = f(win);
    }
    let mut m = SdlDisplayMode { format: 0, w: 0, h: 0, refresh_rate: 0, driverdata: std::ptr::null_mut() };
    let p = wd_sdl("SDL_GetWindowDisplayMode");
    if p != 0 {
        let f: unsafe extern "C" fn(*mut c_void, *mut SdlDisplayMode) -> i32 = std::mem::transmute(p);
        if f(win, &mut m) == 0 {
            i.mode_w = m.w;
            i.mode_h = m.h;
            i.mode_hz = m.refresh_rate;
        }
    }
    let p = wd_sdl("SDL_GetDesktopDisplayMode");
    if p != 0 && i.display >= 0 {
        let f: unsafe extern "C" fn(i32, *mut SdlDisplayMode) -> i32 = std::mem::transmute(p);
        if f(i.display, &mut m) == 0 {
            i.desk_w = m.w;
            i.desk_h = m.h;
            i.desk_hz = m.refresh_rate;
        }
    }
    let p = wd_sdl("SDL_ShowCursor");
    if p != 0 {
        // -1 = SDL_QUERY: reads the state without changing it
        let f: unsafe extern "C" fn(i32) -> i32 = std::mem::transmute(p);
        i.cursor = f(-1);
    }
    let p = wd_sdl("SDL_GetRelativeMouseMode");
    if p != 0 {
        let f: unsafe extern "C" fn() -> i32 = std::mem::transmute(p);
        i.relative = f();
    }
    let changed = WD_WIN_LAST.lock().map(|mut g| if *g != Some(i) { *g = Some(i); true } else { false }).unwrap_or(false);
    if changed && WD_WIN_N.fetch_add(1, Relaxed) < 120 {
        wd_emit(&[format!("wdiag: window f{} room {}: {}", FRAME.load(Relaxed), wd_room_name(), i.line())]);
    }
}

pub(super) unsafe fn wd_mouse() {
    let p = wd_sdl("SDL_GetMouseState");
    if p == 0 || WD_MOUSE_N.load(Relaxed) >= crate::wdiag::MOUSE_MAX {
        return;
    }
    let f: unsafe extern "C" fn(*mut i32, *mut i32) -> u32 = std::mem::transmute(p);
    let (mut x, mut y) = (0i32, 0i32);
    let b = f(&mut x, &mut y);
    let fr = FRAME.load(Relaxed);
    let (moved, btn) = match WD_MOUSE_LAST.lock() {
        Ok(mut g) => {
            let r = match *g {
                Some((lx, ly, lb)) => ((lx, ly) != (x, y), lb != b),
                None => (true, b != 0),
            };
            *g = Some((x, y, b));
            r
        }
        Err(_) => return,
    };
    if !(btn || (moved && fr.wrapping_sub(WD_MOUSE_LASTF.load(Relaxed)) >= 60)) {
        return;
    }
    WD_MOUSE_LASTF.store(fr, Relaxed);
    WD_MOUSE_N.fetch_add(1, Relaxed);
    let w = WD_WIN_LAST.lock().ok().and_then(|g| *g).unwrap_or_default();
    wd_emit(&[format!(
        "wdiag: mouse f{} room {}: window {},{} buttons {:#x}{} -> {}",
        fr,
        wd_room_name(),
        x,
        y,
        b,
        if btn { " (button changed)" } else { "" },
        crate::wdiag::mouse_map(x, y, w.win_w, w.win_h, w.draw_w, w.draw_h)
    )]);
}

/// First draw of a program in this room: logs draw state, uniforms, uniform blocks, and quad vertices.
pub(super) fn wd_draw(kind: &str, mode: u32, count: i32) {
    let prog = CUR_PROG.load(Relaxed);
    if prog == 0 || WD_LINES.load(Relaxed) >= crate::wdiag::LINE_MAX {
        return;
    }
    let seq = WD_ROOM_SEQ.load(Relaxed);
    {
        let Ok(mut d) = WD_DONE.try_lock() else { return };
        if d.get(&prog) == Some(&seq) {
            return;
        }
        if WD_ROOM_PROGS.load(Relaxed) >= crate::wdiag::PROGS_PER_ROOM {
            return;
        }
        d.insert(prog, seq);
    }
    if WD_ROOM_PROGS.fetch_add(1, Relaxed) == 0 && WD_ROOMS_DUMPED.fetch_add(1, Relaxed) >= crate::wdiag::ROOMS_MAX {
        WD_ROOM_PROGS.store(crate::wdiag::PROGS_PER_ROOM, Relaxed);
        return;
    }
    unsafe { wd_dump(prog, kind, mode, count) };
}

pub(super) unsafe fn wd_ints(pname: u32, n: usize) -> Vec<i32> {
    let gi = gl_fn("glGetIntegerv");
    let mut v = vec![0i32; n.max(4)];
    if gi != 0 {
        let f: unsafe extern "system" fn(u32, *mut i32) = std::mem::transmute(gi);
        f(pname, v.as_mut_ptr());
    }
    v.truncate(n);
    v
}

/// Copies `n` bytes of the buffer `buf` from `off` (temporary bind on GL_COPY_READ_BUFFER, then the previous one is restored).
pub(super) unsafe fn wd_read_buffer(buf: u32, off: usize, n: usize) -> Option<Vec<u8>> {
    let (bb, gsd, gbp) = (wd_gl("glBindBuffer"), wd_gl("glGetBufferSubData"), wd_gl("glGetBufferParameteriv"));
    if buf == 0 || n == 0 || bb == 0 || gsd == 0 || gbp == 0 {
        return None;
    }
    let bind: unsafe extern "system" fn(u32, u32) = std::mem::transmute(bb);
    let sub: unsafe extern "system" fn(u32, isize, isize, *mut c_void) = std::mem::transmute(gsd);
    let par: unsafe extern "system" fn(u32, u32, *mut i32) = std::mem::transmute(gbp);
    const COPY_READ: u32 = 0x8F36;
    let old = wd_ints(COPY_READ, 1)[0];
    bind(COPY_READ, buf);
    let mut size = 0i32;
    par(COPY_READ, 0x8764, &mut size);
    let r = if size > 0 && off < size as usize {
        let k = n.min(size as usize - off);
        let mut v = vec![0u8; k];
        sub(COPY_READ, off as isize, k as isize, v.as_mut_ptr() as *mut c_void);
        Some(v)
    } else {
        None
    };
    bind(COPY_READ, old.max(0) as u32);
    r
}

pub(super) unsafe fn wd_dump(prog: u32, kind: &str, mode: u32, count: i32) {
    use crate::wdiag::*;
    let f = FRAME.load(Relaxed);
    let name = prog_name(prog);
    let room = wd_room_name();
    let fbo = CUR_FBO.load(Relaxed);
    let vp = wd_ints(0x0BA2, 4);
    let sb = wd_ints(0x0C10, 4);
    let sc_on = {
        let p = gl_fn("glIsEnabled");
        if p == 0 {
            false
        } else {
            let fe: unsafe extern "system" fn(u32) -> u8 = std::mem::transmute(p);
            fe(0x0C11) != 0
        }
    };
    let up: BTreeSet<u32> = UPGRADED.lock().map(|u| u.keys().cloned().collect()).unwrap_or_default();
    let dims = TEXDIM.lock().ok();
    let mut tx = String::new();
    for u in 0..16 {
        let id = BOUND[u].load(Relaxed);
        if id == 0 {
            continue;
        }
        let d = dims.as_ref().and_then(|d| d.get(&id).cloned());
        tx.push_str(&format!(" u{}={}{}{}", u, id, match d { Some((w, h, fm)) => format!("({}x{} {:#x})", w, h, fm), None => String::new() }, if up.contains(&id) { "[HD]" } else { "" }));
    }
    drop(dims);
    let att = if T_DIAG.load(Relaxed) { dg_fbo_att(fbo) } else { String::new() };
    wd_emit(&[format!(
        "wdiag: program {}({}) room {} f{} {} mode={:#x} n={} fbo={} [{}] vp={},{} {}x{} ({}) scissor {} {},{} {}x{}; textures:{}",
        prog, name, room, f, kind, mode, count, fbo, att, vp[0], vp[1], vp[2], vp[3], aspect_name(vp[2], vp[3]), if sc_on { "ON" } else { "off" }, sb[0], sb[1], sb[2], sb[3], if tx.is_empty() { " -".to_string() } else { tx }
    )]);
    let pre = format!("wdiag:   prog {}", prog);
    // ---- Standalone uniforms and uniform block members
    let (gpi, gau, gul, guf, gui, gaus) = (wd_gl("glGetProgramiv"), wd_gl("glGetActiveUniform"), wd_gl("glGetUniformLocation"), wd_gl("glGetUniformfv"), wd_gl("glGetUniformiv"), wd_gl("glGetActiveUniformsiv"));
    if gpi == 0 || gau == 0 || gul == 0 || guf == 0 || gui == 0 {
        wd_emit(&[format!("{}: GL uniform functions not available", pre)]);
        return;
    }
    let get_pi: unsafe extern "system" fn(u32, u32, *mut i32) = std::mem::transmute(gpi);
    let get_au: unsafe extern "system" fn(u32, u32, i32, *mut i32, *mut i32, *mut u32, *mut c_char) = std::mem::transmute(gau);
    let get_ul: unsafe extern "system" fn(u32, *const c_char) -> i32 = std::mem::transmute(gul);
    let get_uf: unsafe extern "system" fn(u32, i32, *mut f32) = std::mem::transmute(guf);
    let get_ui: unsafe extern "system" fn(u32, i32, *mut i32) = std::mem::transmute(gui);
    let mut nu = 0i32;
    get_pi(prog, 0x8B86, &mut nu);
    let mut items: Vec<String> = Vec::new();
    let mut persp: Vec<String> = Vec::new();
    // Block members: (block, offset, type, name, matrix_stride)
    let mut members: Vec<(i32, i32, u32, String, i32)> = Vec::new();
    for idx in 0..nu.clamp(0, 128) as u32 {
        let mut buf = [0 as c_char; 128];
        let (mut len, mut size, mut ty) = (0i32, 0i32, 0u32);
        get_au(prog, idx, 128, &mut len, &mut size, &mut ty, buf.as_mut_ptr());
        let uname = CStr::from_ptr(buf.as_ptr()).to_string_lossy().to_string();
        let loc = get_ul(prog, buf.as_ptr());
        let (tn, nc, is_int) = utype(ty);
        if loc < 0 {
            if gaus != 0 {
                let f_aus: unsafe extern "system" fn(u32, i32, *const u32, u32, *mut i32) = std::mem::transmute(gaus);
                let (mut blk, mut off, mut ms) = (-1i32, -1i32, 0i32);
                f_aus(prog, 1, &idx, 0x8A3A, &mut blk);
                f_aus(prog, 1, &idx, 0x8A3B, &mut off);
                f_aus(prog, 1, &idx, 0x8A3D, &mut ms);
                if blk >= 0 {
                    members.push((blk, off, ty, uname, ms));
                    continue;
                }
            }
            items.push(format!("{}:{}[{}] loc=-1", uname, tn, size));
            continue;
        }
        let arr = if size > 1 { format!("[{}]", size) } else { String::new() };
        if is_int {
            let mut v = [0i32; 4];
            get_ui(prog, loc, v.as_mut_ptr());
            let s: Vec<String> = v[..nc.max(1).min(4)].iter().map(|x| x.to_string()).collect();
            items.push(format!("{}:{}{}=({})", uname, tn, arr, s.join(",")));
        } else if nc > 0 {
            let mut v = [0f32; 16];
            get_uf(prog, loc, v.as_mut_ptr());
            items.push(format!("{}:{}{}={}", uname, tn, arr, fmt_vals(&v[..nc])));
            if nc == 16 {
                if let Some((a, t)) = perspective_aspect(&v) {
                    persp.push(format!("uniform {} aspect={:.4}{}", uname, a, if t { " (trasposta)" } else { "" }));
                }
            }
        } else {
            items.push(format!("{}:tipo {:#x}{}", uname, ty, arr));
        }
    }
    if !items.is_empty() {
        wd_emit(&chunk_lines(&format!("{} uniform ({})", pre, nu), &items, LINE_LEN));
    }
    // ---- uniform blocks (UBO): content of the bound buffer, members with name and values
    let mut nb = 0i32;
    get_pi(prog, 0x8A36, &mut nb);
    let (gabi, gabn, gii) = (wd_gl("glGetActiveUniformBlockiv"), wd_gl("glGetActiveUniformBlockName"), wd_gl("glGetIntegeri_v"));
    if nb > 0 && gabi != 0 && gabn != 0 && gii != 0 {
        let get_bi: unsafe extern "system" fn(u32, u32, u32, *mut i32) = std::mem::transmute(gabi);
        let get_bn: unsafe extern "system" fn(u32, u32, i32, *mut i32, *mut c_char) = std::mem::transmute(gabn);
        let get_ii: unsafe extern "system" fn(u32, u32, *mut i32) = std::mem::transmute(gii);
        for bidx in 0..nb.clamp(0, 8) as u32 {
            let mut nbuf = [0 as c_char; 128];
            let mut len = 0i32;
            get_bn(prog, bidx, 128, &mut len, nbuf.as_mut_ptr());
            let bname = CStr::from_ptr(nbuf.as_ptr()).to_string_lossy().to_string();
            let (mut binding, mut dsize) = (0i32, 0i32);
            get_bi(prog, bidx, 0x8A3F, &mut binding);
            get_bi(prog, bidx, 0x8A40, &mut dsize);
            let (mut ubuf, mut ustart, mut usize_) = (0i32, 0i32, 0i32);
            get_ii(0x8A28, binding as u32, &mut ubuf);
            get_ii(0x8A29, binding as u32, &mut ustart);
            get_ii(0x8A2A, binding as u32, &mut usize_);
            let want = (dsize.max(0) as usize).min(1024);
            let data = wd_read_buffer(ubuf as u32, ustart.max(0) as usize, want);
            let mut its: Vec<String> = Vec::new();
            match &data {
                Some(d) => {
                    let fl: Vec<f32> = d.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
                    let mut ms: Vec<&(i32, i32, u32, String, i32)> = members.iter().filter(|m| m.0 == bidx as i32).collect();
                    ms.sort_by_key(|m| m.1);
                    for (_, off, ty, mname, mstride) in ms {
                        let (tn, nc, _) = utype(*ty);
                        let base = (*off).max(0) as usize / 4;
                        let (cols, rows) = match ty {
                            0x8B5A => (2usize, 2usize),
                            0x8B5B => (3, 3),
                            0x8B5C => (4, 4),
                            _ => (1, nc.max(1)),
                        };
                        let cstride = if cols > 1 { ((*mstride).max(16) as usize) / 4 } else { 0 };
                        let mut v: Vec<f32> = Vec::new();
                        for c in 0..cols {
                            for r in 0..rows {
                                if let Some(x) = fl.get(base + c * cstride + r) {
                                    v.push(*x);
                                }
                            }
                        }
                        its.push(format!("{}:{}@{}={}", mname, tn, off, fmt_vals(&v)));
                        if v.len() == 16 {
                            if let Some((a, t)) = perspective_aspect(&v) {
                                persp.push(format!("block {} member {} aspect={:.4}{}", bname, mname, a, if t { " (trasposta)" } else { "" }));
                            }
                        }
                    }
                    for (o, a, t) in scan_perspective(&fl) {
                        persp.push(format!("block {} raw @{} bytes aspect={:.4}{}", bname, o, a, if t { " (trasposta)" } else { "" }));
                    }
                }
                None => its.push("(buffer not readable)".to_string()),
            }
            wd_emit(&chunk_lines(&format!("{} block '{}' binding {} buffer {} start {} size {} data {} bytes", pre, bname, binding, ubuf, ustart, usize_, dsize), &its, LINE_LEN));
        }
    }
    wd_emit(&[if persp.is_empty() {
        format!("{} projection: no perspective matrix recognised (2D quad, orthographic or MVP already multiplied)", pre)
    } else {
        format!("{} projection: {}", pre, persp.join("; "))
    }]);
    // ---- Vertices: logged only for quads (background, Z, fullscreen copies) or small draws
    let lname = name.to_ascii_lowercase();
    if !(lname.contains("quad") || count <= 6 || dg_prog_is_z(prog)) {
        return;
    }
    let (gva, gvp) = (wd_gl("glGetVertexAttribiv"), wd_gl("glGetVertexAttribPointerv"));
    if gva == 0 || gvp == 0 {
        return;
    }
    let get_va: unsafe extern "system" fn(u32, u32, *mut i32) = std::mem::transmute(gva);
    let get_vp: unsafe extern "system" fn(u32, u32, *mut *mut c_void) = std::mem::transmute(gvp);
    let mut lines: Vec<String> = Vec::new();
    for a in 0..8u32 {
        let mut en = 0i32;
        get_va(a, 0x8622, &mut en);
        if en == 0 {
            continue;
        }
        let (mut sz, mut st, mut ty, mut bufb) = (0i32, 0i32, 0i32, 0i32);
        get_va(a, 0x8623, &mut sz);
        get_va(a, 0x8624, &mut st);
        get_va(a, 0x8625, &mut ty);
        get_va(a, 0x889F, &mut bufb);
        let mut ptr: *mut c_void = std::ptr::null_mut();
        get_vp(a, 0x8645, &mut ptr);
        let off = ptr as usize;
        let comp = match ty as u32 {
            0x1406 | 0x1404 | 0x1405 => 4,
            0x1402 | 0x1403 | 0x140B => 2,
            _ => 1,
        };
        let stride = if st > 0 { st as usize } else { comp * sz.max(1) as usize };
        let need = stride * 6;
        let verts = wd_read_buffer(bufb.max(0) as u32, off, need).map(|b| decode_attr(&b, ty as u32, sz.max(1) as usize, stride, 0, 6)).unwrap_or_default();
        let vs: String = verts.iter().map(|v| fmt_vals(v)).collect::<Vec<_>>().join("");
        let bb = bbox2(&verts).map(|(x0, y0, x1, y1)| format!(" bbox x {:.4}..{:.4} y {:.4}..{:.4}", x0, x1, y0, y1)).unwrap_or_default();
        lines.push(format!("{} attribute a{} size {} type {:#x} stride {} offset {} buffer {}: first vertices of the buffer {}{}", pre, a, sz, ty, st, off, bufb, if vs.is_empty() { "(not read)".to_string() } else { vs }, bb));
    }
    if lines.is_empty() {
        lines.push(format!("{} attributes: none active", pre));
    }
    for l in lines.iter_mut() {
        if l.len() > LINE_LEN {
            let mut k = LINE_LEN;
            while !l.is_char_boundary(k) {
                k -= 1;
            }
            l.truncate(k);
        }
    }
    wd_emit(&lines);
}

/// Startup: inspects executable imports relevant to 16:9 (SDL2 window/mouse, user32 cursor, OpenGL viewport).
pub(super) fn wd_imports(mem: &[u8], pe_info: &pe::Pe) {
    use crate::wdiag::*;
    let dlls = pe::import_dlls(mem, pe_info, true);
    let sdl_dll = dlls.iter().find(|d| d.eq_ignore_ascii_case("sdl2.dll")).cloned().unwrap_or_else(|| "sdl2.dll".to_string());
    let sdl = pe::import_names(mem, pe_info, true, &sdl_dll);
    let (y, n) = watch_report(&sdl, SDL_WATCH);
    let u32d = dlls.iter().find(|d| d.eq_ignore_ascii_case("user32.dll")).cloned().unwrap_or_else(|| "user32.dll".to_string());
    let un = pe::import_names(mem, pe_info, true, &u32d);
    let (uy, _) = watch_report(&un, USER32_WATCH);
    let gl = pe::import_names(mem, pe_info, true, "opengl32.dll");
    let mut out = vec![format!("wdiag: l'exe importa {} DLL: {}", dlls.len(), dlls.join(", "))];
    out.extend(chunk_lines(&format!("wdiag: imports from {} ({} functions)", sdl_dll, sdl.len()), &sdl, LINE_LEN));
    out.push(format!("wdiag: SDL functions useful for 16:9 imported ({}): {}", y.len(), y.join(", ")));
    out.push(format!("wdiag: SDL functions useful for 16:9 NOT imported ({}): {} (they can be called from sdl2.dll, but not hooked via IAT)", n.len(), n.join(", ")));
    out.push(format!("wdiag: user32 cursor functions imported: {}", if uy.is_empty() { "none".to_string() } else { uy.join(", ") }));
    out.push(format!("wdiag: opengl32: {} functions; glViewport {} glScissor {}", gl.len(), gl.iter().any(|f| f == "glViewport"), gl.iter().any(|f| f == "glScissor")));
    wd_emit(&out);
}

pub(super) unsafe extern "system" fn viewport_hook(x: i32, y: i32, w: i32, h: i32) {
    let orig: unsafe extern "system" fn(i32, i32, i32, i32) = std::mem::transmute(ORIG_VIEWPORT.load(Relaxed));
    VP_W.store(w as u32, Relaxed);
    VP_H.store(h as u32, Relaxed);
    if T_WDIAG.load(Relaxed) {
        wd_vp_note(0, x, y, w, h);
    }
    orig(x, y, w, h);
}
pub(super) static WIN_PREV: Mutex<Option<crate::wide::WinState>> = Mutex::new(None);

/// Reads SDL window pointer, GL context, drawable size, and flags, logging whenever any value changes.
pub(super) unsafe fn win_watch(win: *mut c_void) {
    if win.is_null() {
        return;
    }
    let (mut dw, mut dh) = (0i32, 0i32);
    let p = wd_sdl("SDL_GL_GetDrawableSize");
    if p != 0 {
        let f: unsafe extern "C" fn(*mut c_void, *mut i32, *mut i32) = std::mem::transmute(p);
        f(win, &mut dw, &mut dh);
    }
    let mut flags = 0u32;
    let p = wd_sdl("SDL_GetWindowFlags");
    if p != 0 {
        let f: unsafe extern "C" fn(*mut c_void) -> u32 = std::mem::transmute(p);
        flags = f(win);
    }
    let mut ctx = 0usize;
    let p = wd_sdl("SDL_GL_GetCurrentContext");
    if p != 0 {
        let f: unsafe extern "C" fn() -> usize = std::mem::transmute(p);
        ctx = f();
    }
    let cur = crate::wide::WinState { win: win as usize, ctx, w: dw.max(0) as u32, h: dh.max(0) as u32, flags };
    let mut changed = false;
    if let Ok(mut g) = WIN_PREV.lock() {
        if let Some(l) = crate::wide::win_change_note(*g, cur) {
            log(&l);
        }
        changed = crate::wide::win_needs_zp_reset(*g, cur);
        *g = Some(cur);
    }
    if changed {
        zp_window_changed("window change");
    }
}

