#!/usr/bin/env python3
# Project:   RetrOrbis for Grim Fandango
# Mod ID:    retrorbis_grim
# Developer: Geekube Network
# License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
"""RetrOrbis for Grim Fandango (retrorbis_grim) - pack verifier. Developer: Geekube Network.
Usage: python3 tools/check_pack.py [dist/retrorbis-grim-v<version>.zip]
"""
import hashlib, re, struct, sys, tomllib, zipfile
from pathlib import Path

P = Path(__file__).resolve().parent.parent
Z = Path(sys.argv[1]) if len(sys.argv) > 1 else P / "dist/retrorbis-grim-v1.0.0.zip"
IS_DEBUG = Z.name.endswith("-debug.zip")
res = []
def check(ok, msg):
    res.append(bool(ok))
    print(("PASS " if ok else "FAIL ") + msg)

try:
    z = zipfile.ZipFile(Z)
    check(z.testzip() is None, "zip integrity")
except Exception as e:
    check(False, f"zip open: {e}")
    print("check_pack: 0 PASS / 1 FAIL")
    sys.exit(1)
names = z.namelist()
top = names[0].split("/")[0]
rel = sorted(n[len(top) + 1:] for n in names if not n.endswith("/"))
expected = [
    "MD5SUMS", "README.txt",
    "RetrOrbis/grim/config/retrorbis_grim.toml",
    "RetrOrbis/grim/data/retrorbis_grim-anim-md5.tsv",
    "RetrOrbis/grim/data/retrorbis_grim-anim.tsv",
    "RetrOrbis/grim/data/retrorbis_grim-bg.tsv",
    "RetrOrbis/grim/data/retrorbis_grim-scene.tsv",
    "RetrOrbis/grim/data/retrorbis_grim-shaders.tsv",
    "RetrOrbis/grim/data/retrorbis_grim-snm.tsv",
    "RetrOrbis/grim/data/retrorbis_grim-sprite.tsv",
    "RetrOrbis/grim/data/retrorbis_grim-zones.tsv",
    "RetrOrbis/grim/lang/en.toml", "RetrOrbis/grim/lang/it.toml",
    "glu32.dll",
    "licenses/LICENSE-dear-imgui.txt", "licenses/OFL-Cinzel.txt", "licenses/OFL-Inter.txt",
]
check(rel == sorted(expected), f"pack layout ({len(rel)} files)")
rd = lambda n: z.read(f"{top}/{n}")

dll = rd("glu32.dll")
pe = struct.unpack_from("<I", dll, 0x3C)[0]
machine = struct.unpack_from("<H", dll, pe + 4)[0]
check(dll[:2] == b"MZ" and machine == 0x14C, f"glu32.dll is a PE i386 DLL (machine 0x{machine:04x})")
check("VS_VERSION_INFO".encode("utf-16-le") in dll, "VERSIONINFO resource present")
vi = {
    "CompanyName": "Geekube Network",
    "ProductName": "RetrOrbis for Grim Fandango",
    "FileDescription": "RetrOrbis Graphics & Display Mod for Grim Fandango Remastered",
    "InternalName": "retrorbis_grim",
    "OriginalFilename": "glu32.dll",
    "FileVersion": "1.0.0.0",
    "ProductVersion": "1.0.0",
}
for k, val in vi.items():
    ok = (k.encode("utf-16-le") + b"\x00\x00") in dll and (val.encode("utf-16-le") + b"\x00\x00") in dll
    check(ok, f"VERSIONINFO {k} = {val}")

has_tour = b"tour_status.txt" in dll
if IS_DEBUG:
    check(has_tour, "Debug build includes dev-tools (tour/teleport)")
else:
    check(not has_tour, "Release build excludes dev-tools (tour/teleport)")

cfg = rd("RetrOrbis/grim/config/retrorbis_grim.toml").decode("utf-8")
keys = [l.split("=", 1)[0].strip() for l in cfg.splitlines() if "=" in l and not l.strip().startswith("#")]
bad = [l for l in cfg.splitlines() if l.strip() and not l.strip().startswith("#") and "=" not in l and not l.strip().startswith("[")]
check(len(keys) > 100 and not bad, f"config/retrorbis_grim.toml readable ({len(keys)} keys)")
check("ui_palette = \"calavera_royale\"" in cfg, "reference config default palette calavera_royale")

def lang(n):
    try:
        d = tomllib.loads(rd(n).decode("utf-8"))
        check(True, f"{n} parses")
        return d
    except Exception as e:
        check(False, f"{n} parses: {e}")
        return {}
en = lang("RetrOrbis/grim/lang/en.toml")
it = lang("RetrOrbis/grim/lang/it.toml")
check(len(en) > 0 and set(en) == set(it), f"lang/en.toml and lang/it.toml key parity ({len(en)} / {len(it)})")
check(all(str(x).strip() for x in en.values()) and all(str(x).strip() for x in it.values()), "no empty UI text")

readme = rd("README.txt").decode("utf-8")
check("1.0.0" in readme and "Geekube Network" in readme, "README.txt names 1.0.0 and Geekube Network")
check("RetrOrbis\\grim" in readme, "README.txt documents RetrOrbis\\grim layout")

sums = {}
for line in rd("MD5SUMS").decode().splitlines():
    m, f = line.split("  ", 1)
    sums[f] = m
ok = all(hashlib.md5(rd(f)).hexdigest() == m for f, m in sums.items()) and set(sums) == set(rel) - {"MD5SUMS"}
check(ok, f"MD5SUMS matches every packed file ({len(sums)} entries)")

personal = re.compile(rb"(?i)/home/|/users/|c:\\users\\")
for n in rel:
    if n == "glu32.dll":
        continue
    check(not personal.search(rd(n)), f"no personal references in {n}")
dll_hits = [m.group(0).decode("latin1") for s in re.findall(rb"[ -~]{4,}", dll) for m in [re.search(rb"(?i)/home/(?!runner/work/llvm-mingw)|/users/|c:\\users\\", s)] if m]
paths = [x for x in dll.split(b"\x00") if b"/home/" in x and b"third_party" not in x and b"/home/runner/" not in x]
dll_hits += [x[:80].decode("latin1") for x in paths]
check(not dll_hits, "no personal paths or machine names in glu32.dll" + (f" {dll_hits}" if dll_hits else ""))
orig = [n for n in rel if n.lower().endswith((".lab", ".bm", ".snm", ".3do", ".cos", ".set", ".lua", ".mp4"))]
check(not orig, "no game originals in the pack")

p, f = sum(res), len(res) - sum(res)
print(f"check_pack: {p} PASS / {f} FAIL | zip md5 {hashlib.md5(Z.read_bytes()).hexdigest()} | glu32.dll md5 {hashlib.md5(dll).hexdigest()} ({len(dll)} bytes)")
sys.exit(0 if f == 0 else 1)
