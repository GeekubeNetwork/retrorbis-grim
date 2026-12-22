// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
//! HD `.snm` movie replacement from H.264 `.mp4` videos (3x/4x scale per video). Pure host-testable logic.
//!
//! Facts verified offline (offline Python scripts):
//! - Full-screen 640x480 movies arrive on the movie texture as full 640x480 RGB565 frames:
//!   the MD5 of the decoded Bl16 frame matches the engine upload (`caf9ddf6...` = ga_limo2#0);
//! - Before playback the engine uploads an empty 0xF0F0 color-key layer (`39e0a591...`).
//! Small movies (192x192, 208x192) sometimes end up inside the 640x480 on background 0xF0F0, position not
//! Partial movies are recognized from the bounding crop of non-0xF0F0 pixels, independent of screen position.
//! `retrorbis_grim-snm.tsv` is generated offline using the same crop rule (offline script).
use std::collections::BTreeMap;

/// color of the layer empty of the movie (RGB565)
pub const EMPTY: u16 = 0xF0F0;
/// no more scale constant. The scale is read from the video (video width / 640):
/// 3x (1920x1440, video of the earlier version and fallback) and 4x (2560x1920) coexist without recompiling.
pub const SCALE_MIN: u32 = 2;
pub const SCALE_MAX: u32 = 4;
/// frame BGRA over this (1920x1440x4) = buffer short (`SNM_AHEAD` 3, `SNM_KEEP_BEHIND` 1)
pub const BIG_FRAME_BYTES: usize = 1920 * 1440 * 4;
/// Memory cap for HD frames retained by the decoder (worst-case `retain` window).
pub const FRAMES_CAP_BYTES: usize = 128 << 20;
/// Nominal `.snm` frame rate (fps) for the time-based safety net.
pub const FPS_NET: u32 = 15;
pub const W: usize = 640;
pub const H: usize = 480;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// true = full 640x480 frame; false = non-0xF0F0 crop of a partial movie.
    pub full: bool,
    pub video: String,
    pub frame: u32,
    /// Crop position and dimensions inside the 640px movie frame.
    pub dx: u32,
    pub dy: u32,
    pub cw: u32,
    pub ch: u32,
    /// size of the movie a 640 (w x h)
    pub w: u32,
    pub h: u32,
}

#[derive(Debug, Default, Clone)]
pub struct SnmTable {
    pub by_md5: BTreeMap<String, Entry>,
    /// rows read (also with repeated md5)
    pub rows: usize,
    /// Frame count per video (max index + 1).
    pub videos: BTreeMap<String, u32>,
    /// 640px dimensions of each video `(w640, h640)` used to validate HD video scale.
    pub dims: BTreeMap<String, (u32, u32)>,
    /// All rows for repeated MD5s (in file order); the first stays in `by_md5`.
    pub dups: BTreeMap<String, Vec<Entry>>,
}

/// Context for disambiguating repeated MD5 rows: currently open `.snm` video and
/// last displayed HD frame `(video, index)`.
#[derive(Clone, Debug, Default)]
pub struct Ctx {
    pub open_video: Option<String>,
    pub last: Option<(String, u32)>,
}

impl SnmTable {
    /// rows `md5 type video frame dx dy cw ch w640 h640` (header and `#` skipped)
    pub fn parse(text: &str) -> SnmTable {
        let mut t = SnmTable::default();
        for line in text.lines() {
            let l = line.trim();
            if l.is_empty() || l.starts_with('#') || l.starts_with("md5\t") {
                continue;
            }
            let f: Vec<&str> = l.split('\t').collect();
            if f.len() < 10 || f[0].len() != 32 {
                continue;
            }
            let n = |i: usize| f[i].parse::<u32>().ok();
            let (Some(k), Some(dx), Some(dy), Some(cw), Some(ch), Some(w), Some(h)) = (n(3), n(4), n(5), n(6), n(7), n(8), n(9)) else { continue };
            let full = f[1] == "full" || f[1] == "intero";
            if !full && f[1] != "crop_F0F0" && f[1] != "ritaglio_F0F0" {
                continue;
            }
            if full && (w as usize != W || h as usize != H) || w as usize > W || h as usize > H || dx + cw > w || dy + ch > h || cw == 0 || ch == 0 {
                continue;
            }
            let video = f[2].to_lowercase();
            t.rows += 1;
            let e = t.videos.entry(video.clone()).or_insert(0);
            *e = (*e).max(k + 1);
            t.dims.entry(video.clone()).or_insert((w, h));
            let e = Entry { full, video, frame: k, dx, dy, cw, ch, w, h };
            t.dups.entry(f[0].to_lowercase()).or_default().push(e.clone());
            t.by_md5.entry(f[0].to_lowercase()).or_insert(e);
        }
        t.dups.retain(|_, v| v.len() > 1);
        t
    }
    /// Picks the entry for `md5` matching `full`. For repeated MD5s, prefers the open `.snm` video
    /// (or last displayed video) and the first row with `frame >= last_shown` (no backward jumps),
    /// wrapping to the lowest frame if past the end. Without context, returns the first row.
    pub fn pick(&self, md5: &str, full: bool, ctx: &Ctx) -> Option<Entry> {
        let Some(c) = self.dups.get(md5) else { return self.by_md5.get(md5).filter(|e| e.full == full).cloned() };
        let c: Vec<&Entry> = c.iter().filter(|e| e.full == full).collect();
        let first = c.first().map(|e| (*e).clone());
        let pv = ctx.open_video.as_deref().filter(|v| c.iter().any(|e| e.video == *v)).or(ctx.last.as_ref().map(|l| l.0.as_str()).filter(|v| c.iter().any(|e| e.video == *v)));
        let Some(pv) = pv else { return first };
        let mut same: Vec<&Entry> = c.iter().copied().filter(|e| e.video == pv).collect();
        same.sort_by_key(|e| e.frame);
        let lastk = ctx.last.as_ref().filter(|l| l.0 == pv).map(|l| l.1);
        let e = match lastk {
            Some(k) => same.iter().find(|e| e.frame >= k).or(same.first()),
            None => same.first(),
        };
        e.map(|e| (*e).clone()).or(first)
    }
    pub fn len(&self) -> usize {
        self.by_md5.len()
    }
    pub fn is_empty(&self) -> bool {
        self.by_md5.is_empty()
    }
    /// Maps an engine-opened `.snm` filename to its table `.mp4` video name (`ga_limo2.snm` -> `ga_limo2.mp4`).
    pub fn video_for_snm(&self, snm: &str) -> Option<String> {
        let stem = snm.to_lowercase();
        let stem = stem.strip_suffix(".snm").unwrap_or(&stem);
        let v = format!("{}.mp4", stem);
        self.videos.contains_key(&v).then_some(v)
    }
}

/// Bounding rect `(x, y, w, h)` of non-0xF0F0 pixels in a 640x480 frame with 0xF0F0 in at least one corner
/// (fast pre-filter: a partial movie at (0,0) leaves the opposite corner empty).
/// None if no corner is 0xF0F0, if everything is 0xF0F0 or if it covers the whole 640x480.
pub fn crop_rect(px: &[u16]) -> Option<(usize, usize, usize, usize)> {
    if px.len() != W * H || ![px[0], px[W - 1], px[(H - 1) * W], px[W * H - 1]].contains(&EMPTY) {
        return None;
    }
    let (mut x0, mut y0, mut x1, mut y1) = (W, H, 0usize, 0usize);
    for r in 0..H {
        let row = &px[r * W..(r + 1) * W];
        let Some(a) = row.iter().position(|&v| v != EMPTY) else { continue };
        let b = W - row.iter().rev().position(|&v| v != EMPTY).unwrap_or(0);
        y0 = y0.min(r);
        y1 = r + 1;
        x0 = x0.min(a);
        x1 = x1.max(b);
    }
    if y1 == 0 || (x1 - x0 == W && y1 - y0 == H) {
        return None;
    }
    Some((x0, y0, x1 - x0, y1 - y0))
}

/// byte RGB565 THE of the rectangle (same order of the table offline)
pub fn crop_bytes(px: &[u16], r: (usize, usize, usize, usize)) -> Vec<u8> {
    let (x, y, w, h) = r;
    let mut o = Vec::with_capacity(w * h * 2);
    for row in y..y + h {
        for v in &px[row * W + x..row * W + x + w] {
            o.extend_from_slice(&v.to_le_bytes());
        }
    }
    o
}

/// Recognition result for a 640x480 upload: table entry and partial-movie position in 640px space.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit {
    pub e: Entry,
    pub x: i32,
    pub y: i32,
    /// MD5 of the crop (partial) or full frame.
    pub key: String,
}

/// `md5_full` = MD5 of the 614,400 bytes; `md5` = project MD5 function.
pub fn recognise(t: &SnmTable, px: &[u16], md5_full: &str, md5: impl Fn(&[u8]) -> String) -> Option<Hit> {
    recognise_ctx(t, px, md5_full, md5, &Ctx::default())
}

/// as `recognise`, with the context for repeated md5.
pub fn recognise_ctx(t: &SnmTable, px: &[u16], md5_full: &str, md5: impl Fn(&[u8]) -> String, ctx: &Ctx) -> Option<Hit> {
    if let Some(e) = t.pick(md5_full, true, ctx) {
        return Some(Hit { e, x: 0, y: 0, key: md5_full.to_string() });
    }
    let r = crop_rect(px)?;
    let m = md5(&crop_bytes(px, r));
    let e = t.pick(&m, false, ctx)?;
    if e.cw as usize != r.2 || e.ch as usize != r.3 {
        return None;
    }
    Some(Hit { e: e.clone(), x: r.0 as i32 - e.dx as i32, y: r.1 as i32 - e.dy as i32, key: m })
}

/// Color of the layer empty in BGRA8 (replica of the bit, as the conversion 565 -> 888 of the driver): R 247, G 28, B 132.
pub fn empty_bgra() -> [u8; 4] {
    let v = EMPTY as u32;
    let (r, g, b) = ((v >> 11) & 31, (v >> 5) & 63, v & 31);
    [((b << 3) | (b >> 2)) as u8, ((g << 2) | (g >> 4)) as u8, ((r << 3) | (r >> 2)) as u8, 255]
}

/// Validates HD video scale `(fw x fh)` against its 640px size `(w x h)`: integer scale in SCALE_MIN..=SCALE_MAX,
/// equal in width and height. Returns None if mismatched (falls back to 640px).
pub fn scale_of(fw: u32, fh: u32, w: u32, h: u32) -> Option<u32> {
    if w == 0 || h == 0 || fw % w != 0 {
        return None;
    }
    let s = fw / w;
    (s >= SCALE_MIN && s <= SCALE_MAX && fh == h * s).then_some(s)
}

/// Returns `(ahead, behind)` decode buffer policy based on frame byte size.
/// 4x 2560x1920 (18.75 MiB) -> (2, 1); up to 1920x1440 -> (4, 2).
pub fn buffer_policy(frame_bytes: usize) -> (u32, u32) {
    if frame_bytes > BIG_FRAME_BYTES {
        (2, 1)
    } else {
        (4, 2)
    }
}

/// Below this free virtual address space (MB), memory guard sheds caches (stale PNGs, extra HD backgrounds).
pub const MEM_SHED_FREE_MB: u64 = 560;
/// Below this threshold (or largest contiguous block < MEM_CRIT_LARGEST_MB with a large video open), memory is critical:
/// all caches are cleared and the active movie falls back to 640x480 (a 4x frame needs 18.75 MiB contiguous).
pub const MEM_CRIT_FREE_MB: u64 = 350;
pub const MEM_CRIT_LARGEST_MB: u64 = 40;
/// (stutter at the lighthouse): memory guard every 2 s (was 1 s); OUT OF MEMORY and critical levels unchanged
pub const MEM_GUARD_MS: u64 = 2000;
/// line mem: (with snapshot of the thread) every 10 s also with the video large (was every 1 s with the video large)
pub fn mem_line_ms(_big_video: bool) -> u64 {
    10_000
}
/// Max wait for an HD frame not yet decoded: 150 ms for the first frame of a movie, 45 ms normally,
/// dropping to SNM_WAIT_AGAIN_MS after consecutive misses so stalled frames do not stall the render loop.
/// When a previous HD frame can be held, wait is 0.
pub const SNM_WAIT_AGAIN_MS: u64 = 4;
pub fn frame_wait_ms(hold_ok: bool, frame: u32, miss_run: u32) -> u64 {
    if hold_ok {
        0
    } else if miss_run > 0 {
        SNM_WAIT_AGAIN_MS
    } else if frame == 0 {
        150
    } else {
        45
    }
}
/// Rate-limits movie MD5 log lines: first 30 per video, then 1 every 100.
pub fn md5_line_due(k: u32) -> bool {
    k <= 30 || k % 100 == 0
}
/// Memory pressure level: 0 = ok, 1 = low (shed caches), 2 = critical.
pub fn mem_level(free_mb: u64, largest_mb: u64, big_video: bool) -> u8 {
    if free_mb < MEM_CRIT_FREE_MB || (big_video && largest_mb < MEM_CRIT_LARGEST_MB) {
        2
    } else if free_mb < MEM_SHED_FREE_MB {
        1
    } else {
        0
    }
}

/// new HD attempt for a movie suspended for low memory: only after >= 1000 ms from the suspension,
/// Allows retrying HD upgrade at memory level 0 (>= 560 MB free, largest block >= 40 MB), at most 2 retries per movie.
pub const RETRY_AFTER_MS: u64 = 1000;
pub const RETRY_MAX: u32 = 2;
pub fn retry_hd(since_ms: u64, retries: u32, free_mb: u64, largest_mb: u64) -> bool {
    since_ms >= RETRY_AFTER_MS && retries < RETRY_MAX && mem_level(free_mb, largest_mb, true) == 0
}

/// Max frames held by decoder (`retain` keeps `want-behind..=want+ahead+1`, plus one in flight).
pub fn max_frames(ahead: u32, behind: u32) -> u32 {
    ahead + behind + 2
}

/// Texture HD (640*s x 480*s) BGRA for a movie small: layer empty + frame HD (fw x fh, BGRA from top) a (x*s, y*s).
/// Returns true if all pixels in a 640x480 frame are the 0xF0F0 transparency color key.
pub fn is_empty_f0f0_layer(px: &[u16]) -> bool {
    px.len() == W * H && px.iter().all(|&v| v == EMPTY)
}

/// Allows dumping unknown frames to `RetrOrbis\grim\dumps\snm\` only for the currently open movie.
/// Skips empty 0xF0F0 layers and non-movie textures.
/// `film_tex` is the texture on which we already recognised an HD frame of the open movie.
pub fn dump_unknown_ok(tex: u32, px: &[u16], film_tex: Option<u32>) -> bool {
    px.len() == W * H && !is_empty_f0f0_layer(px) && film_tex == Some(tex)
}

/// Preload action for a video: if another video is active, close it before starting.
/// previous one must be closed and its buffers freed before opening a new one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Switch {
    /// Same video already decoding: just update requested frame.
    Same,
    /// no decoder open: starts immediately
    StartFresh,
    /// Different video active: close and wait, then start.
    StopThenStart,
}

pub fn switch_action(current: Option<&str>, next: &str) -> Switch {
    match current {
        Some(c) if c == next => Switch::Same,
        Some(_) => Switch::StopThenStart,
        None => Switch::StartFresh,
    }
}

pub fn compose_partial(frame: &[u8], fw: u32, fh: u32, x: i32, y: i32, s: u32) -> Vec<u8> {
    let s = s as i32;
    let (ow, oh) = (W as i32 * s, H as i32 * s);
    let c = empty_bgra();
    let mut out = Vec::with_capacity((ow * oh * 4) as usize);
    for _ in 0..ow * oh {
        out.extend_from_slice(&c);
    }
    let (ox, oy) = (x * s, y * s);
    for r in 0..fh as i32 {
        let ty = oy + r;
        if ty < 0 || ty >= oh {
            continue;
        }
        let x0 = ox.max(0);
        let x1 = (ox + fw as i32).min(ow);
        if x1 <= x0 {
            continue;
        }
        let src = ((r * fw as i32 + (x0 - ox)) * 4) as usize;
        let dst = ((ty * ow + x0) * 4) as usize;
        let n = ((x1 - x0) * 4) as usize;
        out[dst..dst + n].copy_from_slice(&frame[src..src + n]);
        for p in (dst..dst + n).step_by(4) {
            out[p + 3] = 255;
        }
    }
    out
}

/// Frame index from a presentation timestamp in 100-ns units (15 fps).
pub fn frame_of_time(hns: i64, fps: u32) -> u32 {
    if hns <= 0 {
        return 0;
    }
    ((hns as i128 * fps as i128 + 5_000_000) / 10_000_000) as u32
}

/// Start timestamp (100-ns units) for frame `k`.
pub fn time_of_frame(k: u32, fps: u32) -> i64 {
    (k as i64 * 10_000_000) / fps as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log_and_mem_cadence() {
        assert_eq!(MEM_GUARD_MS, 2000);
        assert_eq!(mem_line_ms(true), 10_000);
        assert_eq!(mem_line_ms(false), 10_000);
        let shown = (1..=1000u32).filter(|k| md5_line_due(*k)).count();
        assert_eq!(shown, 30 + 10, "first 30 + 1 every 100 (100, 200 .. 1000)");
        assert!(md5_line_due(1) && md5_line_due(30) && !md5_line_due(31) && !md5_line_due(99) && md5_line_due(100));
    }

    /// no more 45 ms at every frame of a burst of frames not ready; first attempt as before
    #[test]
    fn frame_wait() {
        assert_eq!(frame_wait_ms(true, 7, 3), 0);
        assert_eq!(frame_wait_ms(false, 0, 0), 150);
        assert_eq!(frame_wait_ms(false, 12, 0), 45);
        assert_eq!(frame_wait_ms(false, 13, 1), SNM_WAIT_AGAIN_MS);
        assert_eq!(frame_wait_ms(false, 0, 2), SNM_WAIT_AGAIN_MS);
        let burst: u64 = (0..8).map(|k| frame_wait_ms(false, 12 + k, k)).sum();
        assert!(burst <= 45 + 7 * 4, "burst of 8 misses: {} ms wait (was 360)", burst);
    }
    fn md5(b: &[u8]) -> String {
        crate::md5_of(b)
    }
    #[test]
    fn crop_and_recognise_partial_anywhere() {
        // 4x3 movie with a 0xF0F0 border in column 0 (crop starts at dx=1).
        let f: Vec<u16> = vec![EMPTY, 1, 2, 3, EMPTY, 4, 5, 6, EMPTY, 7, 8, 9];
        let mut canvas = vec![EMPTY; W * H];
        for (k, (px, py)) in [(100usize, 50usize), (0, 1), (636, 477)].iter().enumerate() {
            canvas.iter_mut().for_each(|v| *v = EMPTY);
            for r in 0..3 {
                for c in 0..4 {
                    canvas[(py + r) * W + px + c] = f[r * 4 + c];
                }
            }
            let rect = crop_rect(&canvas).unwrap();
            assert_eq!(rect, (px + 1, *py, 3, 3), "caso {k}");
            let cm = md5(&crop_bytes(&canvas, rect));
            let t = SnmTable::parse(&format!("md5\ttipo\tvideo\tfotogramma\tdx\tdy\tcw\tch\tw640\th640\n{cm}\tritaglio_F0F0\tga_in.mp4\t7\t1\t0\t3\t3\t4\t3\n"));
            let full = md5(&canvas.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>());
            let h = recognise(&t, &canvas, &full, md5).unwrap();
            assert_eq!((h.e.frame, h.x, h.y), (7, *px as i32, *py as i32));
        }
        // movie without an empty edge placed exactly at (0,0) (top left corner full): found the same
        let mut c0 = vec![EMPTY; W * H];
        for r in 0..3 {
            for c in 0..4 {
                c0[r * W + c] = 10 + (r * 4 + c) as u16;
            }
        }
        assert_eq!(crop_rect(&c0), Some((0, 0, 4, 3)));
        // all empty / no angle empty: nothing
        assert!(crop_rect(&vec![EMPTY; W * H]).is_none());
        let mut c = vec![1u16; W * H];
        c[1000] = EMPTY;
        assert!(crop_rect(&c).is_none());
        let mut c = vec![EMPTY; W * H];
        c[0] = 1;
        c[W * H - 1] = 1;
        assert!(crop_rect(&c).is_none());
    }
    #[test]
    fn table_and_full() {
        let t = SnmTable::parse("md5\ttipo\n# x\ncaf9ddf6c62ebc4647c9413be10baf90\tintero\tga_limo2.mp4\t0\t0\t0\t640\t480\t640\t480\ncaf9ddf6c62ebc4647c9413be10baf90\tintero\tga_limo2.mp4\t5\t0\t0\t640\t480\t640\t480\nbad\tintero\tx.mp4\t0\t0\t0\t1\t1\t640\t480\n0123456789abcdef0123456789abcdef\tintero\tz.mp4\t0\t0\t0\t10\t10\t100\t100\n");
        assert_eq!(t.len(), 1);
        assert_eq!(t.rows, 2);
        assert_eq!(t.videos["ga_limo2.mp4"], 6);
        assert_eq!(t.by_md5["caf9ddf6c62ebc4647c9413be10baf90"].frame, 0, "first row wins");
        assert_eq!(t.video_for_snm("GA_LIMO2.SNM").as_deref(), Some("ga_limo2.mp4"));
        assert!(t.video_for_snm("eleup.snm").is_none());
        let px = vec![0u16; W * H];
        let h = recognise(&t, &px, "caf9ddf6c62ebc4647c9413be10baf90", md5).unwrap();
        assert!(h.e.full);
    }
    #[test]
    fn compose_and_time() {
        assert_eq!(empty_bgra(), [132, 28, 247, 255]);
        let fr = vec![9u8; 6 * 3 * 4];
        let o = compose_partial(&fr, 6, 3, 1, 2, 3);
        assert_eq!(o.len(), 1920 * 1440 * 4);
        let at = |x: usize, y: usize| &o[(y * 1920 + x) * 4..(y * 1920 + x) * 4 + 4];
        assert_eq!(at(3, 6), &[9, 9, 9, 255]);
        assert_eq!(at(8, 8), &[9, 9, 9, 255]);
        assert_eq!(at(9, 6), &[132, 28, 247, 255]);
        assert_eq!(at(2, 6), &[132, 28, 247, 255]);
        // outside the edge: cropped without panic
        let _ = compose_partial(&fr, 6, 3, 638, 479, 3);
        let _ = compose_partial(&fr, 6, 3, -5, -5, 3);
        // Same composite at 4x (2560x1920).
        let o4 = compose_partial(&fr, 6, 3, 1, 2, 4);
        assert_eq!(o4.len(), 2560 * 1920 * 4);
        let at4 = |x: usize, y: usize| &o4[(y * 2560 + x) * 4..(y * 2560 + x) * 4 + 4];
        assert_eq!(at4(4, 8), &[9, 9, 9, 255]);
        assert_eq!(at4(9, 10), &[9, 9, 9, 255]);
        assert_eq!(at4(10, 8), &[132, 28, 247, 255]);
        assert_eq!(at4(3, 8), &[132, 28, 247, 255]);
        let _ = compose_partial(&fr, 6, 3, 638, 479, 4);
        for k in [0u32, 1, 14, 15, 33, 111] {
            assert_eq!(frame_of_time(time_of_frame(k, 15), 15), k);
            assert_eq!(frame_of_time(time_of_frame(k, 15) + 20_000, 15), k);
        }
    }
    #[test]
    fn scale_per_video() {
        // Full and partial 3x/4x scales coexist; non-integer or mismatched scales return None (640px fallback).
        assert_eq!(scale_of(1920, 1440, 640, 480), Some(3));
        assert_eq!(scale_of(2560, 1920, 640, 480), Some(4));
        assert_eq!(scale_of(832, 768, 208, 192), Some(4));
        assert_eq!(scale_of(624, 576, 208, 192), Some(3));
        assert_eq!(scale_of(2560, 1440, 640, 480), None);
        assert_eq!(scale_of(2000, 1500, 640, 480), None);
        assert_eq!(scale_of(640, 480, 640, 480), None);
        assert_eq!(scale_of(3200, 2400, 640, 480), None);
        assert_eq!(scale_of(10, 10, 0, 0), None);
        let t = SnmTable::parse("0123456789abcdef0123456789abcdef\tritaglio_F0F0\tsafecrak.mp4\t0\t1\t2\t300\t370\t312\t376\n");
        assert_eq!(t.dims["safecrak.mp4"], (312, 376));
    }
    #[test]
    fn repeated_md5_follow_last_shown() {
        // same md5 as #2, #9 and #20 of the same video and in another video (as ev / ev_up)
        let m = "a3ade15cff97beb582f770c5ed25d8c6";
        let row = |v: &str, k: u32| format!("{m}\tritaglio_F0F0\t{v}\t{k}\t0\t0\t160\t128\t160\t128\n");
        let t = SnmTable::parse(&format!("{}{}{}{}", row("ev.mp4", 1), row("ev_up.mp4", 9), row("ev_up.mp4", 2), row("ev_up.mp4", 20)));
        assert_eq!(t.dups[m].len(), 4);
        let none = Ctx::default();
        assert_eq!(t.pick(m, false, &none).map(|e| (e.video, e.frame)), Some(("ev.mp4".into(), 1)), "no context: first row");
        assert!(t.pick(m, true, &none).is_none(), "different kind");
        let c = |open: Option<&str>, last: Option<(&str, u32)>| Ctx { open_video: open.map(|s| s.to_string()), last: last.map(|(v, k)| (v.to_string(), k)) };
        let p = |x: Ctx| t.pick(m, false, &x).map(|e| (e.video, e.frame)).unwrap();
        assert_eq!(p(c(Some("ev_up.mp4"), None)), ("ev_up.mp4".into(), 2));
        assert_eq!(p(c(Some("ev_up.mp4"), Some(("ev_up.mp4", 5)))), ("ev_up.mp4".into(), 9), "first row >= last shown");
        assert_eq!(p(c(Some("ev_up.mp4"), Some(("ev_up.mp4", 9)))), ("ev_up.mp4".into(), 9));
        assert_eq!(p(c(Some("ev_up.mp4"), Some(("ev_up.mp4", 10)))), ("ev_up.mp4".into(), 20));
        assert_eq!(p(c(Some("ev_up.mp4"), Some(("ev_up.mp4", 21)))), ("ev_up.mp4".into(), 2), "past end: wrap to lowest");
        assert_eq!(p(c(Some("ev_up.mp4"), Some(("ev.mp4", 30)))), ("ev_up.mp4".into(), 2), "last shown from another video ignored");
        assert_eq!(p(c(None, Some(("ev_up.mp4", 15)))), ("ev_up.mp4".into(), 20), "no open .snm: use last shown video");
        assert_eq!(p(c(Some("ev.mp4"), Some(("ev_up.mp4", 15)))), ("ev.mp4".into(), 1), "open .snm takes priority");
        assert_eq!(p(c(Some("other.mp4"), None)), ("ev.mp4".into(), 1));
        // recognise_ctx on cropped frame.
        let mut canvas = vec![EMPTY; W * H];
        canvas[10 * W + 10] = 1;
        let r = crop_rect(&canvas).unwrap();
        let cm = md5(&crop_bytes(&canvas, r));
        let t2 = SnmTable::parse(&format!("{cm}\tritaglio_F0F0\tev_up.mp4\t3\t0\t0\t1\t1\t160\t128\n{cm}\tritaglio_F0F0\tev_up.mp4\t7\t0\t0\t1\t1\t160\t128\n"));
        let full = md5(&canvas.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>());
        assert_eq!(recognise(&t2, &canvas, &full, md5).unwrap().e.frame, 3);
        assert_eq!(recognise_ctx(&t2, &canvas, &full, md5, &c(Some("ev_up.mp4"), Some(("ev_up.mp4", 4)))).unwrap().e.frame, 7);
    }
    #[test]
    fn mem_levels() {
        // 741 MB free / 131 MB largest block = ok; 245 MB / 18 MB block = critical.
        assert_eq!(mem_level(741, 131, true), 0);
        assert_eq!(mem_level(733, 131, true), 0);
        assert_eq!(mem_level(540, 120, true), 1);
        assert_eq!(mem_level(345, 120, true), 2);
        assert_eq!(mem_level(245, 18, true), 2);
        assert_eq!(mem_level(600, 18, true), 2, "large video requires 18.75 MiB contiguous block");
        assert_eq!(mem_level(600, 18, false), 0, "without large video, small block is not critical");
        assert_eq!(mem_level(1000, 169, false), 0);
        assert_eq!(mem_level(826, 150, false), 0);
        assert!(MEM_CRIT_FREE_MB < MEM_SHED_FREE_MB);
        assert!((MEM_CRIT_LARGEST_MB as usize) << 20 > 2 * 2560 * 1920 * 4, "critical block exceeds two 4x frames");
    }
    #[test]
    fn memory_cap_at_4x() {
        // 4x uses a short buffer keeping worst-case retain under 128 MiB.
        let b4 = 2560 * 1920 * 4;
        let b3 = 1920 * 1440 * 4;
        assert_eq!(buffer_policy(b4), (2, 1), "2 ahead, 1 behind at 4x");
        assert_eq!(buffer_policy(b3), (4, 2), "3x come la 0.14");
        assert_eq!(buffer_policy(832 * 768 * 4), (4, 2));
        let (a, k) = buffer_policy(b4);
        assert_eq!(a + k + 1, 4, "4 frames in steady state (75 MiB)");
        assert!(max_frames(a, k) as usize * b4 <= 94 << 20, "at most 94 MiB in frame map");
        assert!(max_frames(a, k) as usize * b4 <= FRAMES_CAP_BYTES, "4x: {} MiB", max_frames(a, k) as usize * b4 >> 20);
        let (a3, k3) = buffer_policy(b3);
        assert!(max_frames(a3, k3) as usize * b3 <= FRAMES_CAP_BYTES);
        // Legacy constants at 4x would exceed the cap (8 x 18.75 MiB = 150 MiB).
        assert!(max_frames(4, 2) as usize * b4 > FRAMES_CAP_BYTES);
    }
    #[test]
    fn dump_only_open_film_texture() {
        // Cap of 48 applies to open movie frames, never empty layers or other textures.
        let empty = vec![EMPTY; W * H];
        let mut frame = vec![EMPTY; W * H];
        frame[100] = 0x1234;
        assert!(is_empty_f0f0_layer(&empty));
        assert!(!is_empty_f0f0_layer(&frame));
        assert!(!is_empty_f0f0_layer(&empty[..10]), "buffer corto");
        assert!(!dump_unknown_ok(27, &empty, Some(27)), "empty 0xF0F0 layer");
        assert!(!dump_unknown_ok(15, &frame, Some(27)), "non-movie texture (tex 15 vs 27)");
        assert!(!dump_unknown_ok(27, &frame, None), "movie without recognized texture yet");
        assert!(dump_unknown_ok(27, &frame, Some(27)), "frame of open movie");
        assert!(!dump_unknown_ok(27, &frame[..10], Some(27)), "non 640x480");
    }
    #[test]
    fn close_previous_decoder_before_next() {
        // Two videos never coexist concurrently (prevents 32-bit VA fragmentation).
        assert_eq!(switch_action(None, "ga_limo1.mp4"), Switch::StartFresh);
        assert_eq!(switch_action(Some("ga_limo1.mp4"), "ga_limo1.mp4"), Switch::Same);
        assert_eq!(switch_action(Some("ga_limo1.mp4"), "ga_limo2.mp4"), Switch::StopThenStart);
        assert_eq!(switch_action(Some("ga_out.mp4"), "ga_in.mp4"), Switch::StopThenStart);
    }

    /// Verifies memory thresholds 560/350/40, >= 1000 ms cooldown, and max 2 retries.
    #[test]
    fn retry_hd_rules() {
        assert_eq!((MEM_SHED_FREE_MB, MEM_CRIT_FREE_MB, MEM_CRIT_LARGEST_MB), (560, 350, 40));
        assert!(retry_hd(1000, 0, 560, 40));
        assert!(retry_hd(5000, 1, 900, 300));
        assert!(!retry_hd(999, 0, 900, 300), "too soon");
        assert!(!retry_hd(5000, 2, 900, 300), "already 2 retries");
        assert!(!retry_hd(5000, 0, 559, 300), "memory level 1");
        assert!(!retry_hd(5000, 0, 900, 39), "largest block < 40 MB");
        assert!(!retry_hd(5000, 0, 300, 300), "critical");
    }

    /// 32-bit RAM budget check for 4x HD video (2560x1920 RGBA = 18.75 MB/frame).
    #[test]
    fn ram32_limo_budget() {
        let per = (W * 4) * (H * 4) * 4;
        assert_eq!(per, 19_660_800);
        let window = FRAMES_CAP_BYTES / per;
        assert!((4..=8).contains(&window), "decoded frame window: {}", window);
        let peak = FRAMES_CAP_BYTES + 2 * per;
        assert!(peak < 200 << 20, "picco {} MB", peak >> 20);
        assert!(MEM_CRIT_FREE_MB * (1 << 20) > 17 * per as u64 && MEM_CRIT_LARGEST_MB * (1 << 20) > 2 * per as u64);
        assert!(MEM_SHED_FREE_MB > MEM_CRIT_FREE_MB);
    }
}

// ---- video decoder seek ----
// Beacon playback pacing: engine requests ~20 fps while decoder averages ~23 fps (43.5 ms mean,
// 121 ms max) with 2 ahead. When behind by 1-4 frames, seeking only past next+2*ahead caused
// it made the decoder decode in order also the frames already passed: it never recovered, the texture stayed on the HD frame
// stalls on GOP-15 videos; with all-keyframe MP4s, immediate seek eliminates stalls.
// On GOP-15 streams, seeking cost up to 14 frames, hence the conservative rule for non-all-sync files.
/// Target frame to seek to before decoding (None = continue sequentially, normal fast path).
/// `next` = next frame decoder would read; `want` = engine request; `have` = already cached.
/// Behind (want + 1 < next): seek to want, as before. Ahead with an all-keyframe video (fast): as soon as the decoder is
/// behind (want > next) jumps straight to want (the seek costs about one frame). Ahead without fast: only beyond
/// next + 2*ahead, as before (a seek in a long GOP costs many frames).
pub fn seek_target(want: u32, next: u32, have: bool, ahead: u32, fast: bool) -> Option<u32> {
    if have {
        return None;
    }
    if want + 1 < next {
        return Some(want);
    }
    let limit = if fast { next } else { next + 2 * ahead };
    if want > limit {
        Some(want)
    } else {
        None
    }
}
/// Rate-limits seek log lines: first 20, then 1 every 100.
pub fn seek_line_due(n: u32) -> bool {
    n <= 20 || n % 100 == 0
}
fn be32(b: &[u8], o: usize) -> Option<u32> {
    b.get(o..o + 4).map(|x| u32::from_be_bytes([x[0], x[1], x[2], x[3]]))
}
/// Iterates child boxes of an MP4 container: `(fourcc, payload)`.
fn mp4_boxes(b: &[u8]) -> Vec<([u8; 4], &[u8])> {
    let mut v = Vec::new();
    let mut o = 0usize;
    while o + 8 <= b.len() {
        let Some(sz) = be32(b, o) else { break };
        let t = [b[o + 4], b[o + 5], b[o + 6], b[o + 7]];
        let (hdr, size) = match sz {
            1 => match b.get(o + 8..o + 16) {
                Some(x) => (16usize, u64::from_be_bytes([x[0], x[1], x[2], x[3], x[4], x[5], x[6], x[7]]) as usize),
                None => break,
            },
            0 => (8usize, b.len() - o),
            s => (8usize, s as usize),
        };
        if size < hdr || o + size > b.len() {
            break;
        }
        v.push((t, &b[o + hdr..o + size]));
        o += size;
    }
    v
}
fn mp4_child<'a>(b: &'a [u8], t: &[u8; 4]) -> Option<&'a [u8]> {
    mp4_boxes(b).into_iter().find(|(k, _)| k == t).map(|(_, c)| c)
}
/// Returns `(sample_count, sync_sample_count)` of the first video track from `moov`. Missing `stss` = all keyframes.
pub fn moov_sync_info(moov: &[u8]) -> Option<(u32, u32)> {
    for (t, trak) in mp4_boxes(moov) {
        if &t != b"trak" {
            continue;
        }
        let Some(mdia) = mp4_child(trak, b"mdia") else { continue };
        let Some(hdlr) = mp4_child(mdia, b"hdlr") else { continue };
        if hdlr.get(8..12) != Some(&b"vide"[..]) {
            continue;
        }
        let stbl = mp4_child(mp4_child(mdia, b"minf")?, b"stbl")?;
        let n = be32(mp4_child(stbl, b"stsz")?, 8)?;
        let s = match mp4_child(stbl, b"stss") {
            Some(x) => be32(x, 4)?,
            None => n,
        };
        return Some((n, s));
    }
    None
}
/// As moov_sync_info but from the file: reads only the headers of the top-level boxes and the moov (never the mdat).
pub fn mp4_sync_info_file(path: &str) -> Option<(u32, u32)> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    let mut o = 0u64;
    for _ in 0..64 {
        if o + 8 > len {
            break;
        }
        f.seek(SeekFrom::Start(o)).ok()?;
        let mut h = [0u8; 16];
        f.read_exact(&mut h[..8]).ok()?;
        let sz = u32::from_be_bytes([h[0], h[1], h[2], h[3]]) as u64;
        let (hdr, size) = match sz {
            1 => {
                f.read_exact(&mut h[8..16]).ok()?;
                (16u64, u64::from_be_bytes([h[8], h[9], h[10], h[11], h[12], h[13], h[14], h[15]]))
            }
            0 => (8u64, len - o),
            s => (8u64, s),
        };
        if size < hdr || o + size > len {
            break;
        }
        if &h[4..8] == b"moov" {
            if size - hdr > 16 << 20 {
                return None;
            }
            let mut b = vec![0u8; (size - hdr) as usize];
            f.read_exact(&mut b).ok()?;
            return moov_sync_info(&b);
        }
        o += size;
    }
    None
}
/// Returns true if all samples are sync keyframes (instant random seek).
pub fn all_sync(info: Option<(u32, u32)>) -> bool {
    matches!(info, Some((n, s)) if n > 0 && s >= n)
}

#[cfg(test)]
mod hd_video_tests {
    use super::*;
    fn bx(t: &[u8; 4], c: &[u8]) -> Vec<u8> {
        let mut v = ((c.len() + 8) as u32).to_be_bytes().to_vec();
        v.extend_from_slice(t);
        v.extend_from_slice(c);
        v
    }
    fn moov(n: u32, stss: Option<u32>, handler: &[u8; 4]) -> Vec<u8> {
        let mut hd = vec![0u8; 8];
        hd.extend_from_slice(handler);
        hd.extend_from_slice(&[0u8; 12]);
        let mut stsz = vec![0u8; 8];
        stsz.extend_from_slice(&n.to_be_bytes());
        let mut stbl = bx(b"stsd", &[0u8; 8]);
        stbl.extend(bx(b"stsz", &stsz));
        if let Some(s) = stss {
            let mut c = vec![0u8; 4];
            c.extend_from_slice(&s.to_be_bytes());
            for k in 0..s {
                c.extend_from_slice(&(k * 15 + 1).to_be_bytes());
            }
            stbl.extend(bx(b"stss", &c));
        }
        let minf = bx(b"minf", &bx(b"stbl", &stbl));
        let mut mdia = bx(b"mdhd", &[0u8; 24]);
        mdia.extend(bx(b"hdlr", &hd));
        mdia.extend(minf);
        let mut m = bx(b"mvhd", &[0u8; 100]);
        m.extend(bx(b"trak", &bx(b"mdia", &mdia)));
        m
    }
    #[test]
    fn seek_rules() {
        // Fast path: decoder ahead or caught up = no seek, with or without fast seek.
        for fast in [false, true] {
            assert_eq!(seek_target(10, 10, false, 2, fast), None);
            assert_eq!(seek_target(10, 12, true, 2, fast), None);
            assert_eq!(seek_target(10, 11, false, 2, fast), None);
            assert_eq!(seek_target(30, 5, true, 2, fast), None, "already in memory");
            assert_eq!(seek_target(1, 29, false, 2, fast), Some(1), "backward: always seek");
            assert_eq!(seek_target(0, 48, false, 2, fast), Some(0));
        }
        // Playtest case: decoder at 19, engine requests 23.
        assert_eq!(seek_target(23, 19, false, 2, false), None, "non-fast: decode 19..22 sequentially");
        assert_eq!(seek_target(23, 19, false, 2, true), Some(23), "all-keyframe: jump directly to 23");
        assert_eq!(seek_target(20, 19, false, 2, true), Some(20));
        assert_eq!(seek_target(24, 19, false, 2, false), Some(24), "large jump: seek even without fast");
        assert!(seek_line_due(1) && seek_line_due(20) && !seek_line_due(21) && seek_line_due(200));
    }
    #[test]
    fn moov_sync_parse() {
        assert_eq!(moov_sync_info(&moov(49, Some(4), b"vide")), Some((49, 4)));
        assert_eq!(moov_sync_info(&moov(49, None, b"vide")), Some((49, 49)));
        assert_eq!(moov_sync_info(&moov(49, None, b"soun")), None);
        assert_eq!(moov_sync_info(&[0, 0, 0, 99, b'x', b'y']), None);
        assert!(all_sync(Some((49, 49))) && !all_sync(Some((49, 4))) && !all_sync(None) && !all_sync(Some((0, 0))));
    }
    #[test]
    fn mp4_files_real_if_present() {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
        let old = format!("{root}/ref-internal/step14/video4x/lxws.mp4");
        let new = format!("{root}/tmp/video/snmhd_lxws.mp4");
        if std::path::Path::new(&old).exists() {
            assert_eq!(mp4_sync_info_file(&old), Some((49, 4)), "old lxws.mp4: GOP 15 (4 keyframes of 49)");
        } else {
            eprintln!("SKIP: lxws.mp4 (old build) missing");
        }
        if std::path::Path::new(&new).exists() {
            let i = mp4_sync_info_file(&new);
            assert!(all_sync(i) && i.map(|x| x.0) == Some(49), "all-I lxws.mp4: all 49 frames keyframes ({i:?})");
        } else {
            eprintln!("SKIP: lxws.mp4 (new build) missing");
        }
        assert_eq!(mp4_sync_info_file("/no/such/file.mp4"), None);
    }
    /// Beacon simulation: 20 fps engine over 49-frame loop, 36 ms decode (121 ms every 10, 300 ms every 60),
    /// 2 ahead; instant seek costs 1 frame vs GOP-15 decoding from prior keyframe.
    fn sim(fast: bool, gop: u32) -> (u32, u32) {
        let (n, ahead) = (49u32, 2u32);
        let (mut next, mut busy, mut pending, mut decoded) = (0u32, 0u64, None::<u32>, 0u32);
        let mut have: std::collections::BTreeSet<u32> = Default::default();
        let (mut miss, mut streak, mut worst) = (0u32, 0u32, 0u32);
        let cost = |k: &mut u32| -> u64 {
            *k += 1;
            if *k % 60 == 0 {
                300
            } else if *k % 10 == 0 {
                121
            } else {
                36
            }
        };
        for ms in 0..20_000u64 {
            let want = (ms / 50) as u32; // absolute index (loop = want % n)
            if ms >= busy {
                if let Some(p) = pending.take() {
                    have.insert(p);
                }
                have.retain(|k| *k + 1 >= want && *k <= want + ahead + 1);
                if let Some(t) = seek_target(want, next, have.contains(&want), ahead, fast) {
                    let key = t - (t % n) % gop;
                    let frames = if fast { 1 } else { t - key + 1 };
                    let mut c = 0;
                    for _ in 0..frames {
                        c += cost(&mut decoded);
                    }
                    busy = ms + c;
                    pending = Some(t);
                    next = t + 1;
                } else if next <= want + ahead {
                    busy = ms + cost(&mut decoded);
                    pending = Some(next);
                    next += 1;
                }
            }
            if ms % 50 == 49 {
                if have.contains(&want) || (pending == Some(want) && ms >= busy) {
                    streak = 0;
                } else {
                    miss += 1;
                    streak += 1;
                    worst = worst.max(streak);
                }
            }
        }
        (miss, worst)
    }
    #[test]
    fn lighthouse_simulation_fast_seek_recovers() {
        let (m_old, w_old) = sim(false, 15);
        let (m_new, w_new) = sim(true, 1);
        eprintln!("lighthouse sim 20 s (400 reqs): before {m_old} misses (max streak {w_old}), with instant seek {m_new} (max streak {w_new})");
        assert!(m_new < m_old && w_new < w_old, "before {m_old}/{w_old}, after {m_new}/{w_new}");
    }
}
