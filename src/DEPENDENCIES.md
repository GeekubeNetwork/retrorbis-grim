# Dependencies - RetrOrbis for Grim Fandango

| Item | Version | Source | Location | Notes |
|---|---|---|---|---|
| Rust toolchain (rustc, cargo, minimal profile) | 1.100.1 (20ddd0171 2026-11-25) | Official rustup-init, SHA-256 verified | local toolchain folder | Loaded via `tools/env.sh` |
| crates.io dependencies | **none** | - | - | PNG, glTF, MD5, and base64 are implemented in-tree; `Cargo.lock` has no external crates |
| Python 3 (standard library only) | 3.12.3 | system Python | system install | Used by `tools/render_gltf.py`, no pip packages |
| Pillow (optional, review sheets only) | 13.0.0 | - | review host | Used by `tools/contact_sheet.py` for internal review sheets |
| rust-std `i686-pc-windows-gnu` | 1.100.1 | rustup, SHA-256 verified | `_tools/rust-1.100.1/` | Only needed to build `retrorbis-grim-loader` |
| llvm-mingw (linker/clang) | 20261202 (clang 23.1.7, ucrt) | official release, SHA-256 `a6e2251b...0802b` | `_tools/llvm-mingw-20261202/` | Loaded via `tools/env_win32.sh`; the upstream archive contains 256 internal symlinks |
| crates.io dependencies for `retrorbis-grim-loader` | **none** | - | - | Only the in-tree `retrorbis-grim-lab` crate (MD5) |

Third-party components shipped with the mod (Dear ImGui, Cinzel, Inter) and their licenses are listed in `LICENSE` and `licenses/`.
