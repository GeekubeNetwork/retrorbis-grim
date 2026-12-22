// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
//! RetrOrbis for Grim Fandango (retrorbis_grim) - retrorbis-grim-loader. Developer: Geekube Network.
//! playtime tracker persisted in RetrOrbis\grim\stats.toml.
//! Tracks active session seconds, cumulative total seconds, and launch count with periodic atomic saves.

use std::path::{Path, PathBuf};

/// Minimum interval between periodic saves during gameplay (60 seconds).
pub const SAVE_INTERVAL_MS: u64 = 60_000;

/// Persistent statistics stored in RetrOrbis\grim\stats.toml.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PlayStats {
    pub total_seconds: u64,
    pub launches: u64,
}

impl PlayStats {
    /// Parses stats.toml text. Resilient to missing keys, comments, whitespace, and malformed lines.
    pub fn parse(text: &str) -> Self {
        let mut s = Self::default();
        for raw in text.lines() {
            let line = raw.trim_start_matches('\u{feff}').trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with('[') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else { continue };
            let key = k.trim();
            let val = v.split('#').next().unwrap_or("").trim().trim_matches('"');
            match key {
                "total_seconds" => {
                    if let Ok(n) = val.parse::<u64>() {
                        s.total_seconds = n;
                    }
                }
                "launches" => {
                    if let Ok(n) = val.parse::<u64>() {
                        s.launches = n;
                    }
                }
                _ => {}
            }
        }
        s
    }

    /// Serializes to clean TOML format.
    pub fn serialize(&self) -> String {
        format!(
            "# RetrOrbis for Grim Fandango (retrorbis_grim) - Playtime Statistics.\n# Developer: Geekube Network. Managed automatically by the mod.\ntotal_seconds = {}\nlaunches = {}\n",
            self.total_seconds, self.launches
        )
    }
}

/// Loads stats from disk; returns defaults if missing or unreadable.
pub fn load_stats(path: &Path) -> PlayStats {
    match std::fs::read_to_string(path) {
        Ok(text) => PlayStats::parse(&text),
        Err(_) => PlayStats::default(),
    }
}

/// Writes stats atomically via a sibling .tmp file and rename (creating parent folders as needed).
pub fn save_stats_atomic(path: &Path, stats: &PlayStats) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let body = stats.serialize();
    let mut tmp = PathBuf::from(path);
    let tmp_name = format!(
        "{}.tmp",
        path.file_name().and_then(|n| n.to_str()).unwrap_or("stats.toml")
    );
    tmp.set_file_name(tmp_name);
    std::fs::write(&tmp, &body)?;
    if std::fs::rename(&tmp, path).is_err() {
        // Fallback if atomic rename fails on a locked/unusual filesystem
        std::fs::write(path, &body)?;
    }
    Ok(())
}

/// Formats a duration in seconds cleanly: e.g. "0s", "45s", "12m 34s", "1h 23m 45s".
pub fn format_duration(seconds: u64) -> String {
    let h = seconds / 3600;
    let m = (seconds % 3600) / 60;
    let s = seconds % 60;
    if h > 0 {
        format!("{}h {:02}m {:02}s", h, m, s)
    } else if m > 0 {
        format!("{}m {:02}s", m, s)
    } else {
        format!("{}s", s)
    }
}

/// Live session tracker wrapping persisted stats.
#[derive(Debug, Clone)]
pub struct PlaytimeTracker {
    base_total_seconds: u64,
    launches: u64,
    start_ms: u64,
    session_seconds: u64,
    last_saved_total: u64,
    last_saved_launches: u64,
    last_save_ms: u64,
}

impl PlaytimeTracker {
    /// Starts a new session from loaded stats, incrementing launch count by 1.
    pub fn start(loaded: PlayStats, now_ms: u64) -> Self {
        Self {
            base_total_seconds: loaded.total_seconds,
            launches: loaded.launches.saturating_add(1),
            start_ms: now_ms,
            session_seconds: 0,
            last_saved_total: loaded.total_seconds,
            last_saved_launches: loaded.launches,
            last_save_ms: now_ms,
        }
    }

    /// Updates elapsed session seconds; returns true when a periodic save should be written.
    pub fn tick(&mut self, now_ms: u64) -> bool {
        let elapsed_ms = now_ms.saturating_sub(self.start_ms);
        self.session_seconds = elapsed_ms / 1000;
        let total = self.total_seconds();
        let dirty = total != self.last_saved_total || self.launches != self.last_saved_launches;
        dirty && now_ms.saturating_sub(self.last_save_ms) >= SAVE_INTERVAL_MS
    }

    /// Current session duration in seconds.
    pub fn session_seconds(&self) -> u64 {
        self.session_seconds
    }

    /// Cumulative total playtime in seconds (base + current session).
    pub fn total_seconds(&self) -> u64 {
        self.base_total_seconds.saturating_add(self.session_seconds)
    }

    /// Cumulative launch count (including current session).
    pub fn launches(&self) -> u64 {
        self.launches
    }

    /// Snapshot for persistence.
    pub fn to_stats(&self) -> PlayStats {
        PlayStats {
            total_seconds: self.total_seconds(),
            launches: self.launches,
        }
    }

    /// Marks the current snapshot as persisted.
    pub fn mark_saved(&mut self, now_ms: u64) {
        self.last_saved_total = self.total_seconds();
        self.last_saved_launches = self.launches;
        self.last_save_ms = now_ms;
    }

    /// Returns true if current been differs from the last saved snapshot.
    pub fn is_dirty(&self) -> bool {
        self.total_seconds() != self.last_saved_total || self.launches != self.last_saved_launches
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp_path(tag: &str) -> PathBuf {
        let base = std::env::var("RETRORBIS_TEST_TMP")
            .unwrap_or_else(|_| std::env::temp_dir().to_string_lossy().to_string());
        let d = Path::new(&base).join(format!("stats_test_{}_{}", tag, std::process::id()));
        let _ = std::fs::create_dir_all(&d);
        d.join("RetrOrbis").join("grim").join("stats.toml")
    }

    #[test]
    fn parse_and_serialize_roundtrip() {
        let st = PlayStats { total_seconds: 5025, launches: 14 };
        let txt = st.serialize();
        assert!(txt.contains("total_seconds = 5025"));
        assert!(txt.contains("launches = 14"));
        assert_eq!(PlayStats::parse(&txt), st);
    }

    #[test]
    fn malformed_file_resilience() {
        let junk = "\u{feff}# broken file\nnot_a_pair\ntotal_seconds = -99\nlaunches = abc\nunknown = 123\n";
        assert_eq!(PlayStats::parse(junk), PlayStats::default());

        let partial = "total_seconds = 3600 # inline comment\nlaunches = bad\n";
        assert_eq!(PlayStats::parse(partial), PlayStats { total_seconds: 3600, launches: 0 });
    }

    #[test]
    fn atomic_save_load_and_accumulation() {
        let p = tmp_path("accum");
        assert_eq!(load_stats(&p), PlayStats::default());

        let mut tr = PlaytimeTracker::start(load_stats(&p), 1_000);
        assert_eq!(tr.launches(), 1);
        assert!(tr.is_dirty());
        save_stats_atomic(&p, &tr.to_stats()).unwrap();
        tr.mark_saved(1_000);
        assert!(!tr.is_dirty());

        // 30s elapsed: not yet save interval
        assert!(!tr.tick(31_000));
        assert_eq!(tr.session_seconds(), 30);
        assert_eq!(tr.total_seconds(), 30);

        // 65s elapsed: triggers periodic save
        assert!(tr.tick(66_000));
        assert_eq!(tr.session_seconds(), 65);
        save_stats_atomic(&p, &tr.to_stats()).unwrap();
        tr.mark_saved(66_000);
        assert!(!tr.is_dirty());

        // Second session accumulates on top of first
        let loaded = load_stats(&p);
        assert_eq!(loaded, PlayStats { total_seconds: 65, launches: 1 });
        let mut tr2 = PlaytimeTracker::start(loaded, 10_000);
        assert_eq!(tr2.launches(), 2);
        tr2.tick(130_000);
        assert_eq!(tr2.session_seconds(), 120);
        assert_eq!(tr2.total_seconds(), 185);
        save_stats_atomic(&p, &tr2.to_stats()).unwrap();
        assert_eq!(load_stats(&p), PlayStats { total_seconds: 185, launches: 2 });
    }

    #[test]
    fn format_duration_cases() {
        assert_eq!(format_duration(0), "0s");
        assert_eq!(format_duration(45), "45s");
        assert_eq!(format_duration(60), "1m 00s");
        assert_eq!(format_duration(754), "12m 34s");
        assert_eq!(format_duration(3600), "1h 00m 00s");
        assert_eq!(format_duration(5025), "1h 23m 45s");
    }
}
