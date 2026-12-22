// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
//! Configuration `retrorbis_grim.toml` (subset: `key = value` lines, `#` comments). Our own code.


/// Default overlay text scale (`ui_scale` key, slider in F10, saved to TOML).
/// 0.69 keeps text crisp and legible at 1080p/1440p.
pub const UI_SCALE_DEFAULT: f32 = 0.69;
pub const UI_SCALE_MIN: f32 = 0.6;
pub const UI_SCALE_MAX: f32 = 1.5;
pub fn clamp_ui_scale(x: f32) -> f32 {
    if x.is_nan() {
        UI_SCALE_DEFAULT
    } else {
        x.clamp(UI_SCALE_MIN, UI_SCALE_MAX)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    /// false = the DLL fa only from proxy (no hook).
    pub enabled: bool,
    /// Logs opened files and large texture uploads.
    pub observe: bool,
    /// replaces the 640x480 backgrounds with the PNGs of the mod (requires a successful observation).
    pub hd_images: bool,
    /// if false, an exe with an unknown md5 = no hook.
    pub allow_unknown_exe: bool,
    /// Max log lines for 640x480 RGB565 background uploads.
    pub max_tex_log: u32,
    /// Max log lines for other large textures (non-640x480 backgrounds).
    pub max_other_tex_log: u32,
    /// Generates mipmaps for HD textures and uses trilinear filtering (2560 -> ~1440 without aliasing).
    pub hd_mipmaps: bool,
    /// If > 0, downscales PNGs to this height (preserving aspect via CPU Lanczos3) before upload; 0 = full size.
    pub hd_target_height: u32,
    /// Hooks modern GL functions (shaders, programs, FBOs, draws) and dumps shaders in dev-tools builds.
    pub gl_trace: bool,
    /// patch of the 565 `linear` background shader (manual bilinear at 640x480) when the texture is HD.
    pub hd_shader_fix: bool,
    /// Replaces the engine's nearest sampler object on HD texture units with a linear/trilinear sampler.
    pub hd_sampler_fix: bool,
    /// maximum lines for every frame capture.
    pub cap_lines: u32,
    /// Dear ImGui overlay toggled via `overlay_key`; when false, overlay code never runs.
    /// A/B hotkey: swaps live background between original 640x480 and HD in one frame (F1..F12, Ins...).
    pub ab_key: String,
    pub overlay: bool,
    /// Overlay toggle hotkey name (F1..F12, Ins, Home, End, ...); unknown names default to F10.
    pub overlay_key: String,
    /// post-process effects: master switch `fx` (default false = identity with the original) and `fx_*` keys.
    pub fx: crate::fx::FxParams,
    /// F10 overlay text scale (default 0.69; valid range 0.6..1.5).
    pub ui_scale: f32,
    /// overlay UI language, "en" (default) or "it"; logs are always in English.
    pub ui_language: String,
    /// F10 Debug category open (remembered across sessions, written when it changes)
    pub ui_debug_open: bool,
    /// F10 palette.: "calavera_cafe" (Calavera Café, default; legacy "muertos" maps here) or "noir" (Noir & Gold)
    pub ui_palette: String,
    /// F10 panel background opacity 0.40..1.00 (default 1.00 = opaque); not saved in presets
    pub ui_opacity: f32,
    /// global Transition Speed in ms for every dissolve (Look, Custom preset, Reset, Defaults, CRT On/Off, F12 MOD On/Off); 0..1000, default 500, 0 = Instant
    pub look_fade_ms: u32,
    /// show top-right pre-CRT RetrOrbis HUD menu toggle button (default true).
    pub ui_hud_button: bool,
    /// last user preset used by the "Custom" Look entry ("" = none)
    pub preset_last: String,
    /// a user preset is the active look ("Custom" selected at startup)
    pub preset_custom: bool,
    /// doors/elevators `.bm` multi-image in HD top the background HD (tables retrorbis_grim-anim*.tsv + PNG in the mod). false = as before.
    pub anim_hd: bool,
    /// movies `.snm` in HD from the video of the mod (table retrorbis_grim-snm.tsv + snmhd_*.mp4). false = as before.
    pub snm_hd: bool,
    /// Logs one line per unknown sequence MD5 outside tables (compressed frame verification).
    pub snm_log_all: bool,
    /// Dumps unrecognized 640x480 frames (max 48, 600 KB each) into `RetrOrbis\grim\dumps\snm\` (dev-tools only).
    pub snm_dump_unknown: bool,
    /// Depth/FBO/sampler/renderer/frame diagnostics. Default false (zero overhead when off).
    pub diag: bool,
    /// (fake 16:9): diagnostics of window/drawable/full screen, viewport and scissor, uniforms and uniform blocks (projection), background quad, SDL imports and mouse. Log only, no visual change
    pub diag_wide: bool,
    /// scene diagnostics for reflections/lights/particles: mask of the characters (R32F) and contact line,
    /// Logs engine light programs (`deferred_char_light_*`, PSConstants), GPU pass timings, and function keys.
    /// Requires diag = true (FBO and R32F tracked). Default false: without the key the DLL behaves as before.
    pub diag_scene: bool,
    /// HD-guided background depth filter (`z_quad_p` patch, `src/depthfix.rs`). Default true; false = stock engine Z.
    pub hd_depth: bool,
    /// Edge threshold T for `hd_depth` filter (2x2 .zbm cell range, 0..1). Default 0.012 (matches numpy twin).
    pub hd_depth_soglia: f32,
    /// Master widescreen 16:9 switch. When false, present shader, mouse remapping, and CRT/glass pass stay untouched.
    pub wide: bool,
    /// key that turns the `true fake` Q2 on/off on the fly (A/B). Default F9.
    pub wide_key: String,
    /// key of the single-frame capture (diag). Default F8 (F9 belongs to the wide_key key).
    pub capture_key: String,
    /// the cursor drawn by the game follows the real pointer also in the stretched quarters (heuristic on the cursor quad).
    pub wide_cursor_fix: bool,
    /// live parameters of the 16:9: Q2, CRT C2, glass (keys wide_*)
    pub wide_p: crate::wide::WideParams,
    /// PNG screenshot hotkey (saved under `RetrOrbis\grim\screenshots\`). Default F8.
    pub screenshot_key: String,
    /// Startup Welcome popup (dismissed automatically or via button; 'Do not show again' sets false).
    pub welcome_on_start: bool,
    /// category «Scene»: keys scenes, scene_reflect, scene_reflect_strength, scene_reflect_blur. Default all off.
    pub scene_p: crate::scene::SceneParams,
    /// Reflections toggle hotkey (F7).
    pub scene_key: String,
    /// key for all Scene effects together (F6)
    pub scene_all_key: String,
    /// Master mod on/off toggle hotkey (F12; also top checkbox in F10).
    pub master_key: String,
    /// teleport probe (src/teleport.rs) in the Debug category of F10. Default false: without the key
    /// Skips Lua.dll resolution and menu entry unless enabled (dev-tools probe only; never on in release packs).
    pub teleport_probe: bool,
    /// CRT on/off key (F5) and Degauss key (F4)
    pub crt_key: String,
    /// Degauss sound (synthesised by us) and volume 0..1
    pub degauss_sound: bool,
    pub degauss_volume: f32,
    /// Degauss also on the F12 dissolve (off by default)
    pub f12_degauss: bool,
    pub degauss_key: String,
    /// VSync (`wglSwapIntervalEXT(1)`) and high-precision frame pacer cap (FPS; 0 = uncapped, default 120).
    pub vsync: bool,
    pub frame_cap: u32,
    /// Top-right FPS counter (FPS + frame time ms, ~0.5 s EMA). Off by default; F10 checkbox saved to TOML.
    pub fps_counter: bool,
    /// effects on the movies in the list (Intro), fake 16:9 curve on the movie, movies in the list (.ogv names separated by commas)
    pub movie_fx: bool,
    pub movie_fx_wide: bool,
    /// which movies ("all" = all the .ogv, or names separated by commas) and which to exclude (not 4:3 pillarbox)
    pub movie_fx_movies: String,
    pub movie_fx_exclude: String,
    /// Enables test tools tab in F10 (movie list launcher). Dev-tools builds only.
    pub debug_tools: bool,
    /// debanding and CAS sharpening on the movies (both on by default), CAS strength 0..1
    pub movie_deband: bool,
    pub movie_cas: bool,
    pub movie_cas_strength: f32,
    /// Movie deband strength slider (0.5..2.0, default 1.0).
    pub movie_deband_strength: f32,
    /// CAS sharpening on the game scene (present quad), checkbox "Game sharpening (CAS)" (default on)
    /// and slider "Game sharpness" 0..2 (default 0.5). With game_cas = false at startup the present shader stays the one.
    pub game_cas: bool,
    pub game_cas_strength: f32,
    /// (diagnostic): log every .mat / .mcb request (name, room, source, uploaded size), once per material per room
    pub log_materials: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config { enabled: true, observe: true, hd_images: false, allow_unknown_exe: false, max_tex_log: 5000, max_other_tex_log: 150, hd_mipmaps: true, hd_target_height: 0, gl_trace: true, hd_shader_fix: true, hd_sampler_fix: true, cap_lines: 1500, ab_key: "F11".to_string(), overlay: true, overlay_key: "F10".to_string(), fx: crate::fx::FxParams::default(), ui_scale: UI_SCALE_DEFAULT, ui_language: "en".to_string(), anim_hd: true, snm_hd: true, snm_log_all: true, snm_dump_unknown: true, diag: false, diag_wide: false, diag_scene: false, hd_depth: true, hd_depth_soglia: crate::depthfix::T_EDGE, wide: false, wide_key: "F9".to_string(), capture_key: "F8".to_string(), wide_cursor_fix: true, wide_p: crate::wide::WideParams::default(), screenshot_key: "F8".to_string(), welcome_on_start: true, scene_p: crate::scene::SceneParams::default(), scene_key: "F7".to_string(), scene_all_key: "F6".to_string(), master_key: "F12".to_string(), teleport_probe: false, crt_key: "F5".to_string(), degauss_key: "F4".to_string(), vsync: true, frame_cap: 120, degauss_sound: true, degauss_volume: 0.6, f12_degauss: false, fps_counter: false, movie_fx: true, movie_fx_wide: true, movie_fx_movies: "all".to_string(), movie_fx_exclude: crate::moviefx::DEFAULT_EXCLUDE.to_string(), debug_tools: true, movie_deband: true, movie_cas: true, movie_cas_strength: crate::moviefx::CAS_STRENGTH_DEFAULT, movie_deband_strength: crate::moviefx::DB_STRENGTH_DEFAULT, game_cas: true, game_cas_strength: crate::moviefx::GAME_CAS_STRENGTH_DEFAULT, log_materials: true, ui_debug_open: false, ui_palette: "calavera_royale".to_string(), ui_opacity: 1.0, preset_last: String::new(), preset_custom: false, look_fade_ms: 500, ui_hud_button: true }
    }
}

pub(crate) fn parse_bool(v: &str) -> Option<bool> {
    match v.to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" | "on" => Some(true),
        "false" | "0" | "no" | "off" => Some(false),
        _ => None,
    }
}

impl Config {
    pub fn parse(text: &str) -> (Config, Vec<String>) {
        let mut c = Config::default();
        let mut warn = Vec::new();
        for (n, line) in text.lines().enumerate() {
            let line = line.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                warn.push(format!("line {}: missing '='", n + 1));
                continue;
            };
            let (k, v) = (k.trim(), v.trim().trim_matches('"'));
            match k {
                "enabled" => c.enabled = parse_bool(v).unwrap_or(c.enabled),
                "observe" => c.observe = parse_bool(v).unwrap_or(c.observe),
                "hd_images" => c.hd_images = parse_bool(v).unwrap_or(c.hd_images),
                "allow_unknown_exe" => c.allow_unknown_exe = parse_bool(v).unwrap_or(c.allow_unknown_exe),
                "gl_trace" => c.gl_trace = parse_bool(v).unwrap_or(c.gl_trace),
                "hd_shader_fix" => c.hd_shader_fix = parse_bool(v).unwrap_or(c.hd_shader_fix),
                "hd_sampler_fix" => c.hd_sampler_fix = parse_bool(v).unwrap_or(c.hd_sampler_fix),
                "hd_anim_patch" | "hd_anim_max_area" => {
                    warn.push(format!("line {}: key '{}' ignored (the animation patch was removed)", n + 1, k));
                }
                "ab_key" => {
                    if crate::overlay::is_valid_key(v) {
                        c.ab_key = v.to_string();
                    } else {
                        warn.push(format!("line {}: ab_key '{}' unknown, keeping {}", n + 1, v, c.ab_key));
                    }
                }
                "overlay" => c.overlay = parse_bool(v).unwrap_or(c.overlay),
                "anim_hd" => c.anim_hd = parse_bool(v).unwrap_or(c.anim_hd),
                "snm_hd" => c.snm_hd = parse_bool(v).unwrap_or(c.snm_hd),
                "snm_log_all" => c.snm_log_all = parse_bool(v).unwrap_or(c.snm_log_all),
                "snm_dump_unknown" => c.snm_dump_unknown = parse_bool(v).unwrap_or(c.snm_dump_unknown),
                "diag" => c.diag = parse_bool(v).unwrap_or(c.diag),
                "diag_wide" => c.diag_wide = parse_bool(v).unwrap_or(c.diag_wide),
                "diag_scene" => c.diag_scene = parse_bool(v).unwrap_or(c.diag_scene),
                "teleport_probe" => c.teleport_probe = parse_bool(v).unwrap_or(c.teleport_probe),
                "ui_language" => match v.to_ascii_lowercase().as_str() {
                    "en" | "english" => c.ui_language = "en".to_string(),
                    "it" | "italian" | "italiano" => c.ui_language = "it".to_string(),
                    _ => warn.push(format!("line {}: ui_language '{}' unknown (en or it), keeping {}", n + 1, v, c.ui_language)),
                },
                "ui_scale" => match v.parse::<f32>() {
                    Ok(x) if x.is_finite() => {
                        c.ui_scale = clamp_ui_scale(x);
                        if clamp_ui_scale(x) != x {
                            warn.push(format!("line {}: ui_scale {} outside {}..{}, clamped to {}", n + 1, v, UI_SCALE_MIN, UI_SCALE_MAX, c.ui_scale));
                        }
                    }
                    _ => warn.push(format!("line {}: ui_scale '{}' is not a number, keeping {}", n + 1, v, c.ui_scale)),
                },
                "hd_depth" => c.hd_depth = parse_bool(v).unwrap_or(c.hd_depth),
                "hd_depth_soglia" => match v.parse::<f32>() {
                    Ok(x) if (0.0005..=0.5).contains(&x) => c.hd_depth_soglia = x,
                    _ => warn.push(format!("line {}: hd_depth_soglia '{}' outside 0.0005..0.5, keeping {}", n + 1, v, c.hd_depth_soglia)),
                },
                "overlay_key" => {
                    if crate::overlay::is_valid_key(v) {
                        c.overlay_key = v.to_string();
                    } else {
                        warn.push(format!("line {}: overlay_key '{}' unknown, keeping {}", n + 1, v, c.overlay_key));
                    }
                }
                "wide" => c.wide = parse_bool(v).unwrap_or(c.wide),
                "wide_cursor_fix" => c.wide_cursor_fix = parse_bool(v).unwrap_or(c.wide_cursor_fix),
                "wide_key" => {
                    if crate::overlay::is_valid_key(v) {
                        c.wide_key = v.to_string();
                    } else {
                        warn.push(format!("line {}: wide_key '{}' unknown, keeping {}", n + 1, v, c.wide_key));
                    }
                }
                "welcome_on_start" => c.welcome_on_start = parse_bool(v).unwrap_or(c.welcome_on_start),
                "ui_debug_open" => c.ui_debug_open = parse_bool(v).unwrap_or(c.ui_debug_open),
                "ui_palette" => match v.to_ascii_lowercase().as_str() {
                    "noir" | "noir_gold" | "gold" => c.ui_palette = "noir".to_string(),
                    // Calavera Café replaces Muertos (legacy value kept as an alias)
                    "calavera_cafe" | "calavera" | "calavera cafe" | "calavera café" | "muertos" => c.ui_palette = "calavera_cafe".to_string(),
                    // third theme Calavera Café Royale (new default)
                    "calavera_royale" | "calavera_cafe_royale" | "royale" | "calavera royale" | "calavera café royale" | "calavera cafe royale" => c.ui_palette = "calavera_royale".to_string(),
                    _ => warn.push(format!("line {}: ui_palette '{}' unknown (calavera_royale, calavera_cafe or noir), keeping {}", n + 1, v, c.ui_palette)),
                },
                "ui_opacity" => match v.parse::<f32>() {
                    Ok(x) if x.is_finite() => c.ui_opacity = clamp_opacity(x),
                    _ => warn.push(format!("line {}: ui_opacity '{}' is not a number (0.40..1.00), keeping {:.2}", n + 1, v, c.ui_opacity)),
                },
                "preset_last" => {
                    if v.is_empty() || crate::presets::validate_name(v).is_ok() {
                        c.preset_last = v.trim().to_string();
                    } else {
                        warn.push(format!("line {}: preset_last '{}' is not a valid preset name, ignored", n + 1, v));
                    }
                }
                "preset_custom" => c.preset_custom = parse_bool(v).unwrap_or(c.preset_custom),
                "look_fade_ms" => match v.parse::<i64>() {   // Transition Speed, clamped to 0..=1000
                    Ok(x) => c.look_fade_ms = x.clamp(0, 1000) as u32,
                    Err(_) => warn.push(format!("line {}: look_fade_ms '{}' is not a whole number (0..1000), keeping {}", n + 1, v, c.look_fade_ms)),
                },
                "ui_hud_button" => match parse_bool(v) {
                    Some(b) => c.ui_hud_button = b,
                    None => warn.push(format!("line {}: ui_hud_button '{}' is not true/false, keeping {}", n + 1, v, c.ui_hud_button)),
                },
                "screenshot_key" => {
                    if crate::overlay::key_vk(v).is_some() || v.eq_ignore_ascii_case("none") {
                        c.screenshot_key = v.to_string();
                    } else {
                        warn.push(format!("line {}: screenshot_key '{}' unknown, keeping {}", n + 1, v, c.screenshot_key));
                    }
                }
                "capture_key" => {
                    if crate::overlay::key_vk(v).is_some() || v.eq_ignore_ascii_case("none") {
                        c.capture_key = v.to_string();
                    } else {
                        warn.push(format!("line {}: capture_key '{}' unknown, keeping {}", n + 1, v, c.capture_key));
                    }
                }
                "cap_lines" => c.cap_lines = v.parse().unwrap_or(c.cap_lines),
                "hd_mipmaps" => c.hd_mipmaps = parse_bool(v).unwrap_or(c.hd_mipmaps),
                "hd_target_height" => c.hd_target_height = v.parse().unwrap_or(c.hd_target_height),
                "max_other_tex_log" => c.max_other_tex_log = v.parse().unwrap_or(c.max_other_tex_log),
                "max_tex_log" => c.max_tex_log = v.parse().unwrap_or(c.max_tex_log),
                "crt_key" | "degauss_key" => {
                    if crate::overlay::is_valid_key(v) {
                        if k == "crt_key" { c.crt_key = v.to_string(); } else { c.degauss_key = v.to_string(); }
                    } else {
                        warn.push(format!("line {}: {} '{}' unknown", n + 1, k, v));
                    }
                }
                "vsync" => c.vsync = parse_bool(v).unwrap_or(c.vsync),
                "degauss_sound" => c.degauss_sound = parse_bool(v).unwrap_or(c.degauss_sound),
                "f12_degauss" => c.f12_degauss = parse_bool(v).unwrap_or(c.f12_degauss),
                "degauss_volume" => match v.parse::<f32>() {
                    Ok(x) if x.is_finite() && (0.0..=1.0).contains(&x) => c.degauss_volume = x,
                    _ => warn.push(format!("line {}: degauss_volume '{}' not valid (0..1), keeping {}", n + 1, v, c.degauss_volume)),
                },
                "fps_counter" => c.fps_counter = parse_bool(v).unwrap_or(c.fps_counter),
                "movie_fx" => c.movie_fx = parse_bool(v).unwrap_or(c.movie_fx),
                "movie_fx_wide" => c.movie_fx_wide = parse_bool(v).unwrap_or(c.movie_fx_wide),
                "debug_tools" => c.debug_tools = parse_bool(v).unwrap_or(c.debug_tools),
                "movie_deband" => c.movie_deband = parse_bool(v).unwrap_or(c.movie_deband),
                "movie_cas" => c.movie_cas = parse_bool(v).unwrap_or(c.movie_cas),
                "movie_cas_strength" => match v.parse::<f32>() {
                    Ok(x) if x.is_finite() && (0.0..=crate::moviefx::CAS_STRENGTH_MAX).contains(&x) => c.movie_cas_strength = x,
                    _ => warn.push(format!("line {}: movie_cas_strength '{}' not valid (0..2), keeping {}", n + 1, v, c.movie_cas_strength)),
                },
                "game_cas" => c.game_cas = parse_bool(v).unwrap_or(c.game_cas),
                "log_materials" => c.log_materials = parse_bool(v).unwrap_or(c.log_materials),
                "game_cas_strength" => match v.parse::<f32>() {
                    Ok(x) if x.is_finite() && (0.0..=crate::moviefx::GAME_CAS_STRENGTH_MAX).contains(&x) => c.game_cas_strength = x,
                    _ => warn.push(format!("line {}: game_cas_strength '{}' is not valid (0..2), keeping {}", n + 1, v, c.game_cas_strength)),
                },
                "movie_deband_strength" => match v.parse::<f32>() {
                    Ok(x) if x.is_finite() && (crate::moviefx::DB_STRENGTH_MIN..=crate::moviefx::DB_STRENGTH_MAX).contains(&x) => c.movie_deband_strength = x,
                    _ => warn.push(format!("line {}: movie_deband_strength '{}' not valid (0.5..2), keeping {}", n + 1, v, c.movie_deband_strength)),
                },
                "movie_fx_movies" => {
                    if crate::moviefx::movies_valid(v) {
                        c.movie_fx_movies = v.trim().to_string();
                    } else {
                        warn.push(format!("line {}: movie_fx_movies '{}' not valid (\"all\" or comma-separated .ogv names), keeping {}", n + 1, v, c.movie_fx_movies));
                    }
                }
                "movie_fx_exclude" => {
                    if crate::moviefx::exclude_valid(v) {
                        c.movie_fx_exclude = v.trim().to_string();
                    } else {
                        warn.push(format!("line {}: movie_fx_exclude '{}' not valid (empty or comma-separated .ogv names), keeping {}", n + 1, v, c.movie_fx_exclude));
                    }
                }
                // Legacy `movie_fx_only` replaced by `movie_fx_movies` / `movie_fx_exclude`: ignore with warning.
                "movie_fx_only" => warn.push(format!("line {}: movie_fx_only is obsolete (ignored): use movie_fx_movies and movie_fx_exclude", n + 1)),
                "frame_cap" => match v.parse::<u32>() {
                    Ok(x) if x == 0 || (30..=500).contains(&x) => c.frame_cap = x,
                    _ => warn.push(format!("line {}: frame_cap '{}' not valid (0 = unlimited, 30..500), keeping {}", n + 1, v, c.frame_cap)),
                },
                "scene_all_key" | "master_key" => {
                    if crate::overlay::is_valid_key(v) {
                        if k == "master_key" { c.master_key = v.to_string(); } else { c.scene_all_key = v.to_string(); }
                    } else {
                        warn.push(format!("line {}: {} '{}' unknown, keeping {}", n + 1, k, v, if k == "master_key" { &c.master_key } else { &c.scene_all_key }));
                    }
                }
                "scene_key" => {
                    if crate::overlay::is_valid_key(v) {
                        c.scene_key = v.to_string();
                    } else {
                        warn.push(format!("line {}: scene_key '{}' unknown, keeping {}", n + 1, v, c.scene_key));
                    }
                }
                _ if k == "scene" || k.starts_with("scene_") => match c.scene_p.set_key(k, v) {
                    Ok(true) => {
                        if let Some(m) = crate::scene::range_warning(k, v) {
                            warn.push(format!("line {}: {}", n + 1, m));
                        }
                    }
                    Ok(false) => warn.push(format!("line {}: unknown key '{}'", n + 1, k)),
                    Err(e) => warn.push(format!("line {}: {}: {}, keeping the previous value", n + 1, k, e)),
                },
                _ if k.starts_with("wide_") => match c.wide_p.set_key(k, v) {
                    Ok(true) => {}
                    Ok(false) => warn.push(format!("line {}: unknown key '{}'", n + 1, k)),
                    Err(e) => warn.push(format!("line {}: {}: {}, keeping the previous value", n + 1, k, e)),
                },
                _ => match c.fx.set_key(k, v) {
                    Ok(true) => {
                        // Out-of-range value: clamped to valid bounds with warning.
                        if let Some(m) = crate::fx::range_warning(k, v) {
                            warn.push(format!("line {}: {}", n + 1, m));
                        }
                    }
                    Ok(false) => warn.push(format!("line {}: unknown key '{}'", n + 1, k)),
                    Err(e) => warn.push(format!("line {}: {}: {}, keeping the previous value", n + 1, k, e)),
                },
            }
        }
        (c, warn)
    }
}

/// Normalizes F10 FPS cap slider: 0 = uncapped, 1..29 -> 30, > 500 -> 500.
impl Config {
    /// Applies optional keybind overrides from RetrOrbis\grim\config\keybinds.toml.
    /// Accepts flat key = "value" lines and ignores optional [section] headers, comments,
    /// blank lines, and non-keybind keys. Returns (applied_count, warnings).
    pub fn apply_keybinds(&mut self, text: &str) -> (usize, Vec<String>) {
        let mut applied = 0usize;
        let mut warns = Vec::new();
        for (i, raw) in text.lines().enumerate() {
            let line = raw.split('#').next().unwrap_or("").trim();
            if line.is_empty() || (line.starts_with('[') && line.ends_with(']')) {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let key = k.trim();
            let val = v.trim().trim_matches('"').trim_matches('\'').trim();
            let slot: Option<&mut String> = match key {
                "degauss_key" => Some(&mut self.degauss_key),
                "crt_key" => Some(&mut self.crt_key),
                "scene_all_key" => Some(&mut self.scene_all_key),
                "scene_key" => Some(&mut self.scene_key),
                "screenshot_key" => Some(&mut self.screenshot_key),
                "wide_key" => Some(&mut self.wide_key),
                "overlay_key" => Some(&mut self.overlay_key),
                "ab_key" => Some(&mut self.ab_key),
                "master_key" => Some(&mut self.master_key),
                "capture_key" => Some(&mut self.capture_key),
                _ => None,
            };
            if let Some(target) = slot {
                if crate::overlay::is_valid_key(val) {
                    *target = val.to_string();
                    applied += 1;
                } else {
                    warns.push(format!("keybinds.toml line {}: invalid {} '{}'", i + 1, key, val));
                }
            }
        }
        (applied, warns)
    }
}

pub fn frame_cap_from_slider(v: i32) -> u32 {
    if v <= 0 { 0 } else { (v as u32).clamp(30, 500) }
}
/// Quantizes Degauss volume to 0.05 steps (0..1): at most 21 distinct cached WAVs in memory.
pub fn volume_step(v: f32) -> f32 {
    if !v.is_finite() { return 0.6; }
    (v.clamp(0.0, 1.0) * 20.0).round() / 20.0
}
/// keys saved by `Saves in the toml` for the new sliders (+ f12_degauss, not saved before)
pub fn pacing_save_pairs(cap: u32, vol: f32, f12: bool) -> Vec<(&'static str, String)> {
    vec![("frame_cap", cap.to_string()), ("degauss_volume", format!("{:.2}", volume_step(vol))), ("f12_degauss", f12.to_string())]
}

/// keys saved by `Saves in the toml` for the effects on the movies
pub fn movie_fx_save_pairs(on: bool, wide: bool, movies: &str, exclude: &str) -> Vec<(&'static str, String)> {
    vec![
        ("movie_fx", on.to_string()),
        ("movie_fx_wide", wide.to_string()),
        ("movie_fx_movies", format!("\"{}\"", if movies.is_empty() { "all" } else { movies })),
        ("movie_fx_exclude", format!("\"{}\"", exclude)),
    ]
}

/// keys saved by "Saves in the toml" for the game CAS sharpening
/// overlay UI language code for RetrOrbisOvl.ui_lang (0 = English, 1 = Italian) from the toml value.
pub fn ui_lang_code(name: &str) -> u32 {
    if name.eq_ignore_ascii_case("it") { 1 } else { 0 }
}

/// toml value of the overlay UI language from RetrOrbisOvl.ui_lang.
pub fn ui_lang_name(code: u32) -> &'static str {
    if code == 1 { "it" } else { "en" }
}

/// palette code for RetrOrbisOvl.ui_palette from the toml value: 0 = Noir & Gold, 1 = Calavera Café.
/// 2 = Calavera Café Royale (default; any other value maps to it too).
pub fn palette_code(name: &str) -> u32 {
    if name.eq_ignore_ascii_case("noir") {
        0
    } else if ["calavera_cafe", "calavera", "muertos"].iter().any(|a| name.eq_ignore_ascii_case(a)) {
        1
    } else {
        2
    }
}

/// toml value of the palette from RetrOrbisOvl.ui_palette.
pub fn palette_name(code: u32) -> &'static str {
    match code {
        0 => "noir",
        1 => "calavera_cafe",
        _ => "calavera_royale",
    }
}

/// Degauss OSD timing in ms: fully visible until 1150 ms, smooth fade-out until 1500 ms, then gone.
pub const DEGAUSS_OSD_HOLD_MS: u32 = 1850;   // bar full at 1500 ms, hold at 100% until 1850 ms
pub const DEGAUSS_OSD_TOTAL_MS: u32 = 2200;  // fade out 1850 -> 2200 ms

/// alpha 1..0 of the Degauss OSD, age in ms since the Degauss (0 = hidden).
pub fn degauss_osd_alpha(age_ms: u32) -> f32 {
    if age_ms < DEGAUSS_OSD_HOLD_MS {
        1.0
    } else if age_ms < DEGAUSS_OSD_TOTAL_MS {
        1.0 - (age_ms - DEGAUSS_OSD_HOLD_MS) as f32 / (DEGAUSS_OSD_TOTAL_MS - DEGAUSS_OSD_HOLD_MS) as f32
    } else {
        0.0
    }
}

/// easter egg: "Deeds of the Dead" title variant. Always on 2 November (local date), otherwise about 1 open in 20
/// (roll 0..19 gives the variant when it is 0).
pub fn deeds_title(month: u32, day: u32, roll: u32) -> bool {
    (month == 11 && day == 2) || roll % 20 == 0
}

/// easter egg: the secret F10 Search code "rubacava" (case-insensitive, surrounding spaces ignored).
pub fn secret_code_match(query: &str) -> bool {
    query.trim().eq_ignore_ascii_case("rubacava")
}

/// discreet startup line written to retrorbis-grim-loader.log (English only).
pub const HIDDEN_LOG_LINE: &str = "department of death: number nine ticket validated — enjoy the afterlife in HD";

/// F10 panel opacity limits (40%..100%); NaN or out of range values are clamped (NaN = opaque).
pub fn clamp_opacity(x: f32) -> f32 {
    if x.is_finite() { x.clamp(0.40, 1.00) } else { 1.00 }
}

/// keys written by "Save to TOML" for the palette, the panel opacity and the active Custom look.
pub fn ui_look_save_pairs(palette: u32, opacity: f32, custom: bool) -> Vec<(&'static str, String)> {
    vec![("ui_palette", format!("\"{}\"", palette_name(palette))), ("ui_opacity", format!("{:.2}", clamp_opacity(opacity))), ("preset_custom", custom.to_string())]
}

/// key written by "Save to TOML" for the global Transition Speed (look_fade_ms, 0..1000).
pub fn look_fade_save_pairs(ms: u32) -> Vec<(&'static str, String)> {
    vec![("look_fade_ms", ms.min(1000).to_string())]
}

/// key written by "Save to TOML" for the top-right HUD menu toggle button.
pub fn hud_button_save_pairs(hud_button: bool) -> Vec<(&'static str, String)> {
    vec![("ui_hud_button", hud_button.to_string())]
}

/// recognizes secret F10 search codes (case-insensitive, surrounding spaces ignored).
pub fn secret_code_name(query: &str) -> Option<&'static str> {
    match query.trim().to_ascii_lowercase().as_str() {
        "rubacava" => Some("rubacava"),
        "number9" => Some("number9"),
        "glottis" => Some("glottis"),
        "sproutella" => Some("sproutella"),
        "deeds" | "el marrow" => Some("deeds"),
        "1998" => Some("1998"),
        "retrorbis" | "geekube" => Some("retrorbis"),
        "playtime" | "played" | "/played" => Some("playtime"),
        "calavera" => Some("calavera"),
        "bluecasket" => Some("bluecasket"),
        "bonewagon" => Some("bonewagon"),
        "meche" | "mercedes" => Some("meche"),
        "scythe" => Some("scythe"),
        _ => None,
    }
}

/// key written by "Save to toml" for the overlay UI language.
pub fn ui_language_save_pairs(code: u32) -> Vec<(&'static str, String)> {
    vec![("ui_language", format!("\"{}\"", ui_lang_name(code)))]
}

pub fn game_cas_save_pairs(on: bool, strength: f32) -> Vec<(&'static str, String)> {
    vec![("game_cas", on.to_string()), ("game_cas_strength", format!("{:.2}", crate::moviefx::game_cas_clamp(strength)))]
}

/// keys saved by "Saves in the toml" for the movie debanding / CAS sharpening
/// also movie_deband_strength; CAS strength range 0..2
pub fn movie_post_save_pairs(deband: bool, cas: bool, strength: f32, deband_strength: f32) -> Vec<(&'static str, String)> {
    vec![("movie_deband", deband.to_string()), ("movie_cas", cas.to_string()), ("movie_cas_strength", format!("{:.2}", strength.clamp(0.0, crate::moviefx::CAS_STRENGTH_MAX))),
         ("movie_deband_strength", format!("{:.2}", deband_strength.clamp(crate::moviefx::DB_STRENGTH_MIN, crate::moviefx::DB_STRENGTH_MAX)))]
}

/// key saved from «Saves in the toml» for the counter FPS
pub fn r4afix_save_pairs(fps_counter: bool) -> Vec<(&'static str, String)> {
    vec![("fps_counter", fps_counter.to_string())]
}

#[cfg(test)]
mod ui_debug_tests {
    use super::*;
    #[test]
    fn ui_debug_open_key() {
        assert!(!Config::default().ui_debug_open);
        let (c, w) = Config::parse("ui_debug_open = true\n");
        assert!(c.ui_debug_open && w.is_empty(), "{:?}", w);
        let out = crate::overlay::save_keys("ui_debug_open = false  # Debug open\nfx = true\n", &[("ui_debug_open", true)]);
        assert_eq!(out, "ui_debug_open = true # Debug open\nfx = true\n");
        assert!(Config::parse(&out).0.ui_debug_open);
        println!("ui_debug_open key parsed and saved in place");
    }

    #[test]
    fn reference_toml_parses() {
        // The reference retrorbis_grim.toml of the pack (path in RETRORBIS_REF_TOML, set by the build script; skipped when unset).
        let Ok(path) = std::env::var("RETRORBIS_REF_TOML") else {
            println!("RETRORBIS_REF_TOML not set, reference toml check skipped");
            return;
        };
        let text = std::fs::read_to_string(&path).expect("reference toml");
        let (c, w) = Config::parse(&text);
        assert!(w.is_empty(), "reference toml warnings: {:?}", w);
        assert!(!c.debug_tools && !c.teleport_probe && !c.diag && !c.diag_scene && !c.snm_log_all && !c.snm_dump_unknown && !c.log_materials && !c.ui_debug_open);
        assert!(c.welcome_on_start && c.ui_language == "en" && c.fx.master != 0 && c.wide);
        // "Save to TOML" on the reference file changes values in place: same line count, same order of keys
        let out = crate::overlay::save_keys(&text, &[("debug_tools", true), ("ui_debug_open", true)]);
        assert_eq!(out.lines().count(), text.lines().count());
        let keys = |s: &str| s.lines().filter(|l| !l.starts_with('#') && l.contains('=')).map(|l| l.split('=').next().unwrap().trim().to_string()).collect::<Vec<_>>();
        assert_eq!(keys(&out), keys(&text));
        println!("reference toml parsed with 0 warnings ({} lines), saved in place", text.lines().count());
    }
}

#[cfg(test)]
mod ui_language_tests {
    use super::*;

    #[test]
    fn ui_language_key() {
        let (c, w) = Config::parse("");
        assert_eq!((c.ui_language.as_str(), w.len()), ("en", 0));
        let (c, w) = Config::parse("ui_language = \"it\"\n");
        assert_eq!((c.ui_language.as_str(), w.len()), ("it", 0));
        assert_eq!(ui_lang_code(&c.ui_language), 1);
        let (c, w) = Config::parse("ui_language = \"fr\"\n");
        assert!(c.ui_language == "en" && w.len() == 1 && w[0].contains("ui_language"), "{:?}", w);
        let out = crate::overlay::save_kv("ui_language = \"en\"  # EN or IT\n", &ui_language_save_pairs(1));
        assert!(out.contains("ui_language = \"it\"") && out.contains("# EN or IT"), "{}", out);
        assert_eq!(Config::parse(&out).0.ui_language, "it");
        assert_eq!((ui_lang_name(0), ui_lang_name(1), ui_lang_code("EN")), ("en", "it", 0));
    }
}

#[cfg(test)]
mod scene_cfg_tests {
    use super::Config;
    #[test]
    fn f6_f12_keys() {
        let (c, w) = Config::parse("");
        assert!(c.scene_all_key == "F6" && c.master_key == "F12" && w.is_empty());
        let (c, w) = Config::parse("scene_all_key = F5
master_key = F12
");
        assert!(c.scene_all_key == "F5" && c.master_key == "F12" && w.is_empty(), "{:?}", w);
        let (c, w) = Config::parse("scene_all_key = F99
master_key = boh
");
        assert!(c.scene_all_key == "F6" && c.master_key == "F12" && w.len() == 2 && c.scene_p.master == 0, "{:?}", w);
        assert_eq!((crate::overlay::key_vk("F6"), crate::overlay::key_vk("F12")), (Some(0x75), Some(0x7B)));
    }

    #[test]
    fn scene_keys_default_off_and_roundtrip() {
        let (c, w) = Config::parse("");
        assert!(!c.scene_p.reflect_active() && c.scene_key == "F7" && w.is_empty(), "no keys: scene off");
        let (c, w) = Config::parse("scene = true\nscene_reflect = true\nscene_reflect_strength = 0.5\nscene_reflect_blur = 5\nscene_key = F6\n");
        assert!(c.scene_p.reflect_active() && c.scene_p.strength == 0.5 && c.scene_p.blur == 2.0 && c.scene_key == "F6");
        assert!(w.len() == 1 && w[0].contains("scene_reflect_blur"), "{:?}", w);
        let (c, w) = Config::parse("scene_key = F99\nscene_bogus = 1\nscene = forse\n");
        assert_eq!((c.scene_key.as_str(), w.len(), c.scene_p.master), ("F7", 3, 0), "{:?}", w);
        let out = crate::overlay::save_kv("scene = false\n", &crate::scene::SceneParams { master: 1, reflect: 1, strength: 0.7, blur: 1.3, glow: 1, glow_strength: 0.8, probe: 1, probe_strength: 1.5, flicker: 1, flicker_strength: 0.5, occl: 0, occl_eps: crate::scene::OCCL_EPS, particles: 1, particles_strength: 1.25, rays: 1, rays_strength: 0.9, ..crate::scene::SceneParams::default() }.toml_pairs());
        let (c, w) = Config::parse(&out);
        assert!(w.is_empty() && c.scene_p == crate::scene::SceneParams { master: 1, reflect: 1, strength: 0.7, blur: 1.3, glow: 1, glow_strength: 0.8, probe: 1, probe_strength: 1.5, flicker: 1, flicker_strength: 0.5, occl: 0, occl_eps: crate::scene::OCCL_EPS, particles: 1, particles_strength: 1.25, rays: 1, rays_strength: 0.9, ..crate::scene::SceneParams::default() }, "{} {:?}", out, w);
    }

    /// toml of the single pack (private): occlusion and particles on, flicker off; table with 10 part rows
    #[test]
    fn private_pack_a_toml_if_present() {
        let d = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ref-internal/pack-v0.18.0-p4");
        let Ok(t) = std::fs::read_to_string(d.join("retrorbis_grim.toml")) else { return };
        let (c, w) = Config::parse(&t);
        assert!(w.is_empty(), "{:?}", w);
        let p = c.scene_p;
        assert!(p.reflect_active() && p.glow_active() && p.probe_active() && p.flicker == 0 && p.occl == 1 && p.particles_active() && p.particles_strength == 1.0, "{:?}", p);
        let s = std::fs::read_to_string(d.join("retrorbis_grim-scene.tsv")).expect("scene table in pack");
        let (e, w) = crate::particles::parse_particles(&s);
        assert!(w.is_empty() && e.len() == 10, "{:?}", w);
    }

    /// toml of the lights pack (private): reflections as before, glow and probe on, flicker off, table with the lights
    #[test]
    fn private_pack_b_toml_if_present() {
        let d = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ref-internal/pack-v0.18.0-p3");
        let Ok(t) = std::fs::read_to_string(d.join("retrorbis_grim.toml")) else { return };
        let (c, w) = Config::parse(&t);
        assert!(w.is_empty(), "{:?}", w);
        let p = c.scene_p;
        assert!(p.reflect_active() && c.scene_key == "F7" && c.gl_trace && c.wide && p.strength == 1.0 && p.blur == 1.0);
        assert!(p.glow_active() && p.probe_active() && p.flicker == 0 && p.glow_strength == 1.0 && p.probe_strength == 1.0 && p.flicker_strength == 1.0, "{:?}", p);
        let s = std::fs::read_to_string(d.join("retrorbis_grim-scene.tsv")).expect("scene table in pack");
        let (rows, w) = crate::scene::parse_scene(&s);
        assert!(w.is_empty() && rows.len() == 4, "{:?}", w);
        let (l, pr, w) = crate::lights::parse_lights(&s);
        assert!(w.is_empty() && l.len() == 16 && pr.len() == 4, "{:?}", w);
    }

    /// toml of an earlier private pack: as before
    #[test]
    fn private_pack_c_toml_if_present() {
        let d = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ref-internal/pack-v0.18.0-p2");
        let Ok(t) = std::fs::read_to_string(d.join("retrorbis_grim.toml")) else { return };
        let (c, w) = Config::parse(&t);
        assert!(w.is_empty(), "{:?}", w);
        assert!(c.scene_p.reflect_active() && c.scene_key == "F7" && c.gl_trace && c.wide && c.scene_p.strength == 1.0 && c.scene_p.blur == 1.0);
        let s = std::fs::read_to_string(d.join("retrorbis_grim-scene.tsv")).expect("scene table in pack");
        let (rows, w) = crate::scene::parse_scene(&s);
        assert!(w.is_empty() && rows.len() == 4, "{:?}", w);
    }

    /// toml of an earlier private pack: reflections on, no warning
    #[test]
    fn private_pack_d_toml_if_present() {
        let d = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ref-internal/pack-v0.18.0-p1");
        let Ok(t) = std::fs::read_to_string(d.join("retrorbis_grim.toml")) else { return };
        let (c, w) = Config::parse(&t);
        assert!(w.is_empty(), "{:?}", w);
        assert!(c.scene_p.reflect_active() && c.scene_key == "F7" && c.gl_trace && c.wide);
        let s = std::fs::read_to_string(d.join("retrorbis_grim-scene.tsv")).expect("scene table in pack");
        let (rows, w) = crate::scene::parse_scene(&s);
        assert!(w.is_empty() && rows.len() == 4, "{:?}", w);
    }
}

#[cfg(test)]
mod fx_tests {
    use super::Config;
    #[test]
    fn hd_depth_keys() {
        let (c, w) = Config::parse("");
        assert!(c.hd_depth, "default: HD depth enabled");
        assert_eq!(c.hd_depth_soglia, crate::depthfix::T_EDGE);
        assert!(w.is_empty());
        let (c, w) = Config::parse("hd_depth = false\nhd_depth_soglia = 0.02\n");
        assert!(!c.hd_depth);
        assert_eq!(c.hd_depth_soglia, 0.02);
        assert!(w.is_empty());
        let (c, w) = Config::parse("hd_depth_soglia = 3\n");
        assert_eq!(c.hd_depth_soglia, crate::depthfix::T_EDGE);
        assert_eq!(w.len(), 1);
    }
    #[test]
    fn ui_scale_key_clamp_and_roundtrip() {
        let (c, w) = Config::parse("");
        assert_eq!(c.ui_scale, super::UI_SCALE_DEFAULT);
        assert!(super::UI_SCALE_DEFAULT < 1.0, "default smaller than 1.0");
        assert_eq!(super::UI_SCALE_DEFAULT, 0.69, "default UI scale is 0.69");
        assert_eq!(c.ui_scale, 0.69);
        assert!(w.is_empty());
        let (c, w) = Config::parse("ui_scale = 1.2\n");
        assert_eq!((c.ui_scale, w.len()), (1.2, 0));
        let (c, w) = Config::parse("ui_scale = 9\n");
        assert_eq!(c.ui_scale, super::UI_SCALE_MAX);
        assert!(w.len() == 1 && w[0].contains("ui_scale") && w[0].contains("clamped to 1.5"), "{:?}", w);
        let (c, w) = Config::parse("ui_scale = 0.1\n");
        assert_eq!(c.ui_scale, super::UI_SCALE_MIN);
        assert_eq!(w.len(), 1);
        let (c, w) = Config::parse("ui_scale = boh\n");
        assert_eq!(c.ui_scale, super::UI_SCALE_DEFAULT);
        assert_eq!(w.len(), 1);
        assert_eq!(super::clamp_ui_scale(f32::NAN), super::UI_SCALE_DEFAULT);
        // Save to TOML: round-trip write and re-read using the same helper as win/overlay.rs.
        let base = "hd_images = true\n# commento\nui_scale = 0.75  # nota\n";
        let out = crate::overlay::save_kv(base, &[("ui_scale", format!("{:.2}", 0.9f32))]);
        assert!(out.contains("ui_scale = 0.90") && out.contains("# nota") && !out.contains("0.75"), "{}", out);
        let (c, w) = Config::parse(&out);
        assert!(w.is_empty(), "{:?}", w);
        assert_eq!(c.ui_scale, 0.9);
        let out2 = crate::overlay::save_kv("hd_images = true\n", &[("ui_scale", "1.25".to_string())]);
        assert_eq!(Config::parse(&out2).0.ui_scale, 1.25);
    }

    #[test]
    fn fx_keys_in_toml() {
        let (c, w) = Config::parse("");
        assert_eq!(c.fx.master, 0, "default: effects off");
        assert!(w.is_empty());
        let (c, w) = Config::parse("fx = true\nfx_bloom = false\nfx_exposure = 0.25\nfx_warmth = 9\nfx_grain = boh\n");
        assert_eq!(c.fx.master, 1);
        assert_eq!(c.fx.bloom, 0);
        assert_eq!(c.fx.exposure, 0.25);
        assert_eq!(c.fx.warmth, 1.0);
        assert_eq!(c.fx.grain, 0);
        assert_eq!(w.len(), 2, "{:?}", w);
        assert!(w[0].contains("fx_warmth") && w[0].contains("clamped to 1"), "{:?}", w);
        assert!(w[1].contains("fx_grain"));
        // keys of the group color
        let (c, w) = Config::parse("fx_crt = true\nfx_crt_curve = 0.5\nfx_ca = on\nfx_lut = true\nfx_lut_preset = seppia\nfx_flare = true\nfx_grain_size = 2\n");
        assert_eq!((c.fx.crt, c.fx.ca, c.fx.lut, c.fx.flare, c.fx.lut_preset), (1, 1, 1, 1, 4));
        assert_eq!(c.fx.crt_curve, 0.15);
        assert_eq!(c.fx.grain_size, 2.0);
        assert_eq!(w.len(), 1, "{:?}", w);
        assert!(w[0].contains("fx_crt_curve"));
    }

    /// Toml of the (private) pack in ref-internal/: if present, it must be readable without warnings and with the effects off.
    #[test]
    fn private_pack_base_toml_if_present() {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ref-internal/pack-v0.14.0/retrorbis_grim.toml");
        let Ok(t) = std::fs::read_to_string(&p) else { return };
        let (c, w) = Config::parse(&t);
        assert!(w.is_empty(), "{:?}", w);
        assert_eq!(c.fx, crate::fx::FxParams::default(), "pack TOML starts with default FX off");
        assert!(c.hd_images && c.overlay && c.hd_shader_fix && c.hd_sampler_fix && c.anim_hd && c.snm_hd && c.snm_log_all);
    }

    /// Verifies legacy private run-3 pack TOML and zones table if present.
    #[test]
    fn private_pack_e_toml_if_present() {
        let d = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ref-internal/pack-v0.16.0-p4");
        let Ok(t) = std::fs::read_to_string(d.join("retrorbis_grim.toml")) else { return };
        let (c, w) = Config::parse(&t);
        assert!(w.is_empty(), "{:?}", w);
        assert_eq!(c.fx, crate::fx::FxParams::default(), "FX off, color group and Look at defaults");
        assert_eq!(c.ui_scale, 0.75, "default UI scale is 0.75");
        assert!(c.diag && c.hd_depth && c.gl_trace && c.hd_images);
        let z = std::fs::read_to_string(d.join("retrorbis_grim-zones.tsv")).expect("zones table in pack");
        let (rows, w) = crate::fx::parse_zones(&z);
        assert!(w.is_empty(), "{:?}", w);
        assert_eq!(rows.len(), 5);
    }

    /// Verifies legacy private run-4 pack TOML (`ui_scale` = 0.69) and zones table if present.
    #[test]
    fn private_pack_f_toml_if_present() {
        let d = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ref-internal/pack-v0.16.0-p5");
        let Ok(t) = std::fs::read_to_string(d.join("retrorbis_grim.toml")) else { return };
        let (c, w) = Config::parse(&t);
        assert!(w.is_empty(), "{:?}", w);
        assert_eq!(c.fx, crate::fx::FxParams::default(), "FX off, Original Look");
        assert_eq!(c.ui_scale, 0.69);
        assert_eq!(c.ui_scale, super::UI_SCALE_DEFAULT);
        assert!(c.diag && c.hd_depth && c.gl_trace && c.hd_images);
        let z = std::fs::read_to_string(d.join("retrorbis_grim-zones.tsv")).expect("zones table in pack");
        let (rows, w) = crate::fx::parse_zones(&z);
        assert!(w.is_empty(), "{:?}", w);
        assert_eq!(rows.len(), 5);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn defaults_and_parse() {
        let (c, w) = Config::parse("");
        assert_eq!(c, Config::default());
        assert!(w.is_empty());
        let (c, w) = Config::parse("# x\nenabled = false\nhd_images = true # ok\nmax_tex_log = 5\nfoo = 1\nbad");
        assert!(!c.enabled && c.hd_images && c.observe);
        assert_eq!(c.max_tex_log, 5);
        let (c, _) = Config::parse("hd_mipmaps = false\nhd_target_height = 1080");
        assert!(!c.hd_mipmaps);
        assert_eq!(c.hd_target_height, 1080);
        let (c, _) = Config::parse("gl_trace = false\nhd_shader_fix = off\ncap_lines = 7");
        assert!(!c.gl_trace && !c.hd_shader_fix && c.cap_lines == 7);
        assert_eq!(w.len(), 2);
        let (c, w) = Config::parse("overlay = false\noverlay_key = \"Ins\"");
        assert!(!c.overlay && c.overlay_key == "Ins" && w.is_empty());
        let (c, w) = Config::parse("overlay_key = F99");
        assert_eq!(c.overlay_key, "F10");
        assert_eq!(w.len(), 1);
        assert!(Config::default().overlay);
        assert_eq!(Config::default().ab_key, "F11");
        let (c, w) = Config::parse("ab_key = Ins\nab_key = F77");
        assert_eq!(c.ab_key, "Ins");
        assert_eq!(w.len(), 1);
        let (c, w) = Config::parse("hd_anim_patch = true\nhd_anim_max_area = 60");
        assert_eq!(w.len(), 2);
        assert!(w.iter().all(|x| x.contains("ignored") && (x.contains("hd_anim_patch") || x.contains("hd_anim_max_area"))));
        let _ = c;
    }

    #[test]
    fn snm_keys() {
        let (c, w) = Config::parse("");
        assert!(c.snm_hd && c.snm_log_all && w.is_empty(), "default: HD movies and MD5 logging enabled");
        let (c, w) = Config::parse("snm_hd = false\nsnm_log_all = off\n");
        assert!(!c.snm_hd && !c.snm_log_all && w.is_empty());
    }

    #[test]
    fn anim_hd_key() {
        assert!(Config::parse("").0.anim_hd, "default: HD animations on");
        let (c, w) = Config::parse("anim_hd = false\n");
        assert!(!c.anim_hd);
        assert!(w.is_empty());
    }
}

#[cfg(test)]
mod diag_tests {
    use super::Config;
    #[test]
    fn diag_key_default_off() {
        let (c, w) = Config::parse("");
        assert!(!c.diag, "default: diagnostics off");
        assert!(w.is_empty());
        let (c, w) = Config::parse("diag = true\ncap_lines = 3000\n");
        assert!(c.diag && c.cap_lines == 3000 && w.is_empty());
        let (c, _) = Config::parse("diag = boh");
        assert!(!c.diag, "invalid value keeps default");
    }
}

#[cfg(test)]
mod teleport_probe_tests {
    use super::*;
    #[test]
    fn teleport_probe_default_off() {
        let (c, w) = Config::parse("");
        assert!(!c.teleport_probe && w.is_empty(), "default: teleport probe off");
        let (c, w) = Config::parse("teleport_probe = true\n");
        assert!(c.teleport_probe && w.is_empty());
        let (c, _) = Config::parse("teleport_probe = forse\n");
        assert!(!c.teleport_probe);
        assert!(!Config::default().teleport_probe);
    }
}

#[cfg(test)]
mod diag_scene_tests {
    use super::*;
    #[test]
    fn diag_scene_default_off() {
        let (c, w) = Config::parse("");
        assert!(!c.diag_scene && w.is_empty(), "default: scene diagnostics off");
        let (c, w) = Config::parse("diag_scene = true\n");
        assert!(c.diag_scene && w.is_empty() && !c.diag && !c.diag_wide, "diag_scene does not enable diag or diag_wide");
        let (c, _) = Config::parse("diag_scene = forse");
        assert!(!c.diag_scene);
    }
}

#[cfg(test)]
mod diag_wide_tests {
    use super::*;
    #[test]
    fn diag_wide_default_off() {
        let c = Config::default();
        assert!(!c.diag_wide, "default: 16:9 diagnostics off");
        let (c, w) = Config::parse("diag_wide = true\n");
        assert!(c.diag_wide && w.is_empty() && !c.diag, "diag_wide does not enable diag");
        let (c, _) = Config::parse("diag_wide = forse");
        assert!(!c.diag_wide);
    }

    /// toml of the pack 16a (private): diag_wide on, all the rest as the diagnostic pack.
    #[test]
    fn private_pack_diag_toml_if_present() {
        let d = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ref-internal/pack-v0.17.0-diag");
        let Ok(t) = std::fs::read_to_string(d.join("retrorbis_grim.toml")) else { return };
        let (c, w) = Config::parse(&t);
        assert!(w.is_empty(), "{:?}", w);
        assert!(c.diag_wide && c.diag && c.hd_depth && c.gl_trace && c.hd_images);
        assert_eq!(c.fx, crate::fx::FxParams::default(), "FX off, Original Look");
        assert_eq!(c.ui_scale, super::UI_SCALE_DEFAULT);
    }
}

#[cfg(test)]
mod wide_tests {
    use super::Config;
    #[test]
    fn wide_defaults_and_keys() {
        let (c, w) = Config::parse("");
        assert!(!c.wide && w.is_empty(), "default: widescreen off in code (enabled by pack TOML)");
        assert_eq!((c.wide_key.as_str(), c.capture_key.as_str()), ("F9", "F8"));
        assert!(c.wide_cursor_fix);
        let (c, w) = Config::parse("wide = true\nwide_key = \"F7\"\ncapture_key = Ins\nwide_crt_k = 0.2\nwide_glass = false\nwide_cursor_fix = false\n");
        assert!(c.wide && c.wide_key == "F7" && c.capture_key == "Ins" && c.wide_p.crt_k == 0.2 && c.wide_p.glass == 0 && !c.wide_cursor_fix && w.is_empty(), "{:?}", w);
        let (c, w) = Config::parse("wide_key = F99\nwide_bogus = 1\nwide_crt_k = x\n");
        assert_eq!(c.wide_key, "F9");
        assert_eq!(w.len(), 3, "{:?}", w);
    }

    #[test]
    fn wide_does_not_disturb_fx_keys() {
        let (c, w) = Config::parse("fx_crt = true\nwide_crt = false\n");
        assert!(w.is_empty() && c.fx.crt == 1 && c.wide_p.crt == 0);
    }

    /// toml of an earlier private pack (if present): all as the diag pack + wide on with the defaults of that pack.
    #[test]
    fn private_pack_g_toml_if_present() {
        let d = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ref-internal/pack-v0.17.0-p1");
        let Ok(t) = std::fs::read_to_string(d.join("retrorbis_grim.toml")) else { return };
        let (c, w) = Config::parse(&t);
        assert!(w.is_empty(), "{:?}", w);
        assert!(c.wide && c.gl_trace && c.diag_wide && c.hd_depth && c.hd_images && c.wide_cursor_fix);
        assert_eq!((c.wide_key.as_str(), c.capture_key.as_str()), ("F9", "F8"));
        assert_eq!(c.wide_p, crate::wide::WideParams { glass_ca: 0.0, ..Default::default() }, "default C2 + OLED glass (pack TOML sets wide_glass_ca = 0)");
        assert_eq!(c.fx, crate::fx::FxParams::default(), "FX off, Original Look");
    }

    /// new keys (screenshot, welcome, 16:9) and diag key off with "none".
    #[test]
    fn screenshot_and_wide_menu_keys() {
        let c = Config::default();
        assert!(c.welcome_on_start && c.screenshot_key == "F8");
        let (c, w) = Config::parse("screenshot_key = F7\ncapture_key = none\nwelcome_on_start = false\nwide_balance = 0.3\nwide_crt_menu = false\nwide_crt_intro = true\nwide_click_edges = off\n");
        assert!(w.is_empty(), "{:?}", w);
        assert!(c.screenshot_key == "F7" && c.capture_key == "none" && !c.welcome_on_start);
        assert!(c.wide_p.balance == 0.3 && c.wide_p.crt_menu == 0 && c.wide_p.crt_intro == 1 && c.wide_p.click_edges == 0);
        let (c, w) = Config::parse("screenshot_key = bogus\nwide_balance = 7\n");
        assert!(c.screenshot_key == "F8" && c.wide_p.balance == 1.0 && w.len() == 1, "{:?}", w);
    }

    /// Verifies the legacy private pack TOML if present.
    #[test]
    fn private_pack_h_toml_if_present() {
        let d = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ref-internal/pack-v0.17.0-p2");
        let Ok(t) = std::fs::read_to_string(d.join("retrorbis_grim.toml")) else { return };
        let (c, w) = Config::parse(&t);
        assert!(w.is_empty(), "{:?}", w);
        assert!(c.wide && c.gl_trace && c.hd_depth && c.hd_images && c.wide_cursor_fix && c.welcome_on_start);
        assert_eq!((c.wide_key.as_str(), c.capture_key.as_str(), c.screenshot_key.as_str()), ("F9", "none", "F8"));
        // Default balance is 0.25; legacy TOMLs used 0.5.
        assert_eq!(c.wide_p, crate::wide::WideParams { balance: 0.5, glass_ca: 0.0, ..Default::default() }, "legacy defaults (balance 0.5, CRT on menus, edge clicks)");
        assert_eq!(c.fx, crate::fx::FxParams::default(), "FX off, Original Look");
    }

    /// toml of a legacy private pack (if present): balance 0.25, playable bands, the rest as before
    #[test]
    fn private_pack_i_toml_if_present() {
        let d = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ref-internal/pack-v0.17.0-p7");
        let Ok(t) = std::fs::read_to_string(d.join("retrorbis_grim.toml")) else { return };
        let (c, w) = Config::parse(&t);
        assert!(w.is_empty(), "{:?}", w);
        assert!(c.wide && c.gl_trace && c.hd_depth && c.hd_images && c.wide_cursor_fix && c.welcome_on_start);
        assert_eq!((c.wide_key.as_str(), c.capture_key.as_str(), c.screenshot_key.as_str()), ("F9", "none", "F8"));
        assert_eq!(c.wide_p, crate::wide::WideParams { glass_ca: 0.0, ..Default::default() }, "legacy sidebar defaults (balance 0.25, playable sidebars, CA 0)");
        assert!(c.wide_p.balance == 0.25 && c.wide_p.click_edges == 1);
        assert_eq!(c.fx, crate::fx::FxParams::default(), "FX off, Original Look");
        assert!(t.contains("wide_balance = 0.250") && t.contains("wide_click_edges = true"));
    }

    /// frame pacer 120 fps + vsync by default, keys CRT/Degauss
    #[test]
    fn f12_degauss_default_off() {
        let (d, _) = Config::parse("");
        assert!(!d.f12_degauss, "Degauss on F12 off by default");
        assert!(d.degauss_sound && d.crt_key == "F5" && d.degauss_key == "F4", "startup Degauss, F5, and F4 unchanged");
        let (c, w) = Config::parse("f12_degauss = true\n");
        assert!(w.is_empty() && c.f12_degauss);
        let (c, _) = Config::parse("f12_degauss = false\n");
        assert!(!c.f12_degauss);
    }

    #[test]
    fn degauss_sound_keys() {
        let d = Config::default();
        assert!(d.degauss_sound && d.degauss_volume == 0.6);
        let (c, w) = Config::parse("degauss_sound = false\ndegauss_volume = 0.25\n");
        assert!(w.is_empty() && !c.degauss_sound && c.degauss_volume == 0.25, "{:?}", w);
        let (c, w) = Config::parse("degauss_volume = 3\n");
        assert!(c.degauss_volume == 0.6 && w.len() == 1);
    }

    #[test]
    fn pacer_vsync_crt_keys() {
        let d = Config::default();
        assert!(d.vsync && d.frame_cap == 120 && d.crt_key == "F5" && d.degauss_key == "F4");
        let (c, w) = Config::parse("vsync = false\nframe_cap = 60\ncrt_key = F3\ndegauss_key = F2\n");
        assert!(w.is_empty(), "{:?}", w);
        assert!(!c.vsync && c.frame_cap == 60 && c.crt_key == "F3" && c.degauss_key == "F2");
        let (c, w) = Config::parse("frame_cap = 0\n");
        assert!(w.is_empty() && c.frame_cap == 0);
        let (c, w) = Config::parse("frame_cap = 7\n");
        assert!(w.len() == 1 && c.frame_cap == 120);
    }
    #[test]
    fn sliders_wired_to_toml_keys() {
        use crate::config::{frame_cap_from_slider, pacing_save_pairs, volume_step};
        let d = Config::default();
        assert!(d.frame_cap == 120 && d.degauss_volume == 0.6 && !d.f12_degauss && d.scene_p.air == 0 && d.scene_p.aa == 0);
        assert_eq!((frame_cap_from_slider(0), frame_cap_from_slider(-3), frame_cap_from_slider(7), frame_cap_from_slider(120), frame_cap_from_slider(9999)), (0, 0, 30, 120, 500));
        assert!(volume_step(0.6) == 0.6 && volume_step(0.61) == 0.6 && volume_step(2.0) == 1.0 && volume_step(-1.0) == 0.0 && volume_step(f32::NAN) == 0.6);
        let text = crate::overlay::save_kv("frame_cap = 120\n", &pacing_save_pairs(0, 0.35, true));
        let (c, w) = Config::parse(&text);
        assert!(w.is_empty() && c.frame_cap == 0 && c.degauss_volume == 0.35 && c.f12_degauss, "{:?} {}", w, text);
        let text = crate::overlay::save_kv("", &pacing_save_pairs(144, 0.6, false));
        let (c, w) = Config::parse(&text);
        assert!(w.is_empty() && c.frame_cap == 144 && c.degauss_volume == 0.6 && !c.f12_degauss);
        let mut p = crate::scene::SceneParams::default();
        assert!(p.set_key("scene_air", "true").is_ok() && p.set_key("scene_aa_strength", "0.8").is_ok());
        let pairs = p.toml_pairs();
        assert!(pairs.iter().any(|(k, v)| *k == "scene_air" && v == "true") && pairs.iter().any(|(k, v)| *k == "scene_aa_strength" && v == "0.80"), "{:?}", pairs);
    }

    #[test]
    fn game_cas_toml() {
        // defaults: on, 1.0 (0.5); a toml saved by (no game keys, movie_cas_strength 1.00 written): game defaults, the written movie value wins
        let d = Config::default();
        assert!(d.game_cas && (d.game_cas_strength - 1.0).abs() < 1e-6 && d.log_materials);
        let (c, w) = Config::parse("movie_deband = true\nmovie_cas = true\nmovie_cas_strength = 1.00\nmovie_deband_strength = 1.00\n");
        assert!(w.is_empty() && c.game_cas && (c.game_cas_strength - 1.0).abs() < 1e-6 && (c.movie_cas_strength - 1.0).abs() < 1e-6, "{:?}", w);
        let (c, w) = Config::parse("game_cas = false\ngame_cas_strength = 1.75\n");
        assert!(w.is_empty() && !c.game_cas && (c.game_cas_strength - 1.75).abs() < 1e-6, "{:?}", w);
        for bad in ["2.5", "-0.1", "abc", "nan"] {
            let (c, w) = Config::parse(&format!("game_cas_strength = {}\n", bad));
            assert!(w.len() == 1 && (c.game_cas_strength - 1.0).abs() < 1e-6 && w[0].contains("game_cas_strength"), "{} {:?}", bad, w);
        }
        // "Saves in the toml" round-trip next to the movie keys: no duplicates, other keys preserved
        let base = crate::overlay::save_kv("frame_cap = 120\n", &crate::config::movie_post_save_pairs(true, true, 2.0, 1.0));
        let text = crate::overlay::save_kv(&base, &crate::config::game_cas_save_pairs(false, 1.25));
        let (c, w) = Config::parse(&text);
        assert!(w.is_empty() && !c.game_cas && (c.game_cas_strength - 1.25).abs() < 1e-6 && (c.movie_cas_strength - 2.0).abs() < 1e-6 && c.frame_cap == 120, "{:?} {}", w, text);
        let text2 = crate::overlay::save_kv(&text, &crate::config::game_cas_save_pairs(true, 9.0));
        let (c, _) = Config::parse(&text2);
        assert!(c.game_cas && (c.game_cas_strength - 2.0).abs() < 1e-6 && text2.matches("game_cas =").count() == 1 && text2.matches("game_cas_strength").count() == 1, "{}", text2);
    }

    #[test]
    fn movie_post_toml() {
 // defaults: both on, CAS strength 2.0 (previously 1.0 and 0.4), deband strength 1.0
        let d = Config::default();
        assert!(d.movie_deband && d.movie_cas && (d.movie_cas_strength - 2.0).abs() < 1e-6 && (d.movie_deband_strength - 1.0).abs() < 1e-6);
        // a toml saved by (no new keys): new defaults, no warnings, old keys untouched
        let (c, w) = Config::parse("movie_fx = true\nmovie_fx_wide = true\nmovie_fx_movies = \"all\"\nmovie_fx_exclude = \"credits.ogv, logos.ogv\"\ndebug_tools = true\n");
        assert!(w.is_empty() && c.movie_deband && c.movie_cas && (c.movie_cas_strength - 2.0).abs() < 1e-6 && (c.movie_deband_strength - 1.0).abs() < 1e-6 && c.movie_fx && c.debug_tools, "{:?}", w);
        // a toml saved by with the old CAS default 0.4: the written value wins over the new default (documented in the LEGGIMI)
        let (c, w) = Config::parse("movie_deband = true\nmovie_cas = true\nmovie_cas_strength = 0.4\n");
        assert!(w.is_empty() && (c.movie_cas_strength - 0.4).abs() < 1e-6 && (c.movie_deband_strength - 1.0).abs() < 1e-6, "{:?}", w);
        // new ranges
        let (c, w) = Config::parse("movie_cas_strength = 2.0\nmovie_deband_strength = 0.5\n");
        assert!(w.is_empty() && (c.movie_cas_strength - 2.0).abs() < 1e-6 && (c.movie_deband_strength - 0.5).abs() < 1e-6, "{:?}", w);
        for bad in ["0.4", "2.5", "abc"] {
            let (c, w) = Config::parse(&format!("movie_deband_strength = {}\n", bad));
            assert!(w.len() == 1 && (c.movie_deband_strength - 1.0).abs() < 1e-6, "{} {:?}", bad, w);
        }
        // explicit values
        let (c, w) = Config::parse("movie_deband = false\nmovie_cas = false\nmovie_cas_strength = 0.75\n");
        assert!(w.is_empty() && !c.movie_deband && !c.movie_cas && (c.movie_cas_strength - 0.75).abs() < 1e-6, "{:?}", w);
        // invalid strength: warning, default stays
        for bad in ["2.5", "-0.1", "abc", "nan"] {
            let (c, w) = Config::parse(&format!("movie_cas_strength = {}\n", bad));
            assert!(w.len() == 1 && (c.movie_cas_strength - 2.0).abs() < 1e-6, "{} {:?}", bad, w);
        }
        // save round-trip next to the keys: no duplicated keys, other keys preserved
        let base = crate::overlay::save_kv("frame_cap = 120\nmovie_fx = true\n", &crate::config::movie_fx_save_pairs(true, true, "all", "credits.ogv, logos.ogv"));
        let text = crate::overlay::save_kv(&base, &crate::config::movie_post_save_pairs(false, true, 0.65, 1.5));
        let (c, w) = Config::parse(&text);
        assert!(w.is_empty() && !c.movie_deband && c.movie_cas && (c.movie_cas_strength - 0.65).abs() < 1e-6 && c.frame_cap == 120 && c.movie_fx && c.movie_fx_movies == "all", "{:?} {}", w, text);
        assert_eq!(text.matches("movie_cas =").count(), 1);
        assert!((c.movie_deband_strength - 1.5).abs() < 1e-6 && text.matches("movie_deband_strength").count() == 1, "{}", text);
        let text2 = crate::overlay::save_kv(&text, &crate::config::movie_post_save_pairs(true, false, 1.8, 0.5));
        let (c, _) = Config::parse(&text2);
        assert!(c.movie_deband && !c.movie_cas && (c.movie_cas_strength - 1.8).abs() < 1e-6 && (c.movie_deband_strength - 0.5).abs() < 1e-6 && text2.matches("movie_deband =").count() == 1 && text2.matches("movie_deband_strength").count() == 1);
    }

    #[test]
    fn movie_fx_toml_roundtrip() {
        // default on, keys read, invalid value ignored with a warning, save and read-back (round trip of `Saves in the toml`)
        let d = Config::default();
        assert!(d.debug_tools && !Config::parse("debug_tools = false\n").0.debug_tools && Config::parse("frame_cap = 120\n").0.debug_tools);
        assert!(d.movie_fx && d.movie_fx_wide && d.movie_fx_movies == "all" && d.movie_fx_exclude == "credits.ogv, logos.ogv");
        let (c, w) = Config::parse("movie_fx = false\nmovie_fx_wide = false\nmovie_fx_movies = \"intro.ogv, ha_2.ogv\"\nmovie_fx_exclude = \"\"\n");
        assert!(w.is_empty() && !c.movie_fx && !c.movie_fx_wide && c.movie_fx_movies == "intro.ogv, ha_2.ogv" && c.movie_fx_exclude.is_empty(), "{:?} {}", w, c.movie_fx_movies);
        let (c, w) = Config::parse("movie_fx_movies = \"MoviesHD\\\\intro.ogv\"\nmovie_fx_exclude = \"credits\"\n");
        assert!(w.len() == 2 && c.movie_fx_movies == "all" && c.movie_fx_exclude == "credits.ogv, logos.ogv", "{:?}", w);
        // Legacy TOML with `movie_fx_only = "intro.ogv"` is ignored with a warning; movies remain "all".
        let (c, w) = Config::parse("movie_fx = true\nmovie_fx_only = \"intro.ogv\"\n");
        assert!(w.len() == 1 && c.movie_fx && c.movie_fx_movies == "all", "{:?}", w);
        let text = crate::overlay::save_kv("frame_cap = 120\nmovie_fx = true\n", &crate::config::movie_fx_save_pairs(false, true, "all", "credits.ogv, logos.ogv"));
        let (c, w) = Config::parse(&text);
        assert!(w.is_empty() && !c.movie_fx && c.movie_fx_wide && c.movie_fx_movies == "all" && c.movie_fx_exclude == "credits.ogv, logos.ogv" && c.frame_cap == 120, "{:?} {}", w, text);
        let text = crate::overlay::save_kv(&text, &crate::config::movie_fx_save_pairs(true, false, "", ""));
        let (c, w) = Config::parse(&text);
        assert!(w.is_empty() && c.movie_fx && !c.movie_fx_wide && c.movie_fx_movies == "all" && c.movie_fx_exclude.is_empty(), "{:?} {}", w, text);
        assert_eq!(text.matches("movie_fx =").count(), 1, "no duplicate key: {}", text);
        // without the keys (toml of the): values by default
        let (c, w) = Config::parse("frame_cap = 120\n");
        assert!(w.is_empty() && c.movie_fx && c.movie_fx_wide);
    }
    #[test]
    fn fps_counter_toml() {
        // FPS counter off by default, read from the toml, saved by `Save to TOML`
        assert!(!Config::default().fps_counter);
        let (c, w) = Config::parse("fps_counter = true\n");
        assert!(w.is_empty() && c.fps_counter, "{:?}", w);
        let text = crate::overlay::save_kv("fps_counter = true\nframe_cap = 120\n", &crate::config::r4afix_save_pairs(false));
        let (c, w) = Config::parse(&text);
        assert!(w.is_empty() && !c.fps_counter && c.frame_cap == 120, "{:?} {}", w, text);
        let text = crate::overlay::save_kv("", &crate::config::r4afix_save_pairs(true));
        let (c, w) = Config::parse(&text);
        assert!(w.is_empty() && c.fps_counter, "{:?} {}", w, text);
    }

}

#[cfg(test)]
mod keybinds_override_tests {
    use super::Config;

    #[test]
    fn keybinds_toml_overrides() {
        let (mut c, w) = Config::parse("degauss_key = \"F4\"\noverlay_key = \"F10\"\n");
        assert!(w.is_empty());
        // With [keybinds] header, partial override, "none", unknown keys ignored, invalid key warned
        let kb = r#"
# User overrides
[keybinds]
degauss_key = "P"
crt_key = "none"
master_key = "Del"
wide_key = "F99"
enabled = false
unknown_extra = "abc"
"#;
        let (n, kw) = c.apply_keybinds(kb);
        assert_eq!(n, 3);
        assert_eq!(kw.len(), 1);
        assert!(kw[0].contains("wide_key"));
        assert_eq!(c.degauss_key, "P");
        assert_eq!(c.crt_key, "none");
        assert_eq!(c.master_key, "Del");
        assert_eq!(c.wide_key, "F9");      // kept original on invalid override
        assert_eq!(c.overlay_key, "F10");  // untouched
        assert!(c.enabled);                // non-keybind ignored

        // Flat file without [keybinds] header
        let (n2, kw2) = c.apply_keybinds("overlay_key = Numpad0\nscreenshot_key = 'K'\n");
        assert_eq!(n2, 2);
        assert!(kw2.is_empty());
        assert_eq!(c.overlay_key, "Numpad0");
        assert_eq!(c.screenshot_key, "K");
    }
}
