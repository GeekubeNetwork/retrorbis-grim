// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
//! Remastered material container (MCB) and DXT5/DXT1 decoder (our own code).
//! Layout checked on the 1185 MATERIALS*.lab entries: "MCBH" u32 size, u32 1, u32 1,
//! "MCIM" u32 2, u32 len, then a standard DDS ("DDS " + 124-byte header) at offset 28.
use crate::le32;

pub struct Dds {
    pub width: u32,
    pub height: u32,
    pub mips: u32,
    pub fourcc: String,
    pub data_offset: usize,
}

pub fn parse_mcb(d: &[u8]) -> Result<Dds, String> {
    if d.len() < 28 + 128 || &d[..4] != b"MCBH" || &d[16..20] != b"MCIM" {
        return Err("not an MCB file".into());
    }
    let o = 28;
    if &d[o..o + 4] != b"DDS " {
        return Err("no DDS at offset 28".into());
    }
    Ok(Dds {
        height: le32(d, o + 12)?,
        width: le32(d, o + 16)?,
        mips: le32(d, o + 28)?,
        fourcc: String::from_utf8_lossy(&d[o + 84..o + 88]).to_string(),
        data_offset: o + 128,
    })
}

fn c565(c: u16) -> [u32; 3] {
    let r = (c >> 11) as u32 & 31;
    let g = (c >> 5) as u32 & 63;
    let b = c as u32 & 31;
    [(r << 3) | (r >> 2), (g << 2) | (g >> 4), (b << 3) | (b >> 2)]
}

fn color_block(b: &[u8], dxt1: bool, out: &mut [[u8; 4]; 16]) {
    let c0 = u16::from_le_bytes([b[0], b[1]]);
    let c1 = u16::from_le_bytes([b[2], b[3]]);
    let (a, z) = (c565(c0), c565(c1));
    let mut pal = [[0u8; 4]; 4];
    for k in 0..3 {
        pal[0][k] = a[k] as u8;
        pal[1][k] = z[k] as u8;
        if c0 > c1 || !dxt1 {
            pal[2][k] = ((2 * a[k] + z[k]) / 3) as u8;
            pal[3][k] = ((a[k] + 2 * z[k]) / 3) as u8;
        } else {
            pal[2][k] = ((a[k] + z[k]) / 2) as u8;
            pal[3][k] = 0;
        }
    }
    for p in pal.iter_mut() {
        p[3] = 255;
    }
    if dxt1 && c0 <= c1 {
        pal[3][3] = 0;
    }
    let bits = u32::from_le_bytes([b[4], b[5], b[6], b[7]]);
    for (i, o) in out.iter_mut().enumerate() {
        let a0 = o[3];
        *o = pal[((bits >> (2 * i)) & 3) as usize];
        if !dxt1 {
            o[3] = a0;
        }
    }
}

/// Decodes mip level 0 to RGBA8.
pub fn decode(d: &[u8], h: &Dds) -> Result<Vec<u8>, String> {
    let dxt1 = match h.fourcc.as_str() {
        "DXT5" => false,
        "DXT1" => true,
        f => return Err(format!("unsupported fourcc {f:?}")),
    };
    let (w, hh) = (h.width as usize, h.height as usize);
    let (bw, bh) = (w.div_ceil(4), hh.div_ceil(4));
    let bs = if dxt1 { 8 } else { 16 };
    let need = bw * bh * bs;
    let src = d.get(h.data_offset..h.data_offset + need).ok_or("DXT data past end")?;
    let mut out = vec![0u8; w * hh * 4];
    for by in 0..bh {
        for bx in 0..bw {
            let b = &src[(by * bw + bx) * bs..][..bs];
            let mut px = [[0u8, 0, 0, 255]; 16];
            if !dxt1 {
                let (a0, a1) = (b[0] as u32, b[1] as u32);
                let mut al = [a0, a1, 0, 0, 0, 0, 0, 0];
                for i in 2..8u32 {
                    al[i as usize] = if a0 > a1 {
                        ((8 - i) * a0 + (i - 1) * a1) / 7
                    } else if i < 6 {
                        ((6 - i) * a0 + (i - 1) * a1) / 5
                    } else if i == 6 {
                        0
                    } else {
                        255
                    };
                }
                let mut bits = 0u64;
                for k in 0..6 {
                    bits |= (b[2 + k] as u64) << (8 * k);
                }
                for (i, p) in px.iter_mut().enumerate() {
                    p[3] = al[((bits >> (3 * i)) & 7) as usize] as u8;
                }
                color_block(&b[8..16], false, &mut px);
            } else {
                color_block(b, true, &mut px);
            }
            for (i, p) in px.iter().enumerate() {
                let (x, y) = (bx * 4 + i % 4, by * 4 + i / 4);
                if x < w && y < hh {
                    out[(y * w + x) * 4..][..4].copy_from_slice(p);
                }
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dxt5_solid_block() {
        // one 4x4 block: alpha 0x80 everywhere, colour pure red (0xF800) everywhere
        let mut d = vec![0u8; 28 + 128];
        d[..4].copy_from_slice(b"MCBH");
        d[16..20].copy_from_slice(b"MCIM");
        d[28..32].copy_from_slice(b"DDS ");
        d[40] = 4;
        d[44] = 4;
        d[112..116].copy_from_slice(b"DXT5");
        d.extend_from_slice(&[0x80, 0x80, 0, 0, 0, 0, 0, 0, 0x00, 0xF8, 0x00, 0xF8, 0, 0, 0, 0]);
        let h = parse_mcb(&d).unwrap();
        assert_eq!((h.width, h.height, h.fourcc.as_str()), (4, 4, "DXT5"));
        let px = decode(&d, &h).unwrap();
        assert_eq!(&px[..4], &[255, 0, 0, 0x80]);
        assert_eq!(&px[60..64], &[255, 0, 0, 0x80]);
    }
}
