// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
// post-process effects: struct shared with src/fx.rs (FxParams, repr(C), 168 bytes). Our own code.
#pragma once
extern "C" {
struct RetrOrbisFx {
    int master, bloom, grade, sharpen, grain, vignette, area43;
    float bloom_strength, bloom_threshold, exposure, contrast, saturation, warmth, sharpen_amount, grain_amount, vignette_amount;
    unsigned frame;
    // Color/grading group appended at the end so the first 68 bytes keep ABI compatibility.
    int crt, ca, lut, flare, lut_preset, lut_cur;
    float crt_amount, crt_mask, crt_curve, ca_amount, grain_size, grain_mid, lut_strength, flare_amount;
    float lut_lift[3], lut_gamma[3], lut_gain[3], lut_sat;
    int look;   // Selected Look preset index (0 = Original), UI label only for F10.
    float degauss;   // Degauss 1 -> 0
    float demake;    // PS1 1998 Demake Mode 0..1
    float noir;      // Calavera Silver Screen Noir Mode 0..1
};
struct RetrOrbisFxSrc { const char* vs; const char* bright; const char* blur; const char* composite; };
typedef void (*RetrOrbisFxLogFn)(const char*);
// 0 = ok; other = error (the caller turns the effects off for the session and does not retry).
int retrorbis_fx_frame(const RetrOrbisFx* p, const RetrOrbisFxSrc* src, RetrOrbisFxLogFn logfn);
}
static_assert(sizeof(RetrOrbisFx) == 180, "RetrOrbisFx must be 180 bytes like FxParams in fx.rs");
