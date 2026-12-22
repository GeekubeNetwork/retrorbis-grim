// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
//! diagnostics of the HD movies (.ogv). Pure logic + counters only: no effect, no GL call.
//! Remastered movies are a 1920x1080 RGBA texture (glTexImage2D once, then glTexSubImage2D per frame) drawn with
//! textured_quad_p directly to the backbuffer (FBO 0). Decides when a movie is active and rate-limits diagnostic
//! log lines per movie and per session so logs stay compact.

pub const MOVIE_W: i32 = 1920;
pub const MOVIE_H: i32 = 1080;
/// frames without an upload or quad draw after which the movie is considered finished (the movie runs at 29.97 fps: an upload every ~2 frames at 60 Hz)
pub const END_GAP_FRAMES: u32 = 12;
/// Detailed log lines for the first quad draws, then a summary every QUAD_EVERY draws.
pub const QUAD_FIRST: u32 = 6;
pub const QUAD_EVERY: u32 = 120;
/// Detailed log lines for the first text draws during a movie, then a summary every TEXT_EVERY draws.
pub const TEXT_FIRST: u32 = 4;
pub const TEXT_EVERY: u32 = 240;
/// .ogv openings recorded in the session
pub const OGV_MAX: u32 = 60;
/// maximum lines per movie and per session
pub const LINES_PER_MOVIE: u32 = 90;
pub const LINES_TOTAL: u32 = 500;
/// IsMoviePlaying: one call/sec, logged on state changes and every LUA_LOG_EVERY calls, capped at LUA_MAX.
pub const LUA_EVERY_MS: u64 = 1000;
pub const LUA_LOG_EVERY: u32 = 10;
pub const LUA_MAX: u32 = 900;
/// Max distinct shader programs listed in the other-draws-on-FBO-0 summary.
pub const OTHER_MAX: usize = 8;

/// upload of a movie texture: 2D, level 0, 1920x1080 RGBA (0x1908) UNSIGNED_INT_8_8_8_8_REV (0x8367)
pub fn is_movie_upload(target: i32, level: i32, w: i32, h: i32, fmt: u32, ty: u32) -> bool {
    target == 0x0DE1 && level == 0 && w == MOVIE_W && h == MOVIE_H && fmt == 0x1908 && ty == 0x8367
}

/// the name (also with path and uppercase) ends with ".ogv"
pub fn is_ogv(name: &[u8]) -> bool {
    let n = name.len();
    n >= 4 && name[n - 4..].eq_ignore_ascii_case(b".ogv")
}

/// Returns the last path component of a Windows or Unix path.
pub fn base_name(name: &str) -> &str {
    name.rsplit(['/', '\\']).next().unwrap_or(name)
}

/// Returns true for the first `first` events (1-based) and every `every` events thereafter.
pub fn due(count: u32, first: u32, every: u32) -> bool {
    count >= 1 && (count <= first || (every > 0 && count % every == 0))
}

#[derive(Clone, Debug, Default)]
pub struct Movie {
    pub tex: u32,
    pub start_frame: u32,
    pub start_ms: u64,
    pub last_frame: u32,
    pub uploads: u32,
    pub quads: u32,
    pub text_draws: u32,
    pub text_frames: u32,
    pub text_last_frame: u32,
    pub lines: u32,
    pub other: Vec<(String, u32)>,
    pub last_state: String,
}

#[derive(Debug, Default)]
pub struct Tracker {
    pub cur: Option<Movie>,
    pub movies: u32,
    pub lines_total: u32,
    pub ogv_n: u32,
    pub last_ogv: String,
    pub last_ogv_frame: u32,
}

/// outcome of an event that can start a movie
#[derive(Debug, PartialEq, Eq)]
pub enum Begin {
    /// same movie as before
    Same,
    /// Starts tracking a new movie (returns the previous movie summary in .1 if one was active).
    Started,
}

impl Tracker {
    pub fn active(&self) -> bool {
        self.cur.is_some()
    }

    /// Checks per-movie and per-session log budgets and increments counters if allowed.
    pub fn allow_line(&mut self) -> bool {
        if self.lines_total >= LINES_TOTAL {
            return false;
        }
        if let Some(m) = self.cur.as_mut() {
            if m.lines >= LINES_PER_MOVIE {
                return false;
            }
            m.lines += 1;
        }
        self.lines_total += 1;
        true
    }

    /// starts a new movie if there is none with this texture; returns the previous movie, closed automatically, if any
    pub fn begin(&mut self, frame: u32, ms: u64, tex: u32) -> (Begin, Option<Movie>) {
        if let Some(m) = self.cur.as_mut() {
            if m.tex == tex {
                m.last_frame = frame;
                return (Begin::Same, None);
            }
        }
        let prev = self.cur.take();
        self.movies += 1;
        self.cur = Some(Movie { tex, start_frame: frame, start_ms: ms, last_frame: frame, ..Default::default() });
        (Begin::Started, prev)
    }

    pub fn on_upload(&mut self, frame: u32, ms: u64, tex: u32) -> (Begin, Option<Movie>, u32) {
        let r = self.begin(frame, ms, tex);
        let n = match self.cur.as_mut() {
            Some(m) => {
                m.uploads += 1;
                m.last_frame = frame;
                m.uploads
            }
            None => 0,
        };
        (r.0, r.1, n)
    }

    /// quad draw of the movie: progressive draw number (from 1)
    pub fn on_quad(&mut self, frame: u32, ms: u64, tex: u32) -> (Begin, Option<Movie>, u32) {
        let r = self.begin(frame, ms, tex);
        let n = match self.cur.as_mut() {
            Some(m) => {
                m.quads += 1;
                m.last_frame = frame;
                m.quads
            }
            None => 0,
        };
        (r.0, r.1, n)
    }

    /// text draw during the movie: progressive number (from 1), 0 if no movie in progress
    pub fn on_text(&mut self, frame: u32) -> u32 {
        match self.cur.as_mut() {
            Some(m) => {
                m.text_draws += 1;
                if m.text_last_frame != frame {
                    m.text_last_frame = frame;
                    m.text_frames += 1;
                }
                m.text_draws
            }
            None => 0,
        }
    }

    /// other draw on fbo 0 during the movie (program label)
    pub fn on_other(&mut self, label: &str) {
        if let Some(m) = self.cur.as_mut() {
            if let Some(e) = m.other.iter_mut().find(|e| e.0 == label) {
                e.1 += 1;
            } else if m.other.len() < OTHER_MAX {
                m.other.push((label.to_string(), 1));
            }
        }
    }

    /// end for lack of activity
    pub fn tick(&mut self, frame: u32) -> Option<Movie> {
        let gone = self.cur.as_ref().map(|m| frame.wrapping_sub(m.last_frame) > END_GAP_FRAMES && frame >= m.last_frame).unwrap_or(false);
        if gone {
            self.cur.take()
        } else {
            None
        }
    }

    /// end for deleted texture
    pub fn on_delete(&mut self, tex: u32) -> Option<Movie> {
        if self.cur.as_ref().map(|m| m.tex == tex).unwrap_or(false) {
            self.cur.take()
        } else {
            None
        }
    }

    pub fn note_ogv(&mut self, name: &str, frame: u32) -> bool {
        self.last_ogv = name.to_string();
        self.last_ogv_frame = frame;
        self.ogv_n += 1;
        self.ogv_n <= OGV_MAX
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upload_recognised_only_for_the_movie() {
        assert!(is_movie_upload(0x0DE1, 0, 1920, 1080, 0x1908, 0x8367));
        assert!(!is_movie_upload(0x0DE1, 0, 1440, 1080, 0x1908, 0x8367));
        assert!(!is_movie_upload(0x0DE1, 0, 1920, 1080, 0x1903, 0x1406));
        assert!(!is_movie_upload(0x0DE1, 1, 1920, 1080, 0x1908, 0x8367));
        assert!(!is_movie_upload(0x0DE0, 0, 1920, 1080, 0x1908, 0x8367));
        assert!(!is_movie_upload(0x0DE1, 0, 2560, 1920, 0x1908, 0x8367));
    }

    #[test]
    fn ogv_names() {
        assert!(is_ogv(b"E:\\SteamLibrary\\Grim\\MoviesHD\\intro.ogv"));
        assert!(is_ogv(b"INTRO.OGV"));
        assert!(!is_ogv(b"intro.snm"));
        assert!(!is_ogv(b"ogv"));
        assert!(!is_ogv(b"a.ogv.bak"));
        assert_eq!(base_name("E:\\a\\MoviesHD\\intro.ogv"), "intro.ogv");
        assert_eq!(base_name("intro.ogv"), "intro.ogv");
    }

    #[test]
    fn log_frequency() {
        let v: Vec<u32> = (1..=500).filter(|n| due(*n, QUAD_FIRST, QUAD_EVERY)).collect();
        assert_eq!(v, vec![1, 2, 3, 4, 5, 6, 120, 240, 360, 480]);
        assert!(!due(0, 6, 120));
        let t: Vec<u32> = (1..=500).filter(|n| due(*n, TEXT_FIRST, TEXT_EVERY)).collect();
        assert_eq!(t, vec![1, 2, 3, 4, 240, 480]);
    }

    #[test]
    fn movie_cycle() {
        let mut t = Tracker::default();
        assert!(!t.active());
        let (b, prev, n) = t.on_upload(100, 5000, 31);
        assert_eq!((b, prev.is_none(), n), (Begin::Started, true, 1));
        assert!(t.active());
        for f in 101..=130 {
            let (b, _, _) = t.on_quad(f, 0, 31);
            assert_eq!(b, Begin::Same);
            if f % 2 == 0 {
                t.on_upload(f, 0, 31);
            }
            assert!(t.tick(f).is_none());
        }
        // 12 silent frames are not enough; the 13th triggers movie end.
        assert!(t.tick(130 + END_GAP_FRAMES).is_none());
        let m = t.tick(130 + END_GAP_FRAMES + 1).expect("fine");
        assert_eq!((m.tex, m.start_frame, m.last_frame, m.quads, m.uploads), (31, 100, 130, 30, 16));
        assert!(!t.active());
        assert_eq!(t.movies, 1);
    }

    #[test]
    fn new_texture_closes_the_old_one_and_deleted_closes() {
        let mut t = Tracker::default();
        t.on_upload(10, 0, 31);
        let (b, prev, _) = t.on_upload(20, 0, 127);
        assert_eq!(b, Begin::Started);
        assert_eq!(prev.map(|m| m.tex), Some(31));
        assert!(t.on_delete(31).is_none());
        assert_eq!(t.on_delete(127).map(|m| m.tex), Some(127));
        assert!(t.on_delete(127).is_none());
        assert_eq!(t.movies, 2);
    }

    #[test]
    fn text_and_other_draws_only_during_the_movie() {
        let mut t = Tracker::default();
        assert_eq!(t.on_text(5), 0);
        t.on_other("x");
        t.on_upload(10, 0, 31);
        assert_eq!(t.on_text(11), 1);
        assert_eq!(t.on_text(11), 2);
        assert_eq!(t.on_text(12), 3);
        for i in 0..20 {
            t.on_other(&format!("p{}", i % 12));
        }
        let m = t.cur.as_ref().unwrap();
        assert_eq!((m.text_draws, m.text_frames), (3, 2));
        assert_eq!(m.other.len(), OTHER_MAX);
        assert_eq!(m.other[0], ("p0".to_string(), 2));
    }

    #[test]
    fn line_caps() {
        let mut t = Tracker::default();
        t.on_upload(1, 0, 31);
        let ok = (0..200).filter(|_| t.allow_line()).count() as u32;
        assert_eq!(ok, LINES_PER_MOVIE);
        t.on_upload(300, 0, 32);
        let ok2 = (0..200).filter(|_| t.allow_line()).count() as u32;
        assert_eq!(ok2, LINES_PER_MOVIE);
        let mut s = Tracker::default();
        // Outside a movie: only the session cap applies.
        let n = (0..LINES_TOTAL + 50).filter(|_| s.allow_line()).count() as u32;
        assert_eq!(n, LINES_TOTAL);
    }

    #[test]
    fn open_ogv_with_cap() {
        let mut t = Tracker::default();
        let n = (0..OGV_MAX + 10).filter(|i| t.note_ogv(&format!("m{}.ogv", i), *i)).count() as u32;
        assert_eq!(n, OGV_MAX);
        assert_eq!(t.last_ogv, format!("m{}.ogv", OGV_MAX + 9));
    }
}
