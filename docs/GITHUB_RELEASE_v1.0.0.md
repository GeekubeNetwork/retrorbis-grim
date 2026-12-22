**Developer:** Geekube Network · [retrorbis.com](https://retrorbis.com)  
**Mod ID:** `retrorbis_grim` · **License:** MIT

The first stable release of **RetrOrbis for Grim Fandango**, a graphics, display, and quality-of-life remaster mod for *Grim Fandango Remastered* on Windows. It loads as a lightweight 32-bit `glu32.dll` proxy next to `GrimFandango.exe`, leaving all original game files untouched.

## Highlights

- **HD Assets & Movies:** Full 2,486-asset HD reconstruction pack (PNG backgrounds, animated `.bm` doors and props, standalone HD sprites, and Media Foundation HD `.snm` widescreen movies) with automatic 32-bit memory management.
- **Looks, Custom Shaders & CRT Emulation:** Custom post-processing shaders, curated visual Looks, per-zone color grading, curved CRT and scanlines, glass vignette, chromatic aberration, film grain, bloom, CRT Degauss (`F4`), and smooth cross-fades driven by the global **Transition Speed** slider.
- **Scene Lighting, Reflections & Particles:** Per-room character reflections, painted-lamp glow, character light probes, depth-guided background occlusion, and stateless ambient particles.
- **Extended 16:9 Widescreen & Movie Post-Processing:** True 16:9 presentation with adaptive edge curve, mouse and cursor remapping, playable side areas, plus optional debanding and FidelityFX-style CAS sharpening for in-game movies.
- **In-Game Control Panel (`F10`), Hotkeys & Presets:** Art Deco **Calavera Café Royale** panel (plus Classic and Slate palettes, adjustable opacity, live user presets, real-time search, and a clickable top-right pre-CRT **RetrOrbis logo icon**), live Original vs. Remastered A/B toggle (`F12`), PNG screenshots (`F8`), playtime tracker, customizable keybinds (`RetrOrbis/grim/config/keybinds.toml`), and live English/Italian UI switching (`en.toml`, `it.toml`).
- **Hidden Easter Eggs:** Secret codes, hidden retro shaders, and subtle spoiler-free clues tucked inside the `F10` panel for curious Grim veterans.
- **Zero-Touch Footprint:** Every mod file lives under `RetrOrbis/grim/`; nothing is written to the game root at runtime, and no original game file is modified.

## Installation

### 1-Click Install with RetrOrbis Launcher (Recommended)

Install and update in a single click through **RetrOrbis Launcher**. It verifies your original game files, downloads both the Mod Pack and the `.retrorbis` HD Assets Delta Pack (`retrorbis-grim-hd-assets.retrorbis`), reassembles the HD assets automatically into `RetrOrbis/grim/assets/`, and preserves your settings, presets, and custom keybinds across updates.

### Manual Installation

1. **Install the Mod Pack:** Open `retrorbis-grim-v1.0.0.zip`, open the `retrorbis-grim-v1.0.0/` folder inside it, and copy its contents (`glu32.dll` and the `RetrOrbis/` folder) into your *Grim Fandango Remastered* directory, next to `GrimFandango.exe`.
2. **Install the HD Assets Pack:** Download `retrorbis-grim-hd-assets.retrorbis.part01` and `.part02` (or let the Launcher fetch them) and use **RetrOrbis Launcher** to verify and unpack `retrorbis-grim-hd-assets.retrorbis` into `RetrOrbis/grim/assets/`. *Download once — compatible with all releases.*
3. **Launch the Game:** Start *Grim Fandango Remastered* normally, then press `F10` or click the top-right **RetrOrbis logo icon** to open the control panel.

## SHA-256 Checksums

| File | Size (Bytes) | SHA-256 |
| --- | ---: | --- |
| `retrorbis-grim-v1.0.0.zip` | 2,652,938 | `5fd18b34cac890545603c5f5049dff2319f547e0e49a025f99aa4a53c3297f2b` |
| `retrorbis-grim-hd-assets.retrorbis` *(reassembled)* | 2,586,673,561 | `fa4cc589ece8cc09e5e7ebca9678a5ac83136d9753a775021fe19b6ae6087268` |
| `retrorbis-grim-hd-assets.retrorbis.part01` | 1,293,336,781 | `10b853c2bfb2a51897ce7d39f7feb118c8c3228059c1c3c1281502676ddfa8d6` |
| `retrorbis-grim-hd-assets.retrorbis.part02` | 1,293,336,780 | `9ab85a1643095a39aa8ea793f41c81a5481c2e94d12c14d2afbfec4cbea75cd4` |

## License

MIT License — Copyright (c) 2026 Geekube Network. Requires a legitimate copy of *Grim Fandango Remastered* on Windows.
