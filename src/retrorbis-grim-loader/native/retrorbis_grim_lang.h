// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
// RetrOrbis for Grim Fandango (retrorbis_grim) - retrorbis-grim-loader. Developer: Geekube Network.
#include <stdlib.h>
#include <string.h>
#include <stdio.h>
// external language files RetrOrbis\grim\lang\en.toml and RetrOrbis\grim\lang\it.toml.
// Included once by retrorbis_ovl.cpp after T() and g_lang are declared.
// Rules:
// - every key of retrorbis_lang_table.h can be overridden per language by the matching file;
// - a missing file, a missing key or an invalid value keeps the built-in text of the current language
//   (built-in English for English, built-in Italian for Italian), so no text is ever blank;
// - an override is rejected (built-in kept) when it is empty, when its hidden Dear ImGui ID suffix
//   (##... / ###...) differs from the built-in one, or when its printf placeholders differ;
// - the files are read once, at overlay startup; the Language switch in F10 picks EN or IT live.
#include "retrorbis_grim_lang_table.h"

static char* g_lang_over[LANG_COUNT][2] = {};
static int g_lang_loaded = 0;

static const char* lang_id_suffix(const char* s) {
    const char* p = strstr(s, "##");
    return p ? p : "";
}
// printf conversions in order, "%%" skipped
static void lang_specs(const char* s, char* out, int cap) {
    int n = 0;
    for (const char* p = s; *p; p++) {
        if (*p != '%') continue;
        if (p[1] == '%') { p++; continue; }
        const char* q = p + 1;
        while (*q && strchr("-+ #0123456789.", *q)) q++;
        while (*q && strchr("hljztL", *q)) q++;
        if (*q && n < cap - 2) { out[n++] = *q; out[n++] = ','; }
        if (*q) p = q; else break;
    }
    out[n] = 0;
}
static bool lang_compatible(const char* base, const char* over) {
    if (!over[0]) return false;
    if (strcmp(lang_id_suffix(base), lang_id_suffix(over)) != 0) return false;
    char a[64], b[64];
    lang_specs(base, a, sizeof a); lang_specs(over, b, sizeof b);
    return strcmp(a, b) == 0;
}
static int lang_find(const char* key) {
    for (int i = 0; i < LANG_COUNT; i++) if (!strcmp(LANG_TABLE[i].key, key)) return i;
    return -1;
}
// Reads one TOML basic string starting at s[0] == '"'. Returns false on malformed input.
static bool lang_parse_string(const char* s, char* out, int cap) {
    int n = 0;
    if (*s != '"') return false;
    for (const char* p = s + 1; *p; p++) {
        unsigned cp = 0; int len = 0;
        if (*p == '"') { out[n] = 0; return true; }
        if (*p == '\\') {
            p++;
            switch (*p) {
                case '"': cp = '"'; break;
                case '\\': cp = '\\'; break;
                case 'n': cp = '\n'; break;
                case 't': cp = '\t'; break;
                case 'r': cp = '\r'; break;
                case 'u': case 'U': {
                    int k = (*p == 'u') ? 4 : 8;
                    cp = 0;
                    for (int j = 0; j < k; j++) {
                        char c = p[1]; int v;
                        if (c >= '0' && c <= '9') v = c - '0';
                        else if (c >= 'a' && c <= 'f') v = c - 'a' + 10;
                        else if (c >= 'A' && c <= 'F') v = c - 'A' + 10;
                        else return false;
                        cp = cp * 16 + (unsigned)v; p++;
                    }
                    break;
                }
                default: return false;
            }
            if (cp < 0x80) { len = 1; if (n + len >= cap) return false; out[n++] = (char)cp; }
            else if (cp < 0x800) { if (n + 2 >= cap) return false; out[n++] = (char)(0xC0 | (cp >> 6)); out[n++] = (char)(0x80 | (cp & 0x3F)); }
            else if (cp < 0x10000) { if (n + 3 >= cap) return false; out[n++] = (char)(0xE0 | (cp >> 12)); out[n++] = (char)(0x80 | ((cp >> 6) & 0x3F)); out[n++] = (char)(0x80 | (cp & 0x3F)); }
            else { if (n + 4 >= cap) return false; out[n++] = (char)(0xF0 | (cp >> 18)); out[n++] = (char)(0x80 | ((cp >> 12) & 0x3F)); out[n++] = (char)(0x80 | ((cp >> 6) & 0x3F)); out[n++] = (char)(0x80 | (cp & 0x3F)); }
            continue;
        }
        if (n + 1 >= cap) return false;
        out[n++] = *p;
    }
    return false;
}
static char* lang_dup(const char* s) {
    size_t n = strlen(s) + 1;
    char* d = (char*)malloc(n);
    if (d) memcpy(d, s, n);
    return d;
}
// Loads one language file (li = 0 English, 1 Italian). Returns the number of applied overrides, -1 if the file is missing.
static int lang_load_file(const char* path, int li, RetrOrbisLogFn logfn) {
    FILE* f = fopen(path, "rb");
    if (!f) return -1;
    static char line[4096];
    static char val[4096];
    int applied = 0, rejected = 0, unknown = 0, lineno = 0;
    while (fgets(line, sizeof line, f)) {
        lineno++;
        char* p = line;
        if (lineno == 1 && (unsigned char)p[0] == 0xEF && (unsigned char)p[1] == 0xBB && (unsigned char)p[2] == 0xBF) p += 3;   // UTF-8 BOM
        while (*p == ' ' || *p == '\t') p++;
        if (*p == '#' || *p == '\r' || *p == '\n' || !*p) continue;
        if (*p == '[') continue;   // table header, ignored
        char key[96]; int kn = 0;
        if (*p == '"') {
            p++;
            while (*p && *p != '"' && kn < (int)sizeof key - 1) key[kn++] = *p++;
            if (*p == '"') p++;
        } else {
            while (*p && *p != ' ' && *p != '\t' && *p != '=' && kn < (int)sizeof key - 1) key[kn++] = *p++;
        }
        key[kn] = 0;
        while (*p == ' ' || *p == '\t') p++;
        if (*p != '=') { rejected++; continue; }
        p++;
        while (*p == ' ' || *p == '\t') p++;
        if (!lang_parse_string(p, val, sizeof val)) { rejected++; continue; }
        int i = lang_find(key);
        if (i < 0) { unknown++; continue; }
        const S::Tr* tr = LANG_TABLE[i].tr;
        const char* base = li == 1 ? tr->it : tr->en;
        if (!lang_compatible(base, val)) {
            rejected++;
            if (logfn && rejected <= 8) { char m[200]; snprintf(m, sizeof m, "lang: %s line %d: key %s rejected (empty, different ## ID or different %% placeholders): built-in text kept", li ? "it.toml" : "en.toml", lineno, key); logfn(m); }
            continue;
        }
        char* d = lang_dup(val);
        if (!d) continue;
        if (g_lang_over[i][li]) free(g_lang_over[i][li]);
        g_lang_over[i][li] = d;
        applied++;
    }
    fclose(f);
    if (logfn) { char m[240]; snprintf(m, sizeof m, "lang: %s loaded: %d of %d texts overridden, %d rejected, %d unknown keys", li ? "it.toml" : "en.toml", applied, LANG_COUNT, rejected, unknown); logfn(m); }
    return applied;
}
// Directory of this DLL (the game folder), from an address inside this module.
static bool lang_dll_dir(char* out, int cap) {
    HMODULE self = NULL;
    if (!GetModuleHandleExA(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, (LPCSTR)&lang_dll_dir, &self)) return false;
    DWORD n = GetModuleFileNameA(self, out, (DWORD)cap);
    if (n == 0 || n >= (DWORD)cap) return false;
    char* slash = strrchr(out, '\\');
    if (!slash) return false;
    *slash = 0;
    return true;
}
static void lang_load_all(RetrOrbisLogFn logfn) {
    if (g_lang_loaded) return;
    g_lang_loaded = 1;
    char dir[600];
    if (!lang_dll_dir(dir, sizeof dir)) { if (logfn) logfn("lang: game folder not found: built-in texts used"); return; }
    const char* names[2] = { "en.toml", "it.toml" };
    for (int li = 0; li < 2; li++) {
        char path[700];
        snprintf(path, sizeof path, "%s\\RetrOrbis\\grim\\lang\\%s", dir, names[li]);
        int r = lang_load_file(path, li, logfn);
        if (r < 0 && logfn) { char m[160]; snprintf(m, sizeof m, "lang: RetrOrbis\\grim\\lang\\%s not found: built-in %s texts used", names[li], li ? "Italian" : "English"); logfn(m); }
    }
}
// Override lookup for T(): same Tr object as in the table.
static const char* lang_override(const S::Tr& t, int li) {
    if (!g_lang_loaded) return NULL;
    for (int i = 0; i < LANG_COUNT; i++) {
        if (LANG_TABLE[i].tr == &t) return g_lang_over[i][li];
    }
    return NULL;
}
