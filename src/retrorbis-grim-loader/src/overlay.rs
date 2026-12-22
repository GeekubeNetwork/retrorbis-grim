// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
//! Overlay: parts without Windows, testable offline: key name and saving of the keys in the toml.

/// Maps a key name from retrorbis_grim.toml to a Win32 virtual-key (VK) code.
/// Supports F1..F12, A..Z, 0..9, Numpad0..9/Add/Sub/Mul/Div, navigation/editing keys,
/// and standard US punctuation keys (case-insensitive). Returns None for "none" or unknown names.
pub fn key_vk(name: &str) -> Option<u32> {
    let n = name.trim().to_ascii_lowercase();
    if n.is_empty() || n == "none" {
        return None;
    }
    if n.len() == 1 {
        let b = n.as_bytes()[0];
        if b.is_ascii_lowercase() {
            return Some((b - b'a' + 0x41) as u32);
        }
        if b.is_ascii_digit() {
            return Some((b - b'0' + 0x30) as u32);
        }
    }
    if let Some(num) = n.strip_prefix('f') {
        if let Ok(k) = num.parse::<u32>() {
            if (1..=12).contains(&k) {
                return Some(0x6F + k);
            }
        }
    }
    if let Some(rest) = n.strip_prefix("numpad") {
        if rest.len() == 1 && rest.as_bytes()[0].is_ascii_digit() {
            return Some(0x60 + (rest.as_bytes()[0] - b'0') as u32);
        }
        match rest {
            "mul" => return Some(0x6A),
            "add" => return Some(0x6B),
            "sub" => return Some(0x6D),
            "div" => return Some(0x6F),
            _ => {}
        }
    }
    match n.as_str() {
        "ins" | "insert" => Some(0x2D),
        "del" | "delete" => Some(0x2E),
        "home" => Some(0x24),
        "end" => Some(0x23),
        "pause" => Some(0x13),
        "scrolllock" => Some(0x91),
        "pgup" | "pageup" => Some(0x21),
        "pgdn" | "pagedown" => Some(0x22),
        "backspace" => Some(0x08),
        "tab" => Some(0x09),
        "space" => Some(0x20),
        "minus" => Some(0xBD),
        "equal" => Some(0xBB),
        "bracketleft" => Some(0xDB),
        "bracketright" => Some(0xDD),
        "backslash" => Some(0xDC),
        "semicolon" => Some(0xBA),
        "quote" => Some(0xDE),
        "comma" => Some(0xBC),
        "period" => Some(0xBE),
        "slash" => Some(0xBF),
        "backquote" => Some(0xC0),
        _ => None,
    }
}

/// Returns true if name is a recognised key name or "none" (disabled).
pub fn is_valid_key(name: &str) -> bool {
    key_vk(name).is_some() || name.trim().eq_ignore_ascii_case("none")
}

/// Resolves a configured key name to a Win32 VK code (0 for "none", default_vk if unrecognised).
pub fn resolve_key_vk(name: &str, default_vk: u32) -> u32 {
    if name.trim().eq_ignore_ascii_case("none") {
        0
    } else {
        key_vk(name).unwrap_or(default_vk)
    }
}

/// Formats a configured key name cleanly for UI display (Welcome box, Open Panel button).
pub fn format_key_label(name: &str) -> String {
    let t = name.trim();
    if t.is_empty() || t.eq_ignore_ascii_case("none") {
        return "Off".to_string();
    }
    let n = t.to_ascii_lowercase();
    if let Some(rest) = n.strip_prefix('f') {
        if let Ok(k) = rest.parse::<u32>() {
            if (1..=12).contains(&k) {
                return format!("F{}", k);
            }
        }
    }
    let b = n.as_bytes();
    if b.len() == 1 && (b[0].is_ascii_alphabetic() || b[0].is_ascii_digit()) {
        return (b[0].to_ascii_uppercase() as char).to_string();
    }
    if let Some(rest) = n.strip_prefix("numpad") {
        if rest.len() == 1 && rest.as_bytes()[0].is_ascii_digit() {
            return format!("Numpad{}", rest);
        }
        return match rest {
            "mul" => "Numpad*".to_string(),
            "add" => "Numpad+".to_string(),
            "sub" => "Numpad-".to_string(),
            "div" => "Numpad/".to_string(),
            _ => t.to_string(),
        };
    }
    match n.as_str() {
        "ins" | "insert" => "Ins".to_string(),
        "del" | "delete" => "Del".to_string(),
        "home" => "Home".to_string(),
        "end" => "End".to_string(),
        "pause" => "Pause".to_string(),
        "scrolllock" => "ScrollLock".to_string(),
        "pgup" | "pageup" => "PgUp".to_string(),
        "pgdn" | "pagedown" => "PgDn".to_string(),
        "backspace" => "Backspace".to_string(),
        "tab" => "Tab".to_string(),
        "space" => "Space".to_string(),
        "minus" => "-".to_string(),
        "equal" => "=".to_string(),
        "bracketleft" => "[".to_string(),
        "bracketright" => "]".to_string(),
        "backslash" => "\\".to_string(),
        "semicolon" => ";".to_string(),
        "quote" => "'".to_string(),
        "comma" => ",".to_string(),
        "period" => ".".to_string(),
        "slash" => "/".to_string(),
        "backquote" => "`".to_string(),
        _ => t.to_string(),
    }
}

/// Rewrites boolean keys in TOML `text`: replaces existing lines in place (preserving trailing comments)
/// or appends missing keys at the end without touching other lines.
pub fn save_keys(text: &str, keys: &[(&str, bool)]) -> String {
    let mut lines: Vec<String> = text.lines().map(|l| l.to_string()).collect();
    for (k, v) in keys {
        let val = if *v { "true" } else { "false" };
        let mut done = false;
        for l in lines.iter_mut() {
            let code = l.split('#').next().unwrap_or("");
            if let Some((name, _)) = code.split_once('=') {
                if name.trim() == *k {
                    let comment = l.find('#').map(|i| format!(" {}", &l[i..])).unwrap_or_default();
                    *l = format!("{} = {}{}", k, val, comment);
                    done = true;
                    break;
                }
            }
        }
        if !done {
            lines.push(format!("{} = {}", k, val));
        }
    }
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

/// Like `save_keys`, but for arbitrary key-value pairs (e.g. float `fx_*` keys), preserving trailing comments
/// and appending missing keys at the end.
pub fn save_kv(text: &str, keys: &[(&str, String)]) -> String {
    let mut lines: Vec<String> = text.lines().map(|l| l.to_string()).collect();
    for (k, val) in keys {
        let mut done = false;
        for l in lines.iter_mut() {
            let code = l.split('#').next().unwrap_or("");
            if let Some((name, _)) = code.split_once('=') {
                if name.trim() == *k {
                    let comment = l.find('#').map(|i| format!(" {}", &l[i..])).unwrap_or_default();
                    *l = format!("{} = {}{}", k, val, comment);
                    done = true;
                    break;
                }
            }
        }
        if !done {
            lines.push(format!("{} = {}", k, val));
        }
    }
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

/// Pure A/B toggle logic: `cur` = showing original; `edge` = hotkey falling edge; `ui` = overlay checkbox.
/// The key flips; the checkbox, if it differs from the state, sets it. Returns the new state.
pub fn ab_next(cur: bool, edge: bool, ui: bool) -> bool {
    if edge {
        return !cur;
    }
    ui
}

/// Welcome box phase from the ms elapsed since the game started drawing normally: 0 = waiting (1 s), 1 = visible.
/// no timer any more; the box stays until Close, Open Panel or F10.
pub fn welcome_phase(ms: u128) -> u8 {
    if ms < WELCOME_DELAY_MS {
        0
    } else {
        1
    }
}
pub const WELCOME_DELAY_MS: u128 = 1000;

/// short F10 messages ("Saved", preset results) stay fully visible for MSG_SHOW_MS, then fade out in
/// MSG_FADE_MS. Returns the alpha 1..0 from the ms since the message appeared (0 = gone).
pub fn msg_alpha(ms: u128) -> f32 {
    if ms < MSG_SHOW_MS {
        1.0
    } else if ms < MSG_SHOW_MS + MSG_FADE_MS {
        1.0 - (ms - MSG_SHOW_MS) as f32 / MSG_FADE_MS as f32
    } else {
        0.0
    }
}
pub const MSG_SHOW_MS: u128 = 1500;
pub const MSG_FADE_MS: u128 = 500;


/// resolution-independent pre-CRT rect [x0, y0, x1, y1] for the top-right RetrOrbis HUD emblem.
/// Anchored to the top-right corner of the full window (16:9 side bar when in 16:9) with CRT-safe
/// corner inset margins so CRT curvature and rounded corners never clip the emblem.
pub fn hud_button_rect(w: f32, h: f32) -> [f32; 4] {
    if !(w > 0.0 && h > 0.0) {
        return [0.0; 4];
    }
    let margin_top = (h * (30.0 / 1080.0)).max(14.0);
    let margin_right = (h * (34.0 / 1080.0)).max(16.0);
    let icon_h = (h * (60.0 / 1080.0)).max(22.0);
    let icon_w = icon_h * (194.0 / 142.0);
    let x1 = (w - margin_right).max(icon_w);
    let x0 = (x1 - icon_w).max(0.0);
    let y0 = margin_top;
    let y1 = (y0 + icon_h).min(h);
    [x0, y0, x1, y1]
}

/// hit-tests a window-space mouse coordinate (mx, my) against the pre-CRT HUD button rect,
/// applying the exact CRT barrel warp (crate::wide::crt_src) when CRT curvature is active.
pub fn hud_hit_test(mx: f32, my: f32, w: f32, h: f32, crt_k: f32) -> bool {
    if !(w > 0.0 && h > 0.0) {
        return false;
    }
    let (px, py) = if crt_k > 0.0 {
        crate::wide::crt_src(mx, my, w, h, crt_k)
    } else {
        (mx, my)
    };
    let r = hud_button_rect(w, h);
    px >= r[0] && px <= r[2] && py >= r[1] && py <= r[3]
}

/// smooth animation state for the pre-CRT RetrOrbis HUD button:
/// - Smooth idle fade after 2.5 s of mouse stillness (down to discreet 0.22 alpha, waking quickly on motion).
/// - Smooth eased hover/active illumination transition (~200 ms smoothstep) instead of a binary jump.
#[derive(Clone, Copy, Debug)]
pub struct HudAnim {
    pub active_t: f32,
    pub hover_t: f32,
}

impl Default for HudAnim {
    fn default() -> Self {
        Self { active_t: 1.0, hover_t: 0.0 }
    }
}

impl HudAnim {
    pub const IDLE_DELAY_MS: u32 = 2500;
    pub const IDLE_ALPHA: f32 = 0.22;
    pub const AWAKE_ALPHA: f32 = 0.90;
    pub const HOVER_DUR_S: f32 = 0.20;
    pub const WAKE_DUR_S: f32 = 0.18;
    pub const SLEEP_DUR_S: f32 = 0.60;

    /// Advances animation by dt_s seconds and returns (alpha, glow) for retrorbis_wide_hud_icon.
    pub fn step(&mut self, dt_s: f32, idle_ms: u32, hovered: bool, panel_visible: bool) -> (f32, f32) {
        let dt = if dt_s.is_finite() { dt_s.clamp(0.0, 0.25) } else { 0.0 };
        let awake = hovered || panel_visible || idle_ms < Self::IDLE_DELAY_MS;
        let act_target = if awake { 1.0 } else { 0.0 };
        let act_rate = if awake { 1.0 / Self::WAKE_DUR_S } else { 1.0 / Self::SLEEP_DUR_S };
        if self.active_t < act_target {
            self.active_t = (self.active_t + dt * act_rate).min(act_target);
        } else if self.active_t > act_target {
            self.active_t = (self.active_t - dt * act_rate).max(act_target);
        }

        let hov_target = if hovered || panel_visible { 1.0 } else { 0.0 };
        let hov_rate = 1.0 / Self::HOVER_DUR_S;
        if self.hover_t < hov_target {
            self.hover_t = (self.hover_t + dt * hov_rate).min(hov_target);
        } else if self.hover_t > hov_target {
            self.hover_t = (self.hover_t - dt * hov_rate).max(hov_target);
        }

        let act_e = crate::fade::smoothstep(self.active_t);
        let hov_e = crate::fade::smoothstep(self.hover_t);
        let base_alpha = Self::IDLE_ALPHA + (Self::AWAKE_ALPHA - Self::IDLE_ALPHA) * act_e;
        let alpha = (base_alpha + (1.0 - Self::AWAKE_ALPHA) * hov_e).clamp(0.0, 1.0);
        let glow_peak = if panel_visible { 0.85 } else { 0.68 };
        let glow = (hov_e * glow_peak).clamp(0.0, 1.0);
        (alpha, glow)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn ab_logic() {
        assert!(super::ab_next(false, true, false));
        assert!(!super::ab_next(true, true, true));
        assert!(super::ab_next(false, false, true));
        assert!(!super::ab_next(true, false, false));
        assert!(super::ab_next(true, false, true));
    }
    use super::*;
    #[test]
    fn keys() {
        assert_eq!(key_vk("F11"), Some(0x7A));
        assert_eq!(key_vk("F10"), Some(0x79));
        assert_eq!(key_vk("f1"), Some(0x70));
        assert_eq!(key_vk("Ins"), Some(0x2D));
        assert_eq!(key_vk("F13"), None);
        assert_eq!(key_vk("x"), Some(0x58));
        assert_eq!(key_vk("xyz"), None);
    }
    #[test]
    fn save() {
        let t = "# c\nhd_images = false # nota\ngl_trace = true\nfoo = 1\n";
        let o = save_keys(t, &[("hd_images", true), ("hd_shader_fix", false)]);
        assert_eq!(o, "# c\nhd_images = true # nota\ngl_trace = true\nfoo = 1\nhd_shader_fix = false\n");
        assert_eq!(save_keys("", &[("a", true)]), "a = true\n");
        // idempotent
        assert_eq!(save_keys(&o, &[("hd_images", true), ("hd_shader_fix", false)]), o);
    }
    #[test]
    fn save_values() {
        let t = "fx = false # interruttore\nhd_images = true\n";
        let o = save_kv(t, &[("fx", "true".to_string()), ("fx_exposure", "0.250".to_string())]);
        assert_eq!(o, "fx = true # interruttore\nhd_images = true\nfx_exposure = 0.250\n");
        assert_eq!(save_kv(&o, &[("fx", "true".to_string()), ("fx_exposure", "0.250".to_string())]), o);
        // the bool keys written with save_kv are the same as save_keys
        assert_eq!(save_kv(t, &[("hd_images", "false".to_string())]), save_keys(t, &[("hd_images", false)]));
    }

    #[test]
    fn welcome_phases() {
        assert_eq!((super::welcome_phase(0), super::welcome_phase(999)), (0, 0));
        assert_eq!((super::welcome_phase(1000), super::welcome_phase(25999)), (1, 1));
        // no auto-close any more
        assert_eq!((super::welcome_phase(26000), super::welcome_phase(3_600_000)), (1, 1));
    }

    #[test]
    fn msg_fade() {
        assert_eq!((msg_alpha(0), msg_alpha(1499)), (1.0, 1.0));
        assert!((msg_alpha(1750) - 0.5).abs() < 1e-6);
        assert_eq!((msg_alpha(2000), msg_alpha(60_000)), (0.0, 0.0));
        println!("Saved message visible 1.5 s, gone after 2 s");
    }

    #[test]
    fn hud_button_rect_window_corner_and_crt_hit_test() {
        // 1920x1080: top-right full-window corner (16:9 side bar > 1680) with CRT-safe corner inset
        let r1080 = super::hud_button_rect(1920.0, 1080.0);
        assert!((r1080[2] - (1920.0 - 34.0)).abs() < 0.5, "r1080={:?}", r1080);
        assert!((r1080[1] - 30.0).abs() < 0.5, "r1080={:?}", r1080);
        assert!(((r1080[3] - r1080[1]) - 60.0).abs() < 0.5, "r1080={:?}", r1080);
        assert!(r1080[0] > 1680.0, "sits in 16:9 right side bar");
        // 3840x2160 (4K): exact 2x of 1080p
        let uhd = super::hud_button_rect(3840.0, 2160.0);
        for i in 0..4 {
            assert!((uhd[i] - r1080[i] * 2.0).abs() < 1.0);
        }
        // Ultrawide 3440x1440: anchored to full window right edge with safe margin
        let ruw = super::hud_button_rect(3440.0, 1440.0);
        assert!(ruw[0] > 3200.0 && ruw[2] < 3440.0 - 30.0);
        // 4:3 1024x768: stays inside [0, 1024]
        let r43 = super::hud_button_rect(1024.0, 768.0);
        assert!(r43[0] >= 0.0 && r43[2] <= 1024.0);
        // Flat and CRT-curved hit-test
        let cx = (r1080[0] + r1080[2]) * 0.5;
        let cy = (r1080[1] + r1080[3]) * 0.5;
        assert!(super::hud_hit_test(cx, cy, 1920.0, 1080.0, 0.0));
        assert!(!super::hud_hit_test(1915.0, 5.0, 1920.0, 1080.0, 0.0));
        // Under CRT barrel warp (crt_k = 0.10), the warped button sits slightly inward from the raw corner
        assert!(super::hud_hit_test(cx - 60.0, cy + 35.0, 1920.0, 1080.0, 0.10));
    }

    #[test]
    fn hud_anim_smooth_idle_fade_and_eased_hover() {
        let mut a = super::HudAnim::default();
        let (al0, gl0) = a.step(0.016, 100, false, false);
        assert!((al0 - super::HudAnim::AWAKE_ALPHA).abs() < 1e-4 && gl0 == 0.0);
        let (al_mid, _) = a.step(0.25, 3000, false, false);
        assert!(al_mid > super::HudAnim::IDLE_ALPHA && al_mid < super::HudAnim::AWAKE_ALPHA, "mid={al_mid}");
        for _ in 0..10 { a.step(0.10, 4000, false, false); }
        let (al_idle, gl_idle) = a.step(0.016, 5000, false, false);
        assert!((al_idle - super::HudAnim::IDLE_ALPHA).abs() < 1e-4 && gl_idle == 0.0);
        let (al_h1, gl_h1) = a.step(0.08, 0, true, false);
        assert!(gl_h1 > 0.05 && gl_h1 < 0.60, "hover should ease smoothly, got gl={gl_h1}");
        assert!(al_h1 > super::HudAnim::IDLE_ALPHA && al_h1 < 1.0, "wake should ease smoothly, got al={al_h1}");
        for _ in 0..5 { a.step(0.10, 0, true, false); }
        let (al_h2, gl_h2) = a.step(0.016, 0, true, false);
        assert!((al_h2 - 1.0).abs() < 1e-4 && (gl_h2 - 0.68).abs() < 1e-4);
    }

    #[test]
    fn key_vk_expanded_mappings() {
        assert_eq!(key_vk("F1"), Some(0x70));
        assert_eq!(key_vk("f12"), Some(0x7B));
        assert_eq!(key_vk("F13"), None);
        assert_eq!(key_vk("A"), Some(0x41));
        assert_eq!(key_vk("a"), Some(0x41));
        assert_eq!(key_vk("Z"), Some(0x5A));
        assert_eq!(key_vk(" m "), Some(0x4D));
        assert_eq!(key_vk("0"), Some(0x30));
        assert_eq!(key_vk("9"), Some(0x39));
        assert_eq!(key_vk("Numpad0"), Some(0x60));
        assert_eq!(key_vk("numpad9"), Some(0x69));
        assert_eq!(key_vk("NumpadMul"), Some(0x6A));
        assert_eq!(key_vk("NumpadAdd"), Some(0x6B));
        assert_eq!(key_vk("NumpadSub"), Some(0x6D));
        assert_eq!(key_vk("NumpadDiv"), Some(0x6F));
        assert_eq!(key_vk("Ins"), Some(0x2D));
        assert_eq!(key_vk("Insert"), Some(0x2D));
        assert_eq!(key_vk("Del"), Some(0x2E));
        assert_eq!(key_vk("Delete"), Some(0x2E));
        assert_eq!(key_vk("Home"), Some(0x24));
        assert_eq!(key_vk("End"), Some(0x23));
        assert_eq!(key_vk("PgUp"), Some(0x21));
        assert_eq!(key_vk("PageUp"), Some(0x21));
        assert_eq!(key_vk("PgDn"), Some(0x22));
        assert_eq!(key_vk("PageDown"), Some(0x22));
        assert_eq!(key_vk("Pause"), Some(0x13));
        assert_eq!(key_vk("ScrollLock"), Some(0x91));
        assert_eq!(key_vk("Backspace"), Some(0x08));
        assert_eq!(key_vk("Tab"), Some(0x09));
        assert_eq!(key_vk("Space"), Some(0x20));
        assert_eq!(key_vk("Minus"), Some(0xBD));
        assert_eq!(key_vk("Equal"), Some(0xBB));
        assert_eq!(key_vk("BracketLeft"), Some(0xDB));
        assert_eq!(key_vk("BracketRight"), Some(0xDD));
        assert_eq!(key_vk("Backslash"), Some(0xDC));
        assert_eq!(key_vk("Semicolon"), Some(0xBA));
        assert_eq!(key_vk("Quote"), Some(0xDE));
        assert_eq!(key_vk("Comma"), Some(0xBC));
        assert_eq!(key_vk("Period"), Some(0xBE));
        assert_eq!(key_vk("Slash"), Some(0xBF));
        assert_eq!(key_vk("Backquote"), Some(0xC0));
        assert_eq!(key_vk("none"), None);
        assert_eq!(key_vk("NONE"), None);
        assert_eq!(key_vk(""), None);
        assert_eq!(key_vk("InvalidKey"), None);
        assert!(is_valid_key("none"));
        assert!(is_valid_key("Del"));
        assert!(is_valid_key("Q"));
        assert!(!is_valid_key("NotAKey"));
        assert_eq!(resolve_key_vk("none", 0x79), 0);
        assert_eq!(resolve_key_vk("Numpad5", 0x79), 0x65);
        assert_eq!(resolve_key_vk("NotAKey", 0x79), 0x79);
    }
}

#[cfg(test)]
mod key_label_tests {
    use super::format_key_label;

    #[test]
    fn format_key_label_cases() {
        assert_eq!(format_key_label("f10"), "F10");
        assert_eq!(format_key_label("p"), "P");
        assert_eq!(format_key_label("5"), "5");
        assert_eq!(format_key_label("del"), "Del");
        assert_eq!(format_key_label("insert"), "Ins");
        assert_eq!(format_key_label("numpad0"), "Numpad0");
        assert_eq!(format_key_label("numpadadd"), "Numpad+");
        assert_eq!(format_key_label("none"), "Off");
        assert_eq!(format_key_label(""), "Off");
    }
}
