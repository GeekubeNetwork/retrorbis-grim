// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
//! key scene_all_key (F6) = all Scenes effects together,
//! Master switch (F12 + top F10 checkbox): disables all mod effects (100% original game) and restores them losslessly.
//! Only the pure logic is here (tested with cargo test); the keys and the live states are in win.rs. Our own code.

use crate::scene::SceneParams;
use crate::wide::WideParams;

/// Master state: enabled by default; turning off snapshots live state, turning on restores it identically.
#[derive(Debug)]
pub struct Master<T> {
    on: bool,
    saved: Option<T>,
}

impl<T> Master<T> {
    pub const fn new() -> Self {
        Master { on: true, saved: None }
    }
    pub fn is_on(&self) -> bool {
        self.on
    }
    /// Disables and snapshots live state; returns false if already off (preserving the original snapshot).
    pub fn turn_off(&mut self, cur: T) -> bool {
        if !self.on {
            return false;
        }
        self.saved = Some(cur);
        self.on = false;
        true
    }
    /// turns back on and returns the saved state (None if it was already on)
    pub fn turn_on(&mut self) -> Option<T> {
        if self.on {
            return None;
        }
        self.on = true;
        self.saved.take()
    }
}

/// at least one Scene effect on (reflections, lamp glow only, probe, flicker, particles)
pub fn scene_any_on(p: &SceneParams) -> bool {
    p.reflect != 0 || p.glow != 0 || p.probe != 0 || p.flicker != 0 || p.particles != 0 || crate::nextgen::ng_any_on(p)
}

/// F6 key: if something is on it turns everything off (remembering what was on), otherwise it turns back on what was on before
/// (or all of them on first use). Returns true if effects are now on. Sliders are never modified.
pub fn scene_all_toggle(p: &mut SceneParams, saved: &mut Option<SceneParams>) -> bool {
    if scene_any_on(p) {
        *saved = Some(*p);
        p.reflect = 0;
        p.glow = 0;
        p.probe = 0;
        p.flicker = 0;
        p.particles = 0;
        crate::nextgen::ng_off(p);
        false
    } else {
        match saved.take() {
            Some(s) if scene_any_on(&s) => {
                p.reflect = s.reflect;
                p.glow = s.glow;
                p.probe = s.probe;
                p.flicker = s.flicker;
                p.particles = s.particles;
                crate::nextgen::ng_copy(p, &s);
            }
            _ => {
                p.reflect = 1;
                p.glow = 1;
                p.probe = 1;
                p.flicker = 1;
                p.particles = 1;
                crate::nextgen::ng_on(p);
            }
        }
        p.master = 1;
        true
    }
}

/// Master off: Scene as before (no pass)
pub fn scene_vanilla(p: &mut SceneParams) {
    p.master = 0;
    p.reflect = 0;
    p.glow = 0;
    p.probe = 0;
    p.flicker = 0;
    p.particles = 0;
        crate::nextgen::ng_off(p);
}

/// Master off: nothing 16:9 fake, nothing CRT, nothing glass
pub fn wide_vanilla(w: &mut WideParams) {
    w.q2 = 0;
    w.crt = 0;
    w.glass = 0;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on_scene() -> SceneParams {
        let mut p = SceneParams::default();
        p.master = 1;
        p.reflect = 1;
        p.glow = 1;
        p.probe = 0;
        p.flicker = 0;
        p.particles = 1;
        p.strength = 0.7;
        p
    }

    #[test]
    fn f6_off_and_on_restores_state() {
        let mut p = on_scene();
        let orig = p;
        let mut sv = None;
        assert!(!scene_all_toggle(&mut p, &mut sv), "F6: off");
        assert!(!scene_any_on(&p) && p.strength == 0.7, "slider intatti");
        assert!(scene_all_toggle(&mut p, &mut sv), "F6 again: on");
        assert_eq!(p, orig, "same switches as before, no loss");
        assert!(sv.is_none());
    }

    #[test]
    fn f6_from_all_off_enables_all() {
        let mut p = SceneParams::default();
        let mut sv = None;
        assert!(scene_all_toggle(&mut p, &mut sv));
        assert!(p.master == 1 && p.reflect == 1 && p.glow == 1 && p.probe == 1 && p.flicker == 1 && p.particles == 1);
    }

    #[test]
    fn master_off_on_lossless() {
        let mut m: Master<(SceneParams, WideParams, bool)> = Master::new();
        assert!(m.is_on());
        let mut s = on_scene();
        let mut w = WideParams::default();
        w.q2 = 1;
        w.crt = 1;
        let before = (s, w, false);
        assert!(m.turn_off(before));
        scene_vanilla(&mut s);
        wide_vanilla(&mut w);
        assert!(!m.is_on() && s.master == 0 && !scene_any_on(&s) && w.q2 == 0 && w.crt == 0 && w.glass == 0);
        assert!(!m.turn_off((s, w, true)), "double turn-off keeps first valid snapshot");
        let back = m.turn_on().expect("saved state");
        assert_eq!(back, before, "Master ON restores previous state");
        assert!(m.is_on() && m.turn_on().is_none());
    }
}
