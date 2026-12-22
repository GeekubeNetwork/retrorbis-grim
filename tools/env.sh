# Project:   RetrOrbis for Grim Fandango
# Mod ID:    retrorbis_grim
# Developer: Geekube Network
# License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
#
# Toolchain paths: uses RETRORBIS_TOOLS_DIR (or $HOME/workspace/_tools if present) without touching shell rc files.
P="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TOOLS_ROOT="${RETRORBIS_TOOLS_DIR:-$HOME/workspace/_tools}"
if [ -d "$TOOLS_ROOT/rust-1.100.1/cargo" ]; then
  export RUSTUP_HOME="${RUSTUP_HOME:-$TOOLS_ROOT/rust-1.100.1/rustup}"
  export CARGO_HOME="${CARGO_HOME:-$TOOLS_ROOT/rust-1.100.1/cargo}"
  export PATH="$CARGO_HOME/bin:$PATH"
fi
export TMPDIR="$P/tmp"
export RETRORBIS_TEST_TMP="$P/tmp/unit"
