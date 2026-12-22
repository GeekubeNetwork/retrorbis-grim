// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
//! Next-Gen shaders of the `scene` pass (native/retrorbis_grim_scene.cpp, after particles): rim light on the 3D characters,
//! contact shadows / micro-AO at the feet, selective HDR bloom, screen-space reflection of Manny where the row is missing, depth fog + caustics,
//! 35mm halation + adaptive vignette, diagonal beams from the windows + modern anamorphic lens flare. A single full-screen draw
//! (GL_ONE, GL_SRC_ALPHA blend: rgb = added light, alpha = multiplier) + 1/4-res downsample (one extra RGBA16F texture).
//! Toggles and strengths live in SceneParams (`scene_rim`..`scene_flare` in TOML); Master OFF disables everything.
use crate::lights::{Flicker, Lamp};
use crate::particles::Emitter;
use crate::scene::{SceneParams, SceneRow, Surface};

pub const MAX_WIN: usize = 4;
pub const NG_RANGE: (f32, f32) = (0.0, 2.0);
/// depth haze per room type (x scene_fog_strength): real seafloor, rooms with water, interiors
pub const FOG_SEA: f32 = 0.30;
pub const FOG_WATER: f32 = 0.16;
pub const FOG_ROOM: f32 = 0.07;

/// Window emitting diagonal god rays and lens flare. `rect` = u0,v0,u1,v1 (4:3, y top-down; may extend off-screen),
/// `dir` = beam direction (u,v; y downward), `len` = length (fraction of height). Full 4-year curated window table.
pub struct WindowDef {
    pub room: &'static str,
    pub name: &'static str,
    pub rect: [f32; 4],
    pub dir: [f32; 2],
    pub len: f32,
    pub col: [f32; 3],
    pub intensity: f32,
    pub flare: bool,
}

pub const WINDOWS: &[WindowDef] = &[
    // mo_0_ddtws: window outside the field on the left (cold light patch on the floor 0.02..0.52 x 0.55..0.93 = part fascio_finestra)
    WindowDef { room: "mo_0_ddtws", name: "finestra_sx_fuori_campo", rect: [-0.12, 0.08, 0.01, 0.46], dir: [0.48, 0.88], len: 0.80, col: [0.78, 0.88, 1.00], intensity: 0.55, flare: false },
    // mo_1_winws: the two venetian windows (measured on the HD background) and their floor patches (part fascio_finestra / fascio_finestra_dx)
    WindowDef { room: "mo_1_winws", name: "veneziana_sx", rect: [0.490, 0.240, 0.575, 0.470], dir: [-0.14, 1.0], len: 0.42, col: [0.80, 0.90, 1.00], intensity: 0.50, flare: true },
    WindowDef { room: "mo_1_winws", name: "veneziana_dx", rect: [0.680, 0.230, 0.790, 0.490], dir: [-0.10, 1.0], len: 0.40, col: [0.80, 0.90, 1.00], intensity: 0.50, flare: true },
    // Year 1: back office window (greenish daylight)
    WindowDef { room: "co_0_winws", name: "finestra_fondo", rect: [0.380, 0.280, 0.620, 0.550], dir: [0.00, 1.00], len: 0.50, col: [0.85, 0.95, 0.85], intensity: 0.40, flare: false },
    // year 1: window on the citta to the center
    WindowDef { room: "do_1_winws", name: "finestra_citta", rect: [0.480, 0.330, 0.700, 0.620], dir: [-0.10, 1.00], len: 0.45, col: [0.80, 0.88, 1.00], intensity: 0.40, flare: false },
    // year 1: coloured glass door
    WindowDef { room: "do_2_dorws", name: "vetrata_porta", rect: [0.270, 0.330, 0.550, 0.900], dir: [0.10, 1.00], len: 0.30, col: [0.75, 0.80, 1.00], intensity: 0.35, flare: false },
    // Year 1: upper-right storefront windows (daylight)
    WindowDef { room: "lr_0_rstbg", name: "vetrine_dx", rect: [0.780, 0.000, 1.000, 0.450], dir: [-0.50, 0.85], len: 0.60, col: [1.00, 0.96, 0.88], intensity: 0.45, flare: true },
    // year 1: large venetian window of Manny's office
    WindowDef { room: "mo_6_mnycu", name: "finestra_veneziana", rect: [0.470, 0.200, 0.750, 0.930], dir: [-0.45, 0.90], len: 0.70, col: [0.82, 0.90, 1.00], intensity: 0.55, flare: true },
    // Year 1: glass roof skylight
    WindowDef { room: "ri_0_intws", name: "lucernario", rect: [0.100, 0.000, 0.900, 0.250], dir: [0.00, 1.00], len: 0.60, col: [0.85, 0.92, 1.00], intensity: 0.40, flare: false },
    // year 1: windows on the right wall
    WindowDef { room: "ri_0_intws", name: "finestre_dx", rect: [0.600, 0.330, 0.980, 0.600], dir: [-0.60, 0.80], len: 0.40, col: [0.85, 0.92, 1.00], intensity: 0.35, flare: false },
    // year 2: large window with curtains (moonlight)
    WindowDef { room: "mx_2_maxcu", name: "finestra_tende", rect: [0.100, 0.100, 0.580, 0.900], dir: [0.30, 1.00], len: 0.50, col: [0.80, 0.88, 1.00], intensity: 0.45, flare: false },
    // year 2: arched window with grating (warm)
    WindowDef { room: "tb_0_fotws", name: "finestra_ad_arco", rect: [0.470, 0.240, 0.730, 0.700], dir: [-0.20, 1.00], len: 0.40, col: [1.00, 0.75, 0.50], intensity: 0.40, flare: false },
    // Year 2: warm windows on the right
    WindowDef { room: "tb_1_strws", name: "finestre_dx", rect: [0.780, 0.360, 0.980, 0.660], dir: [-0.50, 0.85], len: 0.35, col: [1.00, 0.78, 0.55], intensity: 0.35, flare: false },
    // year 2: window at the top right
    WindowDef { room: "sl_3_winha", name: "finestra_dx", rect: [0.500, 0.100, 0.780, 0.450], dir: [-0.40, 0.90], len: 0.45, col: [0.78, 0.86, 1.00], intensity: 0.40, flare: false },
    // Year 3: tall central glass window
    WindowDef { room: "dr_0_winws", name: "vetrata_centrale", rect: [0.440, 0.020, 0.560, 0.620], dir: [0.00, 1.00], len: 0.45, col: [0.80, 0.90, 1.00], intensity: 0.45, flare: true },
    // Year 3: glass windows on the left
    WindowDef { room: "dr_0_winws", name: "vetrate_sx", rect: [0.000, 0.280, 0.300, 0.550], dir: [0.40, 0.90], len: 0.35, col: [0.80, 0.90, 1.00], intensity: 0.35, flare: false },
    // Year 3: glass windows on the right
    WindowDef { room: "dr_0_winws", name: "vetrate_dx", rect: [0.700, 0.280, 1.000, 0.550], dir: [-0.40, 0.90], len: 0.35, col: [0.80, 0.90, 1.00], intensity: 0.35, flare: false },
    // Year 3: overhead skylight
    WindowDef { room: "il_1_hitla", name: "lucernario", rect: [0.400, 0.150, 0.750, 0.320], dir: [0.00, 1.00], len: 0.55, col: [0.82, 0.90, 1.00], intensity: 0.45, flare: false },
    // year 4: tall bright window
    WindowDef { room: "ly_5_kenla", name: "finestra_alta", rect: [0.500, 0.020, 0.900, 0.220], dir: [-0.10, 1.00], len: 0.60, col: [1.00, 0.95, 0.85], intensity: 0.45, flare: true },
    // year 4: Puerto Zapato station, well visible glass skylights at the top and grating shadows on the floor (contact sheet)
    WindowDef { room: "mt_0_diaha", name: "lucernario", rect: [0.350, 0.060, 1.000, 0.160], dir: [-0.35, 1.00], len: 0.60, col: [1.00, 0.95, 0.85], intensity: 0.40, flare: false },
    WindowDef { room: "mt_1_diats", name: "lucernario", rect: [0.480, 0.030, 1.000, 0.120], dir: [-0.35, 1.00], len: 0.60, col: [1.00, 0.95, 0.85], intensity: 0.40, flare: false },
    WindowDef { room: "mt_2_gltcu", name: "volta_a_vetri", rect: [0.520, 0.000, 0.830, 0.300], dir: [0.00, 1.00], len: 0.60, col: [1.00, 0.95, 0.85], intensity: 0.40, flare: false },
    WindowDef { room: "mt_3_gltrv", name: "cupola_a_vetri", rect: [0.380, 0.000, 0.610, 0.170], dir: [-0.25, 1.00], len: 0.60, col: [1.00, 0.95, 0.85], intensity: 0.40, flare: false },
];

pub fn windows_for(room: &str) -> Vec<&'static WindowDef> {
    let r = room.to_ascii_lowercase();
    WINDOWS.iter().filter(|w| !r.is_empty() && r.starts_with(w.room)).take(MAX_WIN).collect()
}

/// Data of the Next-Gen pass passed to native/retrorbis_grim_scene.cpp (repr(C), 368 bytes, equal to RetrOrbisSceneNg).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NativeNg {
    /// effective strengths (0 = off): rim, contact, bloom, SSR reflection
    pub on: [f32; 4],
    /// haze, caustics, halation, vignette
    pub on2: [f32; 4],
    /// windows, flare, room haze, seafloor (0/1)
    pub on3: [f32; 4],
    /// Key lamp: u, v (4:3, y top-down), intensity, valid (0/1)
    pub key: [f32; 4],
    pub keyc: [f32; 4],
    pub nwin: i32,
    pub npoly: i32,
    pub win: [[f32; 4]; MAX_WIN],
    /// Beam direction du, dv, length (fraction of height), flare flag (0/1)
    pub wdir: [[f32; 4]; MAX_WIN],
    pub wcol: [[f32; 4]; MAX_WIN],
    pub poly: [[f32; 2]; 8],
    pub kind: i32,
    pub active: i32,
    /// living air, 3D AA + micro grain, seafloor (0/1), reserved
    pub on4: [f32; 4],
}

impl NativeNg {
    pub fn none() -> NativeNg {
        NativeNg { on: [0.0; 4], on2: [0.0; 4], on3: [0.0; 4], key: [0.0; 4], keyc: [0.0; 4], nwin: 0, npoly: 0, win: [[0.0; 4]; MAX_WIN], wdir: [[0.0; 4]; MAX_WIN], wcol: [[0.0; 4]; MAX_WIN], poly: [[0.0; 2]; 8], kind: 0, active: 0, on4: [0.0; 4] }
    }
    pub fn active(&self) -> bool {
        self.active != 0
    }
}

fn eff(on: i32, s: f32) -> f32 {
    if on != 0 && s.is_finite() { s.clamp(NG_RANGE.0, NG_RANGE.1) } else { 0.0 }
}

pub fn ng_any_on(p: &SceneParams) -> bool {
    p.rim != 0 || p.contact != 0 || p.bloom != 0 || p.ssr != 0 || p.fog != 0 || p.caustics != 0 || p.halation != 0 || p.vignette != 0 || p.windows != 0 || p.flare != 0 || p.air != 0 || p.aa != 0
}
pub fn ng_off(p: &mut SceneParams) {
    p.rim = 0; p.contact = 0; p.bloom = 0; p.ssr = 0; p.fog = 0; p.caustics = 0; p.halation = 0; p.vignette = 0; p.windows = 0; p.flare = 0; p.air = 0; p.aa = 0;
}
pub fn ng_on(p: &mut SceneParams) {
    p.rim = 1; p.contact = 1; p.bloom = 1; p.ssr = 1; p.fog = 1; p.caustics = 1; p.halation = 1; p.vignette = 1; p.windows = 1; p.flare = 1; p.air = 1; p.aa = 1;
}
pub fn ng_copy(p: &mut SceneParams, s: &SceneParams) {
    p.rim = s.rim; p.contact = s.contact; p.bloom = s.bloom; p.ssr = s.ssr; p.fog = s.fog; p.caustics = s.caustics; p.halation = s.halation; p.vignette = s.vignette; p.windows = s.windows; p.flare = s.flare; p.air = s.air; p.aa = s.aa;
}

/// VERIFIED water for the caustics over to the real seafloor: no (the `water` rows of the table are almost all floors
/// Curated water rooms (prefix match on background stem).
pub const CAUSTIC_POOLS: &[&str] = &[];

/// True underwater seabed rooms (Year 3): the 10 rooms with underwater dust particles.
pub fn is_seafloor(parts: &[Emitter]) -> bool {
    parts.iter().any(|e| e.name == crate::particles::SEA_NAME)
}

pub fn is_caustic_pool(room: &str) -> bool {
    let r = room.to_ascii_lowercase();
    !r.is_empty() && CAUSTIC_POOLS.iter().any(|p| r.starts_with(p))
}

/// seafloor room (year 3), haze: has underwater particle rows or the sea mist
pub fn is_sea(parts: &[Emitter]) -> bool {
    parts.iter().any(|e| e.name == crate::particles::SEA_NAME || e.name == crate::particles::SEA_MIST_NAME)
}

pub fn native_ng(room: &str, row: Option<&SceneRow>, lamps: &[&Lamp], parts: &[Emitter], p: &SceneParams) -> NativeNg {
    let p = p.clamped();
    let mut o = NativeNg::none();
    if p.master == 0 {
        return o;
    }
    o.on = [eff(p.rim, p.rim_strength), eff(p.contact, p.contact_strength), eff(p.bloom, p.bloom_strength), eff(p.ssr, p.ssr_strength)];
    o.on2 = [eff(p.fog, p.fog_strength), eff(p.caustics, p.caustics_strength), eff(p.halation, p.halation_strength), eff(p.vignette, p.vignette_strength)];
    let sea = is_sea(parts);
    let water = row.map(|r| r.kind == Surface::Water).unwrap_or(false);
    let fog = if sea { FOG_SEA } else if water { FOG_WATER } else { FOG_ROOM };
    o.on3 = [eff(p.windows, p.windows_strength), eff(p.flare, p.flare_strength), fog, if sea { 1.0 } else { 0.0 }];
    // lamp key: the most intense one that is not a neon (rim light oriented towards it)
    if let Some(l) = lamps.iter().filter(|l| l.flicker != Flicker::Neon).max_by(|a, b| a.intensity.partial_cmp(&b.intensity).unwrap_or(std::cmp::Ordering::Equal)) {
        o.key = [l.u, l.v, l.intensity.clamp(0.0, 1.5), 1.0];
        o.keyc = [l.col[0], l.col[1], l.col[2], 0.0];
    }
    if o.on3[0] > 0.0 || o.on3[1] > 0.0 {
        for (i, w) in windows_for(room).into_iter().enumerate() {
            o.win[i] = w.rect;
            o.wdir[i] = [w.dir[0], w.dir[1], w.len, if w.flare { 1.0 } else { 0.0 }];
            o.wcol[i] = [w.col[0], w.col[1], w.col[2], w.intensity];
            o.nwin = i as i32 + 1;
        }
    }
    o.keyc[3] = if is_seafloor(parts) { 1.0 } else { 0.0 };   // caustics over the whole screen only on the real seafloor
    if let Some(r) = row {
        if r.poly.len() >= 3 && r.poly.len() <= 8 && r.kind != Surface::Glass {
            for (i, v) in r.poly.iter().enumerate() {
                o.poly[i] = [v.0, v.1];
            }
            o.npoly = r.poly.len() as i32;
            o.kind = if water && is_caustic_pool(room) { 1 } else { 0 };   // kind 1 = verified water (caustics); the SSR reflection uses only the polygon
        }
    }
    o.on4 = [eff(p.air, p.air_strength), eff(p.aa, p.aa_strength), if is_seafloor(parts) { 1.0 } else { 0.0 }, 0.0];
    if crate::fx::is_hot_white_room(room) {
        // room too white (he_0_dorws): HDR glow, halation and living air reduced only here
        o.on[2] *= 0.5;
        o.on2[2] *= 0.5;
        o.on4[0] *= 0.6;
    }
    let any = o.on.iter().chain(o.on2.iter()).chain(o.on4[..2].iter()).any(|v| *v > 0.0) || (o.on3[0] > 0.0 && o.nwin > 0) || (o.on3[1] > 0.0 && o.nwin > 0);
    o.active = any as i32;
    o
}

/// 1/4-resolution scene downsample (4 bilinear taps = 4x4 box): feeds bloom, halation, adaptive vignette, and flare.
pub const FS_NGDOWN: &str = "#version 330 core
in vec2 v_uv;
out vec4 o;
uniform sampler2D u_col;
uniform vec2 u_texel;
void main() {
    vec3 c = texture(u_col, v_uv + u_texel * vec2(-1.0, -1.0)).rgb + texture(u_col, v_uv + u_texel * vec2(1.0, -1.0)).rgb
           + texture(u_col, v_uv + u_texel * vec2(-1.0, 1.0)).rgb + texture(u_col, v_uv + u_texel * vec2(1.0, 1.0)).rgb;
    o = vec4(clamp(c * 0.25, vec3(0.0), vec3(4.0)), 1.0);
}
\0";

/// Next-Gen pass: rgb = added light, alpha = multiplier of the colour copy (GL_ONE, GL_SRC_ALPHA blend).
pub const FS_NG: &str = "#version 330 core
in vec2 v_uv;
out vec4 o;
uniform sampler2D u_col;    // color of the scene of the game
uniform sampler2D u_mask;   // R32F mask of 3D characters and props
uniform sampler2D u_bgz;    // Z of the background R16F
uniform sampler2D u_q;      // 1/4-res downsample
uniform vec2 u_occ;
uniform vec2 u_size;
uniform float u_time;
uniform int u_nocc;
uniform vec2 u_occp[8];
uniform vec4 u_on;          // rim, contact, bloom, ssr
uniform vec4 u_on2;         // haze, caustics, halation, vignette
uniform vec4 u_on3;         // windows, flare, room haze, seafloor
uniform vec4 u_key;         // key lamp GL px, intensity, valid
uniform vec4 u_keyc;         // lamp key rgb; w = REAL seafloor
uniform int u_nwin;
uniform vec4 u_win[4];      // window px GL x0, y0, x1, y1
uniform vec4 u_wdir[4];     // normalized GL px direction, length px, flare
uniform vec4 u_wcol[4];
uniform int u_npoly;
uniform vec2 u_poly[8];
uniform float u_wkind;      // 1 = the line of the room is water
uniform vec4 u_on4;         // living air, 3D AA + micro grain, seafloor, -
const vec3 LUMA = vec3(0.2126, 0.7152, 0.0722);
bool inocc(vec2 p) {
    bool c = false;
    int j = u_nocc - 1;
    for (int i = 0; i < 8; i++) {
        if (i >= u_nocc) break;
        vec2 a = u_occp[i]; vec2 b = u_occp[j];
        if (((a.y > p.y) != (b.y > p.y)) && (p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x)) c = !c;
        j = i;
    }
    return c;
}
bool inpoly(vec2 p) {
    bool c = false;
    int j = u_npoly - 1;
    for (int i = 0; i < 8; i++) {
        if (i >= u_npoly) break;
        vec2 a = u_poly[i]; vec2 b = u_poly[j];
        if (((a.y > p.y) != (b.y > p.y)) && (p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x)) c = !c;
        j = i;
    }
    return c;
}
bool vis(ivec2 q) {
    float z = texelFetch(u_mask, q, 0).r;
    if (z == 0.0) return false;
    if (u_nocc >= 3 && inocc(vec2(q) + 0.5)) return false;
    return u_occ.x < 0.5 || z > texelFetch(u_bgz, q, 0).r - u_occ.y;
}
float hash12(vec2 q) { vec3 p3 = fract(vec3(q.xyx) * 0.1031); p3 += dot(p3, p3.yzx + 33.33); return fract((p3.x + p3.y) * p3.z); }
float vnoise(vec2 q) {
    vec2 i = floor(q), f = fract(q);
    vec2 u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash12(i), hash12(i + vec2(1.0, 0.0)), u.x), mix(hash12(i + vec2(0.0, 1.0)), hash12(i + vec2(1.0, 1.0)), u.x), u.y);
}
float fbm(vec2 q) {
    float s = 0.0, a = 0.5;
    for (int i = 0; i < 3; i++) { s += a * vnoise(q); q = q * 2.03 + vec2(17.1, 9.2); a *= 0.5; }
    return s / 0.875;
}
vec3 hi(vec3 c, float th) { return c * smoothstep(th - 0.10, th + 0.12, dot(c, LUMA)); }   // soft knee
void main() {
    vec2 p = gl_FragCoord.xy;
    ivec2 s = ivec2(u_size) - 1;
    ivec2 ip = clamp(ivec2(p), ivec2(0), s);
    vec2 uv = p / u_size;
    vec2 qt = 4.0 / u_size;
    float sc = u_size.y / 1440.0;
    vec3 c = max(texelFetch(u_col, ip, 0).rgb, vec3(0.0));
    bool me = vis(ip);
    vec3 add = vec3(0.0);
    float mul = 1.0;
    // 0) 3D silhouette AA on Manny and 3D props: on mixed 3x3 mask edge pixels, blend color with local
    //    average proportional to contrast (removes stair-stepping without conflicting with rim light).
    if (u_on4.y > 0.0) {
        float n8 = 0.0; vec3 acc = vec3(0.0);
        for (int j = -1; j <= 1; j++)
            for (int i = -1; i <= 1; i++) {
                if (i == 0 && j == 0) continue;
                ivec2 iq = clamp(ip + ivec2(i, j), ivec2(0), s);
                n8 += vis(iq) ? 1.0 : 0.0;
                acc += max(texelFetch(u_col, iq, 0).rgb, vec3(0.0));
            }
        if ((me && n8 < 8.0) || (!me && n8 > 0.0)) {
            vec3 avg = (acc + c) / 9.0;
            float lc = abs(dot(c - avg, LUMA));
            float cov = me ? n8 / 8.0 : 1.0 - n8 / 8.0;
            float w = clamp(0.60 * min(u_on4.y, 1.5) * smoothstep(0.008, 0.08, lc) * (1.0 - 0.5 * cov), 0.0, 0.60);
            mul *= 1.0 - w; add = add * (1.0 - w) + avg * w;
        }
    }
    // 5a) depth fog (applied first so additive lights sit over the mist)
    if (u_on2.x > 0.0 && u_on3.z > 0.0) {
        float zb = u_occ.x > 0.5 ? clamp(texelFetch(u_bgz, ip, 0).r, 0.0, 1.0) : 0.5;
        float far = 1.0 - zb;
        float fd = clamp(0.55 * far * far + 0.45 * smoothstep(0.15, 0.95, uv.y), 0.0, 1.0);
        if (me) fd *= 0.35;
        float f = clamp(u_on3.z * u_on2.x * fd, 0.0, 0.45);
        vec3 avg = (texture(u_q, vec2(0.25, 0.35)).rgb + texture(u_q, vec2(0.75, 0.35)).rgb + texture(u_q, vec2(0.5, 0.6)).rgb) / 3.0;
        vec3 fc = mix(clamp(avg * 1.15 + 0.02, 0.0, 1.0), vec3(0.10, 0.30, 0.38), u_on3.w * 0.6);
        mul *= 1.0 - f; add = add * (1.0 - f) + fc * f;
    }
    // 5c) `living air`: very light atmospheric haze tinted with the real colours of the room (average + local colour), that breathes slowly
    if (u_on4.x > 0.0) {
        vec3 avg = (texture(u_q, vec2(0.25, 0.30)).rgb + texture(u_q, vec2(0.75, 0.30)).rgb + texture(u_q, vec2(0.5, 0.55)).rgb
                  + texture(u_q, vec2(0.30, 0.80)).rgb + texture(u_q, vec2(0.70, 0.80)).rgb) / 5.0;
        vec3 hz = clamp(mix(avg, texture(u_q, uv).rgb, 0.35) * 1.10 + 0.015, 0.0, 1.0);
        float drift = 0.75 + 0.5 * fbm(p / u_size.y * vec2(2.2, 3.0) + vec2(u_time * 0.015, -u_time * 0.009));
        float f = clamp(0.062 * u_on4.x * drift * (1.0 - 0.6 * smoothstep(0.55, 0.95, dot(c, LUMA))), 0.0, 0.135);   // live air (+12%, cap 0.135)
        if (me) f *= 0.6;
        mul *= 1.0 - f; add = add * (1.0 - f) + hz * f;
    }
    // 2) contact shadows / micro-AO: background pixel with a 3D character above (half circle towards the top), only if the Z is close (floor at the feet)
    if (u_on.y > 0.0 && !me) {
        float R = 26.0 * sc + 2.0;
        float acc = 0.0, wsum = 0.0;
        float zb = texelFetch(u_bgz, ip, 0).r;
        for (int i = 0; i < 10; i++) {
            float ang = mix(-0.96, 0.96, (float(i) + 0.5) / 10.0);
            for (int j = 1; j <= 2; j++) {
                vec2 q = p + vec2(sin(ang), cos(ang)) * (R * float(j) * 0.5);
                ivec2 iq = clamp(ivec2(q), ivec2(0), s);
                float w = 1.0 / float(j);
                wsum += w;
                if (vis(iq)) {
                    float near = 1.0;
                    if (u_occ.x > 0.5) near = 1.0 - smoothstep(0.004, 0.030, abs(texelFetch(u_mask, iq, 0).r - zb));
                    acc += w * near;
                }
            }
        }
        float ao = clamp(acc / max(wsum, 1e-4) * 1.6, 0.0, 1.0);
        mul *= 1.0 - 0.42 * min(u_on.y, 1.5) * ao;
    }
    // 4) Screen-space reflection of Manny/NPCs: ONLY inside verified glossy floor/water polygons (never on walls/stairs),
    //    kept subtle so it complements the floor reflection without doubling.
    if (u_on.w > 0.0 && !me && u_npoly >= 3 && inpoly(p) && p.y < 0.62 * u_size.y) {
        float st = 5.0 * sc + 1.0;
        float found = -1.0;
        for (int i = 1; i <= 16; i++) {
            if (vis(clamp(ivec2(p + vec2(0.0, st * float(i))), ivec2(0), s))) { found = st * float(i); break; }
        }
        if (found > 0.0) {
            ivec2 iq = clamp(ivec2(p + vec2(0.0, 2.0 * found)), ivec2(0), s);
            if (vis(iq)) {
                float near = 1.0;
                if (u_occ.x > 0.5) near = 1.0 - smoothstep(0.006, 0.035, abs(texelFetch(u_mask, clamp(ivec2(p + vec2(0.0, found)), ivec2(0), s), 0).r - texelFetch(u_bgz, ip, 0).r));
                float a = clamp(0.12 * u_on.w * (1.0 - found / (16.0 * st)) * near, 0.0, 0.16);
                vec3 rc = max(texelFetch(u_col, iq, 0).rgb, vec3(0.0));
                mul *= 1.0 - a; add = add * (1.0 - a) + rc * a;
            }
        }
    }
    // 1) rim light (more visible and soft): only INSIDE the silhouette (mask), soft edge on two rings (no sharp line from 2 px), little light on dark pixels (trousers/
    if (u_on.x > 0.0 && me) {
        float r1 = 2.0 * sc + 1.0, r2 = 5.0 * sc + 2.0;
        vec2 g = vec2(0.0); float c1 = 0.0, c2 = 0.0;
        for (int i = 0; i < 8; i++) {
            float a = float(i) * 0.785398;
            vec2 d = vec2(cos(a), sin(a));
            float k1 = vis(clamp(ivec2(p + d * r1), ivec2(0), s)) ? 1.0 : 0.0;
            float k2 = vis(clamp(ivec2(p + d * r2), ivec2(0), s)) ? 1.0 : 0.0;
            g += d * (k1 + k2); c1 += k1; c2 += k2;
        }
        float edge = clamp(1.0 - (c1 + c2) / 16.0, 0.0, 1.0);
        edge = pow(clamp(edge * 1.6, 0.0, 1.0), 1.7);
        if (edge > 0.0) {
            vec2 n = -g; float ln = length(n);
            n = ln > 1e-4 ? n / ln : vec2(0.0, 1.0);
            vec2 L = u_key.w > 0.5 ? (u_key.xy - p) : vec2(0.0, 1.0);
            float lL = length(L);
            L = lL > 1e-4 ? L / lL : vec2(0.0, 1.0);
            float f = smoothstep(0.0, 0.95, dot(n, L));
            vec3 kc = u_key.w > 0.5 ? u_keyc.rgb : vec3(1.0, 0.92, 0.80);
            float ki = u_key.w > 0.5 ? clamp(u_key.z + 0.4, 0.0, 1.2) : 0.7;
            float lg = 0.38 + 0.62 * smoothstep(0.0, 0.30, dot(c, LUMA));   // the complete dark of Manny takes the edge again
            add += kc * min(0.34 * u_on.x * edge * f * ki * lg, 0.42);   // rim gain 0.34 with soft cap
        }
    }
    // 3) Selective HDR bloom + 6a) 35mm halation from 1/4-res downsample (two-ring Kawase + wide ring)
    if (u_on.z > 0.0 || u_on2.z > 0.0) {
        vec3 b = hi(texture(u_q, uv).rgb, 0.88) * 0.5;
        vec3 hw = vec3(0.0);
        for (int i = 0; i < 12; i++) {
            float a = float(i) * 0.5235988 + 0.26;
            vec2 d = vec2(cos(a), sin(a));
            b += hi(texture(u_q, uv + d * qt * 1.6).rgb, 0.88) + 0.6 * hi(texture(u_q, uv + d * qt * 4.0).rgb, 0.88);
            hw += hi(texture(u_q, uv + d * qt * 7.5).rgb, 0.72);
        }
        b /= 19.7; hw /= 12.0;
        if (u_on.z > 0.0) add += b * (0.55 * u_on.z) * (1.0 - 0.70 * smoothstep(0.62, 0.95, dot(c, LUMA)));   // highlight shoulder prevents clipping white walls/tiles
        if (u_on2.z > 0.0) {
            float hl = dot(hw, LUMA) * (1.0 - smoothstep(0.55, 0.95, dot(c, LUMA)));
            add += vec3(1.0, 0.36, 0.14) * (hl * 0.30 * u_on2.z);
        }
    }
    // 5b) Two-layer animated caustics inside water polygons or across the Year 3 seabed
    if (u_on2.y > 0.0 && (u_keyc.w > 0.5 || (u_wkind > 0.5 && u_npoly >= 3 && inpoly(p)))) {
        vec2 q = p / u_size.y;
        float c1 = 1.0 - abs(fbm(q * vec2(9.0, 11.0) + vec2(u_time * 0.11, u_time * 0.07)) * 2.0 - 1.0);
        float c2 = 1.0 - abs(fbm(q * vec2(13.0, 8.0) - vec2(u_time * 0.08, -u_time * 0.12) + 3.7) * 2.0 - 1.0);
        float ca = pow(clamp(c1 * c2, 0.0, 1.0), 6.0);
        float w = u_keyc.w > 0.5 ? (0.35 + 0.65 * (1.0 - smoothstep(0.15, 0.75, uv.y))) : 1.0;
        if (me) w *= 0.5;
        add += vec3(0.55, 0.85, 1.0) * (ca * 0.22 * u_on2.y * w);
    }
    // 7) windows: soft diagonal beams (suspended dust, venetian slats) + thin anamorphic lens flare
    for (int k = 0; k < 4; k++) {
        if (k >= u_nwin) break;
        vec4 r = u_win[k];
        vec2 c0 = 0.5 * (r.xy + r.zw);
        vec2 hs = 0.5 * abs(r.zw - r.xy);
        vec2 dir = u_wdir[k].xy;
        vec2 d = p - c0;
        if (u_on3.x > 0.0) {
            vec2 perp = vec2(-dir.y, dir.x);
            float tt = dot(d, dir) / max(u_wdir[k].z, 1.0);
            float sl = dot(d, perp);
            float hw = abs(perp.x) * hs.x + abs(perp.y) * hs.y;
            if (tt > 0.0 && tt < 1.0) {
                float spread = max(hw * (1.0 + 0.35 * tt), 1.0);
                float lat = 1.0 - smoothstep(0.55, 1.0, abs(sl) / spread);
                float along = smoothstep(0.0, 0.10, tt) * exp(-2.0 * tt) * (1.0 - smoothstep(0.75, 1.0, tt));
                float slat = 0.85 + 0.15 * (0.5 + 0.5 * sin(tt * 38.0 + sl / spread * 6.0 + 0.6 * sin(u_time * 0.15 + float(k))));
                float dust = 0.70 + 0.45 * fbm(p / u_size.y * vec2(4.0, 6.0) + dir * (u_time * 0.02) + float(k) * 3.1);
                float g = lat * along * slat * dust * u_wcol[k].w * u_on3.x;
                if (me) g *= 0.55;
                g *= mix(1.0, 0.55, smoothstep(0.45, 0.90, dot(c, LUMA)));
                add += u_wcol[k].rgb * (0.26 * g);
            }
        }
        if (u_on3.y > 0.0 && u_wdir[k].w > 0.5) {
            float wb = smoothstep(0.30, 0.85, dot(texture(u_q, clamp(c0 / u_size, vec2(0.0), vec2(1.0))).rgb, LUMA));
            float streak = exp(-abs(p.y - c0.y) / (2.2 * sc + 0.5)) * exp(-abs(p.x - c0.x) / (0.40 * u_size.x));
            float rad = max(max(hs.x, hs.y) * 0.9, 1.0);
            float core = exp(-dot(d, d) / (2.0 * rad * rad));
            vec2 gp = u_size - c0;
            float ghost = (1.0 - smoothstep(0.6, 1.0, length(p - gp) / (0.035 * u_size.y))) * 0.12
                        + (1.0 - smoothstep(0.0, 1.0, length(p - mix(c0, gp, 0.65)) / (0.018 * u_size.y))) * 0.06;
            float fl = wb * u_wcol[k].w * u_on3.y;
            add += vec3(0.72, 0.86, 1.0) * (streak * 0.22 * fl) + u_wcol[k].rgb * (core * 0.10 * fl) + vec3(0.80, 0.90, 1.0) * (ghost * 0.6 * fl);
        }
    }
    // 0b) coherent micro grain on the 3D pixels (same fine grain as the painted background)
    if (u_on4.y > 0.0 && me) {
        float gn = fract(52.9829189 * fract(dot(p + vec2(u_time * 61.0, u_time * 37.0), vec2(0.06711056, 0.00583715)))) - 0.5;
        float ga = 0.022 * min(u_on4.y, 1.5);
        mul *= 1.0 - ga * 2.0 * max(gn, 0.0); add += c * (ga * 2.0 * max(-gn, 0.0));
    }
    // 6b) adaptive vignette: more light in dark rooms (corners never crushed to black)
    if (u_on2.w > 0.0) {
        float avg = 0.0;
        for (int j = 0; j < 3; j++)
            for (int i = 0; i < 3; i++) avg += dot(texture(u_q, vec2(0.2 + 0.3 * float(i), 0.2 + 0.3 * float(j))).rgb, LUMA);
        avg /= 9.0;
        float rr = length((uv - 0.5) * vec2(u_size.x / u_size.y, 1.0)) / 0.78;
        float amt = 0.30 * u_on2.w * mix(0.40, 1.0, smoothstep(0.06, 0.35, avg));
        float v = 1.0 - clamp(amt, 0.0, 0.6) * smoothstep(0.55, 1.15, rr);
        mul *= v; add *= v;
    }
    if (any(isnan(add)) || isnan(mul)) { add = vec3(0.0); mul = 1.0; }   // never NaN in the blend (black)
    o = vec4(clamp(add, vec3(0.0), vec3(1.0)), clamp(mul, 0.0, 1.0));
}
\0";

#[cfg(test)]
mod tests {
    use super::*;

    fn ng_all_on() -> SceneParams {
        let mut p = SceneParams { master: 1, ..SceneParams::default() };
        ng_on(&mut p);
        p
    }

    #[test]
    fn layout_and_defaults() {
        assert_eq!(std::mem::size_of::<NativeNg>(), 368);
        assert_eq!(std::mem::size_of::<SceneParams>(), 160, "+ 10 Next-Gen switches and 10 strengths");
        let d = SceneParams::default();
        assert!(!ng_any_on(&d) && !native_ng("mo_1_winws", None, &[], &[], &d).active(), "default DLL without keys: Next-Gen off");
    }

    #[test]
    fn toml_keys_default_on_and_clamp() {
        let mut p = SceneParams::default();
        let keys = ["scene_rim", "scene_contact", "scene_bloom", "scene_ssr", "scene_fog", "scene_caustics", "scene_halation", "scene_vignette", "scene_windows", "scene_flare", "scene_air", "scene_aa"];
        assert_eq!(p.set_key("scene", "true"), Ok(true));
        for k in keys {
            assert_eq!(p.set_key(k, "true"), Ok(true), "{}", k);
            assert_eq!(p.set_key(&format!("{}_strength", k), "9"), Ok(true), "{}", k);
        }
        assert!(ng_any_on(&p));
        let n = native_ng("mo_1_winws", None, &[], &[], &p);
        assert!(n.active() && n.on.iter().chain(n.on2.iter()).all(|v| *v == 2.0) && n.on3[0] == 2.0 && n.on3[1] == 2.0, "strengths limited to 2");
        let pairs: Vec<_> = p.toml_pairs().into_iter().map(|(k, _)| k).collect();
        for k in keys {
            assert!(pairs.contains(&k) && pairs.iter().any(|x| *x == format!("{}_strength", k)), "{}", k);
        }
        let mut q = SceneParams::default();
        for (k, v) in p.toml_pairs() {
            assert_eq!(q.set_key(k, &v), Ok(true), "{}", k);
        }
        assert_eq!(p, q);
        // Remaster HD: all the Next-Gen keys of the pack toml on
        let toml = include_str!("../../../tools/nextgen_scene_toml.txt");
        let mut t = SceneParams::default();
        for l in toml.lines().filter(|l| !l.trim_start().starts_with('#') && l.contains('=')) {
            let (k, v) = l.split_once('=').unwrap();
            let _ = t.set_key(k.trim(), v.trim());
        }
        for k in keys {
            let mut one = SceneParams::default();
            let _ = one.set_key(k, "true");
            assert!(ng_any_on(&one));
        }
        assert!(t.rim == 1 && t.contact == 1 && t.bloom == 1 && t.ssr == 1 && t.fog == 1 && t.caustics == 1 && t.halation == 1 && t.vignette == 1 && t.windows == 1 && t.flare == 1);
        let look_toml = include_str!("../../../tools/nextgen_look_toml.txt");
        let mut t3 = SceneParams::default();
        for l in look_toml.lines().filter(|l| !l.trim_start().starts_with('#') && l.contains('=')) {
            let (k, v) = l.split_once('=').unwrap();
            let _ = t3.set_key(k.trim(), v.trim());
        }
        assert!(t3.air == 1 && t3.aa == 1, "live air and 3D AA enabled in pack");
    }

    #[test]
    fn original_all_off() {
        let mut p = ng_all_on();
        crate::master::scene_vanilla(&mut p);
        assert!(!ng_any_on(&p) && !native_ng("mo_1_winws", None, &[], &[], &p).active(), "Master OFF (original): no Next-Gen effects");
        let mut q = ng_all_on();
        q.master = 0;
        assert!(!native_ng("mo_0_ddtws", None, &[], &[], &q).active());
        let mut sv = None;
        let mut r = ng_all_on();
        assert!(!crate::master::scene_all_toggle(&mut r, &mut sv) && !ng_any_on(&r), "F6 also disables Next-Gen");
        assert!(crate::master::scene_all_toggle(&mut r, &mut sv) && ng_any_on(&r), "F6 turns Next-Gen back on");
    }

    /// caustics only on the real seafloor (pulviscolo_subacqueo) or on verified water; NEVER on wet/dry floors
    #[test]
    fn caustics_only_seafloor_and_default_069() {
        let t = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/retrorbis_grim-scene.tsv")).unwrap();
        let (rows, w) = crate::scene::parse_scene(&t);
        assert!(w.is_empty());
        let (parts, w2) = crate::particles::parse_particles(&t);
        assert!(w2.is_empty());
        let groups = crate::particles::group_by_room(parts.clone());
        let p = ng_all_on();
        let sea_rooms = ["ac_0_cnvws", "cy_0_surla", "ea_0_widha", "ps_0_widha", "ps_1_barfg", "ps_2_subla", "ps_4_intro", "su_0_chews", "ul_bk_o", "ul_bk_p"];
        let mut n_sea = 0;
        for room in groups.iter().map(|g| g[0].room.clone()) {
            let pr = crate::particles::room_slice(&groups, &room);
            let row = rows.iter().find(|r| r.room == room);
            let ng = native_ng(&room, row, &[], pr, &p);
            let is_sea_room = sea_rooms.contains(&room.as_str());
            assert_eq!(ng.keyc[3] > 0.5, is_seafloor(pr), "{}", room);
            assert_eq!(ng.keyc[3] > 0.5, is_sea_room, "{}: seabed = only the 10 underwater dust rooms", room);
            assert!(ng.kind == 0, "{}: no verified water outside seabed", room);
            n_sea += is_sea_room as i32;
        }
        assert_eq!(n_sea, 10);
        // Dry rooms with water reflection lines (garage, Blue Casket) or sea mist (Rubacava): zero caustics.
        for room in ["ga_0_elerv", "bi_0_clbws", "cl_0_rubws", "mn_0_noche", "cv_0_crnla", "lu_0_subla", "xb_0_docws"] {
            let row = rows.iter().find(|r| r.room == room);
            let ng = native_ng(room, row, &[], crate::particles::room_slice(&groups, room), &p);
            assert!(ng.keyc[3] == 0.0 && ng.kind == 0, "{}", room);
        }
        // Remaster HD pack: caustics at 0.69, other strengths at 1.00.
        let toml = include_str!("../../../tools/nextgen_scene_tuned_toml.txt");
        let mut tp = SceneParams::default();
        for l in toml.lines().filter(|l| !l.trim_start().starts_with('#') && l.contains('=')) {
            let (k, v) = l.split_once('=').unwrap();
            let _ = tp.set_key(k.trim(), v.trim());
        }
        assert!(tp.caustics == 1 && (tp.caustics_strength - 0.69).abs() < 1e-6 && tp.rim_strength == 1.0 && tp.ssr_strength == 1.0);
        assert!((SceneParams::default().rim_strength - 1.50).abs() < 1e-6);
    }

    /// screen-space reflection ONLY inside the floor/water polygon; rim light only inside the silhouette, soft, little on dark pixels
    #[test]
    fn ssr_inside_floor_only_and_soft_rim() {
        let ssr = FS_NG.split("// 4) Screen-space reflection").nth(1).unwrap().split("// 1) rim light").next().unwrap();
        assert!(ssr.contains("u_npoly >= 3 && inpoly(p)") && !ssr.contains("!(u_npoly"), "SSR strictly inside polygon");
        let rim = FS_NG.split("// 1) rim light").nth(1).unwrap().split("// 3) bloom").next().unwrap();
        assert!(rim.contains("u_on.x > 0.0 && me") && rim.contains("smoothstep(0.0, 0.30, dot(c, LUMA))") && rim.contains("0.34 * u_on.x") && rim.contains("r2 = 5.0 * sc + 2.0"));
        // without a room row no polygon: the SSR cannot turn on
        let n = native_ng("ce_1_stair", None, &[], &[], &ng_all_on());
        assert_eq!(n.npoly, 0);
    }

    #[test]
    fn windows_pilot() {
        assert_eq!(windows_for("MO_1_WINWS.png").len(), 2);
        assert_eq!(windows_for("mo_0_ddtws").len(), 1);
        assert!(windows_for("ha_3_evaws").is_empty() && windows_for("").is_empty());
        let n = native_ng("mo_1_winws", None, &[], &[], &ng_all_on());
        assert!(n.nwin == 2 && n.wdir[0][3] == 1.0 && n.wdir[1][3] == 1.0);
        let mut p = ng_all_on();
        p.windows = 0;
        p.flare = 0;
        assert_eq!(native_ng("mo_1_winws", None, &[], &[], &p).nwin, 0);
        for w in WINDOWS {
            assert!(w.rect[0] < w.rect[2] && w.rect[1] < w.rect[3] && w.len > 0.0 && w.len <= 1.0 && w.dir[1] > 0.0, "{}", w.name);
        }
    }

    #[cfg(feature = "dev-tools")]
    #[test]
    fn shaders_have_effects_and_guards() {
        for s in ["u_on.x > 0.0 && me", "u_on.y > 0.0 && !me", "hi(texture(u_q", "inpoly(p)", "u_keyc.w > 0.5", "isnan(add)", "vec3(1.0, 0.36, 0.14)", "smoothstep(0.06, 0.35, avg)",
                  "u_wdir[k]", "streak", "ghost", "max(lnn, 1.0)".replace("lnn", "u_wdir[k].z").as_str(), "clamp(mul, 0.0, 1.0)"] {
            assert!(FS_NG.contains(s), "{}", s);
        }
        assert!(FS_NGDOWN.contains("u_texel") && FS_NG.ends_with("}\n\0") && FS_NGDOWN.ends_with("}\n\0"));
    }

    /// living air, 3D AA + micro grain, bloom 0.88 with shoulder, seafloor in on4
    #[cfg(feature = "dev-tools")]
    #[test]
    fn air_aa_bloom() {
        for s in ["u_on4.x > 0.0", "u_on4.y > 0.0", "hi(texture(u_q, uv).rgb, 0.88)", "smoothstep(0.62, 0.95, dot(c, LUMA))", "(me && n8 < 8.0) || (!me && n8 > 0.0)", "ga * 2.0"] {
            assert!(FS_NG.contains(s), "{}", s);
        }
        assert!(!FS_NG.contains("rgb, 0.80)"), "no hardcoded 0.80 bloom threshold");
        let mut p = ng_all_on();
        let n = native_ng("mo_0_ddtws", None, &[], &[], &p);
        assert!(n.on4[0] == 1.0 && n.on4[1] == 1.0 && n.on4[2] == 0.0);
        p.air = 0; p.aa = 0;
        let n = native_ng("mo_0_ddtws", None, &[], &[], &p);
        assert!(n.on4[0] == 0.0 && n.on4[1] == 0.0);
        let mut q = ng_all_on();
        crate::master::scene_vanilla(&mut q);
        assert!(!native_ng("mo_0_ddtws", None, &[], &[], &q).active(), "Master OFF: air and AA off too");
    }
    #[cfg(feature = "dev-tools")]
    #[test]
    fn window_table_sanity() {
        use std::collections::HashSet;
        let mut seen = HashSet::new();
        let mut anni = HashSet::new();
        for w in WINDOWS {
            assert!(seen.insert((w.room, w.name)), "doppione {} {}", w.room, w.name);
            let bg = crate::tour_list::BGS.iter().find(|b| b.stem == w.room).unwrap_or_else(|| panic!("invalid room {}", w.room));
            anni.insert(bg.year);
            let [u0, v0, u1, v1] = w.rect;
            assert!(u0 < u1 && v0 < v1 && u0 >= -0.5 && u1 <= 1.5 && v0 >= -0.5 && v1 <= 1.5, "{} {}", w.room, w.name);
            assert!(w.len > 0.0 && w.len <= 1.0 && w.intensity > 0.0 && w.intensity <= 1.0 && w.col.iter().all(|c| (0.0..=1.0).contains(c)));
            assert!((w.dir[0] * w.dir[0] + w.dir[1] * w.dir[1]) > 0.1 && w.dir[1] > 0.0, "fascio verso il basso");
            assert!(windows_for(w.room).len() == WINDOWS.iter().filter(|x| x.room == w.room).count(), "max {} per room", MAX_WIN);
        }
        assert_eq!(anni.len(), 4, "windows span all 4 years");
        assert_eq!(WINDOWS.len(), 23); // + 4 skylights mt_0..mt_3
    }

}
