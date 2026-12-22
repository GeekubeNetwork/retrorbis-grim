# RetrOrbis for Grim Fandango v1.0.0

**Developer:** Geekube Network · [retrorbis.com](https://retrorbis.com)  
**Mod ID:** `retrorbis_grim` · **License:** MIT

The first stable release of **RetrOrbis for Grim Fandango**, a graphics, display, and quality-of-life remaster mod for *Grim Fandango Remastered* on Windows. It loads as a lightweight 32-bit `glu32.dll` next to `GrimFandango.exe`, leaving all original game files untouched.

## Highlights

- **HD Backgrounds & Movies:** Full 2,486-asset HD reconstruction pack (PNG backgrounds, animated doors and props, HD sprites, and widescreen movies) with automatic 32-bit memory management.
- **CRT & Look Presets:** Curated Looks, per-zone color grading, curved CRT and scanlines, bloom, vignette, chromatic aberration, film grain, scene reflections, painted-lamp glow, and smooth cross-fades on every Look change and toggle.
- **Extended 16:9 Widescreen:** True 16:9 presentation with adaptive edge curve, cursor remapping, and playable side areas.
- **In-Game Control Panel & Customizable Keybinds:** Art Deco control panel (`F10` or clickable top-right RetrOrbis logo icon), English and Italian UI, persistent custom keybinds (`RetrOrbis/grim/config/keybinds.toml`), playtime tracker, and `F8` screenshots.
- **Clean Footprint:** Every mod file lives in `RetrOrbis/grim/`; nothing is written to the game root at runtime, and no original game file is modified.

## Installation

### 1-Click Install (Recommended)

Install and update directly through **RetrOrbis Launcher** — it verifies your original game files, downloads and reassembles the HD Assets Delta Pack automatically, and keeps your custom settings and keybinds across updates.

### Manual Installation

1. Extract the contents of `retrorbis-grim-v1.0.0/` from `retrorbis-grim-v1.0.0.zip` (`glu32.dll` and the `RetrOrbis/` folder) into your *Grim Fandango Remastered* directory next to `GrimFandango.exe`.
2. For HD assets, use **RetrOrbis Launcher** to install and unpack `retrorbis-grim-hd-assets.retrorbis` (split across `.part01` and `.part02` on GitHub Releases).

## SHA-256 Checksums

| File | Size (Bytes) | SHA-256 |
| --- | ---: | --- |
| `retrorbis-grim-v1.0.0.zip` | 2,639,940 | `4026c38775333c96daa149a821f3e31bcf5f6c456d36c9eb7c3cf43ab701b4db` |
| `retrorbis-grim-hd-assets.retrorbis` *(reassembled)* | 2,586,673,561 | `fa4cc589ece8cc09e5e7ebca9678a5ac83136d9753a775021fe19b6ae6087268` |
| `retrorbis-grim-hd-assets.retrorbis.part01` | 1,293,336,781 | `10b853c2bfb2a51897ce7d39f7feb118c8c3228059c1c3c1281502676ddfa8d6` |
| `retrorbis-grim-hd-assets.retrorbis.part02` | 1,293,336,780 | `9ab85a1643095a39aa8ea793f41c81a5481c2e94d12c14d2afbfec4cbea75cd4` |

## License

MIT License — Copyright (c) 2026 Geekube Network. Requires a legitimate copy of *Grim Fandango Remastered* on Windows.
