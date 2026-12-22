// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
//! Minimal 32-bit PE reader (file or in-memory image): sections and import table.

#[derive(Debug, Clone)]
pub struct Section {
    pub name: String,
    pub va: u32,
    pub vsize: u32,
    pub raw: u32,
    pub rawsize: u32,
    pub exec: bool,
}

#[derive(Debug, Clone)]
pub struct Pe {
    pub machine: u16,
    pub image_base: u32,
    pub size_of_image: u32,
    pub import_rva: u32,
    pub sections: Vec<Section>,
}

fn u16le(b: &[u8], o: usize) -> Option<u16> {
    b.get(o..o + 2).map(|x| u16::from_le_bytes([x[0], x[1]]))
}
fn u32le(b: &[u8], o: usize) -> Option<u32> {
    b.get(o..o + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]))
}

pub fn parse(b: &[u8]) -> Result<Pe, String> {
    if b.get(0..2) != Some(b"MZ") {
        return Err("missing MZ".into());
    }
    let pe = u32le(b, 0x3c).ok_or("e_lfanew")? as usize;
    if b.get(pe..pe + 4) != Some(b"PE\0\0") {
        return Err("missing PE".into());
    }
    let machine = u16le(b, pe + 4).ok_or("machine")?;
    let nsec = u16le(b, pe + 6).ok_or("nsec")? as usize;
    let optsz = u16le(b, pe + 20).ok_or("optsz")? as usize;
    let oh = pe + 24;
    if u16le(b, oh) != Some(0x10b) {
        return Err("not a PE32 (a 32-bit exe/DLL is required)".into());
    }
    let image_base = u32le(b, oh + 28).ok_or("imagebase")?;
    let size_of_image = u32le(b, oh + 56).ok_or("sizeofimage")?;
    let import_rva = u32le(b, oh + 96 + 8).ok_or("import dir")?;
    let so = oh + optsz;
    let mut sections = Vec::new();
    for i in 0..nsec {
        let s = so + 40 * i;
        let name_b = b.get(s..s + 8).ok_or("section")?;
        let end = name_b.iter().position(|&c| c == 0).unwrap_or(8);
        let ch = u32le(b, s + 36).ok_or("flags")?;
        sections.push(Section {
            name: String::from_utf8_lossy(&name_b[..end]).to_string(),
            va: u32le(b, s + 12).ok_or("va")?,
            vsize: u32le(b, s + 8).ok_or("vs")?,
            raw: u32le(b, s + 20).ok_or("raw")?,
            rawsize: u32le(b, s + 16).ok_or("rs")?,
            exec: ch & 0x2000_0000 != 0,
        });
    }
    Ok(Pe { machine, image_base, size_of_image, import_rva, sections })
}

impl Pe {
    /// Converts RVA to buffer offset (`memory` = true means mapped image where offset == RVA).
    pub fn rva_to_off(&self, rva: u32, memory: bool) -> Option<usize> {
        if memory {
            return Some(rva as usize);
        }
        for s in &self.sections {
            let span = s.vsize.max(s.rawsize);
            if rva >= s.va && rva < s.va + span {
                return Some((rva - s.va + s.raw) as usize);
            }
        }
        None
    }
}

fn cstr(b: &[u8], o: usize) -> Option<String> {
    let e = b.get(o..)?.iter().position(|&c| c == 0)?;
    Some(String::from_utf8_lossy(&b[o..o + e]).to_string())
}

/// RVA of the IAT slot (4 bytes) of the imported `func` from `dll` (name case-insensitive).
pub fn find_import_slot(b: &[u8], pe: &Pe, memory: bool, dll: &str, func: &str) -> Option<u32> {
    if pe.import_rva == 0 {
        return None;
    }
    let mut o = pe.rva_to_off(pe.import_rva, memory)?;
    loop {
        let ot = u32le(b, o)?;
        let name = u32le(b, o + 12)?;
        let ft = u32le(b, o + 16)?;
        if name == 0 {
            return None;
        }
        let dname = cstr(b, pe.rva_to_off(name, memory)?)?;
        if dname.eq_ignore_ascii_case(dll) {
            let names = if ot != 0 { ot } else { ft };
            let mut t = pe.rva_to_off(names, memory)?;
            let mut idx = 0u32;
            loop {
                let v = u32le(b, t)?;
                if v == 0 {
                    break;
                }
                if v & 0x8000_0000 == 0 {
                    let fname = cstr(b, pe.rva_to_off(v & 0x7fff_ffff, memory)? + 2)?;
                    if fname == func {
                        return Some(ft + 4 * idx);
                    }
                }
                t += 4;
                idx += 1;
            }
        }
        o += 20;
    }
}

/// Returns the names of DLLs imported by the executable in import-table order.
pub fn import_dlls(b: &[u8], pe: &Pe, memory: bool) -> Vec<String> {
    let mut out = Vec::new();
    if pe.import_rva == 0 {
        return out;
    }
    let Some(mut o) = pe.rva_to_off(pe.import_rva, memory) else { return out };
    while out.len() < 256 {
        let (Some(name), Some(ft)) = (u32le(b, o + 12), u32le(b, o + 16)) else { break };
        if name == 0 && ft == 0 {
            break;
        }
        match pe.rva_to_off(name, memory).and_then(|x| cstr(b, x)) {
            Some(n) => out.push(n),
            None => break,
        }
        o += 20;
    }
    out
}

/// names of the functions imported from `dll` (case-insensitive); the ordinals as "#n".
pub fn import_names(b: &[u8], pe: &Pe, memory: bool, dll: &str) -> Vec<String> {
    let mut out = Vec::new();
    if pe.import_rva == 0 {
        return out;
    }
    let Some(mut o) = pe.rva_to_off(pe.import_rva, memory) else { return out };
    for _ in 0..256 {
        let (Some(ot), Some(name), Some(ft)) = (u32le(b, o), u32le(b, o + 12), u32le(b, o + 16)) else { break };
        if name == 0 {
            break;
        }
        let dname = pe.rva_to_off(name, memory).and_then(|x| cstr(b, x)).unwrap_or_default();
        if dname.eq_ignore_ascii_case(dll) {
            let names = if ot != 0 { ot } else { ft };
            let Some(mut t) = pe.rva_to_off(names, memory) else { break };
            while out.len() < 4096 {
                let Some(v) = u32le(b, t) else { break };
                if v == 0 {
                    break;
                }
                if v & 0x8000_0000 != 0 {
                    out.push(format!("#{}", v & 0xffff));
                } else if let Some(f) = pe.rva_to_off(v & 0x7fff_ffff, memory).and_then(|x| cstr(b, x + 2)) {
                    out.push(f);
                }
                t += 4;
            }
        }
        o += 20;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_garbage() {
        assert!(parse(b"not a pe").is_err());
        assert!(parse(&[0u8; 100]).is_err());
    }
}
