# Extracted Files: RetrOrbis for Grim Fandango

This document shows every file that ends up in your *Grim Fandango Remastered* folder after installing **RetrOrbis for Grim Fandango**, and which download each file comes from.

Two downloads are involved:

- **Mod Pack** (`retrorbis-grim-v1.0.0.zip`): the mod itself. Updated with every release.
- **HD Assets Pack** (`retrorbis-grim-hd-assets.retrorbis`): the HD media. *Download once — compatible with all releases.*

The layout below was verified against the final `1.0.0` Mod Pack (`retrorbis-grim-v1.0.0.zip`) and the final `retrorbis-grim-hd-assets.retrorbis`.

## Complete Layout After Installing Both Packs

```text
<Grim Fandango Remastered folder>/
|-- GrimFandango.exe                          (original game, never modified)
|-- glu32.dll                                 [Mod Pack]  32-bit RetrOrbis proxy DLL
|-- README.txt                                [Mod Pack]  installation and release notes
|-- MD5SUMS                                   [Mod Pack]  MD5 checksums of the Mod Pack files
|-- licenses/                                 [Mod Pack]  third-party licenses
|   |-- LICENSE-dear-imgui.txt
|   |-- OFL-Cinzel.txt
|   +-- OFL-Inter.txt
+-- RetrOrbis/
    +-- grim/
        |-- config/
        |   |-- retrorbis_grim.toml           [Mod Pack]  user settings
        |   +-- keybinds.toml                 [Runtime]   optional persistent keybind overrides
        |-- data/                             [Mod Pack]  read-only lookup tables
        |   |-- retrorbis_grim-anim-md5.tsv
        |   |-- retrorbis_grim-anim.tsv
        |   |-- retrorbis_grim-bg.tsv
        |   |-- retrorbis_grim-scene.tsv
        |   |-- retrorbis_grim-shaders.tsv
        |   |-- retrorbis_grim-snm.tsv
        |   |-- retrorbis_grim-sprite.tsv
        |   +-- retrorbis_grim-zones.tsv
        |-- lang/                             [Mod Pack]  UI strings
        |   |-- en.toml
        |   +-- it.toml
        |-- assets/                           [HD Assets Pack]
        |   |-- bg/                           270 files  (.png)
        |   |-- anim/                       2,111 files  (.png)
        |   |-- sprite/                        25 files  (.png)
        |   +-- snm/                           80 files  (.mp4)
        |-- presets/                          [Runtime]   user-saved Look presets
        |   +-- <Preset Name>.toml
        |-- logs/                             [Runtime]
        |   +-- retrorbis_grim.log
        |-- screenshots/                      [Runtime]   F8 PNG screenshots
        |   |-- grim_YYYYMMDD_HHMMSS.png
        |   +-- tour/                         Debug build only
        |-- stats.toml                        [Runtime]   playtime and launch statistics
        +-- dumps/                            [Runtime]   Debug build only
            |-- shaders/
            +-- snm/
```

Folders marked `[Runtime]` do not ship in either pack. The mod creates them only when they are needed.

## 1. Mod Pack Files

The Mod Pack zip contains one top-level folder named after the pack (`retrorbis-grim-v1.0.0/`). Open it and copy its **contents** into the game folder, so that `glu32.dll` sits next to `GrimFandango.exe`.

| Path in the Game Folder | Size (bytes) | Purpose |
| --- | --- | --- |
| `glu32.dll` | 5,548,544 (Release) | 32-bit mod DLL loaded automatically by the game |
| `README.txt` | 2,018 | Installation instructions and release notes |
| `MD5SUMS` | 1,102 | MD5 checksums of the other 16 Mod Pack files |
| `licenses/LICENSE-dear-imgui.txt` | 1,083 | Dear ImGui license (MIT) |
| `licenses/OFL-Cinzel.txt` | 4,383 | Cinzel font license (SIL OFL 1.1) |
| `licenses/OFL-Inter.txt` | 4,380 | Inter font license (SIL OFL 1.1) |
| `RetrOrbis/grim/config/retrorbis_grim.toml` | 10,377 | User settings (149 keys) |
| `RetrOrbis/grim/data/retrorbis_grim-anim-md5.tsv` | 168,164 | Animation checksum table |
| `RetrOrbis/grim/data/retrorbis_grim-anim.tsv` | 190,684 | Animation table |
| `RetrOrbis/grim/data/retrorbis_grim-bg.tsv` | 25,629 | Background table |
| `RetrOrbis/grim/data/retrorbis_grim-scene.tsv` | 57,980 | Scene effects table |
| `RetrOrbis/grim/data/retrorbis_grim-shaders.tsv` | 6,810 | Shader table |
| `RetrOrbis/grim/data/retrorbis_grim-snm.tsv` | 291,574 | Movie table |
| `RetrOrbis/grim/data/retrorbis_grim-sprite.tsv` | 3,404 | Sprite table |
| `RetrOrbis/grim/data/retrorbis_grim-zones.tsv` | 2,529 | Zone color grading table |
| `RetrOrbis/grim/lang/en.toml` | 23,380 | English UI strings (379 keys) |
| `RetrOrbis/grim/lang/it.toml` | 24,875 | Italian UI strings (379 keys) |

**Total: 17 files.** The Mod Pack contains no HD media.

Notes:

- The third-party licenses are installed in `licenses/` at the top level of the game folder, next to `glu32.dll`.
- `README.txt` and `MD5SUMS` are informational. The mod does not read them, and they can be removed safely.
- When updating, keep your existing `RetrOrbis/grim/config/retrorbis_grim.toml` if you want to preserve your settings.

## 2. HD Assets Pack Files

The HD Assets Pack extracts directly into the game folder. Its entries start with `RetrOrbis/grim/assets/`, and it has no top-level wrapper folder.

| Folder | Files | File Type | Uncompressed Size (bytes) |
| --- | --- | --- | --- |
| `RetrOrbis/grim/assets/bg/` | 270 | `.png` (HD backgrounds) | 1,470,114,919 |
| `RetrOrbis/grim/assets/anim/` | 2,111 | `.png` (animated doors and props) | 855,183,853 |
| `RetrOrbis/grim/assets/sprite/` | 25 | `.png` (standalone HD sprites) | 24,835,424 |
| `RetrOrbis/grim/assets/snm/` | 80 | `.mp4` (HD movies) | 237,827,775 |
| **Total** | **2,486** | | **2,587,961,971** |

- Archive: `retrorbis-grim-hd-assets.retrorbis`, 2,587,797,006 bytes, MD5 `04865afdee42a3e3787a833222f8b94d`.
- The HD Assets Pack contains **no `data/` folder**. All lookup tables come from the Mod Pack.
- The HD Assets Pack is optional but recommended. Without it, the game runs with the mod's display, Look, CRT, and widescreen features, but without HD media replacement.

## 3. Runtime-Generated Files and Folders

All files created by the mod at runtime stay inside `RetrOrbis/grim/`.

| Path | Created When | Notes |
| --- | --- | --- |
| `RetrOrbis/grim/logs/retrorbis_grim.log` | At startup | Runtime log |
| `RetrOrbis/grim/screenshots/grim_YYYYMMDD_HHMMSS.png` | When you press F8 | PNG screenshot; a numeric suffix is added if the name already exists |
| `RetrOrbis/grim/screenshots/tour/` | Debug build only | Tour captures |
| `RetrOrbis/grim/presets/<Preset Name>.toml` | When you save a Look preset | One file per preset |
| `RetrOrbis/grim/stats.toml` | During play | Session and cumulative playtime, launch counter |
| `RetrOrbis/grim/config/retrorbis_grim.toml` | When settings are saved, if missing | User settings |
| `RetrOrbis/grim/config/keybinds.toml` | Optional user/launcher file | Persistent keybind overrides (not shipped in packs; preserved across updates) |
| `RetrOrbis/grim/dumps/shaders/`, `RetrOrbis/grim/dumps/snm/` | Debug build only, when diagnostics are enabled | Diagnostic dumps |

Guarantees:

- **Zero stray folders in the game root:** the mod never creates files or folders next to `GrimFandango.exe` at runtime.
- **Zero original game files modified:** the mod only adds `glu32.dll`, the informational pack files, `licenses/`, and the `RetrOrbis/` folder.

## 4. Legacy Upgrade Compatibility

- If `RetrOrbis/grim/config/retrorbis_grim.toml` is missing, the mod reads a legacy `retrorbis_grim.toml` in the game folder. The first save writes the new path and leaves the legacy file untouched.
- HD assets are read from `RetrOrbis/grim/assets/` first, then from a legacy `Mods/` folder.
- User presets are stored in `RetrOrbis/grim/presets/`; legacy preset files in the game folder are read as a fallback.

## 5. Clean Uninstall

Delete `glu32.dll` and the `RetrOrbis/` folder from the game folder. You can also delete `licenses/`, `README.txt`, and `MD5SUMS` if you copied them. The original game is unchanged.
