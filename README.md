<div align="center">
  <img src="assets/retrorbis-logo.png" alt="RetrOrbis" width="360" />
  <h1>RetrOrbis for Grim Fandango</h1>
  <p>
    <a href="https://github.com/GeekubeNetwork/retrorbis-grim/actions/workflows/build-release.yml"><img src="https://github.com/GeekubeNetwork/retrorbis-grim/actions/workflows/build-release.yml/badge.svg" alt="CI" /></a>
    <a href="https://github.com/GeekubeNetwork/retrorbis-grim/releases/latest"><img src="https://img.shields.io/github/v/release/GeekubeNetwork/retrorbis-grim?style=flat-square" alt="Release" /></a>
    <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue?style=flat-square" alt="License: MIT" /></a>
  </p>
</div>

**Developer:** Geekube Network · **Website:** [retrorbis.com](https://retrorbis.com)  
**Mod ID:** `retrorbis_grim`  
**Version:** `1.0.0`

**RetrOrbis for Grim Fandango** is a graphics, display, and quality-of-life mod for *Grim Fandango Remastered* on Windows. It is a lightweight 32-bit `glu32.dll` proxy placed next to `GrimFandango.exe` that adds HD assets, per-room lighting and reflections, CRT emulation, Extended 16:9 widescreen, movie post-processing, and an in-game control panel.

It can be installed in one click with **RetrOrbis Launcher** or manually with no installer, and no original game file is modified.

## Features

| Area | Details |
| --- | --- |
| **HD Assets** | HD backgrounds (PNG), animated `.bm` doors and props, standalone HD sprites, and Media Foundation HD `.snm` movies, with automatic memory management for the 32-bit address space. |
| **Scene Lighting, Reflections & Particles** | Per-room character reflections, painted-lamp glow, character light probes, depth-guided background occlusion, and stateless ambient particles driven by `retrorbis_grim-scene.tsv`. |
| **Looks, Shaders & CRT Emulation** | Custom post-processing shaders, curated visual Looks, per-zone color grading (`retrorbis_grim-zones.tsv`), curved CRT and scanlines, glass vignette, chromatic aberration, film grain, bloom, and smooth cross-fade transitions controlled by a global **Transition Speed** slider. |
| **Extended 16:9 Widescreen** | True 16:9 presentation with adaptive edge curve, mouse and cursor remapping, and playable side areas. |
| **Movie Post-Processing** | Optional debanding, FidelityFX-style CAS sharpening, and 16:9 framing for in-game movies. |
| **Playtime Tracker** | Automatic session and cumulative playtime and launch counter stored in `RetrOrbis/grim/stats.toml`. |
| **In-Game Panel (F10) & HUD Icon** | Art Deco **Calavera Café Royale** theme (plus Classic and Slate palettes), live user presets, real-time search, a clickable top-right pre-CRT **RetrOrbis logo icon** (hidden automatically during movies and the Welcome screen), customizable keybinds (`RetrOrbis/grim/config/keybinds.toml`), and externalized UI strings (`lang/en.toml`, `lang/it.toml`) with built-in fallback. |
| **Hidden Easter Eggs** | Secret cheat-style codes, a hidden retro shader, and rare surprises tucked inside the F10 panel for true Grim veterans — no spoilers, happy hunting! |

## Installation

### 1-Click Install with RetrOrbis Launcher (Recommended)

Install and update directly through **RetrOrbis Launcher**. It verifies your original game files, downloads and reassembles the `.retrorbis` HD Assets Delta Pack (`retrorbis-grim-hd-assets.retrorbis`) automatically, and preserves your settings and custom keybinds across updates.

### Manual Installation

1. **Install the Mod Pack.** Open `retrorbis-grim-v1.0.0.zip`, open the `retrorbis-grim-v1.0.0/` folder inside it, and copy its contents (`glu32.dll` and the `RetrOrbis/` folder) into your *Grim Fandango Remastered* folder, next to `GrimFandango.exe`. The Mod Pack includes all read-only data tables under `RetrOrbis/grim/data/`.
2. **Add the HD Assets (Optional, Recommended).** Use **RetrOrbis Launcher** to install and unpack `retrorbis-grim-hd-assets.retrorbis` (distributed as `.part01` and `.part02` on GitHub Releases) into `RetrOrbis/grim/assets/`. *Download once — compatible with all releases.*
3. **Launch the Game.** Press `F10` or click the top-right **RetrOrbis logo icon** to open the control panel.

### Installed Layout

```text
GrimFandango.exe
glu32.dll
RetrOrbis/
  grim/
    config/
      retrorbis_grim.toml          # User settings
      keybinds.toml                # Optional persistent keybind overrides
    data/
      retrorbis_grim-*.tsv         # Read-only lookup tables (8 files)
    assets/                        # HD backgrounds, animations, sprites, movies (HD Assets Pack)
    presets/                       # User-saved Look presets (.toml)
    lang/
      en.toml                      # English UI strings (editable)
      it.toml                      # Italian UI strings (editable)
    logs/
      retrorbis_grim.log           # Runtime log
    screenshots/                   # F8 PNG screenshots
    stats.toml                     # Playtime and launch statistics
```

See [docs/EXTRACTED_FILES.md](docs/EXTRACTED_FILES.md) for the complete file-by-file listing, including the licenses, runtime-generated files, and legacy fallbacks.

### Legacy Upgrade Compatibility

- If `RetrOrbis/grim/config/retrorbis_grim.toml` is missing, the mod reads a legacy `retrorbis_grim.toml` next to the game; the first save writes the new path and leaves the legacy file untouched.
- HD assets are read from `RetrOrbis/grim/assets/` first, then from a legacy `Mods/` folder.

## Hotkeys

Default hotkeys can be customized via `RetrOrbis/grim/config/keybinds.toml` or **RetrOrbis Launcher**.

| Key | Action |
| --- | --- |
| `F10` | Open / Close the RetrOrbis control panel (also via the top-right RetrOrbis logo icon) |
| `F4` | Trigger the CRT Degauss wave (`DEGAUSSING...` OSD) |
| `F5` | Toggle CRT emulation |
| `F6` | Toggle all Scene effects |
| `F8` | Save a PNG screenshot to `RetrOrbis/grim/screenshots/` |
| `F9` | Toggle Extended 16:9 widescreen |
| `F12` | Toggle Original vs. Remastered HD look |

## Uninstall

Delete `glu32.dll` and the `RetrOrbis/` folder from the game folder. The original game is unchanged.

## Building from Source

Requirements: Rust with the `i686-pc-windows-gnu` target, `llvm-mingw` (`i686-w64-mingw32-clang++` and `i686-w64-mingw32-windres`), and Python 3.

```bash
# Optionally point to a local toolchain directory:
# export RETRORBIS_TOOLS_DIR=/path/to/tools
bash tools/check_grim.sh
```

This compiles the native C++ modules and the Windows `VERSIONINFO` resource, builds the 32-bit `glu32.dll` in both Release and Debug (`dev-tools`) variants, runs the full unit test suite for each, packages the Release and Debug zip archives, and verifies package integrity and MD5 checksums with `tools/check_pack.py`.

## Documentation

- [docs/STATUS.md](docs/STATUS.md) — Project Status, Architecture, Feature Matrix, and Quality Gates
- [docs/EXTRACTED_FILES.md](docs/EXTRACTED_FILES.md) — Complete Installed File Layout
- [docs/GITHUB_RELEASE_v1.0.0.md](docs/GITHUB_RELEASE_v1.0.0.md) — Release Notes for `v1.0.0`
- [CHANGELOG.md](CHANGELOG.md) — Change History

## Credits & Third-Party Licenses

- **Dear ImGui** (MIT License) — [`licenses/LICENSE-dear-imgui.txt`](licenses/LICENSE-dear-imgui.txt)
- **Cinzel** font (SIL Open Font License 1.1) — [`licenses/OFL-Cinzel.txt`](licenses/OFL-Cinzel.txt)
- **Inter** font (SIL Open Font License 1.1) — [`licenses/OFL-Inter.txt`](licenses/OFL-Inter.txt)

**Project License:** MIT License — Copyright (c) 2026 Geekube Network (see [`LICENSE`](LICENSE)).

## Disclaimer

RetrOrbis for Grim Fandango is an unofficial, non-commercial fan project by Geekube Network and is not affiliated with or endorsed by the rights holders of *Grim Fandango* or *Grim Fandango Remastered*. A legitimate copy of *Grim Fandango Remastered* is required. No original game assets are included in this repository.
