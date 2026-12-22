// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
// Pass «scene»: character reflections in the space of the scene, immediately first of the present of the game.
// + glow of the painted lamps and light probe on the characters in the same pass.
// + stateless particles (a single glDrawArrays of 6*N vertices from gl_VertexID, `screen` blend).
// Shared FFI structs matching src/scene.rs, src/lights.rs, and src/particles.rs.
// NativeParticles 1040 byte). Code our.
#pragma once
extern "C" {
struct RetrOrbisScene {
    int master, reflect;   // scene, scene_reflect
    float strength, blur;  // scene_reflect_strength, scene_reflect_blur (multiply the row of the room)
    int glow; float glow_strength;     // scene_glow, scene_glow_strength
    int probe; float probe_strength;   // scene_probe, scene_probe_strength
    int flicker; float flicker_strength;       // scene_flicker / strength (already baked into RetrOrbisSceneLights intensities)
    int occl; float occl_eps;             // scene_occl (mask visible with the Z of the background R16F), epsilon fixed 0.002
    int particles; float particles_strength;   // scene_particles / strength (density already baked into RetrOrbisSceneParts counts)
    int rays; float rays_strength;             // scene_rays / strength (volumetric light cones drawn in the halo pass)
    int rim; float rim_strength;   // scene_rim
    int contact; float contact_strength;   // scene_contact
    int bloom; float bloom_strength;   // scene_bloom
    int ssr; float ssr_strength;   // scene_ssr
    int fog; float fog_strength;   // scene_fog
    int caustics; float caustics_strength;   // scene_caustics
    int halation; float halation_strength;   // scene_halation
    int vignette; float vignette_strength;   // scene_vignette
    int windows; float windows_strength;   // scene_windows
    int flare; float flare_strength;   // scene_flare
    int air; float air_strength;   // scene_air (living air)
    int aa; float aa_strength;     // scene_aa (3D AA + micro grain)
};
struct RetrOrbisSceneRow {
    int kind, npoly;       // 0 = floor, 1 = water
    float contact, zmin, zmax, strength, blur, ripple, fade;
    float poly[16];        // Normalized 4:3 x, y vertices (y from top)
    char room[32];
};
// lamps (already multiplied by slider and flicker) and probe of the room. lamp[i] = u, v (4:3, y from top), radius
// (height fraction), intensity; lcol[i] = r, g, b, cone_weight.
struct RetrOrbisSceneLights {
    int nlamp, probe_on;
    float probe_v, probe_strength;
    float lamp[24][4];   // MAX_LAMPS 24
    float lcol[24][4];
    int nocc, pad;         // vertices of the occlusion polygon (0 = none)
    float occ[8][2];       // Normalized 4:3 u, v vertices (y from top) of foreground occluder polygon
};
// Room particle emitters (all float for glUniform4fv): ea = first_idx, count, kind, seed; eb = half_size px@1440,
// spark_age, dip_id, nverts; ec = r, g, b, alpha; ed = behind_flag, bg_lit; cum = fan areas; poly = 6 vertices
// per emitter (4:3, y from top). total = quad count for the single instanced draw (6*total vertices, cap 2000).
struct RetrOrbisSceneParts {
    int ne, total; float time; int pad;
    float ea[8][4], eb[8][4], ec[8][4], ed[8][4], cum[8][4];
    float poly[48][2];
};
struct RetrOrbisSceneSrc { const char* vs; const char* feet; const char* feet2; const char* refl; const char* pmip; const char* glow; const char* pvs; const char* pfs; const char* ngdown; const char* ng; };
// pass Next-Gen (src/nextgen.rs NativeNg, 352 byte)
struct RetrOrbisSceneNg {
    float on[4], on2[4], on3[4], key[4], keyc[4];
    int nwin, npoly;
    float win[4][4], wdir[4][4], wcol[4][4];
    float poly[8][2];
    int kind, active;
    float on4[4];   // living air, 3D AA + micro grain, seafloor, -
};
typedef void (*RetrOrbisSceneLogFn)(const char*);
// Called before the present draw (program prog, FBO 0). 0 = pass ran: present color texture is swapped for
// our copy with scene effects until retrorbis_scene_post(); 1 = nothing to do this frame (GL state untouched);
// >= 10 = fatal error (caller disables pass for the session). time = seconds (water ripples).
// row with npoly < 3 = no reflection (the colour copy is still made if there are only glow or probe); lights = glow and probe.
// parts = particles (total 0 = no draw).
int retrorbis_scene_pre(const RetrOrbisScene* p, const RetrOrbisSceneRow* row, const RetrOrbisSceneLights* lights, const RetrOrbisSceneParts* parts, const RetrOrbisSceneSrc* src, RetrOrbisSceneLogFn logfn, unsigned prog, float time, const RetrOrbisSceneNg* ng);
// Called after the present draw: restores the game's original color texture on the color unit.
void retrorbis_scene_post(void);
}
static_assert(sizeof(RetrOrbisScene) == 160, "RetrOrbisScene must be 160 bytes like SceneParams in scene.rs (+ Next-Gen)");
static_assert(sizeof(RetrOrbisSceneNg) == 368, "RetrOrbisSceneNg must be 368 bytes like NativeNg in nextgen.rs");
static_assert(sizeof(RetrOrbisSceneParts) == 1040, "RetrOrbisSceneParts must be 1040 bytes like NativeParticles in particles.rs");
static_assert(sizeof(RetrOrbisSceneLights) == 856, "RetrOrbisSceneLights must be 856 bytes like NativeLights in lights.rs (MAX_LAMPS 24)");
static_assert(sizeof(RetrOrbisSceneRow) == 132, "RetrOrbisSceneRow must be 132 bytes like NativeRow in scene.rs");
