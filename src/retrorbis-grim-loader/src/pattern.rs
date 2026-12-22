// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
//! Byte pattern search with wildcards (`??`). Our own code.

#[derive(Debug, Clone)]
pub struct Pattern(pub Vec<Option<u8>>);

#[derive(Debug, PartialEq, Eq)]
pub enum ScanError {
    BadPattern(String),
    NotFound,
    Multiple(usize),
}

impl Pattern {
    /// "55 8b ec ?? ?? 33" -> pattern. `?` o `??` = jolly.
    pub fn parse(s: &str) -> Result<Pattern, ScanError> {
        let mut v = Vec::new();
        for tok in s.split_whitespace() {
            if tok == "?" || tok == "??" {
                v.push(None);
            } else {
                let b = u8::from_str_radix(tok, 16).map_err(|_| ScanError::BadPattern(tok.to_string()))?;
                v.push(Some(b));
            }
        }
        if v.is_empty() || v[0].is_none() {
            return Err(ScanError::BadPattern("the pattern must start with a fixed byte".into()));
        }
        Ok(Pattern(v))
    }
    pub fn len(&self) -> usize {
        self.0.len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    fn matches_at(&self, hay: &[u8], pos: usize) -> bool {
        if pos + self.0.len() > hay.len() {
            return false;
        }
        self.0.iter().enumerate().all(|(i, p)| match p {
            Some(b) => hay[pos + i] == *b,
            None => true,
        })
    }
}

/// Returns all offsets in the buffer where the pattern matches.
pub fn find_all(hay: &[u8], pat: &Pattern) -> Vec<usize> {
    let first = pat.0[0].unwrap();
    let mut out = Vec::new();
    let mut i = 0;
    while i + pat.len() <= hay.len() {
        match hay[i..hay.len() - pat.len() + 1].iter().position(|&b| b == first) {
            None => break,
            Some(p) => {
                let pos = i + p;
                if pat.matches_at(hay, pos) {
                    out.push(pos);
                }
                i = pos + 1;
            }
        }
    }
    out
}

/// Exactly one result, otherwise error (rule: ambiguous pattern = no hook).
pub fn find_unique(hay: &[u8], pat: &Pattern) -> Result<usize, ScanError> {
    let v = find_all(hay, pat);
    match v.len() {
        0 => Err(ScanError::NotFound),
        1 => Ok(v[0]),
        n => Err(ScanError::Multiple(n)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parse_and_find() {
        let p = Pattern::parse("55 8b ?? 01").unwrap();
        let hay = [0u8, 0x55, 0x8b, 0xec, 0x01, 0x55, 0x8b, 0x00, 0x01, 0x55];
        assert_eq!(find_all(&hay, &p), vec![1, 5]);
        assert_eq!(find_unique(&hay, &p), Err(ScanError::Multiple(2)));
        let q = Pattern::parse("55 8b ec").unwrap();
        assert_eq!(find_unique(&hay, &q), Ok(1));
        let r = Pattern::parse("aa bb").unwrap();
        assert_eq!(find_unique(&hay, &r), Err(ScanError::NotFound));
    }
    #[test]
    fn bad_patterns() {
        assert!(Pattern::parse("zz").is_err());
        assert!(Pattern::parse("?? 55").is_err());
        assert!(Pattern::parse("").is_err());
    }
}
