// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
//! retrorbis-grim-loader — our mod loader for Grim Fandango Remastered (32-bit exe).
//!
//! Form: DLL that presents itself as `glu32.dll` and exports all 52 symbols of the system glu32
//! (forwarded lazily; the exe imports one, opengl32.dll imports ten) and, on load, hooks (if all the
//! checks pass) the game file-open function for name-based asset overrides and,
//! optionally, texture upload hooks to replace 640x480 backgrounds with HD assets.
//! All custom code, zero external crates. The byte patterns are written by us
//! against the target game executable (MD5 below) and standalone in-tree.

pub mod anim;
pub mod animpatch;
pub mod bgtable;
pub mod config;
pub mod dds;
pub mod diag;
pub mod depthfix;
pub mod fade; // ~300 ms smoothstep dissolve on look switches
pub mod fx;
pub mod hold;
pub mod lights;
pub mod nextgen;
pub mod master;
/// (diagnostic): material-open log (toml log_materials)
pub mod matlog;
pub mod particles;
pub mod modindex;
pub mod moviediag;
/// effects on the movies in the list (Intro): recognition, state, 16:9 curve in the quad shader
pub mod moviefx;
pub mod occl;
pub mod overlay;
pub mod paths; // RetrOrbis\grim\ runtime layout
pub mod stats; // playtime tracker (RetrOrbis\grim\stats.toml)
pub mod pattern;
pub mod pacer;
pub mod pe;
pub mod presets;
pub mod scene;
#[cfg(feature = "dev-tools")]
pub mod scenediag;
pub mod shaderfix;
pub mod png;
pub mod snm;
/// standalone HD sprite (pipe of mo_0_ddtws)
pub mod sprite;
#[cfg(feature = "dev-tools")]
pub mod teleport;
#[cfg(feature = "dev-tools")]
pub mod tour_list;
/// Curated light-tour room list.
#[cfg(feature = "dev-tools")]
pub mod tour_light;
pub mod wdiag;
pub mod wide;
#[cfg(test)]
mod uistrings; // overlay string table and English-only log checks
/// Synthesized Degauss thump sound (in-memory WAV).
pub mod sound;

pub const VERSION: &str = "1.0.0";
/// release date shown in the welcome box (with the version)
pub const RELEASE_DATE: &str = "2026-12-21";

/// Known game executable versions: (md5, byte_size). Unknown executables are left unhooked.
/// (except with `allow_unknown_exe = true`).
pub const KNOWN_EXE: &[(&str, u64)] = &[("310dc393dd777812dfa0fa2e99a89b5e", 2_250_752)];

/// Game file-open function `int open_file(const char *name, const char *mode)` (cdecl):
/// picks a slot, searches the LAB archive (if `name` has no `\`) or opens from disk.
/// (if it contains `\`). Our override replaces the name with a disk path.
/// Byte pattern: prologue + reading the two arguments + first call; absolute addresses
/// and relative call offsets are wildcards (ASLR-safe).
pub const OPEN_FILE_PATTERN: &str = "55 8b ec 81 ec 20 02 00 00 a1 ?? ?? ?? ?? 33 c5 89 45 fc 8b 0d ?? ?? ?? ?? 8b 45 08 53 8b 5d 0c 56 57 51 89 85 e0 fd ff ff e8 ?? ?? ?? ?? 83 c4 04 33 ff b8 ?? ?? ?? ?? eb 06";
/// Prologue bytes copied into the trampoline (whole instructions, no relative operands):
/// push ebp / mov ebp,esp / sub esp,0x220.
pub const OPEN_FILE_STEAL: usize = 9;

/// hex md5 (uses the md5 of retrorbis-grim-lab: a single code for the whole project).
pub fn md5_of(b: &[u8]) -> String {
    retrorbis_grim_lab::md5::md5_hex(b)
}

#[cfg(all(windows, target_arch = "x86"))]
mod win;
