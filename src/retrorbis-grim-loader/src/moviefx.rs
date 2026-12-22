// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
//! two more runtime shader passes on the movie quad (textured_quad_p patched): debanding with light dithering and CAS sharpening,
//! both before the Look/CRT pass; with movie_fx off, or both boxes off, the output is identical to the plain pass. Never touches the .ogv files.
//! Effects on the HD movies: all verified 4:3 movies (`movie_fx_movies` = "all" minus `movie_fx_exclude`), Degauss only on intro.ogv.
//! (only intro.ogv)
//! Pure host-testable logic (no OpenGL calls): tracks movie fopen -> 1920x1080 RGBA texture allocation,
//! -> until the texture is deleted, other .ogv opened or not used for END_GAP frames), decisions for the effects pass and for the 16:9
//! curve in the movie shader (patched textured_quad_p), shader patch and numeric twin of the curve.
//! With movie_fx = false every state function returns exactly the previous values (test off_is_identity). Our own code.

use crate::wide::Q2;

/// MD5 of Remastered `textured_quad_p` (627 bytes), the single patched movie shader.
pub const MOVIE_QUAD_MD5: &str = "c7ba37ae6c32b4cfe3c4de3109d24871";
/// (movie audit): movies NOT 4:3 pillarbox (content in the side bars / letterbox): credits.ogv, logos.ogv
pub const DEFAULT_EXCLUDE: &str = "credits.ogv, logos.ogv";
/// Startup Degauss applies only to this movie.
pub const DEGAUSS_MOVIE: &str = "intro.ogv";
/// frames after the fopen within which the texture allocation must arrive (in the tester log: same frame)
pub const ALLOC_WINDOW: u32 = 120;
/// frames without an upload nor a quad draw after which the Intro is considered finished (in the tester log: 18 frames between allocation and first frame)
pub const END_GAP: u32 = 300;
/// 4:3 movie image sits in columns 240..1679 (1440 px) of the 1920x1080 texture; sample 242..1677 to avoid soft edges.
pub const TEX_W: f32 = 1920.0;
pub const IMG_X0: f32 = 240.0;
pub const IMG_W: f32 = 1440.0;
pub const SAMPLE_LO: f32 = 242.5;
pub const SAMPLE_HI: f32 = 1677.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MovieCfg {
    /// movie_fx: applies global Look post-processing + intro Degauss to listed movies.
    pub on: bool,
    /// movie_fx_wide: fake 16:9 curve on the movie quad (bottom-switch)
    pub wide: bool,
}

impl MovieCfg {
    pub const OFF: MovieCfg = MovieCfg { on: false, wide: false };
}

/// the name (only the last component) is in the movie_fx_only list (comma separated, case ignored)
pub fn name_listed(only: &str, base: &str) -> bool {
    !base.is_empty() && only.split(',').map(|s| s.trim()).any(|s| !s.is_empty() && s.eq_ignore_ascii_case(base))
}

/// movie_fx_movies = "all" (any .ogv)
pub fn is_all(v: &str) -> bool {
    v.trim().eq_ignore_ascii_case("all")
}

/// the movie receives the effects: in movie_fx_movies (or "all") and NOT in movie_fx_exclude (exclusion wins)
pub fn movie_selected(movies: &str, exclude: &str, base: &str) -> bool {
    !base.is_empty() && !name_listed(exclude, base) && (is_all(movies) || name_listed(movies, base))
}

/// Validates `movie_fx_movies`: "all" or comma-separated `.ogv` filenames.
pub fn movies_valid(v: &str) -> bool {
    is_all(v) || only_valid(v)
}

/// valid movie_fx_exclude: empty or list of .ogv names
pub fn exclude_valid(v: &str) -> bool {
    v.trim().is_empty() || only_valid(v)
}

/// Startup Degauss triggers only for DEGAUSS_MOVIE.
pub fn degauss_movie(base: &str) -> bool {
    base.eq_ignore_ascii_case(DEGAUSS_MOVIE)
}

/// valid list for the toml: .ogv names without path, comma separated
pub fn only_valid(v: &str) -> bool {
    let parts: Vec<&str> = v.split(',').map(|s| s.trim()).collect();
    !parts.is_empty() && parts.iter().all(|s| s.len() >= 5 && crate::moviediag::is_ogv(s.as_bytes()) && !s.contains('/') && !s.contains('\\'))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ev {
    None,
    /// Intro recognised: texture
    Started(u32),
    /// Movie finished: (texture, reason).
    Ended(u32, &'static str),
}

#[derive(Clone, Debug, Default)]
pub struct IntroTrack {
    /// frame of the fopen of a movie in the list, while waiting for the texture
    pub pending: Option<u32>,
    pub name: String,
    /// texture of the movie in progress (0 = none)
    pub tex: u32,
    pub start: u32,
    pub last: u32,
}

impl IntroTrack {
    pub fn active(&self) -> bool {
        self.tex != 0
    }
    fn end(&mut self, why: &'static str) -> Ev {
        if self.tex == 0 {
            return Ev::None;
        }
        let t = self.tex;
        self.tex = 0;
        Ev::Ended(t, why)
    }
    /// fopen of a .ogv (name without path)
    pub fn on_open(&mut self, base: &str, movies: &str, exclude: &str, frame: u32) -> Ev {
        let ev = self.end("another movie was opened");
        if movie_selected(movies, exclude, base) {
            self.pending = Some(frame);
            self.name = base.to_string();
        } else {
            self.pending = None;
        }
        ev
    }
    /// Handles 1920x1080 RGBA glTexImage2D allocation for movie playback.
    pub fn on_alloc(&mut self, tex: u32, frame: u32) -> Ev {
        match self.pending {
            Some(p) if tex != 0 && frame.wrapping_sub(p) <= ALLOC_WINDOW => {
                self.pending = None;
                self.tex = tex;
                self.start = frame;
                self.last = frame;
                Ev::Started(tex)
            }
            _ => Ev::None,
        }
    }
    /// upload o draw of the quad with this texture
    pub fn on_use(&mut self, tex: u32, frame: u32) {
        if tex != 0 && tex == self.tex {
            self.last = frame;
        }
    }
    pub fn on_delete(&mut self, tex: u32) -> Ev {
        if tex != 0 && tex == self.tex {
            return self.end("texture deleted by the engine (end or ESC)");
        }
        Ev::None
    }
    /// Called once per rendered frame.
    pub fn tick(&mut self, frame: u32) -> Ev {
        if let Some(p) = self.pending {
            if frame.wrapping_sub(p) > ALLOC_WINDOW {
                self.pending = None;
            }
        }
        if self.tex != 0 && frame.wrapping_sub(self.last) > END_GAP {
            return self.end("no frame or draw for too long");
        }
        Ev::None
    }
    pub fn is_intro_tex(&self, tex: u32) -> bool {
        tex != 0 && tex == self.tex
    }
}

// ---------------------------------------------------------------- state functions (with cfg off = behaviour as before)

/// does the effects pass run in this frame? Before: only with the scene (scene_now).
pub fn fx_pass_runs(scene: bool, intro: bool, c: MovieCfg) -> bool {
    scene || (c.on && intro)
}

/// Movie frame flag: post-processing uses global Look only (no scene zones or room limits).
pub fn fx_movie_frame(scene: bool, intro: bool, c: MovieCfg) -> bool {
    !scene && c.on && intro
}

/// area of the pass: first = 0 (all the window) with the Q2 active, otherwise fx_area_43. In the frame movie: all the window if the
/// 16:9 curve stretches the 4:3 movie image; otherwise keeps 4:3 pillarbox with pure black sidebars.
pub fn fx_area43(cfg_area43: i32, q2_now: bool, movie_frame: bool, curve: bool) -> i32 {
    if movie_frame {
        return if curve { 0 } else { 1 };
    }
    if q2_now && cfg_area43 != 0 { 0 } else { cfg_area43 }
}

/// 16:9 curve on the draw of a movie quad in the list. Before: never.
pub fn curve_on(c: MovieCfg, intro_quad: bool, q2_on: bool, aspect_ok: bool, patched: bool) -> bool {
    c.on && c.wide && intro_quad && q2_on && aspect_ok && patched
}

/// Triggers startup Degauss on intro.ogv when CRT effects are enabled.
pub fn degauss_at_start(c: MovieCfg, started: bool, fx_crt: bool, degauss_name: bool) -> bool {
    c.on && started && fx_crt && degauss_name
}

// ---------------------------------------------------------------- curve (Rust twin of the shader)

/// uniform of the quad: a = (on, r, S, L), b = (W, Ws, balance, texture width), c = (x0, scale, the, hi) in texture px
pub fn uniforms(q: &Q2, balance: f32, on: bool) -> ([f32; 4], [f32; 4], [f32; 4]) {
    let k = if q.ws > 0.0 { IMG_W / q.ws } else { 1.0 };
    ([if on { 1.0 } else { 0.0 }, q.r, q.s, q.l], [q.w, q.ws, balance, TEX_W], [IMG_X0, k, SAMPLE_LO, SAMPLE_HI])
}

/// Matches `retrorbis_mv_uv` in the shader: maps window X (0..W, pixel center +0.5) -> texture column px.
pub fn src_px(d: f32, a: [f32; 4], b: [f32; 4], c: [f32; 4]) -> f32 {
    let (w, ws, s_, l, r) = (b[0], b[1], a[2], a[3], a[1]);
    let q = |d: f32| (r - (r * r - 2.0 * (r - 1.0) * d / s_).max(0.0).sqrt()) * s_ / (r - 1.0);
    let s = if d <= l {
        q(d)
    } else if d >= w - l {
        ws - q(w - d)
    } else {
        d - (l - s_)
    };
    let t = b[2].clamp(0.0, 1.0);
    let s = s + (d.clamp(0.0, w) * ws / w - s) * t;
    (c[0] + s * c[1]).clamp(c[2], c[3])
}

/// Patch of textured_quad_p (only md5 MOVIE_QUAD_MD5): with retrorbis_mva.x > 0.5 it samples with the 16:9 curve, otherwise exactly as the game does.
/// Default uniform = 0 so every other `textured_quad_p` draw remains untouched.
pub fn patch_movie_quad(src: &str, md5: &str) -> Option<String> {
    if md5 != MOVIE_QUAD_MD5 {
        return None;
    }
    let call = "texture (ps_Texture0, ps_TexCoord)";
    if src.matches(call).count() != 1 || src.matches("void main ()").count() != 1 {
        return None;
    }
    let helper = "uniform vec4 retrorbis_mva;
uniform vec4 retrorbis_mvb;
uniform vec4 retrorbis_mvc;
vec2 retrorbis_mv_uv ()
{
  if (retrorbis_mva.x < 0.5) { return ps_TexCoord; }
  float W = retrorbis_mvb.x; float Ws = retrorbis_mvb.y; float S = retrorbis_mva.z; float L = retrorbis_mva.w; float r = retrorbis_mva.y;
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
  float t = clamp (retrorbis_mvb.z, 0.0, 1.0);
  s = mix (s, clamp (d, 0.0, W) * Ws / W, t);
  float px = clamp (retrorbis_mvc.x + s * retrorbis_mvc.y, retrorbis_mvc.z, retrorbis_mvc.w);
  return vec2 (px / retrorbis_mvb.w, ps_TexCoord.y);
}
";
    let s = src.replace(call, "retrorbis_mv_tex ()");
    Some(s.replacen("void main ()", &format!("{}{}void main ()", helper, post_glsl()), 1))
}


// ---------------------------------------------------------------- debanding + CAS sharpening on the movie quad

/// Texture height of the MoviesHD movies (1920x1080)
pub const TEX_H: f32 = 1080.0;
/// Deband: two rings of 4 taps (a pair of opposite taps, then the pair rotated by 90 degrees), radii in texels (scaled 0.6..1.4 per pixel)
pub const DB_R1: f32 = 3.0;
pub const DB_R2: f32 = 9.0;
/// Deband: a tap counts only when every channel differs from the centre by less than this (1 level = 1/255); soft edge from half of it
pub const DB_THR: f32 = 4.0 / 255.0;
/// Dither: triangular noise of +-1 level, faded out near pure black so black frames stay black
pub const DITHER_FADE_LO: f32 = 0.5 / 255.0;
pub const DITHER_FADE_HI: f32 = 3.0 / 255.0;
/// CAS: result limited to the local 3x3 range widened by this fraction of the range (halo cap); gate on the local range (flat areas, blocks: untouched)
pub const CAS_OVERSHOOT: f32 = 0.15;
pub const CAS_GATE_LO: f32 = 3.0 / 255.0;
pub const CAS_GATE_HI: f32 = 10.0 / 255.0;
/// default movie CAS strength 2.0 (slider "Sharpness movies", toml movie_cas_strength, 0..2: 1.0: 0.40)
pub const CAS_STRENGTH_DEFAULT: f32 = 2.0;
/// maximum CAS strength (slider and toml)
pub const CAS_STRENGTH_MAX: f32 = 2.0;
/// CAS negative-lobe divisor: 8 at strength 0, 5 at 1 (as), then down to this value at 2.
/// It stays above 4, so 1 + 4*w > 0 for every amplitude (no division by zero, no NaN).
pub const CAS_K2: f32 = 4.2;

// ---------------------------------------------------------------- Movie deband strength slider
/// Deband strength slider / toml movie_deband_strength: range and default
pub const DB_STRENGTH_MIN: f32 = 0.5;
pub const DB_STRENGTH_MAX: f32 = 2.0;
pub const DB_STRENGTH_DEFAULT: f32 = 1.0;
/// Deband parameters at the slider minimum (=: threshold 4 levels, radii 3 / 9, full blend), at the default and at the maximum.
/// [threshold in levels, radius 1, radius 2, blend amount]; linear between min..default and default..max.
pub const DB_AT_MIN: [f32; 4] = [4.0, 3.0, 9.0, 1.0];
pub const DB_AT_DEF: [f32; 4] = [8.0, 5.0, 15.0, 1.4];
pub const DB_AT_MAX: [f32; 4] = [10.0, 6.0, 18.0, 1.5];

/// Deband parameters (threshold 0..1, radii in texels, blend amount) for a slider strength; out-of-range values are clamped
pub fn deband_params(s: f32) -> [f32; 4] {
    let s = if s.is_finite() { s.clamp(DB_STRENGTH_MIN, DB_STRENGTH_MAX) } else { DB_STRENGTH_DEFAULT };
    let mut o = [0.0f32; 4];
    for k in 0..4 {
        o[k] = if s <= DB_STRENGTH_DEFAULT {
            let u = (s - DB_STRENGTH_MIN) / (DB_STRENGTH_DEFAULT - DB_STRENGTH_MIN);
            DB_AT_MIN[k] + (DB_AT_DEF[k] - DB_AT_MIN[k]) * u
        } else {
            let u = (s - DB_STRENGTH_DEFAULT) / (DB_STRENGTH_MAX - DB_STRENGTH_DEFAULT);
            DB_AT_DEF[k] + (DB_AT_MAX[k] - DB_AT_DEF[k]) * u
        };
    }
    o[0] /= 255.0;
    o
}

/// CAS negative-lobe divisor for a strength 0..2 (same formula in the shader and in the numeric twin)
pub fn cas_k(cs: f32) -> f32 {
    if cs <= 1.0 { 8.0 + (5.0 - 8.0) * cs } else { 5.0 + (CAS_K2 - 5.0) * (cs.min(CAS_STRENGTH_MAX) - 1.0) }
}

/// Settings of the two new passes (the movie_fx master switch lives in MovieCfg)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PostCfg {
    pub deband: bool,
    pub cas: bool,
    pub cas_strength: f32,
    /// Deband strength slider (0.5..2.0).
    pub deband_strength: f32,
}

impl PostCfg {
    pub const OFF: PostCfg = PostCfg { deband: false, cas: false, cas_strength: 0.0, deband_strength: 0.0 };
}

/// Value of the retrorbis_mvd uniform for one movie quad draw: x = deband (0/1), y = CAS strength (0 = off), z = noise seed,
/// w = deband strength (0 when deband is off). With movie_fx off, or both passes off, everything is 0 and the shader returns the game's own sample (identical to).
/// With movie_fx off, or both passes off, everything is 0 and the shader returns the game's own sample (identical to).
pub fn post_uniform(c: MovieCfg, p: PostCfg, frame: u32) -> [f32; 4] {
    if !c.on {
        return [0.0; 4];
    }
    let cas = if p.cas { p.cas_strength.clamp(0.0, CAS_STRENGTH_MAX) } else { 0.0 };
    let ds = if p.deband { if p.deband_strength.is_finite() { p.deband_strength.clamp(DB_STRENGTH_MIN, DB_STRENGTH_MAX) } else { DB_STRENGTH_DEFAULT } } else { 0.0 };
    [if p.deband { 1.0 } else { 0.0 }, cas, (frame % 4096) as f32, ds]
}

/// the post passes need the patched quad shader to do anything: true when at least one is requested
pub fn post_wanted(c: MovieCfg, p: PostCfg) -> bool {
    c.on && (p.deband || (p.cas && p.cas_strength > 0.0))
}

/// GLSL of the two passes. Written for this project; CAS follows the published description of AMD FidelityFX CAS (MIT licence): 3x3
/// neighbourhood, per-channel amplitude from the min/max headroom, negative-lobe weight on the 4 cross taps.
const POST_GLSL: &str = r#"uniform vec4 retrorbis_mvd;
float retrorbis_mv_hash (vec2 p)
{
  vec3 p3 = fract (vec3 (p.x, p.y, p.x) * 0.1031);
  p3 += dot (p3, p3.yzx + 33.33);
  return fract ((p3.x + p3.y) * p3.z);
}
vec3 retrorbis_mv_tap (vec2 uv)
{
  return texture (ps_Texture0, vec2 (clamp (uv.x, @LOU@, @HIU@), uv.y)).xyz;
}
void retrorbis_mv_acc (vec3 s, vec3 c, float thr, inout vec3 acc, inout float ws)
{
  vec3 d = abs (s - c);
  float w = 1.0 - smoothstep (thr * 0.5, thr, max (d.x, max (d.y, d.z)));
  acc += w * s;
  ws += w;
}
vec4 retrorbis_mv_tex ()
{
  vec2 uv = retrorbis_mv_uv ();
  vec4 c0 = texture (ps_Texture0, uv);
  bool db = retrorbis_mvd.x > 0.5;
  float cs = retrorbis_mvd.y;
  if (!db && cs <= 0.0) { return c0; }
  if (uv.x < @LOU@ || uv.x > @HIU@) { return c0; }
  vec2 t = vec2 (1.0 / @TW@, 1.0 / @TH@);
  vec3 e = c0.xyz;
  vec3 o = e;
  if (db) {
    // deband strength from retrorbis_mvd.w (slider 0.5..2): threshold, radii and blend amount, piecewise linear min..default..max
    float ds = clamp (retrorbis_mvd.w, @SMIN@, @SMAX@);
    vec4 pa = ds <= @SDEF@ ? mix (vec4 (@MIN0@, @MIN1@, @MIN2@, @MIN3@), vec4 (@DEF0@, @DEF1@, @DEF2@, @DEF3@), (ds - @SMIN@) / (@SDEF@ - @SMIN@))
                           : mix (vec4 (@DEF0@, @DEF1@, @DEF2@, @DEF3@), vec4 (@MAX0@, @MAX1@, @MAX2@, @MAX3@), (ds - @SDEF@) / (@SMAX@ - @SDEF@));
    float h1 = retrorbis_mv_hash (gl_FragCoord.xy);
    float h2 = retrorbis_mv_hash (gl_FragCoord.xy + vec2 (91.7, 37.3));
    vec3 acc = e;
    float ws = 1.0;
    for (int i = 0; i < 2; i++) {
      float r = (i == 0 ? pa.y : pa.z) * (0.6 + 0.8 * fract (h2 + 0.5 * float (i)));
      float a = 6.2831853 * fract (h1 + 0.381966 * float (i));
      vec2 e1 = vec2 (cos (a), sin (a)) * r;
      vec2 e2 = vec2 (-e1.y, e1.x);
      retrorbis_mv_acc (retrorbis_mv_tap (uv + e1 * t), e, pa.x, acc, ws);
      retrorbis_mv_acc (retrorbis_mv_tap (uv - e1 * t), e, pa.x, acc, ws);
      retrorbis_mv_acc (retrorbis_mv_tap (uv + e2 * t), e, pa.x, acc, ws);
      retrorbis_mv_acc (retrorbis_mv_tap (uv - e2 * t), e, pa.x, acc, ws);
    }
    o = e + pa.w * (acc / ws - e);
  }
  if (cs > 0.0) {
    vec3 nb = retrorbis_mv_tap (uv + vec2 (0.0, -t.y));
    vec3 nd = retrorbis_mv_tap (uv + vec2 (-t.x, 0.0));
    vec3 nf = retrorbis_mv_tap (uv + vec2 (t.x, 0.0));
    vec3 nh = retrorbis_mv_tap (uv + vec2 (0.0, t.y));
    vec3 na = retrorbis_mv_tap (uv + vec2 (-t.x, -t.y));
    vec3 nc = retrorbis_mv_tap (uv + vec2 (t.x, -t.y));
    vec3 ng = retrorbis_mv_tap (uv + vec2 (-t.x, t.y));
    vec3 ni = retrorbis_mv_tap (uv + vec2 (t.x, t.y));
    vec3 mn = min (min (min (nd, e), min (nf, nb)), nh);
    vec3 mx = max (max (max (nd, e), max (nf, nb)), nh);
    vec3 mn3 = min (mn, min (min (na, nc), min (ng, ni)));
    vec3 mx3 = max (mx, max (max (na, nc), max (ng, ni)));
    vec3 amp = sqrt (clamp (min (mn + mn3, 2.0 - mx - mx3) / max (mx + mx3, vec3 (0.0001)), 0.0, 1.0));
    float ck = cs <= 1.0 ? mix (8.0, 5.0, cs) : mix (5.0, @K2@, min (cs, 2.0) - 1.0);
    vec3 w = amp * (-1.0 / ck);
    vec3 sh = clamp ((w * (nb + nd + nf + nh) + e) / (1.0 + 4.0 * w), 0.0, 1.0);
    vec3 rg = mx3 - mn3;
    sh = clamp (sh, mn3 - @OS@ * rg, mx3 + @OS@ * rg);
    float gate = smoothstep (@GLO@, @GHI@, max (rg.x, max (rg.y, rg.z)));
    o += gate * (sh - e);
  }
  if (db) {
    float nz = (retrorbis_mv_hash (gl_FragCoord.xy + vec2 (retrorbis_mvd.z * 3.1, retrorbis_mvd.z * 1.7)) + retrorbis_mv_hash (gl_FragCoord.yx + vec2 (11.9 + retrorbis_mvd.z * 2.9, retrorbis_mvd.z * 5.3)) - 1.0) / 255.0;
    o += nz * smoothstep (@DLO@, @DHI@, max (o.x, max (o.y, o.z)));
  }
  return vec4 (clamp (o, 0.0, 1.0), c0.w);
}
"#;

fn gl_f(v: f32) -> String {
    format!("{:.8}", v)
}

/// POST_GLSL with the constants filled in (the same Rust constants feed the numeric twin)
pub fn post_glsl() -> String {
    POST_GLSL
        .replace("@LOU@", &gl_f(SAMPLE_LO / TEX_W))
        .replace("@HIU@", &gl_f(SAMPLE_HI / TEX_W))
        .replace("@TW@", &gl_f(TEX_W))
        .replace("@TH@", &gl_f(TEX_H))
        .replace("@SMIN@", &gl_f(DB_STRENGTH_MIN))
        .replace("@SMAX@", &gl_f(DB_STRENGTH_MAX))
        .replace("@SDEF@", &gl_f(DB_STRENGTH_DEFAULT))
        .replace("@MIN0@", &gl_f(DB_AT_MIN[0] / 255.0))
        .replace("@MIN1@", &gl_f(DB_AT_MIN[1]))
        .replace("@MIN2@", &gl_f(DB_AT_MIN[2]))
        .replace("@MIN3@", &gl_f(DB_AT_MIN[3]))
        .replace("@DEF0@", &gl_f(DB_AT_DEF[0] / 255.0))
        .replace("@DEF1@", &gl_f(DB_AT_DEF[1]))
        .replace("@DEF2@", &gl_f(DB_AT_DEF[2]))
        .replace("@DEF3@", &gl_f(DB_AT_DEF[3]))
        .replace("@MAX0@", &gl_f(DB_AT_MAX[0] / 255.0))
        .replace("@MAX1@", &gl_f(DB_AT_MAX[1]))
        .replace("@MAX2@", &gl_f(DB_AT_MAX[2]))
        .replace("@MAX3@", &gl_f(DB_AT_MAX[3]))
        .replace("@K2@", &gl_f(CAS_K2))
        .replace("@OS@", &gl_f(CAS_OVERSHOOT))
        .replace("@GLO@", &gl_f(CAS_GATE_LO))
        .replace("@GHI@", &gl_f(CAS_GATE_HI))
        .replace("@DLO@", &gl_f(DITHER_FADE_LO))
        .replace("@DHI@", &gl_f(DITHER_FADE_HI))
}

// ---------------------------------------------------------------- CAS sharpening on the game scene
// The game draws its 4:3 scene (pre-rendered background + 3D characters, plus our scene pass) into a texture, then presents it on the
// backbuffer with textured_gamma_quad_p. The game's text and UI sprites, the subtitles and imgui are drawn AFTER that present, and our
// Look / grain / aberration / CRT pass runs later still, at the swap. So the CAS lives in the present quad shader (patched like Q2):
// it sharpens only the scene, before every other layer. Same CAS arithmetic as the movie quad (cas_k, 15% halo cap, flat-area gate).

/// Game CAS slider "Game sharpness" / toml game_cas_strength: maximum and default (checkbox "Game sharpening (CAS)" / toml game_cas, on by default)
pub const GAME_CAS_STRENGTH_MAX: f32 = 2.0;
/// default 1.0 (the playtest: game CAS best at 1.00): 0.5
pub const GAME_CAS_STRENGTH_DEFAULT: f32 = 1.0;

/// Clamp a game CAS strength from the toml or the slider (NaN / infinite -> default)
pub fn game_cas_clamp(s: f32) -> f32 {
    if s.is_finite() { s.clamp(0.0, GAME_CAS_STRENGTH_MAX) } else { GAME_CAS_STRENGTH_DEFAULT }
}

/// Value of retrorbis_gcas.x for one draw: the strength only on the game's present quad (draw kind 1 = textured_gamma_quad_p) on the
/// backbuffer (fbo 0) with a recognised full-height quad and the patched shader; 0 everywhere else (sprites, side bands, text, other
/// framebuffers, box off). 0 = the shader returns the game's own sample (identical to).
pub fn game_cas_for_draw(kind: u8, fbo: u32, quad_known: bool, patched: bool, on: bool, strength: f32) -> f32 {
    if kind != 1 || fbo != 0 || !quad_known || !patched || !on {
        return 0.0;
    }
    game_cas_clamp(strength)
}

/// GLSL of the game CAS, inserted in textured_gamma_quad_p after retrorbis_uv() (src/wide.rs). Taps one source texel apart
/// (textureSize of the scene texture), clamped to the edge texels.
const GAME_CAS_GLSL: &str = r#"uniform vec4 retrorbis_gcas;
vec3 retrorbis_gc_tap (vec2 uv, vec2 t)
{
  return texture (ps_Texture0, clamp (uv, 0.5 * t, 1.0 - 0.5 * t)).xyz;
}
vec4 retrorbis_gc_tex ()
{
  vec2 uv = retrorbis_uv ();
  vec4 c0 = texture (ps_Texture0, uv);
  float cs = retrorbis_gcas.x;
  if (cs <= 0.0) { return c0; }
  vec2 t = 1.0 / vec2 (textureSize (ps_Texture0, 0));
  vec3 e = c0.xyz;
  vec3 o = e;
  vec3 nb = retrorbis_gc_tap (uv + vec2 (0.0, -t.y), t);
  vec3 nd = retrorbis_gc_tap (uv + vec2 (-t.x, 0.0), t);
  vec3 nf = retrorbis_gc_tap (uv + vec2 (t.x, 0.0), t);
  vec3 nh = retrorbis_gc_tap (uv + vec2 (0.0, t.y), t);
  vec3 na = retrorbis_gc_tap (uv + vec2 (-t.x, -t.y), t);
  vec3 nc = retrorbis_gc_tap (uv + vec2 (t.x, -t.y), t);
  vec3 ng = retrorbis_gc_tap (uv + vec2 (-t.x, t.y), t);
  vec3 ni = retrorbis_gc_tap (uv + vec2 (t.x, t.y), t);
  vec3 mn = min (min (min (nd, e), min (nf, nb)), nh);
  vec3 mx = max (max (max (nd, e), max (nf, nb)), nh);
  vec3 mn3 = min (mn, min (min (na, nc), min (ng, ni)));
  vec3 mx3 = max (mx, max (max (na, nc), max (ng, ni)));
  vec3 amp = sqrt (clamp (min (mn + mn3, 2.0 - mx - mx3) / max (mx + mx3, vec3 (0.0001)), 0.0, 1.0));
  float ck = cs <= 1.0 ? mix (8.0, 5.0, cs) : mix (5.0, @K2@, min (cs, 2.0) - 1.0);
  vec3 w = amp * (-1.0 / ck);
  vec3 sh = clamp ((w * (nb + nd + nf + nh) + e) / (1.0 + 4.0 * w), 0.0, 1.0);
  vec3 rg = mx3 - mn3;
  sh = clamp (sh, mn3 - @OS@ * rg, mx3 + @OS@ * rg);
  float gate = smoothstep (@GLO@, @GHI@, max (rg.x, max (rg.y, rg.z)));
  o += gate * (sh - e);
  return vec4 (clamp (o, 0.0, 1.0), c0.w);
}
"#;

/// GAME_CAS_GLSL with the constants filled in (the same constants as the movie CAS and the numeric twins)
pub fn game_cas_glsl() -> String {
    GAME_CAS_GLSL
        .replace("@K2@", &gl_f(CAS_K2))
        .replace("@OS@", &gl_f(CAS_OVERSHOOT))
        .replace("@GLO@", &gl_f(CAS_GATE_LO))
        .replace("@GHI@", &gl_f(CAS_GATE_HI))
}

// ---------------------------------------------------------------- movie test launcher from F10 (debug_tools)

/// the 48 .ogv of the HD movies (name without extension), in alphabetical order; the game calls them "<name>.snm" (RunFullscreenMovie)
pub const MOVIE_STEMS: [&str; 48] = ["albinizod", "brunopk", "byebye", "byeruba", "coffrock", "copaldie", "credits", "crushed", "distbeav", "dooropen", "eatbird", "eldepot", "escape", "exodus", "falling", "getshcks", "glotdriv", "greenhse", "hecdie", "hecgetit", "heloruba", "heltrain", "hostage", "intro", "logos", "lol", "loladies", "lsahq", "mnycutfl", "neonlady", "normarae", "oldjob", "plunge", "poseidon", "repmec1c", "repmec3c", "reunion", "shanghai", "stocking", "stump1c", "stump3c", "subsaway", "swtchbrd", "swtchsuc", "swtchuns", "thepearl", "vivamaro", "yr2intro"];

/// Credits and logos are launched directly by the engine (no `.snm` script call) so Lua test launch may not fire.
pub fn script_known(stem: &str) -> bool {
    !matches!(stem, "credits" | "logos")
}

pub fn stem_index(stem: &str) -> Option<usize> {
    MOVIE_STEMS.iter().position(|s| *s == stem)
}

/// Formats movie list for F10 overlay: `name\tflags` entries separated by NUL, double-NUL terminated.
/// (movie_fx_movies / movie_fx_exclude), '0' if excluded; f = '1' if the .snm name is in the game script, '0' otherwise
pub fn test_items(movies: &str, exclude: &str) -> Vec<u8> {
    let mut v = Vec::new();
    for s in MOVIE_STEMS.iter() {
        let fx = movie_selected(movies, exclude, &format!("{}.ogv", s));
        v.extend_from_slice(format!("{}\t{}{}", s, if fx { '1' } else { '0' }, if script_known(s) { '1' } else { '0' }).as_bytes());
        v.push(0);
    }
    v.push(0);
    v
}

/// Test launch Lua snippet (Lua 3.1 globals only) matching the engine fullscreen movie wrapper:
/// `START_CUT_SCENE(); RunFullscreenMovie("<name>.snm"); END_CUT_SCENE()` (pauses music and plays movie).
/// calls StartFullscreenMovie, waits for IsFullscreenMoviePlaying with break_here and resumes. Runs inside start_script (break_here is needed).
pub const LUA_MOVIE: &str = "function retrorbis_mv_go()
  local p
  p = \"#\" .. retrorbis_mv_seq .. \" \"
  retrorbis_mv_status = p .. \"start \" .. retrorbis_mv_name
  if not RunFullscreenMovie or not START_CUT_SCENE or not END_CUT_SCENE or not IsFullscreenMoviePlaying then
    retrorbis_mv_status = p .. \"rejected: game functions missing\"
    return
  end
  if cutSceneLevel and cutSceneLevel > 0 then
    retrorbis_mv_status = p .. \"rejected: scripted scene or movie playing\"
    return
  end
  if IsFullscreenMoviePlaying() then
    retrorbis_mv_status = p .. \"rejected: movie playing\"
    return
  end
  if not system or not system.currentSet or not system.currentActor then
    retrorbis_mv_status = p .. \"rejected: no room or no actor\"
    return
  end
  retrorbis_mv_status = p .. \"step START_CUT_SCENE\"
  START_CUT_SCENE()
  retrorbis_mv_status = p .. \"step RunFullscreenMovie \" .. retrorbis_mv_name
  RunFullscreenMovie(retrorbis_mv_name)
  retrorbis_mv_status = p .. \"step END_CUT_SCENE\"
  END_CUT_SCENE()
  retrorbis_mv_status = p .. \"ok \" .. retrorbis_mv_name .. \" finished\"
end
";

/// Builds Lua chunk for validated movie STEM (whitelist only, never free-form text).
pub fn lua_for_movie(stem: &str, seq: u32) -> Option<String> {
    stem_index(stem)?;
    Some(format!("{}retrorbis_mv_seq = {}\nretrorbis_mv_name = \"{}.snm\"\nstart_script(retrorbis_mv_go)\n", LUA_MOVIE, seq, stem))
}

/// final outcome (command number + "rejected" or "ok")
pub fn mv_final(status: &str, seq: u32) -> bool {
    let p = format!("#{} ", seq);
    status.starts_with(&p) && (status[p.len()..].starts_with("rejected") || status[p.len()..].starts_with("ok "))
}

/// safety gate on the Rust side: only from a normal room in a 3D scene, no movie in progress, no tour/command in progress
pub fn test_gate(room: &str, wide_on: bool, kind: u32, scene_now: bool, film_active: bool, fx_active: bool, busy: bool, tour: bool) -> Result<(), &'static str> {
    if busy {
        return Err("refused: a test movie is still playing");
    }
    if tour {
        return Err("refused: teleport tour running");
    }
    if film_active || fx_active {
        return Err("refused: a movie is playing");
    }
    if room.is_empty() {
        return Err("refused: no room (startup or menu)");
    }
    if !scene_now || (wide_on && kind != 2) {
        return Err("refused: not in a normal 3D room (close menu/inventory/dialogues and retry)");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ON: MovieCfg = MovieCfg { on: true, wide: true };

    #[test]
    fn off_is_identity() {
        // with movie_fx = false every function returns the initial values, for every input combination
        for scene in [false, true] {
            for intro in [false, true] {
                for wide in [false, true] {
                    let c = MovieCfg { on: false, wide };
                    assert_eq!(fx_pass_runs(scene, intro, c), scene);
                    assert!(!fx_movie_frame(scene, intro, c));
                    assert!(!degauss_at_start(c, intro, scene, true));
                    for q2 in [false, true] {
                        for a in [0, 1] {
                            let old = if q2 && a != 0 { 0 } else { a };
                            assert_eq!(fx_area43(a, q2, fx_movie_frame(scene, intro, c), false), old);
                            assert_eq!(fx_area43(a, q2, fx_movie_frame(scene, intro, c), true), old);
                        }
                        for asp in [false, true] {
                            for p in [false, true] {
                                assert!(!curve_on(c, intro, q2, asp, p));
                            }
                        }
                    }
                }
            }
        }
        // and the recognition changes nothing if the name is not in the list
        let mut t = IntroTrack::default();
        assert_eq!(t.on_open("logos.ogv", "intro.ogv", "", 2), Ev::None);
        assert_eq!(t.on_alloc(31, 2), Ev::None);
        assert!(!t.active());
    }

    #[test]
    fn on_states() {
        assert!(fx_pass_runs(false, true, ON) && fx_movie_frame(false, true, ON) && !fx_movie_frame(true, true, ON));
        assert!(!fx_pass_runs(false, false, ON));
        assert_eq!(fx_area43(1, true, true, true), 0);
        assert_eq!(fx_area43(0, true, true, false), 1);
        assert!(curve_on(ON, true, true, true, true));
        assert!(!curve_on(MovieCfg { on: true, wide: false }, true, true, true, true), "16:9 movie checkbox off");
        assert!(!curve_on(ON, true, false, true, true), "Q2 off (or Master F12 off)");
        assert!(!curve_on(ON, true, true, false, true), "non-16:9 window");
        assert!(!curve_on(ON, true, true, true, false), "shader not patched");
        assert!(degauss_at_start(ON, true, true, true) && !degauss_at_start(ON, true, false, true));
        assert!(!degauss_at_start(ON, true, true, false), "Degauss only on Intro");
    }

    #[test]
    fn track_like_playtest_log() {
        // Real playback sequence: fopen intro.ogv at f934 (while another 1920x1080 tex is active), alloc tex 84 at f934,
        // first frame at f952, playback until f7403, texture deleted on ESC.
        let only = "intro.ogv";
        let mut t = IntroTrack::default();
        assert_eq!(t.on_open("logos.ogv", only, "", 2), Ev::None);
        assert_eq!(t.on_alloc(31, 2), Ev::None, "logos are not in the list");
        assert_eq!(t.on_open("intro.ogv", only, "", 934), Ev::None);
        assert_eq!(t.on_alloc(84, 934), Ev::Started(84));
        assert!(t.is_intro_tex(84) && !t.is_intro_tex(17));
        for f in 935..952 {
            assert_eq!(t.tick(f), Ev::None, "18-frame pause before first frame does not end Intro");
        }
        t.on_use(84, 952);
        for f in 953..7403 {
            t.on_use(84, f);
            assert_eq!(t.tick(f), Ev::None);
        }
        assert_eq!(t.on_delete(17), Ev::None);
        assert!(matches!(t.on_delete(84), Ev::Ended(84, _)));
        assert!(!t.active());
        // Same texture ID reused by engine for non-movie content: no longer Intro.
        t.on_use(84, 7500);
        assert!(!t.is_intro_tex(84));
        // texture allocated too late after the fopen: nothing
        assert_eq!(t.on_open("INTRO.OGV", only, "", 8000), Ev::None);
        assert_eq!(t.tick(8000 + ALLOC_WINDOW + 1), Ev::None);
        assert_eq!(t.on_alloc(90, 8000 + ALLOC_WINDOW + 2), Ev::None);
        // timeout and other movie open
        assert_eq!(t.on_open("intro.ogv", only, "", 9000), Ev::None);
        assert_eq!(t.on_alloc(91, 9001), Ev::Started(91));
        assert!(matches!(t.tick(9001 + END_GAP + 1), Ev::Ended(91, _)));
        assert_eq!(t.on_open("intro.ogv", only, "", 9500), Ev::None);
        assert_eq!(t.on_alloc(92, 9500), Ev::Started(92));
        assert!(matches!(t.on_open("ha_2.ogv", only, "", 9600), Ev::Ended(92, _)));
        assert_eq!(t.on_alloc(93, 9600), Ev::None);
    }

    #[test]
    fn only_list() {
        assert!(name_listed("intro.ogv", "intro.ogv") && name_listed("intro.ogv", "Intro.OGV"));
        assert!(name_listed("a.ogv, intro.ogv", "intro.ogv") && !name_listed("intro.ogv", "logos.ogv") && !name_listed("", "intro.ogv"));
        assert!(only_valid("intro.ogv") && only_valid("intro.ogv, ha_2.ogv"));
        assert!(!only_valid("") && !only_valid("intro") && !only_valid("MoviesHD\\intro.ogv") && !only_valid("intro.ogv,"));
    }

    #[test]
    fn all_and_exclude() {
        // "all" minus the exclusion list; the exclusion wins; Degauss only on intro.ogv
        assert!(is_all("all") && is_all(" ALL ") && !is_all("intro.ogv") && !is_all("all_x"));
        for n in ["intro.ogv", "byebye.ogv", "Hostage.OGV", "yr2intro.ogv", "stump3c.ogv"] {
            assert!(movie_selected("all", DEFAULT_EXCLUDE, n), "{}", n);
        }
        for n in ["credits.ogv", "logos.ogv", "LOGOS.ogv", ""] {
            assert!(!movie_selected("all", DEFAULT_EXCLUDE, n), "{}", n);
        }
        assert!(movie_selected("intro.ogv, lol.ogv", DEFAULT_EXCLUDE, "lol.ogv") && !movie_selected("intro.ogv", DEFAULT_EXCLUDE, "lol.ogv"));
        assert!(!movie_selected("intro.ogv", "intro.ogv", "intro.ogv") && movie_selected("all", "", "credits.ogv"));
        assert!(movies_valid("all") && movies_valid("intro.ogv,lol.ogv") && !movies_valid("") && !movies_valid("all_x") && !movies_valid("intro"));
        assert!(exclude_valid("") && exclude_valid(DEFAULT_EXCLUDE) && !exclude_valid("credits") && !exclude_valid("a.ogv,"));
        assert!(exclude_valid(DEFAULT_EXCLUDE) && DEFAULT_EXCLUDE.split(',').count() == 2);
        assert!(degauss_movie("intro.ogv") && degauss_movie("INTRO.ogv") && !degauss_movie("byebye.ogv") && !degauss_movie("yr2intro.ogv"));
    }

    #[test]
    fn track_many_movies() {
        // every fopen of a selected .ogv opens a new movie, same end rules as before
        let (mv, ex) = ("all", DEFAULT_EXCLUDE);
        let mut t = IntroTrack::default();
        assert_eq!(t.on_open("logos.ogv", mv, ex, 2), Ev::None);
        assert_eq!(t.on_alloc(31, 2), Ev::None, "logos.ogv escluso");
        assert_eq!(t.on_open("byebye.ogv", mv, ex, 500), Ev::None);
        assert_eq!(t.on_alloc(40, 500), Ev::Started(40));
        assert_eq!(t.name, "byebye.ogv");
        for f in 501..900 {
            t.on_use(40, f);
            assert_eq!(t.tick(f), Ev::None);
        }
        assert!(matches!(t.on_open("lol.ogv", mv, ex, 1000), Ev::Ended(40, _)), "new movie opened: previous ends");
        assert_eq!(t.on_alloc(41, 1000), Ev::Started(41));
        assert_eq!(t.name, "lol.ogv");
        assert!(matches!(t.on_delete(41), Ev::Ended(41, _)) && !t.active());
        assert_eq!(t.on_open("credits.ogv", mv, ex, 2000), Ev::None);
        assert_eq!(t.on_alloc(42, 2000), Ev::None, "credits.ogv escluso");
        assert!(!t.active());
        assert_eq!(t.on_open("intro.ogv", mv, ex, 3000), Ev::None);
        assert_eq!(t.on_alloc(43, 3000), Ev::Started(43));
        assert!(degauss_movie(&t.name));
        assert!(matches!(t.on_open("credits.ogv", mv, ex, 4000), Ev::Ended(43, _)));
        assert_eq!(t.on_alloc(44, 4000), Ev::None);
        // movie_fx_movies = intro.ogv: as before
        let mut t = IntroTrack::default();
        assert_eq!(t.on_open("byebye.ogv", "intro.ogv", ex, 10), Ev::None);
        assert_eq!(t.on_alloc(7, 10), Ev::None);
        assert_eq!(t.on_open("intro.ogv", "intro.ogv", ex, 20), Ev::None);
        assert_eq!(t.on_alloc(8, 20), Ev::Started(8));
    }

    #[test]
    fn curve_same_as_backgrounds() {
        // Same Q2 curve as backgrounds (S = 360 at 1080p, L = 600, r = 7/3), then column = 240 + s.
        let q = Q2::new(1920.0, 1080.0);
        assert!((q.s - 360.0).abs() < 1e-3 && (q.l - 600.0).abs() < 1e-3 && (q.ws - 1440.0).abs() < 1e-3);
        for t in [0.0f32, 0.25, 0.5] {
            let (a, b, c) = uniforms(&q, t, true);
            for d in (0..1920).map(|x| x as f32 + 0.5) {
                let bg = q.inv_bal(d, t);
                let px = src_px(d, a, b, c);
                assert!((px - (240.0 + bg).clamp(SAMPLE_LO, SAMPLE_HI)).abs() < 1e-3, "t {} d {} {} {}", t, d, px, bg);
                assert!(px >= SAMPLE_LO && px <= SAMPLE_HI, "never outside inner image (soft edges)");
            }
        }
        // Balance 0: inside central core (600..1320) column matches movie 1:1 (exact pixel centers).
        let (a, b, c) = uniforms(&q, 0.0, true);
        for x in 600..1320 {
            assert!((src_px(x as f32 + 0.5, a, b, c) - (x as f32 + 0.5)).abs() < 1e-3);
        }
        // 1440p: same curve scaled by 1440/1920.
        let q = Q2::new(2560.0, 1440.0);
        let (a, b, c) = uniforms(&q, 0.25, true);
        assert!((src_px(1280.0, a, b, c) - 960.0).abs() < 0.01, "center maps to center");
        assert!((src_px(0.5, a, b, c) - SAMPLE_LO).abs() < 0.01 && (src_px(2559.5, a, b, c) - SAMPLE_HI).abs() < 0.01);
    }

    #[test]
    fn patch_only_textured_quad_p() {
        let src = "#version 330\nuniform sampler2D ps_Texture0;\nin vec2 ps_TexCoord;\nout vec4 ps_result;\nvoid main ()\n{\n  ps_result = texture (ps_Texture0, ps_TexCoord);\n}\n";
        assert!(patch_movie_quad(src, "0000").is_none(), "different MD5: no patch");
        assert!(patch_movie_quad(src, crate::wide::GAMMA_QUAD_MD5).is_none());
        let p = patch_movie_quad(src, MOVIE_QUAD_MD5).unwrap();
        assert!(p.contains("retrorbis_mv_tex ()") && p.contains("vec2 uv = retrorbis_mv_uv ();") && p.contains("uniform vec4 retrorbis_mvd;") && p.contains("uniform vec4 retrorbis_mva;") && p.matches("void main ()").count() == 1);
        assert!(p.contains("if (retrorbis_mva.x < 0.5) { return ps_TexCoord; }"), "uniform 0 (default): engine sampling");
        assert!(p.contains("if (!db && cs <= 0.0) { return c0; }"), "retrorbis_mvd at 0 (default): the sample of the game, unchanged path");
        assert!(!p.contains("@"), "all placeholders filled");
        assert!(patch_movie_quad("void main ()\n{}", MOVIE_QUAD_MD5).is_none());
    }

    #[test]
    fn real_shader_and_twin_table() {
        // real source (ref-internal): md5 c7ba37ae, patch + file for glslangValidator; curve table for the Python numeric twin
        let p = "../../ref-internal/remastered/x86/shaders/compiled/textured_quad_p.glsl";
        let Ok(t) = std::fs::read_to_string(p) else { return };
        assert_eq!(crate::md5_of(t.as_bytes()), MOVIE_QUAD_MD5);
        let q = patch_movie_quad(&t, MOVIE_QUAD_MD5).expect("patch");
        let d = "../../tmp/moviefx-twin/glsl";
        if std::fs::create_dir_all(d).is_ok() {
            let _ = std::fs::write(format!("{d}/textured_quad_p_movie_patched.frag"), &q);
            let _ = std::fs::write(format!("{d}/textured_quad_p_movie_patched.md5"), crate::md5_of(q.as_bytes()));
        }
        for other in ["textured_gamma_quad_p", "textured_quad_565_p", "textured_quad_565_linear_p", "text_p", "copy_p"] {
            if let Ok(o) = std::fs::read_to_string(format!("../../ref-internal/remastered/x86/shaders/compiled/{other}.glsl")) {
                assert!(patch_movie_quad(&o, &crate::md5_of(o.as_bytes())).is_none(), "{other}");
            }
        }
        let mut tab = String::from("d\tpx_t0\tpx_t025\n");
        let q2 = Q2::new(1920.0, 1080.0);
        let (a0, b0, c0) = uniforms(&q2, 0.0, true);
        let (a1, b1, c1) = uniforms(&q2, 0.25, true);
        for x in 0..1920 {
            let d = x as f32 + 0.5;
            tab.push_str(&format!("{}\t{:.6}\t{:.6}\n", x, src_px(d, a0, b0, c0), src_px(d, a1, b1, c1)));
        }
        let _ = std::fs::write("../../tmp/moviefx-twin/twin_map.tsv", tab);
    }

    #[test]
    fn game_cas_state() {
        // only the present quad on the backbuffer gets the strength; sprites (bands, UI), text, other FBOs, box off: 0 (= path)
        assert_eq!(GAME_CAS_STRENGTH_DEFAULT, 1.0);
        assert_eq!(CAS_STRENGTH_DEFAULT, 2.0, "D4 A: movie CAS default 2.0");
        assert_eq!(DB_STRENGTH_DEFAULT, 1.0, "D4 A: deband default stays 1.0");
        assert_eq!(game_cas_for_draw(1, 0, true, true, true, 0.5), 0.5);
        assert_eq!(game_cas_for_draw(1, 0, true, true, true, 9.0), 2.0, "clamped to 2");
        assert_eq!(game_cas_for_draw(1, 0, true, true, true, -1.0), 0.0);
        assert_eq!(game_cas_for_draw(1, 0, true, true, true, f32::NAN), GAME_CAS_STRENGTH_DEFAULT);
        for (kind, fbo, quad, patched, on) in [(2u8, 0u32, true, true, true), (3, 0, true, true, true), (0, 0, true, true, true), (1, 5, true, true, true), (1, 0, false, true, true), (1, 0, true, false, true), (1, 0, true, true, false)] {
            assert_eq!(game_cas_for_draw(kind, fbo, quad, patched, on, 2.0), 0.0, "kind {} fbo {} quad {} patched {} on {}", kind, fbo, quad, patched, on);
        }
        let g = game_cas_glsl();
        assert!(!g.contains('@') && g.contains("uniform vec4 retrorbis_gcas;") && g.contains("vec4 retrorbis_gc_tex ()") && g.contains("vec2 uv = retrorbis_uv ();"));
        assert!(g.contains("if (cs <= 0.0) { return c0; }"), "strength 0 = the game's sample (unchanged path)");
        assert!(g.contains(&gl_f(CAS_K2)) && g.contains(&gl_f(CAS_OVERSHOOT)) && g.contains(&gl_f(CAS_GATE_LO)) && g.contains(&gl_f(CAS_GATE_HI)));
        // the CAS block is the movie one, token for token (only the tap function differs)
        let movie = post_glsl();
        let cut = |s: &str| -> String { let a = s.find("vec3 mn = min").unwrap(); let b = s[a..].find("o += gate * (sh - e);").unwrap(); s[a..a + b].split_whitespace().collect::<Vec<_>>().join(" ") };
        assert_eq!(cut(&g), cut(&movie).replace("retrorbis_mv_", "retrorbis_gc_"), "same CAS arithmetic as the movie quad");
    }

    #[test]
    fn post_passes_state() {
        // retrorbis_mvd uniform, defaults and identity when off
        let on = MovieCfg { on: true, wide: true };
        let p = PostCfg { deband: true, cas: true, cas_strength: CAS_STRENGTH_DEFAULT, deband_strength: DB_STRENGTH_DEFAULT };
        assert_eq!(post_uniform(on, p, 7), [1.0, 2.0, 7.0, 1.0], "movie CAS default 2.0");
        assert_eq!(post_uniform(MovieCfg::OFF, p, 7), [0.0; 4], "movie_fx off: the new passes are off too");
        assert_eq!(post_uniform(on, PostCfg::OFF, 7), [0.0, 0.0, 7.0, 0.0], "both boxes off: x = 0 and y = 0 -> shader returns the plain sample");
        assert_eq!(post_uniform(on, PostCfg { deband: false, cas: true, cas_strength: 7.0, deband_strength: 1.0 }, 5000)[1], 2.0, "CAS strength clamped to 2");
        assert_eq!(post_uniform(on, PostCfg { deband: true, cas: false, cas_strength: 1.0, deband_strength: 0.1 }, 5)[3], 0.5, "deband strength clamped to the minimum 0.5");
        assert_eq!(post_uniform(on, PostCfg { deband: true, cas: false, cas_strength: 1.0, deband_strength: 9.0 }, 5)[3], 2.0, "deband strength clamped to the maximum 2");
        assert_eq!(post_uniform(on, PostCfg { deband: false, cas: true, cas_strength: 1.0, deband_strength: 1.5 }, 5)[3], 0.0, "deband box off: deband strength not passed");
        // deband parameters at min = values, default and max
        let q = deband_params(0.5);
        assert!((q[0] - DB_THR).abs() < 1e-7 && q[1] == 3.0 && q[2] == 9.0 && q[3] == 1.0, "slider minimum = original deband {:?}", q);
        let q = deband_params(1.0);
        assert!((q[0] - 8.0 / 255.0).abs() < 1e-7 && q[1] == 5.0 && q[2] == 15.0 && q[3] == 1.4, "{:?}", q);
        let q = deband_params(2.0);
        assert!((q[0] - 10.0 / 255.0).abs() < 1e-7 && q[1] == 6.0 && q[2] == 18.0 && q[3] == 1.5, "{:?}", q);
        assert_eq!(deband_params(f32::NAN), deband_params(1.0));
        assert!((cas_k(0.0) - 8.0).abs() < 1e-6 && (cas_k(1.0) - 5.0).abs() < 1e-6 && (cas_k(2.0) - 4.2).abs() < 1e-6 && cas_k(2.0) > 4.0);
        assert_eq!(post_uniform(on, PostCfg { deband: true, cas: false, cas_strength: 0.9, deband_strength: 1.0 }, 4096)[1], 0.0, "CAS box off: strength ignored");
        assert_eq!(post_uniform(on, p, 4096 + 3)[2], 3.0, "seed wraps");
        assert!(post_wanted(on, p) && post_wanted(on, PostCfg { deband: false, cas: true, cas_strength: 0.1, deband_strength: 1.0 }) && !post_wanted(on, PostCfg::OFF));
        assert!(!post_wanted(MovieCfg::OFF, p) && !post_wanted(on, PostCfg { deband: false, cas: true, cas_strength: 0.0, deband_strength: 1.0 }));
        // the shader text carries the same constants as the numeric twin
        let g = post_glsl();
        assert!(!g.contains('@') && g.contains(&gl_f(DB_AT_DEF[0] / 255.0)) && g.contains(&gl_f(CAS_K2)) && g.contains(&gl_f(CAS_OVERSHOOT)) && g.contains(&gl_f(SAMPLE_LO / TEX_W)) && g.contains(&gl_f(SAMPLE_HI / TEX_W)));
        assert!(g.contains("vec4 retrorbis_mv_tex ()") && g.contains("uniform vec4 retrorbis_mvd;"));
    }

    #[test]
    fn movie_launcher() {
        // 48 unique movie stems sorted, F10 list, Lua test snippet, and safety gate.
        assert_eq!(MOVIE_STEMS.len(), 48);
        let mut v: Vec<&str> = MOVIE_STEMS.to_vec();
        v.sort();
        v.dedup();
        assert_eq!(v, MOVIE_STEMS.to_vec(), "sorted and deduplicated");
        // optional: RETRORBIS_MOVIES_HD = folder with the 48 HD .ogv movies; skipped when unset or missing
        if let Some(rd) = std::env::var("RETRORBIS_MOVIES_HD").ok().and_then(|d| std::fs::read_dir(d).ok()) {
            let mut files: Vec<String> = rd.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| n.ends_with(".ogv")).map(|n| n[..n.len() - 4].to_string()).collect();
            files.sort();
            assert_eq!(files, MOVIE_STEMS.iter().map(|s| s.to_string()).collect::<Vec<_>>(), "matches 48 MoviesHD files");
        }
        assert_eq!(stem_index("intro"), Some(23));
        assert_eq!(stem_index("nope"), None);
        let it = test_items("all", DEFAULT_EXCLUDE);
        let txt = String::from_utf8_lossy(&it).to_string();
        assert!(it.ends_with(&[0, 0]) && txt.split('\0').filter(|x| !x.is_empty()).count() == 48);
        assert!(txt.contains("credits\t00\0") && txt.contains("logos\t00\0") && txt.contains("intro\t11\0") && txt.contains("byebye\t11\0"), "{}", txt);
        let it2 = String::from_utf8_lossy(&test_items("intro.ogv", "")).to_string();
        assert!(it2.contains("intro\t11\0") && it2.contains("byebye\t01\0") && it2.contains("credits\t00\0"));
        assert!(!script_known("credits") && !script_known("logos") && script_known("intro"));
        let l = lua_for_movie("byebye", 7).unwrap();
        assert!(l.contains("retrorbis_mv_seq = 7\n") && l.contains("retrorbis_mv_name = \"byebye.snm\"\n") && l.trim_end().ends_with("start_script(retrorbis_mv_go)"));
        assert!(l.contains("RunFullscreenMovie(retrorbis_mv_name)") && l.contains("START_CUT_SCENE()") && l.contains("END_CUT_SCENE()"));
        assert!(l.contains("cutSceneLevel > 0") && l.contains("IsFullscreenMoviePlaying()"));
        assert!(lua_for_movie("x\nstart_script(a)", 1).is_none() && lua_for_movie("", 1).is_none());
        assert!(mv_final("#7 rejected: movie playing", 7) && mv_final("#7 ok byebye.snm finished", 7));
        assert!(!mv_final("#7 step RunFullscreenMovie byebye.snm", 7) && !mv_final("#6 ok x finished", 7) && !mv_final("#7 start x", 7));
        // gate: normal 3D room yes, everything else no
        assert!(test_gate("ha_2_intls", true, 2, true, false, false, false, false).is_ok());
        assert!(test_gate("ha_2_intls", false, 1, true, false, false, false, false).is_ok(), "16:9 off: kind unused, scene suffices");
        assert!(test_gate("ha_2_intls", true, 1, true, false, false, false, false).is_err(), "menu");
        assert!(test_gate("ha_2_intls", true, 2, false, false, false, false, false).is_err(), "no recent Z");
        assert!(test_gate("", true, 2, true, false, false, false, false).is_err());
        assert!(test_gate("ha_2_intls", true, 2, true, true, false, false, false).is_err() && test_gate("ha_2_intls", true, 2, true, false, true, false, false).is_err());
        assert!(test_gate("ha_2_intls", true, 2, true, false, false, true, false).is_err() && test_gate("ha_2_intls", true, 2, true, false, false, false, true).is_err());
    }
}

// ---------------------------------------------------------------- numeric twin of the post passes (tests only)
// Line-by-line port of POST_GLSL in f32 (bilinear sampling, clamp to edge, texel centres at +0.5). Reads raw RGB24 1920x1080 frames from
// extracted frames (*.rgb), writes the twin report. No frame ever leaves tmp/.
#[cfg(test)]
mod twin_deband {
    use super::*;
    use std::fmt::Write as _;
    /// the movie twin keeps measuring at the default (1.0) so its report stays comparable with earlier reports
    const R5H1_CAS_DEFAULT: f32 = 1.0;

    pub struct Img {
        pub w: usize,
        pub h: usize,
        pub d: Vec<f32>,
    }
    fn fract(x: f32) -> f32 {
        x - x.floor()
    }
    fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
        let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }
    pub fn hash(x: f32, y: f32) -> f32 {
        let mut p3 = [fract(x * 0.1031), fract(y * 0.1031), fract(x * 0.1031)];
        let d = p3[0] * (p3[1] + 33.33) + p3[1] * (p3[2] + 33.33) + p3[2] * (p3[0] + 33.33);
        for v in p3.iter_mut() {
            *v += d;
        }
        fract((p3[0] + p3[1]) * p3[2])
    }
    impl Img {
        fn tex(&self, x: i64, y: i64) -> [f32; 3] {
            let xi = x.clamp(0, self.w as i64 - 1) as usize;
            let yi = y.clamp(0, self.h as i64 - 1) as usize;
            let i = (yi * self.w + xi) * 3;
            [self.d[i], self.d[i + 1], self.d[i + 2]]
        }
        pub fn linear(&self, u: f32, v: f32) -> [f32; 3] {
            let px = u * self.w as f32 - 0.5;
            let py = v * self.h as f32 - 0.5;
            let (x0, y0) = (px.floor(), py.floor());
            let (fx, fy) = (px - x0, py - y0);
            let (x0, y0) = (x0 as i64, y0 as i64);
            let (a, b, c, d) = (self.tex(x0, y0), self.tex(x0 + 1, y0), self.tex(x0, y0 + 1), self.tex(x0 + 1, y0 + 1));
            let mut o = [0.0f32; 3];
            for k in 0..3 {
                let top = a[k] + (b[k] - a[k]) * fx;
                let bot = c[k] + (d[k] - c[k]) * fx;
                o[k] = top + (bot - top) * fy;
            }
            o
        }
    }
    /// range of source texel columns read by the taps (the 4:3 image is columns 240..1679, soft edges 238..241 / 1678..1681)
    pub struct Probe {
        pub min_col: i64,
        pub max_col: i64,
    }
    fn tap(img: &Img, uv: (f32, f32), pr: &mut Probe) -> [f32; 3] {
        let u = uv.0.clamp(SAMPLE_LO / TEX_W, SAMPLE_HI / TEX_W);
        let px = u * img.w as f32 - 0.5;
        // columns that really contribute (weight > 1e-3)
        let fx = px - px.floor();
        let (x0, x1) = if fx < 1e-3 { (px.floor() as i64, px.floor() as i64) } else if fx > 1.0 - 1e-3 { (px.floor() as i64 + 1, px.floor() as i64 + 1) } else { (px.floor() as i64, px.floor() as i64 + 1) };
        pr.min_col = pr.min_col.min(x0);
        pr.max_col = pr.max_col.max(x1);
        img.linear(u, uv.1)
    }
    fn acc_tap(s: [f32; 3], c: [f32; 3], thr: f32, acc: &mut [f32; 3], ws: &mut f32) {
        let m = (0..3).map(|k| (s[k] - c[k]).abs()).fold(0.0f32, f32::max);
        let w = 1.0 - smoothstep(thr * 0.5, thr, m);
        for k in 0..3 {
            acc[k] += w * s[k];
        }
        *ws += w;
    }
    /// retrorbis_mv_tex() for one fragment: uv = sample position (already curved), frag = gl_FragCoord.xy, db / cs / seed / ds = retrorbis_mvd.xyzw
    pub fn shade(img: &Img, uv: (f32, f32), frag: (f32, f32), db: bool, cs: f32, seed: f32, ds: f32, pr: &mut Probe) -> [f32; 3] {
        let c0 = img.linear(uv.0, uv.1);
        if !db && cs <= 0.0 {
            return c0;
        }
        if uv.0 < SAMPLE_LO / TEX_W || uv.0 > SAMPLE_HI / TEX_W {
            return c0;
        }
        let t = (1.0 / TEX_W, 1.0 / TEX_H);
        let e = c0;
        let mut o = e;
        if db {
            let h1 = hash(frag.0, frag.1);
            let h2 = hash(frag.0 + 91.7, frag.1 + 37.3);
            let mut acc = e;
            let mut ws = 1.0f32;
            // same strength mapping as the shader (GLSL mix = a + (b - a) * t)
            let dsc = if ds.is_finite() { ds.clamp(DB_STRENGTH_MIN, DB_STRENGTH_MAX) } else { DB_STRENGTH_DEFAULT };
            let mut pa = [0.0f32; 4];
            for k in 0..4 {
                pa[k] = if dsc <= DB_STRENGTH_DEFAULT {
                    let u = (dsc - DB_STRENGTH_MIN) / (DB_STRENGTH_DEFAULT - DB_STRENGTH_MIN);
                    DB_AT_MIN[k] + (DB_AT_DEF[k] - DB_AT_MIN[k]) * u
                } else {
                    let u = (dsc - DB_STRENGTH_DEFAULT) / (DB_STRENGTH_MAX - DB_STRENGTH_DEFAULT);
                    DB_AT_DEF[k] + (DB_AT_MAX[k] - DB_AT_DEF[k]) * u
                };
            }
            pa[0] /= 255.0;
            for i in 0..2 {
                let r = (if i == 0 { pa[1] } else { pa[2] }) * (0.6 + 0.8 * fract(h2 + 0.5 * i as f32));
                let a = 6.2831853 * fract(h1 + 0.381966 * i as f32);
                let e1 = (a.cos() * r, a.sin() * r);
                let e2 = (-e1.1, e1.0);
                for (dx, dy) in [(e1.0, e1.1), (-e1.0, -e1.1), (e2.0, e2.1), (-e2.0, -e2.1)] {
                    let s = tap(img, (uv.0 + dx * t.0, uv.1 + dy * t.1), pr);
                    acc_tap(s, e, pa[0], &mut acc, &mut ws);
                }
            }
            for k in 0..3 {
                o[k] = e[k] + pa[3] * (acc[k] / ws - e[k]);
            }
        }
        if cs > 0.0 {
            let g = |dx: f32, dy: f32, pr: &mut Probe| tap(img, (uv.0 + dx * t.0, uv.1 + dy * t.1), pr);
            let nb = g(0.0, -1.0, pr);
            let nd = g(-1.0, 0.0, pr);
            let nf = g(1.0, 0.0, pr);
            let nh = g(0.0, 1.0, pr);
            let na = g(-1.0, -1.0, pr);
            let nc = g(1.0, -1.0, pr);
            let ng = g(-1.0, 1.0, pr);
            let ni = g(1.0, 1.0, pr);
            // the CAS arithmetic moved to cas_delta (shared with the game twin), same operations in the same order
            let dl = cas_delta(e, [nb, nd, nf, nh, na, nc, ng, ni], cs);
            for k in 0..3 {
                o[k] += dl[k];
            }
        }
        if db {
            let nz = (hash(frag.0 + seed * 3.1, frag.1 + seed * 1.7) + hash(frag.1 + 11.9 + seed * 2.9, frag.0 + seed * 5.3) - 1.0) / 255.0;
            let f = smoothstep(DITHER_FADE_LO, DITHER_FADE_HI, o[0].max(o[1]).max(o[2]));
            for k in 0..3 {
                o[k] += nz * f;
            }
        }
        [o[0].clamp(0.0, 1.0), o[1].clamp(0.0, 1.0), o[2].clamp(0.0, 1.0)]
    }

    /// CAS of one pixel, the shader block line by line (movie quad and game present quad share it).
    /// n = [nb, nd, nf, nh, na, nc, ng, ni]; returns gate * (sharpened - centre), to be added to the pixel.
    pub fn cas_delta(e: [f32; 3], n: [[f32; 3]; 8], cs: f32) -> [f32; 3] {
        let [nb, nd, nf, nh, na, nc, ng, ni] = n;
        let mut rgmax = 0.0f32;
        let mut sh = [0.0f32; 3];
        for k in 0..3 {
            let mn = nd[k].min(e[k]).min(nf[k].min(nb[k])).min(nh[k]);
            let mx = nd[k].max(e[k]).max(nf[k].max(nb[k])).max(nh[k]);
            let mn3 = mn.min(na[k].min(nc[k]).min(ng[k].min(ni[k])));
            let mx3 = mx.max(na[k].max(nc[k]).max(ng[k].max(ni[k])));
            let amp = ((mn + mn3).min(2.0 - mx - mx3) / (mx + mx3).max(0.0001)).clamp(0.0, 1.0).sqrt();
            let w = amp * (-1.0 / cas_k(cs));
            assert!(1.0 + 4.0 * w > 0.0 && w.is_finite() && amp.is_finite(), "CAS denominator stays positive");
            let s = (((w * (nb[k] + nd[k] + nf[k] + nh[k]) + e[k]) / (1.0 + 4.0 * w)).clamp(0.0, 1.0)).clamp(mn3 - CAS_OVERSHOOT * (mx3 - mn3), mx3 + CAS_OVERSHOOT * (mx3 - mn3));
            sh[k] = s;
            rgmax = rgmax.max(mx3 - mn3);
        }
        let gate = smoothstep(CAS_GATE_LO, CAS_GATE_HI, rgmax);
        let mut d = [0.0f32; 3];
        for k in 0..3 {
            d[k] = gate * (sh[k] - e[k]);
        }
        d
    }

    /// retrorbis_gc_tex at a texel centre (present quad 1:1 with the scene texture): taps clamped to the edge texels
    pub fn shade_game(img: &Img, x: i64, y: i64, cs: f32) -> [f32; 3] {
        let e = img.tex(x, y);
        if cs <= 0.0 {
            return e;
        }
        let g = |dx: i64, dy: i64| img.tex(x + dx, y + dy);
        let d = cas_delta(e, [g(0, -1), g(-1, 0), g(1, 0), g(0, 1), g(-1, -1), g(1, -1), g(-1, 1), g(1, 1)], cs);
        let o = [(e[0] + d[0]).clamp(0.0, 1.0), (e[1] + d[1]).clamp(0.0, 1.0), (e[2] + d[2]).clamp(0.0, 1.0)];
        assert!(o.iter().all(|v| v.is_finite()), "game CAS output finite (no NaN)");
        o
    }

    fn load(path: &std::path::Path) -> Option<(Img, Vec<u8>)> {
        let raw = std::fs::read(path).ok()?;
        if raw.len() != 1920 * 1080 * 3 {
            return None;
        }
        Some((Img { w: 1920, h: 1080, d: raw.iter().map(|b| *b as f32 / 255.0).collect() }, raw))
    }
    fn luma8(rgb: &[u8], i: usize) -> i32 {
        (0.2126 * rgb[i * 3] as f32 + 0.7152 * rgb[i * 3 + 1] as f32 + 0.0722 * rgb[i * 3 + 2] as f32).round() as i32
    }
    /// whole frame through shade() at 1:1 (window = texture, identity curve); output quantised like an 8-bit unorm framebuffer
    fn run(img: &Img, db: bool, cs: f32, seed: f32, pr: &mut Probe) -> Vec<u8> {
        run_ds(img, db, cs, seed, DB_STRENGTH_DEFAULT, pr)
    }
    fn run_ds(img: &Img, db: bool, cs: f32, seed: f32, ds: f32, pr: &mut Probe) -> Vec<u8> {
        let mut out = vec![0u8; img.w * img.h * 3];
        for y in 0..img.h {
            for x in 0..img.w {
                let uv = ((x as f32 + 0.5) / img.w as f32, (y as f32 + 0.5) / img.h as f32);
                let o = shade(img, uv, (x as f32 + 0.5, (img.h - 1 - y) as f32 + 0.5), db, cs, seed, ds, pr);
                for k in 0..3 {
                    out[(y * img.w + x) * 3 + k] = (o[k] * 255.0 + 0.5) as u8;
                }
            }
        }
        out
    }
    /// per-pixel min/max over a (2r+1) square, separable
    fn range_box(v: &[i32], w: usize, h: usize, r: usize) -> (Vec<i32>, Vec<i32>) {
        let (mut mn, mut mx) = (vec![0i32; w * h], vec![0i32; w * h]);
        let (mut tn, mut tx) = (vec![0i32; w * h], vec![0i32; w * h]);
        for y in 0..h {
            for x in 0..w {
                let (a, b) = (x.saturating_sub(r), (x + r).min(w - 1));
                let (mut lo, mut hi) = (i32::MAX, i32::MIN);
                for xx in a..=b {
                    lo = lo.min(v[y * w + xx]);
                    hi = hi.max(v[y * w + xx]);
                }
                tn[y * w + x] = lo;
                tx[y * w + x] = hi;
            }
        }
        for y in 0..h {
            let (a, b) = (y.saturating_sub(r), (y + r).min(h - 1));
            for x in 0..w {
                let (mut lo, mut hi) = (i32::MAX, i32::MIN);
                for yy in a..=b {
                    lo = lo.min(tn[yy * w + x]);
                    hi = hi.max(tx[yy * w + x]);
                }
                mn[y * w + x] = lo;
                mx[y * w + x] = hi;
            }
        }
        (mn, mx)
    }

    /// game CAS twin on real gameplay screenshots from the playtests (previous ref-internal playtest folders, F8 PNGs).
    /// The centre 4:3 crop (1920x1440 at 1440p = the size of the scene texture) stands in for the scene texture (it already carries the
    /// game's text, if any, and the outer quarters went through Q2: the numbers are indicative for the real scene). Every 4th screenshot.
    /// Report: written under tmp/. Nothing is written next to the frames, no frame leaves ref-internal.
    #[test]
    fn game_cas_numeric_twin() {
        let mut files: Vec<std::path::PathBuf> = Vec::new();
        for d in ["../../ref-internal/playtest-v0.18.0-p3/retrorbis-screens", "../../ref-internal/playtest-v0.18.0-p4/retrorbis-screens"] {
            if let Ok(rd) = std::fs::read_dir(d) {
                let mut v: Vec<_> = rd
                    .filter_map(|e| e.ok())
                    .map(|e| e.path())
                    .filter(|p| {
                        let n = p.file_name().unwrap().to_string_lossy().to_string();
                        n.ends_with(".png") && !n.contains("_cov") && !n.contains("_mask")
                    })
                    .collect();
                v.sort();
                files.extend(v.into_iter().step_by(4));
            }
        }
        if files.is_empty() {
            return;
        }
        let mut rep = String::new();
        let fails = std::cell::Cell::new(0usize);
        let ck = |ok: bool, what: String, rep: &mut String| {
            if !ok {
                fails.set(fails.get() + 1);
            }
            let _ = writeln!(rep, "{}{}", if ok { "PASS " } else { "FAIL " }, what);
        };
        let strengths = [0.5f32, 1.0, 2.0];
        let mut gain_sum = [0.0f64; 3];
        let mut gain_n = [0usize; 3];
        let mut over_max = [0.0f32; 3];
        let mut over_lv = [0i32; 3];
        let mut flat_max = [0.0f64; 3];
        let mut ident = 0usize;
        let mut nfr = 0usize;
        for p in &files {
            let name = p.file_stem().unwrap().to_string_lossy().to_string();
            let Ok(bytes) = std::fs::read(p) else { continue };
            let im = match crate::png::decode(&bytes) {
                Ok(i) => i,
                Err(e) => {
                    ck(false, format!("{}: PNG decode failed: {}", name, e), &mut rep);
                    continue;
                }
            };
            let (fw, fh) = (im.width as usize, im.height as usize);
            let (w, h) = (fh * 4 / 3, fh);
            if w > fw || w < 64 {
                continue;
            }
            nfr += 1;
            let x0 = (fw - w) / 2;
            let mut raw = vec![0u8; w * h * 3];
            for y in 0..h {
                for x in 0..w {
                    for k in 0..3 {
                        raw[(y * w + x) * 3 + k] = im.rgba[(y * fw + x0 + x) * 4 + k];
                    }
                }
            }
            let img = Img { w, h, d: raw.iter().map(|b| *b as f32 / 255.0).collect() };
            let run_g = |img: &Img, cs: f32| -> Vec<u8> {
                let mut out = vec![0u8; img.w * img.h * 3];
                for y in 0..img.h {
                    for x in 0..img.w {
                        let o = shade_game(img, x as i64, y as i64, cs);
                        for k in 0..3 {
                            out[(y * img.w + x) * 3 + k] = (o[k] * 255.0 + 0.5) as u8;
                        }
                    }
                }
                out
            };
            // 1. box off: the uniform is 0 whatever the slider says, and the output is the input on every byte (path)
            let u_off = game_cas_for_draw(1, 0, true, true, false, 2.0);
            let off = run_g(&img, u_off);
            let id_ok = off == raw && u_off == 0.0;
            if id_ok {
                ident += 1;
            }
            ck(id_ok, format!("{}: game CAS box off (slider 2.0) = identical to the input ({}x{} crop, all {} bytes)", name, w, h, raw.len()), &mut rep);
            // 2. edge gain, halo overshoot against the cap, flat areas, at 0.5 (default) / 1.0 / 2.0
            let n = w * h;
            let l_in: Vec<i32> = (0..n).map(|i| luma8(&raw, i)).collect();
            let (mn3, mx3) = range_box(&l_in, w, h, 1);
            for (si, cs) in strengths.iter().enumerate() {
                let o = run_g(&img, *cs);
                let l_c: Vec<i32> = (0..n).map(|i| luma8(&o, i)).collect();
                let (mut gi, mut go, mut ne) = (0.0f64, 0.0f64, 0usize);
                let (mut mo, mut mol, mut mex) = (0.0f32, 0i32, -9.0f32);
                let (mut flat_s, mut flat_n) = (0.0f64, 0usize);
                for y in 1..h - 1 {
                    for x in 1..w - 1 {
                        let i = y * w + x;
                        let g_in = (l_in[i + 1] - l_in[i - 1]).abs().max((l_in[i + w] - l_in[i - w]).abs());
                        let g_out = (l_c[i + 1] - l_c[i - 1]).abs().max((l_c[i + w] - l_c[i - w]).abs());
                        if g_in >= 24 {
                            gi += g_in as f64;
                            go += g_out as f64;
                            ne += 1;
                        }
                        for k in 0..3 {
                            let (mut lo, mut hi) = (255i32, 0i32);
                            for dy in [-1i64, 0, 1] {
                                for dx in [-1i64, 0, 1] {
                                    let v = raw[((i as i64 + dy * w as i64 + dx) as usize) * 3 + k] as i32;
                                    lo = lo.min(v);
                                    hi = hi.max(v);
                                }
                            }
                            let ov = (o[i * 3 + k] as i32 - hi).max(lo - o[i * 3 + k] as i32).max(0);
                            mol = mol.max(ov);
                            if hi - lo >= 32 {
                                mo = mo.max(ov as f32 / (hi - lo) as f32);
                            }
                            mex = mex.max(ov as f32 - CAS_OVERSHOOT * (hi - lo) as f32);
                        }
                        if mx3[i] - mn3[i] <= 2 {
                            flat_n += 1;
                            flat_s += (l_c[i] - l_in[i]).abs() as f64;
                        }
                    }
                }
                let gain = if gi > 0.0 { go / gi } else { 1.0 };
                let fl = if flat_n > 0 { flat_s / flat_n as f64 } else { 0.0 };
                let _ = writeln!(rep, "INFO {}: game CAS {:.1}: edge gradient gain x{:.3} over {} edge px, max overshoot {:.3} of the local range (ranges >= 32 lv, cap {:.2}) / {} lv absolute, worst excess over the cap {:.2} lv, flat areas mean |change| {:.4} lv", name, cs, gain, ne, mo, CAS_OVERSHOOT, mol, mex, fl);
                if ne > 500 {
                    gain_sum[si] += gain;
                    gain_n[si] += 1;
                }
                over_max[si] = over_max[si].max(mo);
                over_lv[si] = over_lv[si].max(mol);
                flat_max[si] = flat_max[si].max(fl);
                ck(mo <= CAS_OVERSHOOT + 0.02 && mex <= 1.0, format!("{}: game CAS {:.1} halo: overshoot {:.3} <= cap {:.2} (+0.02), excess over the cap {:.2} lv <= 1.0 (rounding)", name, cs, mo, CAS_OVERSHOOT, mex), &mut rep);
                ck(gain >= 1.0, format!("{}: game CAS {:.1} sharpens (edge gain x{:.3} >= 1)", name, cs, gain), &mut rep);
                ck(fl < 0.25, format!("{}: game CAS {:.1} leaves flat areas alone (mean |change| {:.4} lv < 0.25)", name, cs, fl), &mut rep);
            }
            // 3. text / UI: the game draws them after the present, so they cover the sharpened scene as they covered the plain one.
            //    Synthetic subtitle strokes (white 3 px, black 1 px outline) over the bottom of the frame: drawn after the CAS (our order)
            //    they are identical; with the CAS after the text (a swap-time pass) count how many stroke / outline px would change.
            let tm: Vec<u8> = (0..n).map(|i| {
                let (x, y) = (i % w, i / w);
                if y + 160 < h || y + 100 >= h || x < w / 4 || x >= 3 * w / 4 { return 0; }
                match (x - w / 4) % 9 { 1..=3 => 2, 0 | 4 => 1, _ => 0 }
            }).collect();
            let compose = |src: &Vec<u8>| -> Vec<u8> {
                let mut c = src.clone();
                for i in 0..n {
                    if tm[i] > 0 {
                        let v = if tm[i] == 2 { 255 } else { 0 };
                        for k in 0..3 {
                            c[i * 3 + k] = v;
                        }
                    }
                }
                c
            };
            let cas_def = run_g(&img, GAME_CAS_STRENGTH_DEFAULT);
            let ours = compose(&cas_def);
            let plain = compose(&raw);
            let text_same = (0..n).filter(|i| tm[*i] > 0).all(|i| (0..3).all(|k| ours[i * 3 + k] == plain[i * 3 + k]));
            ck(text_same && (0..n).any(|i| tm[i] > 0), format!("{}: text drawn after the present: every text / outline px identical with the game CAS at {:.2}", name, GAME_CAS_STRENGTH_DEFAULT), &mut rep);
            let ci = Img { w, h, d: plain.iter().map(|b| *b as f32 / 255.0).collect() };
            let wrong = run_g(&ci, 2.0);
            let (mut ch, mut tot, mut mx) = (0usize, 0usize, 0i32);
            for i in 0..n {
                if tm[i] > 0 {
                    tot += 1;
                    let d = (0..3).map(|k| (wrong[i * 3 + k] as i32 - plain[i * 3 + k] as i32).abs()).max().unwrap();
                    if d > 0 {
                        ch += 1;
                    }
                    mx = mx.max(d);
                }
            }
            let _ = writeln!(rep, "INFO {}: if the CAS ran after the text (swap-time pass, strength 2.0): {} of {} text / outline px would change, max {} lv", name, ch, tot, mx);
        }
        let g = |si: usize| if gain_n[si] > 0 { gain_sum[si] / gain_n[si] as f64 } else { 1.0 };
        let _ = writeln!(rep, "R5I GAME CAS: frames {} | box off identical {}/{} | edge gain x{:.3} (0.5 default) / x{:.3} (1.0) / x{:.3} (2.0) | max overshoot {:.3} / {:.3} / {:.3} of range (cap {:.2}), {} / {} / {} lv absolute | max flat change {:.4} lv | fails {}",
            nfr, ident, nfr, g(0), g(1), g(2), over_max[0], over_max[1], over_max[2], CAS_OVERSHOOT, over_lv[0], over_lv[1], over_lv[2], flat_max[0].max(flat_max[1]).max(flat_max[2]), fails.get());
        let _ = std::fs::create_dir_all("../../tmp/moviefx-twin");
        let _ = std::fs::write("../../tmp/moviefx-twin/twin_game.txt", &rep);
        assert!(nfr > 0, "no gameplay frame decoded");
        assert_eq!(fails.get(), 0, "game CAS twin: {} checks failed, see tmp/moviefx-twin/twin_game.txt", fails.get());
    }

    #[test]
    fn post_numeric_twin() {
        let dir = std::path::Path::new("../../tmp/moviefx-twin/frames");
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        let mut files: Vec<_> = rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().map(|x| x == "rgb").unwrap_or(false)).collect();
        files.sort();
        if files.is_empty() {
            return;
        }
        let mut rep = String::new();
        let fails = std::cell::Cell::new(0usize);
        let ck = |ok: bool, what: String, rep: &mut String| {
            if !ok {
                fails.set(fails.get() + 1);
            }
            let _ = writeln!(rep, "{}{}", if ok { "PASS " } else { "FAIL " }, what);
        };
        let (w, h) = (1920usize, 1080usize);
        let mut tot_run_b = 0.0f64;
        let mut tot_run_a = 0.0f64;
        let mut tot_n = 0usize;
        let (mut tot_coh_b, mut tot_coh_a) = (0.0f64, 0.0f64);
        let mut frames_with_bands = 0;
        let mut max_over = 0.0f32;
        let mut max_over_levels = 0i32;
        let mut gain_sum = 0.0f64;
        let mut gain_n = 0;
        let mut flat_max = 0.0f64;
        for p in &files {
            let Some((img, raw)) = load(p) else { continue };
            let name = p.file_stem().unwrap().to_string_lossy().to_string();
            // 1. identity with both passes off (for every pixel)
            let mut pr = Probe { min_col: i64::MAX, max_col: i64::MIN };
            let off = run(&img, false, 0.0, 5.0, &mut pr);
            ck(off == raw, format!("{}: both boxes off = identical to the input frame (all {} bytes)", name, raw.len()), &mut rep);
            // 2. deband only
            let mut pr_db = Probe { min_col: i64::MAX, max_col: i64::MIN };
            let db = run(&img, true, 0.0, 5.0, &mut pr_db);
            // 3. CAS only (strength 0.4 = default, and 1.0 = slider maximum)
            let mut pr_cas = Probe { min_col: i64::MAX, max_col: i64::MIN };
            let cas = run(&img, false, R5H1_CAS_DEFAULT, 5.0, &mut pr_cas);
            let mut pr_c1 = Probe { min_col: i64::MAX, max_col: i64::MIN };
            let cas1 = run(&img, false, 1.0, 5.0, &mut pr_c1);
            let mut pr_both = Probe { min_col: i64::MAX, max_col: i64::MIN };
            let both = run(&img, true, R5H1_CAS_DEFAULT, 5.0, &mut pr_both);
            // columns 0..241 and 1678..1919 are never touched by the passes (centre skipped) and taps never read outside 242..1677
            let outside_same = |o: &Vec<u8>| (0..h).all(|y| (0..242).chain(1678..w).all(|x| (0..3).all(|k| o[(y * w + x) * 3 + k] == raw[(y * w + x) * 3 + k])));
            ck(outside_same(&db) && outside_same(&cas) && outside_same(&both), format!("{}: side bars (columns <242 and >1677) untouched by deband, CAS and both", name), &mut rep);
            let probes_ok = [&pr_db, &pr_cas, &pr_c1, &pr_both].iter().all(|p| p.min_col >= 242 && p.max_col <= 1677);
            ck(probes_ok, format!("{}: taps read only texel columns {}..{} (4:3 image, never the soft edges / bars)", name, pr_both.min_col, pr_both.max_col), &mut rep);
            // luma planes
            let n = w * h;
            let l_in: Vec<i32> = (0..n).map(|i| luma8(&raw, i)).collect();
            let l_db: Vec<i32> = (0..n).map(|i| luma8(&db, i)).collect();
            // 4. banding metric: dark smooth region = 17x17 luma range 1..4, luma 2..90, inside the image columns
            let (mn17, mx17) = range_box(&l_in, w, h, 8);
            let mask: Vec<bool> = (0..n).map(|i| { let x = i % w; x >= 250 && x < 1670 && l_in[i] >= 2 && l_in[i] <= 90 && mx17[i] - mn17[i] >= 1 && mx17[i] - mn17[i] <= 4 }).collect();
            let m = mask.iter().filter(|b| **b).count();
            let runs = |l: &Vec<i32>| -> f64 {
                let mut nr = 0usize;
                for y in 0..h {
                    let mut prev: Option<i32> = None;
                    for x in 0..w {
                        let i = y * w + x;
                        if mask[i] {
                            if prev != Some(l[i]) {
                                nr += 1;
                            }
                            prev = Some(l[i]);
                        } else {
                            prev = None;
                        }
                    }
                }
                if nr == 0 { 0.0 } else { m as f64 / nr as f64 }
            };
            if m >= 3000 {
                let (rb, ra) = (runs(&l_in), runs(&l_db));
                let (mut s, mut s2, mut sh) = (0i64, 0i64, 0i64);
                for i in 0..n {
                    if mask[i] {
                        let d = (l_db[i] - l_in[i]) as i64;
                        s += d.abs();
                        s2 += d * d;
                        sh += d;
                    }
                }
                // staircase contours: a 1-level step that continues on the next 2 rows (banding is a long contour, dither noise is not)
                let coh = |l: &Vec<i32>| -> f64 {
                    let mut c = 0usize;
                    for y in 0..h - 2 {
                        for x in 0..w - 1 {
                            let i = y * w + x;
                            if mask[i] {
                                let s = l[i + 1] - l[i];
                                if s != 0 && s == l[i + w + 1] - l[i + w] && s == l[i + 2 * w + 1] - l[i + 2 * w] {
                                    c += 1;
                                }
                            }
                        }
                    }
                    1000.0 * c as f64 / m as f64
                };
                let (cb, ca) = (coh(&l_in), coh(&l_db));
                let _ = writeln!(rep, "INFO {}: staircase contours (a step repeated on 3 rows) per 1000 dark smooth px: {:.1} before -> {:.1} after", name, cb, ca);
                let _ = writeln!(rep, "INFO {}: dark smooth px {} ({:.1}%): mean horizontal run of equal luma {:.1} px before -> {:.1} px after deband; mean |change| {:.2} lv, RMS {:.2} lv, mean shift {:+.3} lv", name, m, 100.0 * m as f64 / n as f64, rb, ra, s as f64 / m as f64, (s2 as f64 / m as f64).sqrt(), sh as f64 / m as f64);
                if rb >= 6.0 {
                    frames_with_bands += 1;
                    tot_run_b += rb * m as f64;
                    tot_run_a += ra * m as f64;
                    tot_n += m;
                    tot_coh_b += cb * m as f64;
                    tot_coh_a += ca * m as f64;
                    ck(ca < cb * 0.5, format!("{}: staircase contours halved or better ({:.1} -> {:.1} per 1000 px)", name, cb, ca), &mut rep);
                    ck(ra < rb * 0.6, format!("{}: banding runs shortened (run {:.1} -> {:.1} px, needs < 60% of before)", name, rb, ra), &mut rep);
                }
                ck((s2 as f64 / m as f64).sqrt() < 1.5 && (sh as f64 / m as f64).abs() < 0.35, format!("{}: deband change in smooth dark areas small (RMS {:.2} lv < 1.5, shift {:+.3} lv)", name, (s2 as f64 / m as f64).sqrt(), sh as f64 / m as f64), &mut rep);
            } else {
                let _ = writeln!(rep, "INFO {}: only {} dark smooth px: banding metric n/a for this frame", name, m);
            }
            // 5. deband keeps real edges: pixels with a luma gradient >= 24 levels
            let (mut ed_n, mut ed_s) = (0usize, 0i64);
            for y in 1..h - 1 {
                for x in 250..1670 {
                    let i = y * w + x;
                    let g = (l_in[i + 1] - l_in[i - 1]).abs().max((l_in[i + w] - l_in[i - w]).abs());
                    if g >= 24 {
                        ed_n += 1;
                        ed_s += (l_db[i] - l_in[i]).abs() as i64;
                    }
                }
            }
            if ed_n > 500 {
                ck(ed_s as f64 / (ed_n as f64) < 3.0, format!("{}: deband keeps strong edges (mean |change| {:.2} lv over {} edge px, < 3.0)", name, ed_s as f64 / ed_n as f64, ed_n), &mut rep);
            }
            // 6. CAS: sharpness gain on edges, overshoot beyond the local 3x3 range (halo), flat areas untouched
            for (tag, o) in [("0.4", &cas), ("1.0", &cas1)] {
                let l_c: Vec<i32> = (0..n).map(|i| luma8(o, i)).collect();
                let (mut gi, mut go, mut ne) = (0.0f64, 0.0f64, 0usize);
                let (mut mo, mut mol, mut mex) = (0.0f32, 0i32, -9.0f32);
                let (mut flat_s, mut flat_n) = (0.0f64, 0usize);
                let (mn3, mx3) = range_box(&l_in, w, h, 1);
                for y in 1..h - 1 {
                    for x in 250..1670 {
                        let i = y * w + x;
                        let g_in = (l_in[i + 1] - l_in[i - 1]).abs().max((l_in[i + w] - l_in[i - w]).abs());
                        let g_out = (l_c[i + 1] - l_c[i - 1]).abs().max((l_c[i + w] - l_c[i - w]).abs());
                        if g_in >= 24 {
                            gi += g_in as f64;
                            go += g_out as f64;
                            ne += 1;
                        }
                        // overshoot per channel beyond the 3x3 range of that channel
                        for k in 0..3 {
                            let c = |ii: usize| raw[ii * 3 + k] as i32;
                            let (mut lo, mut hi) = (255, 0);
                            for dy in [-1i64, 0, 1] {
                                for dx in [-1i64, 0, 1] {
                                    let v = c((i as i64 + dy * w as i64 + dx) as usize);
                                    lo = lo.min(v);
                                    hi = hi.max(v);
                                }
                            }
                            let ov = (o[i * 3 + k] as i32 - hi).max(lo - o[i * 3 + k] as i32).max(0);
                            if ov > mol {
                                mol = ov;
                            }
                            if hi - lo >= 32 {
                                mo = mo.max(ov as f32 / (hi - lo) as f32);
                            }
                            mex = mex.max(ov as f32 - CAS_OVERSHOOT * (hi - lo) as f32);
                        }
                        if mx3[i] - mn3[i] <= 2 {
                            flat_n += 1;
                            flat_s += (l_c[i] - l_in[i]).abs() as f64;
                        }
                    }
                }
                let gain = if gi > 0.0 { go / gi } else { 1.0 };
                let fl = if flat_n > 0 { flat_s / flat_n as f64 } else { 0.0 };
                let _ = writeln!(rep, "INFO {}: CAS strength {}: edge gradient gain x{:.3} over {} edge px, max overshoot {:.3} of local range for ranges >= 32 lv (cap {:.2}) / {} lv absolute, worst excess over the cap {:.2} lv (rounding), flat areas mean |change| {:.4} lv", name, tag, gain, ne, mo, CAS_OVERSHOOT, mol, mex, fl);
                if tag == "0.4" && ne > 500 {
                    gain_sum += gain;
                    gain_n += 1;
                }
                max_over = max_over.max(mo);
                max_over_levels = max_over_levels.max(mol);
                flat_max = flat_max.max(fl);
                ck(mo <= CAS_OVERSHOOT + 0.02 && mex <= 1.0, format!("{}: CAS {} halo: overshoot {:.3} <= cap {:.2} (+0.02) of the local range, excess over the cap {:.2} lv <= 1.0 (output rounding)", name, tag, mo, CAS_OVERSHOOT, mex), &mut rep);
            }
            // both passes: columns of the sides untouched (checked above), final luma stays in range
            let l_b: Vec<i32> = (0..n).map(|i| luma8(&both, i)).collect();
            let md = (0..n).map(|i| (l_b[i] - l_in[i]).abs() as i64).sum::<i64>() as f64 / n as f64;
            let _ = writeln!(rep, "INFO {}: deband+CAS default: mean |change| over the whole frame {:.3} lv", name, md);
            ck(md < 2.0, format!("{}: deband+CAS changes the frame by {:.3} lv on average (< 2.0)", name, md), &mut rep);
        }
        let _ = writeln!(rep, "SUMMARY frames {} | frames with real banding {}: weighted mean run {:.1} -> {:.1} px, staircase contours {:.1} -> {:.1} per 1000 px | CAS gain (0.4) mean x{:.3} | max overshoot {:.3} of range / {} lv | max flat change {:.4} lv | fails {}",
            files.len(), frames_with_bands, if tot_n > 0 { tot_run_b / tot_n as f64 } else { 0.0 }, if tot_n > 0 { tot_run_a / tot_n as f64 } else { 0.0 }, if tot_n > 0 { tot_coh_b / tot_n as f64 } else { 0.0 }, if tot_n > 0 { tot_coh_a / tot_n as f64 } else { 0.0 },
            if gain_n > 0 { gain_sum / gain_n as f64 } else { 1.0 }, max_over, max_over_levels, flat_max, fails.get());
        // ---------------- deband at slider min / default / max, CAS at 1.0 / 2.0, NaN and identity checks
        {
            let n = w * h;
            let mut fr: Vec<(String, Img, Vec<u8>)> = Vec::new();
            for p in &files {
                if let Some((img, raw)) = load(p) {
                    fr.push((p.file_stem().unwrap().to_string_lossy().to_string(), img, raw));
                }
            }
            // identity: boxes off, whatever the strengths are
            for (name, img, raw) in &fr {
                let mut pr = Probe { min_col: i64::MAX, max_col: i64::MIN };
                let off = run_ds(img, false, 0.0, 5.0, DB_STRENGTH_MAX, &mut pr);
                let u = post_uniform(MovieCfg { on: true, wide: true }, PostCfg { deband: false, cas: false, cas_strength: 2.0, deband_strength: 2.0 }, 5);
                ck(&off == raw && u[0] == 0.0 && u[1] == 0.0 && u[3] == 0.0, format!("{}: boxes off = identical to the input (all {} bytes), uniform {:?} with strengths 2.0 ignored", name, raw.len(), u), &mut rep);
                let um = post_uniform(MovieCfg::OFF, PostCfg { deband: true, cas: true, cas_strength: 2.0, deband_strength: 2.0 }, 5);
                ck(um == [0.0; 4], format!("{}: movie_fx off = post uniform all zero {:?}", name, um), &mut rep);
            }
            let lp_steps = |l_in: &Vec<i32>, l: &Vec<i32>| -> (f64, f64, usize) {
                let (mn17, mx17) = range_box(l_in, w, h, 8);
                let mask: Vec<bool> = (0..n).map(|i| { let x = i % w; x >= 250 && x < 1670 && l_in[i] >= 2 && l_in[i] <= 90 && mx17[i] - mn17[i] >= 1 && mx17[i] - mn17[i] <= 4 }).collect();
                let mut tx = vec![0f64; n];
                for y in 0..h {
                    for x in 0..w {
                        let (a, b) = (x.saturating_sub(4), (x + 4).min(w - 1));
                        let s: i32 = (a..=b).map(|xx| l[y * w + xx]).sum();
                        tx[y * w + x] = s as f64 / (b - a + 1) as f64;
                    }
                }
                let mut bx = vec![0f64; n];
                for y in 0..h {
                    for x in 0..w {
                        let (a, b) = (y.saturating_sub(4), (y + 4).min(h - 1));
                        let s: f64 = (a..=b).map(|yy| tx[yy * w + x]).sum();
                        bx[y * w + x] = s / (b - a + 1) as f64;
                    }
                }
                let lb: Vec<i32> = bx.iter().map(|v| (v * 4.0).round() as i32).collect();
                let (mut c, mut m) = (0usize, 0usize);
                for y in 0..h - 2 {
                    for x in 0..w - 1 {
                        let i = y * w + x;
                        if mask[i] {
                            m += 1;
                            let s = lb[i + 1] - lb[i];
                            if s != 0 && s == lb[i + w + 1] - lb[i + w] && s == lb[i + 2 * w + 1] - lb[i + 2 * w] {
                                c += 1;
                            }
                        }
                    }
                }
                (1000.0 * c as f64 / m.max(1) as f64, 0.0, m)
            };
            let _ = writeln!(rep, "--- deband: slider minimum {:.2} (= original), default {:.2}, maximum {:.2}", DB_STRENGTH_MIN, DB_STRENGTH_DEFAULT, DB_STRENGTH_MAX);
            let mut lp_res = [0.0f64; 4]; // off, min, def, max (mean over frames)
            let mut db_res = [(0.0f64, 0.0f64, 0.0f64, 0.0f64); 3]; // run before, run after, steps before, steps after
            let mut edge_res = [0.0f64; 3];
            let mut rms_res = [0.0f64; 3];
            let levels = [DB_STRENGTH_MIN, DB_STRENGTH_DEFAULT, DB_STRENGTH_MAX];
            let mut nf = 0usize;
            for (name, img, raw) in &fr {
                let l_in: Vec<i32> = (0..n).map(|i| luma8(raw, i)).collect();
                let (mn17, mx17) = range_box(&l_in, w, h, 8);
                let mask: Vec<bool> = (0..n).map(|i| { let x = i % w; x >= 250 && x < 1670 && l_in[i] >= 2 && l_in[i] <= 90 && mx17[i] - mn17[i] >= 1 && mx17[i] - mn17[i] <= 4 }).collect();
                let m = mask.iter().filter(|b| **b).count();
                let runs = |l: &Vec<i32>| -> f64 {
                    let mut nr = 0usize;
                    for y in 0..h {
                        let mut prev: Option<i32> = None;
                        for x in 0..w {
                            let i = y * w + x;
                            if mask[i] {
                                if prev != Some(l[i]) {
                                    nr += 1;
                                }
                                prev = Some(l[i]);
                            } else {
                                prev = None;
                            }
                        }
                    }
                    if nr == 0 { 0.0 } else { m as f64 / nr as f64 }
                };
                let coh = |l: &Vec<i32>| -> f64 {
                    let mut c = 0usize;
                    for y in 0..h - 2 {
                        for x in 0..w - 1 {
                            let i = y * w + x;
                            if mask[i] {
                                let s = l[i + 1] - l[i];
                                if s != 0 && s == l[i + w + 1] - l[i + w] && s == l[i + 2 * w + 1] - l[i + 2 * w] {
                                    c += 1;
                                }
                            }
                        }
                    }
                    1000.0 * c as f64 / m as f64
                };
                let rb = runs(&l_in);
                if !(m >= 3000 && rb >= 6.0) {
                    continue;
                }
                nf += 1;
                lp_res[0] += lp_steps(&l_in, &l_in).0;
                let cb = coh(&l_in);
                let mut line = format!("INFO {}: run before {:.2} px, steps before {:.1} /1000 |", name, rb, cb);
                for (li, s) in levels.iter().enumerate() {
                    let mut pr = Probe { min_col: i64::MAX, max_col: i64::MIN };
                    let db = run_ds(img, true, 0.0, 5.0, *s, &mut pr);
                    let l_db: Vec<i32> = (0..n).map(|i| luma8(&db, i)).collect();
                    let (ra, ca) = (runs(&l_db), coh(&l_db));
                    let lp = lp_steps(&l_in, &l_db).0;
                    let s2: i64 = (0..n).filter(|i| mask[*i]).map(|i| { let d = (l_db[i] - l_in[i]) as i64; d * d }).sum();
                    let rms = (s2 as f64 / m as f64).sqrt();
                    let (mut es, mut en) = (0i64, 0usize);
                    for y in 1..h - 1 {
                        for x in 250..1670 {
                            let i = y * w + x;
                            let g = (l_in[i + 1] - l_in[i - 1]).abs().max((l_in[i + w] - l_in[i - w]).abs());
                            if g >= 24 {
                                en += 1;
                                es += (l_db[i] - l_in[i]).abs() as i64;
                            }
                        }
                    }
                    let edge = es as f64 / en.max(1) as f64;
                    let outside = (0..h).all(|y| (0..242).chain(1678..w).all(|x| (0..3).all(|k| db[(y * w + x) * 3 + k] == raw[(y * w + x) * 3 + k])));
                    ck(outside && pr.min_col >= 242 && pr.max_col <= 1677, format!("{}: deband {:.2}: side bars untouched, taps read columns {}..{}", name, s, pr.min_col, pr.max_col), &mut rep);
                    ck(edge < 3.0 && rms < 1.5, format!("{}: deband {:.2}: strong edges kept (mean |change| {:.2} lv < 3.0), smooth dark RMS {:.2} lv < 1.5", name, s, edge, rms), &mut rep);
                    db_res[li].0 += rb;
                    db_res[li].1 += ra;
                    db_res[li].2 += cb;
                    db_res[li].3 += ca;
                    lp_res[li + 1] += lp;
                    edge_res[li] += edge;
                    rms_res[li] += rms;
                    line.push_str(&format!(" s {:.2}: run {:.2}, steps {:.1}, blurred steps {:.1}, edge {:.2}, rms {:.2} |", s, ra, ca, lp, edge, rms));
                }
                let _ = writeln!(rep, "{}", line);
            }
            let f_ = nf.max(1) as f64;
            for (li, s) in levels.iter().enumerate() {
                let _ = writeln!(rep, "R5H1 DEBAND slider {:.2}: flat run {:.2} -> {:.2} px, step edges {:.1} -> {:.1} /1000, blurred-luma steps {:.1} -> {:.1} /1000 (off -> after), strong-edge |change| {:.2} lv, smooth RMS {:.2} lv ({} frames)",
                    s, db_res[li].0 / f_, db_res[li].1 / f_, db_res[li].2 / f_, db_res[li].3 / f_, lp_res[0] / f_, lp_res[li + 1] / f_, edge_res[li] / f_, rms_res[li] / f_, nf);
            }
            ck(lp_res[2] < lp_res[1] * 0.85, format!("default deband clearly stronger than the original (slider min): blurred-luma steps {:.1} vs {:.1} /1000 (< 85%)", lp_res[2] / f_, lp_res[1] / f_), &mut rep);
            ck(lp_res[3] <= lp_res[2] + 0.5 && lp_res[1] < lp_res[0], format!("max deband at least as strong as default ({:.1} vs {:.1}), min still reduces steps vs off ({:.1} vs {:.1})", lp_res[3] / f_, lp_res[2] / f_, lp_res[1] / f_, lp_res[0] / f_), &mut rep);
            // CAS at 1.0 and 2.0 (+ default 0.4 for reference)
            let mut gains = [0.0f64; 3];
            let mut ovs = [0.0f32; 3];
            let mut ovl = [0i32; 3];
            let mut nc = 0usize;
            for (name, img, raw) in &fr {
                let l_in: Vec<i32> = (0..n).map(|i| luma8(raw, i)).collect();
                let mut line = format!("INFO {}: CAS", name);
                for (ci, cs) in [0.4f32, 1.0, 2.0].iter().enumerate() {
                    let mut pr = Probe { min_col: i64::MAX, max_col: i64::MIN };
                    let o = run(img, false, *cs, 5.0, &mut pr);
                    let l_c: Vec<i32> = (0..n).map(|i| luma8(&o, i)).collect();
                    let (mut gi, mut go) = (0.0f64, 0.0f64);
                    let (mut mo, mut mol, mut mex) = (0.0f32, 0i32, -9.0f32);
                    for y in 1..h - 1 {
                        for x in 250..1670 {
                            let i = y * w + x;
                            let g_in = (l_in[i + 1] - l_in[i - 1]).abs().max((l_in[i + w] - l_in[i - w]).abs());
                            let g_out = (l_c[i + 1] - l_c[i - 1]).abs().max((l_c[i + w] - l_c[i - w]).abs());
                            if g_in >= 24 {
                                gi += g_in as f64;
                                go += g_out as f64;
                            }
                            for k in 0..3 {
                                let c = |ii: usize| raw[ii * 3 + k] as i32;
                                let (mut lo, mut hi) = (255, 0);
                                for dy in [-1i64, 0, 1] {
                                    for dx in [-1i64, 0, 1] {
                                        let v = c((i as i64 + dy * w as i64 + dx) as usize);
                                        lo = lo.min(v);
                                        hi = hi.max(v);
                                    }
                                }
                                let ov = (o[i * 3 + k] as i32 - hi).max(lo - o[i * 3 + k] as i32).max(0);
                                mol = mol.max(ov);
                                if hi - lo >= 32 {
                                    mo = mo.max(ov as f32 / (hi - lo) as f32);
                                }
                                mex = mex.max(ov as f32 - CAS_OVERSHOOT * (hi - lo) as f32);
                            }
                        }
                    }
                    let gain = go / gi.max(1.0);
                    gains[ci] += gain;
                    ovs[ci] = ovs[ci].max(mo);
                    ovl[ci] = ovl[ci].max(mol);
                    ck(mo <= CAS_OVERSHOOT + 0.02 && mex <= 1.0, format!("{}: CAS {:.1} halo: overshoot {:.3} <= cap {:.2} (+0.02), excess over the cap {:.2} lv <= 1.0", name, cs, mo, CAS_OVERSHOOT, mex), &mut rep);
                    line.push_str(&format!(" | {:.1}: gain x{:.3}, overshoot {:.3} / {} lv", cs, gain, mo, mol));
                }
                nc += 1;
                let _ = writeln!(rep, "{}", line);
            }
            let c_ = nc.max(1) as f64;
            let _ = writeln!(rep, "CAS: gain x{:.3} at 0.4 (original default), x{:.3} at 1.0 (new default), x{:.3} at 2.0 (new max) | max overshoot {:.3} / {:.3} / {:.3} of range, {} / {} / {} lv absolute",
                gains[0] / c_, gains[1] / c_, gains[2] / c_, ovs[0], ovs[1], ovs[2], ovl[0], ovl[1], ovl[2]);
            ck(gains[2] > gains[1] * 1.02, format!("CAS 2.0 stronger than 1.0 (x{:.3} vs x{:.3})", gains[2] / c_, gains[1] / c_), &mut rep);
            // NaN / stability: synthetic extreme neighbourhoods through the shader math at strengths up to 2
            let mut bad = 0usize;
            for cs in [0.0f32, 0.4, 1.0, 1.5, 2.0, 2.5] {
                for v in 0..=255u32 {
                    for d in [0u32, 1, 3, 10, 40, 128, 255] {
                        let e = v as f32 / 255.0;
                        let hi = (v + d).min(255) as f32 / 255.0;
                        let lo = v.saturating_sub(d) as f32 / 255.0;
                        let amp = ((lo + lo).min(2.0 - hi - hi) / (hi + hi).max(0.0001)).clamp(0.0, 1.0).sqrt();
                        let c2 = cs.min(CAS_STRENGTH_MAX);
                        let wt = amp * (-1.0 / cas_k(c2));
                        let den = 1.0 + 4.0 * wt;
                        let sh = (wt * (hi + lo + hi + lo) + e) / den;
                        if !amp.is_finite() || !sh.is_finite() || den <= 0.0 {
                            bad += 1;
                        }
                    }
                }
            }
            ck(bad == 0, format!("CAS math finite and denominator > 0 on 3 x 256 x 7 extreme neighbourhoods at strengths 0..2.5 ({} bad)", bad), &mut rep);
        }
        let _ = std::fs::write("../../tmp/moviefx-twin/twin.txt", &rep);
        assert_eq!(fails.get(), 0, "numeric twin: {} checks failed, see tmp/moviefx-twin/twin.txt", fails.get());
    }
}
