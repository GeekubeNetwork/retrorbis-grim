// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
//! Binary `.3do` models (magic "LDOM"). Layout checked on the files: materials (32-byte names),
//! model name, geosets -> meshes -> faces, then a hierarchy of 184-byte nodes, then a 52-byte trailer.
use crate::{le32, lef32};

#[derive(Debug, Clone)]
pub struct Face {
    pub kind: u32,
    pub verts: Vec<u32>,
    pub tex_verts: Option<Vec<u32>>,
    pub material: Option<u32>,
    pub normal: [f32; 3],
}

#[derive(Debug, Clone)]
pub struct Mesh {
    pub name: String,
    pub geometry_mode: u32,
    pub lighting_mode: u32,
    pub texture_mode: u32,
    pub vertices: Vec<[f32; 3]>,
    pub tex_verts: Vec<[f32; 2]>,
    pub faces: Vec<Face>,
    pub normals: Vec<[f32; 3]>,
    pub radius: f32,
}

#[derive(Debug, Clone)]
pub struct Node {
    pub name: String,
    pub flags: u32,
    pub kind: u32,
    pub mesh: i32,
    pub depth: u32,
    pub parent: Option<u32>,
    pub child: Option<u32>,
    pub sibling: Option<u32>,
    pub num_children: u32,
    pub pivot: [f32; 3],
    pub pos: [f32; 3],
    pub pitch: f32,
    pub yaw: f32,
    pub roll: f32,
}

#[derive(Debug, Clone)]
pub struct Model {
    pub materials: Vec<String>,
    pub name: String,
    pub geosets: Vec<Vec<Mesh>>,
    pub nodes: Vec<Node>,
    pub radius: f32,
    pub insert_offset: [f32; 3],
    pub trailing_bytes: usize,
}

struct Cur<'a> {
    d: &'a [u8],
    p: usize,
}

impl<'a> Cur<'a> {
    fn u32(&mut self) -> Result<u32, String> {
        let v = le32(self.d, self.p)?;
        self.p += 4;
        Ok(v)
    }
    fn i32(&mut self) -> Result<i32, String> {
        self.u32().map(|v| v as i32)
    }
    fn f32(&mut self) -> Result<f32, String> {
        let v = lef32(self.d, self.p)?;
        self.p += 4;
        Ok(v)
    }
    fn v3(&mut self) -> Result<[f32; 3], String> {
        Ok([self.f32()?, self.f32()?, self.f32()?])
    }
    fn skip(&mut self, n: usize) -> Result<(), String> {
        if self.p + n > self.d.len() {
            return Err(format!("skip past end at 0x{:x}", self.p));
        }
        self.p += n;
        Ok(())
    }
    fn name(&mut self, n: usize) -> Result<String, String> {
        let s = self.d.get(self.p..self.p + n).ok_or("name past end")?;
        self.p += n;
        let end = s.iter().position(|&c| c == 0).unwrap_or(n);
        Ok(s[..end].iter().map(|&c| c as char).collect())
    }
    fn count(&mut self, max: u32, what: &str) -> Result<usize, String> {
        let v = self.u32()?;
        if v > max {
            return Err(format!("implausible {what} count {v} at 0x{:x}", self.p - 4));
        }
        Ok(v as usize)
    }
}

pub fn parse(d: &[u8]) -> Result<Model, String> {
    if d.len() < 8 || &d[0..4] != b"LDOM" {
        return Err("not a binary 3DO (magic LDOM)".into());
    }
    let mut c = Cur { d, p: 4 };
    let nmat = c.count(1024, "material")?;
    let mut materials = Vec::with_capacity(nmat);
    for _ in 0..nmat {
        materials.push(c.name(32)?);
    }
    let name = c.name(32)?;
    c.skip(4)?;
    let ngeo = c.count(64, "geoset")?;
    let mut geosets = Vec::new();
    for _ in 0..ngeo {
        let nmesh = c.count(4096, "mesh")?;
        let mut meshes = Vec::new();
        for _ in 0..nmesh {
            meshes.push(mesh(&mut c, nmat)?);
        }
        geosets.push(meshes);
    }
    c.skip(4)?;
    let nnodes = c.count(4096, "node")?;
    let mut nodes = Vec::new();
    for _ in 0..nnodes {
        let name = c.name(64)?;
        let flags = c.u32()?;
        c.skip(4)?;
        let kind = c.u32()?;
        let mesh = c.i32()?;
        let depth = c.u32()?;
        let parent_ptr = c.u32()?;
        let num_children = c.u32()?;
        let child_ptr = c.u32()?;
        let sibling_ptr = c.u32()?;
        let pivot = c.v3()?;
        let pos = c.v3()?;
        let pitch = c.f32()?;
        let yaw = c.f32()?;
        let roll = c.f32()?;
        c.skip(48)?;
        let parent = if parent_ptr != 0 { Some(c.u32()?) } else { None };
        let child = if child_ptr != 0 { Some(c.u32()?) } else { None };
        let sibling = if sibling_ptr != 0 { Some(c.u32()?) } else { None };
        nodes.push(Node { name, flags, kind, mesh, depth, parent, child, sibling, num_children, pivot, pos, pitch, yaw, roll });
    }
    for (i, n) in nodes.iter().enumerate() {
        for r in [n.parent, n.child, n.sibling].into_iter().flatten() {
            if r as usize >= nodes.len() {
                return Err(format!("node {i} references node {r} of {}", nodes.len()));
            }
        }
        if n.mesh >= 0 && geosets.first().map(|g| n.mesh as usize >= g.len()).unwrap_or(true) {
            return Err(format!("node {i} references mesh {}", n.mesh));
        }
    }
    let radius = c.f32()?;
    c.skip(36)?;
    let insert_offset = c.v3()?;
    Ok(Model { materials, name, geosets, nodes, radius, insert_offset, trailing_bytes: d.len() - c.p })
}

fn mesh(c: &mut Cur, nmat: usize) -> Result<Mesh, String> {
    let name = c.name(32)?;
    c.skip(4)?;
    let geometry_mode = c.u32()?;
    let lighting_mode = c.u32()?;
    let texture_mode = c.u32()?;
    let nv = c.count(65536, "vertex")?;
    let nt = c.count(65536, "texvert")?;
    let nf = c.count(65536, "face")?;
    let mut vertices = Vec::with_capacity(nv);
    for _ in 0..nv {
        vertices.push(c.v3()?);
    }
    let mut tex_verts = Vec::with_capacity(nt);
    for _ in 0..nt {
        tex_verts.push([c.f32()?, c.f32()?]);
    }
    c.skip(nv * 4)?; // per-vertex intensity
    c.skip(nv * 4)?; // unknown per-vertex block
    let mut faces = Vec::with_capacity(nf);
    for _ in 0..nf {
        c.skip(4)?;
        let kind = c.u32()?;
        let _geo = c.u32()?;
        let _light = c.u32()?;
        let _tex = c.u32()?;
        let n = c.count(64, "face vertex")?;
        c.skip(4)?;
        let tex_ptr = c.u32()?;
        let mat_ptr = c.u32()?;
        c.skip(12)?;
        let _extra_light = c.f32()?;
        c.skip(12)?;
        let normal = c.v3()?;
        let mut verts = Vec::with_capacity(n);
        for _ in 0..n {
            let v = c.u32()?;
            if v as usize >= nv {
                return Err(format!("face vertex index {v} >= {nv} in mesh {name}"));
            }
            verts.push(v);
        }
        let tex_verts = if tex_ptr != 0 {
            let mut t = Vec::with_capacity(n);
            for _ in 0..n {
                t.push(c.u32()?);
            }
            Some(t)
        } else {
            None
        };
        let material = if mat_ptr != 0 {
            let m = c.u32()?;
            if m as usize >= nmat {
                return Err(format!("material index {m} >= {nmat}"));
            }
            Some(m)
        } else {
            None
        };
        faces.push(Face { kind, verts, tex_verts, material, normal });
    }
    let mut normals = Vec::with_capacity(nv);
    for _ in 0..nv {
        normals.push(c.v3()?);
    }
    let _shadow = c.u32()?;
    c.skip(4)?;
    let radius = c.f32()?;
    c.skip(24)?;
    Ok(Mesh { name, geometry_mode, lighting_mode, texture_mode, vertices, tex_verts, faces, normals, radius })
}

impl Model {
    pub fn triangle_count(&self) -> usize {
        self.geosets
            .first()
            .map(|g| g.iter().flat_map(|m| &m.faces).map(|f| f.verts.len().saturating_sub(2)).sum())
            .unwrap_or(0)
    }
    pub fn vertex_count(&self) -> usize {
        self.geosets.first().map(|g| g.iter().map(|m| m.vertices.len()).sum()).unwrap_or(0)
    }
}
