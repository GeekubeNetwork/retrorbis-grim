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

Install the full mod and HD Assets Pack in one click with **RetrOrbis Launcher**, or install the Mod Pack manually and use **RetrOrbis Launcher** to unpack the `.retrorbis` HD Assets Pack. No original game file is ever modified.

## Features

| Area | Details |
| --- | --- |
| **HD Assets** | Full HD reconstruction pipeline covering PNG backgrounds, animated `.bm` doors and props, standalone HD sprites, and Media Foundation HD `.snm` movies, with automatic memory budgeting tailored for the 32-bit address space. |
| **Scene Lighting, Reflections & Particles** | Per-room character reflections, painted-lamp glow, character light probes, rim lighting, contact shadows, atmospheric fog, depth-guided background occlusion, and stateless ambient particles driven by `retrorbis_grim-scene.tsv`. |
| **Looks, Custom Shaders & CRT Emulation** | Custom OpenGL post-processing shaders, curated built-in Looks, per-zone color grading (`retrorbis_grim-zones.tsv`), curved CRT glass, scanlines, RGB shadow mask, glass glare and vignette, chromatic aberration, bloom, film grain, and smooth cross-fade dissolves controlled by the global **Transition Speed** setting. |
| **User Presets & Custom Looks** | Create, load, delete, and reset unlimited personal Look presets stored as clean `.toml` files under `RetrOrbis/grim/presets/`, with live **Custom** look tracking and one-click reset to any built-in Look. |
| **Extended 16:9 Widescreen** | True 16:9 presentation with adaptive edge curvature, accurate mouse and cursor remapping, playable side areas, and live `F9` toggling. |
| **Movie Post-Processing** | Optional debanding, FidelityFX-style CAS sharpening (for both movies and gameplay), and 16:9 framing for in-game cutscenes. |
| **Hotkeys & Live Controls** | Instant **Original vs. Remastered A/B** comparison (`F12`), lossless **PNG Screenshots** (`F8`) saved to `RetrOrbis/grim/screenshots/`, **CRT Degauss** wave & monitor OSD (`F4`), CRT toggle (`F5`), Scene effects toggle (`F6`), and full hotkey customization via `RetrOrbis/grim/config/keybinds.toml` or RetrOrbis Launcher. |
| **In-Game Panel (F10) & Pre-CRT HUD Icon** | Art Deco control panel with **3 themes** (*Noir & Gold*, *Calavera Café*, *Calavera Café Royale*), adjustable **Panel Opacity** (40%–100%), scalable **Text Size**, **FPS Counter**, **real-time Search**, live **English / Italian** language switching backed by editable `.toml` files (`lang/en.toml`, `lang/it.toml`), and a clickable top-right pre-CRT **RetrOrbis logo icon** that auto-hides during movies and the Welcome screen. |
| **Playtime Tracker** | Automatic current-session timer, cumulative total playtime, and launch counter stored in `RetrOrbis/grim/stats.toml`. |
| **Zero-Touch & Legacy Compatibility** | Leaves every original game file untouched, keeps all runtime data inside `RetrOrbis/grim/`, and automatically reads legacy `retrorbis_grim.toml` and `Mods/` paths when upgrading from older installations. |
| **Hidden Easter Eggs** | Deep inside the `F10` panel lies a noir treasure hunt built for true *Grim Fandango* veterans — secret codes, hidden retro shaders, interactive surprises, and subtle clues tucked quietly into the interface. Keep your eyes peeled, read the whispers, and see what `Search` remembers. *Zero spoilers — happy hunting!* |

## Installation

### 1-Click Install with RetrOrbis Launcher (Recommended)

The fastest and cleanest way to install and maintain the mod is through **RetrOrbis Launcher**:

- **Original File Verification:** Checks your *Grim Fandango Remastered* installation before touching anything.
- **Automatic Mod & HD Assets Setup:** Downloads the latest Mod Pack and automatically downloads, reassembles, and unpacks the `.retrorbis` HD Assets Delta Pack (`retrorbis-grim-hd-assets.retrorbis`) into `RetrOrbis/grim/assets/`.
- **Safe Updates & Clean Uninstall:** Updates the mod in one click while preserving your `retrorbis_grim.toml`, custom `keybinds.toml`, saved presets, and playtime stats — and removes everything cleanly on uninstall without altering original game files.

### Manual Installation

1. **Install the Mod Pack.** Download `retrorbis-grim-v1.0.0.zip`, open the `retrorbis-grim-v1.0.0/` folder inside the archive, and copy `glu32.dll` together with the entire `RetrOrbis/` folder into your *Grim Fandango Remastered* directory, right next to `GrimFandango.exe`. All read-only lookup tables (`RetrOrbis/grim/data/`) and language files (`RetrOrbis/grim/lang/`) are included.
2. **Install the HD Assets Pack.** The HD backgrounds, animated props, sprites, and movies are shipped as a separate `.retrorbis` Delta Pack (`retrorbis-grim-hd-assets.retrorbis`, split into `.part01` and `.part02` on GitHub Releases). Use **RetrOrbis Launcher** to install and unpack it into `RetrOrbis/grim/assets/`. *Download once — the HD Assets Pack stays compatible across all future mod releases.*
3. **Launch & Configure.** Start *Grim Fandango Remastered* normally. Press `F10` (or click the top-right **RetrOrbis logo icon**) to open the control panel, pick your favorite Look, and tweak any setting live.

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
