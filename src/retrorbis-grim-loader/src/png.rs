// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
//! Non-interlaced PNG decoder (-> RGBA8) and minimal RGB/grayscale encoder with in-tree inflate/deflate.

pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Image {
    /// Separable Lanczos3 resize (8-bit RGBA, f32 internally).
    pub fn resized_lanczos(&self, nw: u32, nh: u32) -> Image {
        fn kernel(x: f32) -> f32 {
            let x = x.abs();
            if x < 1e-6 {
                1.0
            } else if x >= 3.0 {
                0.0
            } else {
                let px = std::f32::consts::PI * x;
                3.0 * px.sin() * (px / 3.0).sin() / (px * px)
            }
        }
        // Per-axis tap weights: for each output pixel, (first source index, weights).
        fn weights(src: usize, dst: usize) -> Vec<(usize, Vec<f32>)> {
            let scale = src as f32 / dst as f32;
            let fs = scale.max(1.0);
            (0..dst)
                .map(|o| {
                    let c = (o as f32 + 0.5) * scale - 0.5;
                    let lo = ((c - 3.0 * fs).ceil() as i64).max(0) as usize;
                    let hi = ((c + 3.0 * fs).floor() as i64).min(src as i64 - 1).max(lo as i64) as usize;
                    let mut w: Vec<f32> = (lo..=hi).map(|i| kernel((i as f32 - c) / fs)).collect();
                    let sum: f32 = w.iter().sum();
                    if sum.abs() > 1e-9 {
                        for v in &mut w {
                            *v /= sum;
                        }
                    }
                    (lo, w)
                })
                .collect()
        }
        let (sw, sh, nw, nh) = (self.width as usize, self.height as usize, nw as usize, nh as usize);
        let wx = weights(sw, nw);
        let wy = weights(sh, nh);
        // Horizontal pass: sh rows x nw columns.
        let mut tmp = vec![0f32; sh * nw * 4];
        for y in 0..sh {
            let row = &self.rgba[y * sw * 4..(y + 1) * sw * 4];
            for (x, (lo, w)) in wx.iter().enumerate() {
                let mut acc = [0f32; 4];
                for (k, wk) in w.iter().enumerate() {
                    let p = (lo + k) * 4;
                    for c in 0..4 {
                        acc[c] += row[p + c] as f32 * wk;
                    }
                }
                let o = (y * nw + x) * 4;
                tmp[o..o + 4].copy_from_slice(&acc);
            }
        }
        let mut out = vec![0u8; nw * nh * 4];
        for (y, (lo, w)) in wy.iter().enumerate() {
            for x in 0..nw {
                let mut acc = [0f32; 4];
                for (k, wk) in w.iter().enumerate() {
                    let p = ((lo + k) * nw + x) * 4;
                    for c in 0..4 {
                        acc[c] += tmp[p + c] * wk;
                    }
                }
                let o = (y * nw + x) * 4;
                for c in 0..4 {
                    out[o + c] = acc[c].round().clamp(0.0, 255.0) as u8;
                }
            }
        }
        Image { width: nw as u32, height: nh as u32, rgba: out }
    }

    /// Returns a vertically flipped copy of the image.
    pub fn flipped(&self) -> Image {
        let row = self.width as usize * 4;
        let mut out = Vec::with_capacity(self.rgba.len());
        for y in (0..self.height as usize).rev() {
            out.extend_from_slice(&self.rgba[y * row..(y + 1) * row]);
        }
        Image { width: self.width, height: self.height, rgba: out }
    }
}

// ---------- inflate (RFC 1951) ----------
struct Bits<'a> {
    d: &'a [u8],
    pos: usize,
    bitbuf: u32,
    bitcnt: u32,
}
impl<'a> Bits<'a> {
    fn need(&mut self, n: u32) -> Result<(), String> {
        while self.bitcnt < n {
            let b = *self.d.get(self.pos).ok_or("zlib stream truncated")?;
            self.pos += 1;
            self.bitbuf |= (b as u32) << self.bitcnt;
            self.bitcnt += 8;
        }
        Ok(())
    }
    fn bits(&mut self, n: u32) -> Result<u32, String> {
        if n == 0 {
            return Ok(0);
        }
        self.need(n)?;
        let v = self.bitbuf & ((1u32 << n) - 1);
        self.bitbuf >>= n;
        self.bitcnt -= n;
        Ok(v)
    }
}

struct Huff {
    count: [u16; 16],
    symbol: Vec<u16>,
}
impl Huff {
    fn new(lengths: &[u8]) -> Huff {
        let mut count = [0u16; 16];
        for &l in lengths {
            count[l as usize] += 1;
        }
        let mut offs = [0u16; 16];
        for i in 1..15 {
            offs[i + 1] = offs[i] + count[i];
        }
        let mut symbol = vec![0u16; lengths.len()];
        for (s, &l) in lengths.iter().enumerate() {
            if l != 0 {
                symbol[offs[l as usize] as usize] = s as u16;
                offs[l as usize] += 1;
            }
        }
        Huff { count, symbol }
    }
    fn decode(&self, br: &mut Bits) -> Result<u16, String> {
        let mut code: i32 = 0;
        let mut first: i32 = 0;
        let mut index: i32 = 0;
        for len in 1..16 {
            code |= br.bits(1)? as i32;
            let count = self.count[len] as i32;
            if code - count < first {
                return Ok(self.symbol[(index + (code - first)) as usize]);
            }
            index += count;
            first += count;
            first <<= 1;
            code <<= 1;
        }
        Err("invalid Huffman code".into())
    }
}

const LBASE: [u16; 29] = [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];
const LEXT: [u8; 29] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
const DBASE: [u16; 30] = [1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577];
const DEXT: [u8; 30] = [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13];

fn inflate_block(br: &mut Bits, out: &mut Vec<u8>, lit: &Huff, dist: &Huff) -> Result<(), String> {
    loop {
        let sym = lit.decode(br)?;
        if sym < 256 {
            out.push(sym as u8);
        } else if sym == 256 {
            return Ok(());
        } else {
            let s = (sym - 257) as usize;
            if s >= 29 {
                return Err("invalid length symbol".into());
            }
            let len = LBASE[s] as usize + br.bits(LEXT[s] as u32)? as usize;
            let ds = dist.decode(br)? as usize;
            if ds >= 30 {
                return Err("invalid distance symbol".into());
            }
            let d = DBASE[ds] as usize + br.bits(DEXT[ds] as u32)? as usize;
            if d > out.len() {
                return Err("distance beyond the start".into());
            }
            let start = out.len() - d;
            for i in 0..len {
                let b = out[start + i];
                out.push(b);
            }
        }
    }
}

pub fn inflate(d: &[u8], size_hint: usize) -> Result<Vec<u8>, String> {
    let mut br = Bits { d, pos: 0, bitbuf: 0, bitcnt: 0 };
    let mut out = Vec::with_capacity(size_hint);
    loop {
        let last = br.bits(1)?;
        let ty = br.bits(2)?;
        match ty {
            0 => {
                br.bitbuf = 0;
                br.bitcnt = 0;
                let p = br.pos;
                let h = d.get(p..p + 4).ok_or("stored block truncated")?;
                let len = u16::from_le_bytes([h[0], h[1]]) as usize;
                let nlen = u16::from_le_bytes([h[2], h[3]]) as usize;
                if len != (!nlen & 0xffff) {
                    return Err("stored: len/nlen mismatch".into());
                }
                let body = d.get(p + 4..p + 4 + len).ok_or("stored truncated")?;
                out.extend_from_slice(body);
                br.pos = p + 4 + len;
            }
            1 => {
                let mut l = [0u8; 288];
                for (i, v) in l.iter_mut().enumerate() {
                    *v = if i < 144 { 8 } else if i < 256 { 9 } else if i < 280 { 7 } else { 8 };
                }
                let lit = Huff::new(&l);
                let dist = Huff::new(&[5u8; 30]);
                inflate_block(&mut br, &mut out, &lit, &dist)?;
            }
            2 => {
                let nlen = br.bits(5)? as usize + 257;
                let ndist = br.bits(5)? as usize + 1;
                let ncode = br.bits(4)? as usize + 4;
                const ORDER: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];
                let mut cl = [0u8; 19];
                for &o in ORDER.iter().take(ncode) {
                    cl[o] = br.bits(3)? as u8;
                }
                let clh = Huff::new(&cl);
                let mut lengths = vec![0u8; nlen + ndist];
                let mut i = 0;
                while i < nlen + ndist {
                    let sym = clh.decode(&mut br)?;
                    if sym < 16 {
                        lengths[i] = sym as u8;
                        i += 1;
                    } else {
                        let (prev, rep) = match sym {
                            16 => {
                                if i == 0 {
                                    return Err("repeat without a previous value".into());
                                }
                                (lengths[i - 1], 3 + br.bits(2)? as usize)
                            }
                            17 => (0, 3 + br.bits(3)? as usize),
                            _ => (0, 11 + br.bits(7)? as usize),
                        };
                        if i + rep > nlen + ndist {
                            return Err("troppe lunghezze".into());
                        }
                        for _ in 0..rep {
                            lengths[i] = prev;
                            i += 1;
                        }
                    }
                }
                let lit = Huff::new(&lengths[..nlen]);
                let dist = Huff::new(&lengths[nlen..]);
                inflate_block(&mut br, &mut out, &lit, &dist)?;
            }
            _ => return Err("invalid block type".into()),
        }
        if last == 1 {
            break;
        }
    }
    Ok(out)
}

// ---------- PNG ----------
fn be32(b: &[u8]) -> u32 {
    u32::from_be_bytes([b[0], b[1], b[2], b[3]])
}

pub fn decode(data: &[u8]) -> Result<Image, String> {
    if data.get(0..8) != Some(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a][..]) {
        return Err("PNG signature missing".into());
    }
    let mut p = 8;
    let (mut w, mut h, mut depth, mut ctype, mut interlace) = (0u32, 0u32, 0u8, 0u8, 0u8);
    let mut plte: Vec<u8> = Vec::new();
    let mut trns: Vec<u8> = Vec::new();
    let mut idat: Vec<u8> = Vec::new();
    let mut got_ihdr = false;
    while p + 8 <= data.len() {
        let len = be32(&data[p..]) as usize;
        let ty = &data[p + 4..p + 8];
        let body = data.get(p + 8..p + 8 + len).ok_or("chunk truncated")?;
        match ty {
            b"IHDR" => {
                if len < 13 {
                    return Err("IHDR corto".into());
                }
                w = be32(body);
                h = be32(&body[4..]);
                depth = body[8];
                ctype = body[9];
                interlace = body[12];
                got_ihdr = true;
            }
            b"PLTE" => plte = body.to_vec(),
            b"tRNS" => trns = body.to_vec(),
            b"IDAT" => idat.extend_from_slice(body),
            b"IEND" => break,
            _ => {}
        }
        p += 12 + len;
    }
    if !got_ihdr || w == 0 || h == 0 {
        return Err("IHDR missing".into());
    }
    if interlace != 0 {
        return Err("interlaced PNG not supported".into());
    }
    if (w as u64) * (h as u64) > 100_000_000 {
        return Err("image too large".into());
    }
    let channels = match ctype {
        0 => 1,
        2 => 3,
        3 => 1,
        4 => 2,
        6 => 4,
        _ => return Err("invalid colour type".into()),
    };
    if !matches!(depth, 1 | 2 | 4 | 8 | 16) || (depth < 8 && ctype != 0 && ctype != 3) || (depth == 16 && ctype == 3) {
        return Err("unsupported bit depth".into());
    }
    let bits_pp = channels * depth as usize;
    let bpp = bits_pp.div_ceil(8);
    let stride = (w as usize * bits_pp).div_ceil(8);
    if idat.len() < 2 {
        return Err("IDAT missing".into());
    }
    let mut raw = inflate(&idat[2..], (stride + 1) * h as usize)?;
    // Compressed bytes are no longer needed and unfiltering runs in place (no second 20 MB buffer).
    drop(idat);
    if raw.len() < (stride + 1) * h as usize {
        return Err("not enough image data".into());
    }
    raw.truncate((stride + 1) * h as usize);
    let rs = stride + 1;
    for y in 0..h as usize {
        let (before, cur_and_after) = raw.split_at_mut(y * rs);
        let ft = cur_and_after[0];
        let cur = &mut cur_and_after[1..rs];
        let prev: &[u8] = if y == 0 { &[] } else { &before[(y - 1) * rs + 1..y * rs] };
        for i in 0..stride {
            let a = if i >= bpp { cur[i - bpp] as i32 } else { 0 };
            let b = if y > 0 { prev[i] as i32 } else { 0 };
            let c = if y > 0 && i >= bpp { prev[i - bpp] as i32 } else { 0 };
            let x = cur[i] as i32;
            let v = match ft {
                0 => x,
                1 => x + a,
                2 => x + b,
                3 => x + ((a + b) >> 1),
                4 => {
                    let pa = (b - c).abs();
                    let pb = (a - c).abs();
                    let pc = (a + b - 2 * c).abs();
                    let pr = if pa <= pb && pa <= pc { a } else if pb <= pc { b } else { c };
                    x + pr
                }
                _ => return Err("invalid filter".into()),
            };
            cur[i] = (v & 0xff) as u8;
        }
    }
    // -> RGBA8
    let mut rgba = vec![255u8; w as usize * h as usize * 4];
    let sample = |row: &[u8], x: usize, ch: usize| -> u8 {
        match depth {
            8 => row[x * channels + ch],
            16 => row[(x * channels + ch) * 2],
            d => {
                let idx = x * channels + ch;
                let bit = idx * d as usize;
                let byte = row[bit / 8];
                let shift = 8 - d as usize - (bit % 8);
                (byte >> shift) & ((1u8 << d) - 1)
            }
        }
    };
    for y in 0..h as usize {
        let row = &raw[y * rs + 1..y * rs + 1 + stride];
        for x in 0..w as usize {
            let o = (y * w as usize + x) * 4;
            match ctype {
                0 => {
                    let mut g = sample(row, x, 0);
                    if depth < 8 {
                        g = (g as u32 * 255 / ((1u32 << depth) - 1)) as u8;
                    }
                    rgba[o..o + 3].copy_from_slice(&[g, g, g]);
                }
                2 => {
                    rgba[o] = sample(row, x, 0);
                    rgba[o + 1] = sample(row, x, 1);
                    rgba[o + 2] = sample(row, x, 2);
                }
                3 => {
                    let i = sample(row, x, 0) as usize;
                    let pe = plte.get(i * 3..i * 3 + 3).ok_or("palette index out of range")?;
                    rgba[o..o + 3].copy_from_slice(pe);
                    if let Some(&a) = trns.get(i) {
                        rgba[o + 3] = a;
                    }
                }
                4 => {
                    let g = sample(row, x, 0);
                    rgba[o..o + 3].copy_from_slice(&[g, g, g]);
                    rgba[o + 3] = sample(row, x, 1);
                }
                _ => {
                    for c in 0..4 {
                        rgba[o + c] = sample(row, x, c);
                    }
                }
            }
        }
    }
    Ok(Image { width: w, height: h, rgba })
}

// ---------------------------------------------------------------- In-tree PNG encoder (F8 screenshots)
// 8-bit RGB, per-row filter chosen among None/Sub/Up/Paeth (min absolute sum), LZ77 deflate (3-byte hash)
// with fixed Huffman codes. Zero external crates; round-trip verified via `decode` in unit tests.

fn crc32(chunks: &[&[u8]]) -> u32 {
    let mut table = [0u32; 256];
    for (i, t) in table.iter_mut().enumerate() {
        let mut c = i as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
        *t = c;
    }
    let mut c = 0xFFFF_FFFFu32;
    for d in chunks {
        for &b in d.iter() {
            c = table[((c ^ b as u32) & 0xFF) as usize] ^ (c >> 8);
        }
    }
    c ^ 0xFFFF_FFFF
}

fn adler32(d: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for ch in d.chunks(5552) {
        for &x in ch {
            a += x as u32;
            b += a;
        }
        a %= 65521;
        b %= 65521;
    }
    (b << 16) | a
}

struct BitW {
    out: Vec<u8>,
    acc: u64,
    n: u32,
}

impl BitW {
    fn put(&mut self, v: u32, bits: u32) {
        self.acc |= (v as u64) << self.n;
        self.n += bits;
        while self.n >= 8 {
            self.out.push(self.acc as u8);
            self.acc >>= 8;
            self.n -= 8;
        }
    }
    /// Writes a fixed Huffman code MSB-first.
    fn code(&mut self, c: u32, len: u32) {
        let mut r = 0u32;
        for i in 0..len {
            r |= ((c >> i) & 1) << (len - 1 - i);
        }
        self.put(r, len);
    }
    fn lit(&mut self, v: u32) {
        match v {
            0..=143 => self.code(0x30 + v, 8),
            144..=255 => self.code(0x190 + v - 144, 9),
            256..=279 => self.code(v - 256, 7),
            _ => self.code(0xC0 + v - 280, 8),
        }
    }
}

// LBASE/LEXT/DBASE/DEXT tables matching the decoder above.

/// raw deflate (a single fixed-Huffman block)
pub fn deflate_fixed(d: &[u8]) -> Vec<u8> {
    let mut w = BitW { out: Vec::with_capacity(d.len() / 3 + 64), acc: 0, n: 0 };
    w.put(1, 1); // BFINAL
    w.put(1, 2); // BTYPE = 01 fixed
    const HB: usize = 15;
    let mut head = vec![u32::MAX; 1 << HB];
    let mut prev = vec![u32::MAX; 1 << 15];
    let hash = |i: usize| -> usize { (((d[i] as u32) << 10 ^ (d[i + 1] as u32) << 5 ^ d[i + 2] as u32).wrapping_mul(2654435761) >> (32 - HB)) as usize };
    let mut i = 0usize;
    while i < d.len() {
        let mut best_len = 0usize;
        let mut best_dist = 0usize;
        if i + 3 <= d.len() {
            let h = hash(i);
            let mut cand = head[h];
            let mut tries = 0;
            while cand != u32::MAX && tries < 24 {
                let c = cand as usize;
                let dist = i - c;
                if dist > 32768 {
                    break;
                }
                let max = (d.len() - i).min(258);
                let mut l = 0;
                while l < max && d[c + l] == d[i + l] {
                    l += 1;
                }
                if l > best_len {
                    best_len = l;
                    best_dist = dist;
                    if l == max {
                        break;
                    }
                }
                cand = prev[c & 0x7FFF];
                tries += 1;
            }
        }
        let step = if best_len >= 3 { best_len } else { 1 };
        if best_len >= 3 {
            let li = LBASE.iter().rposition(|&b| b as usize <= best_len).unwrap();
            w.lit(257 + li as u32);
            if LEXT[li] > 0 {
                w.put((best_len - LBASE[li] as usize) as u32, LEXT[li] as u32);
            }
            let di = DBASE.iter().rposition(|&b| b as usize <= best_dist).unwrap();
            w.code(di as u32, 5);
            if DEXT[di] > 0 {
                w.put((best_dist - DBASE[di] as usize) as u32, DEXT[di] as u32);
            }
        } else {
            w.lit(d[i] as u32);
        }
        for k in i..i + step {
            if k + 3 <= d.len() {
                let h = hash(k);
                prev[k & 0x7FFF] = head[h];
                head[h] = k as u32;
            }
        }
        i += step;
    }
    w.lit(256);
    if w.n > 0 {
        w.out.push(w.acc as u8);
    }
    w.out
}

fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let p = a as i16 + b as i16 - c as i16;
    let (pa, pb, pc) = ((p - a as i16).abs(), (p - b as i16).abs(), (p - c as i16).abs());
    if pa <= pb && pa <= pc { a } else if pb <= pc { b } else { c }
}

/// PNG RGB from pixel RGBA. `bottom_up` = lines from bottom (as glReadPixels). L'alfa is discarded.
pub fn encode_rgb(width: u32, height: u32, rgba: &[u8], bottom_up: bool) -> Result<Vec<u8>, String> {
    let (w, h) = (width as usize, height as usize);
    if w == 0 || h == 0 || rgba.len() < w * h * 4 {
        return Err(format!("invalid size {}x{} ({} bytes)", w, h, rgba.len()));
    }
    let stride = w * 3;
    let mut raw = Vec::with_capacity((stride + 1) * h);
    let mut prev_row = vec![0u8; stride];
    let mut row = vec![0u8; stride];
    let mut cand = [vec![0u8; stride], vec![0u8; stride], vec![0u8; stride], vec![0u8; stride]];
    for y in 0..h {
        let sy = if bottom_up { h - 1 - y } else { y };
        let src = &rgba[sy * w * 4..(sy + 1) * w * 4];
        for x in 0..w {
            row[x * 3..x * 3 + 3].copy_from_slice(&src[x * 4..x * 4 + 3]);
        }
        let mut best = (u64::MAX, 0usize);
        for (f, out) in cand.iter_mut().enumerate() {
            let mut sum = 0u64;
            for i in 0..stride {
                let a = if i >= 3 { row[i - 3] } else { 0 };
                let b = prev_row[i];
                let c = if i >= 3 { prev_row[i - 3] } else { 0 };
                let v = match f {
                    0 => row[i],
                    1 => row[i].wrapping_sub(a),
                    2 => row[i].wrapping_sub(b),
                    _ => row[i].wrapping_sub(paeth(a, b, c)),
                };
                out[i] = v;
                sum += (v as i8).unsigned_abs() as u64;
            }
            if sum < best.0 {
                best = (sum, f);
            }
        }
        let ftype = [0u8, 1, 2, 4][best.1];
        raw.push(ftype);
        raw.extend_from_slice(&cand[best.1]);
        std::mem::swap(&mut prev_row, &mut row);
    }
    let mut z = vec![0x78u8, 0x01];
    z.extend_from_slice(&deflate_fixed(&raw));
    z.extend_from_slice(&adler32(&raw).to_be_bytes());
    let mut png = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let chunk = |png: &mut Vec<u8>, ty: &[u8; 4], data: &[u8]| {
        png.extend_from_slice(&(data.len() as u32).to_be_bytes());
        png.extend_from_slice(ty);
        png.extend_from_slice(data);
        png.extend_from_slice(&crc32(&[ty, data]).to_be_bytes());
    };
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    chunk(&mut png, b"IHDR", &ihdr);
    chunk(&mut png, b"IDAT", &z);
    chunk(&mut png, b"IEND", &[]);
    Ok(png)
}

/// Encodes an 8-bit or 16-bit grayscale PNG from top-down sample data.
/// `samples`: depth 8 = 1 byte/px, depth 16 = 2 bytes/px big-endian (PNG order). Uses same row filters as encode_rgb.
pub fn encode_gray(width: u32, height: u32, depth: u8, samples: &[u8]) -> Result<Vec<u8>, String> {
    let (w, h) = (width as usize, height as usize);
    let bpp = match depth {
        8 => 1usize,
        16 => 2,
        _ => return Err(format!("bit depth {} not supported", depth)),
    };
    if w == 0 || h == 0 || samples.len() < w * h * bpp {
        return Err(format!("invalid size {}x{} ({} bytes)", w, h, samples.len()));
    }
    let stride = w * bpp;
    let mut raw = Vec::with_capacity((stride + 1) * h);
    let mut prev_row = vec![0u8; stride];
    let mut cand = [vec![0u8; stride], vec![0u8; stride], vec![0u8; stride], vec![0u8; stride]];
    for y in 0..h {
        let row = &samples[y * stride..(y + 1) * stride];
        let mut best = (u64::MAX, 0usize);
        for (f, out) in cand.iter_mut().enumerate() {
            let mut sum = 0u64;
            for i in 0..stride {
                let a = if i >= bpp { row[i - bpp] } else { 0 };
                let b = prev_row[i];
                let c = if i >= bpp { prev_row[i - bpp] } else { 0 };
                let v = match f {
                    0 => row[i],
                    1 => row[i].wrapping_sub(a),
                    2 => row[i].wrapping_sub(b),
                    _ => row[i].wrapping_sub(paeth(a, b, c)),
                };
                out[i] = v;
                sum += (v as i8).unsigned_abs() as u64;
            }
            if sum < best.0 {
                best = (sum, f);
            }
        }
        raw.push([0u8, 1, 2, 4][best.1]);
        raw.extend_from_slice(&cand[best.1]);
        prev_row.copy_from_slice(row);
    }
    let mut z = vec![0x78u8, 0x01];
    z.extend_from_slice(&deflate_fixed(&raw));
    z.extend_from_slice(&adler32(&raw).to_be_bytes());
    let mut png = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let chunk = |png: &mut Vec<u8>, ty: &[u8; 4], data: &[u8]| {
        png.extend_from_slice(&(data.len() as u32).to_be_bytes());
        png.extend_from_slice(ty);
        png.extend_from_slice(data);
        png.extend_from_slice(&crc32(&[ty, data]).to_be_bytes());
    };
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[depth, 0, 0, 0, 0]);
    chunk(&mut png, b"IHDR", &ihdr);
    chunk(&mut png, b"IDAT", &z);
    chunk(&mut png, b"IEND", &[]);
    Ok(png)
}

/// Name of the screenshot: grim_YYYYMMDD_HHMMSS.png (the local time is passed by the caller), `_2`, `_3`... if it already exists.
pub fn screenshot_name(y: u16, mo: u16, d: u16, h: u16, mi: u16, s: u16, n: u32) -> String {
    if n <= 1 {
        format!("grim_{:04}{:02}{:02}_{:02}{:02}{:02}.png", y, mo, d, h, mi, s)
    } else {
        format!("grim_{:04}{:02}{:02}_{:02}{:02}{:02}_{}.png", y, mo, d, h, mi, s, n)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn lanczos_keeps_flat_colour_and_size() {
        let im = super::Image { width: 8, height: 6, rgba: [10u8, 20, 30, 255].repeat(48) };
        let r = im.resized_lanczos(4, 3);
        assert_eq!((r.width, r.height, r.rgba.len()), (4, 3, 48));
        assert!(r.rgba.chunks(4).all(|p| p == [10, 20, 30, 255]));
        let u = im.resized_lanczos(16, 12);
        assert!(u.rgba.chunks(4).all(|p| p == [10, 20, 30, 255]));
    }
    #[test]
    fn flipped_reverses_rows() {
        let im = super::Image { width: 1, height: 2, rgba: vec![1, 2, 3, 4, 5, 6, 7, 8] };
        assert_eq!(im.flipped().rgba, vec![5, 6, 7, 8, 1, 2, 3, 4]);
    }

    use super::*;

    #[test]
    fn stored_block_inflate() {
        // zlib "stored": 01 | len=3 nlen | 'a','b','c'
        let d = [0x01, 0x03, 0x00, 0xfc, 0xff, b'a', b'b', b'c'];
        assert_eq!(inflate(&d, 3).unwrap(), b"abc");
    }

    #[test]
    fn fixed_huffman_inflate() {
        // deflate raw of zlib.compress(b"hello hello hello", 9) without header and adler32
        let z: [u8; 10] = [203, 72, 205, 201, 201, 87, 200, 64, 144, 0];
        assert_eq!(inflate(&z, 0).unwrap(), b"hello hello hello");
    }

    #[test]
    fn rejects_bad_png() {
        assert!(decode(b"nope").is_err());
        assert!(decode(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]).is_err());
    }

    #[test]
    fn encode_roundtrip_bottom_up() {
        let (w, h) = (37u32, 23u32);
        let mut rgba = Vec::new();
        for y in 0..h {
            for x in 0..w {
                rgba.extend_from_slice(&[(x * 7) as u8, (y * 11) as u8, ((x ^ y) * 3) as u8, 0]);
            }
        }
        let png = super::encode_rgb(w, h, &rgba, true).unwrap();
        let img = super::decode(&png).unwrap();
        assert_eq!((img.width, img.height), (w, h));
        // first line of the PNG = last line of the buffer (from bottom)
        for x in 0..w as usize {
            let s = ((h as usize - 1) * w as usize + x) * 4;
            assert_eq!(&img.rgba[x * 4..x * 4 + 3], &rgba[s..s + 3]);
            assert_eq!(img.rgba[x * 4 + 3], 255);
        }
        // a large flat image compresses a lot (LZ77 active)
        let flat = vec![40u8; 1920 * 64 * 4];
        let p2 = super::encode_rgb(1920, 64, &flat, false).unwrap();
        assert!(p2.len() < 5000, "{}", p2.len());
        assert_eq!(super::decode(&p2).unwrap().rgba[..3], [40, 40, 40]);
        assert_eq!(super::screenshot_name(2026, 12, 6, 9, 5, 7, 1), "grim_20261206_090507.png");
        assert_eq!(super::screenshot_name(2026, 12, 6, 9, 5, 7, 3), "grim_20261206_090507_3.png");
    }

    #[test]
    fn gray_encoder_8_and_16_bit() {
        let (w, h) = (45u32, 31u32);
        let g8: Vec<u8> = (0..w * h).map(|i| ((i * 5) % 251) as u8).collect();
        let png = super::encode_gray(w, h, 8, &g8).unwrap();
        assert_eq!(&png[12..16], b"IHDR");
        assert_eq!(&png[24..29], &[8, 0, 0, 0, 0]);
        let img = super::decode(&png).unwrap();
        assert_eq!((img.width, img.height), (w, h));
        for i in 0..(w * h) as usize {
            assert_eq!(img.rgba[i * 4], g8[i], "px {}", i);
        }
        let mut g16 = Vec::new();
        for i in 0..w * h {
            g16.extend_from_slice(&((i * 97 % 65535) as u16).to_be_bytes());
        }
        let p16 = super::encode_gray(w, h, 16, &g16).unwrap();
        assert_eq!(&p16[24..29], &[16, 0, 0, 0, 0]);
        let im16 = super::decode(&p16).unwrap();
        for i in 0..(w * h) as usize {
            assert_eq!(im16.rgba[i * 4], g16[i * 2], "alto byte px {}", i);
        }
        // large empty mask: compresses a lot
        let z = vec![0u8; 1920 * 1440];
        let pz = super::encode_gray(1920, 1440, 8, &z).unwrap();
        assert!(pz.len() < 40_000, "{}", pz.len());
        assert!(super::encode_gray(4, 4, 12, &[0u8; 64]).is_err());
        assert!(super::encode_gray(4, 4, 16, &[0u8; 10]).is_err());
        // Exports a sample PNG for cross-checking with PIL (in gitignored tmp/).
        let d = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tmp");
        if d.is_dir() {
            let _ = std::fs::write(d.join("p1_test_gray16.png"), &p16);
            let _ = std::fs::write(d.join("p1_test_gray8.png"), &png);
        }
    }
}
