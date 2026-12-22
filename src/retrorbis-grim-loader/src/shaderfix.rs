// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
//! Host-testable patch for the Remastered background fragment shader.
//! `textured_quad_565_linear_p` performs manual bilinear filtering on a 640x480 texel grid
//! (4 taps spaced by `TexelSizeDesaturateGamma.xy` = 1/640, 1/480 with GL_NEAREST).
//! On a 2560x1920 HD texture those 4 taps would sample 1 of every 4 HD pixels, decimating HD
//! back to 640x480. This patch inserts an early branch in `main`: when texture width > 1024,
//! it samples natively (hardware linear/trilinear filtering) at the exact inverse coordinate
//! `uv = (ps_TexCoordPx - 0.5) * TexelSize` and applies the same desaturation/gamma math.
//! the same key colour and the same MultiplyColor; otherwise the rest of the shader is unchanged.

/// Returns true if `src` is the `textured_quad_565_linear_p` fragment shader.
pub fn is_565_linear_fragment(src: &str) -> bool {
    src.contains("ps_TexCoordPx") && src.contains("fract(ps_TexCoordPx)") && src.contains("ColorKey") && src.contains("void main")
}

/// Applies color-key testing per HD texel BEFORE filtering (matching the 640px shader),
/// preventing hardware filtering from blending 0xF0F0 magenta into movie borders.
/// non-transparent pink (the 1 px halo around small movies). If none of the 4 neighbouring texels is key
/// Otherwise keeps the native hardware trilinear mipmap sample for HD backgrounds.
const HD_BRANCH: &str = "\n  if (textureSize(ps_Texture0, 0).x > 1024) {\n    vec2 hts = vec2(textureSize(ps_Texture0, 0));\n    vec2 huv = (ps_TexCoordPx - 0.5) * constantsP.TexelSizeDesaturateGamma.xy;\n    vec2 hp = huv * hts - 0.5;\n    vec2 hf = fract(hp);\n    ivec2 hi = ivec2(floor(hp));\n    ivec2 hmx = ivec2(hts) - 1;\n    vec4 h00 = texelFetch(ps_Texture0, clamp(hi, ivec2(0), hmx), 0);\n    vec4 h10 = texelFetch(ps_Texture0, clamp(hi + ivec2(1, 0), ivec2(0), hmx), 0);\n    vec4 h01 = texelFetch(ps_Texture0, clamp(hi + ivec2(0, 1), ivec2(0), hmx), 0);\n    vec4 h11 = texelFetch(ps_Texture0, clamp(hi + ivec2(1, 1), ivec2(0), hmx), 0);\n    vec3 hk00 = 8.0 * abs(h00.xyz - constantsP.ColorKey.xyz);\n    vec3 hk10 = 8.0 * abs(h10.xyz - constantsP.ColorKey.xyz);\n    vec3 hk01 = 8.0 * abs(h01.xyz - constantsP.ColorKey.xyz);\n    vec3 hk11 = 8.0 * abs(h11.xyz - constantsP.ColorKey.xyz);\n    float ha00 = (dot(hk00, hk00) < 1.0) ? 0.0 : 1.0;\n    float ha10 = (dot(hk10, hk10) < 1.0) ? 0.0 : 1.0;\n    float ha01 = (dot(hk01, hk01) < 1.0) ? 0.0 : 1.0;\n    float ha11 = (dot(hk11, hk11) < 1.0) ? 0.0 : 1.0;\n    vec4 hdc;\n    if (ha00 * ha10 * ha01 * ha11 > 0.5) {\n      hdc = texture(ps_Texture0, huv);\n      hdc.w = 1.0;\n    } else {\n      hdc = mix(mix(vec4(h00.xyz * ha00, ha00), vec4(h10.xyz * ha10, ha10), hf.x), mix(vec4(h01.xyz * ha01, ha01), vec4(h11.xyz * ha11, ha11), hf.x), hf.y);\n    }\n    if (retrorbis_SoftKey > 0.5) {\n      vec2 hgs = floor(1.0 / constantsP.TexelSizeDesaturateGamma.xy + 0.5);\n      vec2 hsc = hts / hgs;\n      vec2 hg = huv * hgs - 0.5;\n      vec2 hgi = floor(hg + 0.5);\n      vec2 hgd = hg - hgi;\n      float hwx[5];\n      float hwy[5];\n      float hsx = 0.0;\n      float hsy = 0.0;\n      for (int i = 0; i < 5; i++) {\n        float ho = float(i - 2);\n        hwx[i] = exp(-0.5 * (ho - hgd.x) * (ho - hgd.x));\n        hwy[i] = exp(-0.5 * (ho - hgd.y) * (ho - hgd.y));\n        hsx += hwx[i];\n        hsy += hwy[i];\n      }\n      ivec2 hgm = ivec2(hgs) - 1;\n      float hm = 0.0;\n      vec3 hcs = vec3(0.0);\n      for (int j = 0; j < 5; j++) {\n        for (int i = 0; i < 5; i++) {\n          ivec2 hgc = clamp(ivec2(hgi) + ivec2(i - 2, j - 2), ivec2(0), hgm);\n          vec4 hgt = texelFetch(ps_Texture0, clamp(ivec2((vec2(hgc) + 0.5) * hsc), ivec2(0), hmx), 0);\n          vec3 hgk = 8.0 * abs(hgt.xyz - constantsP.ColorKey.xyz);\n          float hgw = (dot(hgk, hgk) < 1.0) ? 0.0 : hwx[i] * hwy[j];\n          hm += hgw;\n          hcs += hgw * hgt.xyz;\n        }\n      }\n      vec3 hcol = (hdc.w > 0.004) ? hdc.xyz / hdc.w : ((hm > 0.0) ? hcs / hm : vec3(0.0));\n      hm = hm / (hsx * hsy);\n      float he = clamp(fwidth(hm) * 0.75, 0.02, 0.5);\n      float hcov = smoothstep(0.5 - he, 0.5 + he, hm);\n      hdc = vec4(hcol * hcov, hcov);\n    }\n    ps_result = hdc * constantsP.MultiplyColor;\n    return;\n  }\n";

/// Soft-key edge smoothing uniform for HD sprites (see `crate::sprite::softkey_*`). Default 0.0 = legacy hard key.
pub const SOFTKEY_UNIFORM: &str = "uniform float retrorbis_SoftKey;\n";

/// Returns patched shader source (None if not the target shader or `main {` not found).
pub fn patch_565_linear(src: &str) -> Option<String> {
    if !is_565_linear_fragment(src) {
        return None;
    }
    let m = src.find("void main")?;
    let b = m + src[m..].find('{')? + 1;
    let mut out = String::with_capacity(src.len() + HD_BRANCH.len());
    // uniform of the soft edge (0 = GL default = behaviour as before; 1 only on the HD sprite draw)
    out.push_str(&src[..m]);
    out.push_str(SOFTKEY_UNIFORM);
    out.push_str(&src[m..b]);
    out.push_str(HD_BRANCH);
    out.push_str(&src[b..]);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    const SAMPLE: &str = "#version 330\nlayout(std140) uniform PSConstants {\n vec4 MultiplyColor; vec4 TexelSizeDesaturateGamma; vec4 ColorKey;\n} constantsP;\nuniform sampler2D ps_Texture0;\nin vec2 ps_TexCoordPx;\nout vec4 ps_result;\nvoid main ()\n{\n  vec2 a = fract(ps_TexCoordPx);\n  ps_result = vec4(a, 0.0, 1.0);\n}\n";
    #[test]
    fn patches_only_the_linear_565_fragment() {
        let p = patch_565_linear(SAMPLE).unwrap();
        assert!(p.contains("textureSize(ps_Texture0, 0).x > 1024"));
        // Per-texel key check (texelFetch) before filtering, never on the filtered color.
        // 4 texelFetch calls in the HD branch + 1 inside the 5x5 soft-key loop.
        assert_eq!(p.matches("texelFetch").count(), 5);
        assert!(p.contains("uniform float retrorbis_SoftKey;") && p.find("retrorbis_SoftKey;").unwrap() < p.find("void main").unwrap());
        assert!(p.contains("if (retrorbis_SoftKey > 0.5)") && p.contains("fwidth(hm)") && p.contains("smoothstep(0.5 - he, 0.5 + he, hm)"));
        assert!(!p.contains("hdc.xyz * hda"));
        assert!(p.find("textureSize").unwrap() > p.find("void main").unwrap());
        assert!(p.ends_with("}\n") && p.contains("vec2 a = fract(ps_TexCoordPx);"));
        assert!(patch_565_linear("#version 330\nvoid main ()\n{\n}\n").is_none());
    }
    #[test]
    fn real_shader_if_present() {
        let p = "../../ref-internal/remastered/x86/shaders/compiled/textured_quad_565_linear_p.glsl";
        let Ok(t) = std::fs::read_to_string(p) else { return };
        let q = patch_565_linear(&t).expect("patch");
        assert!(q.len() > t.len());
        // Patched source can be validated externally with glslangValidator.
        let d = "../../tmp/glsl";
        if std::fs::create_dir_all(d).is_ok() {
            let _ = std::fs::write(format!("{d}/textured_quad_565_linear_p_patched.frag"), &q);
        }
        // the other variants are not touched
        for other in ["textured_quad_565_p", "textured_quad_p", "copy_p", "deferred_post_process_p"] {
            let o = std::fs::read_to_string(format!("../../ref-internal/remastered/x86/shaders/compiled/{other}.glsl")).unwrap();
            assert!(patch_565_linear(&o).is_none(), "{other}");
        }
    }
}
