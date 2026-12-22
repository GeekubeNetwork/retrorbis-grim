// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
//! HD background depth ("hd_depth"). Our own code.
//!
//! The engine draws background Z using `z_quad_p` (and `z_quad_565_p`, identical source, md5 2bcdbbfa...):
//! a single `texture(ps_Texture0, ps_TexCoord).x` read of the 640x480 R16 .zbm with LINEAR filtering, written
//! to the R16F target at FBO resolution (1920x1440 at 1440p). Bilinear filtering invents intermediate depths on edges.
//! (73% of the edge-cell pixels, an offline report).
//!
//! The patch replaces that line with `retrorbis_zfix()`:
//! - flat path (filter off, guide missing/invalid, or 2x2 cell range <= T): identical
//!   `texture()` engine read -> bit-identical output on flat-Z rooms;
//! - edge path (tester decision 21:45 CET): the 4 texels (texelFetch) are split into two groups at the midpoint;
//!   each group color is sampled from the full-res HD background (textureLod level 0) at each texel center;
//! every texel moved by OFFS texels towards its side, away from the edge (no mip 2); the HD pixel goes to the group
//! with the closer colour only if the two colours are distinguishable (>= TAU) and the pixel is near the group (within
//!   KAPPA x separation, margin M); output is the texel in that group with largest bilinear weight (never an
//! average). Indistinguishable colours, pixel far from both, `saddle` cell or pixel near the centre of an
//!   intermediate depth). Fallback: nearest texel. Offline numpy twin (same params).
//!
//! Added uniforms (set by the loader before every draw of a patched program):
//! `retrorbis_Guide` (sampler, unit 7), `retrorbis_ZFix` = (on, valid guide, T, tau), `retrorbis_ZFix2` = (margin, delta, side offset, kappa).

/// MD5 of the original z_quad_p.glsl / z_quad_565_p.glsl source (Remastered, identical text).
pub const Z_QUAD_MD5: &str = "2bcdbbfaec3aae8cbc1d15ed0281ea48";

/// Filter parameters: must match `# PARAMS` in the offline Python twin (verified by unit test below).
pub const T_EDGE: f32 = 0.012;
pub const TAU: f32 = 0.06;
pub const MARGIN: f32 = 0.5;
pub const DELTA: f32 = 0.125;
/// Pixel must lie within KAPPA x (color distance between groups) of the chosen group color.
pub const KAPPA: f32 = 0.4;
/// Color sample offset (in .zbm texels) from texel center toward its side.
pub const OFFS: f32 = 0.35;
/// Texture unit bound for the HD color guide (engine Z draw only uses unit 0).
pub const GUIDE_UNIT: u32 = 7;

const ORIG_LINE: &str = "ps_result = texture (ps_Texture0, ps_TexCoord).x;";

/// GLSL 330 helper inserted before `void main`.
pub const ZFIX_GLSL: &str = r#"
uniform sampler2D retrorbis_Guide;
uniform vec4 retrorbis_ZFix;
uniform vec4 retrorbis_ZFix2;
float retrorbis_zfix ()
{
  float base = texture (ps_Texture0, ps_TexCoord).x;
  if (retrorbis_ZFix.x < 0.5 || retrorbis_ZFix.y < 0.5) return base;
  ivec2 zs = textureSize (ps_Texture0, 0);
  vec2 gs = vec2 (textureSize (retrorbis_Guide, 0));
  if (zs.x < 2 || zs.y < 2 || gs.x < float (zs.x)) return base;
  if (abs (gs.x * float (zs.y) - gs.y * float (zs.x)) > 0.01 * gs.x * float (zs.y)) return base;
  vec2 p = ps_TexCoord * vec2 (zs) - 0.5;
  vec2 i0f = floor (p);
  vec2 f = p - i0f;
  ivec2 i0 = ivec2 (i0f);
  ivec2 mx = zs - ivec2 (1);
  ivec2 a = clamp (i0, ivec2 (0), mx);
  ivec2 b = clamp (i0 + ivec2 (1), ivec2 (0), mx);
  ivec2 t[4] = ivec2[4] (ivec2 (a.x, a.y), ivec2 (b.x, a.y), ivec2 (a.x, b.y), ivec2 (b.x, b.y));
  float w[4] = float[4] ((1.0 - f.x) * (1.0 - f.y), f.x * (1.0 - f.y), (1.0 - f.x) * f.y, f.x * f.y);
  float z[4];
  float zmin = 1e30;
  float zmax = -1e30;
  for (int k = 0; k < 4; k++) { z[k] = texelFetch (ps_Texture0, t[k], 0).x; zmin = min (zmin, z[k]); zmax = max (zmax, z[k]); }
  if (zmax - zmin <= retrorbis_ZFix.z) return base;
  int kn = 0;
  for (int k = 1; k < 4; k++) { if (w[k] > w[kn]) kn = k; }
  if (min (f.x, 1.0 - f.x) < retrorbis_ZFix2.y && min (f.y, 1.0 - f.y) < retrorbis_ZFix2.y) return z[kn];
  float mid = 0.5 * (zmin + zmax);
  vec2 pos[4] = vec2[4] (vec2 (0.0, 0.0), vec2 (1.0, 0.0), vec2 (0.0, 1.0), vec2 (1.0, 1.0));
  vec2 pA = vec2 (0.0);
  vec2 pB = vec2 (0.0);
  float nA = 0.0;
  float nB = 0.0;
  for (int k = 0; k < 4; k++) {
    if (z[k] >= mid) { pA += pos[k]; nA += 1.0; } else { pB += pos[k]; nB += 1.0; }
  }
  vec2 nv = pA / max (nA, 1.0) - pB / max (nB, 1.0);
  float ln = length (nv);
  if (ln < 1e-3) return z[kn];
  nv /= ln;
  vec3 cA = vec3 (0.0);
  vec3 cB = vec3 (0.0);
  for (int k = 0; k < 4; k++) {
    bool inA = z[k] >= mid;
    vec2 q = vec2 (t[k]) + 0.5 + (inA ? 1.0 : -1.0) * retrorbis_ZFix2.z * nv;
    vec3 c = textureLod (retrorbis_Guide, q / vec2 (zs), 0.0).rgb;
    if (inA) cA += c; else cB += c;
  }
  cA /= max (nA, 1.0);
  cB /= max (nB, 1.0);
  vec3 dv = cA - cB;
  float sep2 = dot (dv, dv);
  if (sep2 < retrorbis_ZFix.w * retrorbis_ZFix.w) return z[kn];
  vec3 cp = textureLod (retrorbis_Guide, ps_TexCoord, 0.0).rgb;
  float dA = dot (cp - cA, cp - cA);
  float dB = dot (cp - cB, cp - cB);
  float kk = retrorbis_ZFix2.w * retrorbis_ZFix2.w * sep2;
  bool selA = dA <= retrorbis_ZFix2.x * dB && dA <= kk;
  bool selB = !selA && dB <= retrorbis_ZFix2.x * dA && dB <= kk;
  if (!selA && !selB) return z[kn];
  int ks = kn;
  float ws = -1.0;
  for (int k = 0; k < 4; k++) {
    bool inA = z[k] >= mid;
    if (inA == selA && w[k] > ws) { ws = w[k]; ks = k; }
  }
  return z[ks];
}
"#;

/// Identifies the z_quad fragment shader (by MD5 or structural match if whitespace differs).
pub fn is_z_quad(src: &str, md5: &str) -> bool {
    if md5 == Z_QUAD_MD5 {
        return true;
    }
    src.contains("#version 330")
        && src.contains("uniform sampler2D ps_Texture0;")
        && src.contains("out float ps_result;")
        && src.matches("ps_result").count() == 2
        && src.contains(ORIG_LINE)
        && !src.contains("retrorbis_zfix")
}

/// Patched source, or None if it is not the Z shader (or the row is not recognised).
pub fn patch_z_quad(src: &str, md5: &str) -> Option<String> {
    if !is_z_quad(src, md5) || !src.contains(ORIG_LINE) {
        return None;
    }
    let pos = src.find("void main")?;
    let mut out = String::with_capacity(src.len() + ZFIX_GLSL.len() + 32);
    out.push_str(&src[..pos]);
    out.push_str(ZFIX_GLSL.trim_start_matches('\n'));
    out.push_str(&src[pos..].replacen(ORIG_LINE, "ps_result = retrorbis_zfix ();", 1));
    Some(out)
}

/// Summary statistics for a depth target readback (zprobe): min/max/percentiles and special shares.
#[derive(Debug, Clone, PartialEq)]
pub struct ProbeStats {
    pub n: usize,
    pub min: f32,
    pub max: f32,
    pub p1: f32,
    pub p50: f32,
    pub p99: f32,
    pub zero_frac: f32,
    pub ge1_frac: f32,
    pub nan: usize,
}

/// (Z of the characters): pixel-for-pixel comparison between the Z of the background (R16F, after our own Z draw) and the Z of the characters (R32F),
/// Computes depth comparison only over written R32F pixels (> 0, finite) with equality tolerance `tol`.
/// (pixels compared, larger background R32F, smaller background R32F, about equal, average difference R32F - background).
/// No encoding assumption (in Remastered, 0 = far and higher values = closer to camera: a character in front
/// of the background has larger R32F; behind an occluder, smaller).
pub fn compare_char_depth(bg: &[f32], ch: &[f32], tol: f32) -> (usize, usize, usize, usize, f32) {
    let (mut n, mut greater, mut less, mut eq) = (0usize, 0usize, 0usize, 0usize);
    let mut sum = 0.0f64;
    for (b, c) in bg.iter().zip(ch.iter()) {
        if !c.is_finite() || *c <= 0.0 || !b.is_finite() {
            continue;
        }
        n += 1;
        let d = c - b;
        sum += d as f64;
        if d > tol {
            greater += 1;
        } else if d < -tol {
            less += 1;
        } else {
            eq += 1;
        }
    }
    (n, greater, less, eq, if n == 0 { 0.0 } else { (sum / n as f64) as f32 })
}

/// Computes percentiles on a regular subsample (`step`), min/max and shares over all values.
pub fn probe_stats(v: &[f32], step: usize) -> ProbeStats {
    let step = step.max(1);
    let mut mn = f32::INFINITY;
    let mut mx = f32::NEG_INFINITY;
    let (mut zero, mut ge1, mut nan, mut n) = (0usize, 0usize, 0usize, 0usize);
    let mut sample = Vec::with_capacity(v.len() / step + 1);
    for (i, &x) in v.iter().enumerate() {
        if x.is_nan() {
            nan += 1;
            continue;
        }
        n += 1;
        mn = mn.min(x);
        mx = mx.max(x);
        if x == 0.0 {
            zero += 1;
        }
        if x >= 1.0 {
            ge1 += 1;
        }
        if i % step == 0 {
            sample.push(x);
        }
    }
    sample.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let pct = |p: f32| -> f32 {
        if sample.is_empty() {
            return 0.0;
        }
        let k = ((sample.len() - 1) as f32 * p).round() as usize;
        sample[k.min(sample.len() - 1)]
    };
    ProbeStats {
        n,
        min: if n == 0 { 0.0 } else { mn },
        max: if n == 0 { 0.0 } else { mx },
        p1: pct(0.01),
        p50: pct(0.5),
        p99: pct(0.99),
        zero_frac: if n == 0 { 0.0 } else { zero as f32 / n as f32 },
        ge1_frac: if n == 0 { 0.0 } else { ge1 as f32 / n as f32 },
        nan,
    }
}

impl ProbeStats {
    pub fn text(&self) -> String {
        format!(
            "n={} min={:.6} p1={:.6} p50={:.6} p99={:.6} max={:.6} zeros={:.2}% >=1:{:.2}% nan={}",
            self.n,
            self.min,
            self.p1,
            self.p50,
            self.p99,
            self.max,
            self.zero_frac * 100.0,
            self.ge1_frac * 100.0,
            self.nan
        )
    }
}

/// Returns true for rooms/animations flagged for targeted depth capture (elevator doors).
pub fn targeted_capture_name(base: &str) -> bool {
    let b = base.to_ascii_lowercase();
    b.contains("ga_ele_dr") || b.contains("lo_elevopen")
}

/// Moving average of the GPU time of the Z draw (us), reset at every perf line.
#[derive(Debug, Default, Clone, Copy)]
pub struct GpuTime {
    pub sum_ns: u64,
    pub n: u32,
    pub max_ns: u64,
}

impl GpuTime {
    pub fn push(&mut self, ns: u64) {
        self.sum_ns += ns;
        self.n += 1;
        self.max_ns = self.max_ns.max(ns);
    }
    pub fn text(&self) -> String {
        if self.n == 0 {
            "n/d".into()
        } else {
            format!("average {:.1} us max {:.1} us over {} draws", self.sum_ns as f64 / self.n as f64 / 1000.0, self.max_ns as f64 / 1000.0, self.n)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn orig() -> String {
        // Minimal synthetic shader matching engine structure for unit testing
        "#version 330\nuniform sampler2D ps_Texture0;\nin vec2 ps_TexCoord;\nout float ps_result;\nvoid main ()\n{\n  ps_result = texture (ps_Texture0, ps_TexCoord).x;\n}\n".to_string()
    }

    #[test]
    fn patch_by_structure() {
        let p = patch_z_quad(&orig(), "x").expect("recognised by structure");
        assert!(p.contains("float retrorbis_zfix ()"));
        assert!(p.contains("ps_result = retrorbis_zfix ();"));
        assert!(!p.contains(ORIG_LINE), "original line remains only inside helper as base");
        assert!(p.contains("float base = texture (ps_Texture0, ps_TexCoord).x;"), "flat path matches engine read");
        assert!(p.find("float retrorbis_zfix").unwrap() < p.find("void main").unwrap());
        // not patched again
        assert!(patch_z_quad(&p, "y").is_none());
    }

    #[test]
    fn leaves_other_shaders() {
        assert!(patch_z_quad("#version 330\nout vec4 c;\nvoid main(){c=vec4(1);}\n", "z").is_none());
        let mut s = orig();
        s = s.replace("out float ps_result;", "out vec4 ps_result;");
        assert!(patch_z_quad(&s, "z").is_none());
    }

    #[test]
    fn real_shader_if_present_depth() {
        let base = "../../ref-internal/remastered/x86/shaders/compiled";
        for n in ["z_quad_p", "z_quad_565_p"] {
            let p = format!("{base}/{n}.glsl");
            let Ok(src) = std::fs::read_to_string(&p) else { return };
            let md5 = crate::md5_of(src.as_bytes());
            assert_eq!(md5, Z_QUAD_MD5, "{n}");
            assert!(patch_z_quad(&src, &md5).is_some(), "{n}");
            assert!(is_z_quad(&src, "other"), "{n} recognized structurally");
        }
        // no other Remastered shader is taken for the Z
        if let Ok(rd) = std::fs::read_dir(base) {
            let mut n_patch = 0;
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().to_string();
                if !name.ends_with("_p.glsl") {
                    continue;
                }
                let src = std::fs::read_to_string(e.path()).unwrap_or_default();
                let md5 = crate::md5_of(src.as_bytes());
                if patch_z_quad(&src, &md5).is_some() {
                    n_patch += 1;
                    assert!(name.starts_with("z_quad"), "{name} matched as Z shader");
                }
            }
            assert_eq!(n_patch, 2);
        }
    }

    #[test]
    fn params_match_the_twin() {
        let p = "../../tools/depth_twin.py";
        let Ok(t) = std::fs::read_to_string(p) else { return };
        let line = t.lines().find(|l| l.starts_with("# PARAMS")).expect("PARAMS line");
        let want = format!("# PARAMS T={} TAU={} M={} DELTA={} KAPPA={} OFFS={}", T_EDGE, TAU, MARGIN, DELTA, KAPPA, OFFS);
        assert_eq!(line.trim(), want);
    }

    #[test]
    fn statistics_cases() {
        let v: Vec<f32> = (0..1000).map(|i| i as f32 / 1000.0).chain([0.0, 1.0, f32::NAN]).collect();
        let s = probe_stats(&v, 1);
        assert_eq!(s.nan, 1);
        assert_eq!(s.n, 1002);
        assert_eq!(s.min, 0.0);
        assert_eq!(s.max, 1.0);
        assert!((s.p50 - 0.5).abs() < 0.01);
        assert!(s.p1 < 0.02 && s.p99 > 0.97);
        assert!(s.ge1_frac > 0.0 && s.zero_frac > 0.0);
        let e = probe_stats(&[], 7);
        assert_eq!(e.n, 0);
        assert!(e.text().contains("n=0"));
    }

    #[test]
    fn targeted_captures() {
        assert!(targeted_capture_name("GA_ELE_DR.bm"));
        assert!(targeted_capture_name("lo_elevopen.zbm"));
        assert!(!targeted_capture_name("ha_0_elvos.zbm"));
    }

    #[test]
    fn gpu_time() {
        let mut g = GpuTime::default();
        assert_eq!(g.text(), "n/d");
        g.push(20_000);
        g.push(40_000);
        assert!(g.text().starts_with("average 30.0 us max 40.0 us over 2"));
    }

    #[test]
    fn character_z_comparison() {
        let bg = [0.5f32, 0.5, 0.5, 0.5, 0.5, f32::NAN, 0.5];
        let ch = [0.0f32, 0.3, 0.7, 0.501, f32::NAN, 0.4, -1.0];
        let (n, f, b, e, m) = compare_char_depth(&bg, &ch, 0.01);
        // valid pixels: ch 0.3 (smaller than 0.5), 0.7 (larger), 0.501 (equal); the others (0, NaN, negative, background NaN) excluded
        assert_eq!((n, f, b, e), (3, 1, 1, 1), "only finite R32F > 0 and finite bg; greater = {}, lesser = {}", f, b);
        assert!((m - ((-0.2f32 + 0.2 + 0.001) / 3.0)).abs() < 1e-5);
        assert_eq!(compare_char_depth(&[], &[], 0.01), (0, 0, 0, 0, 0.0));
    }
}
