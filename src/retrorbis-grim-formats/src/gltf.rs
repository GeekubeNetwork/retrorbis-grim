// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
//! glTF 2.0 writer (single .gltf with the buffer embedded as base64): flat-shaded triangles
//! grouped by material. Step 1: plain colours. Step 2: optional textures (PNG embedded as a
//! data URI) with TEXCOORD_0 = 3DO texture vertex / (material width, height).
//! GrimE is Z-up; a root node rotates the scene to glTF Y-up.
use crate::model::Model;

fn b64(d: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut o = String::with_capacity(d.len().div_ceil(3) * 4);
    for c in d.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        o.push(T[(n >> 18) as usize & 63] as char);
        o.push(T[(n >> 12) as usize & 63] as char);
        o.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        o.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    o
}

fn qmul(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    // [x, y, z, w]
    [
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}

fn axis_q(axis: usize, deg: f32) -> [f64; 4] {
    let h = (deg as f64).to_radians() / 2.0;
    let mut q = [0.0, 0.0, 0.0, h.cos()];
    q[axis] = h.sin();
    q
}

/// Node rotation: yaw about Z, then pitch about X, then roll about Y (Z * X * Y). 🔶 to confirm on animated models.
pub fn node_quat(pitch: f32, yaw: f32, roll: f32) -> [f64; 4] {
    qmul(qmul(axis_q(2, yaw), axis_q(0, pitch)), axis_q(1, roll))
}

fn esc(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '"' => "\\\"".to_string(),
            '\\' => "\\\\".to_string(),
            c if (c as u32) < 0x20 || (c as u32) > 0x7e => format!("\\u{:04x}", c as u32),
            c => c.to_string(),
        })
        .collect()
}

fn color_for(name: &str) -> [f32; 3] {
    let mut h: u32 = 2166136261;
    for b in name.bytes() {
        h = (h ^ b as u32).wrapping_mul(16777619);
    }
    let f = |s: u32| 0.35 + ((h >> s) & 0xff) as f32 / 255.0 * 0.55;
    [f(0), f(8), f(16)]
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub struct Stats {
    pub nodes: usize,
    pub meshes: usize,
    pub triangles: usize,
}

/// Texture for one material slot. `uv_w`/`uv_h` = size of the ORIGINAL material, used to
/// normalise the 3DO texture vertices (texel units); the image may be a different size (HD).
pub struct Tex {
    pub png: Vec<u8>,
    pub uv_w: f32,
    pub uv_h: f32,
    pub alpha: bool,
}

pub fn to_gltf(m: &Model) -> (String, Stats) {
    to_gltf_tex(m, &[], "")
}

pub fn to_gltf_tex(m: &Model, tex: &[Option<Tex>], tag: &str) -> (String, Stats) {
    let meshes = m.geosets.first().cloned().unwrap_or_default();
    let mut bin: Vec<u8> = Vec::new();
    let mut views = Vec::new();
    let mut accessors = Vec::new();
    let mut gmeshes = Vec::new();
    let mut tris_total = 0;
    let nmat = m.materials.len();
    for mesh in &meshes {
        let mut prims = Vec::new();
        // group by material; None -> extra default material index nmat
        let mut keys: Vec<usize> = mesh.faces.iter().map(|f| f.material.map(|x| x as usize).unwrap_or(nmat)).collect();
        keys.sort();
        keys.dedup();
        for key in keys {
            let mut pos: Vec<[f32; 3]> = Vec::new();
            let mut nor: Vec<[f32; 3]> = Vec::new();
            let mut uvs: Vec<[f32; 2]> = Vec::new();
            let t = tex.get(key).and_then(|t| t.as_ref());
            for f in mesh.faces.iter().filter(|f| f.material.map(|x| x as usize).unwrap_or(nmat) == key) {
                for k in 1..f.verts.len().saturating_sub(1) {
                    let tri = [f.verts[0], f.verts[k], f.verts[k + 1]];
                    let p: Vec<[f32; 3]> = tri.iter().map(|&i| mesh.vertices[i as usize]).collect();
                    let (u, v) = (sub(p[1], p[0]), sub(p[2], p[0]));
                    let mut n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
                    let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                    n = if l > 1e-12 { [n[0] / l, n[1] / l, n[2] / l] } else { f.normal };
                    for q in p {
                        pos.push(q);
                        nor.push(n);
                    }
                    if let Some(t) = t {
                        for j in [0, k, k + 1] {
                            let uv = f
                                .tex_verts
                                .as_ref()
                                .and_then(|tv| tv.get(j))
                                .and_then(|&i| mesh.tex_verts.get(i as usize))
                                .map(|v| [v[0] / t.uv_w, v[1] / t.uv_h])
                                .unwrap_or([0.0, 0.0]);
                            uvs.push(uv);
                        }
                    }
                }
            }
            if pos.is_empty() {
                continue;
            }
            tris_total += pos.len() / 3;
            let mut mn = [f32::MAX; 3];
            let mut mx = [f32::MIN; 3];
            for q in &pos {
                for a in 0..3 {
                    mn[a] = mn[a].min(q[a]);
                    mx[a] = mx[a].max(q[a]);
                }
            }
            let mut acc_ids = Vec::new();
            for (arr, is_pos) in [(&pos, true), (&nor, false)] {
                let off = bin.len();
                for q in arr.iter() {
                    for a in q {
                        bin.extend_from_slice(&a.to_le_bytes());
                    }
                }
                views.push(format!("{{\"buffer\":0,\"byteOffset\":{off},\"byteLength\":{},\"target\":34962}}", arr.len() * 12));
                let mm = if is_pos {
                    format!(",\"min\":[{},{},{}],\"max\":[{},{},{}]", mn[0], mn[1], mn[2], mx[0], mx[1], mx[2])
                } else {
                    String::new()
                };
                accessors.push(format!(
                    "{{\"bufferView\":{},\"componentType\":5126,\"count\":{},\"type\":\"VEC3\"{mm}}}",
                    views.len() - 1,
                    arr.len()
                ));
                acc_ids.push(accessors.len() - 1);
            }
            let mut uv_attr = String::new();
            if !uvs.is_empty() {
                let off = bin.len();
                for q in &uvs {
                    for a in q {
                        bin.extend_from_slice(&a.to_le_bytes());
                    }
                }
                views.push(format!("{{\"buffer\":0,\"byteOffset\":{off},\"byteLength\":{},\"target\":34962}}", uvs.len() * 8));
                accessors.push(format!("{{\"bufferView\":{},\"componentType\":5126,\"count\":{},\"type\":\"VEC2\"}}", views.len() - 1, uvs.len()));
                uv_attr = format!(",\"TEXCOORD_0\":{}", accessors.len() - 1);
            }
            prims.push(format!(
                "{{\"attributes\":{{\"POSITION\":{},\"NORMAL\":{}{uv_attr}}},\"material\":{key}}}",
                acc_ids[0], acc_ids[1]
            ));
        }
        gmeshes.push(format!("{{\"name\":\"{}\",\"primitives\":[{}]}}", esc(&mesh.name), prims.join(",")));
    }
    let mut images = Vec::new();
    let mut mats: Vec<String> = m
        .materials
        .iter()
        .enumerate()
        .map(|(i, n)| {
            if let Some(t) = tex.get(i).and_then(|t| t.as_ref()) {
                images.push(format!("{{\"name\":\"{}\",\"mimeType\":\"image/png\",\"uri\":\"data:image/png;base64,{}\"}}", esc(n), b64(&t.png)));
                let am = if t.alpha { ",\"alphaMode\":\"MASK\",\"alphaCutoff\":0.5" } else { "" };
                return format!("{{\"name\":\"{}\",\"pbrMetallicRoughness\":{{\"baseColorTexture\":{{\"index\":{}}},\"metallicFactor\":0,\"roughnessFactor\":0.9}},\"doubleSided\":true{am}}}", esc(n), images.len() - 1);
            }
            let c = color_for(n);
            format!("{{\"name\":\"{}\",\"pbrMetallicRoughness\":{{\"baseColorFactor\":[{},{},{},1],\"metallicFactor\":0,\"roughnessFactor\":0.9}},\"doubleSided\":true}}", esc(n), c[0], c[1], c[2])
        })
        .collect();
    mats.push("{\"name\":\"_no_material\",\"pbrMetallicRoughness\":{\"baseColorFactor\":[0.7,0.7,0.7,1],\"metallicFactor\":0},\"doubleSided\":true}".into());

    // nodes: model nodes 0..N, then one mesh node per model node that has a mesh, then the root.
    let n = m.nodes.len();
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut roots = Vec::new();
    for (i, nd) in m.nodes.iter().enumerate() {
        match nd.parent {
            Some(p) => children[p as usize].push(i),
            None => roots.push(i),
        }
    }
    let mut extra = Vec::new();
    let mut gnodes = Vec::new();
    for (i, nd) in m.nodes.iter().enumerate() {
        let mut ch = children[i].clone();
        // mesh nodes and the root are pushed after all model nodes, in this order
        if nd.mesh >= 0 && (nd.mesh as usize) < gmeshes.len() {
            let id = n + extra.len();
            extra.push(format!(
                "{{\"name\":\"{}_mesh\",\"translation\":[{},{},{}],\"mesh\":{}}}",
                esc(&nd.name), nd.pivot[0], nd.pivot[1], nd.pivot[2], nd.mesh
            ));
            ch.push(id);
        }
        let q = node_quat(nd.pitch, nd.yaw, nd.roll);
        let chs = if ch.is_empty() { String::new() } else { format!(",\"children\":[{}]", ch.iter().map(|c| c.to_string()).collect::<Vec<_>>().join(",")) };
        gnodes.push(format!(
            "{{\"name\":\"{}\",\"translation\":[{},{},{}],\"rotation\":[{},{},{},{}]{chs}}}",
            esc(&nd.name), nd.pos[0], nd.pos[1], nd.pos[2], q[0], q[1], q[2], q[3]
        ));
    }
    let root_id = n + extra.len();
    gnodes.extend(extra);
    let s = std::f64::consts::FRAC_1_SQRT_2;
    gnodes.push(format!(
        "{{\"name\":\"grime_zup_to_gltf_yup\",\"rotation\":[{},0,0,{}],\"children\":[{}]}}",
        -s, s, roots.iter().map(|c| c.to_string()).collect::<Vec<_>>().join(",")
    ));
    let stats = Stats { nodes: gnodes.len(), meshes: gmeshes.len(), triangles: tris_total };
    let (generator, texjson) = if images.is_empty() {
        ("retrorbis-grim 0.1.0 (grim-fandango-modtools step 1)".to_string(), String::new())
    } else {
        let tx: Vec<String> = (0..images.len()).map(|i| format!("{{\"sampler\":0,\"source\":{i}}}")).collect();
        (
            format!("retrorbis-grim 0.2.0 (grim-fandango-modtools step 2{})", if tag.is_empty() { String::new() } else { format!(", {}", esc(tag)) }),
            format!(",\"samplers\":[{{\"magFilter\":9729,\"minFilter\":9729,\"wrapS\":10497,\"wrapT\":10497}}],\"textures\":[{}],\"images\":[{}]", tx.join(","), images.join(",")),
        )
    };
    let json = format!(
        "{{\"asset\":{{\"version\":\"2.0\",\"generator\":\"{generator}\"}},\"scene\":0,\"scenes\":[{{\"name\":\"{}\",\"nodes\":[{root_id}]}}],\"nodes\":[{}],\"meshes\":[{}],\"materials\":[{}]{texjson},\"accessors\":[{}],\"bufferViews\":[{}],\"buffers\":[{{\"byteLength\":{},\"uri\":\"data:application/octet-stream;base64,{}\"}}]}}\n",
        esc(&m.name), gnodes.join(","), gmeshes.join(","), mats.join(","), accessors.join(","), views.join(","), bin.len(), b64(&bin)
    );
    (json, stats)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn base64_known() {
        assert_eq!(b64(b"Man"), "TWFu");
        assert_eq!(b64(b"Ma"), "TWE=");
        assert_eq!(b64(b"M"), "TQ==");
    }
    #[test]
    fn quat_identity_and_yaw() {
        let q = node_quat(0.0, 0.0, 0.0);
        assert!((q[3] - 1.0).abs() < 1e-12);
        let q = node_quat(0.0, 90.0, 0.0);
        assert!((q[2] - std::f64::consts::FRAC_1_SQRT_2).abs() < 1e-9);
    }
}
