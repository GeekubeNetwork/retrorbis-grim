# Changelog

## [1.0.0] - 2026-12-21

- **HUD button tooltip:** The top-right RetrOrbis button tooltip now shows the active overlay key from `keybinds.toml` or `retrorbis_grim.toml` (for example `F10`, `Ins`, `P`), and shows `RetrOrbis` when the overlay key is unbound.
- **Final 1.0.0 release:** Completed Release log gating by moving routine runtime traces (`open:` file hooks, 16:9 `sample cursor`/`cursor`/`state`/`screen`, `glBindSampler`/`glSamplerParameteri`, `snm:` decoder lifecycle/coverage, `scene: room` transition dumps, `hd:` background decode traces, runtime `diag:` snapshots, `hitch:` frame timing logs, routine `mem:` cache releases, and `effects:` pause/resume lines) behind verbose/Debug logging while keeping startup summary, `keybinds.toml` overrides, warnings, errors, and user actions logged in Release; bumped version to `1.0.0` (Windows `VERSIONINFO` `1.0.0.0` / `1.0.0`); finalized `docs/STATUS.md`, `docs/EXTRACTED_FILES.md`, and `docs/GITHUB_RELEASE_v1.0.0.md` with verified checksums.

## [1.0.0-rc11] - 2026-12-21

- **Persistent keybinds override, dynamic Welcome keys, and minimal Release logging:** Added optional `RetrOrbis\grim\config\keybinds.toml` override loaded on top of `retrorbis_grim.toml` (not shipped in mod packs so custom keybinds survive updates); wired active keybind display labels into the Welcome box key table and `Open Panel (<key>)` button (build date `2026-12-21`); gated per-move 16:9 mouse/click/hover/bar logs, periodic 600-frame GPU timing medians, periodic 10-second memory heartbeats, movie diagnostic text logs, and verbose startup IAT/GL/shader/scene-table dumps behind verbose/Debug logging; cleaned remaining legacy/non-English tokens in log lines; bumped Windows VERSIONINFO to `1.0.0.11` / `1.0.0-rc11`.

## [1.0.0-rc10] - 2026-12-21

- **Debug/Release logging split, expanded keybinds, and polish:** Debug builds enable verbose diagnostic logging by default while Release builds log only the startup summary, warnings, and errors unless `diag`/`diag_wide`/`diag_scene` is enabled in TOML; expanded `key_vk()` to support `F1..F12`, `A..Z`, `0..9`, `Numpad0..9/Add/Sub/Mul/Div`, `Ins`/`Del`/`Home`/`End`/`PgUp`/`PgDn`/`Pause`/`ScrollLock`, `Backspace`/`Tab`/`Space`, punctuation keys, and `none` across all hotkeys; suppressed global hotkeys while typing in F10 text inputs; fixed comment typos in `retrorbis_grim.toml` and cleaned remaining log strings; bumped Windows VERSIONINFO to `1.0.0.10` / `1.0.0-rc10`.

## [1.0.0-rc9] - 2026-12-20

- **HD assets back to PNG:** The HD Assets Pack ships PNG backgrounds (259 + 11), 2,111 animation frames, 25 sprite frames and 80 movies, so elevator, garage and door animations no longer flip to 640x480. The loader reads BC7 .dds backgrounds only when a pack provides them. The previous BC7 pack is kept as `retrorbis-grim-hd-assets-dds.zip`.
- **Known limit:** The lighthouse can lag after wandering through many rooms in one session; this also happens in the earlier builds.
- **Source cleanup:** English-only source, tests and tool output; removed old version and step markers, renamed leftover tour and debug fields, and fixed a debug tour result key that was never read.
- **Defaults:** `glass_glare` 0.03, `glass_ca` 0.10 and `rim_strength` 1.5 (unchanged since the previous release).
- **Version:** Windows VERSIONINFO 1.0.0.9 / 1.0.0-rc9.

## [1.0.0-rc8] - 2026-12-18

- **Reset to Built-in and built-in Look switch:** Choosing any built-in Look, including after loading a Custom preset, and clicking Reset to Built-in now restore every key a Custom preset can save. Color & Effects and the CRT fields of the effects pass come from the selected Look (apply_look). The CRT & Glass fields go back to WideParams::default(), while the display settings (wide_q2, wide_balance, wide_crt_menu, wide_crt_intro, wide_click_edges) are kept. The Scene options and the movie / game sharpening go back to the values of the shipped retrorbis_grim.toml, not to the values read at startup and not to the all-off struct default. Added a unit test that saves random Custom values, restores each built-in Look, and checks that no Custom value remains.
- **Dependencies and license:** Rewrote src/DEPENDENCIES.md in English. LICENSE is now the MIT License, Copyright (c) 2026 Geekube Network, with the third-party license note kept.
- **Source comments:** Removed legacy internal version and step markers and decision labels from source comments. Comments that the unit tests check by exact text are kept.
- **Version:** Windows VERSIONINFO 1.0.0.8 / 1.0.0-rc8.

## [1.0.0-rc7] - 2026-12-18

- **Playtest polish & transition/BC7 fixes:** Restored BC7 DDS backgrounds directly on F11/F12 A/B toggles (`ab_show_hd` + `upload_bc7_dds`), added smooth screenshot dissolve to Extended 16:9 (`F9` and F10 toggle), wired smooth transitions for all 13 remaining Scene/Next-Gen F10 toggles (Volumetric Light, Rim Light, Contact Shadows, Scene Bloom, SSR, Depth Haze, Caustics, 35mm Halation, Scene Vignette, Lit Windows, Scene Lens Flare, Living Air, 3D AA), updated defaults (`wide_glass_glare = 0.03`, `wide_glass_ca = 0.10` renamed to Glass Edge Aberration, `scene_rim_strength = 1.50`), set F10 base font size to `14.0 px`, and moved the pre-CRT RetrOrbis HUD button to the top-right window corner with CRT-safe margins, smooth mouse-idle fade, and smooth eased hover. Bumped Windows `VERSIONINFO` to `1.0.0.7` / `1.0.0-rc7`.

## [1.0.0-rc6] - 2026-12-18

- **Fixed Frame-2 startup crash in `nvoglv32.dll` (`0xc0000005`):** In `native/retrorbis_grim_ovl.cpp`, `logo_texture()` (invoked from `hud_pre_crt_draw()` outside `retrorbis_ovl_frame()`) now saves and resets `GL_PIXEL_UNPACK_BUFFER` and all `GL_UNPACK_*` pixel-store state around `glTexImage2D`, and `src/win/textures.rs` wraps BC7 DDS `glCompressedTexImage2D` uploads in `with_tight_unpack()`. Bumped Windows `VERSIONINFO` to `1.0.0.6` / `1.0.0-rc6`.

## [1.0.0-rc5] - 2026-12-18

- **Fixed startup crash in `nvoglv32.dll` (`0xc0000005`):** In `win/textures.rs`, `anim_apply` now skips unnecessary BC7->RGBA8 decode when `rects.is_empty()` (static rooms), and `ensure_hd_rgba` properly binds the target texture, saves/unbinds/restores PBO and pixel-pack state, clamps `GL_TEXTURE_BASE_LEVEL`/`GL_TEXTURE_MAX_LEVEL` to 0 during `glTexImage2D`, and regenerates full RGBA8 mipmaps immediately after decoding so compressed BC7 mip levels never mix with RGBA8 level 0. Also resets `GL_TEXTURE_MAX_LEVEL = 1000` on PNG/movie restore paths and saves/restores GL blend factors in `retrorbis_grim_wide.cpp` (`retrorbis_wide_hud_icon`).
- **Upgraded crash diagnostics:** VEH and unhandled exception handlers (`win/mod.rs`) now log faulting module name, base address, `+RVA`, and x86 `EIP`/`ESP`/`EBP` registers.
- **Zero game-root runtime writes:** Moved shader dumps (`RetrOrbis\grim\dumps\shaders\`), `.snm` frame dumps (`RetrOrbis\grim\dumps\snm\`), and tour captures (`RetrOrbis\grim\screenshots\tour\`) strictly under `RetrOrbis\grim\`, and gated shader/frame dumps behind `dev-tools` builds only.
- **100% English hygiene & legacy prefix removal:** Completed natural English rewrite across all Rust/C++ sources, comments, logs, docs, and all 8 `.tsv` data tables (`RetrOrbis\grim\data\retrorbis_grim-*.tsv`); removed all remaining legacy internal prefixes (0 audit hits).
- **Packaging & HD assets split:** Updated Windows `VERSIONINFO` to `1.0.0.5` / `1.0.0-rc5`, verified Release (`333` tests, `39 PASS / 0 FAIL`) and Debug (`382` tests, `39 PASS / 0 FAIL`) packs (both bundling `RetrOrbis\grim\data\*.tsv`), and built the final version-neutral `dist/retrorbis-grim-hd-assets.zip` (2,486 media files under `RetrOrbis\grim\assets\`, no `data/`).

## [1.0.0-rc4] - 2026-12-18
- Native pre-CRT RetrOrbis HUD button: pure transparent orbital sun emblem anchored proportionally inside the centered 4:3 game viewport (symmetric with Z, aligned above Inventory across all resolutions and aspect ratios), rendered pre-CRT via rre_wide_hud_icon with CRT-curved click hit-testing, golden hover glow, F10 hover tooltip, and movie/Welcome auto-hide.
- Smooth look_fade_ms transitions extended to every individual effect toggle (Bloom, Color, Sharpen, Game CAS, Vignette, Grain, Aberration, Zone Grading, Lens Flare, Master F12, CRT F5/F10, Glass, Scene Effects F6, Reflections F7, Glow, Probe, Flicker, Occlusion, Particles, Extended 16:9 F9) via fade::ToggleSnapshot; continuous sliders remain instant/live.
- Sharper, larger F10 font at ui_scale = 0.69: Inter and Cinzel base rasterization bumped from 13 px to 15 px with OversampleH = 3, OversampleV = 2, PixelSnapH = true.
- Cleaned remaining micro log strings (retrorbis-grim-loader, yes, name=, flipped, surface, partial zbm upload, DOWN/up).
- Single-codebase Release vs. Debug split via Cargo feature dev-tools + C++ -DRETRORBIS_DEV_TOOLS=0/1: Release (pack-v1.0.0-rc4.zip) excludes tour/teleport/scenediag/F10 Debug tools; Debug (pack-v1.0.0-rc4-debug.zip) includes all diagnostic tools. VERSIONINFO bumped to 1.0.0.4 / 1.0.0-rc4.
- BC7 .dds (DX10 DXGI_FORMAT_BC7_UNORM -> GL_COMPRESSED_RGBA_BPTC_UNORM) loader with mipmap upload, automatic PNG fallback, and GPU glGetTexImage decode fallback for dynamic animation/holdout patches.
- Consolidated Release assets in RetrOrbis/grim/assets/{bg,anim,sprite,snm}/ and RetrOrbis/grim/data/retrorbis_grim-*.tsv (dist/retrorbis-grim-assets-v1.0.0-rc4.zip): 270 BC7 .dds backgrounds (4 mips), 2,111 lossless optimized animation PNGs, 25 lossless optimized sprite PNGs, 80 H.264 CRF 20 .mp4 movies (231.1 MB -> 144.2 MB), and 8 TSV data tables.

## [1.0.0-rc3] - 2026-12-18

- Top-right HUD button replaced with the clickable RetrOrbis orbital logo icon (hover glow + F10 tooltip); full `retrorbis-grim-*` rename across crates, native sources, data tables (with legacy `rre-loader-*` fallback), and `retrorbis_grim.log`; `win.rs` split into 8 modules under `win/`; all comments translated to English with standard `Geekube Network` headers; historical startup log banners and legacy/Italian log tokens cleaned; zero-personal-ref audit passed and GitHub-ready `README.md` added.

## [1.0.0-rc2] - 2026-12-18

- Language dropdown widened dynamically; playtime tracker in RetrOrbis\grim\stats.toml (playtime / /played + OSD); 1998 secret code converted to PS1 1998 Demake Mode (320x240, RGB555 + Bayer dithering, subtle jitter) using global Transition Speed without overwriting saved Look; top-right pre-CRT RetrOrbis HUD button with click consumption, movie auto-hide, and ui_hud_button toggle.

## [1.0.0-rc1] - 2026-12-18

- Initial clean standalone project tree (sources, third-party licenses, and test fixtures).
- Runtime layout next to glu32.dll: RetrOrbis\grim\config\retrorbis_grim.toml, data\, assets\, presets\, lang\, logs\, screenshots\.
- Legacy fallbacks: rre-loader.toml, retrorbis_grim-preset-*.toml, rre-loader-*.tsv and the Mods\ folder.
- UI texts load from RetrOrbis\grim\lang\en.toml and it.toml, with built-in fallback for a missing file or key.
- Release log messages translated to English. Log path: RetrOrbis\grim\logs\rre-loader.log.
- Windows VERSIONINFO in glu32.dll: Geekube Network, RetrOrbis: Grim Fandango, 1.0.0.1 / 1.0.0-rc1.
- Title bar hairline under the Welcome and F10 title raised; title centred between the top inner rail and the hairline.
- F4 Degauss OSD label DEGAUSSING... / SMAGNETIZZAZIONE..., stronger RGB chromatic aberration.
