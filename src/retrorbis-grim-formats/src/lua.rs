// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
//! Inspection (not decompilation) of GrimE Lua bytecode: header check and string references.
//! Observed on the files: header ESC "Lua" + version byte 0x31 (Lua 3.1); string constants are
//! stored bit-inverted (each byte NOT-ed).

#[derive(Debug)]
pub struct LuaInfo {
    pub version: u8,
    pub header_hex: String,
    pub strings: Vec<String>,
}

pub fn inspect(d: &[u8]) -> Result<LuaInfo, String> {
    if d.len() < 5 || &d[0..4] != b"\x1bLua" {
        return Err("not Lua bytecode (ESC Lua)".into());
    }
    let header_hex = d[..d.len().min(8)].iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(" ");
    let inv: Vec<u8> = d.iter().map(|b| !b).collect();
    let mut strings = Vec::new();
    let mut cur = Vec::new();
    for &b in inv.iter().chain(std::iter::once(&0u8)) {
        if (0x20..0x7f).contains(&b) {
            cur.push(b);
        } else {
            if b == 0 && cur.len() >= 3 {
                strings.push(String::from_utf8_lossy(&cur).to_string());
            }
            cur.clear();
        }
    }
    Ok(LuaInfo { version: d[4], header_hex, strings })
}

/// Strings that look like asset file names.
pub fn asset_refs(info: &LuaInfo) -> Vec<String> {
    let exts = [".3do", ".cos", ".set", ".bm", ".zbm", ".mat", ".key", ".lua", ".snm", ".imu", ".wav", ".lip"];
    let mut v: Vec<String> = info
        .strings
        .iter()
        .filter(|s| {
            let l = s.to_ascii_lowercase();
            exts.iter().any(|e| l.ends_with(e))
        })
        .cloned()
        .collect();
    v.sort();
    v.dedup();
    v
}
