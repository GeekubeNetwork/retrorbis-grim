// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
//! RetrOrbis for Grim Fandango (retrorbis_grim) - retrorbis-grim-loader. Developer: Geekube Network. License: see LICENSE (placeholder).
//! ~300 ms smoothstep dissolve when the look changes (built-in Look, Custom preset load, Reset to Built-in,
//! "Defaults" of Color & Effects and of CRT & Glass). Pure functions, no Windows and no GL: win.rs keeps one Fade per
//! parameter block (effects pass, 16:9 CRT/glass pass, Scene pass) and feeds it the real target values every frame.
//!
//! Rules:
//! - The real been (F10 sliders, saved config) switches at once; only the copy sent to the renderer is blended.
//! - A switch starts from what is on screen right now (Fade::begin uses the last value noted by the renderer), so a
//!   second switch during a fade restarts smoothly from the current blend.
//! - On/off flags: during the fade a pass is on if it is on at either end; the side where it is off counts as its neutral
//!   strength (0, saturation 1, LUT identity). Turning on starts at strength 0, turning off (also the master switch, as with
//!   Original) keeps the pass running while its strength fades to 0 and disables it at t = 1.
//! - Not-look values (frame counters, degauss, 4:3 area, Extended 16:9 geometry, occlusion, 3D AA) always as from the target.

use crate::fx::FxParams;
use crate::scene::SceneParams;
use crate::wide::WideParams;

/// Default length of the dissolve in milliseconds (Transition Speed "Normal (300 ms)").
pub const FADE_MS: u32 = 300;
/// Longest Transition Speed (ms).
pub const FADE_MS_MAX: u32 = 1000;

/// default Transition Speed "Smooth (500 ms)" (was Normal 300 ms in).
pub const FADE_DEFAULT_MS: u32 = 500;

/// global Transition Speed (toml look_fade_ms, 0..1000, default 500). 0 = Instant (no dissolve).
static FADE_MS_NOW: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(FADE_DEFAULT_MS);

/// Sets the global Transition Speed (clamped to 0..=1000).
pub fn set_fade_ms(ms: u32) {
    FADE_MS_NOW.store(ms.min(FADE_MS_MAX), std::sync::atomic::Ordering::Relaxed);
}

/// Current global Transition Speed in ms (0 = Instant).
pub fn fade_ms() -> u32 {
    FADE_MS_NOW.load(std::sync::atomic::Ordering::Relaxed)
}

/// Classic smoothstep on 0..1: t * t * (3 - 2 t).
pub fn smoothstep(t: f32) -> f32 {
    let t = if t.is_finite() { t.clamp(0.0, 1.0) } else { 1.0 };
    t * t * (3.0 - 2.0 * t)
}

fn lerp(a: f32, b: f32, s: f32) -> f32 {
    a + (b - a) * s
}

/// Strength of an effect: each side counts only when its flag is on (otherwise the neutral value).
fn amt(on_a: bool, a: f32, on_b: bool, b: f32, neutral: f32, s: f32) -> f32 {
    lerp(if on_a { a } else { neutral }, if on_b { b } else { neutral }, s)
}

/// Secondary value of an effect (threshold, size, blur): blended when both sides have the effect on, otherwise the value of
/// the side that has it (it only shapes an effect whose strength is going to or coming from 0).
fn sec(on_a: bool, a: f32, on_b: bool, b: f32, s: f32) -> f32 {
    match (on_a, on_b) {
        (true, true) => lerp(a, b, s),
        (true, false) => a,
        _ => b,
    }
}

/// A parameter block that can be dissolved: from -> to at smoothstep weight s (0..1, s < 1 = fade still running).
pub trait Blend: Copy {
    fn blend(from: &Self, to: &Self, s: f32) -> Self;
}

impl Blend for FxParams {
    fn blend(a: &Self, b: &Self, s: f32) -> Self {
        let mut o = *b;
        let (ma, mb) = (a.master != 0, b.master != 0);
        let f = |x: i32, y: i32| (ma && x != 0, mb && y != 0);
        o.master = (ma || mb) as i32;
        let (x, y) = f(a.bloom, b.bloom);
        o.bloom = (x || y) as i32;
        o.bloom_strength = amt(x, a.bloom_strength, y, b.bloom_strength, 0.0, s);
        o.bloom_threshold = sec(x, a.bloom_threshold, y, b.bloom_threshold, s);
        let (x, y) = f(a.grade, b.grade);
        o.grade = (x || y) as i32;
        o.exposure = amt(x, a.exposure, y, b.exposure, 0.0, s);
        o.contrast = amt(x, a.contrast, y, b.contrast, 0.0, s);
        o.saturation = amt(x, a.saturation, y, b.saturation, 1.0, s);
        o.warmth = amt(x, a.warmth, y, b.warmth, 0.0, s);
        let (x, y) = f(a.sharpen, b.sharpen);
        o.sharpen = (x || y) as i32;
        o.sharpen_amount = amt(x, a.sharpen_amount, y, b.sharpen_amount, 0.0, s);
        let (x, y) = f(a.grain, b.grain);
        o.grain = (x || y) as i32;
        o.grain_amount = amt(x, a.grain_amount, y, b.grain_amount, 0.0, s);
        o.grain_size = sec(x, a.grain_size, y, b.grain_size, s);
        o.grain_mid = sec(x, a.grain_mid, y, b.grain_mid, s);
        let (x, y) = f(a.vignette, b.vignette);
        o.vignette = (x || y) as i32;
        o.vignette_amount = amt(x, a.vignette_amount, y, b.vignette_amount, 0.0, s);
        let (x, y) = f(a.crt, b.crt);
        o.crt = (x || y) as i32;
        o.crt_amount = amt(x, a.crt_amount, y, b.crt_amount, 0.0, s);
        o.crt_mask = amt(x, a.crt_mask, y, b.crt_mask, 0.0, s);
        o.crt_curve = sec(x, a.crt_curve, y, b.crt_curve, s);
        let (x, y) = f(a.ca, b.ca);
        o.ca = (x || y) as i32;
        o.ca_amount = amt(x, a.ca_amount, y, b.ca_amount, 0.0, s);
        let (x, y) = f(a.flare, b.flare);
        o.flare = (x || y) as i32;
        o.flare_amount = amt(x, a.flare_amount, y, b.flare_amount, 0.0, s);
        // zone grading: the resolved coefficients (after resolve_lut) are blended; LUT off = identity curve
        let (x, y) = f(a.lut, b.lut);
        o.lut = (x || y) as i32;
        o.lut_strength = amt(x, a.lut_strength, y, b.lut_strength, 0.0, s);
        for ch in 0..3 {
            o.lut_lift[ch] = amt(x, a.lut_lift[ch], y, b.lut_lift[ch], 0.0, s);
            o.lut_gamma[ch] = amt(x, a.lut_gamma[ch], y, b.lut_gamma[ch], 1.0, s);
            o.lut_gain[ch] = amt(x, a.lut_gain[ch], y, b.lut_gain[ch], 1.0, s);
        }
        o.lut_sat = amt(x, a.lut_sat, y, b.lut_sat, 1.0, s);
        o.demake = lerp(a.demake, b.demake, s);
        o.noir = lerp(a.noir, b.noir, s);
        o
    }
}

impl Blend for WideParams {
    fn blend(a: &Self, b: &Self, s: f32) -> Self {
        let mut o = *b; // q2, dither, balance, crt_menu, crt_intro, click_edges: display settings, from the target
        let (x, y) = (a.crt != 0, b.crt != 0);
        o.crt = (x || y) as i32;
        o.crt_k = amt(x, a.crt_k, y, b.crt_k, 0.0, s);
        o.crt_vignette = amt(x, a.crt_vignette, y, b.crt_vignette, 0.0, s);
        o.crt_scan = amt(x, a.crt_scan, y, b.crt_scan, 0.0, s);
        o.crt_mask = amt(x, a.crt_mask, y, b.crt_mask, 0.0, s);
        o.crt_round = amt(x, a.crt_round, y, b.crt_round, 0.0, s);
        let (x, y) = (a.glass != 0, b.glass != 0);
        o.glass = (x || y) as i32;
        o.glass_reflect = amt(x, a.glass_reflect, y, b.glass_reflect, 0.0, s);
        o.glass_shadow = amt(x, a.glass_shadow, y, b.glass_shadow, 0.0, s);
        o.glass_glare = amt(x, a.glass_glare, y, b.glass_glare, 0.0, s);
        o.glass_ca = amt(x, a.glass_ca, y, b.glass_ca, 0.0, s);
        o
    }
}

impl Blend for SceneParams {
    fn blend(a: &Self, b: &Self, s: f32) -> Self {
        let mut o = *b; // occl, occl_eps, aa, aa_strength: kept out of presets, from the target
        let (ma, mb) = (a.master != 0, b.master != 0);
        o.master = (ma || mb) as i32;
        macro_rules! pair {
            ($flag:ident, $str:ident) => {{
                let (x, y) = (ma && a.$flag != 0, mb && b.$flag != 0);
                o.$flag = (x || y) as i32;
                o.$str = amt(x, a.$str, y, b.$str, 0.0, s);
                (x, y)
            }};
        }
        let (x, y) = pair!(reflect, strength);
        o.blur = sec(x, a.blur, y, b.blur, s);
        pair!(glow, glow_strength);
        pair!(probe, probe_strength);
        pair!(flicker, flicker_strength);
        pair!(particles, particles_strength);
        pair!(rays, rays_strength);
        pair!(rim, rim_strength);
        pair!(contact, contact_strength);
        pair!(bloom, bloom_strength);
        pair!(ssr, ssr_strength);
        pair!(fog, fog_strength);
        pair!(caustics, caustics_strength);
        pair!(halation, halation_strength);
        pair!(vignette, vignette_strength);
        pair!(windows, windows_strength);
        pair!(flare, flare_strength);
        pair!(air, air_strength);
        pair!(aa, aa_strength);
        o
    }
}

/// One running dissolve: from = what was on screen when the switch happened, start = GetTickCount() at that moment,
/// last = the last value the renderer actually used (noted every frame).
#[derive(Clone, Copy, Debug)]
pub struct Fade<T> {
    from: Option<T>,
    start: u32,
    last: Option<T>,
}

impl<T: Blend> Fade<T> {
    pub const fn new() -> Self {
        Fade { from: None, start: 0, last: None }
    }

    /// Starts (or restarts) the dissolve from what is on screen now. false = nothing drawn yet (switch is instant),
    /// or Transition Speed is Instant (0 ms).
    pub fn begin(&mut self, now: u32) -> bool {
        if fade_ms() == 0 {
            self.from = None;
            return false;
        }
        match self.last {
            Some(l) => {
                self.from = Some(l);
                self.start = now;
                true
            }
            None => false,
        }
    }

    /// Starts the dissolve from an explicit value (tests, first frame).
    pub fn begin_from(&mut self, from: T, now: u32) {
        self.from = Some(from);
        self.start = now;
    }

    /// Linear progress 0..1 of the running dissolve, None = no dissolve (or finished).
    pub fn progress(&self, now: u32) -> Option<f32> {
        self.from?;
        let e = now.wrapping_sub(self.start);
        let d = fade_ms();
        if d == 0 || e >= d {
            None
        } else {
            Some(e as f32 / d as f32)
        }
    }

    /// The start value while the dissolve runs.
    pub fn running_from(&self, now: u32) -> Option<T> {
        self.progress(now).and(self.from)
    }

    /// What the renderer should use this frame for the real target values (the target itself when no dissolve runs).
    pub fn shown(&self, target: T, now: u32) -> T {
        match (self.progress(now), self.from.as_ref()) {
            (Some(t), Some(f)) => T::blend(f, &target, smoothstep(t)),
            _ => target,
        }
    }

    /// Notes the value the renderer used this frame; a finished dissolve is forgotten (no wrap-around of the tick counter).
    pub fn note(&mut self, shown: T, now: u32) {
        self.last = Some(shown);
        if self.progress(now).is_none() {
            self.from = None;
        }
    }

    pub fn running(&self, now: u32) -> bool {
        self.progress(now).is_some()
    }
}


/// Snapshot of every individual effect toggle tracked for automatic smooth transitions.
/// Continuous sliders are intentionally excluded so dragging sliders stays instant and live.
/// Note: Extended 16:9 (wide_q2) uses the dedicated screenshot dissolve (wide_q2_request) rather than look_fade_begin.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct ToggleSnapshot {
    pub fx_master: bool,
    pub bloom: bool,
    pub grade: bool,
    pub sharpen: bool,
    pub game_cas: bool,
    pub vignette: bool,
    pub grain: bool,
    pub ca: bool,
    pub lut: bool,
    pub flare: bool,
    pub crt: bool,
    pub glass: bool,
    pub scene_master: bool,
    pub scene_reflect: bool,
    pub scene_glow: bool,
    pub scene_rays: bool,
    pub scene_probe: bool,
    pub scene_flicker: bool,
    pub scene_occl: bool,
    pub scene_particles: bool,
    pub scene_rim: bool,
    pub scene_contact: bool,
    pub scene_bloom: bool,
    pub scene_ssr: bool,
    pub scene_fog: bool,
    pub scene_caustics: bool,
    pub scene_halation: bool,
    pub scene_vignette: bool,
    pub scene_windows: bool,
    pub scene_flare: bool,
    pub scene_air: bool,
    pub scene_aa: bool,
}

impl ToggleSnapshot {
    pub fn capture(fx: &FxParams, wp: &WideParams, sp: &SceneParams, game_cas: bool) -> Self {
        Self {
            fx_master: fx.master != 0,
            bloom: fx.bloom != 0,
            grade: fx.grade != 0,
            sharpen: fx.sharpen != 0,
            game_cas,
            vignette: fx.vignette != 0,
            grain: fx.grain != 0,
            ca: fx.ca != 0,
            lut: fx.lut != 0,
            flare: fx.flare != 0,
            crt: fx.crt != 0 || wp.crt != 0,
            glass: wp.glass != 0,
            scene_master: sp.master != 0,
            scene_reflect: sp.reflect != 0,
            scene_glow: sp.glow != 0,
            scene_rays: sp.rays != 0,
            scene_probe: sp.probe != 0,
            scene_flicker: sp.flicker != 0,
            scene_occl: sp.occl != 0,
            scene_particles: sp.particles != 0,
            scene_rim: sp.rim != 0,
            scene_contact: sp.contact != 0,
            scene_bloom: sp.bloom != 0,
            scene_ssr: sp.ssr != 0,
            scene_fog: sp.fog != 0,
            scene_caustics: sp.caustics != 0,
            scene_halation: sp.halation != 0,
            scene_vignette: sp.vignette != 0,
            scene_windows: sp.windows != 0,
            scene_flare: sp.flare != 0,
            scene_air: sp.air != 0,
            scene_aa: sp.aa != 0,
        }
    }

    /// Returns a concise English label for the first toggle that changed, or None if only sliders changed.
    pub fn diff_label(&self, next: &Self) -> Option<&'static str> {
        if self.fx_master != next.fx_master { return Some("Effects Master"); }
        if self.crt != next.crt { return Some("CRT"); }
        if self.glass != next.glass { return Some("CRT Glass"); }
        if self.bloom != next.bloom { return Some("Bloom"); }
        if self.grade != next.grade { return Some("Color Grading"); }
        if self.sharpen != next.sharpen { return Some("Sharpen"); }
        if self.game_cas != next.game_cas { return Some("Game CAS"); }
        if self.vignette != next.vignette { return Some("Vignette"); }
        if self.grain != next.grain { return Some("Film Grain"); }
        if self.ca != next.ca { return Some("Chromatic Aberration"); }
        if self.lut != next.lut { return Some("Zone Grading"); }
        if self.flare != next.flare { return Some("Lens Flare"); }
        if self.scene_master != next.scene_master { return Some("Scene Effects"); }
        if self.scene_reflect != next.scene_reflect { return Some("Reflections"); }
        if self.scene_glow != next.scene_glow { return Some("Lamp Glow"); }
        if self.scene_rays != next.scene_rays { return Some("Volumetric Light"); }
        if self.scene_probe != next.scene_probe { return Some("Character Probe"); }
        if self.scene_flicker != next.scene_flicker { return Some("Lamp Flicker"); }
        if self.scene_occl != next.scene_occl { return Some("Scene Occlusion"); }
        if self.scene_particles != next.scene_particles { return Some("Particles"); }
        if self.scene_rim != next.scene_rim { return Some("Rim Light"); }
        if self.scene_contact != next.scene_contact { return Some("Contact Shadows"); }
        if self.scene_bloom != next.scene_bloom { return Some("Scene Bloom"); }
        if self.scene_ssr != next.scene_ssr { return Some("SSR Reflections"); }
        if self.scene_fog != next.scene_fog { return Some("Depth Haze"); }
        if self.scene_caustics != next.scene_caustics { return Some("Caustics"); }
        if self.scene_halation != next.scene_halation { return Some("35mm Halation"); }
        if self.scene_vignette != next.scene_vignette { return Some("Scene Vignette"); }
        if self.scene_windows != next.scene_windows { return Some("Lit Windows"); }
        if self.scene_flare != next.scene_flare { return Some("Scene Lens Flare"); }
        if self.scene_air != next.scene_air { return Some("Living Air"); }
        if self.scene_aa != next.scene_aa { return Some("3D Anti-Aliasing"); }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look_a() -> FxParams {
        let mut p = FxParams::default();
        p.master = 1;
        p.bloom = 1;
        p.bloom_strength = 0.30;
        p.grade = 1;
        p.saturation = 1.40;
        p.exposure = 0.20;
        p.crt = 1;
        p.crt_amount = 0.40;
        p.lut = 1;
        p.lut_lift = [0.08, 0.04, 0.0];
        p.lut_gamma = [0.92, 1.0, 1.08];
        p.lut_gain = [1.03, 1.0, 0.82];
        p.lut_sat = 1.2;
        p
    }

    fn original_look() -> FxParams {
        let mut p = look_a();
        p.master = 0;
        p
    }

    #[test]
    fn smoothstep_300ms() {
        assert_eq!(FADE_MS, 300);
        assert_eq!(smoothstep(0.0), 0.0);
        assert_eq!(smoothstep(1.0), 1.0);
        assert!((smoothstep(0.5) - 0.5).abs() < 1e-6);
        assert!((smoothstep(0.25) - 0.15625).abs() < 1e-6);
        assert_eq!(smoothstep(-3.0), 0.0);
        assert_eq!(smoothstep(f32::NAN), 1.0);
        let mut f: Fade<FxParams> = Fade::new();
        assert!(!f.begin(1000), "nothing drawn yet: instant switch");
        let mut from = look_a();
        from.bloom_strength = 0.10;
        let to = look_a();
        f.begin_from(from, 1000);
        assert!((f.shown(to, 1000).bloom_strength - 0.10).abs() < 1e-6, "t = 0: starts from what was on screen");
        assert!((f.shown(to, 1075).bloom_strength - (0.10 + 0.20 * 0.15625)).abs() < 1e-5, "75 ms: smoothstep 0.156");
        assert!((f.shown(to, 1150).bloom_strength - 0.20).abs() < 1e-5, "150 ms: half way");
        assert_eq!(f.shown(to, 1300), to, "300 ms: exactly the target");
        f.note(to, 1300);
        assert!(!f.running(1300) && f.running_from(1300).is_none());
        assert_eq!(f.shown(to, 1000u32.wrapping_add(4_294_967_000)), to, "finished fades never come back (tick wrap)");
        println!("r6b2b: 300 ms smoothstep dissolve: 0 ms = from, 75 ms = 15.6%, 150 ms = 50%, 300 ms = target");
    }

    #[test]
    fn fade_to_original_keeps_pass_until_end() {
        let mut f: Fade<FxParams> = Fade::new();
        f.note(look_a(), 0);
        assert!(f.begin(500));
        let to = original_look();
        assert!(!to.active());
        let mid = f.shown(to, 650);
        assert!(mid.active() && mid.master == 1 && mid.bloom == 1 && mid.crt == 1 && mid.lut == 1, "pass still running mid-fade");
        assert!((mid.bloom_strength - 0.15).abs() < 1e-5 && (mid.saturation - 1.20).abs() < 1e-5 && (mid.crt_amount - 0.20).abs() < 1e-5);
        assert!((mid.lut_lift[0] - 0.04).abs() < 1e-5 && (mid.lut_gamma[2] - 1.04).abs() < 1e-5 && (mid.lut_gain[2] - 0.91).abs() < 1e-5 && (mid.lut_sat - 1.1).abs() < 1e-5, "resolved LUT coefficients blended towards identity");
        let near = f.shown(to, 799);
        assert!(near.bloom_strength < 0.001 && near.active(), "strengths almost 0 just before the end");
        let end = f.shown(to, 800);
        assert_eq!(end, to);
        assert!(!end.active(), "pass off at t = 1");
        f.note(end, 800);
        assert!(f.begin(900));
        let s0 = f.shown(look_a(), 900);
        assert!(s0.active() && s0.bloom == 1 && s0.bloom_strength == 0.0 && s0.saturation == 1.0 && s0.exposure == 0.0 && s0.lut_gamma == [1.0; 3], "turning on starts from the identity");
        println!("r6b2b: fade to Original keeps the pass with strengths -> 0 and turns it off at t = 1; turning on starts from 0");
    }

    #[test]
    fn retrigger_mid_fade_is_continuous() {
        let mut f: Fade<FxParams> = Fade::new();
        let a = look_a();
        let mut b = look_a();
        b.bloom_strength = 0.90;
        b.saturation = 0.60;
        let mut c = look_a();
        c.bloom_strength = 0.0;
        c.saturation = 1.0;
        f.note(a, 0);
        f.begin(0);
        let at150 = f.shown(b, 150);
        f.note(at150, 150);
        assert!(f.begin(150), "second switch while the first one runs");
        let again = f.shown(c, 150);
        assert!((again.bloom_strength - at150.bloom_strength).abs() < 1e-6 && (again.saturation - at150.saturation).abs() < 1e-6, "no jump: restarts from the current blend");
        let mid = f.shown(c, 300);
        assert!((mid.bloom_strength - at150.bloom_strength * 0.5).abs() < 1e-5, "then 300 ms towards the new target");
        assert_eq!(f.shown(c, 450), c);
        println!("r6b2b: re-trigger mid-fade restarts smoothly from the displayed values");
    }

    #[test]
    fn wide_and_scene_blend() {
        let mut wa = WideParams::default();
        wa.crt = 1;
        wa.crt_k = 0.20;
        wa.glass = 1;
        wa.glass_shadow = 0.40;
        let mut wb = wa;
        wb.crt = 0;
        wb.glass = 0;
        wb.q2 = 0;
        wb.balance = 0.9;
        let mut f: Fade<WideParams> = Fade::new();
        f.begin_from(wa, 0);
        let m = f.shown(wb, 150);
        assert!(m.crt == 1 && m.glass == 1 && (m.crt_k - 0.10).abs() < 1e-5 && (m.glass_shadow - 0.20).abs() < 1e-5, "CRT and glass fade out");
        assert!(m.q2 == 0 && m.balance == 0.9, "Extended 16:9 geometry follows the target at once");
        assert_eq!(f.shown(wb, 300), wb);
        let mut sa = SceneParams::default();
        sa.master = 1;
        sa.glow = 1;
        sa.glow_strength = 1.2;
        sa.particles = 1;
        sa.particles_strength = 1.0;
        let mut sb = SceneParams::default();
        sb.master = 1;
        sb.fog = 1;
        sb.fog_strength = 0.8;
        sb.occl = 0;
        sb.aa = 1;
        let mut g: Fade<SceneParams> = Fade::new();
        g.begin_from(sa, 10);
        let m = g.shown(sb, 160);
        assert!(m.glow == 1 && (m.glow_strength - 0.6).abs() < 1e-5 && m.fog == 1 && (m.fog_strength - 0.4).abs() < 1e-5 && (m.particles_strength - 0.5).abs() < 1e-5);
        assert!(m.occl == 0 && m.aa == 1, "occlusion and 3D AA are not look settings");
        assert!(m.any_active());
        assert_eq!(g.shown(sb, 310), sb);
        println!("r6b2b: CRT/glass and Scene strengths dissolve, display settings follow the target");
    }
}

#[cfg(test)]
mod look_fade_tests {
    use super::*;
    use crate::wide::WideParams;

    fn wide_crt(on: bool) -> WideParams {
        let mut p = WideParams::default();
        p.crt = on as i32;
        p.glass = on as i32;
        p.crt_k = 0.10;
        p.crt_scan = 0.12;
        p.glass_shadow = 0.20;
        p
    }

    fn fx_crt(on: bool) -> FxParams {
        let mut p = FxParams::default();
        p.master = 1;
        p.bloom = 1;
        p.bloom_strength = 0.30;
        p.crt = on as i32;
        p.crt_amount = 0.40;
        p.crt_mask = 0.20;
        p
    }

    #[test]
    fn crt_toggle_dissolve_off_and_on() {
        set_fade_ms(300);
        // CRT ON -> OFF (F5 or the F10 CRT toggle): the CRT/glass pass stays on while it fades to 0, off at the end
        let mut w: Fade<WideParams> = Fade::new();
        w.note(wide_crt(true), 0);
        assert!(w.begin(1000));
        let off = wide_crt(false);
        let mid = w.shown(off, 1150);
        assert!(mid.crt == 1 && mid.glass == 1 && mid.pass_active(), "pass alive mid-fade when turning CRT off");
        assert!((mid.crt_k - 0.05).abs() < 1e-5 && (mid.glass_shadow - 0.10).abs() < 1e-5, "half way at 150 ms");
        let near = w.shown(off, 1299);
        assert!(near.pass_active() && near.crt_k < 0.001, "almost 0 just before the end");
        let end = w.shown(off, 1300);
        assert_eq!(end, off);
        assert!(!end.pass_active(), "pass off at t = 1");
        w.note(end, 1300);
        // CRT OFF -> ON: fades in from zero to the active CRT/glass values
        assert!(w.begin(2000));
        let on = wide_crt(true);
        let s0 = w.shown(on, 2000);
        assert!(s0.crt == 1 && s0.glass == 1 && s0.crt_k == 0.0 && s0.glass_shadow == 0.0, "turning on starts from 0");
        let sm = w.shown(on, 2150);
        assert!((sm.crt_k - 0.05).abs() < 1e-5 && (sm.crt_scan - 0.06).abs() < 1e-5);
        assert_eq!(w.shown(on, 2300), on);
        // effects pass: the CRT strengths follow the same rule, other effects untouched
        let mut f: Fade<FxParams> = Fade::new();
        f.note(fx_crt(true), 0);
        assert!(f.begin(100));
        let m = f.shown(fx_crt(false), 250);
        assert!(m.crt == 1 && (m.crt_amount - 0.20).abs() < 1e-5 && (m.crt_mask - 0.10).abs() < 1e-5);
        assert!(m.bloom == 1 && (m.bloom_strength - 0.30).abs() < 1e-6, "bloom unchanged by the CRT toggle");
        assert_eq!(f.shown(fx_crt(false), 400).crt, 0);
        f.note(fx_crt(false), 400);
        assert!(f.begin(500));
        let u0 = f.shown(fx_crt(true), 500);
        assert!(u0.crt == 1 && u0.crt_amount == 0.0);
        assert_eq!(f.shown(fx_crt(true), 800), fx_crt(true));
        println!("r6b2c: CRT On/Off dissolve: off keeps the pass until 300 ms, on starts from 0");
    }

    #[test]
    fn transition_speed_0_300_500_1000() {
        let from = fx_crt(true);
        let mut to = fx_crt(true);
        to.bloom_strength = 0.10;
        for (d, half) in [(300u32, 150u32), (500, 250), (1000, 500)] {
            set_fade_ms(d);
            assert_eq!(fade_ms(), d);
            let mut f: Fade<FxParams> = Fade::new();
            f.note(from, 0);
            assert!(f.begin(10_000));
            assert!((f.shown(to, 10_000).bloom_strength - 0.30).abs() < 1e-6);
            assert!((f.shown(to, 10_000 + half).bloom_strength - 0.20).abs() < 1e-5, "{} ms: half way at {} ms", d, half);
            assert!(f.running(10_000 + d - 1));
            assert_eq!(f.shown(to, 10_000 + d), to, "{} ms: target at the end", d);
        }
        // Instant (0 ms): no dissolve at all
        set_fade_ms(0);
        let mut f: Fade<FxParams> = Fade::new();
        f.note(from, 0);
        assert!(!f.begin(20_000), "0 ms: instant");
        assert!(!f.running(20_000) && f.running_from(20_000).is_none());
        assert_eq!(f.shown(to, 20_000), to);
        let mut w: Fade<WideParams> = Fade::new();
        w.note(wide_crt(true), 0);
        assert!(!w.begin(20_000));
        assert!(!w.shown(wide_crt(false), 20_000).pass_active(), "0 ms: CRT off at once");
        // clamp
        set_fade_ms(5000);
        assert_eq!(fade_ms(), 1000);
        set_fade_ms(300);
        println!("r6b2c: Transition Speed 0 / 300 / 500 / 1000 ms");
    }

    #[test]
    fn toggle_snapshot_triggers_on_every_toggle_not_sliders() {
        let fx0 = FxParams::default();
        let wp0 = WideParams::default();
        let sp0 = SceneParams::default();
        let s0 = ToggleSnapshot::capture(&fx0, &wp0, &sp0, true);
        // Slider changes must NOT trigger a fade
        let mut fx_sl = fx0;
        fx_sl.bloom_strength = 0.77;
        fx_sl.exposure = 0.42;
        let mut wp_sl = wp0;
        wp_sl.crt_k = 0.22;
        let mut sp_sl = sp0;
        sp_sl.strength = 1.5;
        assert_eq!(s0.diff_label(&ToggleSnapshot::capture(&fx_sl, &wp_sl, &sp_sl, true)), None);
        // Individual FX, CRT/Glass, Scene, Game CAS and 16:9 toggles MUST trigger a fade
        let mut fx1 = fx0; fx1.bloom = 1 - fx1.bloom;
        assert_eq!(s0.diff_label(&ToggleSnapshot::capture(&fx1, &wp0, &sp0, true)), Some("Bloom"));
        let mut fx2 = fx0; fx2.grade = 1 - fx2.grade;
        assert_eq!(s0.diff_label(&ToggleSnapshot::capture(&fx2, &wp0, &sp0, true)), Some("Color Grading"));
        let mut fx3 = fx0; fx3.sharpen = 1 - fx3.sharpen;
        assert_eq!(s0.diff_label(&ToggleSnapshot::capture(&fx3, &wp0, &sp0, true)), Some("Sharpen"));
        assert_eq!(s0.diff_label(&ToggleSnapshot::capture(&fx0, &wp0, &sp0, false)), Some("Game CAS"));
        let mut fx4 = fx0; fx4.vignette = 1 - fx4.vignette;
        assert_eq!(s0.diff_label(&ToggleSnapshot::capture(&fx4, &wp0, &sp0, true)), Some("Vignette"));
        let mut fx5 = fx0; fx5.grain = 1 - fx5.grain;
        assert_eq!(s0.diff_label(&ToggleSnapshot::capture(&fx5, &wp0, &sp0, true)), Some("Film Grain"));
        let mut fx6 = fx0; fx6.ca = 1 - fx6.ca;
        assert_eq!(s0.diff_label(&ToggleSnapshot::capture(&fx6, &wp0, &sp0, true)), Some("Chromatic Aberration"));
        let mut fx7 = fx0; fx7.lut = 1 - fx7.lut;
        assert_eq!(s0.diff_label(&ToggleSnapshot::capture(&fx7, &wp0, &sp0, true)), Some("Zone Grading"));
        let mut fx8 = fx0; fx8.flare = 1 - fx8.flare;
        assert_eq!(s0.diff_label(&ToggleSnapshot::capture(&fx8, &wp0, &sp0, true)), Some("Lens Flare"));
        let mut wp1 = wp0; wp1.glass = 1 - wp1.glass;
        assert_eq!(s0.diff_label(&ToggleSnapshot::capture(&fx0, &wp1, &sp0, true)), Some("CRT Glass"));
        // Extended 16:9 (q2) uses screenshot dissolve instead of ToggleSnapshot look_fade_begin
        let mut wp2 = wp0; wp2.q2 = 1 - wp2.q2;
        assert_eq!(s0.diff_label(&ToggleSnapshot::capture(&fx0, &wp2, &sp0, true)), None);
        let mut sp1 = sp0; sp1.master = 1 - sp1.master;
        assert_eq!(s0.diff_label(&ToggleSnapshot::capture(&fx0, &wp0, &sp1, true)), Some("Scene Effects"));
        let mut sp2 = sp0; sp2.reflect = 1 - sp2.reflect;
        assert_eq!(s0.diff_label(&ToggleSnapshot::capture(&fx0, &wp0, &sp2, true)), Some("Reflections"));
        let mut sp3 = sp0; sp3.glow = 1 - sp3.glow;
        assert_eq!(s0.diff_label(&ToggleSnapshot::capture(&fx0, &wp0, &sp3, true)), Some("Lamp Glow"));
        let mut sp4 = sp0; sp4.particles = 1 - sp4.particles;
        assert_eq!(s0.diff_label(&ToggleSnapshot::capture(&fx0, &wp0, &sp4, true)), Some("Particles"));
        // all remaining Scene & Next-Gen individual toggles trigger smooth fade
        let mut sp5 = sp0; sp5.rays = 1 - sp5.rays;
        assert_eq!(s0.diff_label(&ToggleSnapshot::capture(&fx0, &wp0, &sp5, true)), Some("Volumetric Light"));
        let mut sp6 = sp0; sp6.rim = 1 - sp6.rim;
        assert_eq!(s0.diff_label(&ToggleSnapshot::capture(&fx0, &wp0, &sp6, true)), Some("Rim Light"));
        let mut sp7 = sp0; sp7.contact = 1 - sp7.contact;
        assert_eq!(s0.diff_label(&ToggleSnapshot::capture(&fx0, &wp0, &sp7, true)), Some("Contact Shadows"));
        let mut sp8 = sp0; sp8.bloom = 1 - sp8.bloom;
        assert_eq!(s0.diff_label(&ToggleSnapshot::capture(&fx0, &wp0, &sp8, true)), Some("Scene Bloom"));
        let mut sp9 = sp0; sp9.ssr = 1 - sp9.ssr;
        assert_eq!(s0.diff_label(&ToggleSnapshot::capture(&fx0, &wp0, &sp9, true)), Some("SSR Reflections"));
        let mut sp10 = sp0; sp10.fog = 1 - sp10.fog;
        assert_eq!(s0.diff_label(&ToggleSnapshot::capture(&fx0, &wp0, &sp10, true)), Some("Depth Haze"));
        let mut sp11 = sp0; sp11.caustics = 1 - sp11.caustics;
        assert_eq!(s0.diff_label(&ToggleSnapshot::capture(&fx0, &wp0, &sp11, true)), Some("Caustics"));
        let mut sp12 = sp0; sp12.halation = 1 - sp12.halation;
        assert_eq!(s0.diff_label(&ToggleSnapshot::capture(&fx0, &wp0, &sp12, true)), Some("35mm Halation"));
        let mut sp13 = sp0; sp13.vignette = 1 - sp13.vignette;
        assert_eq!(s0.diff_label(&ToggleSnapshot::capture(&fx0, &wp0, &sp13, true)), Some("Scene Vignette"));
        let mut sp14 = sp0; sp14.windows = 1 - sp14.windows;
        assert_eq!(s0.diff_label(&ToggleSnapshot::capture(&fx0, &wp0, &sp14, true)), Some("Lit Windows"));
        let mut sp15 = sp0; sp15.flare = 1 - sp15.flare;
        assert_eq!(s0.diff_label(&ToggleSnapshot::capture(&fx0, &wp0, &sp15, true)), Some("Scene Lens Flare"));
        let mut sp16 = sp0; sp16.air = 1 - sp16.air;
        assert_eq!(s0.diff_label(&ToggleSnapshot::capture(&fx0, &wp0, &sp16, true)), Some("Living Air"));
        let mut sp17 = sp0; sp17.aa = 1 - sp17.aa;
        assert_eq!(s0.diff_label(&ToggleSnapshot::capture(&fx0, &wp0, &sp17, true)), Some("3D Anti-Aliasing"));
        // Verify smooth interpolation of Rim Light, Volumetric Light, and 3D AA
        let mut sa = SceneParams::default();
        sa.master = 1; sa.rim = 0; sa.rays = 0; sa.aa = 0;
        let mut sb = sa;
        sb.rim = 1; sb.rim_strength = 1.5; sb.rays = 1; sb.rays_strength = 1.0; sb.aa = 1; sb.aa_strength = 1.0;
        let mid = SceneParams::blend(&sa, &sb, 0.5);
        assert!(mid.rim == 1 && (mid.rim_strength - 0.75).abs() < 1e-5);
        assert!(mid.rays == 1 && (mid.rays_strength - 0.50).abs() < 1e-5);
        assert!(mid.aa == 1 && (mid.aa_strength - 0.50).abs() < 1e-5);
    }
}
