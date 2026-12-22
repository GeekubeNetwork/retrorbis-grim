// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
/* retrorbis-grim-probe2: pure C probe without CRT or Rust. Acts as a glu32.dll proxy.
 * Entry: probe_dllmain (stdcall, @12). Gli export glu* stanno in glu32_forward.c (52 simboli).
 * Build VARIANT: -DMODE=0 silent (calls no APIs, returns TRUE; only forwarder imports)
 *                -DMODE=1 writes retrorbis-grim-probe2.log (CreateFileW/WriteFile) on attach
 * Codice nostro. */
#include <windows.h>

void retrorbis_glu_set_self(HMODULE self);

#ifndef MODE
#define MODE 1
#endif


#if MODE == 1
static WCHAR g_log[600];
static WCHAR g_tmp[600];

static void set_name(WCHAR *d, int i) {
    static const char n[] = "retrorbis-grim-probe2.log";
    int k = 0;
    while (n[k]) d[i++] = (WCHAR)n[k++];
    d[i] = 0;
}

static void append(const char *msg, DWORD len) {
    WCHAR *paths[2];
    int p;
    paths[0] = g_log;
    paths[1] = g_tmp;
    for (p = 0; p < 2; p++) {
        HANDLE h;
        DWORD w = 0;
        BOOL ok;
        if (!paths[p][0]) continue;
        h = CreateFileW(paths[p], FILE_APPEND_DATA, FILE_SHARE_READ | FILE_SHARE_WRITE, 0, OPEN_ALWAYS, FILE_ATTRIBUTE_NORMAL, 0);
        if (h == INVALID_HANDLE_VALUE) continue;
        ok = WriteFile(h, msg, len, &w, 0);
        CloseHandle(h);
        if (ok) return;
    }
}
#define LOGSTR(s) append(s, (DWORD)(sizeof(s) - 1))
#endif

BOOL WINAPI probe_dllmain(HINSTANCE h, DWORD reason, LPVOID r) {
    (void)r;
#if MODE == 1
    if (reason == DLL_PROCESS_ATTACH) {
        DWORD n;
        retrorbis_glu_set_self(h);
        n = GetModuleFileNameW(h, g_log, 560);
        DWORD m;
        if (n > 0 && n < 560) {
            int i = (int)n;
            while (i > 0 && g_log[i - 1] != L'\\') i--;
            set_name(g_log, i);
        } else {
            g_log[0] = 0;
        }
        m = GetTempPathW(560, g_tmp);
        if (m > 0 && m < 560) set_name(g_tmp, (int)m); else g_tmp[0] = 0;
        LOGSTR("retrorbis-grim-probe2 0.10.3 (C, 52 export): DLL_PROCESS_ATTACH raggiunto.\r\n");
    }
#else
    if (reason == DLL_PROCESS_ATTACH) retrorbis_glu_set_self(h);
    (void)reason;
#endif
    return TRUE;
}

