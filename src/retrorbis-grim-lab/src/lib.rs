// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
//! GrimE `.LAB` archive reader (magic `LABN`). Our own code, written from the
//! format description (16-byte header, 16-byte directory records, NUL-terminated
//! name table). Little-endian throughout.

pub mod md5;

use std::fmt;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct Entry {
    pub name: String,
    pub offset: u32,
    pub size: u32,
    pub reserved: u32,
}

#[derive(Debug)]
pub enum LabError {
    Io(std::io::Error),
    BadMagic([u8; 4]),
    Truncated(String),
}

impl fmt::Display for LabError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LabError::Io(e) => write!(f, "io: {e}"),
            LabError::BadMagic(m) => write!(f, "bad magic {:02x?}", m),
            LabError::Truncated(s) => write!(f, "truncated: {s}"),
        }
    }
}

impl std::error::Error for LabError {}

impl From<std::io::Error> for LabError {
    fn from(e: std::io::Error) -> Self {
        LabError::Io(e)
    }
}

pub struct Lab {
    pub path: PathBuf,
    pub version: u32,
    pub string_table_size: u32,
    pub file_size: u64,
    pub entries: Vec<Entry>,
}

fn le32(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}

/// Result of the structural checks on one archive.
#[derive(Debug, Default)]
pub struct BoundsReport {
    pub entries: usize,
    pub sum_sizes: u64,
    pub data_start: u64,
    pub out_of_bounds: Vec<String>,
    pub overlaps: usize,
    pub duplicate_names: usize,
}

impl BoundsReport {
    pub fn ok(&self, file_size: u64) -> bool {
        self.out_of_bounds.is_empty()
            && self.overlaps == 0
            && self.sum_sizes <= file_size.saturating_sub(self.data_start)
    }
}

impl Lab {
    pub fn open(path: &Path) -> Result<Lab, LabError> {
        let mut f = File::open(path)?;
        let file_size = f.metadata()?.len();
        let mut hdr = [0u8; 16];
        f.read_exact(&mut hdr)?;
        if &hdr[0..4] != b"LABN" {
            return Err(LabError::BadMagic([hdr[0], hdr[1], hdr[2], hdr[3]]));
        }
        let version = le32(&hdr, 4);
        let count = le32(&hdr, 8) as u64;
        let strsize = le32(&hdr, 12) as u64;
        let need = 16 + count * 16 + strsize;
        if need > file_size {
            return Err(LabError::Truncated(format!(
                "directory needs {need} bytes, file has {file_size}"
            )));
        }
        let mut dir = vec![0u8; (count * 16) as usize];
        f.read_exact(&mut dir)?;
        let mut names = vec![0u8; strsize as usize];
        f.read_exact(&mut names)?;
        let mut entries = Vec::with_capacity(count as usize);
        for i in 0..count as usize {
            let r = &dir[i * 16..i * 16 + 16];
            let name_off = le32(r, 0) as usize;
            if name_off >= names.len() {
                return Err(LabError::Truncated(format!("name offset {name_off} of entry {i}")));
            }
            let end = names[name_off..]
                .iter()
                .position(|&c| c == 0)
                .map(|p| name_off + p)
                .unwrap_or(names.len());
            // Names are 8-bit; decode as Latin-1 so no byte is lost.
            let name: String = names[name_off..end].iter().map(|&c| c as char).collect();
            entries.push(Entry {
                name,
                offset: le32(r, 4),
                size: le32(r, 8),
                reserved: le32(r, 12),
            });
        }
        Ok(Lab {
            path: path.to_path_buf(),
            version,
            string_table_size: strsize as u32,
            file_size,
            entries,
        })
    }

    pub fn data_start(&self) -> u64 {
        16 + self.entries.len() as u64 * 16 + self.string_table_size as u64
    }

    pub fn check_bounds(&self) -> BoundsReport {
        let mut rep = BoundsReport {
            entries: self.entries.len(),
            data_start: self.data_start(),
            ..Default::default()
        };
        let mut spans: Vec<(u64, u64)> = Vec::new();
        for e in &self.entries {
            let start = e.offset as u64;
            let end = start + e.size as u64;
            rep.sum_sizes += e.size as u64;
            if start < rep.data_start || end > self.file_size {
                rep.out_of_bounds.push(e.name.clone());
            }
            if e.size > 0 {
                spans.push((start, end));
            }
        }
        spans.sort();
        for w in spans.windows(2) {
            if w[1].0 < w[0].1 {
                rep.overlaps += 1;
            }
        }
        let mut lower: Vec<String> = self.entries.iter().map(|e| e.name.to_ascii_lowercase()).collect();
        lower.sort();
        rep.duplicate_names = lower.windows(2).filter(|w| w[0] == w[1]).count();
        rep
    }

    pub fn read(&self, e: &Entry) -> Result<Vec<u8>, LabError> {
        let mut f = File::open(&self.path)?;
        f.seek(SeekFrom::Start(e.offset as u64))?;
        let mut buf = vec![0u8; e.size as usize];
        f.read_exact(&mut buf)?;
        Ok(buf)
    }

    /// Case-insensitive lookup (GrimE resolves names without case).
    pub fn find(&self, name: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.name.eq_ignore_ascii_case(name))
    }
}

/// Lower-case extension of an entry name, without the dot.
pub fn ext_of(name: &str) -> String {
    match name.rfind('.') {
        Some(p) => name[p + 1..].to_ascii_lowercase(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// Builds a synthetic LAB of our own (no game data) and reads it back.
    fn synth(dir: &Path) -> PathBuf {
        let files: [(&str, &[u8]); 2] = [("a.txt", b"hello"), ("B.SET", b"section: setups\n")];
        let mut names = Vec::new();
        let mut offs = Vec::new();
        for (n, _) in &files {
            offs.push(names.len() as u32);
            names.extend_from_slice(n.as_bytes());
            names.push(0);
        }
        let data_start = 16 + files.len() * 16 + names.len();
        let mut out = Vec::new();
        out.extend_from_slice(b"LABN");
        out.extend_from_slice(&0x10000u32.to_le_bytes());
        out.extend_from_slice(&(files.len() as u32).to_le_bytes());
        out.extend_from_slice(&(names.len() as u32).to_le_bytes());
        let mut pos = data_start as u32;
        for (i, (_, d)) in files.iter().enumerate() {
            out.extend_from_slice(&offs[i].to_le_bytes());
            out.extend_from_slice(&pos.to_le_bytes());
            out.extend_from_slice(&(d.len() as u32).to_le_bytes());
            out.extend_from_slice(&0u32.to_le_bytes());
            pos += d.len() as u32;
        }
        out.extend_from_slice(&names);
        for (_, d) in &files {
            out.extend_from_slice(d);
        }
        let p = dir.join("synthetic.lab");
        File::create(&p).unwrap().write_all(&out).unwrap();
        p
    }

    #[test]
    fn reads_synthetic_lab() {
        let dir = std::env::var("RETRORBIS_TEST_TMP").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from("../../tmp"));
        std::fs::create_dir_all(&dir).unwrap();
        let p = synth(&dir);
        let lab = Lab::open(&p).unwrap();
        assert_eq!(lab.entries.len(), 2);
        assert_eq!(lab.find("b.set").unwrap().size, 16);
        assert_eq!(lab.read(lab.find("A.TXT").unwrap()).unwrap(), b"hello");
        let rep = lab.check_bounds();
        assert!(rep.ok(lab.file_size));
        assert_eq!(ext_of("X.ZBM"), "zbm");
    }

    #[test]
    fn rejects_bad_magic() {
        let dir = std::env::var("RETRORBIS_TEST_TMP").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from("../../tmp"));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("bad.lab");
        File::create(&p).unwrap().write_all(b"NOPE0000000000000000").unwrap();
        assert!(matches!(Lab::open(&p), Err(LabError::BadMagic(_))));
    }
}
