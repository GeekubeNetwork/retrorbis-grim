RetrOrbis for Grim Fandango - v1.0.0
Developer: Geekube Network
Mod ID: retrorbis_grim

INSTALL
-------
1. Extract glu32.dll and the RetrOrbis\ folder from this pack into your
   Grim Fandango Remastered folder (next to GrimFandango.exe). This pack
   includes all read-only data tables under RetrOrbis\grim\data\.
2. (Optional, recommended) Extract the separate HD assets pack
   (retrorbis-grim-hd-assets.zip — Download once — compatible with all releases.)
   into the same Grim Fandango Remastered folder to populate RetrOrbis\grim\assets\.
3. Launch the game. Press F10 or click the top-right RetrOrbis logo icon
   to open the control panel.

WHAT IS NEW IN 1.0.0
--------------------
- Optional persistent keybind overrides: RetrOrbis\grim\config\keybinds.toml
  is loaded on top of retrorbis_grim.toml when present and is never shipped in
  mod packs, so custom keybinds survive mod updates.
- Dynamic Welcome box hotkeys: the Welcome key list and Open Panel button now
  display the active keybinds read from retrorbis_grim.toml / keybinds.toml
  (with updated build date 2026-12-21).
- Minimal Release logging: routine file-open traces, per-room/decoder/sampler
  diagnostics, 16:9 cursor/state logs, periodic GPU/memory heartbeats, and
  hitch traces are gated behind verbose/Debug logging, keeping Release logs
  compact while preserving startup summary, warnings, errors, and user actions.
- Cleaned remaining legacy/non-English tokens in log lines.
- Final 1.0.0 release build (Windows VERSIONINFO 1.0.0.0 / 1.0.0).

PLAYTEST CHECKLIST
------------------
- Game launches cleanly through startup logos into the main menu and Manny's office
  with no nvoglv32.dll crash.
- Top-right RetrOrbis HUD icon, F10 panel, HD backgrounds/animations, Looks, Scene
  effects, 16:9 widescreen, and movies work normally.
- Zero folders created in the game root; RetrOrbis\grim\logs\retrorbis_grim.log
  shows clean startup including RetrOrbis banner upload.
- Properties -> Details on glu32.dll shows 1.0.0.0 / 1.0.0.
