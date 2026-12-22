#!/usr/bin/env bash
# Project:   RetrOrbis for Grim Fandango
# Mod ID:    retrorbis_grim
# Developer: Geekube Network
# License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
# Usage: bash tools/check_grim.sh [version]
# Builds, tests, packages, and verifies BOTH Release (default) and Debug (--features dev-tools).
set -u
P="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VER="${1:-1.0.0}"
STEP="${STEP:-build}"
L="$P/tmp/$STEP"
mkdir -p "$L" "$P/tmp/unit" "$P/_archive"
. "$P/tools/env.sh"

# --- 1. RELEASE BUILD (default features, RETRORBIS_DEV_TOOLS=0) ---
RETRORBIS_DEV_TOOLS=0 . "$P/tools/env_win32.sh" > "$L/native_rel.log" 2>&1
NRC_R=$?; NW_R=$(grep -c "warning:" "$L/native_rel.log")
( cd "$P/src" && cargo build --release --target i686-pc-windows-gnu -p retrorbis-grim-loader ) > "$L/build_rel.log" 2>&1
BRC_R=$?; BW_R=$(grep -c "^warning" "$L/build_rel.log")
( cd "$P/src" && cargo test -p retrorbis-grim-loader -- --test-threads=1 ) > "$L/test_rel.log" 2>&1
TRC_R=$?; TP_R=$(grep -h "^test result" "$L/test_rel.log" | sed -E 's/.* ([0-9]+) passed; ([0-9]+) failed.*/\1 \2/' | awk '{p+=$1; f+=$2} END{print p+0, f+0}')
if [ -f "$P/dist/retrorbis-grim-v$VER.zip" ]; then mv "$P/dist/retrorbis-grim-v$VER.zip" "$P/_archive/retrorbis-grim-v$VER.$(date +%Y%m%d-%H%M%S).zip"; fi
python3 "$P/tools/make_pack.py" "$VER" > "$L/make_pack_rel.log" 2>&1
MRC_R=$?
python3 "$P/tools/check_pack.py" "$P/dist/retrorbis-grim-v$VER.zip" > "$L/check_pack_rel.log" 2>&1
CRC_R=$?; CP_R=$(grep -c "^PASS" "$L/check_pack_rel.log"); CF_R=$(grep -c "^FAIL" "$L/check_pack_rel.log")

# --- 2. DEBUG BUILD (--features dev-tools, RETRORBIS_DEV_TOOLS=1) ---
RETRORBIS_DEV_TOOLS=1 . "$P/tools/env_win32.sh" > "$L/native_dbg.log" 2>&1
NRC_D=$?; NW_D=$(grep -c "warning:" "$L/native_dbg.log")
( cd "$P/src" && cargo build --release --target i686-pc-windows-gnu -p retrorbis-grim-loader --features dev-tools ) > "$L/build_dbg.log" 2>&1
BRC_D=$?; BW_D=$(grep -c "^warning" "$L/build_dbg.log")
( cd "$P/src" && cargo test -p retrorbis-grim-loader --features dev-tools -- --test-threads=1 ) > "$L/test_dbg.log" 2>&1
TRC_D=$?; TP_D=$(grep -h "^test result" "$L/test_dbg.log" | sed -E 's/.* ([0-9]+) passed; ([0-9]+) failed.*/\1 \2/' | awk '{p+=$1; f+=$2} END{print p+0, f+0}')
if [ -f "$P/dist/retrorbis-grim-v$VER-debug.zip" ]; then mv "$P/dist/retrorbis-grim-v$VER-debug.zip" "$P/_archive/retrorbis-grim-v$VER-debug.$(date +%Y%m%d-%H%M%S).zip"; fi
python3 "$P/tools/make_pack.py" "$VER" --debug > "$L/make_pack_dbg.log" 2>&1
MRC_D=$?
python3 "$P/tools/check_pack.py" "$P/dist/retrorbis-grim-v$VER-debug.zip" > "$L/check_pack_dbg.log" 2>&1
CRC_D=$?; CP_D=$(grep -c "^PASS" "$L/check_pack_dbg.log"); CF_D=$(grep -c "^FAIL" "$L/check_pack_dbg.log")

echo "check_grim v$VER (Release + Debug)"
echo "  RELEASE: native rc=$NRC_R (w=$NW_R) | i686 rc=$BRC_R (w=$BW_R) | test $TP_R (rc=$TRC_R) | pack rc=$MRC_R | check $CP_R PASS / $CF_R FAIL (rc=$CRC_R)"
echo "    $(tail -1 "$L/check_pack_rel.log")"
echo "  DEBUG:   native rc=$NRC_D (w=$NW_D) | i686 rc=$BRC_D (w=$BW_D) | test $TP_D (rc=$TRC_D) | pack rc=$MRC_D | check $CP_D PASS / $CF_D FAIL (rc=$CRC_D)"
echo "    $(tail -1 "$L/check_pack_dbg.log")"
[ $NRC_R -eq 0 ] && [ $BRC_R -eq 0 ] && [ $TRC_R -eq 0 ] && [ $MRC_R -eq 0 ] && [ $CRC_R -eq 0 ] && [ $NRC_D -eq 0 ] && [ $BRC_D -eq 0 ] && [ $TRC_D -eq 0 ] && [ $MRC_D -eq 0 ] && [ $CRC_D -eq 0 ]
