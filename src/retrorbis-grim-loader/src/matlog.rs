// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
//! (diagnostic): material-open log (toml log_materials, default on in this build).
//! Every .mat / .mat.N.mcb request seen by the game open_file hook is grouped per material; the line is written once the
//! material is complete (its uploads arrived, or a short timeout), one line per unique material name per room/set.
//! The source comes from what the game asked for: a Mods override served by the loader, the Remastered HD .mcb files
//! (MATERIALS.lab), or only the original .mat (DATA*.LAB). The mcb size is read from the LAB directory + DDS header;
//! the uploaded size comes from the texture upload hooks (glTexImage2D / glCompressedTexImage2D) right after the opens.
//! Observation only: nothing is replaced or redirected here.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// frames to wait for the uploads of a material before writing its line without an uploaded size
pub const FLUSH_FRAMES: u32 = 3;

/// ".mat" or ".mat.N.mcb" (lower case basename) -> (material name with .mat, mcb index or None)
pub fn split_material(base: &str) -> Option<(String, Option<u32>)> {
    if let Some(stem) = base.strip_suffix(".mat") {
        return if stem.is_empty() { None } else { Some((base.to_string(), None)) };
    }
    let rest = base.strip_suffix(".mcb")?;
    let (mat, idx) = rest.rsplit_once(".")?;
    if !mat.ends_with(".mat") || idx.is_empty() || !idx.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some((mat.to_string(), idx.parse().ok()))
}

#[derive(Clone, Debug, Default)]
pub struct Pending {
    room: String,
    frame: u32,
    mat_seen: bool,
    mcbs: Vec<u32>,
    mods: Vec<String>,
    failed: bool,
    uploads: Vec<(i32, i32, u32)>,
    last_upload_frame: u32,
}

#[derive(Default)]
pub struct MatLog {
    pending: BTreeMap<String, Pending>,
    /// (room, material) already written
    done: BTreeSet<(String, String)>,
    /// material of the last material request (uploads right after it belong to it)
    last: Option<(String, u32)>,
    pub lines: u32,
}

impl MatLog {
    pub const fn new() -> MatLog {
        MatLog { pending: BTreeMap::new(), done: BTreeSet::new(), last: None, lines: 0 }
    }
    pub fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }
    /// a material request; `mods` = the Mods path served instead of the game file (if any)
    pub fn on_request(&mut self, mat: &str, mcb: Option<u32>, room: &str, frame: u32, mods: Option<&str>, ok: bool) {
        self.last = Some((mat.to_string(), frame));
        self.touch(mat, frame);
        if self.done.contains(&(room.to_string(), mat.to_string())) {
            return;
        }
        let p = self.pending.entry(mat.to_string()).or_insert_with(|| Pending { room: room.to_string(), frame, ..Default::default() });
        if p.room != room && p.mcbs.is_empty() && !p.mat_seen {
            p.room = room.to_string();
        }
        match mcb {
            None => p.mat_seen = true,
            Some(i) => {
                if !p.mcbs.contains(&i) {
                    p.mcbs.push(i);
                }
            }
        }
        if let Some(m) = mods {
            let b = m.rsplit(['/', '\\']).next().unwrap_or(m).to_string();
            if !p.mods.contains(&b) {
                p.mods.push(b);
            }
        }
        if !ok {
            p.failed = true;
        }
    }

    /// a level-0 texture upload (w x h, GL internal format). Returns true if attached to a material.
    pub fn on_upload(&mut self, frame: u32, w: i32, h: i32, ifmt: u32) -> bool {
        let Some((mat, f0)) = self.last.clone() else { return false };
        if frame.wrapping_sub(f0) > 1 || w <= 0 || h <= 0 {
            return false;
        }
        // backgrounds / depth (640x480) and the screen-sized targets are not material textures
        if w == 640 && h == 480 {
            return false;
        }
        let Some(p) = self.pending.get_mut(&mat) else { return false };
        if !p.uploads.iter().any(|u| u.0 == w && u.1 == h) {
            p.uploads.push((w, h, ifmt));
        }
        p.last_upload_frame = frame;
        true
    }

    /// materials ready to be written: no request of the same material for FLUSH_FRAMES frames (uploads included), or forced
    pub fn take_ready(&mut self, frame: u32, force: bool) -> Vec<(String, Pending)> {
        let ready: Vec<String> = self
            .pending
            .iter()
            .filter(|(_, p)| force || frame.wrapping_sub(p.frame.max(p.last_upload_frame)) >= FLUSH_FRAMES)
            .map(|(k, _)| k.clone())
            .collect();
        let mut out = Vec::new();
        for k in ready {
            if let Some(p) = self.pending.remove(&k) {
                if self.done.insert((p.room.clone(), k.clone())) {
                    out.push((k, p));
                }
            }
        }
        out
    }

    /// a repeated request keeps the material open (its later mcb files / uploads still belong to it)
    pub fn touch(&mut self, mat: &str, frame: u32) {
        if let Some(p) = self.pending.get_mut(mat) {
            p.frame = frame;
        }
    }
}

/// sizes from the game archives: HD mcb (MATERIALS.lab, MATERIALSPATCH001.LAB) and original .mat (DATA*.LAB)
#[derive(Default)]
pub struct Archives {
    pub hd: BTreeMap<String, (u32, u32, u32, String)>, // mcb name -> (w, h, bytes, fourcc)
    pub orig: BTreeMap<String, (u32, u32, u32)>,       // mat name -> (w, h, images) from the colour table header
    pub notes: Vec<String>,
}

fn le32(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}

/// LABN directory: Vec<(name lower, offset, size)>
fn lab_dir(f: &mut File) -> Option<Vec<(String, u32, u32)>> {
    let mut hdr = [0u8; 16];
    f.seek(SeekFrom::Start(0)).ok()?;
    f.read_exact(&mut hdr).ok()?;
    if &hdr[0..4] != b"LABN" {
        return None;
    }
    let count = le32(&hdr, 8) as usize;
    let ss = le32(&hdr, 12) as usize;
    if count > 200_000 || ss > 64 << 20 {
        return None;
    }
    let mut dir = vec![0u8; count * 16];
    f.read_exact(&mut dir).ok()?;
    let mut names = vec![0u8; ss];
    f.read_exact(&mut names).ok()?;
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let r = &dir[i * 16..i * 16 + 16];
        let no = le32(r, 0) as usize;
        if no >= names.len() {
            continue;
        }
        let end = names[no..].iter().position(|&c| c == 0).map(|p| no + p).unwrap_or(names.len());
        let name: String = names[no..end].iter().map(|&c| c as char).collect();
        out.push((name.to_lowercase(), le32(r, 4), le32(r, 8)));
    }
    Some(out)
}

fn read_at(f: &mut File, off: u32, n: usize) -> Option<Vec<u8>> {
    f.seek(SeekFrom::Start(off as u64)).ok()?;
    let mut b = vec![0u8; n];
    f.read_exact(&mut b).ok()?;
    Some(b)
}

/// MCBH container: "MCBH" ..., "MCIM" at 0x10, "DDS " at 0x1c; DDS height at 0x28, width at 0x2c, FourCC at 0x70
pub fn mcb_dims(b: &[u8]) -> Option<(u32, u32, String)> {
    if b.len() < 0x74 || &b[0..4] != b"MCBH" || &b[0x1c..0x20] != b"DDS " {
        return None;
    }
    let h = le32(b, 0x28);
    let w = le32(b, 0x2c);
    let fc = &b[0x70..0x74];
    let fourcc = if fc.iter().all(|c| c.is_ascii_graphic()) { String::from_utf8_lossy(fc).to_string() } else { format!("fmt{:#x}", le32(b, 0x54)) };
    Some((w, h, fourcc))
}

/// original "MAT " file: colour table header at 0x40: u32 bytes, ..., u32 width, u32 height (checked against the namemap)
pub fn mat_dims(b: &[u8]) -> Option<(u32, u32, u32)> {
    if b.len() < 0x7c || &b[0..4] != b"MAT " {
        return None;
    }
    let images = le32(b, 0x0c);
    let w = le32(b, 0x74);
    let h = le32(b, 0x78);
    if w == 0 || h == 0 || w > 8192 || h > 8192 {
        return None;
    }
    Some((w, h, images))
}

fn find_ci(dir: &Path, name: &str) -> Option<std::path::PathBuf> {
    let direct = dir.join(name);
    if direct.is_file() {
        return Some(direct);
    }
    std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).find(|p| p.file_name().map(|f| f.to_string_lossy().eq_ignore_ascii_case(name)).unwrap_or(false))
}

impl Archives {
    pub fn load(game_dir: &str) -> Archives {
        let mut a = Archives::default();
        let dir = Path::new(game_dir);
        for lab in ["MATERIALS.lab", "MATERIALSPATCH001.LAB"] {
            let Some(p) = find_ci(dir, lab) else { a.notes.push(format!("{} not found", lab)); continue };
            let Ok(mut f) = File::open(&p) else { a.notes.push(format!("{} not readable", lab)); continue };
            let Some(entries) = lab_dir(&mut f) else { a.notes.push(format!("{}: bad directory", lab)); continue };
            let mut n = 0;
            for (name, off, size) in entries {
                if !name.ends_with(".mcb") || a.hd.contains_key(&name) {
                    continue;
                }
                if let Some((w, h, fc)) = read_at(&mut f, off, 0x74.min(size as usize)).and_then(|b| mcb_dims(&b)) {
                    a.hd.insert(name, (w, h, size, fc));
                    n += 1;
                }
            }
            a.notes.push(format!("{}: {} mcb", lab, n));
        }
        for i in 0..10 {
            let lab = format!("DATA{:03}.LAB", i);
            let Some(p) = find_ci(dir, &lab) else { continue };
            let Ok(mut f) = File::open(&p) else { continue };
            let Some(entries) = lab_dir(&mut f) else { continue };
            let mut n = 0;
            for (name, off, size) in entries {
                if !name.ends_with(".mat") || a.orig.contains_key(&name) {
                    continue;
                }
                if let Some(d) = read_at(&mut f, off, 0x7c.min(size as usize)).and_then(|b| mat_dims(&b)) {
                    a.orig.insert(name, d);
                    n += 1;
                }
            }
            a.notes.push(format!("{}: {} mat", lab, n));
        }
        a
    }
}

fn ifmt_name(f: u32) -> String {
    match f {
        0x8058 => "RGBA8".into(),
        0x8051 => "RGB8".into(),
        0x83f0 => "DXT1".into(),
        0x83f1 => "DXT1A".into(),
        0x83f2 => "DXT3".into(),
        0x83f3 => "DXT5".into(),
        0x1908 => "RGBA".into(),
        _ => format!("{:#x}", f),
    }
}

/// the log line for one finished material
pub fn format_line(name: &str, p_room: &str, mat_seen: bool, mcbs: &[u32], mods: &[String], failed: bool, uploads: &[(i32, i32, u32)], a: &Archives) -> String {
    let room = if p_room.is_empty() { "unknown" } else { p_room };
    let mut mcbs = mcbs.to_vec();
    mcbs.sort();
    let source = if !mods.is_empty() {
        format!("Mods override ({})", mods.join(", "))
    } else if !mcbs.is_empty() {
        let parts: Vec<String> = mcbs
            .iter()
            .map(|i| {
                let n = format!("{}.{}.mcb", name, i);
                match a.hd.get(&n) {
                    Some((w, h, bytes, fc)) => format!("{} {}x{} {} {} bytes", n, w, h, fc, bytes),
                    None => format!("{} (not in MATERIALS.lab index)", n),
                }
            })
            .collect();
        format!("Remastered HD MATERIALS: {}", parts.join(", "))
    } else if mat_seen {
        match a.orig.get(name) {
            Some((w, h, im)) => format!("original LAB only (no HD mcb requested): {} {}x{}{}", name, w, h, if *im > 1 { format!(", {} images", im) } else { String::new() }),
            None => format!("original LAB only (no HD mcb requested): {}", name),
        }
    } else {
        "unknown".to_string()
    };
    let up = if uploads.is_empty() {
        "not seen".to_string()
    } else {
        uploads.iter().map(|(w, h, f)| format!("{}x{} {}", w, h, ifmt_name(*f))).collect::<Vec<_>>().join(", ")
    };
    format!("matlog: {} | room {} | source {} | uploaded {}{}", name, room, source, up, if failed { " | open FAILED" } else { "" })
}

impl MatLog {
    pub fn lines_for(&mut self, frame: u32, force: bool, a: &Archives) -> Vec<String> {
        let ready = self.take_ready(frame, force);
        let mut out = Vec::new();
        for (k, p) in ready {
            out.push(format_line(&k, &p.room, p.mat_seen, &p.mcbs, &p.mods, p.failed, &p.uploads, a));
            self.lines += 1;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_material_names() {
        assert_eq!(split_material("cards.mat"), Some(("cards.mat".into(), None)));
        assert_eq!(split_material("cards.mat.0.mcb"), Some(("cards.mat".into(), Some(0))));
        assert_eq!(split_material("card.mat.1.mcb"), Some(("card.mat".into(), Some(1))));
        assert_eq!(split_material("scythe_short.3do"), None);
        assert_eq!(split_material("x.mat.a.mcb"), None);
        assert_eq!(split_material(".mat"), None);
    }

    #[test]
    fn matlog_lines_once_per_room() {
        let mut a = Archives::default();
        a.hd.insert("cards.mat.0.mcb".into(), (2048, 2048, 5592588, "DXT5".into()));
        a.orig.insert("tix.mat".into(), (128, 64, 1));
        let mut m = MatLog::default();
        m.on_request("cards.mat", None, "suitset_0_", 100, None, true);
        m.on_request("cards.mat", Some(0), "suitset_0_", 100, None, true);
        assert!(m.on_upload(100, 2048, 2048, 0x83f3));
        m.on_request("tix.mat", None, "suitset_0_", 101, None, true);
        assert!(m.on_upload(101, 128, 64, 0x8058));
        let l = m.lines_for(105, false, &a);
        assert_eq!(l.len(), 2, "{:?}", l);
        assert_eq!(l[0], "matlog: cards.mat | room suitset_0_ | source Remastered HD MATERIALS: cards.mat.0.mcb 2048x2048 DXT5 5592588 bytes | uploaded 2048x2048 DXT5");
        assert_eq!(l[1], "matlog: tix.mat | room suitset_0_ | source original LAB only (no HD mcb requested): tix.mat 128x64 | uploaded 128x64 RGBA8");
        // same room again: not written twice
        m.on_request("cards.mat", None, "suitset_0_", 200, None, true);
        m.on_request("cards.mat", Some(0), "suitset_0_", 200, None, true);
        assert!(m.lines_for(210, false, &a).is_empty());
        // another room: written again; a Mods override is reported; no upload -> not seen
        m.on_request("cards.mat", Some(0), "ha_2_intls", 300, Some("C:/game/Mods/r5-mat-test/assets/mat/cards.mat.0.mcb"), true);
        let l = m.lines_for(300, true, &a);
        assert_eq!(l, vec!["matlog: cards.mat | room ha_2_intls | source Mods override (cards.mat.0.mcb) | uploaded not seen".to_string()]);
    }

    #[test]
    fn headers() {
        let mut b = vec![0u8; 0x80];
        b[0..4].copy_from_slice(b"MCBH");
        b[0x1c..0x20].copy_from_slice(b"DDS ");
        b[0x28..0x2c].copy_from_slice(&2048u32.to_le_bytes());
        b[0x2c..0x30].copy_from_slice(&1024u32.to_le_bytes());
        b[0x70..0x74].copy_from_slice(b"DXT5");
        assert_eq!(mcb_dims(&b), Some((1024, 2048, "DXT5".into())));
        let mut m = vec![0u8; 0x80];
        m[0..4].copy_from_slice(b"MAT ");
        m[0x0c..0x10].copy_from_slice(&1u32.to_le_bytes());
        m[0x74..0x78].copy_from_slice(&128u32.to_le_bytes());
        m[0x78..0x7c].copy_from_slice(&64u32.to_le_bytes());
        assert_eq!(mat_dims(&m), Some((128, 64, 1)));
    }
}
