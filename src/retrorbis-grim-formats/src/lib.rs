// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
//! GrimE (Grim Fandango, 1998) format readers and open-format writers.
//! All code is ours; formats were studied from public descriptions and checked on the files.
pub mod bm;
pub mod gltf;
pub mod lua;
pub mod mat;
pub mod mcb;
pub mod model;
pub mod png;
pub mod text;

pub(crate) fn le32(b: &[u8], o: usize) -> Result<u32, String> {
    b.get(o..o + 4)
        .map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
        .ok_or_else(|| format!("read u32 past end at 0x{o:x} (len {})", b.len()))
}

pub(crate) fn lef32(b: &[u8], o: usize) -> Result<f32, String> {
    le32(b, o).map(f32::from_bits)
}
