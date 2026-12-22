# Project:   RetrOrbis for Grim Fandango
# Mod ID:    retrorbis_grim
# Developer: Geekube Network
# License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
# Cross-compile to Windows 32 bit (step 10). Source tools/env.sh first.
# llvm-mingw has no libgcc/libgcc_eh (it uses compiler-rt + libunwind): we make two empty stubs
# in tmp/win32-stubs (rebuilt every time, never in git) and link builtins + libunwind explicitly.
P="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"   # project root
TOOLS_ROOT="${RETRORBIS_TOOLS_DIR:-$HOME/workspace/_tools}"
if [ -z "${LLVM_MINGW:-}" ] && [ -d "$TOOLS_ROOT/llvm-mingw-20261202" ]; then
  export LLVM_MINGW="$TOOLS_ROOT/llvm-mingw-20261202"
fi
if [ -n "${LLVM_MINGW:-}" ] && [ -d "$LLVM_MINGW/bin" ]; then
  export PATH="$LLVM_MINGW/bin:$PATH"
fi
mkdir -p "$P/tmp/win32-stubs"
# Empty stub archives are created only if missing and are kept.
for n in libgcc.a libgcc_eh.a; do [ -f "$P/tmp/win32-stubs/$n" ] || i686-w64-mingw32-ar rc "$P/tmp/win32-stubs/$n"; done
i686-w64-mingw32-clang -c "$P/tools/win32_eh_shim.c" -o "$P/tmp/win32-stubs/eh_shim.o"
i686-w64-mingw32-clang -O2 -ffreestanding -fno-builtin -fno-stack-protector -mno-stack-arg-probe -c "$P/src/retrorbis-grim-proxy/glu32_forward.c" -o "$P/tmp/win32-stubs/glu32_forward.o"
# Dear ImGui v1.93.1 (src/third_party/imgui) + overlay our (src/retrorbis-grim-loader/native): C++ without exceptions/RTTI, no demo/debug/file/Win32 functions
IMG="$P/src/third_party/imgui"
IMGFLAGS="-ffile-prefix-map=$P=/src -ffile-prefix-map=$HOME=/build -std=c++14 -O2 -fno-exceptions -fno-rtti -fno-threadsafe-statics -fno-stack-protector -DIMGUI_DISABLE_FILE_FUNCTIONS -DIMGUI_DISABLE_WIN32_FUNCTIONS -DIMGUI_DISABLE_DEMO_WINDOWS -DIMGUI_DISABLE_DEBUG_TOOLS -I$IMG"
IMGOBJS=""
for f in imgui imgui_draw imgui_tables imgui_widgets backends/imgui_impl_opengl3; do
  o="$P/tmp/win32-stubs/$(basename $f).o"
  i686-w64-mingw32-clang++ $IMGFLAGS -c "$IMG/$f.cpp" -o "$o" || return 1
  IMGOBJS="$IMGOBJS -C link-arg=$o"
done
i686-w64-mingw32-clang++ $IMGFLAGS -DRETRORBIS_DEV_TOOLS=${RETRORBIS_DEV_TOOLS:-0} -c "$P/src/retrorbis-grim-loader/native/retrorbis_grim_ovl.cpp" -o "$P/tmp/win32-stubs/retrorbis_grim_ovl.o" || return 1
IMGOBJS="$IMGOBJS -C link-arg=$P/tmp/win32-stubs/retrorbis_grim_ovl.o"
# custom post-process pass (no third-party libraries)
i686-w64-mingw32-clang++ $IMGFLAGS -c "$P/src/retrorbis-grim-loader/native/retrorbis_grim_fx.cpp" -o "$P/tmp/win32-stubs/retrorbis_grim_fx.o" || return 1
IMGOBJS="$IMGOBJS -C link-arg=$P/tmp/win32-stubs/retrorbis_grim_fx.o"
# 16:9 pass (CRT C2 + antialiased edge + glass), our own code
i686-w64-mingw32-clang++ $IMGFLAGS -c "$P/src/retrorbis-grim-loader/native/retrorbis_grim_wide.cpp" -o "$P/tmp/win32-stubs/retrorbis_grim_wide.o" || return 1
IMGOBJS="$IMGOBJS -C link-arg=$P/tmp/win32-stubs/retrorbis_grim_wide.o"
# pass «scene» (character reflections), our own code
i686-w64-mingw32-clang++ $IMGFLAGS -c "$P/src/retrorbis-grim-loader/native/retrorbis_grim_scene.cpp" -o "$P/tmp/win32-stubs/retrorbis_grim_scene.o" || return 1
IMGOBJS="$IMGOBJS -C link-arg=$P/tmp/win32-stubs/retrorbis_grim_scene.o"
# video decoding via Media Foundation (system DLLs loaded at runtime, no new libraries)
i686-w64-mingw32-clang++ $IMGFLAGS -c "$P/src/retrorbis-grim-loader/native/retrorbis_grim_mf.cpp" -o "$P/tmp/win32-stubs/retrorbis_grim_mf.o" || return 1
IMGOBJS="$IMGOBJS -C link-arg=$P/tmp/win32-stubs/retrorbis_grim_mf.o"
# Windows VERSIONINFO resource (CompanyName, ProductName, FileDescription, version) embedded in glu32.dll
i686-w64-mingw32-windres -O coff -i "$P/src/retrorbis-grim-loader/native/version.rc" -o "$P/tmp/win32-stubs/version.o" || return 1
export CARGO_TARGET_I686_PC_WINDOWS_GNU_LINKER=i686-w64-mingw32-clang
BUILTINS_LIB="$(find "${LLVM_MINGW}/lib/clang" -name libclang_rt.builtins-i386.a 2>/dev/null | head -n 1)"
if [ -z "$BUILTINS_LIB" ]; then
  echo "error: libclang_rt.builtins-i386.a not found under LLVM_MINGW=${LLVM_MINGW:-<unset>}" >&2
  return 1
fi
export CARGO_TARGET_I686_PC_WINDOWS_GNU_RUSTFLAGS="--remap-path-prefix=$P=/src --remap-path-prefix=$HOME=/build -C link-arg=-Wl,--kill-at -C link-arg=-L$P/tmp/win32-stubs -C link-arg=$BUILTINS_LIB -C link-arg=$P/tmp/win32-stubs/eh_shim.o -C link-arg=-l:libunwind.a -C link-arg=$P/tmp/win32-stubs/glu32_forward.o -C link-arg=$P/src/retrorbis-grim-proxy/glu32.def $IMGOBJS -C link-arg=$P/tmp/win32-stubs/version.o"
