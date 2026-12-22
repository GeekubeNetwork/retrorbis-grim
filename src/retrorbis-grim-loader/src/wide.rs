// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
//! `true fake` 16:9. Pure math (testable without a GPU) + our own GLSL sources.
//!
//! - Q2: replaces the game's 4:3 present quad inside its own shader with a quarter-wise warp
//!   (1:1 center core, outer quarters stretched smoothly from 1.0 to r_max).
//! - CRT C2 (curvature k, vignette, scanlines, mask) + antialiased bezel + glass in a dedicated
//!   pass over the completed backbuffer (`retrorbis_grim_wide.cpp`), before the overlay.
//! - Mouse: inverse mapping (CRT then Q2) for clicks; text and menus stay unstretched (drawn after present).
//!
//! The math of `Q2` and `crt_src` is the same as the shader below (offline numpy twin).

/// Returns true if the window aspect ratio is within 1% of 16:9.
pub const ASPECT_TOL: f32 = 0.01;
/// MD5 of the original `textured_gamma_quad_p` source (present quad, see `retrorbis_grim-shaders.tsv`).
pub const GAMMA_QUAD_MD5: &str = "042f7d1b1740379b9527912196906a42";
/// The presentation quad can be read at every draw; the decorative band draws are 256x1080.
pub const BAND_TEX: (i32, i32) = (256, 1080);

pub fn aspect_ok(w: i32, h: i32) -> bool {
    if w <= 0 || h <= 0 {
        return false;
    }
    let a = w as f32 / h as f32;
    ((a - 16.0 / 9.0) / (16.0 / 9.0)).abs() <= ASPECT_TOL
}

/// Q2 geometry for a window `w`x`h` (px): wide 4:3 source `ws`=4h/3, source quarter `s`, destination quarter `l`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Q2 {
    pub w: f32,
    pub h: f32,
    pub ws: f32,
    pub s: f32,
    pub l: f32,
    pub r: f32,
}

impl Q2 {
    pub fn new(w: f32, h: f32) -> Q2 {
        let ws = 4.0 * h / 3.0;
        let s = ws / 4.0;
        let l = (w - ws / 2.0) / 2.0;
        let r = 1.0 + 2.0 * (l - s) / s;
        Q2 { w, h, ws, s, l, r }
    }
    /// source x (0..ws) -> destination x (0..w)
    pub fn fwd(&self, s: f32) -> f32 {
        if self.r < 1.0001 {
            return s + (self.w - self.ws) / 2.0;
        }
        if s <= self.s {
            self.r * s - (self.r - 1.0) * s * s / (2.0 * self.s)
        } else if s >= self.ws - self.s {
            self.w - self.fwd(self.ws - s)
        } else {
            s + (self.l - self.s)
        }
    }
    /// destination x (0..w) -> source x (0..ws)
    pub fn inv(&self, d: f32) -> f32 {
        if self.r < 1.0001 {
            return d - (self.w - self.ws) / 2.0;
        }
        let q = |d: f32| (self.r - (self.r * self.r - 2.0 * (self.r - 1.0) * d / self.s).max(0.0).sqrt()) * self.s / (self.r - 1.0);
        if d <= self.l {
            q(d.max(0.0))
        } else if d >= self.w - self.l {
            self.ws - q((self.w - d).max(0.0))
        } else {
            d - (self.l - self.s)
        }
    }
    /// (`obese Manny` fix): balanced inverse. `t` = 0 -> pure Q2 (centre 1:1, edges x r), 1 -> uniform (x w/ws everywhere).
    /// The weighted average of two monotone inverses is a monotone inverse: stretch at the edge 1/((1-t)/r + t*ws/w), at the centre 1/((1-t) + t*ws/w).
    pub fn inv_bal(&self, d: f32, t: f32) -> f32 {
        let t = if t.is_finite() { t.clamp(0.0, 1.0) } else { 0.0 };
        let uni = d.clamp(0.0, self.w) * self.ws / self.w;
        (1.0 - t) * self.inv(d) + t * uni
    }
    /// horizontal stretch (destination / source) at destination pixel `d` with balance `t` (for logs and tests)
    pub fn stretch_at(&self, d: f32, t: f32) -> f32 {
        let e = 0.5f32;
        let a = self.inv_bal((d - e).max(0.0), t);
        let b = self.inv_bal((d + e).min(self.w), t);
        if b > a { ((d + e).min(self.w) - (d - e).max(0.0)) / (b - a) } else { 1.0 }
    }
    /// Offset of the 4:3 in the window when the game the draws with the bands (option 4:3).
    pub fn x0(&self) -> f32 {
        (self.w - self.ws) / 2.0
    }
}

/// As the game draws the presentation quad, from the vertices read (minimum and maximum x in NDC).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuadMode {
    /// 4:3 option: quad at +-(ws/w)
    FourThree,
    /// Native 16:9 option: full-width quad at +-1 (uniform 1.3333x).
    Native,
    Unknown,
}

pub fn quad_mode(xmin: f32, xmax: f32, w: i32, h: i32) -> QuadMode {
    if !(xmin.is_finite() && xmax.is_finite()) || w <= 0 || h <= 0 || (xmin + xmax).abs() > 0.02 {
        return QuadMode::Unknown;
    }
    let a = (xmax - xmin) / 2.0;
    let ws_frac = (4.0 * h as f32 / 3.0) / w as f32;
    if a > 0.97 && a < 1.03 {
        QuadMode::Native
    } else if (a - ws_frac).abs() < 0.02 {
        QuadMode::FourThree
    } else {
        QuadMode::Unknown
    }
}

/// Computes viewport X and width so a quad at +-a NDC fills the full window; Y and height stay unchanged.
pub fn present_viewport(w: i32, a: f32) -> (i32, i32) {
    let vw = w as f32 / a;
    let vx = -(1.0 - a) * w as f32 / (2.0 * a);
    (vx.round() as i32, vw.round() as i32)
}

/// CRT C2: maps output pixel `(x, y)` (centers at +0.5) back to source coordinate. Matches `FS_WIDE`.
pub fn crt_src(x: f32, y: f32, w: f32, h: f32, k: f32) -> (f32, f32) {
    let u = x / w * 2.0 - 1.0;
    let v = y / h * 2.0 - 1.0;
    let su = u * (1.0 + k * v * v) * (1.0 - 2.0 / w);
    let sv = v * (1.0 + k * u * u) * (1.0 - 2.0 / h);
    ((su + 1.0) / 2.0 * w, (sv + 1.0) / 2.0 * h)
}

/// State captured from the latest frame needed to remap mouse clicks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClickMap {
    pub w: i32,
    pub h: i32,
    /// Curvature applied by the CRT pass this frame (0 = none).
    pub crt_k: f32,
    /// Some(mode) = the present Q2 is active AND there is a 3D scene (not menu): needs the inverse Q2 map
    pub q2: Option<QuadMode>,
    /// Q2/uniform balance (wide_balance), same as the shader
    pub bal: f32,
    /// true = `edge of the scene` fallback (the game receives the extreme pixel x0 / x0+ws-1 in the former bands);
    /// false (default, wide_click_edges = true = playable bands) = in the former bands the game receives the stretched scene point that is visible.
    /// (UI sprites in the former sidebar zones block remapping just like all others, e.g. inventory arrows).
    pub clamp_edge: bool,
}

/// Complete outcome of a click: `game` = what the game receives, `target` = frame point BEFORE the inverse Q2 (after the CRT
/// inverse): where the game cursor must be drawn to appear under the real pointer after the CRT pass. `ui` = index of the
/// UI rectangle that blocked the remap (None = none).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClickOut {
    pub game: (i32, i32),
    pub target: (i32, i32),
    pub ui: Option<usize>,
    /// -1 / +1 = the pointer was in the former left / right band and the game receives the extreme pixel of the scene; 0 = no
    pub band: i8,
}

/// Position (window px) that the game must believe it received when the pointer is at (x, y).
/// `ui` = rectangles `[x0, y0, x1, y1]` (pre-CRT px, y downward) of UI sprites drawn after present
/// (inventory arrows, icons): clicks over them bypass Q2 remapping because they are unstretched.
pub fn remap_click(m: &ClickMap, x: i32, y: i32, ui: &[[f32; 4]]) -> (i32, i32) {
    remap_click_full(m, x, y, ui).game
}

pub fn remap_click_full(m: &ClickMap, x: i32, y: i32, ui: &[[f32; 4]]) -> ClickOut {
    if m.w <= 0 || m.h <= 0 {
        return ClickOut { game: (x, y), target: (x, y), ui: None, band: 0 };
    }
    let (w, h) = (m.w as f32, m.h as f32);
    let (mut fx, mut fy) = (x as f32 + 0.5, y as f32 + 0.5);
    if m.crt_k > 0.0 {
        let (a, b) = crt_src(fx, fy, w, h, m.crt_k);
        fx = a.clamp(0.0, w);
        fy = b.clamp(0.0, h);
    }
    let target = ((fx - 0.5).round().clamp(0.0, w - 1.0) as i32, (fy - 0.5).round().clamp(0.0, h - 1.0) as i32);
    let q = Q2::new(w, h);
    // Every UI sprite blocks Q2 remapping, even inside former sidebars (golden inventory arrows, icons),
    // because they are drawn unstretched. The cursor is excluded from UI sprites by texture tracking.
    let hit = ui.iter().position(|r| fx >= r[0] - 4.0 && fx <= r[2] + 4.0 && fy >= r[1] - 4.0 && fy <= r[3] + 4.0);
    let on_ui = hit.is_some();
    let mut band = 0i8;
    if let (Some(mode), false) = (m.q2, on_ui) {
        let mut s = q.inv_bal(fx, m.bal).clamp(0.0, q.ws);
        if mode == QuadMode::FourThree && band_edge(fx, &q).is_some() {
            band = if fx < q.x0() { -1 } else { 1 };
        }
        if m.clamp_edge {
            // fallback: edge of the scene, and in the whole former band the extreme pixel of the scene
            s = s.clamp(1.0, q.ws - 2.0);
            if mode == QuadMode::FourThree {
                if let Some(e) = band_edge(fx, &q) {
                    s = e;
                }
            }
        } else {
            // playable bands. The stretched scene point under the pointer, also in the former bands, always INSIDE
            // Maps into the game's 4:3 range (first/last pixel centers: x0..=x0+ws-1) so sidebars remain
            // playable scene area (clicks, hover, objects, and exits work seamlessly in 16:9).
            s = s.clamp(0.5, q.ws - 0.5);
        }
        fx = match mode {
            QuadMode::FourThree => q.x0() + s,
            QuadMode::Native => w * s / q.ws,
            QuadMode::Unknown => fx,
        };
    }
    let rx = (fx - 0.5).round().clamp(0.0, w - 1.0) as i32;
    let ry = (fy - 0.5).round().clamp(0.0, h - 1.0) as i32;
    ClickOut { game: (rx, ry), target, ui: hit, band }
}

/// All game cursor images (`cursor00..07.png` and dynamic pool) are 96x96.
/// No HUD icon (inventory 100x87, clapperboard 113x105, keys 77x38 / 199x80) has this size.
pub fn is_cursor_texture(tw: i32, th: i32) -> bool {
    (tw, th) == (96, 96)
}

/// the sprite [x0, y0, x1, y1] (window px, window height `h`) has the size of the cursor (96 px at 1080p, +-35%).
/// No check on the pointer: only the measurement (the game draws the cursor on the point that RECEIVES, i.e. the pointer
/// Remapped target coordinate so the drawn cursor tracks the real hardware pointer.
pub fn cursor_quad_size_ok(r: [f32; 4], h: f32) -> bool {
    let want = 96.0 * (h / 1080.0).max(0.25);
    let (sw, sh) = (r[2] - r[0], r[3] - r[1]);
    let ok = |v: f32| v >= want * 0.65 && v <= want * 1.35;
    ok(sw) && ok(sh)
}

/// quad large as the cursor (96 px a 1080p, +-4 px) that contains the pointer (that that receives the game,
/// where the game draws the cursor): never a sprite UI for i click
/// (even if its texture were not recognised), so the cursor never blocks the remap itself.
pub fn cursor_like_rect(r: [f32; 4], real: (f32, f32), h: f32) -> bool {
    let want = 96.0 * (h / 1080.0).max(0.25);
    let (sw, sh) = (r[2] - r[0], r[3] - r[1]);
    (sw - want).abs() <= 4.0 && (sh - want).abs() <= 4.0 && real.0 >= r[0] && real.0 <= r[2] && real.1 >= r[1] && real.1 <= r[3]
}

/// Offset of the cursor sprite so that it appears under the real pointer after the CRT: target (CRT inverse of the pointer
/// true) less the point where the game the draws. : the game draws the cursor on the point that receives (`game`, the
/// pointer remapped by Q2), so the offset is target - game (the earlier rule was target - real, CRT only).
pub fn cursor_shift(target: (i32, i32), game: (i32, i32)) -> (i32, i32) {
    (target.0 - game.0, target.1 - game.1)
}

/// Identifies the crosshair texture: the 9th 96x96 texture created by the game (after `cursor00..07` at startup).
/// `order` = 1-based creation index among 96x96 textures.
pub const CROSSHAIR_ORDER: u32 = 9;
pub fn is_crosshair_order(order: u32) -> bool {
    order == CROSSHAIR_ORDER
}

/// Converts a game-received window X coordinate into 640px scene column (4:3 or native) for diagnostics.
/// Used for logging only.
pub fn scene_col_640(mode: QuadMode, x: i32, w: f32, h: f32) -> f32 {
    let q = Q2::new(w, h);
    match mode {
        QuadMode::FourThree => (x as f32 + 0.5 - q.x0()) * 640.0 / q.ws,
        QuadMode::Native => (x as f32 + 0.5) * 640.0 / w,
        QuadMode::Unknown => -1.0,
    }
}

/// x (px frame first of the Q2) in the ex banfrom left/right -> position s on the PIXEL ESTREMO of the scene: the pixel
/// x0 on the left (s = 0.5: pixel centre) and x0 + ws - 1 on the right (s = ws - 0.5); None inside the 4:3.
/// Clamps to `x0 + 1`..`x0 + ws - 2` so edge exits trigger reliably across all heights.
pub fn band_edge(fx: f32, q: &Q2) -> Option<f32> {
    if fx < q.x0() {
        Some(0.5)
    } else if fx > q.x0() + q.ws {
        Some(q.ws - 0.5)
    } else {
        None
    }
}

/// Click-hold stabilization on UI sprites (clapperboard, inventory icons) so press and release land on the same point.
/// In the log of 6 Dec 12 clicks out of 262 had press and release at different points (the sprite disappeared from the list after the press).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Latch {
    /// pointer true (px window) to the press
    pub real: (i32, i32),
    /// point delivered to the game at the press (window px)
    pub game: (i32, i32),
}

/// Max drift (px) from press position before hold gives way to a normal drag.
pub const LATCH_RADIUS: i32 = 12;

/// Advances click-hold state: `kind` 0=move, 1=press, 2=release; `real`=true pointer, `game`=remapped point,
/// `on_ui`=true if pressed over a UI sprite. Returns `(next_state, delivered_point)`.
/// Only presses on UI sprites activate hold; clicks on scene or sidebars pass through.
pub fn latch_step(l: Option<Latch>, kind: u8, real: (i32, i32), game: (i32, i32), on_ui: bool) -> (Option<Latch>, (i32, i32)) {
    if kind == 1 {
        return (if on_ui { Some(Latch { real, game }) } else { None }, game);
    }
    match l {
        Some(t) if (real.0 - t.real.0).abs() <= LATCH_RADIUS && (real.1 - t.real.1).abs() <= LATCH_RADIUS => {
            (if kind == 2 { None } else { Some(t) }, t.game)
        }
        _ => (None, game),
    }
}

/// Tracks last sprite center and pointer position per texture to distinguish fixed HUD icons from cursors.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CursorTrack {
    pub c: (f32, f32),
    pub p: (f32, f32),
    pub still: u8,
    pub hud: bool,
}

/// One tracking step: stationary sprite (< 1.5 px) while game pointer moves (>= 8 px) 3 times in a row -> HUD.
/// If the sprite later follows the pointer, it reverts to cursor (1-frame lag never misclassifies a cursor).
pub fn track_step(prev: Option<CursorTrack>, c: (f32, f32), p: (f32, f32)) -> CursorTrack {
    let Some(t) = prev else { return CursorTrack { c, p, still: 0, hud: false } };
    let pm = (p.0 - t.p.0).abs().max((p.1 - t.p.1).abs());
    if pm < 8.0 {
        return t;
    }
    let cm = (c.0 - t.c.0).abs().max((c.1 - t.c.1).abs());
    if cm < 1.5 {
        let still = t.still.saturating_add(1);
        CursorTrack { c, p, still, hud: still >= 3 }
    } else {
        CursorTrack { c, p, still: 0, hud: false }
    }
}

/// Classifies screen type for CRT gating: Scene = recent room Z draw; Intro = no scene and no game text yet
/// (startup logos); Menu = everything else (ESC menu, main menu, inventory, Z-less movies after first scene/text).
/// Used to honor `wide_crt_menu` and skip CRT on startup logos.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScreenKind {
    Intro,
    Menu,
    Scene,
}

pub fn screen_kind(scene_now: bool, scene_ever: bool, text_ever: bool) -> ScreenKind {
    if scene_now {
        ScreenKind::Scene
    } else if !scene_ever && !text_ever {
        ScreenKind::Intro
    } else {
        ScreenKind::Menu
    }
}

/// Returns true if CRT curvature/scanlines apply on this screen kind (glass remains harmless without CRT).
pub fn crt_on_screen(p: &WideParams, k: ScreenKind) -> bool {
    p.crt != 0
        && match k {
            ScreenKind::Scene => true,
            ScreenKind::Menu => p.crt_menu != 0,
            ScreenKind::Intro => p.crt_intro != 0,
        }
}

/// Live parameters of the 16:9 pass (repr(C): shared with retrorbis_grim_wide.cpp and retrorbis_grim_ovl.cpp).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WideParams {
    /// Widescreen Q2 present override (`wide_key` / F10).
    pub q2: i32,
    pub crt: i32,
    pub glass: i32,
    pub dither: i32,
    pub crt_k: f32,
    pub crt_vignette: f32,
    pub crt_scan: f32,
    pub crt_mask: f32,
    pub crt_round: f32,
    pub glass_reflect: f32,
    pub glass_shadow: f32,
    pub glass_glare: f32,
    pub glass_ca: f32,
    /// balance of the stretch 0 = pure Q2 .. 1 = uniform (wide_balance)
    pub balance: f32,
    /// Enable CRT on menus (ESC, main menu, inventory) (`wide_crt_menu`).
    pub crt_menu: i32,
    /// CRT also on the startup logos (wide_crt_intro)
    pub crt_intro: i32,
    /// click on the edges of the 16:9 (wide_click_edges): 1 = playable bands (default), 0 = fallback `edge of the
    /// scene` (in the former bands the game receives the extreme pixel)
    pub click_edges: i32,
}

pub const WIDE_PARAMS_SIZE: usize = 17 * 4;
/// Default balance curve (0.25..0.5): softens edge stretch vs center stretch at any 16:9 resolution.
/// 0,25 (choice of the tester in game): center closer all'1:1, edges more stretched.
pub const BALANCE_DEFAULT: f32 = 0.25;

impl Default for WideParams {
    fn default() -> Self {
        WideParams {
            q2: 1,
            crt: 1,
            glass: 1,
            dither: 1,
            crt_k: 0.100,
            crt_vignette: 0.14,
            crt_scan: 0.10,
            crt_mask: 0.0,
            crt_round: 0.02,
            glass_reflect: 0.06,
            glass_shadow: 0.25,
            glass_glare: 0.03,
            glass_ca: 0.10,
            balance: BALANCE_DEFAULT,
            crt_menu: 1,
            crt_intro: 0,
            click_edges: 1,
        }
    }
}

fn range(k: &str) -> (f32, f32) {
    match k {
        "wide_crt_k" => (0.0, 0.28),
        "wide_crt_vignette" => (0.0, 0.30),
        "wide_crt_scan" => (0.0, 0.30),
        "wide_crt_mask" => (0.0, 0.25),
        "wide_crt_round" => (0.0, 0.20),
        "wide_glass_reflect" => (0.0, 0.12),
        "wide_glass_shadow" => (0.0, 0.60),
        "wide_glass_glare" => (0.0, 0.30),
        "wide_glass_ca" => (0.0, 1.0),
        "wide_balance" => (0.0, 1.0),
        _ => (0.0, 1.0),
    }
}

impl WideParams {
    pub fn clamped(mut self) -> WideParams {
        let c = |k: &str, v: f32| {
            let (a, b) = range(k);
            if v.is_finite() {
                v.clamp(a, b)
            } else {
                a
            }
        };
        self.crt_k = c("wide_crt_k", self.crt_k);
        self.crt_vignette = c("wide_crt_vignette", self.crt_vignette);
        self.crt_scan = c("wide_crt_scan", self.crt_scan);
        self.crt_mask = c("wide_crt_mask", self.crt_mask);
        self.crt_round = c("wide_crt_round", self.crt_round);
        self.glass_reflect = c("wide_glass_reflect", self.glass_reflect);
        self.glass_shadow = c("wide_glass_shadow", self.glass_shadow);
        self.glass_glare = c("wide_glass_glare", self.glass_glare);
        self.glass_ca = c("wide_glass_ca", self.glass_ca);
        self.balance = c("wide_balance", self.balance);
        self
    }

    /// Returns true if the CRT/glass post-pass has active work to do.
    pub fn pass_active(&self) -> bool {
        self.crt != 0 || self.glass != 0
    }

    /// `Ok(true)` = key recognized, `Ok(false)` = not is a key wide_*, `Err` = value not valid.
    pub fn set_key(&mut self, k: &str, v: &str) -> Result<bool, String> {
        let b = |v: &str| -> Result<i32, String> {
            match v.to_ascii_lowercase().as_str() {
                "true" | "1" | "yes" | "on" => Ok(1),
                "false" | "0" | "no" | "off" => Ok(0),
                _ => Err(format!("'{}' is not a boolean", v)),
            }
        };
        let f = |k: &str, v: &str| -> Result<f32, String> {
            let x = v.parse::<f32>().map_err(|_| format!("'{}' is not a number", v))?;
            let (a, bb) = range(k);
            Ok(if x.is_finite() { x.clamp(a, bb) } else { a })
        };
        match k {
            "wide_q2" => self.q2 = b(v)?,
            "wide_crt" => self.crt = b(v)?,
            "wide_glass" => self.glass = b(v)?,
            "wide_dither" => self.dither = b(v)?,
            "wide_crt_k" => self.crt_k = f(k, v)?,
            "wide_crt_vignette" => self.crt_vignette = f(k, v)?,
            "wide_crt_scan" => self.crt_scan = f(k, v)?,
            "wide_crt_mask" => self.crt_mask = f(k, v)?,
            "wide_crt_round" => self.crt_round = f(k, v)?,
            "wide_glass_reflect" => self.glass_reflect = f(k, v)?,
            "wide_glass_shadow" => self.glass_shadow = f(k, v)?,
            "wide_glass_glare" => self.glass_glare = f(k, v)?,
            "wide_glass_ca" => self.glass_ca = f(k, v)?,
            "wide_balance" => self.balance = f(k, v)?,
            "wide_crt_menu" => self.crt_menu = b(v)?,
            "wide_crt_intro" => self.crt_intro = b(v)?,
            "wide_click_edges" => self.click_edges = b(v)?,
            _ => return Ok(false),
        }
        Ok(true)
    }

    pub fn toml_pairs(&self) -> Vec<(&'static str, String)> {
        let b = |x: i32| if x != 0 { "true".to_string() } else { "false".to_string() };
        let f = |x: f32| format!("{:.3}", x);
        vec![
            ("wide_q2", b(self.q2)),
            ("wide_crt", b(self.crt)),
            ("wide_crt_k", f(self.crt_k)),
            ("wide_crt_vignette", f(self.crt_vignette)),
            ("wide_crt_scan", f(self.crt_scan)),
            ("wide_crt_mask", f(self.crt_mask)),
            ("wide_crt_round", f(self.crt_round)),
            ("wide_glass", b(self.glass)),
            ("wide_glass_reflect", f(self.glass_reflect)),
            ("wide_glass_shadow", f(self.glass_shadow)),
            ("wide_glass_glare", f(self.glass_glare)),
            ("wide_glass_ca", f(self.glass_ca)),
            ("wide_dither", b(self.dither)),
            ("wide_balance", f(self.balance)),
            ("wide_crt_menu", b(self.crt_menu)),
            ("wide_crt_intro", b(self.crt_intro)),
            ("wide_click_edges", b(self.click_edges)),
        ]
    }
}

/// Patch of `textured_gamma_quad_p`: the shader samples with the Q2 curve when `retrorbis_q2a.x > 0.5`, otherwise as the game does.
/// `retrorbis_q2a` = (on, r, S, L) and `retrorbis_q2b` = (W, Ws, balance, 0), all in window / source pixels. The quad has uv 0..1 over the whole window.
/// with `gcas` the sample goes through retrorbis_gc_tex (game CAS, src/moviefx.rs): retrorbis_gcas.x = 0 returns
/// texture (ps_Texture0, retrorbis_uv), the sample. Without `gcas` the patched text is byte for byte the one.
pub fn patch_gamma_quad(src: &str, md5: &str, gcas: bool) -> Option<String> {
    if md5 != GAMMA_QUAD_MD5 {
        return None;
    }
    let call = "texture (ps_Texture0, ps_TexCoord)";
    if src.matches(call).count() != 1 || src.matches("void main ()").count() != 1 {
        return None;
    }
    let helper = "uniform vec4 retrorbis_q2a;
uniform vec4 retrorbis_q2b;
vec2 retrorbis_uv ()
{
  if (retrorbis_q2a.x < 0.5) { return ps_TexCoord; }
  float W = retrorbis_q2b.x; float Ws = retrorbis_q2b.y; float S = retrorbis_q2a.z; float L = retrorbis_q2a.w; float r = retrorbis_q2a.y;
  float d = ps_TexCoord.x * W;
  float s;
  if (d <= L) {
    s = (r - sqrt (max (r * r - 2.0 * (r - 1.0) * d / S, 0.0))) * S / (r - 1.0);
  } else if (d >= W - L) {
    float e = W - d;
    s = Ws - (r - sqrt (max (r * r - 2.0 * (r - 1.0) * e / S, 0.0))) * S / (r - 1.0);
  } else {
    s = d - (L - S);
  }
  float t = clamp (retrorbis_q2b.z, 0.0, 1.0);
  s = mix (s, clamp (d, 0.0, W) * Ws / W, t);
  return vec2 (clamp (s / Ws, 0.0, 1.0), ps_TexCoord.y);
}
";
    if gcas {
        let s = src.replace(call, "retrorbis_gc_tex ()");
        return Some(s.replacen("void main ()", &format!("{}{}void main ()", helper, crate::moviefx::game_cas_glsl()), 1));
    }
    let s = src.replace(call, "texture (ps_Texture0, retrorbis_uv ())");
    Some(s.replacen("void main ()", &format!("{}void main ()", helper), 1))
}

/// Vertex shader of the pass (full-screen triangle, equal to fx::VS).
pub const VS: &str = "#version 330 core
out vec2 v_uv;
void main() {
    vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
    v_uv = p;
    gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}
\0";

/// Pass CRT C2 + antialiased edge + glass. Reads a copy of the backbuffer (all the window).
pub const FS_WIDE: &str = "#version 330 core
in vec2 v_uv;
out vec4 o;
uniform sampler2D u_src;
uniform vec2 u_size;      // W, H in px
uniform vec4 u_crt;       // curvature k, vignette, scanlines, shadow mask
uniform vec4 u_crt2;      // radius corners, scanline period (rows), mask period (px), CRT on
uniform vec4 u_glass;     // reflection, shadow edge, veil (glare), aberration
uniform vec4 u_glass2;    // glass on, dithering on, 0, 0
float h21(vec2 p) {
    uvec2 q = uvec2(p);
    uint n = q.x * 1597334677u ^ q.y * 3812015801u;
    n = (n ^ (n >> 15)) * 2246822519u;
    n ^= n >> 13;
    return float(n & 0xFFFFFFu) / 16777216.0;
}
void main() {
    vec2 px = gl_FragCoord.xy;
    vec2 p = px / u_size * 2.0 - 1.0;
    bool crt = u_crt2.w > 0.5;
    bool glass = u_glass2.x > 0.5;
    float k = crt ? u_crt.x : 0.0;
    vec2 pad = 1.0 - 2.0 / u_size;
    vec2 s = vec2(p.x * (1.0 + k * p.y * p.y) * pad.x, p.y * (1.0 + k * p.x * p.x) * pad.y);
    // edge: rectangle with rounded corners in source space (px), analytic antialiasing with fwidth
    vec2 half_ = u_size * 0.5;
    float rpx = crt ? u_crt2.x * u_size.y * 0.5 : 0.0;
    vec2 dd = abs(s) * half_ - (half_ - vec2(rpx));
    float d = length(max(dd, 0.0)) + min(max(dd.x, dd.y), 0.0) - rpx;
    float fw = max(fwidth(d), 1e-4);
    float alpha = crt ? clamp(0.5 - d / fw, 0.0, 1.0) : 1.0;
    vec2 uv = s * 0.5 + 0.5;
    vec3 c;
    float ca = glass ? u_glass.w * 0.01 * dot(s, s) : 0.0;
    if (ca > 0.0) {
        c = vec3(texture(u_src, uv - s * 0.5 * ca).r, texture(u_src, uv).g, texture(u_src, uv + s * 0.5 * ca).b);
    } else {
        c = texture(u_src, uv).rgb;
    }
    if (crt) {
        float t = pow(clamp(dot(p, p) / 2.0, 0.0, 1.0), 1.6);
        c *= 1.0 - u_crt.y * t;
        float row = floor(u_size.y - px.y);
        float wave = 0.5 * (1.0 + cos(6.2831853 * row / u_crt2.y));
        c *= 1.0 - u_crt.z * wave;
        int ph = int(floor(px.x)) % int(u_crt2.z);
        vec3 m = vec3(1.0 - 0.5 * u_crt.w);
        if (ph == 0) m.r = 1.0 + u_crt.w;
        else if (ph == 1) m.g = 1.0 + u_crt.w;
        else m.b = 1.0 + u_crt.w;
        c *= m;
    }
    vec3 col = c;
    float refl = 0.0;
    if (glass) {
        float inside = max(-d, 0.0);
        if (crt) c *= 1.0 - u_glass.y * (1.0 - smoothstep(0.0, 0.05 * u_size.y, inside));
        float outd = max(d, 0.0);
        vec3 gcol = vec3(0.012, 0.013, 0.015) * (0.35 + 0.65 * smoothstep(0.0, 0.12 * u_size.y, outd));
        col = mix(gcol, c, alpha);
        vec2 q = p - vec2(-0.50, 0.55);
        vec2 r = vec2(0.82 * q.x + 0.57 * q.y, -0.57 * q.x + 0.82 * q.y);
        refl = u_glass.x * exp(-(r.x * r.x / 0.18 + r.y * r.y / 0.035));
        col = 1.0 - (1.0 - col) * (1.0 - refl);
        col += u_glass.z * 0.05 * (1.0 - col);
        if (u_glass2.y > 0.5 && (alpha < 1.0 || refl > 0.001)) {
            col += (h21(px) + h21(px + 17.0) - 1.0) / 255.0;
        }
    } else {
        col = c * alpha;
    }
    o = vec4(col, 1.0);
}
\0";

/// F12 Original <-> Remaster HD crossfade transition (~0.6 s) with Degauss wave overlay.
/// u_old = last frame of the outgoing state (copied before the change), u_cur = new frame. Real time, not frames.
pub const FS_TRANS: &str = "#version 330 core
in vec2 v_uv;
out vec4 o;
uniform sampler2D u_cur;
uniform sampler2D u_old;
uniform vec2 u_size;
uniform vec2 u_t;         // old frame weight 1 -> 0, Degauss wave 1 -> 0
void main() {
    vec2 uv = gl_FragCoord.xy / u_size;
    vec2 dq = uv - 0.5;
    float r = length(dq);
    float dg = u_t.y * u_t.y;
    vec2 w = uv + dq * (0.012 * dg * sin(r * 26.0 - u_t.y * 40.0));
    w.x += 0.004 * dg * sin(w.y * 90.0 + u_t.y * 55.0);
    w = clamp(w, 0.5 / u_size, 1.0 - 0.5 / u_size);
    vec3 c = mix(texture(u_cur, w).rgb, texture(u_old, w).rgb, clamp(u_t.x, 0.0, 1.0));
    float ph2 = r * 14.0 - u_t.y * 30.0;
    c = max(c * (1.0 + 0.35 * u_t.y * vec3(sin(ph2), sin(ph2 + 2.094), sin(ph2 + 4.189))), vec3(0.0));
    o = vec4(clamp(c, 0.0, 1.0), 1.0);
}
\0";
/// Unified CRT switch: F5 (`fx_crt`) off disables curvature, glass, scanlines, mask, and curved bezel.
/// the fake 16:9 (present Q2, balance, cursor, click) exactly as without CRT. On = C2 parameters + glass unchanged.
pub fn unified_crt(mut p: WideParams, fx_crt: bool) -> WideParams {
    if !fx_crt {
        p.crt = 0;
        p.glass = 0;
    }
    p
}

/// Duration of the F12 crossfade transition (us).
pub const TRANS_US: u64 = 600_000;

/// F12 transition with the global Transition Speed (ms). 0 = Instant (done at once).
pub fn trans_curve_ms(us: u64, ms: u32) -> (f32, f32, bool) {
    let total = ms as u64 * 1000;
    if total == 0 || us >= total {
        return (0.0, 0.0, true);
    }
    let e = us as f32 / total as f32;
    let sm = e * e * (3.0 - 2.0 * e);
    (1.0 - sm, 1.0 - e, false)
}
/// Returns `(old_frame_weight, degauss_level, finished)` after `us` real microseconds.
pub fn trans_curve(us: u64) -> (f32, f32, bool) {
    if us >= TRANS_US {
        return (0.0, 0.0, true);
    }
    let e = us as f32 / TRANS_US as f32;
    let sm = e * e * (3.0 - 2.0 * e);
    (1.0 - sm, 1.0 - e, false)
}

/// state of the game window seen at the swap: SDL_Window pointer, GL context, drawable, SDL flag (full screen = 0x1 or 0x1001)
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct WinState {
    pub win: usize,
    pub ctx: usize,
    pub w: u32,
    pub h: u32,
    pub flags: u32,
}

impl WinState {
    pub fn fullscreen(&self) -> bool {
        self.flags & 0x1 != 0
    }
}

/// Formats a log line on window/context state changes (fullscreen <-> windowed, GL recreate, resize).
/// needed to tell from the log whether a crash after the change came from a recreated GL context (our GL resources would be stale) or only from sizes
pub fn win_change_note(prev: Option<WinState>, cur: WinState) -> Option<String> {
    let Some(p) = prev else { return Some(format!("window: first read: {}x{} {} (window {:#x}, GL context {:#x}, SDL flags {:#x})", cur.w, cur.h, if cur.fullscreen() { "FULL SCREEN" } else { "windowed" }, cur.win, cur.ctx, cur.flags)) };
    if p == cur {
        return None;
    }
    let mut v = Vec::new();
    if p.fullscreen() != cur.fullscreen() {
        v.push(format!("{} -> {}", if p.fullscreen() { "full screen" } else { "window" }, if cur.fullscreen() { "full screen" } else { "window" }));
    }
    if (p.w, p.h) != (cur.w, cur.h) {
        v.push(format!("drawable {}x{} -> {}x{}", p.w, p.h, cur.w, cur.h));
    }
    if p.win != cur.win {
        v.push(format!("SDL WINDOW RECREATED ({:#x} -> {:#x})", p.win, cur.win));
    }
    if p.ctx != cur.ctx {
        v.push(format!("GL CONTEXT RECREATED ({:#x} -> {:#x}): GL resources created before are no longer valid", p.ctx, cur.ctx));
    }
    if v.is_empty() {
        v.push(format!("flag SDL {:#x} -> {:#x}", p.flags, cur.flags));
    }
    Some(format!("window: change: {}", v.join("; ")))
}

/// a window change invalidates the stored R32F and suspends the depth reads
/// (sizes, full screen, different window or GL context; a change of only another flag, e.g. focus, does not)
pub fn win_needs_zp_reset(prev: Option<WinState>, cur: WinState) -> bool {
    match prev {
        Some(p) => (p.w, p.h) != (cur.w, cur.h) || p.fullscreen() != cur.fullscreen() || p.win != cur.win || p.ctx != cur.ctx,
        None => false,
    }
}

/// the values of the built-in Look `look` (recipe applied on the defaults).
pub fn look_values(look: i32) -> crate::fx::FxParams {
    let mut b = crate::fx::FxParams::default();
    b.apply_look(look);
    b
}

/// "Defaults" of Color & Effects. Starts from the active Look's values, overrides them with the Color & Effects
/// keys of `pairs` (Custom preset; empty = built-in Look), then copies only the Color & Effects fields into `f`.
/// CRT fields, fx_area_43, fx_look and runtime fields are kept.
pub fn reset_color(f: &mut crate::fx::FxParams, pairs: &[(String, String)]) {
    let mut src = look_values(f.look);
    for (k, v) in pairs {
        if crate::presets::is_color_effects_key(k) {
            let _ = src.set_key(k, v);
        }
    }
    let src = src.clamped();
    f.master = src.master;
    f.bloom = src.bloom;
    f.grade = src.grade;
    f.sharpen = src.sharpen;
    f.grain = src.grain;
    f.vignette = src.vignette;
    f.ca = src.ca;
    f.lut = src.lut;
    f.flare = src.flare;
    f.bloom_strength = src.bloom_strength;
    f.bloom_threshold = src.bloom_threshold;
    f.exposure = src.exposure;
    f.contrast = src.contrast;
    f.saturation = src.saturation;
    f.warmth = src.warmth;
    f.sharpen_amount = src.sharpen_amount;
    f.grain_amount = src.grain_amount;
    f.vignette_amount = src.vignette_amount;
    f.grain_size = src.grain_size;
    f.grain_mid = src.grain_mid;
    f.ca_amount = src.ca_amount;
    f.lut_preset = src.lut_preset;
    f.lut_strength = src.lut_strength;
    f.flare_amount = src.flare_amount;
}

/// "Defaults" of CRT & Glass. CRT fields of fx (fx_crt, fx_crt_amount, fx_crt_mask, fx_crt_curve) start from the
/// active Look; wide CRT/glass fields start from WideParams defaults; both are overridden by the CRT & Glass keys of `pairs`
/// (Custom preset). Display keys q2, balance, crt_menu, crt_intro, click_edges and all Color & Effects fields are kept.
pub fn reset_crt(f: &mut crate::fx::FxParams, w: &mut WideParams, pairs: &[(String, String)]) {
    let mut sf = look_values(f.look);
    let mut sw = WideParams::default();
    for (k, v) in pairs {
        if crate::presets::is_crt_glass_key(k) {
            if k.starts_with("fx_") {
                let _ = sf.set_key(k, v);
            } else {
                let _ = sw.set_key(k, v);
            }
        }
    }
    let sf = sf.clamped();
    let sw = sw.clamped();
    f.crt = sf.crt;
    f.crt_amount = sf.crt_amount;
    f.crt_mask = sf.crt_mask;
    f.crt_curve = sf.crt_curve;
    w.crt = sw.crt;
    w.glass = sw.glass;
    w.dither = sw.dither;
    w.crt_k = sw.crt_k;
    w.crt_vignette = sw.crt_vignette;
    w.crt_scan = sw.crt_scan;
    w.crt_mask = sw.crt_mask;
    w.crt_round = sw.crt_round;
    w.glass_reflect = sw.glass_reflect;
    w.glass_shadow = sw.glass_shadow;
    w.glass_glare = sw.glass_glare;
    w.glass_ca = sw.glass_ca;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32, t: f32) -> bool {
        (a - b).abs() <= t
    }

    #[test]
    fn q2_geometry_1440p() {
        let q = Q2::new(2560.0, 1440.0);
        assert!(close(q.ws, 1920.0, 1e-3) && close(q.s, 480.0, 1e-3) && close(q.l, 800.0, 1e-3));
        assert!(close(q.r, 1.0 + 2.0 * 320.0 / 480.0, 1e-4), "r = {}", q.r);
        assert!(close(q.fwd(0.0), 0.0, 1e-3) && close(q.fwd(q.ws), 2560.0, 1e-2));
        assert!(close(q.fwd(q.s), q.l, 1e-2), "taglio sinistro");
        assert!(close(q.fwd(q.ws - q.s), q.w - q.l, 1e-2), "taglio destro");
        // 1:1 central core
        for s in [480.0f32, 700.0, 960.0, 1300.0, 1440.0] {
            assert!(close(q.fwd(s) - s, q.l - q.s, 1e-2), "1:1 core at {}", s);
        }
        // derivative: 1 at the cut, r at the edge
        let d = |s: f32| (q.fwd(s + 0.01) - q.fwd(s - 0.01)) / 0.02;
        assert!(close(d(479.0), 1.0, 0.01) && close(d(481.0), 1.0, 0.01), "no step at seam");
        assert!(close(d(0.5), q.r, 0.01), "edge slope == r_max");
    }

    #[test]
    fn q2_inverse_roundtrip() {
        for (w, h) in [(2560.0f32, 1440.0f32), (1920.0, 1080.0), (3840.0, 2160.0), (1280.0, 720.0)] {
            let q = Q2::new(w, h);
            let mut worst = 0.0f32;
            let mut x = 0.0f32;
            while x <= w {
                let s = q.inv(x);
                assert!(s >= -1e-3 && s <= q.ws + 1e-3, "s out of range {} for d={}", s, x);
                worst = worst.max((q.fwd(s) - x).abs());
                x += 1.7;
            }
            assert!(worst < 0.05, "round-trip {}x{}: {}", w, h, worst);
        }
    }

    #[test]
    fn q2_matches_python_twin_values() {
        // Reference values from the offline Python twin at 2560x1440.
        let q = Q2::new(2560.0, 1440.0);
        let mut max_diff = 0.0f32;
        for i in 0..=2560 {
            let uni = i as f32 * 1920.0 / 2560.0;
            max_diff = max_diff.max((q.inv(i as f32) - uni).abs());
        }
        // 135 source px = 180 window px at 2560/1920.
        assert!(max_diff * 2560.0 / 1920.0 > 175.0 && max_diff * 2560.0 / 1920.0 < 185.0, "max Q2 vs uniform diff = {} src px (~135 = 180 win px)", max_diff);
    }

    #[test]
    fn crt_forward_edges() {
        let (w, h, k) = (2560.0f32, 1440.0f32, 0.10f32);
        // center of the edges: as soon as inside (pad 1 px), angles outside
        let (sx, _) = crt_src(0.5, h / 2.0, w, h, k);
        assert!(sx > 0.0 && sx < 3.0, "left edge midpoint: {}", sx);
        let (sx, sy) = crt_src(0.5, 0.5, w, h, k);
        assert!(sx < 0.0 || sy < 0.0, "corner outside image ({}, {})", sx, sy);
        let (cx, cy) = crt_src(w / 2.0, h / 2.0, w, h, k);
        assert!(close(cx, w / 2.0, 1e-3) && close(cy, h / 2.0, 1e-3));
    }

    #[test]
    fn click_map_corners_and_centre() {
        let m = ClickMap { w: 2560, h: 1440, crt_k: 0.0, q2: Some(QuadMode::FourThree), bal: 0.0, clamp_edge: false };
        let q = Q2::new(2560.0, 1440.0);
        // center: central pixel of the window = central pixel of the 4:3 (no shift at the x0 start)
        let (cx, cy) = remap_click(&m, 1280, 720, &[]);
        assert!((cx - 1280).abs() <= 1 && (cy - 720).abs() <= 1, "center ({}, {})", cx, cy);
        // Left edge 0 -> x0 (4:3 start in window), right edge -> x0 + ws - 1.
        let (lx, _) = remap_click(&m, 0, 100, &[]);
        assert!((lx - q.x0() as i32).abs() <= 1, "left edge -> {}", lx);
        let (rx, _) = remap_click(&m, 2559, 100, &[]);
        assert!((rx - (q.x0() + q.ws - 1.0) as i32).abs() <= 1, "right edge -> {}", rx);
        // click at 800 px (cut): source s = 480 -> x0 + 480
        let (tx, _) = remap_click(&m, 799, 700, &[]);
        assert!((tx - (q.x0() + 480.0) as i32).abs() <= 2, "taglio -> {}", tx);
        // Native 16:9: uniform stretch x_win' = w * s / ws.
        let mn = ClickMap { q2: Some(QuadMode::Native), ..m };
        let (nx, _) = remap_click(&mn, 799, 700, &[]);
        assert!((nx - (2560.0 * 480.0 / 1920.0) as i32).abs() <= 2, "native seam -> {}", nx);
        // without Q2 and without CRT: identity
        let mi = ClickMap { q2: None, ..m };
        assert_eq!(remap_click(&mi, 123, 456, &[]), (123, 456));
    }

    #[test]
    fn click_on_ui_rect_is_not_remapped() {
        // Golden inventory arrow in left sidebar (x 100..180): click stays unremapped.
        let m = ClickMap { w: 2560, h: 1440, crt_k: 0.0, q2: Some(QuadMode::FourThree), bal: 0.0, clamp_edge: false };
        let ui = [[100.0f32, 600.0, 180.0, 700.0]];
        assert_eq!(remap_click(&m, 140, 650, &ui), (140, 650), "over arrow: no remap");
        let (x, _) = remap_click(&m, 140, 650, &[]);
        assert!((x - 140).abs() > 50, "without UI rect click would shift ({})", x);
        // outside from the rectangle (over the margin) returns the remap Q2
        let (x2, _) = remap_click(&m, 400, 650, &ui);
        assert!((x2 - 400).abs() > 50);
    }

    #[test]
    fn click_map_crt_roundtrip_is_inverse_of_shader() {
        // Output pixel (x, y) samples source crt_src(x, y); click must map back there.
        let m = ClickMap { w: 2560, h: 1440, crt_k: 0.10, q2: None, bal: 0.0, clamp_edge: false };
        for (x, y) in [(1280, 720), (400, 300), (2000, 1200), (100, 700), (1280, 50)] {
            let (rx, ry) = remap_click(&m, x, y, &[]);
            let (sx, sy) = crt_src(x as f32 + 0.5, y as f32 + 0.5, 2560.0, 1440.0, 0.10);
            assert!((rx as f32 + 0.5 - sx).abs() <= 0.6 && (ry as f32 + 0.5 - sy).abs() <= 0.6, "({}, {}) -> ({}, {}) vs ({}, {})", x, y, rx, ry, sx, sy);
        }
    }

    #[test]
    fn quad_mode_detection() {
        assert_eq!(quad_mode(-0.75, 0.75, 2560, 1440), QuadMode::FourThree);
        assert_eq!(quad_mode(-1.0, 1.0, 2560, 1440), QuadMode::Native);
        assert_eq!(quad_mode(-0.5, 0.5, 2560, 1440), QuadMode::Unknown);
        assert_eq!(quad_mode(-0.75, 0.9, 2560, 1440), QuadMode::Unknown);
        assert_eq!(quad_mode(f32::NAN, 0.75, 2560, 1440), QuadMode::Unknown);
        assert_eq!(quad_mode(-0.75, 0.75, 1920, 1080), QuadMode::FourThree);
    }

    #[test]
    fn present_viewport_trick() {
        // quad at +-0.75 must cover the whole window: pixel(-0.75) = 0, pixel(+0.75) = w
        let (vx, vw) = present_viewport(2560, 0.75);
        let px = |ndc: f32| vx as f32 + (ndc + 1.0) / 2.0 * vw as f32;
        assert!(px(-0.75).abs() <= 1.0 && (px(0.75) - 2560.0).abs() <= 1.0, "{} {}", px(-0.75), px(0.75));
        assert_eq!(present_viewport(2560, 1.0), (0, 2560), "native: no change");
    }

    #[test]
    fn aspect_gate() {
        assert!(aspect_ok(2560, 1440) && aspect_ok(1920, 1080) && aspect_ok(1366, 768));
        assert!(!aspect_ok(1920, 1200) && !aspect_ok(1440, 1080) && !aspect_ok(3440, 1440) && !aspect_ok(0, 0));
    }

    #[test]
    fn gamma_quad_patch() {
        let src = "#version 330\nuniform sampler2D ps_Texture0;\nin vec2 ps_TexCoord;\nout vec4 ps_result;\nvoid main ()\n{\n  ps_result = vec4(pow (texture (ps_Texture0, ps_TexCoord).xyz, vec3(1.0)), 1.0);\n}\n";
        assert!(patch_gamma_quad(src, "0000", false).is_none(), "different MD5: no patch");
        assert!(patch_gamma_quad(src, "0000", true).is_none(), "wrong md5, no patch with the game CAS either");
        let p = patch_gamma_quad(src, GAMMA_QUAD_MD5, false).unwrap();
        assert!(p.contains("retrorbis_uv ()") && p.contains("uniform vec4 retrorbis_q2a;") && p.matches("void main ()").count() == 1);
        assert!(p.find("vec2 retrorbis_uv").unwrap() < p.find("void main ()").unwrap());
        assert!(patch_gamma_quad("void main ()\n{}", GAMMA_QUAD_MD5, false).is_none(), "no texture call: no patch");
        assert!(patch_gamma_quad("void main ()\n{}", GAMMA_QUAD_MD5, true).is_none());
        // game CAS variant
        let g = patch_gamma_quad(src, GAMMA_QUAD_MD5, true).unwrap();
        assert!(g.contains("pow (retrorbis_gc_tex ().xyz") && g.contains("uniform vec4 retrorbis_gcas;") && g.contains("uniform vec4 retrorbis_q2a;") && g.matches("void main ()").count() == 1);
        assert!(g.find("vec2 retrorbis_uv").unwrap() < g.find("vec4 retrorbis_gc_tex").unwrap() && g.find("vec4 retrorbis_gc_tex").unwrap() < g.find("void main ()").unwrap());
        assert!(!g.contains("texture (ps_Texture0, ps_TexCoord)") && !g.contains('@'));
        // without the game CAS the text is the one (old formula)
        assert_eq!(p, src.replace("texture (ps_Texture0, ps_TexCoord)", "texture (ps_Texture0, retrorbis_uv ())").replacen("void main ()", &format!("{}void main ()", &p[p.find("uniform vec4 retrorbis_q2a;").unwrap()..p.find("void main ()").unwrap()]), 1));
        // real shader (ref-internal): both variants for glslangValidator
        if let Ok(t) = std::fs::read_to_string("../../ref-internal/remastered/x86/shaders/compiled/textured_gamma_quad_p.glsl") {
            assert_eq!(crate::md5_of(t.as_bytes()), GAMMA_QUAD_MD5);
            let a = patch_gamma_quad(&t, GAMMA_QUAD_MD5, false).expect("q2 patch");
            let b = patch_gamma_quad(&t, GAMMA_QUAD_MD5, true).expect("q2 + game CAS patch");
            assert!(b.contains("pow (retrorbis_gc_tex ().xyz"), "the game's gamma and MultiplyColor stay after the CAS");
            let d = "../../tmp/glsl";
            if std::fs::create_dir_all(d).is_ok() {
                let _ = std::fs::write(format!("{d}/textured_gamma_quad_p_q2_patched.frag"), &a);
                let _ = std::fs::write(format!("{d}/textured_gamma_quad_p_gcas_patched.frag"), &b);
                let _ = std::fs::write(format!("{d}/textured_gamma_quad_p_gcas_patched.md5"), crate::md5_of(b.as_bytes()));
            }
        }
    }

    #[test]
    fn params_roundtrip_and_ranges() {
        let p = WideParams::default();
        let mut q = WideParams { q2: 0, crt: 0, glass: 0, dither: 0, crt_k: 0.0, crt_vignette: 0.0, crt_scan: 0.0, crt_mask: 0.0, crt_round: 0.0, glass_reflect: 0.0, glass_shadow: 0.0, glass_glare: 0.0, glass_ca: 0.0, balance: 0.0, crt_menu: 0, crt_intro: 1, click_edges: 0 };
        for (k, v) in p.toml_pairs() {
            assert_eq!(q.set_key(k, &v), Ok(true), "{}", k);
        }
        assert_eq!(p, q);
        assert_eq!(p.toml_pairs().len(), 17);
        assert_eq!(std::mem::size_of::<WideParams>(), WIDE_PARAMS_SIZE);
        let mut r = WideParams::default();
        assert_eq!(r.set_key("wide_crt_k", "9"), Ok(true));
        assert_eq!(r.crt_k, 0.28, "out of range clamped to limit");
        assert!(r.set_key("wide_crt", "forse").is_err());
        assert_eq!(r.set_key("fx_crt", "true"), Ok(false));
        assert!(p.crt_k == 0.100 && p.crt_scan == 0.10 && p.crt_vignette == 0.14, "default C2");
        assert!(!WideParams { crt: 0, glass: 0, ..p }.pass_active());
    }

    #[test]
    fn f5_off_is_plain_fake_16_9() {
        let d = WideParams::default();
        let off = unified_crt(d, false);
        assert!(!off.pass_active(), "F5 off: no CRT/glass pass");
        assert_eq!(WideParams { crt: d.crt, glass: d.glass, ..off }, d, "Q2, balance, cursor, clicks unchanged");
        let back = unified_crt(off, true);
        assert_eq!(unified_crt(d, true), d, "F5 on: C2 geometry + glass preserved");
        assert!(!back.pass_active(), "F5 does not mutate saved params");
    }

    #[test]
    fn trans_curve_and_unified_crt() {
        assert_eq!(trans_curve(0), (1.0, 1.0, false));
        let (a, d, f) = trans_curve(300_000);
        assert!((a - 0.5).abs() < 1e-6 && (d - 0.5).abs() < 1e-6 && !f);
        assert!(trans_curve(600_000).2 && trans_curve(u64::MAX).2, "transition always finishes");
        assert!(FS_TRANS.ends_with("\0") && FS_TRANS.contains("u_old") && FS_TRANS.contains("u_cur"));
        assert!(!FS_WIDE.contains("u_r3") && FS_WIDE.contains("clamp(0.5 - d / fw, 0.0, 1.0)"), "C2 CRT + glass preserved");
        assert_eq!(WideParams::default().crt_k, 0.100, "default CRT curvature unchanged");
    }

    /// CPU twin of the edge of FS_WIDE (d with rounded corners in source space) + alpha = clamp(0.5 - d / fwidth(d))
    fn edge_d(px: f32, py: f32, w: f32, h: f32, k: f32, round: f32) -> f32 {
        let (x, y) = (px / w * 2.0 - 1.0, py / h * 2.0 - 1.0);
        let (padx, pady) = (1.0 - 2.0 / w, 1.0 - 2.0 / h);
        let (sx, sy) = (x * (1.0 + k * y * y) * padx, y * (1.0 + k * x * x) * pady);
        let rpx = round * h * 0.5;
        let (ddx, ddy) = (sx.abs() * w * 0.5 - (w * 0.5 - rpx), sy.abs() * h * 0.5 - (h * 0.5 - rpx));
        (ddx.max(0.0).powi(2) + ddy.max(0.0).powi(2)).sqrt() + ddx.max(ddy).min(0.0) - rpx
    }
    fn edge_alpha(px: f32, py: f32, w: f32, h: f32, k: f32, round: f32) -> f32 {
        let d = edge_d(px, py, w, h, k, round);
        let fw = ((edge_d(px + 1.0, py, w, h, k, round) - d).abs() + (edge_d(px, py + 1.0, w, h, k, round) - d).abs()).max(1e-4);
        (0.5 - d / fw).clamp(0.0, 1.0)
    }

    /// Verifies smooth curved bezel AA: edge alpha matches 8x8 supersampled coverage on sides and corners.
    #[test]
    fn crt_edge_is_antialiased_and_reaches_sides() {
        let (w, h, k, r) = (2560.0f32, 1440.0f32, 0.100f32, 0.020f32);
        let mut worst = 0.0f32;
        let mut partial = 0;
        // 16x16 windows centered on true curved edges (left/right/top/bottom at several positions).
        let mut wins: Vec<(f32, f32)> = Vec::new();
        for fy in [-0.9f32, -0.6, -0.3, 0.0, 0.3, 0.6, 0.9] {
            let xb = w * 0.5 * (1.0 - 1.0 / (1.0 + k * fy * fy));
            wins.push((xb - 8.0, (fy * 0.5 + 0.5) * h - 8.0));
            wins.push((w - xb - 8.0, (fy * 0.5 + 0.5) * h - 8.0));
        }
        for fx in [-0.9f32, -0.5, 0.0, 0.5, 0.9] {
            let yb = h * 0.5 * (1.0 - 1.0 / (1.0 + k * fx * fx));
            wins.push(((fx * 0.5 + 0.5) * w - 8.0, yb - 8.0));
            wins.push(((fx * 0.5 + 0.5) * w - 8.0, h - yb - 8.0));
        }
        for &(x0, y0) in &wins {
            let (x0, y0) = (x0.floor(), y0.floor());
            for j in 0..16 {
                for i in 0..16 {
                    let (px, py) = (x0 + i as f32 + 0.5, y0 + j as f32 + 0.5);
                    let a = edge_alpha(px, py, w, h, k, r);
                    let mut c = 0;
                    for sj in 0..8 {
                        for si in 0..8 {
                            if edge_d(x0 + i as f32 + (si as f32 + 0.5) / 8.0, y0 + j as f32 + (sj as f32 + 0.5) / 8.0, w, h, k, r) < 0.0 {
                                c += 1;
                            }
                        }
                    }
                    let cov = c as f32 / 64.0;
                    worst = worst.max((a - cov).abs());
                    if a > 0.02 && a < 0.98 {
                        partial += 1;
                    }
                }
            }
        }
        assert!(worst < 0.30, "edge alpha too far from true coverage: {}", worst);
        assert!(partial > 40, "edge has partial antialiased pixels: {}", partial);
        // At mid-height the CRT reaches the screen edges with no black side margin.
        assert!(edge_alpha(2.5, h / 2.0, w, h, k, r) > 0.99 && edge_alpha(w - 2.5, h / 2.0, w, h, k, r) > 0.99, "CRT reaches sides");
        assert!(edge_alpha(w / 2.0, 2.5, w, h, k, r) > 0.99, "and top edge");
        // Monotonic alpha across the left edge without gaps.
        let mut prev = 0.0f32;
        for i in 0..8 {
            let a = edge_alpha(i as f32 + 0.5, 3.5, w, h, k, r);
            assert!(a + 1e-3 >= prev, "monotonic edge alpha: {} after {}", a, prev);
            prev = a;
        }
    }

    /// Verifies default glass chromatic aberration (0.5) and unified CRT toggle.
    #[test]
    fn glass_ca_default_and_single_switch() {
        assert_eq!(WideParams::default().glass_ca, 0.10);
        assert_eq!(WideParams::default().clamped().glass_ca, 0.10);
        assert_eq!(WideParams::default().glass_glare, 0.03);
        assert_eq!(WideParams::default().clamped().glass_glare, 0.03);
        let d = WideParams::default();
        // F5 / checkbox = fx.crt: on = CRT 16:9 + glass as in the toml, off = clean Q2
        assert_eq!(unified_crt(d, true), d);
        assert!(!unified_crt(d, false).pass_active());
        assert!(unified_crt(WideParams { crt: 0, ..d }, true).crt == 0, "logo screens stay without CRT even with F5 on");
    }

    #[test]
    fn shaders_have_terminator_and_uniforms() {
        for s in [VS, FS_WIDE] {
            assert!(s.starts_with("#version 330 core") && s.ends_with('\0'));
        }
        for u in ["u_src", "u_size", "u_crt", "u_crt2", "u_glass", "u_glass2"] {
            assert!(FS_WIDE.contains(&format!("uniform ")) && FS_WIDE.contains(u), "{}", u);
        }
    }

    #[test]
    fn balance_limits_and_monotonic() {
        for (w, h) in [(2560.0f32, 1440.0f32), (1920.0, 1080.0), (3840.0, 2160.0)] {
            let q = Q2::new(w, h);
            // t = 0: pure Q2 (edge x r, centre x1); t = 1: uniform x w/ws
            assert!(close(q.stretch_at(1.0, 0.0), q.r, 0.05) && close(q.stretch_at(w / 2.0, 0.0), 1.0, 0.01));
            assert!(close(q.stretch_at(1.0, 1.0), w / q.ws, 0.01) && close(q.stretch_at(w / 2.0, 1.0), w / q.ws, 0.01));
            // Balance 0.5: edge ~1.70x, center ~1.14x.
            let (e, c) = (q.stretch_at(1.0, 0.5), q.stretch_at(w / 2.0, 0.5));
            assert!(e > 1.65 && e < 1.75 && c > 1.12 && c < 1.16, "{}x{}: edge {} center {}", w, h, e, c);
            // default 0.25, between pure Q2 and 0.5: centre closer to 1:1, edges more stretched
            let (e2, c2) = (q.stretch_at(1.0, BALANCE_DEFAULT), q.stretch_at(w / 2.0, BALANCE_DEFAULT));
            assert!(e2 > e && e2 < q.r && c2 > 1.0 && c2 < c, "{}x{}: edge {} center {}", w, h, e2, c2);
            eprintln!("balance 0.25 {}x{}: edge {:.3} center {:.3}", w, h, e2, c2);
            // monotone, fixed ends
            let mut last = -1.0f32;
            let mut d = 0.0f32;
            while d <= w {
                let s = q.inv_bal(d, 0.5);
                assert!(s >= last - 1e-3, "not monotonic at {}", d);
                last = s;
                d += 3.3;
            }
            assert!(close(q.inv_bal(0.0, 0.5), 0.0, 1e-3) && close(q.inv_bal(w, 0.5), q.ws, 1e-2) && close(q.inv_bal(w / 2.0, 0.5), q.ws / 2.0, 1e-2));
        }
    }

    #[test]
    fn click_edges_band_ui_blocks_remap_and_clamp() {
        let m = ClickMap { w: 1920, h: 1080, crt_k: 0.0, q2: Some(QuadMode::FourThree), bal: 0.0, clamp_edge: true };
        let q = Q2::new(1920.0, 1080.0);
        // Golden inventory arrow in left sidebar (x 60..200 < x0 240) blocks remap.
        // point under the pointer (no teleport on the edge of the 4:3)
        let arrow = [[60.0f32, 780.0, 200.0, 900.0]];
        for x in [62, 100, 122, 160, 198] {
            let o = remap_click_full(&m, x, 823, &arrow);
            assert_eq!((o.ui, o.game, o.target), (Some(0), (x, 823), (x, 823)), "x={}", x);
        }
        // Right arrow in right sidebar behaves identically.
        let right = [[1720.0f32, 780.0, 1860.0, 900.0]];
        for x in [1722, 1790, 1858] {
            assert_eq!(remap_click_full(&m, x, 823, &right).game, (x, 823));
        }
        // outside the arrow: remap and point inside the 4:3
        let o = remap_click_full(&m, 122, 1000, &arrow);
        assert!(o.ui.is_none() && o.game.0 >= q.x0() as i32 && o.band == -1, "{:?}", o);
        // Icon inside 4:3 still blocks remap.
        let ui2 = [[1500.0f32, 950.0, 1600.0, 1040.0]];
        assert_eq!(remap_click_full(&m, 1550, 1000, &ui2).ui, Some(0));
        // edge estremo: the game receives the pixel estremo of the scene, INSIDE the 4:3 (x0 .. x0+ws-1)
        let (l, r) = (remap_click(&m, 0, 500, &[]).0, remap_click(&m, 1919, 500, &[]).0);
        assert!(l == q.x0() as i32 && r == (q.x0() + q.ws) as i32 - 1, "{} {}", l, r);
    }

    #[test]
    fn band_hover_and_click_go_to_scene_edge() {
        let m = ClickMap { w: 1920, h: 1080, crt_k: 0.0, q2: Some(QuadMode::FourThree), bal: 0.5, clamp_edge: true };
        let q = Q2::new(1920.0, 1080.0);
        let (l, r) = (q.x0() as i32, (q.x0() + q.ws) as i32 - 1);
        // Left/right sidebars map cleanly to scene edge for reliable exits.
        for x in [0, 47, 97, 160, 239] {
            assert_eq!(remap_click(&m, x, 517, &[]), (l, 517), "x={}", x);
        }
        for x in [1681, 1788, 1919] {
            assert_eq!(remap_click(&m, x, 517, &[]), (r, 517), "x={}", x);
        }
        // inside the 4:3 on screen: normal Q2 remap (not on the edge)
        let o = remap_click(&m, 400, 517, &[]);
        assert!(o.0 > l + 5 && o.0 < r, "{:?}", o);
        // UI sprite inside sidebar (inventory arrow): no clamp, stays under pointer.
        let arrow = [[60.0f32, 780.0, 200.0, 900.0]];
        assert_eq!(remap_click(&m, 122, 823, &arrow), (122, 823));
        // without wide_click_edges: as before (no forced edge)
        let o = remap_click(&ClickMap { clamp_edge: false, ..m }, 97, 517, &[]);
        assert!(o.0 > l, "{:?}", o);
        // Native 16:9: no sidebars.
        let n = ClickMap { q2: Some(QuadMode::Native), ..m };
        assert!(remap_click(&n, 97, 517, &[]).0 < 200);
        // exact extreme pixel (240 and 1679 at 1080p) and band flag; inside the 4:3 band = 0
        assert_eq!((l, r), (240, 1679));
        assert_eq!(remap_click_full(&m, 97, 517, &[]).band, -1);
        assert_eq!(remap_click_full(&m, 1788, 517, &[]).band, 1);
        assert_eq!(remap_click_full(&m, 400, 517, &[]).band, 0);
        assert_eq!(remap_click_full(&m, 122, 823, &arrow).band, 0);
        // generic: 2560x1440 (x0 = 320, ws = 1920) and 1280x720
        for (w, h) in [(2560.0f32, 1440.0f32), (1280.0, 720.0), (3440.0, 1440.0)] {
            let q = Q2::new(w, h);
            let mm = ClickMap { w: w as i32, h: h as i32, ..m };
            let (x0, x1) = (q.x0() as i32, (q.x0() + q.ws) as i32 - 1);
            assert_eq!(remap_click(&mm, 0, 300, &[]).0, x0, "{}x{} left", w, h);
            assert_eq!(remap_click(&mm, w as i32 - 1, 300, &[]).0, x1, "{}x{} right", w, h);
            assert_eq!(remap_click(&mm, x0 - 1, 300, &[]).0, x0);
            assert_eq!(remap_click(&mm, x1 + 1, 300, &[]).0, x1);
        }
        // the band does not change where the cursor is drawn: target = inverse CRT of the real pointer
        let mc = ClickMap { crt_k: 0.1, ..m };
        let o = remap_click_full(&mc, 97, 517, &[]);
        assert_eq!(o.game.0, 240);
        assert!((o.target.0 - 97).abs() < 20, "{:?}", o);
    }

    /// playable bands (default): in the former bands the game receives the stretched scene point that is visible, inside the
    /// Verifies playable sidebars: monotonic continuous mapping into 4:3 without edge clamping.
    #[test]
    fn bands_playable_default() {
        assert_eq!(WideParams::default().click_edges, 1, "default: playable sidebars");
        for (w, h) in [(1920.0f32, 1080.0f32), (2560.0, 1440.0), (1280.0, 720.0), (3440.0, 1440.0)] {
            let q = Q2::new(w, h);
            let (x0, x1) = (q.x0() as i32, (q.x0() + q.ws) as i32 - 1);
            for bal in [0.0f32, BALANCE_DEFAULT, 0.5, 1.0] {
                let m = ClickMap { w: w as i32, h: h as i32, crt_k: 0.0, q2: Some(QuadMode::FourThree), bal, clamp_edge: false };
                assert_eq!(remap_click(&m, 0, 300, &[]).0, x0, "{}x{} bal {} pixel 0", w, h, bal);
                assert_eq!(remap_click(&m, w as i32 - 1, 300, &[]).0, x1, "{}x{} bal {} last pixel", w, h, bal);
                let mut last = x0 - 1;
                let mut moved = 0;
                for x in 0..w as i32 {
                    let o = remap_click_full(&m, x, 300, &[]);
                    assert!(o.game.0 >= x0 && o.game.0 <= x1, "{}x{} bal {} x {} -> {:?}", w, h, bal, x, o);
                    assert!(o.game.0 >= last, "not monotonic at {}", x);
                    assert!(o.game.0 - last <= 2 || x == 0, "jump at x {} ({} -> {})", x, last, o.game.0);
                    if (x as f32) < q.x0() && o.game.0 > x0 + 1 {
                        moved += 1;
                    }
                    last = o.game.0;
                }
                // with bal < 1 the left band shows (and delivers) a slice of the scene, not a fixed point on the edge
                if bal < 0.99 {
                    assert!(moved > q.x0() as i32 / 2, "{}x{} bal {}: left band barely moved ({})", w, h, bal, moved);
                }
            }
        }
        // 1080p, balance 0.25: x 60 and 150 of the left band -> different points inside the 4:3, near the scene edge
        let m = ClickMap { w: 1920, h: 1080, crt_k: 0.0, q2: Some(QuadMode::FourThree), bal: BALANCE_DEFAULT, clamp_edge: false };
        let (a, b) = (remap_click_full(&m, 60, 700, &[]), remap_click_full(&m, 150, 700, &[]));
        assert!(a.band == -1 && b.band == -1 && a.game.0 > 240 && b.game.0 > a.game.0 + 10 && b.game.0 < 240 + 200, "{:?} {:?}", a, b);
        eprintln!("1080p bal 0.25: real 60 -> game {}, real 150 -> game {}", a.game.0, b.game.0);
        // inside the 4:3 band = 0; over a UI sprite in the band (golden arrow): point under the pointer (unchanged)
        assert_eq!(remap_click_full(&m, 960, 700, &[]).band, 0);
        let arrow = [[60.0f32, 780.0, 200.0, 900.0]];
        let o = remap_click_full(&m, 122, 823, &arrow);
        assert_eq!((o.game, o.ui, o.band), ((122, 823), Some(0), 0), "over UI sprite: no remap, no band");
        // fallback (wide_click_edges = false): extreme pixel as before
        let f = ClickMap { clamp_edge: true, ..m };
        assert_eq!((remap_click(&f, 60, 700, &[]).0, remap_click(&f, 1900, 700, &[]).0), (240, 1679));
        // Native: no band, near-identity at balance 1 (uniform stretch).
        let n = ClickMap { q2: Some(QuadMode::Native), bal: 1.0, ..m };
        for x in [0, 60, 150, 960, 1800, 1919] {
            let o = remap_click_full(&n, x, 500, &[]);
            assert!((o.game.0 - x).abs() <= 1 && o.band == 0, "native {} -> {:?}", x, o);
        }
    }

    /// Verifies cursor target continuity across sidebar/4:3 boundary without jumps.
    /// Cursor stays directly under the real hardware pointer.
    #[test]
    fn cursor_shift_from_game_point() {
        let m = ClickMap { w: 1920, h: 1080, crt_k: 0.10, q2: Some(QuadMode::FourThree), bal: BALANCE_DEFAULT, clamp_edge: false };
        let mut last: Option<(i32, i32)> = None;
        for x in (0..1920).step_by(7) {
            let o = remap_click_full(&m, x, 600, &[]);
            let (dx, dy) = cursor_shift(o.target, o.game);
            // the sprite drawn by the game at o.game, moved by (dx, dy), ends on the target (where the CRT shows the pointer)
            assert_eq!((o.game.0 + dx, o.game.1 + dy), o.target, "x {}", x);
            if let Some(p) = last {
                assert!((o.target.0 - p.0).abs() <= 12 && (o.target.1 - p.1).abs() <= 2, "target jumps at x {}: {:?} -> {:?}", x, p, o.target);
            }
            last = Some(o.target);
        }
        // without CRT: target = real pointer, offset = real - game (negative in the left band: the game is on the right)
        let m0 = ClickMap { crt_k: 0.0, ..m };
        let o = remap_click_full(&m0, 60, 700, &[]);
        assert_eq!(o.target, (60, 700));
        assert!(cursor_shift(o.target, o.game).0 < -150, "{:?}", o);
        // menu (no Q2) and without CRT: no shift
        let mm = ClickMap { crt_k: 0.0, q2: None, ..m };
        let o = remap_click_full(&mm, 500, 500, &[]);
        assert_eq!(cursor_shift(o.target, o.game), (0, 0));
        // Crosshair: 9th 96x96 texture in creation order.
        assert!(is_crosshair_order(9) && !is_crosshair_order(8) && !is_crosshair_order(10));
        // 640px scene column for logging.
        assert!((scene_col_640(QuadMode::FourThree, 240, 1920.0, 1080.0) - 0.22).abs() < 0.01);
        assert!((scene_col_640(QuadMode::FourThree, 1679, 1920.0, 1080.0) - 639.78).abs() < 0.01);
        assert!((scene_col_640(QuadMode::Native, 1919, 1920.0, 1080.0) - 639.83).abs() < 0.01);
    }

    #[test]
    fn latch_holds_ui_press_until_release() {
        // press on a UI sprite (clapperboard): the release, even if the sprite has disappeared (different game), goes to the same point
        let (l, g) = latch_step(None, 1, (365, 112), (328, 96), true);
        assert_eq!((l.is_some(), g), (true, (328, 96)));
        let (l2, g2) = latch_step(l, 2, (365, 112), (444, 96), false);
        assert_eq!((l2, g2), (None, (328, 96)));
        // Small jitter stays held; beyond radius drops hold into normal drag.
        let (l3, g3) = latch_step(l, 0, (370, 118), (449, 102), false);
        assert_eq!((l3.is_some(), g3), (true, (328, 96)));
        let (l4, g4) = latch_step(l, 2, (365 + LATCH_RADIUS + 1, 112), (500, 96), false);
        assert_eq!((l4, g4), (None, (500, 96)));
        // Press outside UI sprite (scene/sidebars): no hold, release follows remap.
        let (n, gn) = latch_step(None, 1, (97, 517), (240, 517), false);
        assert_eq!((n, gn), (None, (240, 517)));
        let (n2, gn2) = latch_step(n, 2, (97, 517), (240, 517), false);
        assert_eq!((n2, gn2), (None, (240, 517)));
        // New press outside sprite clears any lingering hold.
        let (n3, _) = latch_step(l, 1, (700, 500), (700, 500), false);
        assert_eq!(n3, None);
        // Without hold, motion passes through unchanged.
        assert_eq!(latch_step(None, 0, (10, 10), (20, 30), false), (None, (20, 30)));
    }

    #[test]
    fn cursor_texture_and_quad_rules() {
        // texture: only 96x96 (cursor); never the HUD icons of the log (113x105 clapperboard, 77x38, 100x87 inventory, 199x80, 48x48)
        assert!(is_cursor_texture(96, 96));
        for (a, b) in [(113, 105), (77, 38), (100, 87), (199, 80), (48, 48), (128, 64), (96, 95)] {
            assert!(!is_cursor_texture(a, b), "{}x{}", a, b);
        }
        // measurement: 96 px at 1080p (also the arrow with the tip on the edge), 128 px at 1440p; 200x200 no
        assert!(cursor_quad_size_ok([1563.0, 960.0, 1659.0, 1056.0], 1080.0));
        assert!(!cursor_quad_size_ok([800.0, 500.0, 1000.0, 700.0], 1080.0));
        assert!(cursor_quad_size_ok([1000.0, 700.0, 1128.0, 828.0], 1440.0));
        // the sprite is under the REAL pointer (log 13:41: f3783 rect 1433..1529 centred on 1481,590 with the game pointer at 1400)
        // -> recognised also far from the game pointer; offset = only the CRT correction
        assert!(cursor_quad_size_ok([1433.0, 542.0, 1529.0, 638.0], 1080.0));
        assert_eq!(cursor_shift((1481, 590), (1481, 590)), (0, 0));
        assert_eq!(cursor_shift((294, 79), (335, 97)), (-41, -18));
        // Cursor quad under real pointer is never a UI sprite; 113x105 clapperboard and 100x87 icon remain UI sprites.
        assert!(cursor_like_rect([1433.0, 542.0, 1529.0, 638.0], (1481.0, 590.0), 1080.0));
        assert!(!cursor_like_rect([280.0, 40.0, 393.0, 145.0], (330.0, 100.0), 1080.0));
        assert!(!cursor_like_rect([1570.0, 960.0, 1670.0, 1047.0], (1617.0, 1002.0), 1080.0));
        assert!(!cursor_like_rect([1433.0, 542.0, 1529.0, 638.0], (1300.0, 590.0), 1080.0));
    }

    #[test]
    fn static_sprite_becomes_hud_and_cursor_follows() {
        // Stationary HUD icon at (1611, 1008) while pointer moves -> becomes HUD after 3 moves.
        let c = (1611.0, 1008.0);
        let mut t = track_step(None, c, (1600.0, 1000.0));
        assert!(!t.hud);
        for i in 1..=3 {
            t = track_step(Some(t), c, (1600.0 + 10.0 * i as f32, 1000.0));
        }
        assert!(t.hud, "{:?}", t);
        // Stationary pointer changes nothing.
        let t2 = track_step(Some(t), c, (1630.0, 1002.0));
        assert_eq!(t2, t);
        // if then the sprite follows the pointer: new cursor
        let t3 = track_step(Some(t), (1700.0, 1010.0), (1700.0, 1010.0));
        assert!(!t3.hud && t3.still == 0);
        // a cursor that follows the pointer is never HUD (also with the tip on the edge)
        let mut t = track_step(None, (100.0, 100.0), (148.0, 100.0));
        for i in 1..=20 {
            t = track_step(Some(t), (100.0 + 12.0 * i as f32, 100.0), (148.0 + 12.0 * i as f32, 100.0));
            assert!(!t.hud);
        }
        // Single-frame lag is not enough to classify as HUD.
        let t = track_step(None, (300.0, 300.0), (300.0, 300.0));
        let t = track_step(Some(t), (300.0, 300.0), (320.0, 300.0));
        assert!(!t.hud && t.still == 1);
    }

    #[test]
    fn cursor_target_is_crt_source_not_real_pointer() {
        // with the CRT the cursor va drawn in the point source of the CRT (where the frame shows the pointer), not on the pointer true
        let m = ClickMap { w: 1920, h: 1080, crt_k: 0.10, q2: None, bal: 0.5, clamp_edge: true };
        let o = remap_click_full(&m, 30, 40, &[]);
        let (sx, sy) = crt_src(30.5, 40.5, 1920.0, 1080.0, 0.10);
        assert!((o.target.0 as f32 + 0.5 - sx.clamp(0.0, 1920.0)).abs() <= 1.0 && (o.target.1 as f32 + 0.5 - sy.clamp(0.0, 1080.0)).abs() <= 1.0, "{:?}", o);
        // in the menu (no Q2) game and target coincide: no cursor offset
        assert_eq!(o.game, o.target);
        // without CRT and with Q2: target = real pointer
        let m2 = ClickMap { crt_k: 0.0, q2: Some(QuadMode::FourThree), ..m };
        assert_eq!(remap_click_full(&m2, 100, 500, &[]).target, (100, 500));
    }

    #[test]
    fn screen_kinds_and_crt_rules() {
        assert_eq!(screen_kind(false, false, false), ScreenKind::Intro);
        assert_eq!(screen_kind(false, false, true), ScreenKind::Menu);
        assert_eq!(screen_kind(false, true, false), ScreenKind::Menu);
        assert_eq!(screen_kind(true, false, false), ScreenKind::Scene);
        let p = WideParams::default();
        assert!(crt_on_screen(&p, ScreenKind::Scene) && crt_on_screen(&p, ScreenKind::Menu) && !crt_on_screen(&p, ScreenKind::Intro));
        let p2 = WideParams { crt_menu: 0, crt_intro: 1, ..p };
        assert!(!crt_on_screen(&p2, ScreenKind::Menu) && crt_on_screen(&p2, ScreenKind::Intro));
        assert!(!crt_on_screen(&WideParams { crt: 0, ..p }, ScreenKind::Scene));
    }

    /// Fullscreen <-> windowed transitions (including GL context recreate) log cleanly without panicking.
    #[test]
    fn win_change_note_fullscreen_toggles() {
        let fs = WinState { win: 0x10, ctx: 0x20, w: 2560, h: 1440, flags: 0x1001 };
        let wi = WinState { win: 0x10, ctx: 0x20, w: 1920, h: 1080, flags: 0x20 };
        assert!(win_change_note(None, fs).unwrap().contains("FULL SCREEN"));
        assert_eq!(win_change_note(Some(fs), fs), None);
        let a = win_change_note(Some(fs), wi).unwrap();
        assert!(a.contains("full screen -> window") && a.contains("2560x1440 -> 1920x1080") && !a.contains("RECREATED"), "{}", a);
        let b = win_change_note(Some(wi), WinState { win: 0x11, ctx: 0x21, ..fs }).unwrap();
        assert!(b.contains("window -> full screen") && b.contains("SDL WINDOW RECREATED") && b.contains("GL CONTEXT RECREATED"), "{}", b);
        let mut cur = fs;
        for k in 0..50u32 {
            let next = if k % 2 == 0 { wi } else { fs };
            assert!(win_change_note(Some(cur), next).is_some());
            cur = next;
        }
        assert!(win_change_note(Some(wi), WinState { flags: 0x24, ..wi }).unwrap().contains("flag SDL"));
    }

    /// 3 fullscreen <-> windowed toggles trigger 6 Z-pass resets; focus-only or initial read does not.
    #[test]
    fn win_needs_zp_reset_cases() {
        let fs = WinState { win: 0x10, ctx: 0x20, w: 2560, h: 1440, flags: 0x1001 };
        let wi = WinState { win: 0x10, ctx: 0x20, w: 1920, h: 1080, flags: 0x20 };
        assert!(!win_needs_zp_reset(None, fs));
        assert!(!win_needs_zp_reset(Some(wi), WinState { flags: 0x220, ..wi }), "focus only: no reset");
        assert!(win_needs_zp_reset(Some(fs), WinState { w: 2560, h: 1440, flags: 0x20, ..wi }), "same size but no longer fullscreen");
        assert!(win_needs_zp_reset(Some(fs), WinState { ctx: 0x21, ..fs }));
        let mut cur = fs;
        let mut n = 0;
        for k in 0..6 {
            let next = if k % 2 == 0 { wi } else { fs };
            n += win_needs_zp_reset(Some(cur), next) as u32;
            cur = next;
        }
        assert_eq!(n, 6);
    }
}
