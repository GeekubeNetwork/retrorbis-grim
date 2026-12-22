# Project Status: RetrOrbis for Grim Fandango 1.0.0

**Developer:** Geekube Network ([retrorbis.com](https://retrorbis.com))  
**Mod ID:** `retrorbis_grim`  
**Current Build:** `1.0.0` (Windows `VERSIONINFO` `1.0.0.0` / `1.0.0`)  
**Release Status:** Published (`v1.0.0`).

## 1. Release Verification

| Item | Value | Verification |
| --- | --- | --- |
| Release Mod Pack | `retrorbis-grim-v1.0.0.zip`, 2,652,938 bytes, SHA-256 `5fd18b34cac890545603c5f5049dff2319f547e0e49a025f99aa4a53c3297f2b`, MD5 `44c0b7331a7756a081de6d3d704cb490` | `check_pack.py`: 39 PASS / 0 FAIL |
| Release `glu32.dll` | 5,573,632 bytes, MD5 `3e3433f2c8689a73c5ab2657656c7975` | PE i386 DLL, `VERSIONINFO` `1.0.0.0` / `1.0.0` |
| Release Unit Tests | 338 passed / 0 failed | `cargo test -p retrorbis-grim-loader` |
| Debug Mod Pack | `retrorbis-grim-v1.0.0-debug.zip`, 2,762,922 bytes, MD5 `5f179b7aefee356abebddc8c1edf0669` | `check_pack.py`: 39 PASS / 0 FAIL |
| Debug `glu32.dll` | 5,864,960 bytes, MD5 `14657e251678f412712596fbf2a8ba52` | `dev-tools` build |
| Debug Unit Tests | 387 passed / 0 failed | `cargo test -p retrorbis-grim-loader --features dev-tools` |
| HD Assets Delta Pack | `retrorbis-grim-hd-assets.retrorbis`, 2,586,673,561 bytes, SHA-256 `fa4cc589ece8cc09e5e7ebca9678a5ac83136d9753a775021fe19b6ae6087268` | 2,486 files under `RetrOrbis/grim/assets/` |

## 2. Architecture

- **Loader:** a 32-bit `glu32.dll` proxy placed next to `GrimFandango.exe`. The game loads it automatically; it works with **RetrOrbis Launcher** or manual installation.
- **Codebase:** a Rust `cdylib` (`src/retrorbis-grim-loader`) with native C++ modules (`src/retrorbis-grim-loader/native/`) for effects, scene rendering, movies (Media Foundation), the overlay, and widescreen presentation, plus a Windows `VERSIONINFO` resource.
- **Toolchain:** Rust target `i686-pc-windows-gnu` and `llvm-mingw`. The workspace has no external crates.io dependencies.
- **Two Builds from One Codebase:** Release (default features) and Debug (`--features dev-tools`, which adds the tour, teleport, and scene diagnostics tools and enables diagnostic dumps).
- **Data-Driven Behavior:** eight read-only lookup tables in `RetrOrbis/grim/data/` describe backgrounds, animations, sprites, movies, scenes, zones, and shaders.
- **Localized UI:** all UI strings live in `RetrOrbis/grim/lang/en.toml` and `RetrOrbis/grim/lang/it.toml` (379 keys each), with a built-in fallback for a missing file or key.
- **Self-Contained Layout:** every file the mod reads or writes lives in `RetrOrbis/grim/`. No original game file is modified, and nothing is written to the game root at runtime.

## 3. Feature Matrix

| Area | Features |
| --- | --- |
| HD Assets | HD backgrounds (PNG), animated `.bm` doors and props, standalone HD sprites, Media Foundation HD `.snm` movies, automatic memory management for the 32-bit address space |
| Scene Effects | Per-room character reflections, painted-lamp glow, character light probes, depth-guided background occlusion, stateless ambient particles (driven by `retrorbis_grim-scene.tsv`) |
| Looks & Color | Curated visual Looks, per-zone color grading (`retrorbis_grim-zones.tsv`), smooth `look_fade_ms` cross-fades on Look changes and on every individual effect toggle |
| CRT Emulation | Curved CRT and scanlines, glass vignette, chromatic aberration, film grain, bloom, F4 Degauss wave |
| Widescreen | Extended 16:9 presentation with adaptive edge curve, mouse and cursor remapping, and playable side areas |
| Movies | Optional debanding, FidelityFX-style CAS sharpening, and 16:9 framing for in-game movies |
| Control Panel | F10 panel with the Art Deco **Calavera Café Royale** theme (plus Classic and Slate palettes), 15 px oversampled font, live user presets, real-time search, English and Italian UI |
| HUD Icon | Clickable pre-CRT **RetrOrbis logo icon** in the top-right corner, with hover glow and tooltip, hidden automatically during movies and the Welcome screen |
| Quality of Life | Playtime tracker (`RetrOrbis/grim/stats.toml`), customizable keybinds (`RetrOrbis/grim/config/keybinds.toml`), F8 PNG screenshots, F12 Original vs. Remastered toggle |
| Diagnostics | Crash handlers log the faulting module, base address, `+RVA`, and x86 `EIP`/`ESP`/`EBP`; Debug build adds tour, teleport, and scene diagnostics |

## 4. Pack Split

The release is delivered as two downloads:

| Download | Contents | Update Policy |
| --- | --- | --- |
| Mod Pack `retrorbis-grim-v1.0.0.zip` | `glu32.dll`, configuration, 8 data tables, language files, licenses, `README.txt`, `MD5SUMS` (17 files) | Updated with every release |
| HD Assets Delta Pack `retrorbis-grim-hd-assets.retrorbis` | 2,486 media files unpacked to `RetrOrbis/grim/assets/` via RetrOrbis Launcher (split into `.part01` and `.part02` on GitHub Releases) | *Download once — compatible with all releases.* |

### HD Assets Pack Contents

| Folder | Files | Format | Uncompressed Size |
| --- | --- | --- | --- |
| `RetrOrbis/grim/assets/bg/` | 270 | Lossless `.png` backgrounds | 1,470,114,919 bytes |
| `RetrOrbis/grim/assets/anim/` | 2,111 | Lossless `.png` animation strips | 855,183,853 bytes |
| `RetrOrbis/grim/assets/sprite/` | 25 | Lossless `.png` sprites | 24,835,424 bytes |
| `RetrOrbis/grim/assets/snm/` | 80 | H.264 `.mp4` movies | 237,827,775 bytes |
| **Total** | **2,486** | | **2,587,961,971 bytes** |

The HD Assets Pack contains no `data/` folder; the data tables ship inside the Mod Pack.

The complete installed layout is documented in [EXTRACTED_FILES.md](EXTRACTED_FILES.md).

## 5. Quality Gates

| Gate | Release | Debug |
| --- | --- | --- |
| Native C++ modules and `VERSIONINFO` resource compile | Pass | Pass |
| 32-bit `glu32.dll` build (`i686-pc-windows-gnu`) | Pass | Pass |
| Unit tests | 338 passed / 0 failed | 387 passed / 0 failed |
| `check_pack.py` (layout, PE format, `VERSIONINFO`, config, language parity, MD5SUMS, hygiene, no game originals) | 39 PASS / 0 FAIL | 39 PASS / 0 FAIL |
| Runtime writes outside `RetrOrbis/grim/` | None | None |
| Hardware playtest sign-off | Verified | Verified |

## 6. Related Documents

- [README.md](../README.md) — Project Overview and Installation
- [EXTRACTED_FILES.md](EXTRACTED_FILES.md) — Installed File Layout
- [GITHUB_RELEASE_v1.0.0.md](GITHUB_RELEASE_v1.0.0.md) — Release Notes for `v1.0.0`
- [CHANGELOG.md](../CHANGELOG.md) — Change History
