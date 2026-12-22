// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
//! `.bm` / `.zbm` bitmaps ("BM  F\0\0\0" header, 0x80 bytes; images follow).
//! Header fields used: 0x08 codec, 0x10 image count, 0x20 format (1 = RGB565, 5 = depth), 0x24 bpp.
//! Each image: u32 width, u32 height, then raw (codec 0) or u32 length + LZ stream (codec 3).
use crate::le32;

#[derive(Debug)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u16>,
}

#[derive(Debug)]
pub struct Bitmap {
    pub codec: u32,
    pub format: u32,
    pub bpp: u32,
    pub images: Vec<Image>,
    pub trailing_bytes: usize,
}

pub fn parse(d: &[u8]) -> Result<Bitmap, String> {
    if d.len() < 0x80 || &d[0..8] != b"BM  F\0\0\0" {
        return Err("not a GrimE BM (magic)".into());
    }
    let codec = le32(d, 0x08)?;
    let count = le32(d, 0x10)?;
    let format = le32(d, 0x20)?;
    let bpp = le32(d, 0x24)?;
    if bpp != 16 {
        return Err(format!("unsupported bpp {bpp}"));
    }
    if count == 0 || count > 4096 {
        return Err(format!("implausible image count {count}"));
    }
    let mut pos = 0x80usize;
    let mut images = Vec::new();
    for i in 0..count {
        let width = le32(d, pos)?;
        let height = le32(d, pos + 4)?;
        pos += 8;
        if width == 0 || height == 0 || width > 4096 || height > 4096 {
            return Err(format!("image {i}: implausible size {width}x{height}"));
        }
        let need = (width * height * 2) as usize;
        let raw = match codec {
            0 => {
                let s = d.get(pos..pos + need).ok_or("raw image past end")?.to_vec();
                pos += need;
                s
            }
            3 => {
                let len = le32(d, pos)? as usize;
                let s = d.get(pos + 4..pos + 4 + len).ok_or("codec3 stream past end")?;
                pos += 4 + len;
                let out = codec3(s, need)?;
                if out.len() != need {
                    return Err(format!("image {i}: codec3 produced {} bytes, expected {need}", out.len()));
                }
                out
            }
            c => return Err(format!("unsupported codec {c}")),
        };
        let pixels = raw.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        images.push(Image { width, height, pixels });
    }
    Ok(Bitmap { codec, format, bpp, images, trailing_bytes: d.len().saturating_sub(pos) })
}

struct BitReader<'a> {
    src: &'a [u8],
    pos: usize,
    bits: u16,
    left: u32,
}

impl<'a> BitReader<'a> {
    fn u16_at(&self, p: usize) -> u16 {
        match self.src.get(p..p + 2) {
            Some(s) => u16::from_le_bytes([s[0], s[1]]),
            None => 0, // refill past the end only happens after the end marker
        }
    }
    fn new(src: &'a [u8]) -> Self {
        let mut r = BitReader { src, pos: 0, bits: 0, left: 16 };
        r.bits = r.u16_at(0);
        r.pos = 2;
        r
    }
    fn bit(&mut self) -> u32 {
        let b = (self.bits & 1) as u32;
        self.bits >>= 1;
        self.left -= 1;
        if self.left == 0 {
            self.bits = self.u16_at(self.pos);
            self.pos += 2;
            self.left = 16;
        }
        b
    }
    fn byte(&mut self) -> Result<u8, String> {
        let b = *self.src.get(self.pos).ok_or("codec3: literal past end")?;
        self.pos += 1;
        Ok(b)
    }
}

/// LZ77-style stream used by codec 3: flag bits from a 16-bit LE reservoir interleaved with data
/// bytes. 1 = literal byte; 01 = long match (12-bit back offset, 4-bit length, extended length,
/// extended 0 = end); 00xy = short match (8-bit back offset, length 2x+y+3).
pub fn codec3(src: &[u8], expected: usize) -> Result<Vec<u8>, String> {
    let mut r = BitReader::new(src);
    let mut out: Vec<u8> = Vec::with_capacity(expected);
    loop {
        if out.len() > expected + 0x10000 {
            return Err("codec3: output runs past expected size".into());
        }
        if r.bit() == 1 {
            out.push(r.byte()?);
            continue;
        }
        let (len, back) = if r.bit() == 0 {
            let hi = r.bit();
            let lo = r.bit();
            let len = (2 * hi + lo + 3) as usize;
            let back = 0x100 - r.byte()? as usize;
            (len, back)
        } else {
            let b0 = r.byte()? as usize;
            let b1 = r.byte()? as usize;
            let back = 0x1000 - (b0 | ((b1 & 0xf0) << 4));
            let mut len = (b1 & 0x0f) + 3;
            if len == 3 {
                len = r.byte()? as usize + 1;
                if len == 1 {
                    return Ok(out);
                }
            }
            (len, back)
        };
        if back == 0 || back > out.len() {
            return Err(format!("codec3: back reference {back} at output {}", out.len()));
        }
        let start = out.len() - back;
        for k in 0..len {
            let v = out[start + k];
            out.push(v);
        }
    }
}

pub fn rgb565_to_rgb(px: &[u16]) -> Vec<u8> {
    let mut o = Vec::with_capacity(px.len() * 3);
    for &v in px {
        let r = ((v >> 11) & 31) as u8;
        let g = ((v >> 5) & 63) as u8;
        let b = (v & 31) as u8;
        o.push((r << 3) | (r >> 2));
        o.push((g << 2) | (g >> 4));
        o.push((b << 3) | (b >> 2));
    }
    o
}

/// Depth to 8-bit gray, near = bright. Values >= 0xfffe (no geometry) map to black.
/// Returns (gray, min, max) of the used range.
/// Nearest-neighbour integer upscale of 16-bit pixels: every source pixel becomes an f x f block.
pub fn scale_nearest_u16(px: &[u16], w: usize, h: usize, f: usize) -> Vec<u16> {
    let (nw, nh) = (w * f, h * f);
    let mut o = vec![0u16; nw * nh];
    for y in 0..nh {
        for x in 0..nw {
            o[y * nw + x] = px[(y / f) * w + x / f];
        }
    }
    o
}

pub fn depth_to_gray(px: &[u16]) -> (Vec<u8>, u16, u16) {
    let valid = px.iter().copied().filter(|&v| v < 0xfffe);
    let (mut lo, mut hi) = (u16::MAX, 0u16);
    for v in valid {
        lo = lo.min(v);
        hi = hi.max(v);
    }
    let span = (hi.saturating_sub(lo)).max(1) as f32;
    let g = px
        .iter()
        .map(|&v| if v >= 0xfffe { 0 } else { (255.0 - (v - lo) as f32 / span * 235.0) as u8 })
        .collect();
    (g, lo, hi)
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Hand-made stream: literals 'a','b', short match (back 2, len 3), end marker.
    #[test]
    fn codec3_synthetic() {
        // bits (LSB first): 1,1 literal x2 ; 0,0,0,0 short len 3 ; 0,1 long -> end marker
        // = 0b10_0000_11 -> value 0x0083 with bit7=1 ... build explicitly:
        let bits: [u32; 8] = [1, 1, 0, 0, 0, 0, 0, 1];
        let mut v: u16 = 0;
        for (i, b) in bits.iter().enumerate() {
            v |= (*b as u16) << i;
        }
        let mut s = v.to_le_bytes().to_vec();
        s.extend_from_slice(b"ab");
        s.push(0xfe); // back = 0x100-0xfe = 2
        s.extend_from_slice(&[0x00, 0x00, 0x00]); // long: len nibble 0 -> ext byte 0 -> end
        let out = codec3(&s, 5).unwrap();
        assert_eq!(out, b"ababa");
    }
    #[test]
    fn rgb565() {
        assert_eq!(rgb565_to_rgb(&[0xffff, 0xf800]), vec![255, 255, 255, 255, 0, 0]);
    }
}

#[cfg(test)]
mod scale_tests {
    use super::*;
    #[test]
    fn nearest_blocks() {
        let o = scale_nearest_u16(&[1, 2, 3, 4], 2, 2, 2);
        assert_eq!(o, vec![1, 1, 2, 2, 1, 1, 2, 2, 3, 3, 4, 4, 3, 3, 4, 4]);
    }
}
