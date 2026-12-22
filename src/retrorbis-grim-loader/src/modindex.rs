// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
//! Index of the mod files: `Mods/<mod>/assets/<folder>/<name>` -> path, key = lowercase name.
//! Read-compatible asset folder layout; standalone in-tree implementation.
use std::collections::BTreeMap;

/// Abstraction of the file system (to test the index without Windows).
pub trait Fs {
    fn dirs(&self, path: &str) -> Vec<String>;
    fn files(&self, path: &str) -> Vec<String>;
}

#[derive(Debug, Default)]
pub struct ModIndex {
    map: BTreeMap<String, String>,
    pub conflicts: Vec<String>,
}

impl ModIndex {
    pub fn build(fs: &dyn Fs, mods_dir: &str, sep: char) -> ModIndex {
        let mut ix = ModIndex::default();
        let mut mods = fs.dirs(mods_dir);
        mods.sort();
        for m in mods {
            let assets = format!("{}{}{}{}assets", mods_dir, sep, m, sep);
            let mut subs = fs.dirs(&assets);
            subs.sort();
            for s in subs {
                let dir = format!("{}{}{}", assets, sep, s);
                let mut files = fs.files(&dir);
                files.sort();
                for f in files {
                    let key = f.to_lowercase();
                    let full = format!("{}{}{}", dir, sep, f);
                    if let Some(old) = ix.map.get(&key) {
                        ix.conflicts.push(format!("{}: kept {} (ignored {})", key, old, full));
                    } else {
                        ix.map.insert(key, full);
                    }
                }
            }
        }
        ix
    }

    /// indexes RetrOrbis\grim\assets. Two layouts are accepted:
    ///   assets\<mod>\assets\<folder>\<file>   (same structure as the legacy Mods\ folder, e.g. a moved Mods\<mod>)
    ///   assets\<folder>\<file>                 (flat HD content folders such as backgrounds, movies, sprites)
    /// Files whose name is already indexed are kept (first wins) and reported as conflicts.
    pub fn add_assets_root(mut self, fs: &dyn Fs, root: &str, sep: char) -> ModIndex {
        let add = |key: String, full: String, ix: &mut ModIndex| {
            if let Some(old) = ix.map.get(&key) {
                ix.conflicts.push(format!("{}: kept {} (ignored {})", key, old, full));
            } else {
                ix.map.insert(key, full);
            }
        };
        let mut subs = fs.dirs(root);
        subs.sort();
        for s in subs {
            let dir = format!("{}{}{}", root, sep, s);
            // flat layout: files directly inside assets\<folder>
            let mut files = fs.files(&dir);
            files.sort();
            for f in files {
                let full = format!("{}{}{}", dir, sep, f);
                add(f.to_lowercase(), full, &mut self);
            }
            // Mods-like layout: assets\<mod>\assets\<folder>\<file>
            let inner = format!("{}{}assets", dir, sep);
            let mut subs2 = fs.dirs(&inner);
            subs2.sort();
            for s2 in subs2 {
                let d2 = format!("{}{}{}", inner, sep, s2);
                let mut files = fs.files(&d2);
                files.sort();
                for f in files {
                    let full = format!("{}{}{}", d2, sep, f);
                    add(f.to_lowercase(), full, &mut self);
                }
            }
        }
        self
    }

    /// Adds every file of 'other' that is not indexed yet (legacy fallback); duplicates are reported as conflicts.
    pub fn merge_fallback(mut self, other: ModIndex) -> ModIndex {
        for (k, v) in other.map {
            if let Some(old) = self.map.get(&k) {
                self.conflicts.push(format!("{}: kept {} (ignored {})", k, old, v));
            } else {
                self.map.insert(k, v);
            }
        }
        self.conflicts.extend(other.conflicts);
        self
    }

    /// Looks up `name` as requested by the game (ignoring folder prefix, case-insensitive).
    pub fn lookup(&self, name: &str) -> Option<&str> {
        let base = name.rsplit(['/', '\\']).next().unwrap_or(name).to_lowercase();
        self.map.get(&base).map(|s| s.as_str())
    }
    pub fn len(&self) -> usize {
        self.map.len()
    }
    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    struct Mem(BTreeMap<String, (Vec<String>, Vec<String>)>);
    impl Fs for Mem {
        fn dirs(&self, p: &str) -> Vec<String> {
            self.0.get(p).map(|x| x.0.clone()).unwrap_or_default()
        }
        fn files(&self, p: &str) -> Vec<String> {
            self.0.get(p).map(|x| x.1.clone()).unwrap_or_default()
        }
    }
    #[test]
    fn index_lookup_and_conflicts() {
        let mut m = BTreeMap::new();
        m.insert("M".to_string(), (vec!["a".to_string(), "b".to_string()], vec![]));
        m.insert("M/a/assets".to_string(), (vec!["bm".to_string()], vec![]));
        m.insert("M/b/assets".to_string(), (vec!["x".to_string()], vec![]));
        m.insert("M/a/assets/bm".to_string(), (vec![], vec!["MO_0_DDTWS.bm".to_string(), "k.png".to_string()]));
        m.insert("M/b/assets/x".to_string(), (vec![], vec!["mo_0_ddtws.bm".to_string()]));
        let ix = ModIndex::build(&Mem(m), "M", '/');
        assert_eq!(ix.len(), 2);
        assert_eq!(ix.lookup("mo_0_ddtws.bm"), Some("M/a/assets/bm/MO_0_DDTWS.bm"));
        assert_eq!(ix.lookup("Mo_0_Ddtws.BM"), Some("M/a/assets/bm/MO_0_DDTWS.bm"));
        assert_eq!(ix.lookup("dir\\k.png"), Some("M/a/assets/bm/k.png"));
        assert_eq!(ix.lookup("zz.bm"), None);
        assert_eq!(ix.conflicts.len(), 1);
    }
}
