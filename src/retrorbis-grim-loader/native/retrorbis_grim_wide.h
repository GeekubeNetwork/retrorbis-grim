// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
// 16:9 pass `true fake`: CRT C2 + antialiased edge + glass. Struct shared with src/wide.rs (WideParams, repr(C), 68 bytes). Our own code.
#pragma once
extern "C" {
struct RetrOrbisWide {
    int q2, crt, glass, dither;
    float crt_k, crt_vignette, crt_scan, crt_mask, crt_round, glass_reflect, glass_shadow, glass_glare, glass_ca;
    // Q2/uniform balance, CRT on the menu, CRT on the startup logos, click on the edges
    float balance;
    int crt_menu, crt_intro, click_edges;
};
struct RetrOrbisWideSrc { const char* vs; const char* fs; };
typedef void (*RetrOrbisWideLogFn)(const char*);
// 0 = ok; other = error (the caller turns the pass off for the session). w, h = sizes of the back buffer (SDL drawable).
int retrorbis_wide_frame(const RetrOrbisWide* p, const float* r3, const RetrOrbisWideSrc* src, RetrOrbisWideLogFn logfn, int w, int h);
// F12/toggle cross-fade: mode 0 copies back buffer (outgoing state), mode 1 renders dissolve (a = old weight, dg = Degauss). 0 = ok, 2 = size changed.
int retrorbis_trans_frame(int mode, float a, float dg, const RetrOrbisWideSrc* src, RetrOrbisWideLogFn logfn, int w, int h);
// screenshot (F8). Reads the finished back buffer (w x h, RGBA8, rows from bottom) into out (w*h*4 bytes). 0 = ok.
int retrorbis_wide_readback(RetrOrbisWideLogFn logfn, int w, int h, unsigned char* out);
}
static_assert(sizeof(RetrOrbisWide) == 68, "RetrOrbisWide must be 68 bytes like WideParams in wide.rs");
