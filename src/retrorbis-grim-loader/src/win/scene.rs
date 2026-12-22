// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
#[allow(unused_imports)]
use super::*;

// ---------------------------------------------------------------- post-process effects (native/retrorbis_grim_fx.cpp)
#[repr(C)]
pub(super) struct RetrOrbisFxSrc {
    pub(super) vs: *const c_char,
    pub(super) bright: *const c_char,
    pub(super) blur: *const c_char,
    pub(super) composite: *const c_char,
}
extern "C" {
    pub(super) fn retrorbis_fx_frame(p: *const crate::fx::FxParams, src: *const RetrOrbisFxSrc, logfn: extern "C" fn(*const c_char)) -> i32;
}
/// Live parameters (from the toml at startup, then from the F10 panel). None until init has read them.
pub(super) static FX: Mutex<Option<crate::fx::FxParams>> = Mutex::new(None);
// look dissolve (crate::fade). The real values (FX, WIDE_P, SCENE_P) switch at once; the renderers draw a
// ~300 ms smoothstep blend from what was on screen when a Look, Custom preset, Reset to Built-in or Defaults was applied.
pub(super) static FX_FADE: Mutex<crate::fade::Fade<crate::fx::FxParams>> = Mutex::new(crate::fade::Fade::new());
pub(super) static WIDE_FADE: Mutex<crate::fade::Fade<WideParams>> = Mutex::new(crate::fade::Fade::new());
pub(super) static SCENE_FADE: Mutex<crate::fade::Fade<crate::scene::SceneParams>> = Mutex::new(crate::fade::Fade::new());
pub(super) static FADE_LOGN: AtomicU32 = AtomicU32::new(0);

pub(super) fn tick_ms() -> u32 {
    unsafe { GetTickCount() }
}

/// starts (or restarts) the dissolve of the three passes from what they drew last; called once per switch,
/// before the new values are stored. A pass that never drew switches at once.
pub(super) fn look_fade_begin(why: &str) {
    let now = tick_ms();
    let f = FX_FADE.lock().map(|mut g| g.begin(now)).unwrap_or(false);
    let w = WIDE_FADE.lock().map(|mut g| g.begin(now)).unwrap_or(false);
    let s = SCENE_FADE.lock().map(|mut g| g.begin(now)).unwrap_or(false);
    if FADE_LOGN.fetch_add(1, Relaxed) < 200 {
        let yn = |b: bool| if b { "fade" } else { "instant" };
        log(&format!("look fade: {} ms smoothstep after {} (effects {}, CRT/glass {}, scene {})", crate::fade::fade_ms(), why, yn(f), yn(w), yn(s)));
    }
}

/// Scene values for this frame's pass (blend while a dissolve runs). Per-frame values only: lights, particles and
/// Next-Gen data are already rebuilt every frame from these values, so the dissolve adds no rebuild and no log line.
pub(super) fn scene_shown(p: crate::scene::SceneParams) -> crate::scene::SceneParams {
    let now = tick_ms();
    match SCENE_FADE.try_lock() {
        Ok(mut g) => {
            let s = g.shown(p, now);
            g.note(s, now);
            s
        }
        Err(_) => p,
    }
}
/// Initialisation or pass failed: effects off for the rest of the session (game as is).
pub(super) static FX_DEAD: AtomicBool = AtomicBool::new(false);
pub(super) static FX_WAS_ACTIVE: AtomicBool = AtomicBool::new(false);
/// Optional per-zone color grading table (retrorbis_grim-zones.tsv), loaded at startup.
pub(super) static ZONES: OnceLock<Vec<crate::fx::Zone>> = OnceLock::new();
/// grading preset in use (+10 if from the table), for F10; -1 = none
pub(super) static LUT_CUR: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);
pub(super) static LUT_LOGGED: Mutex<String> = Mutex::new(String::new());

pub(super) extern "C" fn fx_log(s: *const c_char) {
    if !s.is_null() {
        log(&unsafe { CStr::from_ptr(s) }.to_string_lossy());
    }
}

/// last frame in which the game drew the Z of a room (u32::MAX = never). With `fx::scene_active` decides whether the pass
/// Leaves ESC menu, title menu, and non-room screens untouched as drawn by the game.
pub(super) static SCENE_FRAME: AtomicU32 = AtomicU32::new(u32::MAX);
/// Last frame with an engine character-lighting program (animated scenes without a Z pass).
pub(super) static CHAR_FRAME: AtomicU32 = AtomicU32::new(u32::MAX);
/// Room change generation counter and the generation at the last Z pass.
pub(super) static ROOM_GEN: AtomicU32 = AtomicU32::new(0);
pub(super) static Z_ROOM_GEN: AtomicU32 = AtomicU32::new(u32::MAX);
pub(super) static CHAR_PROG: Mutex<BTreeMap<u32, bool>> = Mutex::new(BTreeMap::new());
pub(super) static FX_ANIM_WAS: AtomicBool = AtomicBool::new(false);
pub(super) static FX_ANIM_LOGN: AtomicU32 = AtomicU32::new(0);
/// active scene = Z drawn recently, or animated scene of the same room with the character lights (su_0)
pub(super) fn scene_now(f: u32) -> bool {
    crate::fx::scene_or_anim(f, SCENE_FRAME.load(Relaxed), CHAR_FRAME.load(Relaxed), Z_ROOM_GEN.load(Relaxed) == ROOM_GEN.load(Relaxed), crate::fx::SCENE_GRACE_FRAMES)
}
/// Cached check for engine character-lighting programs (char_point/spot/dir/gradient/shadow/ao, smooth_lighting).
pub(super) fn prog_is_char_light(p: u32) -> bool {
    match CHAR_PROG.try_lock() {
        Ok(m) => {
            if let Some(v) = m.get(&p) {
                return *v;
            }
        }
        Err(_) => return false,
    }
    let Some(st) = STATE.get() else { return false };
    let shs: Vec<u32> = match PROGS.try_lock().ok().and_then(|g| g.get(&p).cloned()) {
        Some(v) => v,
        None => return false,
    };
    let Ok(sh) = SHADERS.try_lock() else { return false };
    let names: Vec<String> = shs.iter().filter_map(|s| sh.get(s)).filter_map(|i| st.shnames.get(&i.md5).cloned()).collect();
    drop(sh);
    if names.is_empty() {
        return false;
    }
    let v = matches!(crate::scene::light_kind(&names.join("+")), Some(0..=5) | Some(10));
    if let Ok(mut m) = CHAR_PROG.try_lock() {
        m.insert(p, v);
    }
    v
}
pub(super) static FX_MENU_PAUSED: AtomicBool = AtomicBool::new(false);
pub(super) static FX_Q2_FULL: AtomicBool = AtomicBool::new(false);
pub(super) static FX_MENU_LOGN: AtomicU32 = AtomicU32::new(0);

/// Called every SDL_GL_SwapWindow before the overlay. Returns immediately when master is off.
/// immediately without no call GL: the frame is that of the .
pub(super) fn fx_frame() {
    if FX_DEAD.load(Relaxed) {
        return;
    }
    let Some(mut p) = FX.lock().ok().and_then(|g| *g) else { return };
    p.demake = if DEMAKE_ON.load(Relaxed) { 1.0 } else { 0.0 };   // PS1 1998 Demake Mode (session only)
    p.noir = if NOIR_ON.load(Relaxed) { 1.0 } else { 0.0 };       // Calavera Silver Screen Noir Mode (session only)
    // during a look dissolve the pass keeps running when it was on at the start (strengths fade to 0, off at t = 1)
    let now = tick_ms();
    let fade_from = FX_FADE.lock().ok().and_then(|g| g.running_from(now));
    let active = p.active() || fade_from.map(|q| q.active()).unwrap_or(false);
    if active != FX_WAS_ACTIVE.swap(active, Relaxed) {
        log(if active { "effects: ON (our pass after the game's lighting + FXAA)" } else { "effects: off (no pass, frame as in the original game)" });
    }
    if !active {
        if let Ok(mut g) = FX_FADE.lock() {
            g.note(p, now);
        }
        return;
    }
    p.frame = FRAME.load(Relaxed);
    p.crt_curve = crate::fx::NEW_CRT_CURVE;   // Post-FX CRT adds no curvature or black border (handled by wide CRT pass).
    // Trigger Degauss animation when CRT turns on (including startup) or via hotkey.
    if p.crt != 0 {
        if !CRT_WAS_ON.swap(true, Relaxed) {
            // the 1998 preview turns the CRT on without the power-on Degauss wave
            if unsafe { retrorbis_ovl_degauss_skip_on_take() } == 0 {
                DEGAUSS_AT.store(p.frame, Relaxed);
            }
        } else {
            let _ = unsafe { retrorbis_ovl_degauss_skip_on_take() };   // CRT already on, drop a stale skip request
        }
    } else {
        CRT_WAS_ON.store(false, Relaxed);
    }
    p.degauss = crate::fx::degauss_level(p.frame, DEGAUSS_AT.load(Relaxed));
    // Skip post-FX on non-scene frames (e.g. ESC menu) so game menus remain untouched.
    let in_scene = scene_now(p.frame);
    // On listed movies (Intro), run post-FX with the global Look (no zone grading or room limits).
    let mcfg = mfx_cfg();
    let mintro = MFX_ACTIVE.load(Relaxed);
    let movie = crate::moviefx::fx_movie_frame(in_scene, mintro, mcfg);
    let runs = crate::moviefx::fx_pass_runs(in_scene, mintro, mcfg);
    if movie != MFX_FX_PREV.swap(movie, Relaxed) {
        mfx_log(if movie { "film fx: effects pass ON on the movie (global Look, no zones)" } else { "film fx: effects pass back as before (scene or suspended)" });
    }
    let anim = in_scene && !crate::fx::scene_active(p.frame, SCENE_FRAME.load(Relaxed), crate::fx::SCENE_GRACE_FRAMES);
    if anim != FX_ANIM_WAS.swap(anim, Relaxed) && FX_ANIM_LOGN.fetch_add(1, Relaxed) < 40 {
        log(if anim { "effects: animated scene without a Z draw (engine character lights, same room): pass kept on" } else { "effects: end of the animated scene without Z" });
    }
    if runs == FX_MENU_PAUSED.load(Relaxed) {
        FX_MENU_PAUSED.store(!runs, Relaxed);
        if FX_MENU_LOGN.fetch_add(1, Relaxed) < 60 {
            log_verbose(if runs { "effects: scene drawn again, pass resumed" } else { "effects: no scene drawn (ESC menu or screen without a room): pass suspended, the menu stays as the game draws it" });
        }
    }
    if !runs {
        LUT_CUR.store(-1, Relaxed);
        return;
    }
    if p.lut != 0 {
        // grading for zone: line of the table for the prefix of the room, otherwise preset global (movie: always the global)
        let stem = if movie { String::new() } else { ROOM.lock().map(|r| r.0.clone()).unwrap_or_default() };
        p.resolve_lut(&stem, if movie { &[] } else { ZONES.get().map(|z| z.as_slice()).unwrap_or(&[]) });
        LUT_CUR.store(p.lut_cur, Relaxed);
        if let Ok(mut l) = LUT_LOGGED.try_lock() {
            let key = format!("{}:{}", crate::fx::zone_prefix(&stem), p.lut_cur);
            if *l != key {
                let i = (p.lut_cur % 10).clamp(0, crate::fx::LUT_PRESETS.len() as i32 - 1) as usize;
                log(&format!("effects: grading for zone '{}' -> {} ({})", crate::fx::zone_prefix(&stem), crate::fx::LUT_PRESETS[i].0, if p.lut_cur >= 10 { "zone table" } else { "global preset" }));
                *l = key;
            }
        }
    } else {
        LUT_CUR.store(-1, Relaxed);
    }
    // (fix `effects only in the 4:3`): with Q2 active the 4:3 is already stretched over the whole window -> the pass covers everything
    let q2_now = WIDE_ACTIVE.load(Relaxed) && p.frame.wrapping_sub(WIDE_PRESENT_FRAME.load(Relaxed)) <= 3;
    // same rule as before (crate::moviefx::fx_area43, test off_is_identity); in the movie: the whole window with the curve, 4:3 without
    let mcf = MFX_CURVE_FRAME.load(Relaxed);
    p.area43 = crate::moviefx::fx_area43(p.area43, q2_now, movie, mcf != u32::MAX && p.frame.wrapping_sub(mcf) <= 3);
    if q2_now != FX_Q2_FULL.swap(q2_now, Relaxed) {
        log(if q2_now { "effects: fake 16:9 active -> pass over the whole window (also on the former stretched bars)" } else { "effects: fake 16:9 not active -> area according to fx_area_43" });
    }
    // Apply highlight cap on overly bright rooms (fx::HOT_WHITE_ROOMS).
    let stem_h = if movie { String::new() } else { ROOM.lock().map(|r| r.0.clone()).unwrap_or_default() };
    if p.hot_room_trim(&stem_h) && !HOT_LOGGED.swap(true, Relaxed) {
        log(&format!("room {}: white light limit (exposure -0.12, bloom x0.55, warm grading at half)", stem_h));
    }
    // blend with what was on screen (resolved LUT coefficients included: after resolve_lut), remember what is drawn
    if let Ok(mut g) = FX_FADE.lock() {
        p = g.shown(p, now);
        g.note(p, now);
    }
    let src = RetrOrbisFxSrc {
        vs: crate::fx::VS.as_ptr() as *const c_char,
        bright: crate::fx::FS_BRIGHT.as_ptr() as *const c_char,
        blur: crate::fx::FS_BLUR.as_ptr() as *const c_char,
        composite: crate::fx::FS_COMPOSITE.as_ptr() as *const c_char,
    };
    match catch_unwind(AssertUnwindSafe(|| unsafe { retrorbis_fx_frame(&p, &src, fx_log) })) {
        Ok(0) => {}
        Ok(code) => {
            FX_DEAD.store(true, Relaxed);
            log(&format!("effects: INITIALISATION FAILED (code {}): effects disabled for this session, the game continues as in 0.11.7", code));
        }
        Err(_) => {
            FX_DEAD.store(true, Relaxed);
            log("effects: PANIC: effects disabled for this session");
        }
    }
}

// ---------------------------------------------------------------- HD background depth (src/depthfix.rs)
// Patch for z_quad_p: HD background-guided depth edges, identical to engine elsewhere. Live toggle: hd_depth.
// In diagnostic mode, also tracks Z draw GPU time and per-room R16F/R32F depth probes.
pub(super) static T_HD_DEPTH: AtomicBool = AtomicBool::new(false);
pub(super) static ZF_PATCH_ON: AtomicBool = AtomicBool::new(false);
pub(super) static ZF_ANY: AtomicBool = AtomicBool::new(false);
pub(super) static ZF_SOGLIA: AtomicU32 = AtomicU32::new(0);
pub(super) static ZF_STATE: AtomicU32 = AtomicU32::new(0);
pub(super) static ZF_STATE_FRAME: AtomicU32 = AtomicU32::new(0);
pub(super) static ZF_GUIDE: AtomicU32 = AtomicU32::new(0);
pub(super) static ZF_GUIDE_FRAME: AtomicU32 = AtomicU32::new(u32::MAX);
pub(super) static ZF_GUIDE_MIPS: AtomicBool = AtomicBool::new(true);
pub(super) static ZF_LOGN: AtomicU32 = AtomicU32::new(0);
pub(super) static ZF_DRAWS_ON: AtomicU32 = AtomicU32::new(0);
pub(super) static ZF_DRAWS_NOGUIDE: AtomicU32 = AtomicU32::new(0);
pub(super) static ZF_DRAWS_OFF: AtomicU32 = AtomicU32::new(0);
/// Program -> uniform locations (guide, ZFix, ZFix2); None if not a patched Z program.
pub(super) static ZF_PROGS: Mutex<BTreeMap<u32, Option<(i32, i32, i32)>>> = Mutex::new(BTreeMap::new());
/// program -> is the patched background shader (textured_quad_565_linear_p[PATCH-HD]): the guide is read from there
pub(super) static ZF_BGPROG: Mutex<BTreeMap<u32, bool>> = Mutex::new(BTreeMap::new());
pub(super) static ZF_QIDS: [AtomicU32; 2] = [AtomicU32::new(0), AtomicU32::new(0)];
pub(super) static ZF_QBUSY: [AtomicBool; 2] = [AtomicBool::new(false), AtomicBool::new(false)];
pub(super) static ZF_QNEXT: AtomicU32 = AtomicU32::new(0);
pub(super) static ZF_QDEAD: AtomicBool = AtomicBool::new(false);
pub(super) static ZF_GPU: Mutex<crate::depthfix::GpuTime> = Mutex::new(crate::depthfix::GpuTime { sum_ns: 0, n: 0, max_ns: 0 });
pub(super) static ZP_ROOM: Mutex<String> = Mutex::new(String::new());
pub(super) static ZP_ROOM_FRAME: AtomicU32 = AtomicU32::new(0);
pub(super) static ZP_DONE: AtomicBool = AtomicBool::new(true);
pub(super) static ZP_N: AtomicU32 = AtomicU32::new(0);
pub(super) static ZP_SWAP: Mutex<Option<(u32, i32, i32, u32, String)>> = Mutex::new(None);
pub(super) static ZP_AFTER: Mutex<Option<Vec<f32>>> = Mutex::new(None);
pub(super) static ZS_PROG: Mutex<BTreeMap<u32, bool>> = Mutex::new(BTreeMap::new());
pub(super) static ZS_LOGN: AtomicU32 = AtomicU32::new(0);
pub(super) static ZS_CAPTURED: AtomicBool = AtomicBool::new(false);
pub(super) static DG_FDRAW: AtomicU32 = AtomicU32::new(0);
pub(super) static DG_ZIDX: AtomicU32 = AtomicU32::new(u32::MAX);
pub(super) static DG_ZIDX_FRAME: AtomicU32 = AtomicU32::new(u32::MAX);
pub(super) static ZT_PENDING: Mutex<String> = Mutex::new(String::new());
pub(super) static ZT_CAPS: AtomicU32 = AtomicU32::new(0);
pub(super) static ZT_SUBLOG: AtomicU32 = AtomicU32::new(0);

pub(super) type Uniform1i = unsafe extern "system" fn(i32, i32);
pub(super) type Uniform4f = unsafe extern "system" fn(i32, f32, f32, f32, f32);
pub(super) type GetUniformLocation = unsafe extern "system" fn(u32, *const c_char) -> i32;

pub(super) fn zf_soglia() -> f32 {
    let b = ZF_SOGLIA.load(Relaxed);
    if b == 0 { crate::depthfix::T_EDGE } else { f32::from_bits(b) }
}

/// Queries uniform locations once per program; returns None if the program has no Z patch.
pub(super) unsafe fn zf_loc(prog: u32) -> Option<(i32, i32, i32)> {
    if prog == 0 {
        return None;
    }
    if let Ok(m) = ZF_PROGS.try_lock() {
        if let Some(v) = m.get(&prog) {
            return *v;
        }
    }
    let shs: Vec<u32> = PROGS.try_lock().ok().and_then(|p| p.get(&prog).cloned())?;
    let is_z = {
        let sh = SHADERS.try_lock().ok()?;
        shs.iter().any(|s| sh.get(s).map(|i| i.zfix).unwrap_or(false))
    };
    let mut v = None;
    if is_z {
        let gul = real_gl("glGetUniformLocation");
        if gul != 0 {
            let gul: GetUniformLocation = std::mem::transmute(gul);
            let a = gul(prog, b"retrorbis_Guide\0".as_ptr() as *const c_char);
            let b = gul(prog, b"retrorbis_ZFix\0".as_ptr() as *const c_char);
            let c = gul(prog, b"retrorbis_ZFix2\0".as_ptr() as *const c_char);
            if a >= 0 && b >= 0 && c >= 0 {
                v = Some((a, b, c));
            }
            log(&format!("zfix: program {} ({}) uniform guide={} ZFix={} ZFix2={}{}", prog, prog_name(prog), a, b, c, if v.is_some() { "" } else { " -> uniforms missing: engine Z" }));
        }
    }
    if let Ok(mut m) = ZF_PROGS.try_lock() {
        m.insert(prog, v);
    }
    v
}

pub(super) fn zf_is_bg(prog: u32) -> bool {
    if let Ok(m) = ZF_BGPROG.try_lock() {
        if let Some(v) = m.get(&prog) {
            return *v;
        }
    }
    let Some(shs) = PROGS.try_lock().ok().and_then(|p| p.get(&prog).cloned()) else { return false };
    let Ok(sh) = SHADERS.try_lock() else { return false };
    let v = shs.iter().any(|s| sh.get(s).map(|i| i.patched).unwrap_or(false));
    drop(sh);
    if let Ok(mut m) = ZF_BGPROG.try_lock() {
        m.insert(prog, v);
    }
    v
}

pub(super) unsafe fn zf_bind_unit(unit: u32, tex: u32, samp: u32) {
    let at = match ORIG_ACTTEX.load(Relaxed) { 0 => real_gl("glActiveTexture"), a => a };
    let bt = match ORIG_BINDTEX.load(Relaxed) { 0 => gl_fn("glBindTexture"), a => a };
    let bs = match HD_BINDSAMP.load(Relaxed) {
        0 => {
            let p = real_gl("glBindSampler");
            HD_BINDSAMP.store(p, Relaxed);
            p
        }
        a => a,
    };
    if at == 0 || bt == 0 {
        return;
    }
    let at: U32Fn = std::mem::transmute(at);
    let bt: U32U32Fn = std::mem::transmute(bt);
    at(0x84C0 + unit);
    bt(0x0DE1, tex);
    if bs != 0 {
        let bs: U32U32Fn = std::mem::transmute(bs);
        bs(unit, samp);
    }
    at(0x84C0 + CUR_UNIT.load(Relaxed));
}

/// Before each draw. Bit 0: guide bound on unit 7 (needs restore); bit 1: GPU query open (index in bit 2).
pub(super) unsafe fn zfix_pre() -> u32 {
    if !ZF_ANY.load(Relaxed) {
        return 0;
    }
    let prog = CUR_PROG.load(Relaxed);
    let frame = FRAME.load(Relaxed);
    if zf_is_bg(prog) {
        if let Ok(u) = UPGRADED.try_lock() {
            for unit in 0..4usize {
                let id = BOUND[unit].load(Relaxed);
                if let Some(up) = u.get(&id).filter(|e| !e.shown_orig) {
                    ZF_GUIDE.store(id, Relaxed);
                    ZF_GUIDE_MIPS.store(up.mips, Relaxed);
                    ZF_GUIDE_FRAME.store(frame, Relaxed);
                    break;
                }
            }
        }
        return 0;
    }
    let Some((lg, lz, lz2)) = zf_loc(prog) else { return 0 };
    let on = T_HD_DEPTH.load(Relaxed);
    let guide = ZF_GUIDE.load(Relaxed);
    let mut stem = String::new();
    let valid = on
        && !AB_ORIG.load(Relaxed)
        && ZF_GUIDE_FRAME.load(Relaxed) == frame
        && UPGRADED.try_lock().ok().map(|u| match u.get(&guide).filter(|e| !e.shown_orig) {
            Some(e) => {
                stem = e.stem.clone();
                true
            }
            None => false,
        }) == Some(true);
    let (u1, u4) = (real_gl("glUniform1i"), real_gl("glUniform4f"));
    if u1 == 0 || u4 == 0 {
        return 0;
    }
    let u1: Uniform1i = std::mem::transmute(u1);
    let u4: Uniform4f = std::mem::transmute(u4);
    u1(lg, crate::depthfix::GUIDE_UNIT as i32);
    u4(lz, on as i32 as f32, valid as i32 as f32, zf_soglia(), crate::depthfix::TAU);
    u4(lz2, crate::depthfix::MARGIN, crate::depthfix::DELTA, crate::depthfix::OFFS, crate::depthfix::KAPPA);
    let state = if !on { 3 } else if valid { 1 } else { 2 };
    ZF_STATE.store(state, Relaxed);
    ZF_STATE_FRAME.store(frame, Relaxed);
    match state {
        1 => ZF_DRAWS_ON.fetch_add(1, Relaxed),
        2 => ZF_DRAWS_NOGUIDE.fetch_add(1, Relaxed),
        _ => ZF_DRAWS_OFF.fetch_add(1, Relaxed),
    };
    let mut mask = 8u32;
    if valid {
        let s = hd_sampler(ZF_GUIDE_MIPS.load(Relaxed));
        zf_bind_unit(crate::depthfix::GUIDE_UNIT, guide, s);
        mask |= 1;
    }
    if ZF_LOGN.fetch_add(1, Relaxed) < 12 {
        log(&format!("zfix: Z draw f{} prog={} state={} guide={}{}", frame, prog, ["", "ON", "without HD guide (engine Z)", "off (engine Z)"][state as usize], guide, if valid { format!(" ({})", stem) } else { String::new() }));
    }
    if T_DIAG.load(Relaxed) {
        zp_room_check(if valid { stem } else { DG_ZBM_NAME.lock().map(|s| s.clone()).unwrap_or_default() });
        mask |= zf_query_begin();
    }
    mask
}

pub(super) unsafe fn zfix_post(mask: u32) {
    if mask & 1 != 0 {
        let u = crate::depthfix::GUIDE_UNIT as usize;
        zf_bind_unit(u as u32, BOUND[u].load(Relaxed), SAMPL[u].load(Relaxed));
    }
    if mask & 2 != 0 {
        zf_query_end(((mask >> 2) & 1) as usize);
    }
    if mask & 8 != 0 {
        if T_DIAG.load(Relaxed) && !ZP_DONE.load(Relaxed) && FRAME.load(Relaxed).wrapping_sub(ZP_ROOM_FRAME.load(Relaxed)) >= 60 {
            ZP_DONE.store(true, Relaxed);
            zp_after_z();
        }
    }
}

// --- Z draw GPU timing (GL_TIME_ELAPSED, 2-query ring buffer, non-blocking readback)
pub(super) unsafe fn zf_query_begin() -> u32 {
    if ZF_QDEAD.load(Relaxed) {
        return 0;
    }
    let (gen, beg, giv, g64) = (real_gl("glGenQueries"), real_gl("glBeginQuery"), real_gl("glGetQueryObjectiv"), real_gl("glGetQueryObjectui64v"));
    if gen == 0 || beg == 0 || giv == 0 || g64 == 0 {
        ZF_QDEAD.store(true, Relaxed);
        log("zfix: GPU queries not available: Z draw cost not measured");
        return 0;
    }
    if ZF_QIDS[0].load(Relaxed) == 0 {
        let gen: unsafe extern "system" fn(i32, *mut u32) = std::mem::transmute(gen);
        let mut ids = [0u32; 2];
        gen(2, ids.as_mut_ptr());
        ZF_QIDS[0].store(ids[0], Relaxed);
        ZF_QIDS[1].store(ids[1], Relaxed);
    }
    let i = (ZF_QNEXT.load(Relaxed) & 1) as usize;
    let id = ZF_QIDS[i].load(Relaxed);
    if ZF_QBUSY[i].load(Relaxed) {
        let giv: unsafe extern "system" fn(u32, u32, *mut i32) = std::mem::transmute(giv);
        let mut avail = 0i32;
        giv(id, 0x8867, &mut avail);
        if avail == 0 {
            return 0; // still in flight: this draw is not measured
        }
        let g64: unsafe extern "system" fn(u32, u32, *mut u64) = std::mem::transmute(g64);
        let mut ns = 0u64;
        g64(id, 0x8866, &mut ns);
        if let Ok(mut g) = ZF_GPU.try_lock() {
            g.push(ns);
        }
        ZF_QBUSY[i].store(false, Relaxed);
    }
    let beg: U32U32Fn = std::mem::transmute(beg);
    beg(0x88BF, id);
    2 | ((i as u32) << 2)
}

pub(super) unsafe fn zf_query_end(i: usize) {
    let end = real_gl("glEndQuery");
    if end == 0 {
        return;
    }
    let end: U32Fn = std::mem::transmute(end);
    end(0x88BF);
    ZF_QBUSY[i].store(true, Relaxed);
    ZF_QNEXT.fetch_add(1, Relaxed);
}

pub(super) fn zf_perf_text() -> String {
    let g = ZF_GPU.lock().map(|mut g| std::mem::take(&mut *g)).unwrap_or_default();
    let (a, b, c) = (ZF_DRAWS_ON.swap(0, Relaxed), ZF_DRAWS_NOGUIDE.swap(0, Relaxed), ZF_DRAWS_OFF.swap(0, Relaxed));
    format!("hd_depth={} Z draws active/unguided/off {}/{}/{}; Z draw GPU cost {}", T_HD_DEPTH.load(Relaxed), a, b, c, g.text())
}

// --- Depth probe: reads R16F target (after Z draw and end of frame) and R32F (end of frame) once per room
pub(super) fn zp_room_check(room: String) {
    let Ok(mut r) = ZP_ROOM.try_lock() else { return };
    if *r != room {
        *r = room;
        ZP_ROOM_FRAME.store(FRAME.load(Relaxed), Relaxed);
        ZP_DONE.store(ZP_N.load(Relaxed) >= 40, Relaxed);
    }
}

pub(super) unsafe fn zp_read(tex: u32, w: i32, h: i32) -> Option<Vec<f32>> {
    if tex == 0 || w <= 0 || h <= 0 || w > 8192 || h > 8192 {
        return None;
    }
    // immediately after a window change it is not read (texture being recreated)
    let f = FRAME.load(Relaxed);
    if (ZP_SKIP_UNTIL.load(Relaxed).wrapping_sub(f) as i32) > 0 {
        return None;
    }
    let (gi, gti) = (gl_fn("glGetIntegerv"), gl_fn("glGetTexImage"));
    let bt = match ORIG_BINDTEX.load(Relaxed) { 0 => gl_fn("glBindTexture"), a => a };
    if gi == 0 || gti == 0 || bt == 0 {
        return None;
    }
    let gi: unsafe extern "system" fn(u32, *mut i32) = std::mem::transmute(gi);
    let mut pbo = 0i32;
    gi(0x88ED, &mut pbo);
    if pbo != 0 {
        log("zprobe: PIXEL_PACK_BUFFER bound by the engine: read skipped");
        return None;
    }
    let gti: unsafe extern "system" fn(u32, i32, u32, u32, *mut c_void) = std::mem::transmute(gti);
    let bt: U32U32Fn = std::mem::transmute(bt);
    let (gtlp, ps) = (gl_fn("glGetTexLevelParameteriv"), gl_fn("glPixelStorei"));
    if gtlp == 0 || ps == 0 {
        return None;
    }
    let gtlp: unsafe extern "system" fn(u32, i32, u32, *mut i32) = std::mem::transmute(gtlp);
    let ps: unsafe extern "system" fn(u32, i32) = std::mem::transmute(ps);
    let restore = BOUND[CUR_UNIT.load(Relaxed).min(15) as usize].load(Relaxed);
    bt(0x0DE1, tex);
    // Verify actual texture dimensions and format before glGetTexImage (buffer holds w*h floats).
    let (mut rw, mut rh, mut rf) = (0i32, 0i32, 0i32);
    gtlp(0x0DE1, 0, 0x1000, &mut rw);
    gtlp(0x0DE1, 0, 0x1001, &mut rh);
    gtlp(0x0DE1, 0, 0x1003, &mut rf);
    if rw != w || rh != h || !(rf == 0x822E || rf == 0x822D) {
        bt(0x0DE1, restore);
        if ZP_MISMATCH_LOGS.fetch_add(1, Relaxed) < 20 {
            log(&format!("zprobe: tex{} expected {}x{} but the driver says {}x{} format 0x{:X} (f{}): read skipped", tex, w, h, rw, rh, rf, f));
        }
        return None;
    }
    // Save pack state, set tight default (4/0/0/0), and restore after readback.
    let names = [0x0D05u32, 0x0D02, 0x0D03, 0x0D04];
    let mut old = [4i32, 0, 0, 0];
    for (k, n) in names.iter().enumerate() {
        gi(*n, &mut old[k]);
    }
    for (k, n) in names.iter().enumerate() {
        ps(*n, if k == 0 { 4 } else { 0 });
    }
    let mut buf = vec![0f32; (w * h) as usize];
    gti(0x0DE1, 0, 0x1903, 0x1406, buf.as_mut_ptr() as *mut c_void);
    for (k, n) in names.iter().enumerate() {
        ps(*n, old[k]);
    }
    bt(0x0DE1, restore);
    Some(buf)
}

pub(super) fn zp_find_targets() -> (Option<(u32, i32, i32)>, Option<(u32, i32, i32)>) {
    let fbo = CUR_FBO.load(Relaxed);
    let atts = DG_FBO.try_lock().ok().and_then(|m| m.get(&fbo).cloned()).unwrap_or_default();
    let dims = TEXDIM.try_lock().ok().map(|d| d.clone()).unwrap_or_default();
    let r16 = atts.get(&0x8CE0).filter(|(_, l)| *l >= 0).and_then(|(t, _)| dims.get(t).filter(|v| v.2 == 0x822D).map(|v| (*t, v.0, v.1)));
    let r32 = r16.and_then(|(_, w, h)| {
        let all = DG_FBO.try_lock().ok().map(|m| m.clone()).unwrap_or_default();
        all.values().flat_map(|a| a.values().cloned().collect::<Vec<_>>()).filter(|(_, l)| *l >= 0).find_map(|(t, _)| dims.get(&t).filter(|v| v.2 == 0x822E && v.0 == w && v.1 == h).map(|v| (t, v.0, v.1)))
            .or_else(|| DG_R32_LAST.try_lock().ok().and_then(|m| m.get(&(w, h)).cloned()).filter(|t| dims.get(t).map(|v| v.2 == 0x822E).unwrap_or(false)).map(|t| (t, w, h)))
    });
    (r16, r32)
}

pub(super) unsafe fn zp_after_z() {
    let room = ZP_ROOM.lock().map(|r| r.clone()).unwrap_or_default();
    let (r16, r32) = zp_find_targets();
    let Some((t, w, h)) = r16 else {
        log(&format!("zprobe: room {}: R16F target not found among the FBO {} attachments [{}]", room, CUR_FBO.load(Relaxed), dg_fbo_att(CUR_FBO.load(Relaxed))));
        return;
    };
    let n = ZP_N.fetch_add(1, Relaxed) + 1;
    match zp_read(t, w, h) {
        Some(v) => {
            log(&format!("zprobe #{} room {} f{} hd_depth={} state={} AFTER the Z draw: R16F tex{} {}x{}: {}", n, room, FRAME.load(Relaxed), T_HD_DEPTH.load(Relaxed), ZF_STATE.load(Relaxed), t, w, h, crate::depthfix::probe_stats(&v, 7).text()));
            if let Ok(mut a) = ZP_AFTER.lock() {
                *a = Some(v);
            }
            if let Ok(mut s) = ZP_SWAP.lock() {
                *s = Some((t, w, h, r32.map(|x| x.0).unwrap_or(0), room));
            }
        }
        None => log(&format!("zprobe #{} room {}: R16F read tex{} failed", n, room, t)),
    }
}

/// End-of-frame depth probe (before swap): re-reads R16F (changed pixels after Z draw) and R32F.
pub(super) unsafe fn zp_swap() {
    let Some((t, w, h, t32, room)) = ZP_SWAP.lock().ok().and_then(|mut s| s.take()) else { return };
    let after = ZP_AFTER.lock().ok().and_then(|mut a| a.take());
    let mut bg_end: Option<Vec<f32>> = None;
    if let Some(v) = zp_read(t, w, h) {
        let changed = after.as_ref().map(|a| a.iter().zip(v.iter()).filter(|(x, y)| x.to_bits() != y.to_bits()).count()).unwrap_or(0);
        log(&format!("zprobe room {} f{} END OF FRAME: R16F tex{}: {}; pixels changed after the Z draw: {} ({:.2}%)", room, FRAME.load(Relaxed), t, crate::depthfix::probe_stats(&v, 7).text(), changed, 100.0 * changed as f64 / v.len().max(1) as f64));
        bg_end = Some(v);
    }
    if t32 != 0 {
        match zp_read(t32, w, h) {
            Some(v) => {
                log(&format!("zprobe room {} END OF FRAME: R32F tex{} {}x{}: {}", room, t32, w, h, crate::depthfix::probe_stats(&v, 7).text()));
                // same frame, background (R16F) against characters (R32F) pixel for pixel
                if let Some(bg) = bg_end.as_ref().filter(|b| b.len() == v.len()) {
                    let (n, g, l, e, m) = crate::depthfix::compare_char_depth(bg, &v, 0.01);
                    let pc = |x: usize| 100.0 * x as f64 / n.max(1) as f64;
                    log(&format!("zprobe room {} COMPARE character Z (R32F>0) against background (R16F): {} pixels; R32F greater than the background {:.1}%, lower {:.1}%, equal (+-0.01) {:.1}%; average difference R32F-background {:.4}", room, n, pc(g), pc(l), pc(e), m));
                }
            }
            None => log(&format!("zprobe room {}: R32F read tex{} failed", room, t32)),
        }
    } else {
        log(&format!("zprobe room {}: no R32F {}x{} among the attachments seen", room, w, h));
    }
}

// --- targeted captures: first deferred_zshape_p, elevator doors (ga_ele_dr / lo_elevopen)
pub(super) fn zs_is_zshape(prog: u32) -> bool {
    if let Ok(m) = ZS_PROG.try_lock() {
        if let Some(v) = m.get(&prog) {
            return *v;
        }
    }
    let v = prog_name(prog).contains("deferred_zshape");
    if let Ok(mut m) = ZS_PROG.try_lock() {
        m.insert(prog, v);
    }
    v
}

/// call from diag_draw: index of the draw in the frame, order Z / zshape, first capture on deferred_zshape_p
pub(super) fn zs_draw(prog: u32, is_z: bool) {
    let frame = FRAME.load(Relaxed);
    let idx = DG_FDRAW.fetch_add(1, Relaxed);
    if is_z {
        DG_ZIDX.store(idx, Relaxed);
        DG_ZIDX_FRAME.store(frame, Relaxed);
        return;
    }
    if !zs_is_zshape(prog) {
        return;
    }
    if ZS_LOGN.fetch_add(1, Relaxed) < 40 {
        let zi = if DG_ZIDX_FRAME.load(Relaxed) == frame { format!("Z draw no. {} -> zshape {}", DG_ZIDX.load(Relaxed), if DG_ZIDX.load(Relaxed) < idx { "AFTER the Z" } else { "before" }) } else { "no Z draw so far in this frame -> zshape BEFORE the Z (or frame without Z)".to_string() };
        log(&format!("diag: zshape f{} prog={}({}) draw no. {} of the frame, FBO {} [{}]; {}", frame, prog, prog_name(prog), idx, CUR_FBO.load(Relaxed), dg_fbo_att(CUR_FBO.load(Relaxed)), zi));
    }
    if !ZS_CAPTURED.swap(true, Relaxed) {
        start_capture("targeted capture: first deferred_zshape_p");
    }
}

pub(super) fn zt_opened(base: &str) {
    if !T_DIAG.load(Relaxed) || !crate::depthfix::targeted_capture_name(base) {
        return;
    }
    if ZT_CAPS.fetch_add(1, Relaxed) >= 6 {
        return;
    }
    log(&format!("diag: targeted capture: the engine opens {} (f{}); capturing now and at the next zbm upload", base, FRAME.load(Relaxed)));
    if let Ok(mut p) = ZT_PENDING.lock() {
        *p = base.to_string();
    }
    start_capture(&format!("targeted capture: opening {}", base));
}

/// upload of the zbm (full or partial): if there is a targeted capture waiting, it starts now
pub(super) fn zt_zbm_upload(what: &str) {
    let p = ZT_PENDING.lock().ok().map(|mut p| std::mem::take(&mut *p)).unwrap_or_default();
    if !p.is_empty() {
        CAP_FRAMES.store(0, Relaxed);
        start_capture(&format!("targeted capture: {} after {}", what, p));
    }
}


// ---------------------------------------------------------------- scenes: reflections (src/scenes.rs, native/retrorbis_grim_scene.cpp)
#[repr(C)]
pub(super) struct RetrOrbisSceneSrc {
    pub(super) vs: *const c_char,
    pub(super) feet: *const c_char,
    pub(super) feet2: *const c_char,
    pub(super) refl: *const c_char,
    // mip of the probe, glow (the probe lives inside FS_REFL)
    pub(super) pmip: *const c_char,
    pub(super) glow: *const c_char,
    // particles
    pub(super) pvs: *const c_char,
    pub(super) pfs: *const c_char,
    // Next-Gen scene pass (quarter-res downsample + fullscreen composite).
    pub(super) ngdown: *const c_char,
    pub(super) ng: *const c_char,
}
extern "C" {
    pub(super) fn retrorbis_scene_pre(p: *const crate::scene::SceneParams, row: *const crate::scene::NativeRow, lights: *const crate::lights::NativeLights, parts: *const crate::particles::NativeParticles, src: *const RetrOrbisSceneSrc, logfn: extern "C" fn(*const c_char), prog: u32, time: f32, ng: *const crate::nextgen::NativeNg) -> i32;
    pub(super) fn retrorbis_scene_post();
}
pub(super) extern "C" fn scene_log(s: *const c_char) {
    if s.is_null() {
        return;
    }
    let t = unsafe { CStr::from_ptr(s) }.to_string_lossy().to_string();
    if t.starts_with("scene: reflections GPU time median ") || t.starts_with("scene: particles GPU time median ") {
        log_verbose(&t);
    } else {
        log(&t);
    }
}
/// live parameters (None = pass never activatable in this session)
pub(super) static SCENE_P: Mutex<Option<crate::scene::SceneParams>> = Mutex::new(None);
/// limiters of the F10 slider rows (reflection, lights)
pub(super) static SCENE_LOG_LIM: Mutex<(crate::scene::LogLimit, crate::scene::LogLimit, crate::scene::LogLimit)> = Mutex::new((crate::scene::LogLimit::new(), crate::scene::LogLimit::new(), crate::scene::LogLimit::new()));
pub(super) static SCENE_ROWS: OnceLock<Vec<crate::scene::SceneRow>> = OnceLock::new();
// lamp/probe lines of the same table
pub(super) static SCENE_LAMPS: OnceLock<Vec<crate::lights::Lamp>> = OnceLock::new();
pub(super) static SCENE_PROBES: OnceLock<Vec<crate::lights::Probe>> = OnceLock::new();
// part lines of the same table
pub(super) static SCENE_PARTS: OnceLock<Vec<Vec<crate::particles::Emitter>>> = OnceLock::new();
// Foreground occluder rows from the scene table (painted foreground objects).
pub(super) static SCENE_OCCL: OnceLock<Vec<crate::occl::Occl>> = OnceLock::new();
pub(super) static SCENE_DEAD: AtomicBool = AtomicBool::new(false);
/// key `scenes` of the toml at startup: with false the F7 key is not even read (as wide)
pub(super) static SCENE_CFG: AtomicBool = AtomicBool::new(false);
pub(super) static SCENE_VK: AtomicU32 = AtomicU32::new(0x76);
pub(super) static SCENE_KEY_PREV: AtomicBool = AtomicBool::new(false);
pub(super) static SCENE_FNS: [AtomicUsize; 3] = [AtomicUsize::new(0), AtomicUsize::new(0), AtomicUsize::new(0)];
pub(super) static SCENE_LAST_PASS: AtomicU32 = AtomicU32::new(u32::MAX);
pub(super) static SCENE_LAST_OK: AtomicU32 = AtomicU32::new(u32::MAX);
pub(super) static SCENE_OFF_SKIPS: AtomicU32 = AtomicU32::new(0);
pub(super) static SCENE_PASSES: AtomicU32 = AtomicU32::new(0);
pub(super) static SCENE_ROOM_LOG: Mutex<String> = Mutex::new(String::new());
pub(super) static SCENE_ROW_TEXT: Mutex<String> = Mutex::new(String::new());
pub(super) static SCENE_T0: OnceLock<std::time::Instant> = OnceLock::new();

/// at every F8, a line with the live values of the pass (log only, no GL call)
pub(super) fn scene_f8_note(f: u32) {
    let Some(p) = SCENE_P.try_lock().ok().and_then(|g| *g) else { return };
    let room = scene_room();
    let rows = SCENE_ROWS.get().map(|v| v.as_slice()).unwrap_or(&[]);
    log(&crate::scene::f8_line(f, &room, crate::scene::row_for(rows, &room), &p));
    let (lamps, probe) = scene_lights_for(&room);
    log(&crate::lights::lights_f8_line(f, &room, &lamps, probe, &p));
    log(&crate::particles::particles_f8_line(f, &room, scene_parts_for(&room), &p));
}

/// emitters of the room particles (room = scene_room key; slice, no allocation)
pub(super) fn scene_parts_for(room: &str) -> &'static [crate::particles::Emitter] {
    SCENE_PARTS.get().map(|v| crate::particles::room_slice(v.as_slice(), room)).unwrap_or(&[])
}

/// lamps and probe of the room (table loaded at startup)
pub(super) fn scene_lights_for(room: &str) -> (Vec<&'static crate::lights::Lamp>, Option<&'static crate::lights::Probe>) {
    let lamps = SCENE_LAMPS.get().map(|v| crate::lights::lamps_for(v.as_slice(), room)).unwrap_or_default();
    let probe = SCENE_PROBES.get().and_then(|v| crate::lights::probe_for(v.as_slice(), room));
    (lamps, probe)
}

pub(super) fn scene_room() -> String {
    ROOM.lock().map(|r| crate::wdiag::room_key(&r.0)).unwrap_or_default()
}

/// In the draw, immediately first of the call true. true = pass done: after the draw va called retrorbis_scene_post().
/// with the parameters off it returns before any GL call (only atomics and a lock).
pub(super) fn scene_pre() -> bool {
    if SCENE_DEAD.load(Relaxed) {
        return false;
    }
    let Some(p) = SCENE_P.try_lock().ok().and_then(|g| *g) else { return false };
    let p = scene_shown(p);   // look dissolve
    if !p.any_active() || CUR_FBO.load(Relaxed) != 0 {
        return false;
    }
    let prog = CUR_PROG.load(Relaxed);
    if wide_prog_kind(prog) != 1 {
        return false;
    }
    let f = FRAME.load(Relaxed);
    if SCENE_LAST_PASS.swap(f, Relaxed) == f {
        return false; // only one present per frame
    }
    // only in the frame with the Z draw of the room (3D scene); ESC menu, movies, logos: nothing
    // Also run on animated scenes without a Z pass when character lighting ran this frame in the same room.
    let anim_f = CHAR_FRAME.load(Relaxed) == f && SCENE_FRAME.load(Relaxed) != u32::MAX && Z_ROOM_GEN.load(Relaxed) == ROOM_GEN.load(Relaxed);
    if SCENE_FRAME.load(Relaxed) != f && !anim_f {
        let n = SCENE_OFF_SKIPS.fetch_add(1, Relaxed) + 1;
        if n == 1 || n % 3600 == 0 {
            log_verbose(&format!("scene: present without a 3D scene (menu/movie/logos): reflections and lights not applied ({} frames so far)", n));
        }
        return false;
    }
    let room = scene_room();
    let rows = SCENE_ROWS.get().map(|v| v.as_slice()).unwrap_or(&[]);
    let row = crate::scene::row_for(rows, &room);
    let (lamps, probe) = scene_lights_for(&room);
    if let Ok(mut l) = SCENE_ROOM_LOG.try_lock() {
        if *l != room {
            *l = room.clone();
            let t = match row {
                Some(r) => format!("room {}: line {:?} strength {:.2} (x{:.2}) blur {:.2} (x{:.2}) waves {:.2} fade {:.2} z {:.3}..{:.3}, {} vertices", room, r.kind, r.strength, p.strength, r.blur, p.blur, r.ripple, r.fade, r.zmin, r.zmax, r.poly.len()),
                None => format!("room {}: no surface in the table: no reflection", if room.is_empty() { "?" } else { &room }),
            };
            let oc = match SCENE_OCCL.get().and_then(|v| crate::occl::occl_for(v.as_slice(), &room)) {
                Some(o) => format!("; occl {} ({} vertices, {})", o.name, o.poly.len(), if p.occl != 0 { "on" } else { "off via scene_occl" }),
                None => String::new(),
            };
            let t = format!("{}; lights: {}; {}{}", t, crate::lights::room_text(&lamps, probe, &p), crate::particles::room_text(scene_parts_for(&room), &p), oc);
            log_verbose(&format!("scene: {}", t));
            if let Ok(mut s) = SCENE_ROW_TEXT.try_lock() {
                *s = t;
            }
        }
    }
    let t = SCENE_T0.get_or_init(std::time::Instant::now).elapsed().as_secs_f32() % 3600.0;
    // reflection only with the surface row and reflections on; glow and probe from the lamp/probe rows
    let nr = match row {
        Some(r) if p.reflect_active() => crate::scene::native_row(r, &p),
        _ => crate::scene::native_row_none(&room),
    };
    let mut nl = crate::lights::native_lights(&lamps, probe, &p, t as f64);
    crate::occl::apply(&mut nl, SCENE_OCCL.get().and_then(|v| crate::occl::occl_for(v.as_slice(), &room)), p.occl != 0);
    // particles of the room (fixed struct on the stack, no allocation per frame on top of those already used)
    let np = crate::particles::native_particles(scene_parts_for(&room), &lamps, &p, t as f64);
    // Next-Gen shader of the room (rim, contact, bloom, ssr, haze, caustics, halation, vignette, windows, flare)
    let ng = crate::nextgen::native_ng(&room, row, &lamps, scene_parts_for(&room), &p);
    if nr.npoly < 3 && !nl.active() && !np.active() && !ng.active() {
        return false;
    }
    let src = RetrOrbisSceneSrc {
        vs: crate::scene::VS.as_ptr() as *const c_char,
        feet: crate::scene::FS_FEET.as_ptr() as *const c_char,
        feet2: crate::scene::FS_FEET2.as_ptr() as *const c_char,
        refl: crate::scene::FS_REFL.as_ptr() as *const c_char,
        pmip: crate::lights::FS_PMIP.as_ptr() as *const c_char,
        glow: crate::lights::FS_GLOW.as_ptr() as *const c_char,
        pvs: crate::particles::VS_PART.as_ptr() as *const c_char,
        pfs: crate::particles::FS_PART.as_ptr() as *const c_char,
        ngdown: crate::nextgen::FS_NGDOWN.as_ptr() as *const c_char,
        ng: crate::nextgen::FS_NG.as_ptr() as *const c_char,
    };
    let pt = qpc_us();
    let scr = catch_unwind(AssertUnwindSafe(|| unsafe { retrorbis_scene_pre(&p, &nr, &nl, &np, &src, scene_log, prog, t, &ng) }));
    pf_add(5, qpc_us().saturating_sub(pt));
    match scr {
        Ok(0) => {
            SCENE_LAST_OK.store(f, Relaxed);
            let n = SCENE_PASSES.fetch_add(1, Relaxed) + 1;
            if n % 36000 == 0 {
                log_verbose(&format!("scene: {} frames with the pass (reflections/lights), {} presents outside a scene skipped", n, SCENE_OFF_SKIPS.load(Relaxed)));
            }
            true
        }
        Ok(1) => false,
        Ok(code) => {
            SCENE_DEAD.store(true, Relaxed);
            log(&format!("scene: INITIALISATION FAILED (code {}): reflections and lights disabled for this session, the game continues as in the original game", code));
            false
        }
        Err(_) => {
            SCENE_DEAD.store(true, Relaxed);
            log("scene: PANIC in the pass: reflections and lights disabled for this session");
            false
        }
    }
}

/// Hotkey scene_key (F7): toggles scene reflections live when the game window has focus.
pub(super) fn scene_poll() {
    if !SCENE_CFG.load(Relaxed) {
        return;
    }
    unsafe {
        if SCENE_FNS[0].load(Relaxed) == 0 {
            SCENE_FNS[0].store(user32_fn(b"GetAsyncKeyState\0"), Relaxed);
            SCENE_FNS[1].store(user32_fn(b"GetForegroundWindow\0"), Relaxed);
            SCENE_FNS[2].store(user32_fn(b"GetWindowThreadProcessId\0"), Relaxed);
            if SCENE_FNS.iter().any(|f| f.load(Relaxed) == 0) {
                SCENE_CFG.store(false, Relaxed);
                log("scene: keyboard functions not found: scene_key disabled (the F10 checkbox remains)");
                return;
            }
        }
        let vk = SCENE_VK.load(Relaxed) as i32;
        if vk == 0 || OVL_TEXT_INPUT.load(Relaxed) {
            return;
        }
        let gaks: unsafe extern "system" fn(i32) -> i16 = std::mem::transmute(SCENE_FNS[0].load(Relaxed));
        let down = gaks(vk) as u16 & 0x8000 != 0;
        let edge = down && !SCENE_KEY_PREV.swap(down, Relaxed);
        if !down {
            SCENE_KEY_PREV.store(false, Relaxed);
        }
        if !edge {
            return;
        }
        let gfw: unsafe extern "system" fn() -> Handle = std::mem::transmute(SCENE_FNS[1].load(Relaxed));
        let gwtp: unsafe extern "system" fn(Handle, *mut u32) -> u32 = std::mem::transmute(SCENE_FNS[2].load(Relaxed));
        let mut pid = 0u32;
        gwtp(gfw(), &mut pid);
        if pid != GetCurrentProcessId() {
            return;
        }
    }
    if let Ok(mut g) = SCENE_P.lock() {
        if let Some(p) = g.as_mut() {
            look_fade_begin("Reflections (F7)");
            p.reflect = 1 - (p.reflect != 0) as i32;
            if p.reflect != 0 {
                p.master = 1;
            }
            log(&format!("scene: reflections {} from scene_key (frame {}, room {})", if p.reflect != 0 { "ON" } else { "OFF: frame as in the original game" }, FRAME.load(Relaxed), scene_room()));
        }
    }
}

// ---- F6 = all Scenes effects, F12 / top of F10 = Master of the whole mod
pub(super) static SCENE_ALL_VK: AtomicU32 = AtomicU32::new(0x75);
pub(super) static SCENE_ALL_PREV: AtomicBool = AtomicBool::new(false);
pub(super) static SCENE_ALL_SAVED: Mutex<Option<crate::scene::SceneParams>> = Mutex::new(None);
pub(super) static MASTER_VK: AtomicU32 = AtomicU32::new(0x7B);
pub(super) static MASTER_PREV: AtomicBool = AtomicBool::new(false);
pub(super) static MASTER_ON: AtomicBool = AtomicBool::new(true);
/// Pending request from F10 checkbox: -1 = none, 0 = off, 1 = on (applied at end-of-frame poll).
pub(super) static MASTER_REQ: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);
pub(super) static S31_FNS: [AtomicUsize; 3] = [AtomicUsize::new(0), AtomicUsize::new(0), AtomicUsize::new(0)];
#[derive(Clone, Copy)]
pub(super) struct MasterSaved {
    pub(super) scene: Option<crate::scene::SceneParams>,
    pub(super) fx: Option<crate::fx::FxParams>,
    pub(super) wide: Option<WideParams>,
    pub(super) ab_orig: bool,
    pub(super) hd_depth: bool,
}
pub(super) static MASTER: Mutex<crate::master::Master<MasterSaved>> = Mutex::new(crate::master::Master::new());

/// Master OFF disables all mod features (original 640x480 backgrounds, no scene/FX/CRT/16:9/HD depth).
pub(super) fn master_apply(on: bool) {
    let Ok(mut m) = MASTER.lock() else { return };
    if on == m.is_on() {
        return;
    }
    if !on {
        let cur = MasterSaved { scene: SCENE_P.lock().ok().and_then(|g| *g), fx: FX.lock().ok().and_then(|g| *g), wide: WIDE_P.lock().ok().and_then(|g| *g), ab_orig: AB_ORIG.load(Relaxed), hd_depth: T_HD_DEPTH.load(Relaxed) };
        m.turn_off(cur);
        if let Ok(mut g) = SCENE_P.lock() {
            if let Some(p) = g.as_mut() {
                crate::master::scene_vanilla(p);
            }
        }
        if let Ok(mut g) = FX.lock() {
            if let Some(p) = g.as_mut() {
                p.master = 0;
            }
        }
        if let Ok(mut g) = WIDE_P.lock() {
            if let Some(p) = g.as_mut() {
                crate::master::wide_vanilla(p);
            }
        }
        WIDE_Q2.store(false, Relaxed);
        T_HD_DEPTH.store(false, Relaxed);
        unsafe { ab_set(true) };
        MASTER_ON.store(false, Relaxed);
        log(&format!("master: MOD OFF (frame {}, room {}): original backgrounds, Scene, effects/Look/CRT, 16:9, glass and HD depth off; state saved", FRAME.load(Relaxed), scene_room()));
    } else {
        if let Some(sv) = m.turn_on() {
            if let (Some(s), Ok(mut g)) = (sv.scene, SCENE_P.lock()) {
                *g = Some(s);
            }
            if let (Some(f), Ok(mut g)) = (sv.fx, FX.lock()) {
                *g = Some(f);
            }
            if let Some(w) = sv.wide {
                WIDE_Q2.store(w.q2 != 0, Relaxed);
                if let Ok(mut g) = WIDE_P.lock() {
                    *g = Some(w);
                }
            }
            T_HD_DEPTH.store(sv.hd_depth, Relaxed);
            unsafe { ab_set(sv.ab_orig) };
        }
        MASTER_ON.store(true, Relaxed);
        log(&format!("master: MOD BACK ON (frame {}, room {}): all previous settings restored", FRAME.load(Relaxed), scene_room()));
    }
}

/// Polls F6 (scene_all_key) and F12 (master_key) when focused, plus F10 Master checkbox requests.
pub(super) fn keys_s31_poll() {
    let req = MASTER_REQ.swap(-1, Relaxed);
    if req >= 0 {
        master_request(req != 0);   // F12 dissolve
    }
    unsafe {
        if S31_FNS[0].load(Relaxed) == 0 {
            S31_FNS[0].store(user32_fn(b"GetAsyncKeyState\0"), Relaxed);
            S31_FNS[1].store(user32_fn(b"GetForegroundWindow\0"), Relaxed);
            S31_FNS[2].store(user32_fn(b"GetWindowThreadProcessId\0"), Relaxed);
            if S31_FNS.iter().any(|f| f.load(Relaxed) == 0) {
                return;
            }
        }
        if OVL_TEXT_INPUT.load(Relaxed) {
            return;
        }
        let gaks: unsafe extern "system" fn(i32) -> i16 = std::mem::transmute(S31_FNS[0].load(Relaxed));
        let vk6 = SCENE_ALL_VK.load(Relaxed) as i32;
        let d6 = SCENE_CFG.load(Relaxed) && vk6 != 0 && gaks(vk6) as u16 & 0x8000 != 0;
        let mut e6 = d6 && !SCENE_ALL_PREV.swap(d6, Relaxed);
        if !d6 {
            SCENE_ALL_PREV.store(false, Relaxed);
        }
        let vkm = MASTER_VK.load(Relaxed) as i32;
        let dm = vkm != 0 && gaks(vkm) as u16 & 0x8000 != 0;
        let mut em = dm && !MASTER_PREV.swap(dm, Relaxed);
        if !dm {
            MASTER_PREV.store(false, Relaxed);
        }
        if !e6 && !em {
            return;
        }
        let gfw: unsafe extern "system" fn() -> Handle = std::mem::transmute(S31_FNS[1].load(Relaxed));
        let gwtp: unsafe extern "system" fn(Handle, *mut u32) -> u32 = std::mem::transmute(S31_FNS[2].load(Relaxed));
        let mut pid = 0u32;
        gwtp(gfw(), &mut pid);
        if pid != GetCurrentProcessId() {
            e6 = false;
            em = false;
        }
        if e6 {
            if let (Ok(mut g), Ok(mut sv)) = (SCENE_P.lock(), SCENE_ALL_SAVED.lock()) {
                if let Some(p) = g.as_mut() {
                    look_fade_begin("Scene Effects (F6)");
                    let now = crate::master::scene_all_toggle(p, &mut sv);
                    log(&format!("scene: ALL Scene effects {} from scene_all_key (frame {}, room {})", if now { "ON" } else { "OFF" }, FRAME.load(Relaxed), scene_room()));
                }
            }
        }
        if em {
            master_request(!MASTER_ON.load(Relaxed));   // F12 dissolve
        }
    }
}

/// state for F10: 0 off, 1 active in this room, 2 no line for the room, 3 outside scene, 4 pass failed, 5 on but not still drawn
pub(super) fn scene_state(p: &crate::scene::SceneParams) -> i32 {
    let f = FRAME.load(Relaxed);
    if SCENE_DEAD.load(Relaxed) {
        4
    } else if !p.any_active() {
        0
    } else if f.wrapping_sub(SCENE_LAST_OK.load(Relaxed)) < 30 {
        1
    } else if !scene_now(f) {
        3
    } else if crate::scene::row_for(SCENE_ROWS.get().map(|v| v.as_slice()).unwrap_or(&[]), &scene_room()).is_none() && {
        let (l, pr) = scene_lights_for(&scene_room());
        l.is_empty() && pr.is_none() && scene_parts_for(&scene_room()).is_empty()
    } {
        2
    } else {
        5
    }
}

// ---------------------------------------------------------------- true fake 16:9 (src/wide.rs, native/retrorbis_grim_wide.cpp)
// Q2 present pass: game present quad (textured_gamma_quad_p on FBO 0) samples the scene with adaptive 16:9 curve.
// same 4:3 texture with the Q2 curve (patched game shader, widened viewport). Decorative bands (256x1080) skipped: the arrows
// Gold inventory borders are drawn separately and pass through; CRT/glass runs in our pass before the overlay.
// Mouse: SDL_PollEvent / SDL_GetMouseState hooked; inverse Q2 only with an active 3D scene and outside UI sprites.
pub(super) use crate::wide::{QuadMode, WideParams};

#[repr(C)]
pub(super) struct RetrOrbisWideSrc {
    pub(super) vs: *const c_char,
    pub(super) fs: *const c_char,
}
extern "C" {
    pub(super) fn retrorbis_wide_frame(p: *const WideParams, r3: *const f32, src: *const RetrOrbisWideSrc, logfn: extern "C" fn(*const c_char), w: i32, h: i32) -> i32;
    pub(super) fn retrorbis_trans_frame(mode: i32, a: f32, dg: f32, src: *const RetrOrbisWideSrc, logfn: extern "C" fn(*const c_char), w: i32, h: i32) -> i32;
    pub(super) fn retrorbis_wide_readback(logfn: extern "C" fn(*const c_char), w: i32, h: i32, out: *mut u8) -> i32;
}
pub(super) static WIDE_ON: AtomicBool = AtomicBool::new(false);
pub(super) static WIDE_DEAD: AtomicBool = AtomicBool::new(false);
pub(super) static WIDE_Q2: AtomicBool = AtomicBool::new(false);
pub(super) static WIDE_CURSOR_FIX: AtomicBool = AtomicBool::new(false);
pub(super) static WIDE_P: Mutex<Option<WideParams>> = Mutex::new(None);
pub(super) static WIDE_KIND: Mutex<BTreeMap<u32, u8>> = Mutex::new(BTreeMap::new());
pub(super) static WIDE_LOC: Mutex<BTreeMap<u32, (i32, i32)>> = Mutex::new(BTreeMap::new());
pub(super) static WIDE_PRESENT_FRAME: AtomicU32 = AtomicU32::new(u32::MAX);
/// Present quad mode: 0 = unknown, 1 = 4:3 quad (+-0.75), 2 = native 16:9 (+-1).
pub(super) static WIDE_MODE: AtomicU32 = AtomicU32::new(0);
pub(super) static WIDE_ACTIVE: AtomicBool = AtomicBool::new(false);
pub(super) static WIDE_UNI_ON: AtomicBool = AtomicBool::new(false);
pub(super) static WIDE_W: AtomicU32 = AtomicU32::new(0);
pub(super) static WIDE_H: AtomicU32 = AtomicU32::new(0);
pub(super) static WIDE_WINW: AtomicU32 = AtomicU32::new(0);
pub(super) static WIDE_CRT_K: AtomicU32 = AtomicU32::new(0);
pub(super) static WIDE_LOGN: AtomicU32 = AtomicU32::new(0);
pub(super) static WIDE_INSPECT: AtomicU32 = AtomicU32::new(0);
/// Safety cap on UI quads inspected per frame.
pub(super) const WIDE_INSPECT_MAX: u32 = 512;
/// Diagnostic log counters for cursor sprite changes and UI quads under the pointer.
pub(super) static WIDE_DIAG_CUR: AtomicU32 = AtomicU32::new(0);
pub(super) static WIDE_DIAG_UI: AtomicU32 = AtomicU32::new(0);
pub(super) static WIDE_DIAG_UIKEY: Mutex<String> = Mutex::new(String::new());
/// Sideband pointer state (-1 = left, +1 = right, 0 = inside) and delivered game coordinates.
pub(super) static WIDE_BAND: [std::sync::atomic::AtomicI32; 3] = [const { std::sync::atomic::AtomicI32::new(0) }; 3];
pub(super) static WIDE_DIAG_BAND: AtomicU32 = AtomicU32::new(0);
pub(super) static WIDE_DIAG_LATCH: AtomicU32 = AtomicU32::new(0);
pub(super) static WIDE_LATCH: Mutex<Option<crate::wide::Latch>> = Mutex::new(None);
pub(super) static WIDE_RECTS_CUR: Mutex<Vec<[f32; 4]>> = Mutex::new(Vec::new());
pub(super) static WIDE_RECTS_LAST: Mutex<Vec<[f32; 4]>> = Mutex::new(Vec::new());
pub(super) static WIDE_STATE_KEY: Mutex<String> = Mutex::new(String::new());
/// pointer: real (x, y) and what the game sees (x', y'), window px
pub(super) static WIDE_PTR: [std::sync::atomic::AtomicI32; 4] = [const { std::sync::atomic::AtomicI32::new(0) }; 4];
pub(super) static WIDE_CLICKS: AtomicU32 = AtomicU32::new(0);
pub(super) static WIDE_CURSOR_LOGN: AtomicU32 = AtomicU32::new(0);
pub(super) static WIDE_CURSOR_SEEN: AtomicU32 = AtomicU32::new(0);
pub(super) static WIDE_SCENE_PREV: AtomicBool = AtomicBool::new(false);
pub(super) static WIDE_SCENE_LOGN: AtomicU32 = AtomicU32::new(0);
pub(super) static WIDE_VK: AtomicU32 = AtomicU32::new(0x78);
pub(super) static WIDE_KEY_PREV: AtomicBool = AtomicBool::new(false);
pub(super) static WIDE_FNS: [AtomicUsize; 3] = [const { AtomicUsize::new(0) }; 3];
pub(super) static ORIG_POLL: AtomicUsize = AtomicUsize::new(0);
pub(super) static ORIG_GETMOUSE: AtomicUsize = AtomicUsize::new(0);
pub(super) static CAPTURE_VK: AtomicU32 = AtomicU32::new(0x77);
/// target of the cursor (frame point before the inverse Q2, window px) and recognised cursor texture
pub(super) static WIDE_TGT: [std::sync::atomic::AtomicI32; 2] = [const { std::sync::atomic::AtomicI32::new(0) }; 2];
pub(super) static WIDE_CURSOR_TEX: AtomicU32 = AtomicU32::new(0);
/// 96x96 textures created so far and cursor texture (by creation order, 0 = not seen yet)
pub(super) static WIDE_TEX96_N: AtomicU32 = AtomicU32::new(0);
pub(super) static WIDE_CROSSHAIR_TEX: AtomicU32 = AtomicU32::new(0);
/// Diagnostic counters for SDL_GetMouseState (60 frames per mode) and cursor samples.
pub(super) static WIDE_DIAG_GM_N: AtomicU32 = AtomicU32::new(0);
pub(super) static WIDE_DIAG_GM_F: AtomicU32 = AtomicU32::new(u32::MAX);
pub(super) static WIDE_DIAG_GM_MODE: AtomicU32 = AtomicU32::new(u32::MAX);
pub(super) static WIDE_DIAG_CS_N: AtomicU32 = AtomicU32::new(0);
pub(super) static WIDE_DIAG_CS_F: AtomicU32 = AtomicU32::new(u32::MAX);
pub(super) static WIDE_EDGES_PREV: AtomicU32 = AtomicU32::new(u32::MAX);
/// Last SDL_GetMouseState call: target (x, y) and returned (x, y).
/// window px; [4] = 1 if valid. The cursor offset uses this pair (motion events can be older).
pub(super) static WIDE_GMS: [std::sync::atomic::AtomicI32; 5] = [const { std::sync::atomic::AtomicI32::new(0) }; 5];
pub(super) static WIDE_LAST_BAND_TEX: AtomicU32 = AtomicU32::new(0);
/// for 96x96 textures: last centre of the sprite and of the pointer, to tell a still HUD from the cursor
pub(super) static WIDE_CURSOR_TRACK: Mutex<BTreeMap<u32, crate::wide::CursorTrack>> = Mutex::new(BTreeMap::new());
pub(super) static WIDE_TEXT_EVER: AtomicBool = AtomicBool::new(false);
/// 0 intro, 1 menu, 2 scene (wide::ScreenKind)
pub(super) static WIDE_KIND_NOW: AtomicU32 = AtomicU32::new(0);
pub(super) static WIDE_KIND_LOGN: AtomicU32 = AtomicU32::new(0);
pub(super) static WIDE_UIHIT_LOGN: AtomicU32 = AtomicU32::new(0);
/// screenshot (screenshot_key, default F8)
pub(super) static SHOT_VK: AtomicU32 = AtomicU32::new(0x77);
pub(super) static SHOT_REQ: AtomicBool = AtomicBool::new(false);
pub(super) static SHOT_KEY_PREV: AtomicBool = AtomicBool::new(false);
pub(super) static SHOT_BUSY: AtomicBool = AtomicBool::new(false);
pub(super) static SHOT_LAST: Mutex<String> = Mutex::new(String::new());
/// welcome
pub(super) static WELCOME_ON: AtomicBool = AtomicBool::new(true);
pub(super) static WELCOME_DONE: AtomicBool = AtomicBool::new(false);
pub(super) static WELCOME_T0: Mutex<Option<std::time::Instant>> = Mutex::new(None);

pub(super) extern "C" fn wide_log(s: *const c_char) {
    if !s.is_null() {
        log(&unsafe { CStr::from_ptr(s) }.to_string_lossy());
    }
}

pub(super) fn wide_params() -> Option<WideParams> {
    WIDE_P.lock().ok().and_then(|g| *g)
}

/// Draw classification: 1 = present quad (textured_gamma_quad_p), 2 = sprite textured_quad*, 0 = other.
pub(super) fn wide_prog_kind(prog: u32) -> u8 {
    if prog == 0 {
        return 0;
    }
    if let Ok(m) = WIDE_KIND.try_lock() {
        if let Some(k) = m.get(&prog) {
            return *k;
        }
    }
    let Some(st) = STATE.get() else { return 0 };
    let shs: Vec<u32> = match PROGS.try_lock().ok().and_then(|p| p.get(&prog).cloned()) {
        Some(v) => v,
        None => return 0,
    };
    let Ok(sh) = SHADERS.try_lock() else { return 0 };
    let mut k = 0u8;
    for s in &shs {
        if let Some(i) = sh.get(s) {
            match st.shnames.get(&i.md5).map(|x| x.as_str()) {
                Some("textured_gamma_quad_p") => k = 1,
                Some("text_p") if k == 0 => k = 3,
                Some(n) if n.starts_with("textured_quad") && n.ends_with("_p") && k == 0 => k = 2,
                _ => {}
            }
        }
    }
    drop(sh);
    if let Ok(mut m) = WIDE_KIND.try_lock() {
        m.insert(prog, k);
    }
    k
}

pub(super) fn wide_locs(prog: u32) -> (i32, i32) {
    if let Ok(m) = WIDE_LOC.try_lock() {
        if let Some(l) = m.get(&prog) {
            return *l;
        }
    }
    let p = wd_gl("glGetUniformLocation");
    if p == 0 {
        return (-1, -1);
    }
    let f: unsafe extern "system" fn(u32, *const c_char) -> i32 = unsafe { std::mem::transmute(p) };
    let l = unsafe { (f(prog, b"retrorbis_q2a\0".as_ptr() as *const c_char), f(prog, b"retrorbis_q2b\0".as_ptr() as *const c_char)) };
    if let Ok(mut m) = WIDE_LOC.try_lock() {
        m.insert(prog, l);
    }
    l
}

/// Computes NDC bounding box (xmin, ymin, xmax, ymax) of the first vertices in attribute 0.
pub(super) unsafe fn wide_quad_bbox(base: i32, count: i32) -> Option<(f32, f32, f32, f32)> {
    let (gva, gvp) = (wd_gl("glGetVertexAttribiv"), wd_gl("glGetVertexAttribPointerv"));
    if gva == 0 || gvp == 0 || count < 3 {
        return None;
    }
    let get_va: unsafe extern "system" fn(u32, u32, *mut i32) = std::mem::transmute(gva);
    let get_vp: unsafe extern "system" fn(u32, u32, *mut *mut c_void) = std::mem::transmute(gvp);
    let (mut en, mut sz, mut st, mut ty, mut buf) = (0i32, 0i32, 0i32, 0i32, 0i32);
    get_va(0, 0x8622, &mut en);
    if en == 0 {
        return None;
    }
    get_va(0, 0x8623, &mut sz);
    get_va(0, 0x8624, &mut st);
    get_va(0, 0x8625, &mut ty);
    get_va(0, 0x889F, &mut buf);
    let mut ptr: *mut c_void = std::ptr::null_mut();
    get_vp(0, 0x8645, &mut ptr);
    let comp = match ty as u32 {
        0x1406 | 0x1404 | 0x1405 => 4,
        0x1402 | 0x1403 | 0x140B => 2,
        _ => 1,
    };
    let stride = if st > 0 { st as usize } else { comp * sz.max(1) as usize };
    let n = (count as usize).min(6);
    let off = ptr as usize + (base.max(0) as usize) * stride;
    let b = wd_read_buffer(buf.max(0) as u32, off, stride * n)?;
    let v = crate::wdiag::decode_attr(&b, ty as u32, sz.max(1) as usize, stride, 0, n);
    crate::wdiag::bbox2(&v)
}

pub(super) fn wide_log_n(msg: String) {
    if WIDE_LOGN.fetch_add(1, Relaxed) < 400 {
        log(&msg);
    }
}

#[derive(Clone, Copy)]
pub(super) enum WideAct {
    None,
    Skip,
    /// viewport (x, y, w, h) and scissor from before, to put back after the draw
    Restore([i32; 4], bool),
}

pub(super) unsafe fn wide_set_uniforms(loc: (i32, i32), on: bool, q: &crate::wide::Q2) {
    let bal = wide_params().map(|p| p.balance).unwrap_or(crate::wide::BALANCE_DEFAULT);
    let p = wd_gl("glUniform4f");
    if p == 0 || loc.0 < 0 || loc.1 < 0 {
        return;
    }
    let f: unsafe extern "system" fn(i32, f32, f32, f32, f32) = std::mem::transmute(p);
    f(loc.0, if on { 1.0 } else { 0.0 }, q.r, q.s, q.l);
    f(loc.1, q.w, q.ws, bal, 0.0);
    WIDE_UNI_ON.store(on, Relaxed);
}

