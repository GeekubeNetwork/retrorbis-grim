#!/usr/bin/env python3
# Project:   RetrOrbis for Grim Fandango
# Mod ID:    retrorbis_grim
# Developer: Geekube Network
# License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
"""RetrOrbis for Grim Fandango (retrorbis_grim) - pack builder. Developer: Geekube Network.
Usage: python3 tools/make_pack.py [version] [--debug]
"""
import hashlib, os, shutil, sys, zipfile
from pathlib import Path

P = Path(__file__).resolve().parent.parent
args = [a for a in sys.argv[1:] if a != "--debug"]
IS_DEBUG = "--debug" in sys.argv[1:]
VER = args[0] if args else "1.0.0"
NAME = f"retrorbis-grim-v{VER}-debug" if IS_DEBUG else f"retrorbis-grim-v{VER}"
DIST = P / "dist"
Z = DIST / f"{NAME}.zip"
STAGE = P / "tmp" / "pack" / NAME
if Z.exists():
    sys.exit(f"{Z.name} already exists in dist/: move it to _archive/ first")
DLL = P / "src/target/i686-pc-windows-gnu/release/retrorbis_grim_loader.dll"
if not DLL.is_file():
    sys.exit("release DLL missing: build first")
if STAGE.exists():
    STAGE = P / "tmp" / "pack" / f"{NAME}.{os.getpid()}"
G = STAGE / "RetrOrbis" / "grim"
(G / "config").mkdir(parents=True)
(G / "data").mkdir(parents=True)
(G / "lang").mkdir(parents=True)
(STAGE / "licenses").mkdir()
shutil.copyfile(DLL, STAGE / "glu32.dll")
shutil.copyfile(P / "pack" / "README.txt", STAGE / "README.txt")
shutil.copyfile(P / "assets/RetrOrbis/grim/config/retrorbis_grim.toml", G / "config/retrorbis_grim.toml")
for f in sorted((P / "assets/RetrOrbis/grim/data").glob("retrorbis_grim-*.tsv")):
    shutil.copyfile(f, G / "data" / f.name)
for lang in ("en", "it"):
    shutil.copyfile(P / f"assets/RetrOrbis/grim/lang/{lang}.toml", G / "lang" / f"{lang}.toml")
for f in sorted((P / "licenses").iterdir()):
    if f.is_file():
        shutil.copyfile(f, STAGE / "licenses" / f.name)
rel = sorted(p.relative_to(STAGE).as_posix() for p in STAGE.rglob("*") if p.is_file())
(STAGE / "MD5SUMS").write_text("".join(f"{hashlib.md5((STAGE / f).read_bytes()).hexdigest()}  {f}\n" for f in rel))
DIST.mkdir(exist_ok=True)
with zipfile.ZipFile(Z, "w", zipfile.ZIP_DEFLATED) as z:
    for f in sorted(p.relative_to(STAGE).as_posix() for p in STAGE.rglob("*") if p.is_file()):
        z.write(STAGE / f, f"{NAME}/{f}")
print("pack", Z.name, "bytes", Z.stat().st_size, "md5", hashlib.md5(Z.read_bytes()).hexdigest(), "dll md5", hashlib.md5(DLL.read_bytes()).hexdigest())
