// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
//! probe of the
//! automatic teleport and tour of the 259 backgrounds, for our own use only. With `teleport_probe = true` (default false, only in the probe/tour pack toml)
//! the Debug category of F10 shows the mini probe, the fixed destinations and the tour; every command is executed
//! Invoked from `SDL_PollEvent` (game main thread, between frames) via `lua_dostring` in Lua.dll (Lua 3.1),
//! using chunks built exclusively from fixed tables (`tour_list.rs`): no free-form text ever reaches Lua.
//! Runs inside `start_script(...)` following the game's `switch_to_set_from_user()` (`_sets.lua`) and setup
//! (Lua key or calibrated index) with the cameraman off and checked with `GetCurrentSetup`. The result is read from the
//! Writes result to Lua global `retrorbis_tp_status` tagged with command sequence number. Never touches save files.

use crate::tour_list::{Bg, BGS};

/// fixed F10 destination: background (in BGS) and why it is in the list
pub struct Dest {
    pub stem: &'static str,
    pub why: &'static str,
}

/// Curated debug probe destinations (first 7 = mini-probe, followed by additional diagnostic targets).
pub const DESTS: &[Dest] = &[
    Dest { stem: "ly_3_chaws", why: "mini probe" },
    Dest { stem: "td_3_mnycu", why: "mini probe" },
    Dest { stem: "hh_4_gtc", why: "mini probe" },
    Dest { stem: "ev_0_elvms", why: "mini probe" },
    Dest { stem: "ha_2_intls", why: "mini probe" },
    Dest { stem: "ga_0_elerv", why: "mini probe" },
    Dest { stem: "ha_0_elvos", why: "mini probe" },
    Dest { stem: "mo_0_ddtws", why: "pilota 1 (tubo occl)" },
    Dest { stem: "rp_0_rmpws", why: "hard, no Z" },
    Dest { stem: "ga_3_rckha", why: "difficile" },
    Dest { stem: "hh_0_estla", why: "difficile" },
    Dest { stem: "ac_0_cnvws", why: "difficile" },
    Dest { stem: "fo_1_bercu", why: "difficile" },
    Dest { stem: "me_0_carla", why: "difficile" },
];
pub const MINI_N: usize = 7;

pub fn bg_index(stem: &str) -> Option<usize> {
    BGS.iter().position(|b| b.stem == stem)
}

/// known background without Z (for the 16:9 diagnostics it looks like a menu because there is no Z draw)
pub fn is_noz(room: &str) -> bool {
    BGS.iter().any(|b| b.noz && b.stem == room)
}

/// Allows a command when a room is active and (16:9 off, or 3D scene screen, or known Z-less room).
pub fn scene_ok(room: &str, wide_on: bool, kind: u32) -> bool {
    !room.is_empty() && (!wide_on || kind == 2 || is_noz(room))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmd {
    /// Probe 0: resolve Lua.dll exports and log only (no Lua call).
    Resolve,
    /// Probe 1: verify Lua responds.
    Hello,
    /// Jump to fixed probe destination `i` (`DESTS`).
    Go(usize),
    /// Jump to tour background `i` (`BGS`).
    Bg(usize),
    /// Return to starting room (set + setup saved in Lua on first jump).
    Back,
    /// automatic tour: 0 = all, 1..4 = only that year; Resume = resume; Stop = stop
    Tour(u8),
    Resume,
    Stop,
}

pub const REQ_NONE: i32 = 0;
pub const REQ_RESOLVE: i32 = 100;
pub const REQ_HELLO: i32 = 101;
pub const REQ_BACK: i32 = 102;
/// Request codes: 200 = full tour, 201..204 = year 1..4, 205 = resume, 206 = stop.
pub const REQ_TOUR: i32 = 200;
pub const REQ_RESUME: i32 = 205;
pub const REQ_STOP: i32 = 206;
/// recovery tour (RECUPERO list, always from pos 0)
pub const REQ_RECOVER: i32 = 207;
/// number of `year` entries of the recovery list
pub const LIST_RECOVER: u8 = 5;
/// Recovery list: 13 previously tricky rooms in full-list order.
/// tester light tour (list 6, always from pos 0): year 1 rooms with new or doubtful rows,
/// the 6 year 1 backgrounds that were 640 have (warm grading). Filled offline (see README).
pub const REQ_LIGHT: i32 = 208;
/// Single background jump from F10 > Debug: `1000 + index` in `BGS` (0..258).
pub const REQ_BG: i32 = 1000;
pub const LIST_LIGHT: u8 = 6;
pub const LEGGERO_S3: &[&str] = &crate::tour_light::LEGGERO_S3;
pub const RECUPERO: &[&str] = &["bd_2_damha", "bd_3_rckws", "do_2_dorws", "lw_0_bwnws", "re_0_estla", "re_1_front", "re_2_lotws", "re_4_velcu", "re_5_mnycu", "tg_0_gtkws", "tg_1_trkla", "th_0_rftha", "th_2_stgws"];
/// at most one command every 2 s
pub const MIN_GAP_MS: u64 = 2000;
/// Maximum duration to keep polling Lua status after issuing a command.
pub const WATCH_MS: u64 = 15_000;

pub fn cmd_of(req: i32) -> Option<Cmd> {
    match req {
        REQ_RESOLVE => Some(Cmd::Resolve),
        REQ_HELLO => Some(Cmd::Hello),
        REQ_BACK => Some(Cmd::Back),
        REQ_RESUME => Some(Cmd::Resume),
        REQ_STOP => Some(Cmd::Stop),
        REQ_RECOVER => Some(Cmd::Tour(LIST_RECOVER)),
        REQ_LIGHT => Some(Cmd::Tour(LIST_LIGHT)),
        i if i >= REQ_BG && ((i - REQ_BG) as usize) < BGS.len() => Some(Cmd::Bg((i - REQ_BG) as usize)),
        i if (REQ_TOUR..=REQ_TOUR + 4).contains(&i) => Some(Cmd::Tour((i - REQ_TOUR) as u8)),
        i if i >= 1 && (i as usize) <= DESTS.len() => Some(Cmd::Go(i as usize - 1)),
        _ => None,
    }
}

/// Allowed identifiers in generated Lua chunks: `[a-z0-9_.]` only (`.set` and setup names).
pub fn ident_ok(s: &str) -> bool {
    !s.is_empty() && s.len() <= 31 && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'.')
}

/// Formats F10 panel entries (NUL-separated, double-NUL terminated) within `cap` bytes.
pub fn items(cap: usize) -> Vec<u8> {
    let mut v = Vec::new();
    for d in DESTS {
        let s = format!("{} ({})", d.stem, d.why);
        if v.len() + s.len() + 2 > cap {
            break;
        }
        v.extend_from_slice(s.as_bytes());
        v.push(0);
    }
    v.push(0);
    v
}

/// F10 > Debug destination buttons in the overlay UI language (0 = en, 1 = it). Same order as `items`.
pub fn items_lang(cap: usize, lang: u32) -> Vec<u8> {
    if lang == 1 {
        return items(cap);
    }
    let mut v = Vec::new();
    for d in DESTS {
        let why = match d.why {
            "mini-sonda" => "mini probe",
            "pilota 1 (tubo occl)" => "pilot 1 (occl tube)",
            "difficile" => "hard",
            "difficile, senza Z" => "hard, no Z",
            w => w,
        };
        let s = format!("{} ({})", d.stem, why);
        if v.len() + s.len() + 2 > cap {
            break;
        }
        v.extend_from_slice(s.as_bytes());
        v.push(0);
    }
    v.push(0);
    v
}

/// Formats all 259 backgrounds for the F10 > Debug navigator (`year\tbg\tset` NUL-separated,
/// double-NUL terminated, in `BGS` order). Returns empty if it does not fit in `cap`.
pub fn bg_items(cap: usize) -> Vec<u8> {
    let mut v = Vec::new();
    for b in BGS.iter() {
        v.extend_from_slice(format!("{}	{}	{}", b.year, b.stem, b.set).as_bytes());
        v.push(0);
    }
    v.push(0);
    if v.len() > cap { vec![0, 0] } else { v }
}

/// Navigator filter matching `retrorbis_grim_ovl.cpp`: year 0 = all; case-insensitive substring in bg or set.
pub fn bg_match(b: &Bg, year: u8, q: &str) -> bool {
    let q: String = q.chars().filter(|c| *c != ' ').collect::<String>().to_ascii_lowercase();
    (year == 0 || b.year == year) && (q.is_empty() || b.stem.contains(q.as_str()) || b.set.contains(q.as_str()))
}

/// Returns `BGS` indices matching the navigator filter.
pub fn bg_filter(year: u8, q: &str) -> Vec<usize> {
    (0..BGS.len()).filter(|i| bg_match(&BGS[*i], year, q)).collect()
}

/// Lua jump helper (Lua 3.1 globals only, no closures); selects setup by key or calibrated index.
/// cameraman off + check with GetCurrentSetup and a re-apply; origin = set + setup; command number.
const LUA_GO: &str = "function retrorbis_tp_go()
  local s, k, v, a, n, m, q, p, i, f
  p = \"#\" .. retrorbis_tp_seq .. \" \"
  retrorbis_tp_status = p .. \"start \" .. retrorbis_tp_set
  if not retrorbis_tp_force then retrorbis_tp_force = 0 end
  retrorbis_tp_unlocked = nil
  if cutSceneLevel and cutSceneLevel > 0 then
    if retrorbis_tp_force == 0 then retrorbis_tp_status = p .. \"rejected: movie playing\" return end
    retrorbis_tp_status = p .. \"step movie unlock \" .. retrorbis_tp_force
    if system and system.override and system.override.is_active == TRUE and call_override then call_override() end
    if shut_up_everybody then shut_up_everybody() end
    break_here()
    break_here()
    break_here()
    if cutSceneLevel > 0 then
      if retrorbis_tp_force < 2 then retrorbis_tp_status = p .. \"rejected: movie playing (override is not enough)\" return end
      if getglobal and stop_script and retrorbis_tp_stoplist then
        i = 1
        while retrorbis_tp_stoplist[i] do
          f = getglobal(retrorbis_tp_stoplist[i])
          if f then stop_script(f) end
          i = i + 1
        end
      end
      cutSceneLevel = 0
      retrorbis_tp_unlocked = \"forced\"
    else
      retrorbis_tp_unlocked = \"override\"
    end
  end
  if not system or not system.setTable then retrorbis_tp_status = p .. \"rejected: system.setTable missing\" return end
  s = nil
  k, v = next(system.setTable, nil)
  while k do
    if type(v) == \"table\" and v.setFile == retrorbis_tp_set then s = v end
    k, v = next(system.setTable, k)
  end
  if not s then retrorbis_tp_status = p .. \"rejected: set not found \" .. retrorbis_tp_set return end
  a = system.currentActor
  if not a then retrorbis_tp_status = p .. \"rejected: no actor\" return end
  if not retrorbis_tp_origin and system.currentSet then
    retrorbis_tp_origin = system.currentSet.setFile
    retrorbis_tp_origin_setup = -1
    if GetCurrentSetup then retrorbis_tp_origin_setup = GetCurrentSetup(retrorbis_tp_origin) end
    retrorbis_tp_cam0 = cameraman_disabled
    retrorbis_tp_touched = {}
  end
  if retrorbis_tp_nocam == 0 then
    cameraman_disabled = retrorbis_tp_cam0
    if retrorbis_tp_touched then
      k, v = next(retrorbis_tp_touched, nil)
      while k do
        v.cameraman_disabled = FALSE
        k, v = next(retrorbis_tp_touched, k)
      end
      retrorbis_tp_touched = {}
    end
  end
  retrorbis_tp_status = p .. \"step switch_to_set \" .. retrorbis_tp_set
  s:switch_to_set()
  retrorbis_tp_status = p .. \"step put_in_set\"
  a:put_in_set(s)
  retrorbis_tp_status = p .. \"step put_at_interest\"
  a:put_at_interest()
  break_here()
  break_here()
  n = nil
  m = \"key\"
  if retrorbis_tp_alt and retrorbis_tp_alt >= 0 then
    n = retrorbis_tp_alt
    m = \"alt index\"
  end
  if not n and retrorbis_tp_key ~= \"\" and s.setups then n = s.setups[retrorbis_tp_key] end
  if not n and retrorbis_tp_idx >= 0 then
    n = retrorbis_tp_idx
    m = \"index\"
    if retrorbis_tp_ref ~= \"\" and s.setups and s.setups[retrorbis_tp_ref] then
      n = retrorbis_tp_idx + s.setups[retrorbis_tp_ref] - retrorbis_tp_refidx
      m = \"calibrated index\"
    end
  end
  if not n then retrorbis_tp_status = p .. \"ok \" .. retrorbis_tp_set .. \", setup not found \" .. retrorbis_tp_key return end
  if retrorbis_tp_nocam == 1 then
    cameraman_disabled = TRUE
    if not s.cameraman_disabled and retrorbis_tp_touched then retrorbis_tp_touched[s.setFile] = s end
    s.cameraman_disabled = TRUE
  end
  retrorbis_tp_status = p .. \"step current_setup \" .. n
  s:current_setup(n)
  break_here()
  break_here()
  break_here()
  q = -1
  if GetCurrentSetup then q = GetCurrentSetup(s.setFile) end
  if q ~= n then
    s:current_setup(n)
    break_here()
    break_here()
    if GetCurrentSetup then q = GetCurrentSetup(s.setFile) end
    m = m .. \", reapplied\"
  end
  retrorbis_tp_status = p .. \"ok \" .. retrorbis_tp_set .. \" setup \" .. retrorbis_tp_key .. \" (\" .. m .. \") expected \" .. n .. \" read \" .. q
  if retrorbis_tp_unlocked then retrorbis_tp_status = retrorbis_tp_status .. \" unlocked \" .. retrorbis_tp_unlocked end
end
";

/// Scripts (e.g. Beaver Dam) halted only during forced movie unlock if stuck (absent names ignored).
const LUA_STOPLIST: &str = "retrorbis_tp_stoplist = { \"watch_proximity\", \"check_visibility\", \"watch_tele_boxes\", \"mother_brain\", \"beaver_brain\", \"beaver_attack\", \"monitor_beaver_attack\", \"beaver_walk\", \"beaver_pat\", \"beaver_gnaw\", \"beaver_swim\", \"beaver_re_ignite\", \"look_for_mother\", \"run_to_mother\", \"meet_the_beavers\", \"throw_bone_in_tar\", \"beaver_sink_bone\", \"beaver_gets_stuck\", \"fake_beaver\" }
";

fn head(seq: u32) -> String {
    format!("retrorbis_tp_seq = {}\nretrorbis_tp_status = \"#{} queued\"\n", seq, seq)
}

/// Generates Lua jump chunk for a tour background (all names pass `ident_ok`).
pub fn lua_bg(b: &Bg, seq: u32) -> Option<String> {
    lua_bg_f(b, seq, 0)
}

/// `force`: 0 = reject if movie playing; 1 = try game skip override; 2 = force (`cutSceneLevel = 0`).
pub fn lua_bg_f(b: &Bg, seq: u32, force: u8) -> Option<String> {
    lua_bg_fa(b, seq, force, -1)
}

/// `alt` >= 0 = use this setup index instead of the key (second attempt when the background seen is another one of the same set)
pub fn lua_bg_fa(b: &Bg, seq: u32, force: u8, alt: i32) -> Option<String> {
    if !ident_ok(b.set) || (!b.key.is_empty() && !ident_ok(b.key)) || (!b.r#ref.is_empty() && !ident_ok(b.r#ref)) {
        return None;
    }
    Some(format!(
        "{}retrorbis_tp_force = {}\nretrorbis_tp_set = \"{}\"\nretrorbis_tp_key = \"{}\"\nretrorbis_tp_idx = {}\nretrorbis_tp_ref = \"{}\"\nretrorbis_tp_refidx = {}\nretrorbis_tp_nocam = 1\nretrorbis_tp_alt = {}\n{}{}start_script(retrorbis_tp_go)\n",
        head(seq), force.min(2), b.set, b.key, b.idx, b.r#ref, b.refidx, alt.max(-1), LUA_STOPLIST, LUA_GO
    ))
}

/// text for lua_dostring (None for Resolve and for the tour commands, which do not call Lua directly)
pub fn lua_for(c: Cmd, seq: u32) -> Option<String> {
    lua_for_f(c, seq, 0)
}

pub fn lua_for_f(c: Cmd, seq: u32, force: u8) -> Option<String> {
    lua_for_fa(c, seq, force, -1)
}

pub fn lua_for_fa(c: Cmd, seq: u32, force: u8, alt: i32) -> Option<String> {
    match c {
        Cmd::Hello => Some(format!("{}retrorbis_tp_status = \"#{} ok probe 1: Lua responds\"\nif print_temporary then print_temporary(\"retrorbis: probe 1 ok\") end\n", head(seq), seq)),
        Cmd::Go(i) => lua_bg_f(&BGS[bg_index(DESTS.get(i)?.stem)?], seq, force),
        Cmd::Bg(i) => lua_bg_fa(BGS.get(i)?, seq, force, alt),
        Cmd::Back => Some(format!(
            "{}{}{}retrorbis_tp_force = 2\nif retrorbis_tp_origin then\n  retrorbis_tp_set = retrorbis_tp_origin\n  retrorbis_tp_key = \"\"\n  retrorbis_tp_idx = retrorbis_tp_origin_setup\n  retrorbis_tp_ref = \"\"\n  retrorbis_tp_refidx = 0\n  retrorbis_tp_nocam = 0\n  retrorbis_tp_alt = -1\n  start_script(retrorbis_tp_go)\nelse\n  retrorbis_tp_status = \"#{} rejected: no starting room (no jump made)\"\nend\n",
            head(seq), LUA_STOPLIST, LUA_GO, seq
        )),
        _ => None,
    }
}

pub fn label(c: Cmd) -> String {
    match c {
        Cmd::Resolve => "Probe 0 (resolve Lua.dll)".into(),
        Cmd::Hello => "Probe 1 (Lua answers)".into(),
        Cmd::Go(i) => DESTS.get(i).and_then(|d| bg_index(d.stem).map(|j| (d, &BGS[j]))).map(|(d, b)| format!("Probe 2: jump to {} ({} / {} -> key '{}' index {}) [{}]", d.stem, b.set, b.setup, b.key, b.idx, d.why)).unwrap_or_default(),
        Cmd::Bg(i) => BGS.get(i).map(|b| format!("tour {:03}/{}: jump to {} ({} / {} -> key '{}' index {})", i + 1, BGS.len(), b.stem, b.set, b.setup, b.key, b.idx)).unwrap_or_default(),
        Cmd::Back => "return to starting room (set + setup)".into(),
        Cmd::Tour(0) => "auto tour: all 259 backgrounds".into(),
        Cmd::Tour(LIST_RECOVER) => format!("recovery tour: {} rooms", RECUPERO.len()),
        Cmd::Tour(a) => format!("auto tour: year {}", a),
        Cmd::Resume => "auto tour: resume".into(),
        Cmd::Stop => "auto tour: stop".into(),
    }
}

/// outcome `#N text`: Some((N, text)); outcomes without a number (or of another command) are discarded by the caller
pub fn status_seq(e: &str) -> Option<(u32, &str)> {
    let r = e.strip_prefix('#')?;
    let sp = r.find(' ')?;
    Some((r[..sp].parse().ok()?, &r[sp + 1..]))
}

/// Parses `(expected, read)` setup indices from a final status string if present.
pub fn status_setup(t: &str) -> Option<(i64, i64)> {
    let a = t.find(" expected ")?;
    let rest = &t[a + " expected ".len()..];
    let l = rest.find(" read ")?;
    let q = rest[l + " read ".len()..].split_whitespace().next()?;
    Some((rest[..l].trim().parse().ok()?, q.parse().ok()?))
}

/// Returns true once status is final (neither queued nor `start`/`step`), stopping further Lua reads.
pub fn status_final(e: &str) -> bool {
    match status_seq(e) {
        Some((_, s)) => !(s == "queued" || s.starts_with("start") || s.starts_with("step")),
        None => false,
    }
}

/// limiter: one command every MIN_GAP_MS
pub struct Gate {
    last: Option<u64>,
}

impl Gate {
    pub const fn new() -> Gate {
        Gate { last: None }
    }
    pub fn ready(&self, now_ms: u64) -> bool {
        !matches!(self.last, Some(t) if now_ms.saturating_sub(t) < MIN_GAP_MS)
    }
    pub fn allow(&mut self, now_ms: u64) -> bool {
        if self.ready(now_ms) {
            self.last = Some(now_ms);
            true
        } else {
            false
        }
    }
}

impl Default for Gate {
    fn default() -> Self {
        Gate::new()
    }
}

// ---------------------------------------------------------------- automatic tour: state machine without I/O (host test)
/// times of the tour (GI3, unchanged after the measurement)
pub const SETTLE_MS: u64 = 1500;
pub const SETTLE_FRAMES: u32 = 30;
pub const BG_TIMEOUT_MS: u64 = 15_000;
pub const SHOT_TIMEOUT_MS: u64 = 8_000;
pub const SHOT_MIN_MS: u64 = 400;
/// Waits briefly after PNG write for the mask file to appear before flagging `mask missing`.
pub const MASK_WAIT_MS: u64 = 5_000;
/// `black` capture below this average luma (0..1)
pub const BLACK_LUMA: f32 = 0.02;
/// movie in progress -> waits and retries the same background; after 6 s override of the game, after 12 s force, after 30 s skips (⏭)
pub const BLOCK_OVERRIDE_MS: u64 = 6_000;
pub const BLOCK_FORCE_MS: u64 = 12_000;
pub const BLOCK_TIMEOUT_MS: u64 = 30_000;
/// After a forced unlock jump, if room does not change within this time, skip immediately (trap).
pub const TRAP_FORCE_MS: u64 = 5_000;
/// If Lua stalls on `step switch_to_set` with room unchanged for this time, skip (trap).
pub const TRAP_STALL_MS: u64 = 10_000;
/// Max wait without a 3D scene before attempting one forced jump (and skipping if unchanged).
pub const NOSCENE_MS: u64 = 20_000;
/// Stops the tour (preserving progress) after this many consecutive no-3D-scene skips.
pub const NOSCENE_STOP: u32 = 3;
/// wait after the final Lua `ok` before deciding on an unknown HD background or a background of the same set
pub const FINAL_WAIT_MS: u64 = 1_500;
/// attempts with alternative setup indices per background
pub const ALT_MAX: usize = 4;

#[derive(Clone, Debug, PartialEq)]
pub struct ShotInfo {
    pub luma: f32,
    pub dup: bool,
    pub w: u32,
    pub h: u32,
    pub winw: u32,
    pub winh: u32,
    pub png: bool,
    pub mask: bool,
    /// F8 outside the 3D scene without 3D characters: the loader wrote `<base>_mask_na.txt`
    pub mask_na: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    Jump,
    Wait { t0: u64 },
    Settle { t0: u64, ts: u64, f0: u32 },
    Shot { t0: u64, ts: u64, room_ok: bool },
}

/// Per-tick input passed from the `SDL_PollEvent` hook.
pub struct Tick<'a> {
    pub now_ms: u64,
    pub frame: u32,
    pub room: &'a str,
    pub scene_ok: bool,
    pub minimized: bool,
    pub focus: bool,
    pub gate_ready: bool,
    pub shot_busy: bool,
    /// last outcome Lua read (text integer, with the number)
    pub status: Option<&'a str>,
    pub shot_info: Option<ShotInfo>,
    /// Background upload counter and whether the latest upload had an unrecognized MD5 (640px).
    pub hd_evt: u32,
    pub hd_unknown: bool,
    /// True if `.snm` movie frames were recognized within the last 2 s.
    pub video: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    /// jumps to background BGS[i] with this command number and this movie unlock level (0, 1, 2; 3 = 2 also outside the 3D scene)
    Go(usize, u32, u8),
    /// as Go, with an alternative setup index instead of the key
    GoAlt(usize, u32, u8, i32),
    /// Triggers F8 screenshot (+ mask) with this base name inside the tour folder.
    Shot(String),
    Log(String),
    /// TSV status row to append.
    Row(String),
    /// Progress checkpoint: `(list_position, list_name)`.
    Progress(usize, String),
    Back,
    Finished,
}

pub fn list_of(year: u8) -> Vec<usize> {
    if year == LIST_RECOVER {
        return RECUPERO.iter().filter_map(|s| bg_index(s)).collect();
    }
    if year == LIST_LIGHT {
        return LEGGERO_S3.iter().filter_map(|s| bg_index(s)).collect();
    }
    (0..BGS.len()).filter(|i| year == 0 || BGS[*i].year == year).collect()
}

pub fn list_name(year: u8) -> String {
    if year == 0 { "all".into() } else if year == LIST_RECOVER { "recovery".into() } else if year == LIST_LIGHT { "light".into() } else { format!("year{}", year) }
}

/// state file: `list <name>\npos <n>\n`
pub fn parse_progress(t: &str) -> Option<(u8, usize)> {
    let mut list_id = None;
    let mut pos = None;
    for l in t.lines() {
        let mut it = l.split_whitespace();
        match (it.next(), it.next()) {
            (Some("list"), Some(v)) => list_id = if v == "all" { Some(0) } else if v == "recovery" { Some(LIST_RECOVER) } else if v == "light" { Some(LIST_LIGHT) } else { v.strip_prefix("year").and_then(|a| a.parse::<u8>().ok()).filter(|a| (1..=4).contains(a)) },
            (Some("pos"), Some(v)) => pos = v.parse().ok(),
            _ => {}
        }
    }
    Some((list_id?, pos?))
}

/// Cumulative counters saved in progress file (`counts ok bad ? review skipped`) across resumes.
pub fn parse_counts(t: &str) -> Option<[u32; 5]> {
    for l in t.lines() {
        let mut it = l.split_whitespace();
        if it.next() == Some("counts") {
            let v: Vec<u32> = it.filter_map(|x| x.parse().ok()).collect();
            if v.len() == 5 {
                return Some([v[0], v[1], v[2], v[3], v[4]]);
            }
            if v.len() == 4 {
                return Some([v[0], v[1], v[2], 0, v[3]]);
            }
        }
    }
    None
}

/// text of the tour state file
pub fn progress_text(list: &str, pos: usize, c: Option<[u32; 5]>) -> String {
    match c {
        Some(c) => format!("list {}\npos {}\ncounts {} {} {} {} {}\n", list, pos, c[0], c[1], c[2], c[3], c[4]),
        None => format!("list {}\npos {}\n", list, pos),
    }
}

/// Screen without a 3D scene from which the tour can jump immediately (close-up `..cu` or known Z-less room).
pub fn is_closeup(room: &str) -> bool {
    BGS.iter().any(|b| b.stem == room && (b.noz || b.stem.ends_with("cu")))
}

pub fn shot_base(i: usize) -> String {
    format!("{:03}_{}", i + 1, BGS[i].stem)
}

pub const TSV_HEAD: &str = "n\tbackground\tyear\tset\tsetup\tkey\tindex\tstatus\treason\tseen_background\tlua_status\texpected\tread\tjump_ms\ttotal_ms\tw\th\twindow_w\twindow_h\tluma\tsame_as_prev\tpng\tmask";

pub struct Tour {
    pub year: u8,
    pub list: Vec<usize>,
    pub pos: usize,
    phase: Phase,
    /// `active` time (only with frames that advance and a window that is not minimised)
    active: u64,
    last_now: u64,
    last_frame: u32,
    seq: u32,
    last_status: String,
    paused_min: bool,
    focus_logged: bool,
    wait_scene_logged: bool,
    /// Latest completed capture info (retained even while paused).
    got_info: Option<ShotInfo>,
    /// Active-time start of movie wait for current background, and unlock level of last command.
    block0: Option<u64>,
    force: u8,
    /// Room and HD counter at jump time, plus active time when final Lua `ok` was first observed.
    room_go: String,
    hd_evt_go: u32,
    final_at: Option<u64>,
    /// background accepted because Lua confirms set and setup but the HD background is unknown
    lua_ok_note: bool,
    /// alternative index in use (-1 = none) and indices already tried
    alt: i32,
    alt_tried: Vec<i64>,
    /// Active-time start of no-3D-scene wait, forced-jump flag, and consecutive no-3D-scene skip count.
    noscene0: Option<u64>,
    noscene_try: bool,
    noscene_skips: u32,
    /// Active no-3D-scene wait label (movie or close-up skips wait) displayed in F10.
    wait_kind: &'static str,
 /// to check by eye (Lua ok but unknown HD background or another recognised background)
    pub look: u32,
    pub skip: u32,
    pub ok: u32,
    pub bad: u32,
    pub unk: u32,
    pub done: bool,
}

impl Tour {
    pub fn new(year: u8, pos: usize, seq0: u32) -> Tour {
        let list = list_of(year);
        let pos = pos.min(list.len());
        Tour { year, list, pos, phase: Phase::Jump, active: 0, last_now: 0, last_frame: 0, seq: seq0, last_status: String::new(), paused_min: false, focus_logged: false, wait_scene_logged: false, got_info: None, block0: None, force: 0, room_go: String::new(), hd_evt_go: 0, final_at: None, lua_ok_note: false, alt: -1, alt_tried: Vec::new(), noscene0: None, noscene_try: false, noscene_skips: 0, wait_kind: "", look: 0, skip: 0, ok: 0, bad: 0, unk: 0, done: false }
    }

    /// Cumulative counters `[ok, bad, unk, review, skipped]`.
    pub fn counts(&self) -> [u32; 5] {
        [self.ok, self.bad, self.unk, self.look, self.skip]
    }
    /// Resumes tour adding new results to previously saved counters.
    pub fn add_counts(&mut self, c: [u32; 5]) {
        self.ok += c[0];
        self.bad += c[1];
        self.unk += c[2];
        self.look += c[3];
        self.skip += c[4];
    }

    pub fn seq(&self) -> u32 {
        self.seq
    }

    pub fn status(&self) -> String {
        let cur = self.list.get(self.pos).map(|i| BGS[*i].stem).unwrap_or("-");
        let wait = match (self.noscene0, self.done) {
            (Some(n0), false) => format!(" - waiting: {}, {} s of {}", if self.wait_kind.is_empty() { "3D scene (menu, inventory?)" } else { self.wait_kind }, self.active.saturating_sub(n0) / 1000, NOSCENE_MS / 1000),
            _ => String::new(),
        };
        format!("tour {} {}/{}: {} (ok {}, bad {}, ? {}, 👁 {}, skip {}){}{}", list_name(self.year), self.pos.min(self.list.len()), self.list.len(), cur, self.ok, self.bad, self.unk, self.look, self.skip, wait, if self.paused_min { " PAUSED: window minimized" } else { "" })
    }

    /// Stops tour and returns to starting room while keeping saved progress.
    pub fn stop(&mut self, why: &str) -> Vec<Act> {
        if self.done {
            return vec![];
        }
        self.done = true;
        vec![Act::Log(format!("tour: STOPPED ({}) at {}/{}: resume with Resume Tour; returning to start", why, self.pos, self.list.len())), Act::Progress(self.pos, list_name(self.year)), Act::Back, Act::Finished]
    }

    fn finish_bg(&mut self, out: &mut Vec<Act>, outcome: char, reason: &str, room: &str, t: &Tick, info: Option<&ShotInfo>) {
        let i = self.list[self.pos];
        let b = &BGS[i];
        let mut reason = match self.block0 {
            Some(b0) => format!("{}; movie playing {} s, unlock level {}", reason, self.active.saturating_sub(b0) / 1000, self.force),
            None => reason.to_string(),
        };
        if self.alt >= 0 {
            reason.push_str(&format!("; alt setup index {} (tried {:?})", self.alt, self.alt_tried));
        }
 // never ok with an unknown HD background: the last recognised background is another one (or none) and
        // Loader does not diff capture against reference -> flag with eye icon for visual review.
        let outcome = if self.lua_ok_note && outcome == '✅' {
            reason.push_str(&format!("; review: HD background unrecognized (MD5 absent from table, 640px), last recognized '{}'{}: set and setup confirmed by Lua, compare capture with reference", room, if bg_index(room).is_some() { " (another background)" } else { "" }));
            '👁'
        } else {
            outcome
        };
        if reason.starts_with("skipped: no 3D scene") {
            self.noscene_skips += 1;
        } else {
            self.noscene_skips = 0;
        }
        let reason = &reason;
        self.block0 = None;
        self.force = 0;
        self.final_at = None;
        self.lua_ok_note = false;
        self.alt = -1;
        self.alt_tried.clear();
        self.noscene0 = None;
        self.noscene_try = false;
        self.wait_kind = "";
        let (t0, ts) = match self.phase {
            Phase::Wait { t0 } => (t0, None),
            Phase::Settle { t0, ts, .. } => (t0, Some(ts)),
            Phase::Shot { t0, ts, .. } => (t0, Some(ts)),
            Phase::Jump => (self.active, None),
        };
        let txt = status_seq(&self.last_status).filter(|(n, _)| *n == self.seq).map(|(_, s)| s.to_string()).unwrap_or_default();
        let (att, let_) = status_setup(&txt).map(|(a, l)| (a.to_string(), l.to_string())).unwrap_or(("-".into(), "-".into()));
        let ms_jump = ts.map(|s| s.saturating_sub(t0).to_string()).unwrap_or("-".into());
        let ms_tot = self.active.saturating_sub(t0);
        let inf = |f: &dyn Fn(&ShotInfo) -> String| info.map(f).unwrap_or("-".into());
        let row = format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            i + 1, b.stem, b.year, b.set, b.setup, b.key, b.idx, outcome, reason, room, txt.replace('\t', " "), att, let_, ms_jump, ms_tot,
            inf(&|s| s.w.to_string()), inf(&|s| s.h.to_string()), inf(&|s| s.winw.to_string()), inf(&|s| s.winh.to_string()),
            inf(&|s| format!("{:.4}", s.luma)), inf(&|s| (s.dup as u8).to_string()), inf(&|s| (s.png as u8).to_string()), inf(&|s| (s.mask as u8).to_string())
        );
        match outcome {
            '✅' => self.ok += 1,
            '❌' => self.bad += 1,
            '⏭' => self.skip += 1,
            '👁' => self.look += 1,
            _ => self.unk += 1,
        }
        out.push(Act::Log(format!("tour: {:03} {} {} {} (seen {}, Lua status '{}', jump {} ms, total {} ms, frame {})", i + 1, b.stem, outcome, reason, room, txt, ms_jump, ms_tot, t.frame)));
        out.push(Act::Row(row));
        self.pos += 1;
        out.push(Act::Progress(self.pos, list_name(self.year)));
        self.phase = Phase::Jump;
        self.wait_scene_logged = false;
    }

    pub fn tick(&mut self, t: &Tick) -> Vec<Act> {
        let mut out = Vec::new();
        if self.done {
            return out;
        }
        // active time: only if the game draws (frame advanced) and the window is not minimised
        let dt = t.now_ms.saturating_sub(self.last_now).min(1000);
        if self.last_now != 0 && t.frame != self.last_frame && !t.minimized {
            self.active += dt;
        }
        self.last_now = t.now_ms;
        self.last_frame = t.frame;
        if t.minimized != self.paused_min {
            self.paused_min = t.minimized;
            out.push(Act::Log(if t.minimized { "tour: window minimized or hidden: PAUSED (no commands, no captures)".into() } else { "tour: window visible again: resuming".into() }));
        }
        if !t.focus && !self.focus_logged {
            self.focus_logged = true;
            out.push(Act::Log("tour: game unfocused: continuing (End hotkey only works while focused)".into()));
        } else if t.focus && self.focus_logged {
            self.focus_logged = false;
        }
        if let Some(e) = t.status {
            if e != self.last_status {
                self.last_status = e.to_string();
            }
        }
        if let (Phase::Shot { .. }, Some(si)) = (self.phase, t.shot_info.as_ref()) {
            self.got_info = Some(si.clone());
        }
        if t.minimized {
            return out;
        }
        if self.pos >= self.list.len() {
            self.done = true;
            out.push(Act::Log(format!("tour: FINISHED {} backgrounds from list {}: ok {}, bad {}, ? {}, review {}, skipped {} (cumulative across resumes); returning to start", self.list.len(), list_name(self.year), self.ok, self.bad, self.unk, self.look, self.skip)));
            out.push(Act::Progress(self.pos, list_name(self.year)));
            out.push(Act::Back);
            out.push(Act::Finished);
            return out;
        }
        let i = self.list[self.pos];
        let stem = BGS[i].stem;
        let mine = status_seq(&self.last_status).filter(|(n, _)| *n == self.seq).map(|(_, s)| s.to_string());
        match self.phase {
            Phase::Jump => {
                if self.noscene_skips >= NOSCENE_STOP {
                    let mut a = self.stop(&format!("{} consecutive backgrounds without 3D scene: load ha_2_intls and click Resume Tour", NOSCENE_STOP));
                    out.append(&mut a);
                    return out;
                }
                let mut force = self.force;
                if !t.scene_ok {
                    // Wait up to NOSCENE_MS, then try one forced jump outside 3D scene.
                    let n0 = *self.noscene0.get_or_insert(self.active);
                    // Movie or close-up: jump immediately to next room without waiting 20 s.
                    let kind = if t.video { "movie" } else if is_closeup(t.room) { "close-up" } else { "" };
                    if !kind.is_empty() {
                        self.wait_kind = kind;
                    }
                    if !self.wait_scene_logged {
                        self.wait_scene_logged = true;
                        if kind.is_empty() {
                            out.push(Act::Log(format!("tour: waiting for 3D scene (room '{}' not in 3D scene: menu, inventory, or movie); max {} s, then forced jump and skip if unchanged", t.room, NOSCENE_MS / 1000)));
                        } else {
                            out.push(Act::Log(format!("tour: {} (room '{}', no 3D scene): immediate forced jump to next room, skipping {} s wait", kind, t.room, NOSCENE_MS / 1000)));
                        }
                    }
                    if kind.is_empty() && self.active.saturating_sub(n0) < NOSCENE_MS {
                        return out;
                    }
                    if self.noscene_try {
                        self.finish_bg(&mut out, '⏭', &format!("skipped: no 3D scene for {} s (room '{}'), forced jump had no effect", self.active.saturating_sub(n0) / 1000, t.room), t.room, t, None);
                        return out;
                    }
                    if !t.gate_ready || t.shot_busy {
                        return out;
                    }
                    self.noscene_try = true;
                    force = 3;
                    out.push(Act::Log(format!("tour: {:03} {}: no 3D scene for {} s{}: attempting forced jump (unlock level 2 outside scene)", i + 1, stem, self.active.saturating_sub(n0) / 1000, if self.wait_kind.is_empty() { String::new() } else { format!(" ({})", self.wait_kind) })));
                } else {
                    self.noscene0 = None;
                }
                if !t.gate_ready || t.shot_busy {
                    return out;
                }
                self.seq += 1;
                self.room_go = t.room.to_string();
                self.hd_evt_go = t.hd_evt;
                self.final_at = None;
                if self.alt >= 0 {
                    out.push(Act::GoAlt(i, self.seq, force, self.alt));
                } else {
                    out.push(Act::Go(i, self.seq, force));
                }
                self.phase = Phase::Wait { t0: self.active };
            }
            Phase::Wait { t0 } => {
                if let Some(m) = &mine {
                    if m.starts_with("rejected: movie playing") {
                        // a movie (or a scripted scene) is in progress: the list is not consumed, it waits and retries the same background
                        let b0 = match self.block0 {
                            Some(b) => b,
                            None => {
                                self.block0 = Some(self.active);
                                out.push(Act::Log(format!("tour: {:03} {}: movie playing, waiting to retry (override after {} s, force after {} s, skip after {} s)", i + 1, stem, BLOCK_OVERRIDE_MS / 1000, BLOCK_FORCE_MS / 1000, BLOCK_TIMEOUT_MS / 1000)));
                                self.active
                            }
                        };
                        let waited = self.active.saturating_sub(b0);
                        if waited > BLOCK_TIMEOUT_MS {
                            let mo = format!("skipped: movie playing for {} s (override and force insufficient)", waited / 1000);
                            self.finish_bg(&mut out, '⏭', &mo, t.room, t, None);
                            return out;
                        }
                        let nf = if waited >= BLOCK_FORCE_MS { 2 } else if waited >= BLOCK_OVERRIDE_MS { 1 } else { 0 };
                        if nf != self.force {
                            out.push(Act::Log(format!("tour: {:03} {}: after {} s of movie trying unlock level {} ({})", i + 1, stem, waited / 1000, nf, if nf == 1 { "game override" } else { "forced" })));
                        }
                        self.force = nf;
                        self.phase = Phase::Jump;
                        return out;
                    }
                    if m.starts_with("rejected") {
                        let m = m.clone();
                        self.finish_bg(&mut out, '❌', &format!("Lua rejection: {}", m), t.room, t, None);
                        return out;
                    }
                }
                if t.room != stem {
                    let since = self.active.saturating_sub(t0);
                    let unchanged = t.room == self.room_go;
                    // forced unlock (level 2) without a room change -> skipped immediately, no timeout wait
                    if self.force >= 2 && unchanged && since >= TRAP_FORCE_MS {
                        let mo = format!("skipped: trap, forced unlock without room change (room stuck on {} for {} s)", t.room, since / 1000);
                        out.push(Act::Log(format!("tour: {:03} {}: {}", i + 1, stem, mo)));
                        self.finish_bg(&mut out, '⏭', &mo, t.room, t, None);
                        return out;
                    }
                    // Forced jump outside 3D scene had no effect.
                    if self.noscene_try && unchanged && since >= TRAP_FORCE_MS {
                        self.finish_bg(&mut out, '⏭', &format!("skipped: no 3D scene for {} s (room '{}'), forced jump had no effect", NOSCENE_MS / 1000, t.room), t.room, t, None);
                        return out;
                    }
                    // Lua stalled on switch_to_set with room unchanged.
                    if unchanged && since >= TRAP_STALL_MS && mine.as_deref().map(|m| m.starts_with("step switch_to_set") || m.starts_with("step movie unlock")).unwrap_or(false) {
                        let mo = format!("skipped: trap, Lua stalled on '{}' with room unchanged ({}) for {} s", mine.as_deref().unwrap_or(""), t.room, since / 1000);
                        out.push(Act::Log(format!("tour: {:03} {}: {}", i + 1, stem, mo)));
                        self.finish_bg(&mut out, '⏭', &mo, t.room, t, None);
                        return out;
                    }
                    let lua_ok = mine.as_deref().filter(|m| m.starts_with("ok ") && status_final(&format!("#0 {}", m)));
                    if lua_ok.is_some() && self.final_at.is_none() {
                        self.final_at = Some(self.active);
                    }
                    if let (Some(m), Some(fa)) = (lua_ok, self.final_at) {
                        if self.active.saturating_sub(fa) >= FINAL_WAIT_MS {
                            let setup = status_setup(m);
                            // Lua confirmed set and setup, but HD background MD5 is unrecognized -> capture with review note.
                            if t.hd_unknown && t.hd_evt != self.hd_evt_go && matches!(setup, Some((a, l)) if a == l) {
                                out.push(Act::Log(format!("tour: {:03} {}: Lua confirmed set and setup but HD background is unrecognized (seen '{}'): capturing with review note", i + 1, stem, t.room)));
                                self.lua_ok_note = true;
                                self.phase = Phase::Settle { t0, ts: self.active, f0: t.frame };
                                return out;
                            }
                            // a scene where there is another background of the same set -> test another setup index
                            if let Some(seen) = BGS.iter().find(|b| b.stem == t.room && b.set == BGS[i].set) {
                                let read_idx = setup.map(|(_, l)| l).unwrap_or(-1);
                                if !self.alt_tried.contains(&read_idx) {
                                    self.alt_tried.push(read_idx);
                                }
                                let nset = BGS.iter().filter(|b| b.set == BGS[i].set).count() as i64;
                                let cand = std::iter::once(BGS[i].idx as i64).chain(0..nset + 1).find(|c| *c >= 0 && !self.alt_tried.contains(c));
                                if let (Some(c), true) = (cand, self.alt_tried.len() <= ALT_MAX) {
                                    out.push(Act::Log(format!("tour: {:03} {}: on screen is {} (same set, index {} read from Lua): retrying with setup index {}", i + 1, stem, seen.stem, read_idx, c)));
                                    self.alt_tried.push(c);
                                    self.alt = c as i32;
                                    self.final_at = None;
                                    self.phase = Phase::Jump;
                                    return out;
                                }
                            }
                        }
                    }
                }
                if t.room == stem {
                    self.phase = Phase::Settle { t0, ts: self.active, f0: t.frame };
                } else if self.active.saturating_sub(t0) > BG_TIMEOUT_MS {
                    // capture anyway what is seen (to understand where we ended up), outcome failed
                    self.got_info = None;
                    out.push(Act::Shot(format!("{}_x", shot_base(i))));
                    self.phase = Phase::Shot { t0, ts: self.active, room_ok: false };
                }
            }
            Phase::Settle { t0, ts, f0 } => {
                if t.room != stem && !self.lua_ok_note {
                    self.phase = Phase::Wait { t0 };
                } else if self.active.saturating_sub(ts) >= SETTLE_MS && t.frame.wrapping_sub(f0) >= SETTLE_FRAMES && !t.shot_busy {
                    self.got_info = None;
                    out.push(Act::Shot(shot_base(i)));
                    self.phase = Phase::Shot { t0, ts: self.active, room_ok: true };
                } else if self.active.saturating_sub(t0) > BG_TIMEOUT_MS + SETTLE_MS {
                    self.got_info = None;
                    out.push(Act::Shot(shot_base(i)));
                    self.phase = Phase::Shot { t0, ts: self.active, room_ok: true };
                }
            }
            Phase::Shot { ts, room_ok, .. } => {
                let waited = self.active.saturating_sub(ts);
                let ready = self.got_info.is_some() && !t.shot_busy && waited >= SHOT_MIN_MS;
                if !(ready || waited > SHOT_TIMEOUT_MS) {
                    return out;
                }
                // PNG written but mask not yet on disk: keep polling up to MASK_WAIT_MS.
                let mask_late = self.got_info.as_ref().map(|s| s.png && !s.mask && !s.mask_na).unwrap_or(false) && !BGS[i].noz;
                if ready && mask_late && waited < SHOT_MIN_MS + MASK_WAIT_MS {
                    return out;
                }
                let info = self.got_info.take();
                let (e, reason) = classify(room_ok, t.room == stem || self.lua_ok_note, mine.as_deref(), info.as_ref());
                self.finish_bg(&mut out, e, &reason, t.room, t, info.as_ref());
            }
        }
        out
    }
}

/// GI5: outcome of a background
pub fn classify(room_ok: bool, room_now_ok: bool, status: Option<&str>, info: Option<&ShotInfo>) -> (char, String) {
    if !room_ok {
        return ('❌', format!("timeout {} s: requested background never seen", BG_TIMEOUT_MS / 1000));
    }
    let Some(s) = info else { return ('❓', "capture unconfirmed (write timeout)".into()) };
    if !s.png {
        return ('❓', "PNG not written".into());
    }
    if s.luma < BLACK_LUMA {
        return ('❓', format!("black capture (luma {:.3})", s.luma));
    }
    if s.dup {
        return ('❓', "capture identical to previous".into());
    }
    if !room_now_ok {
        return ('❓', "background changed during capture".into());
    }
    let mut extra = String::new();
    if !s.mask {
        extra.push_str(if s.mask_na { "; mask not applicable (outside 3D scene, no 3D characters)" } else { "; mask missing" });
    }
    match status.and_then(status_setup) {
        Some((a, l)) if a == l => ('✅', format!("background and setup matched{}", extra)),
        Some((a, l)) => ('❓', format!("background matched but setup read {} instead of {}{}", l, a, extra)),
        None => ('❓', format!("background matched, setup unverified (Lua status missing expected/read){}", extra)),
    }
}

/// Computes mean luma (0..1, 1-in-7 subsample) and FNV-1a fingerprint of an RGBA frame.
pub fn shot_stats(rgba: &[u8]) -> (f32, u64) {
    let mut h: u64 = 0xcbf29ce484222325;
    let mut sum = 0f64;
    let mut n = 0u64;
    let mut i = 0usize;
    while i + 3 < rgba.len() {
        let (r, g, b) = (rgba[i] as f64, rgba[i + 1] as f64, rgba[i + 2] as f64);
        sum += 0.2126 * r + 0.7152 * g + 0.0722 * b;
        n += 1;
        for k in 0..3 {
            h ^= rgba[i + k] as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
        i += 4 * 7;
    }
    ((sum / n.max(1) as f64 / 255.0) as f32, h)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dests_whitelist() {
        assert_eq!(DESTS.len(), 14);
        for d in DESTS {
            let b = &BGS[bg_index(d.stem).expect(d.stem)];
            assert!(ident_ok(b.set) && ident_ok(b.stem), "{}", d.stem);
            assert!(b.set.ends_with(".set") && d.stem.starts_with(&b.set[..2]));
        }
        let mini = ["ly_3_chaws", "td_3_mnycu", "hh_4_gtc", "ev_0_elvms", "ha_2_intls", "ga_0_elerv", "ha_0_elvos"];
        assert_eq!(DESTS[..MINI_N].iter().map(|d| d.stem).collect::<Vec<_>>(), mini);
        for bad in ["", "Mo.set", "mo\".set", "mo set", "x\nstart_script", "a(b)", &"a".repeat(32)] {
            assert!(!ident_ok(bad), "{:?}", bad);
        }
    }

    #[test]
    fn tour_list_matches_census() {
        assert_eq!(BGS.len(), 259);
        for b in BGS.iter() {
            assert!(ident_ok(b.stem) && ident_ok(b.set) && ident_ok(b.setup));
            assert!(b.key.is_empty() || ident_ok(b.key));
            assert!(b.idx >= 0 && (1..=4).contains(&b.year));
        }
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../reports/step18/CENSIMENTO_259.tsv");
        if let Ok(t) = std::fs::read_to_string(p) {
            let rows: Vec<Vec<&str>> = t.lines().skip(1).map(|l| l.split('\t').collect()).collect();
            assert_eq!(rows.len(), 259);
            for (r, b) in rows.iter().zip(BGS.iter()) {
                assert_eq!((r[0], r[2], r[3], r[1].parse::<u8>().unwrap()), (b.stem, b.set, b.setup, b.year));
                assert_eq!(b.noz, r[7] == "-" || r[7] == "<none>");
            }
        }
        // Verify the 11 distinct setup names in the census table.
        let g = |s: &str| &BGS[bg_index(s).unwrap()];
        for (s, k) in [("hh_2_gtc", "hh_gtc2"), ("hh_3_gtc", "hh_gtc3"), ("hh_4_gtc", "hh_gtc4"), ("hh_5_gtc", "hh_gtc5"), ("mo_4_overhd", "overhead")] {
            assert_eq!(g(s).key, k);
        }
        for (s, i) in [("bb_1_bmpla_oh", 1), ("hb_0_blcsk", 0), ("hf_3_diarv", 3), ("lb_2_ortho", 2), ("lb_3_ortho", 3), ("lr_0_rstbg", 0)] {
            assert_eq!((g(s).key, g(s).idx), ("", i), "{}", s);
        }
        assert_eq!(BGS.iter().filter(|b| b.key.is_empty()).count(), 6);
        assert_eq!(BGS.iter().filter(|b| b.noz).count(), 27);
        assert_eq!((1..=4).map(|a| list_of(a).len()).sum::<usize>(), 259);
    }

    #[test]
    fn scene_ok_rules() {
        assert!(scene_ok("mo_0_ddtws", true, 2));
        assert!(!scene_ok("mo_0_ddtws", true, 1));
        assert!(scene_ok("rp_0_rmpws", true, 1), "Z-less rp_0 is not a menu");
        assert!(scene_ok("td_3_mnycu", true, 1));
        assert!(scene_ok("mo_0_ddtws", false, 0));
        assert!(!scene_ok("", false, 2));
    }

    #[test]
    fn lua_text() {
        assert_eq!(cmd_of(REQ_NONE), None);
        assert_eq!(cmd_of(1), Some(Cmd::Go(0)));
        assert_eq!(cmd_of(14), Some(Cmd::Go(13)));
        assert_eq!(cmd_of(15), None);
        assert_eq!(cmd_of(200), Some(Cmd::Tour(0)));
        assert_eq!(cmd_of(204), Some(Cmd::Tour(4)));
        assert_eq!(cmd_of(205), Some(Cmd::Resume));
        assert_eq!(cmd_of(206), Some(Cmd::Stop));
        assert_eq!(cmd_of(207), Some(Cmd::Tour(LIST_RECOVER)));
        assert!(lua_for(Cmd::Resolve, 1).is_none() && lua_for(Cmd::Tour(0), 1).is_none());
        let g = lua_for(Cmd::Go(2), 7).unwrap(); // hh_4_gtc
        assert!(g.starts_with("retrorbis_tp_seq = 7\nretrorbis_tp_status = \"#7 queued\"\nretrorbis_tp_force = 0\nretrorbis_tp_set = \"hh.set\"\nretrorbis_tp_key = \"hh_gtc4\"\n"), "{}", g);
        assert!(g.contains("cameraman_disabled = TRUE") && g.contains("GetCurrentSetup(s.setFile)") && g.contains("reapplied") && g.contains("retrorbis_tp_origin_setup"));
        assert!(g.trim_end().ends_with("start_script(retrorbis_tp_go)"));
        let x = lua_for(Cmd::Bg(bg_index("lb_3_ortho").unwrap()), 8).unwrap();
        assert!(x.contains("retrorbis_tp_key = \"\"\nretrorbis_tp_idx = 3\nretrorbis_tp_ref = \"lb_modws\"\nretrorbis_tp_refidx = 0\n"));
        let b = lua_for(Cmd::Back, 9).unwrap();
        assert!(b.contains("retrorbis_tp_idx = retrorbis_tp_origin_setup") && b.contains("cameraman_disabled = retrorbis_tp_cam0") && b.contains("v.cameraman_disabled = FALSE") && b.contains("retrorbis_tp_nocam = 0"));
        for s in [&g, &x, &b] {
            assert!(!s.contains("Saves") && !s.contains("WriteRegistryValue") && !s.contains("dofile"));
            assert_eq!(s.matches("function retrorbis_tp_go()").count(), 1);
            let body_end = s.find("\nend\n").unwrap();
            assert!(!s[body_end..].contains("switch_to_set"));
            assert_eq!(s.matches('(').count(), s.matches(')').count());
            assert_eq!(s.matches('"').count() % 2, 0);
            let opens = s.matches(" then").count() + s.matches(" do\n").count() + s.matches("function ").count();
            let ends = s.split(|c: char| !c.is_ascii_alphanumeric() && c != '_').filter(|w| *w == "end").count();
            assert_eq!(opens, ends, "{}", s);
        }
        assert_eq!(status_seq("#12 ok hh.set setup hh_gtc4 (key) expected 4 read 4"), Some((12, "ok hh.set setup hh_gtc4 (key) expected 4 read 4")));
        assert_eq!(status_seq("ok legacy without sequence"), None);
        assert_eq!(status_setup("ok hh.set setup hh_gtc4 (key) expected 4 read 4"), Some((4, 4)));
        assert_eq!(status_setup("ok ly.set setup ly_chaws (key, reapplied) expected 3 read -1"), Some((3, -1)));
    }

    #[test]
    fn gate_items_progress() {
        let mut g = Gate::new();
        assert!(g.ready(0) && g.allow(10_000));
        assert!(!g.ready(11_999) && !g.allow(11_999));
        assert!(g.allow(12_000));
        let it = items(1024);
        assert!(it.ends_with(&[0, 0]));
        assert_eq!(it.iter().filter(|b| **b == 0).count(), DESTS.len() + 1);
        assert_eq!(parse_progress("list year2\npos 17\n"), Some((2, 17)));
        assert_eq!(parse_progress("list all\npos 0\n"), Some((0, 0)));
        assert_eq!(parse_progress("list year9\npos 1\n"), None);
        assert_eq!(shot_base(0), "001_ac_0_cnvws");
    }

    fn info(luma: f32, dup: bool) -> ShotInfo {
        ShotInfo { luma, dup, w: 2560, h: 1440, winw: 2560, winh: 1440, png: true, mask: true, mask_na: false }
    }

    /// Tour simulator: mimics jump, entry background, target background, and capture across 3 Year 3 rooms.
    #[test]
    fn tour_twin() {
        let mut tr = Tour::new(3, 0, 100);
        let list = tr.list.clone();
        assert_eq!(list.len(), 38);
        let mut now = 1000u64;
        let mut frame = 0u32;
        let mut room = "mo_0_ddtws".to_string();
        let mut status = String::new();
        let mut rows = Vec::new();
        let mut gate = Gate::new();
        let mut busy_until = 0u64;
        let mut pending_shot: Option<String> = None;
        let mut minimized = false;
        let mut shots = Vec::new();
        let mut later: Option<(u64, String)> = None;
        for step in 0..4000 {
            now += 16;
            if let Some((t, r)) = later.clone() {
                if now >= t {
                    room = r;
                    later = None;
                }
            }
            frame += if minimized { 0 } else { 1 };
            if step == 300 { minimized = true; }
            if step == 500 { minimized = false; }
            let si = if pending_shot.is_some() && now >= busy_until { pending_shot.take(); Some(info(0.3, false)) } else { None };
            let t = Tick { now_ms: now, frame, room: &room, scene_ok: true, minimized, focus: true, gate_ready: gate.ready(now), shot_busy: now < busy_until, status: Some(&status), shot_info: si, hd_evt: 0, hd_unknown: false, video: false };
            for a in tr.tick(&t) {
                match a {
                    Act::Go(i, seq, _) => {
                        assert!(gate.allow(now), "at most one command every 2 s");
                        // Game transitions through entry room then target room with expected == read.
                        room = format!("{}_ingresso", &BGS[i].set[..2]);
                        status = format!("#{} ok {} setup {} (key) expected 1 read 1", seq, BGS[i].set, BGS[i].key);
                        later = Some((now + 300, BGS[i].stem.to_string()));
                    }
                    Act::Shot(n) => { shots.push(n); busy_until = now + 700; pending_shot = Some(String::new()); }
                    Act::Row(r) => rows.push(r),
                    Act::Finished => {}
                    _ => {}
                }
            }
            if rows.len() >= 3 {
                let a = tr.stop("test");
                assert!(a.contains(&Act::Back) && a.contains(&Act::Progress(3, "year3".into())));
                break;
            }
        }
        assert_eq!(rows.len(), 3);
        assert!(rows.iter().all(|r| r.split('\t').nth(7) == Some("✅")), "{:?}", rows);
        assert_eq!(shots[0], shot_base(list[0]));
        assert_eq!(rows[0].split('\t').count(), TSV_HEAD.split('\t').count());
    }

    #[test]
    fn shot_stats_black_and_dup() {
        let black = vec![0u8; 64 * 64 * 4];
        let (l, h1) = shot_stats(&black);
        assert!(l < BLACK_LUMA);
        let mut grey = vec![128u8; 64 * 64 * 4];
        let (l2, h2) = shot_stats(&grey);
        assert!((l2 - 0.502).abs() < 0.01 && h1 != h2);
        assert_eq!(shot_stats(&grey).1, h2, "identical image yields identical fingerprint");
        grey[0] = 129;
        assert_ne!(shot_stats(&grey).1, h2);
    }

    #[test]
    fn classify_shot() {
        let ok = Some("ok mo.set setup mo_ddtws (key) expected 0 read 0");
        assert_eq!(classify(true, true, ok, Some(&info(0.3, false))).0, '✅');
        assert_eq!(classify(true, true, ok, Some(&info(0.01, false))).0, '❓');
        assert_eq!(classify(true, true, ok, Some(&info(0.3, true))).0, '❓');
        assert_eq!(classify(false, false, ok, Some(&info(0.3, false))).0, '❌');
        assert_eq!(classify(true, true, Some("ok x (key) expected 3 read 1"), Some(&info(0.3, false))).0, '❓');
        assert_eq!(classify(true, true, ok, None).0, '❓');
    }

    /// timeout: background never seen -> capture `_x` and failed, then continue
    #[test]
    fn tour_timeout_goes_on() {
        let mut tr = Tour::new(1, 0, 0);
        let mut now = 1000;
        let mut f = 0;
        let mut acts = Vec::new();
        for _ in 0..2000 {
            now += 16;
            f += 1;
            let t = Tick { now_ms: now, frame: f, room: "zz_0_other", scene_ok: true, minimized: false, focus: false, gate_ready: true, shot_busy: false, status: None, shot_info: None, hd_evt: 0, hd_unknown: false, video: false };
            acts.extend(tr.tick(&t));
            if tr.pos >= 1 { break; }
        }
        assert!(acts.iter().any(|a| matches!(a, Act::Shot(n) if n.ends_with("_x"))));
        assert!(acts.iter().any(|a| matches!(a, Act::Row(r) if r.split('\t').nth(7) == Some("❌"))));
        assert!(acts.iter().any(|a| matches!(a, Act::Log(l) if l.contains("focus"))));
    }

    /// `movie in progress` does not consume the list: it waits, retries the same background with override (6 s) and force (12 s)
    #[test]
    fn tour_blocked_cutscene_waits_and_retries() {
        let mut tr = Tour::new(1, 10, 0); // bd_0_beacu (index 10 of the list all) = background of the case real
        let mut now = 1000u64;
        let mut frame = 0u32;
        let mut gate = Gate::new();
        let mut room = "bb_1_bmpla_oh".to_string();
        let mut status = String::new();
        let mut gos: Vec<(usize, u32, u8)> = Vec::new();
        let mut rows: Vec<String> = Vec::new();
        let mut shots = 0;
        let mut pending: Option<u64> = None;
        let mut busy_until = 0u64;
        for _ in 0..6000 {
            now += 16;
            frame += 1;
            if let Some(t) = pending {
                if now >= t {
                    pending = None;
                    room = BGS[gos.last().unwrap().0].stem.to_string();
                }
            }
            let si = if shots > 0 && now >= busy_until && busy_until != 0 { busy_until = 0; Some(ShotInfo { luma: 0.3, dup: false, w: 1920, h: 1080, winw: 1920, winh: 1080, png: true, mask: true, mask_na: false }) } else { None };
            let t = Tick { now_ms: now, frame, room: &room, scene_ok: true, minimized: false, focus: true, gate_ready: gate.ready(now), shot_busy: busy_until != 0 && now < busy_until, status: Some(&status), shot_info: si, hd_evt: 0, hd_unknown: false, video: false };
            for a in tr.tick(&t) {
                match a {
                    Act::Go(i, seq, force) => {
                        assert!(gate.allow(now));
                        gos.push((i, seq, force));
                        // the game: movie hanging until forced (level 2); level 1 is not enough
                        if force >= 2 {
                            status = format!("#{} ok {} setup {} (key) expected 0 read 0 unlocked forced", seq, BGS[i].set, BGS[i].key);
                            pending = Some(now + 300);
                        } else {
                            status = format!("#{} rejected: movie playing{}", seq, if force == 1 { " (override is not enough)" } else { "" });
                        }
                    }
                    Act::Shot(_) => { shots += 1; busy_until = now + 700; }
                    Act::Row(r) => rows.push(r),
                    _ => {}
                }
            }
            if !rows.is_empty() {
                break;
            }
        }
        assert_eq!(rows.len(), 1, "single row per background, list not burned");
        let c: Vec<&str> = rows[0].split('\t').collect();
        assert_eq!(c[1], BGS[tr.list[10]].stem);
        assert_eq!(c[7], "✅", "{:?}", rows);
        assert!(c[8].contains("movie playing") && c[8].contains("level 2"), "{:?}", c[8]);
        assert!(c[12] == "0" && c[11] == "0", "expected/read parsed even with unlocked suffix: {:?}", c);
        // all commands were for the same background, levels 0 then 1 then 2, one command every >= 2 s
        assert!(gos.iter().all(|g| g.0 == gos[0].0));
        let lv: Vec<u8> = gos.iter().map(|g| g.2).collect();
        assert!(lv.windows(2).all(|w| w[0] <= w[1]) && lv[0] == 0 && *lv.last().unwrap() == 2 && lv.contains(&1), "{:?}", lv);
        assert!(gos.len() >= 5 && gos.len() <= 9, "{:?}", lv);
        assert_eq!(tr.pos, 11);
        assert_eq!(tr.ok, 1);
    }

    /// if even force is not enough (30 s) the background is ⏭ (not ❌) and it goes on
    #[test]
    fn tour_blocked_cutscene_skips_after_timeout() {
        let mut tr = Tour::new(1, 0, 0);
        let mut now = 1000u64;
        let mut frame = 0;
        let mut gate = Gate::new();
        let mut status = String::new();
        let mut rows = Vec::new();
        for _ in 0..4000 {
            now += 16;
            frame += 1;
            let t = Tick { now_ms: now, frame, room: "ac_0_cnvws", scene_ok: true, minimized: false, focus: true, gate_ready: gate.ready(now), shot_busy: false, status: Some(&status), shot_info: None, hd_evt: 0, hd_unknown: false, video: false };
            for a in tr.tick(&t) {
                match a {
                    Act::Go(_, seq, _) => { assert!(gate.allow(now)); status = format!("#{} rejected: movie playing (override is not enough)", seq); }
                    Act::Row(r) => rows.push(r),
                    _ => {}
                }
            }
            if !rows.is_empty() { break; }
        }
        assert_eq!(rows.len(), 1);
        let c: Vec<&str> = rows[0].split('\t').collect();
        assert_eq!(c[7], "⏭");
        assert!(c[8].starts_with("skipped: movie playing"));
        assert_eq!((tr.skip, tr.bad, tr.pos), (1, 0, 1));
    }

    #[test]
    fn status_final_and_lua() {
        assert!(!status_final("#3 queued") && !status_final("#3 start ac.set") && !status_final("#3 step current_setup 2") && !status_final("#3 step movie unlock 1"));
        assert!(status_final("#3 ok ac.set setup x (key) expected 0 read 0") && status_final("#3 rejected: movie playing") && !status_final("without number"));
        assert_eq!(status_setup("ok ac.set setup x (key) expected 4 read 4 unlocked forced"), Some((4, 4)));
        let g = lua_bg_f(&BGS[0], 5, 2).unwrap();
        assert!(g.contains("retrorbis_tp_force = 2") && g.contains("call_override") && g.contains("retrorbis_tp_stoplist") && g.contains("cutSceneLevel = 0") && g.contains("unlocked"));
        assert!(lua_bg(&BGS[0], 5).unwrap().contains("retrorbis_tp_force = 0"));
        let b = lua_for(Cmd::Back, 9).unwrap();
        assert!(b.contains("retrorbis_tp_force = 2"));
        for s in [&g, &b] {
            assert!(!s.contains("Saves") && !s.contains("WriteRegistryValue") && !s.contains("dofile"));
        }
    }

 // ------------------------------------------------------------ reusable game twin
    struct Sim {
        now: u64,
        frame: u32,
        room: String,
        later: Option<(u64, String)>,
        status: String,
        gate: Gate,
        scene_ok: bool,
        busy_until: u64,
        shot_open: bool,
        mask_at: u64,
        hd_evt: u32,
        hd_unknown: bool,
        video: bool,
        rows: Vec<String>,
        logs: Vec<String>,
        gos: Vec<(usize, u32, u8, i32)>,
        progress: Vec<(usize, String)>,
        finished: bool,
    }

    impl Sim {
        fn new(room: &str) -> Sim {
            Sim { now: 1000, frame: 0, room: room.into(), later: None, status: String::new(), gate: Gate::new(), scene_ok: true, busy_until: 0, shot_open: false, mask_at: 0, hd_evt: 0, hd_unknown: false, video: false, rows: vec![], logs: vec![], gos: vec![], progress: vec![], finished: false }
        }
        /// `game(sim, i, seq, force, alt)`: simulated game response to a jump.
        fn run(&mut self, tr: &mut Tour, steps: usize, rows: usize, game: &mut dyn FnMut(&mut Sim, usize, u32, u8, i32)) {
            for _ in 0..steps {
                self.now += 16;
                self.frame += 1;
                if let Some((t, r)) = self.later.clone() {
                    if self.now >= t {
                        self.room = r;
                        self.later = None;
                    }
                }
                let busy = self.busy_until != 0 && self.now < self.busy_until;
                let si = if self.shot_open && !busy { Some(ShotInfo { luma: 0.3, dup: false, w: 1920, h: 1080, winw: 1920, winh: 1080, png: true, mask: self.now >= self.mask_at, mask_na: false }) } else { None };
                let room = self.room.clone();
                let status = self.status.clone();
                let t = Tick { now_ms: self.now, frame: self.frame, room: &room, scene_ok: self.scene_ok, minimized: false, focus: true, gate_ready: self.gate.ready(self.now), shot_busy: busy, status: Some(&status), shot_info: si, hd_evt: self.hd_evt, hd_unknown: self.hd_unknown, video: self.video };
                for a in tr.tick(&t) {
                    match a {
                        Act::Go(i, seq, f) => { assert!(self.gate.allow(self.now)); self.gos.push((i, seq, f, -1)); game(self, i, seq, f, -1); }
                        Act::GoAlt(i, seq, f, alt) => { assert!(self.gate.allow(self.now)); self.gos.push((i, seq, f, alt)); game(self, i, seq, f, alt); }
                        Act::Shot(_) => { self.busy_until = self.now + 700; self.shot_open = true; }
                        Act::Row(r) => { self.rows.push(r); self.shot_open = false; }
                        Act::Log(l) => self.logs.push(l),
                        Act::Progress(p, l) => self.progress.push((p, l)),
                        Act::Finished => self.finished = true,
                        Act::Back => {}
                    }
                }
                if self.rows.len() >= rows || self.finished {
                    break;
                }
            }
        }
    }

    fn col(r: &str, n: usize) -> String {
        r.split('\t').nth(n).unwrap_or("").to_string()
    }

    /// Recovery list: 13 rooms in full-list order, always starting from 0, resumable via recovery list.
    #[test]
    fn recovery_list() {
        let l = list_of(LIST_RECOVER);
        assert_eq!(l.len(), 13);
        assert_eq!(RECUPERO.len(), 13);
        let stems: Vec<&str> = l.iter().map(|i| BGS[*i].stem).collect();
        assert_eq!(stems, RECUPERO.to_vec(), "all stems exist in table in full-list order");
        assert!(l.windows(2).all(|w| w[0] < w[1]));
        assert_eq!(list_name(LIST_RECOVER), "recovery");
        assert_eq!(parse_progress("list recovery\npos 4\n"), Some((LIST_RECOVER, 4)));
        let tr = Tour::new(LIST_RECOVER, 0, 0);
        assert_eq!((tr.list.len(), tr.pos), (13, 0));
        assert!(tr.status().contains("recovery 0/13: bd_2_damha"), "{}", tr.status());
        assert!(label(Cmd::Tour(LIST_RECOVER)).contains("13 rooms"));
    }

    /// Lua with the alternative index, return without an alternative index, balanced Lua
    #[test]
    fn lua_alt_index() {
        let b = &BGS[bg_index("tg_0_gtkws").unwrap()];
        let g = lua_bg_fa(b, 5, 0, 2).unwrap();
        assert!(g.contains("retrorbis_tp_alt = 2\n") && g.contains("alt index"));
        assert!(lua_bg_f(b, 5, 0).unwrap().contains("retrorbis_tp_alt = -1\n"));
        assert!(lua_for_fa(Cmd::Bg(bg_index("tg_0_gtkws").unwrap()), 5, 3, 1).unwrap().contains("retrorbis_tp_force = 2\n"), "level 3 reaches Lua as 2");
        assert!(lua_for(Cmd::Back, 9).unwrap().contains("retrorbis_tp_alt = -1"));
        let ends = LUA_GO.matches("end").count();
        let opens = LUA_GO.matches(" then").count() + LUA_GO.matches(" do\n").count() + LUA_GO.matches("function ").count();
        assert_eq!(opens, ends);
        assert!(!g.contains("Saves") && !g.contains("dofile"));
    }

    /// forced unlock without a room change -> skipped immediately (well before 30 s), then continue
    #[test]
    fn trap_force_no_room_change() {
        let mut tr = Tour::new(LIST_RECOVER, 0, 0); // bd_2_damha
        let mut sim = Sim::new("bd_1_bmpla");
        sim.run(&mut tr, 5000, 1, &mut |s, _i, seq, f, _| {
            s.status = if f >= 2 { format!("#{} step movie unlock 2", seq) } else { format!("#{} rejected: movie playing", seq) };
        });
        assert_eq!(sim.rows.len(), 1);
        assert_eq!(col(&sim.rows[0], 7), "⏭");
        assert!(col(&sim.rows[0], 8).contains("trap, forced unlock without room change"), "{}", sim.rows[0]);
        let ms: u64 = col(&sim.rows[0], 14).parse().unwrap();
        assert!(ms <= TRAP_FORCE_MS + 1000, "skip arrives shortly after forced jump: {} ms", ms);
        assert_eq!(tr.pos, 1);
    }

    /// Lua stuck on switch_to_set (again after ps_4_intro) and room unchanged -> skipped at 10 s, not a timeout failure at 15 s
    #[test]
    fn trap_switch_stall() {
        let mut tr = Tour::new(LIST_RECOVER, 4, 0); // re_0_estla
        assert_eq!(BGS[tr.list[4]].stem, "re_0_estla");
        let mut sim = Sim::new("ps_4_intro");
        sim.run(&mut tr, 5000, 1, &mut |s, _i, seq, _f, _| s.status = format!("#{} step switch_to_set re.set", seq));
        assert_eq!(col(&sim.rows[0], 7), "⏭");
        assert!(col(&sim.rows[0], 8).contains("Lua stalled"), "{}", sim.rows[0]);
        assert_eq!((tr.skip, tr.bad), (1, 0));
    }

    /// No 3D scene: wait 20 s, try one forced jump (level 3), then skip; stop after 3 consecutive skips saving progress.
    #[test]
    fn no_scene_wait_then_skip() {
        let mut tr = Tour::new(LIST_RECOVER, 0, 0);
        let mut sim = Sim::new("menu");
        sim.scene_ok = false;
        sim.run(&mut tr, 20000, 10, &mut |s, _i, seq, _f, _| s.status = format!("#{} start x.set", seq));
        assert_eq!(sim.rows.len(), NOSCENE_STOP as usize, "{:?}", sim.rows);
        assert!(sim.rows.iter().all(|r| col(r, 7) == "⏭" && col(r, 8).contains("no 3D scene")));
        assert!(sim.gos.iter().all(|g| g.2 == 3), "only forced jumps outside scene: {:?}", sim.gos);
        assert_eq!(sim.gos.len(), NOSCENE_STOP as usize);
        assert!(sim.finished && sim.logs.iter().any(|l| l.contains("STOPPED") && l.contains("ha_2_intls")));
        assert_eq!(sim.progress.last(), Some(&(3, "recovery".to_string())));
        // First jump only after 20 s wait.
        assert!(sim.logs.iter().any(|l| l.contains("no 3D scene for 20 s")));
    }

    /// If forced jump outside 3D scene succeeds, background is captured normally.
    #[test]
    fn no_scene_forced_jump_works() {
        let mut tr = Tour::new(LIST_RECOVER, 0, 0);
        let mut sim = Sim::new("menu");
        sim.scene_ok = false;
        sim.run(&mut tr, 20000, 1, &mut |s, i, seq, _f, _| {
            s.status = format!("#{} ok {} setup {} (key) expected 1 read 1", seq, BGS[i].set, BGS[i].key);
            s.later = Some((s.now + 300, BGS[i].stem.to_string()));
            s.scene_ok = true;
        });
        assert_eq!(col(&sim.rows[0], 7), "✅", "{:?}", sim.rows);
    }

    /// Lua confirms set and setup, a scene with an HD background unknown to the table (room name does not change) -> ok with a note
    #[test]
    fn lua_ok_hd_unknown() {
        let mut tr = Tour::new(LIST_RECOVER, 3, 0); // lw_0_bwnws
        assert_eq!(BGS[tr.list[3]].stem, "lw_0_bwnws");
        let mut sim = Sim::new("do_2_dorws");
        sim.run(&mut tr, 5000, 1, &mut |s, i, seq, _f, _| {
            s.status = format!("#{} ok {} setup {} (key) expected 0 read 0", seq, BGS[i].set, BGS[i].key);
            s.hd_evt += 1;
            s.hd_unknown = true;
        });
 // no longer ok but `to check` (before: ok with a note)
        assert_eq!(col(&sim.rows[0], 7), "👁", "{:?}", sim.rows);
        assert!(col(&sim.rows[0], 8).contains("review: HD background unrecognized"), "{}", sim.rows[0]);
        assert!(col(&sim.rows[0], 8).contains("'do_2_dorws' (another background)"), "{}", sim.rows[0]);
        assert_eq!((tr.ok, tr.look), (0, 1));
        assert!(tr.status().contains("👁 1"), "{}", tr.status());
        // Without a new HD upload after jump, no ok: remains timeout.
        let mut tr = Tour::new(LIST_RECOVER, 3, 0);
        let mut sim = Sim::new("do_2_dorws");
        sim.hd_unknown = true;
        sim.run(&mut tr, 5000, 1, &mut |s, i, seq, _f, _| s.status = format!("#{} ok {} setup {} (key) expected 0 read 0", seq, BGS[i].set, BGS[i].key));
        assert_eq!(col(&sim.rows[0], 7), "❌", "{:?}", sim.rows);
    }

    /// Swapped tg/th setups: tries alternate setup index and captures the requested background.
    #[test]
    fn swapped_setup_retries_alt() {
        let mut tr = Tour::new(LIST_RECOVER, 9, 0); // tg_0_gtkws
        assert_eq!(BGS[tr.list[9]].stem, "tg_0_gtkws");
        let mut sim = Sim::new("tg_2_cofws");
        // the game: index 1 shows tg_0, index 0 shows tg_1 (swapped); the key tg_gtkws gives 0
        sim.run(&mut tr, 8000, 1, &mut |s, _i, seq, _f, alt| {
            let n = if alt >= 0 { alt } else { 0 };
            s.status = format!("#{} ok tg.set setup tg_gtkws ({}) expected {} read {}", seq, if alt >= 0 { "alt index" } else { "key" }, n, n);
            let shown = match n { 0 => "tg_1_trkla", 1 => "tg_0_gtkws", 2 => "tg_2_cofws", _ => "tg_3_oh" };
            s.later = Some((s.now + 300, shown.to_string()));
        });
        assert_eq!(col(&sim.rows[0], 7), "✅", "{:?} {:?}", sim.rows, sim.gos);
        assert!(col(&sim.rows[0], 8).contains("alt setup index 1"), "{}", sim.rows[0]);
        assert!(sim.gos.iter().any(|g| g.3 == 1));
        assert!(sim.gos.len() <= 1 + ALT_MAX);
    }

    /// If no alternate setup index matches, stops after ALT_MAX attempts (no infinite loop).
    #[test]
    fn swapped_setup_gives_up() {
        let mut tr = Tour::new(LIST_RECOVER, 9, 0);
        let mut sim = Sim::new("tg_2_cofws");
        sim.run(&mut tr, 20000, 1, &mut |s, _i, seq, _f, alt| {
            let n = alt.max(0);
            s.status = format!("#{} ok tg.set setup tg_gtkws (x) expected {} read {}", seq, n, n);
            s.later = Some((s.now + 300, "tg_3_oh".to_string()));
        });
        assert_eq!(sim.rows.len(), 1);
        assert_eq!(col(&sim.rows[0], 7), "❌");
        assert!(sim.gos.len() <= 1 + ALT_MAX, "{:?}", sim.gos);
    }

    /// Mask written shortly after PNG does not trigger false `mask missing`.
    #[test]
    fn mask_written_late() {
        let mut tr = Tour::new(LIST_RECOVER, 2, 0); // do_2_dorws
        let mut sim = Sim::new("do_1_dorla");
        sim.mask_at = u64::MAX;
        sim.run(&mut tr, 5000, 1, &mut |s, i, seq, _f, _| {
            s.status = format!("#{} ok {} setup {} (key) expected 2 read 2", seq, BGS[i].set, BGS[i].key);
            s.later = Some((s.now + 300, BGS[i].stem.to_string()));
            s.mask_at = s.now + 300 + 1500 + 700 + 2000; // mask on disk 2 s after the PNG
        });
        assert_eq!(col(&sim.rows[0], 7), "✅");
        assert!(!col(&sim.rows[0], 8).contains("mask missing"), "{}", sim.rows[0]);
        assert_eq!(col(&sim.rows[0], 22), "1");
        // Mask never written: note persists after wait.
        let mut tr = Tour::new(LIST_RECOVER, 2, 0);
        let mut sim = Sim::new("do_1_dorla");
        sim.mask_at = u64::MAX;
        sim.run(&mut tr, 5000, 1, &mut |s, i, seq, _f, _| {
            s.status = format!("#{} ok {} setup {} (key) expected 2 read 2", seq, BGS[i].set, BGS[i].key);
            s.later = Some((s.now + 300, BGS[i].stem.to_string()));
        });
        assert!(col(&sim.rows[0], 8).contains("mask missing"));
    }

    #[test]
    fn light_list() {
        let l = list_of(LIST_LIGHT);
        assert_eq!(l.len(), LEGGERO_S3.len(), "every light-tour entry exists in BGS");
        assert!(l.iter().all(|i| BGS[*i].year == 1), "year 1 only");
        for s in ["do_0_cnrla", "do_2_dorws", "gs_0_ofcha", "lr_0_rstbg", "sp_0_webws", "tu_0_dorcu", "ha_0_elvos"] {
            assert!(LEGGERO_S3.contains(&s), "{} in light list", s);
        }
        let mut u = LEGGERO_S3.to_vec();
        u.sort();
        u.dedup();
        assert_eq!(u.len(), LEGGERO_S3.len(), "no duplicates");
        assert_eq!(cmd_of(REQ_LIGHT), Some(Cmd::Tour(LIST_LIGHT)));
        assert_eq!(list_name(LIST_LIGHT), "light");
        assert_eq!(parse_progress("list light\npos 4\n"), Some((LIST_LIGHT, 4)));
        assert_eq!(cmd_of(REQ_RECOVER), Some(Cmd::Tour(LIST_RECOVER)));
    }

    #[test]
    fn counts_summed_on_resume() {
        let t = progress_text("year1", 7, Some([4, 1, 2, 1, 3]));
        assert_eq!(parse_progress(&t), Some((1, 7)));
        assert_eq!(parse_counts(&t), Some([4, 1, 2, 1, 3]));
        assert_eq!(parse_counts("list year1\npos 7\n"), None, "legacy file without counts restarts from 0");
        assert_eq!(parse_counts("counts 1 2 3 4\n"), Some([1, 2, 3, 0, 4]));
        let mut tr = Tour::new(1, 7, 0);
        tr.add_counts([4, 1, 2, 1, 3]);
        assert_eq!(tr.counts(), [4, 1, 2, 1, 3]);
        assert!(tr.status().contains("(ok 4, bad 1, ? 2, 👁 1, skip 3)"), "{}", tr.status());
        let a = tr.stop("test");
        assert!(a.contains(&Act::Progress(7, "year1".into())));
    }

    #[test]
    fn closeup_restart_jumps_at_once() {
        // Resuming on a close-up (re_4_velcu, no 3D scene): forced jump immediately, no 20 s wait.
        let i = bg_index("re_5_mnycu").unwrap();
        let pos = list_of(1).iter().position(|x| *x == i).unwrap();
        let mut tr = Tour::new(1, pos, 0);
        let mut sim = Sim::new("re_4_velcu");
        sim.scene_ok = false;
        sim.run(&mut tr, 5, 1, &mut |s, _i, _seq, _f, _| {
            s.scene_ok = true;
        });
        assert!(!sim.gos.is_empty(), "no jump in first 5 ticks (80 ms): {:?}", sim.logs);
        assert_eq!(sim.gos[0].2, 3, "forced jump outside scene");
        assert!(sim.logs.iter().any(|l| l.contains("close-up") && l.contains("immediate")), "{:?}", sim.logs);
        assert!(is_closeup("re_4_velcu") && is_closeup("al_1_ropla") && !is_closeup("ha_0_elvos"));
    }

    #[test]
    fn video_restart_and_f10_wait_text() {
        let mut tr = Tour::new(1, 0, 0);
        let mut sim = Sim::new("ha_0_elvos");
        sim.scene_ok = false;
        sim.video = true;
        sim.run(&mut tr, 400, 1, &mut |s, _i, _seq, _f, _| {
            s.scene_ok = true;
            s.video = false;
        });
        assert!(!sim.gos.is_empty() && sim.gos[0].2 == 3, "{:?}", sim.gos);
        assert!(sim.logs.iter().any(|l| l.contains("movie") && l.contains("immediate")), "{:?}", sim.logs);
        // menu or inventory (normal room, no movie): wait, and F10 shows the seconds
        let mut tr = Tour::new(1, 0, 0);
        let mut sim = Sim::new("ha_0_elvos");
        sim.scene_ok = false;
        sim.run(&mut tr, 400, 1, &mut |_, _, _, _, _| {});
        assert!(sim.gos.is_empty(), "no jump before 20 s");
        let st = tr.status();
        assert!(st.contains("waiting: 3D scene") && st.contains("s of 20"), "{}", st);
        let mut tr = Tour::new(1, 0, 0);
        let mut sim = Sim::new("re_4_velcu");
        sim.scene_ok = false;
        sim.run(&mut tr, 3, 1, &mut |_, _, _, _, _| {});
        assert!(tr.status().contains("waiting: close-up, 0 s of 20"), "{}", tr.status());
    }

    #[test]
    fn mask_not_applicable() {
        let mut s = info(0.3, false);
        s.mask = false;
        s.mask_na = true;
        let (e, m) = classify(true, true, Some("ok x.set setup y (key) expected 1 read 1"), Some(&s));
        assert_eq!(e, '✅');
        assert!(m.contains("mask not applicable") && !m.contains("missing"), "{}", m);
        s.mask_na = false;
        let (_, m) = classify(true, true, Some("ok x.set setup y (key) expected 1 read 1"), Some(&s));
        assert!(m.contains("mask missing"), "{}", m);
    }

    /// Request 1000+i jumps to single background i; out-of-range ignored; existing codes untouched.
    #[test]
    fn single_bg_request_plumbing() {
        assert_eq!(cmd_of(REQ_BG), Some(Cmd::Bg(0)));
        assert_eq!(cmd_of(REQ_BG + 258), Some(Cmd::Bg(258)));
        assert_eq!(cmd_of(REQ_BG + 259), None);
        assert_eq!(cmd_of(REQ_BG - 1), None);
        assert_eq!(cmd_of(REQ_LIGHT), Some(Cmd::Tour(LIST_LIGHT)));
        assert_eq!(cmd_of(1), Some(Cmd::Go(0)));
        let i = bg_index("cc_0_intws").unwrap();
        let c = cmd_of(REQ_BG + i as i32).unwrap();
        assert_eq!(c, Cmd::Bg(i));
        let lua = lua_for(c, 7).unwrap();
        assert!(lua.contains("retrorbis_tp_set = \"cc.set\"") && lua.contains("start_script(retrorbis_tp_go)"));
        assert!(label(c).contains("cc_0_intws"));
    }

    /// Navigator per-year counts (259 / 79 / 90 / 38 / 52) and case-insensitive substring filter.
    #[test]
    fn single_bg_year_and_text_filter() {
        let n: Vec<usize> = (0..=4).map(|a| bg_filter(a, "").len()).collect();
        assert_eq!(n, vec![259, 79, 90, 38, 52]);
        let lo2 = bg_filter(0, "LO_2");
        assert!(lo2.iter().all(|&i| BGS[i].stem.starts_with("lo_2")) && !lo2.is_empty());
        assert!(bg_filter(2, "cc_").iter().all(|&i| BGS[i].year == 2 && BGS[i].stem.starts_with("cc_")));
        assert!(bg_filter(1, "cc_").is_empty(), "cc belongs to Year 2");
        assert!(bg_filter(0, "zz_nessuno").is_empty());
        assert!(!bg_filter(0, " mo_ ").is_empty(), "spaces ignored");
    }

    /// Panel list builds all 259 entries in BGS order within the 6144-byte buffer.
    #[test]
    fn single_bg_items_fit_and_order() {
        let v = bg_items(6144);
        assert!(v.len() <= 6144 && v.ends_with(&[0, 0]));
        let e: Vec<&[u8]> = v[..v.len() - 2].split(|b| *b == 0).collect();
        assert_eq!(e.len(), 259);
        for (i, x) in e.iter().enumerate() {
            let s = std::str::from_utf8(x).unwrap();
            assert_eq!(s, format!("{}\t{}\t{}", BGS[i].year, BGS[i].stem, BGS[i].set));
        }
        assert_eq!(bg_items(100), vec![0, 0], "too small: returns empty list, never truncated mid-entry");
    }

}
