// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
//! GrimE MAT (8-bit indexed material, "MAT 2") and CMP (256-colour palette) readers.
//! Layout checked on all 1046 original .mat files:
//! u32 count at 0x0C; per-image 24-byte records start at 0x4C + 40*count:
//! width, height, transparent flag, 12 unknown bytes; then width*height palette indices.
//! Some files carry trailing bytes (embedded palette or mip levels): reported, not used.
use crate::le32;

pub struct MatImage {
    pub width: u32,
    pub height: u32,
    pub transparent: bool,
    pub indices: Vec<u8>,
}

pub struct Mat {
    pub images: Vec<MatImage>,
    pub trailing_bytes: usize,
}

pub fn parse_mat(d: &[u8]) -> Result<Mat, String> {
    if d.len() < 0x4c || &d[..4] != b"MAT " {
        return Err("not a MAT file".into());
    }
    let n = le32(d, 12)? as usize;
    if n == 0 || n > 4096 {
        return Err(format!("bad image count {n}"));
    }
    let mut p = 0x4c + 40 * n;
    let mut images = Vec::with_capacity(n);
    for i in 0..n {
        let w = le32(d, p)?;
        let h = le32(d, p + 4)?;
        let t = le32(d, p + 8)?;
        let len = w as usize * h as usize;
        if w == 0 || h == 0 || w > 4096 || h > 4096 {
            return Err(format!("image {i}: bad size {w}x{h}"));
        }
        p += 24;
        let px = d.get(p..p + len).ok_or_else(|| format!("image {i}: {w}x{h} past end"))?;
        images.push(MatImage { width: w, height: h, transparent: t != 0, indices: px.to_vec() });
        p += len;
    }
    Ok(Mat { images, trailing_bytes: d.len() - p })
}

/// CMP: "CMP " magic, palette of 256 RGB triplets at offset 64.
pub fn parse_cmp(d: &[u8]) -> Result<Vec<[u8; 3]>, String> {
    if d.len() < 64 + 768 || &d[..4] != b"CMP " {
        return Err("not a CMP file".into());
    }
    Ok((0..256).map(|i| [d[64 + i * 3], d[65 + i * 3], d[66 + i * 3]]).collect())
}

/// RGBA pixels; index 0 is transparent when the image flag says so.
pub fn to_rgba(img: &MatImage, pal: &[[u8; 3]]) -> Vec<u8> {
    let mut o = Vec::with_capacity(img.indices.len() * 4);
    for &i in &img.indices {
        let c = pal[i as usize];
        o.extend_from_slice(&[c[0], c[1], c[2], if img.transparent && i == 0 { 0 } else { 255 }]);
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn synthetic_mat_and_cmp() {
        let mut d = vec![0u8; 0x4c + 40];
        d[..4].copy_from_slice(b"MAT ");
        d[12] = 1;
        for v in [2u32, 1, 1, 0, 0, 0] {
            d.extend_from_slice(&v.to_le_bytes());
        }
        d.extend_from_slice(&[0, 1]);
        let m = parse_mat(&d).unwrap();
        assert_eq!((m.images[0].width, m.images[0].height, m.trailing_bytes), (2, 1, 0));
        let mut c = vec![0u8; 832];
        c[..4].copy_from_slice(b"CMP ");
        c[67..70].copy_from_slice(&[10, 20, 30]);
        let pal = parse_cmp(&c).unwrap();
        assert_eq!(to_rgba(&m.images[0], &pal), vec![0, 0, 0, 0, 10, 20, 30, 255]);
    }
}
