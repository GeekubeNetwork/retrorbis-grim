// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
//! Minimal DDS (DX10 BC7) texture parser for RetrOrbis HD assets (zero external crates).
//!
//! Supports standard 124-byte DDS_HEADER + 20-byte DDS_HEADER_DXT10 with:
//! - DXGI_FORMAT_BC7_UNORM (98)      -> GL_COMPRESSED_RGBA_BPTC_UNORM (0x8E8C)
//! - DXGI_FORMAT_BC7_UNORM_SRGB (99) -> GL_COMPRESSED_SRGB_ALPHA_BPTC_UNORM (0x8E8D)

pub const DDS_MAGIC: &[u8; 4] = b"DDS ";
pub const FOURCC_DX10: &[u8; 4] = b"DX10";
pub const DXGI_FORMAT_BC7_UNORM: u32 = 98;
pub const DXGI_FORMAT_BC7_UNORM_SRGB: u32 = 99;
pub const GL_COMPRESSED_RGBA_BPTC_UNORM: u32 = 0x8E8C;
pub const GL_COMPRESSED_SRGB_ALPHA_BPTC_UNORM: u32 = 0x8E8D;
const DDS_HEADER_BYTES: usize = 124;
const DXT10_HEADER_BYTES: usize = 20;
const TOTAL_HEADER_BYTES: usize = 4 + DDS_HEADER_BYTES + DXT10_HEADER_BYTES;
const MAX_DIM: u32 = 16384;
const MAX_MIPS: u32 = 16;

#[derive(Debug, Clone)]
pub struct DdsMip {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct DdsImage {
    pub width: u32,
    pub height: u32,
    pub gl_internal_format: u32,
    pub mips: Vec<DdsMip>,
}

/// Computes the exact byte size of one BC7 (16 bytes per 4x4 block) mip level.
pub fn bc7_level_bytes(w: u32, h: u32) -> Option<usize> {
    if w == 0 || h == 0 {
        return None;
    }
    let bw = ((w as u64).checked_add(3)?) / 4;
    let bh = ((h as u64).checked_add(3)?) / 4;
    let bytes = bw.max(1).checked_mul(bh.max(1))?.checked_mul(16)?;
    usize::try_from(bytes).ok()
}

fn u32_le(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

/// Parses a DDS DX10 BC7 file from bytes into base + mip levels ready for glCompressedTexImage2D.
pub fn decode_bc7(data: &[u8]) -> Result<DdsImage, String> {
    if data.len() < TOTAL_HEADER_BYTES {
        return Err(format!("dds too short ({} bytes)", data.len()));
    }
    if &data[0..4] != DDS_MAGIC {
        return Err("invalid DDS magic".into());
    }
    let hdr_size = u32_le(data, 4);
    if hdr_size as usize != DDS_HEADER_BYTES {
        return Err(format!("unexpected DDS header size {}", hdr_size));
    }
    let height = u32_le(data, 12);
    let width = u32_le(data, 16);
    if width == 0 || height == 0 || width > MAX_DIM || height > MAX_DIM {
        return Err(format!("invalid DDS dimensions {}x{}", width, height));
    }
    let mip_count = u32_le(data, 28).max(1);
    if mip_count > MAX_MIPS {
        return Err(format!("invalid DDS mip count {}", mip_count));
    }
    let pf_size = u32_le(data, 76);
    if pf_size != 32 {
        return Err(format!("unexpected DDS_PIXELFORMAT size {}", pf_size));
    }
    if &data[84..88] != FOURCC_DX10 {
        return Err("DDS is not DX10 FourCC".into());
    }
    let dxgi_format = u32_le(data, 128);
    let gl_internal_format = match dxgi_format {
        DXGI_FORMAT_BC7_UNORM => GL_COMPRESSED_RGBA_BPTC_UNORM,
        DXGI_FORMAT_BC7_UNORM_SRGB => GL_COMPRESSED_SRGB_ALPHA_BPTC_UNORM,
        other => return Err(format!("unsupported DXGI format {} (expected BC7)", other)),
    };
    let resource_dim = u32_le(data, 132);
    if resource_dim != 3 {
        return Err(format!("unsupported DDS resourceDimension {} (expected 2D=3)", resource_dim));
    }

    let mut off = TOTAL_HEADER_BYTES;
    let mut mips = Vec::with_capacity(mip_count as usize);
    let mut mw = width;
    let mut mh = height;
    for level in 0..mip_count {
        let sz = bc7_level_bytes(mw, mh).ok_or_else(|| format!("BC7 size overflow at mip {}", level))?;
        let end = off.checked_add(sz).ok_or_else(|| "DDS offset overflow".to_string())?;
        if end > data.len() {
            return Err(format!("DDS truncated at mip {} ({}x{}, need {}, have {})", level, mw, mh, end, data.len()));
        }
        mips.push(DdsMip {
            width: mw,
            height: mh,
            data: data[off..end].to_vec(),
        });
        off = end;
        mw = (mw / 2).max(1);
        mh = (mh / 2).max(1);
    }

    Ok(DdsImage {
        width,
        height,
        gl_internal_format,
        mips,
    })
}

/// Builds a minimal valid BC7 DX10 DDS header (useful for tests and tools).
pub fn encode_header_dx10(width: u32, height: u32, mip_count: u32, srgb: bool) -> [u8; TOTAL_HEADER_BYTES] {
    let mut h = [0u8; TOTAL_HEADER_BYTES];
    h[0..4].copy_from_slice(DDS_MAGIC);
    h[4..8].copy_from_slice(&(DDS_HEADER_BYTES as u32).to_le_bytes());
    let mut flags: u32 = 0x1 | 0x2 | 0x4 | 0x1000 | 0x80000;
    if mip_count > 1 {
        flags |= 0x20000;
    }
    h[8..12].copy_from_slice(&flags.to_le_bytes());
    h[12..16].copy_from_slice(&height.to_le_bytes());
    h[16..20].copy_from_slice(&width.to_le_bytes());
    let pitch = bc7_level_bytes(width, height).unwrap_or(0) as u32;
    h[20..24].copy_from_slice(&pitch.to_le_bytes());
    h[28..32].copy_from_slice(&mip_count.max(1).to_le_bytes());
    h[76..80].copy_from_slice(&32u32.to_le_bytes());
    h[80..84].copy_from_slice(&0x4u32.to_le_bytes());
    h[84..88].copy_from_slice(FOURCC_DX10);
    let mut caps: u32 = 0x1000;
    if mip_count > 1 {
        caps |= 0x8 | 0x400000;
    }
    h[108..112].copy_from_slice(&caps.to_le_bytes());
    let dxgi = if srgb { DXGI_FORMAT_BC7_UNORM_SRGB } else { DXGI_FORMAT_BC7_UNORM };
    h[128..132].copy_from_slice(&dxgi.to_le_bytes());
    h[132..136].copy_from_slice(&3u32.to_le_bytes());
    h[140..144].copy_from_slice(&1u32.to_le_bytes());
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bc7_block_size_math() {
        assert_eq!(bc7_level_bytes(0, 4), None);
        assert_eq!(bc7_level_bytes(1, 1), Some(16));
        assert_eq!(bc7_level_bytes(4, 4), Some(16));
        assert_eq!(bc7_level_bytes(5, 4), Some(32));
        assert_eq!(bc7_level_bytes(2560, 1920), Some(640 * 480 * 16));
        assert_eq!(bc7_level_bytes(1988, 528), Some(497 * 132 * 16));
    }

    #[test]
    fn decode_valid_bc7_single_and_mipped() {
        let mut buf = encode_header_dx10(8, 8, 2, false).to_vec();
        buf.extend_from_slice(&vec![0xAA; 4 * 16]);
        buf.extend_from_slice(&vec![0xBB; 16]);
        let img = decode_bc7(&buf).expect("valid BC7 DDS");
        assert_eq!(img.width, 8);
        assert_eq!(img.height, 8);
        assert_eq!(img.gl_internal_format, GL_COMPRESSED_RGBA_BPTC_UNORM);
        assert_eq!(img.mips.len(), 2);
        assert_eq!((img.mips[0].width, img.mips[0].height, img.mips[0].data.len()), (8, 8, 64));
        assert_eq!((img.mips[1].width, img.mips[1].height, img.mips[1].data.len()), (4, 4, 16));
    }

    #[test]
    fn decode_rejects_bad_magic_format_and_truncation() {
        let mut bad_magic = encode_header_dx10(4, 4, 1, false).to_vec();
        bad_magic[0] = b'X';
        bad_magic.extend_from_slice(&[0u8; 16]);
        assert!(decode_bc7(&bad_magic).is_err());

        let mut bad_fmt = encode_header_dx10(4, 4, 1, false).to_vec();
        bad_fmt[128..132].copy_from_slice(&71u32.to_le_bytes());
        bad_fmt.extend_from_slice(&[0u8; 16]);
        assert!(decode_bc7(&bad_fmt).is_err());

        let trunc = encode_header_dx10(8, 8, 1, true).to_vec();
        assert!(decode_bc7(&trunc).is_err());
    }
}
