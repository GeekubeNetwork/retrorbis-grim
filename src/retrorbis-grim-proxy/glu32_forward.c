// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
/* glu32_forward.c — . Codice nostro.
 * Exports all 52 Windows glu32 symbols (matching names and ordinals 1-52).
 * On first call, each stub lazily resolves the real pointer from system glu32
 * (GetSystemDirectoryW + "\\glu32.dll", i.e. SysWOW64 in a 32-bit process) and tail-jumps there.
 * Leaves arguments and stack untouched: works with any calling convention (WINAPI/stdcall).
 * Never call LoadLibrary("glu32.dll") without a full path, as that would reload this DLL.
 */
#include <windows.h>

#define NEXPORT 52

static const char *const kNames[NEXPORT] = {
    "gluBeginCurve",
    "gluBeginPolygon",
    "gluBeginSurface",
    "gluBeginTrim",
    "gluBuild1DMipmaps",
    "gluBuild2DMipmaps",
    "gluCylinder",
    "gluDeleteNurbsRenderer",
    "gluDeleteQuadric",
    "gluDeleteTess",
    "gluDisk",
    "gluEndCurve",
    "gluEndPolygon",
    "gluEndSurface",
    "gluEndTrim",
    "gluErrorString",
    "gluErrorUnicodeStringEXT",
    "gluGetNurbsProperty",
    "gluGetString",
    "gluGetTessProperty",
    "gluLoadSamplingMatrices",
    "gluLookAt",
    "gluNewNurbsRenderer",
    "gluNewQuadric",
    "gluNewTess",
    "gluNextContour",
    "gluNurbsCallback",
    "gluNurbsCurve",
    "gluNurbsProperty",
    "gluNurbsSurface",
    "gluOrtho2D",
    "gluPartialDisk",
    "gluPerspective",
    "gluPickMatrix",
    "gluProject",
    "gluPwlCurve",
    "gluQuadricCallback",
    "gluQuadricDrawStyle",
    "gluQuadricNormals",
    "gluQuadricOrientation",
    "gluQuadricTexture",
    "gluScaleImage",
    "gluSphere",
    "gluTessBeginContour",
    "gluTessBeginPolygon",
    "gluTessCallback",
    "gluTessEndContour",
    "gluTessEndPolygon",
    "gluTessNormal",
    "gluTessProperty",
    "gluTessVertex",
    "gluUnProject",
};

static void *kPtrs[NEXPORT];
static HMODULE kMod;
static HMODULE kSelf;

void retrorbis_glu_set_self(HMODULE self) { kSelf = self; }

static void ensure(void) {
    WCHAR path[400];
    UINT n;
    HMODULE m;
    int i;
    if (kMod) return;
    n = GetSystemDirectoryW(path, 300);
    if (n == 0 || n >= 300) return;
    {
        const WCHAR tail[] = L"\\glu32.dll";
        int k;
        for (k = 0; tail[k]; k++) path[n + k] = tail[k];
        path[n + k] = 0;
    }
    m = LoadLibraryW(path);
    if (!m || m == kSelf) return;
    for (i = 0; i < NEXPORT; i++) kPtrs[i] = (void *)GetProcAddress(m, kNames[i]);
    kMod = m;
}

/* cdecl: index on stack, pointer returned in EAX; preserves EBX/ESI/EDI/EBP. */
__attribute__((used))
void *retrorbis_glu_resolve(int idx) {
    if ((unsigned)idx >= NEXPORT) return 0;
    if (!kPtrs[idx]) ensure();
    return kPtrs[idx];
}

#if defined(__i386__)
#define STUB(name, idx) \
    __attribute__((naked, used)) void name(void) { \
        __asm__ __volatile__( \
            "pushl $" #idx "\n\t" \
            "call _retrorbis_glu_resolve\n\t" \
            "addl $4, %%esp\n\t" \
            "testl %%eax, %%eax\n\t" \
            "je 1f\n\t" \
            "jmp *%%eax\n" \
            "1: ret\n" \
            : : : "memory" \
        ); \
    }
#else
#error solo i686
#endif

STUB(gluBeginCurve, 0)
STUB(gluBeginPolygon, 1)
STUB(gluBeginSurface, 2)
STUB(gluBeginTrim, 3)
STUB(gluBuild1DMipmaps, 4)
STUB(gluBuild2DMipmaps, 5)
STUB(gluCylinder, 6)
STUB(gluDeleteNurbsRenderer, 7)
STUB(gluDeleteQuadric, 8)
STUB(gluDeleteTess, 9)
STUB(gluDisk, 10)
STUB(gluEndCurve, 11)
STUB(gluEndPolygon, 12)
STUB(gluEndSurface, 13)
STUB(gluEndTrim, 14)
STUB(gluErrorString, 15)
STUB(gluErrorUnicodeStringEXT, 16)
STUB(gluGetNurbsProperty, 17)
STUB(gluGetString, 18)
STUB(gluGetTessProperty, 19)
STUB(gluLoadSamplingMatrices, 20)
STUB(gluLookAt, 21)
STUB(gluNewNurbsRenderer, 22)
STUB(gluNewQuadric, 23)
STUB(gluNewTess, 24)
STUB(gluNextContour, 25)
STUB(gluNurbsCallback, 26)
STUB(gluNurbsCurve, 27)
STUB(gluNurbsProperty, 28)
STUB(gluNurbsSurface, 29)
STUB(gluOrtho2D, 30)
STUB(gluPartialDisk, 31)
STUB(gluPerspective, 32)
STUB(gluPickMatrix, 33)
STUB(gluProject, 34)
STUB(gluPwlCurve, 35)
STUB(gluQuadricCallback, 36)
STUB(gluQuadricDrawStyle, 37)
STUB(gluQuadricNormals, 38)
STUB(gluQuadricOrientation, 39)
STUB(gluQuadricTexture, 40)
STUB(gluScaleImage, 41)
STUB(gluSphere, 42)
STUB(gluTessBeginContour, 43)
STUB(gluTessBeginPolygon, 44)
STUB(gluTessCallback, 45)
STUB(gluTessEndContour, 46)
STUB(gluTessEndPolygon, 47)
STUB(gluTessNormal, 48)
STUB(gluTessProperty, 49)
STUB(gluTessVertex, 50)
STUB(gluUnProject, 51)
