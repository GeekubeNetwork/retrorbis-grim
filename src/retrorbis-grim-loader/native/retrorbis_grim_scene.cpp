// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
// `scene` pass for retrorbis-grim-loader: reflections of the characters only, in scene space.
// Runs in the present draw of the game (textured_gamma_quad_p on FBO 0), BEFORE the draw: therefore before Q2/CRT/glass.
// Reads the scene colour (present texture) and the R32F mask of the game, writes an OWN copy with the reflection and the
// temporarily bound in place of the game's color texture for that draw only; the game texture is never mutated.
// With the pass off (default) the caller (Rust) never enters here: no extra GL calls.
// in the same colour copy, after the reflection, glow of the painted lamps (`screen` blend, covered
// only by the characters) and light probe on the characters (20x15 mip of the colour without mask, multiplicative blend on the
// pixel of the mask, inside the same pass of the reflection). Shader and algorithm in src/lights.rs and src/scene.rs.
// particles without state in the same copies, after the lamps: a single glDrawArrays(GL_TRIANGLES, 0, 6·N)
// drawn with an empty VAO (vertices from gl_VertexID), screen blending, and behind-character occlusion.
// GL functions resolved at runtime with the real opengl32/wglGetProcAddress (as retrorbis_fx.cpp); GL state saved and restored as it was.
#include <windows.h>
#include <string.h>
#include <stdio.h>
#include <math.h>
#include "retrorbis_grim_scene.h"

typedef unsigned GLenum; typedef unsigned GLuint; typedef int GLint; typedef int GLsizei; typedef float GLfloat; typedef unsigned char GLboolean; typedef char GLchar;
typedef unsigned long long GLuint64;
#define F(ret, name, args) typedef ret(WINAPI* PFN_##name) args; static PFN_##name name##_;
F(void, glGetIntegerv, (GLenum, GLint*))
F(void, glGetBooleanv, (GLenum, GLboolean*))
F(GLboolean, glIsEnabled, (GLenum))
F(GLboolean, glIsTexture, (GLuint))
F(void, glEnable, (GLenum))
F(void, glDisable, (GLenum))
F(void, glColorMask, (GLboolean, GLboolean, GLboolean, GLboolean))
F(void, glViewport, (GLint, GLint, GLsizei, GLsizei))
F(void, glScissor, (GLint, GLint, GLsizei, GLsizei))
F(void, glBindTexture, (GLenum, GLuint))
F(void, glGenTextures, (GLsizei, GLuint*))
F(void, glTexImage2D, (GLenum, GLint, GLint, GLsizei, GLsizei, GLint, GLenum, GLenum, const void*))
F(void, glTexParameteri, (GLenum, GLenum, GLint))
F(void, glGetTexParameteriv, (GLenum, GLenum, GLint*))
F(void, glGetTexLevelParameteriv, (GLenum, GLint, GLenum, GLint*))
F(void, glDrawArrays, (GLenum, GLint, GLsizei))
F(GLenum, glGetError, (void))
F(void, glReadBuffer, (GLenum))
F(void, glDrawBuffer, (GLenum))
F(void, glActiveTexture, (GLenum))
F(void, glBindFramebuffer, (GLenum, GLuint))
F(void, glGenFramebuffers, (GLsizei, GLuint*))
F(void, glFramebufferTexture2D, (GLenum, GLenum, GLenum, GLuint, GLint))
F(GLenum, glCheckFramebufferStatus, (GLenum))
F(GLuint, glCreateShader, (GLenum))
F(void, glShaderSource, (GLuint, GLsizei, const GLchar* const*, const GLint*))
F(void, glCompileShader, (GLuint))
F(void, glGetShaderiv, (GLuint, GLenum, GLint*))
F(void, glGetShaderInfoLog, (GLuint, GLsizei, GLsizei*, GLchar*))
F(void, glDeleteShader, (GLuint))
F(GLuint, glCreateProgram, (void))
F(void, glAttachShader, (GLuint, GLuint))
F(void, glLinkProgram, (GLuint))
F(void, glGetProgramiv, (GLuint, GLenum, GLint*))
F(void, glGetProgramInfoLog, (GLuint, GLsizei, GLsizei*, GLchar*))
F(void, glUseProgram, (GLuint))
F(GLint, glGetUniformLocation, (GLuint, const GLchar*))
F(void, glGetUniformiv, (GLuint, GLint, GLint*))
F(void, glUniform1i, (GLint, GLint))
F(void, glUniform1f, (GLint, GLfloat))
F(void, glUniform2f, (GLint, GLfloat, GLfloat))
F(void, glUniform3f, (GLint, GLfloat, GLfloat, GLfloat))
F(void, glUniform4f, (GLint, GLfloat, GLfloat, GLfloat, GLfloat))
F(void, glUniform2fv, (GLint, GLsizei, const GLfloat*))
F(void, glUniform3fv, (GLint, GLsizei, const GLfloat*))
F(void, glUniform4fv, (GLint, GLsizei, const GLfloat*))
F(void, glBlendFuncSeparate, (GLenum, GLenum, GLenum, GLenum))
F(void, glBlendEquationSeparate, (GLenum, GLenum))
F(void, glGenVertexArrays, (GLsizei, GLuint*))
F(void, glBindVertexArray, (GLuint))
F(void, glBindBuffer, (GLenum, GLuint))
F(void, glBindSampler, (GLuint, GLuint))
F(void, glGenSamplers, (GLsizei, GLuint*))
F(void, glSamplerParameteri, (GLuint, GLenum, GLint))
F(void, glGenQueries, (GLsizei, GLuint*))
F(void, glQueryCounter, (GLuint, GLenum))
F(void, glGetQueryObjectiv, (GLuint, GLenum, GLint*))
F(void, glGetQueryObjectui64v, (GLuint, GLenum, GLuint64*))
#undef F
typedef void*(WINAPI* PFN_wglGetProcAddress)(const char*);

enum : GLenum {
    TEX2D = 0x0DE1, TEXTURE0 = 0x84C0, RGBA = 0x1908, RED = 0x1903, FLOATT = 0x1406, NEAREST = 0x2600, LINEAR = 0x2601, CLAMP_EDGE = 0x812F,
    MIN_F = 0x2801, MAG_F = 0x2800, WRAP_S = 0x2802, WRAP_T = 0x2803, FB = 0x8D40, READ_FB = 0x8CA8, DRAW_FB = 0x8CA9,
    COLOR0 = 0x8CE0, FB_COMPLETE = 0x8CD5, VS_T = 0x8B31, FS_T = 0x8B30, COMPILE_ST = 0x8B81, LINK_ST = 0x8B82, TRIANGLES = 0x0004,
    BLEND = 0x0BE2, DEPTH_TEST = 0x0B71, STENCIL_TEST = 0x0B90, CULL = 0x0B44, SCISSOR = 0x0C11, SRGB = 0x8DB9,
    ARRAY_BUF = 0x8892, UNPACK_BUF = 0x88EC, R32F = 0x822E, R16F = 0x822D, TEX_W = 0x1000, TEX_H = 0x1001, TEX_IFMT = 0x1003,
    TIMESTAMP = 0x8E28, Q_RESULT = 0x8866, Q_AVAIL = 0x8867,
    Q_PROGRAM = 0x8B8D, Q_VAO = 0x85B5, Q_ARRAY_BUF = 0x8894, Q_ACTIVE_TEX = 0x84E0, Q_TEX2D = 0x8069, Q_SAMPLER = 0x8919,
    Q_DRAW_FB = 0x8CA6, Q_READ_FB = 0x8CAA, Q_VIEWPORT = 0x0BA2, Q_COLOR_MASK = 0x0C23, Q_DRAW_BUF = 0x0C01,
    Q_UNPACK_BUF = 0x88EF, Q_SCISSOR_BOX = 0x0C10,
    RGBA8 = 0x8058, RGBA16F = 0x881A, SRC_ALPHA_ = 0x0302, ONE_MINUS_SRC_ALPHA_ = 0x0303, UBYTE = 0x1401, ZERO_ = 0, ONE_ = 1, ONE_MINUS_SRC_COLOR = 0x0301, FUNC_ADD = 0x8006,
    Q_BLEND_SRC_RGB = 0x80C9, Q_BLEND_DST_RGB = 0x80C8, Q_BLEND_SRC_A = 0x80CB, Q_BLEND_DST_A = 0x80CA, Q_BLEND_EQ_RGB = 0x8009, Q_BLEND_EQ_A = 0x883D
};

namespace {
RetrOrbisSceneLogFn g_log = 0;
void say(const char* s) { if (g_log) g_log(s); }
bool g_loaded = false, g_ready = false;
GLuint g_vao = 0, g_p_feet = 0, g_p_feet2 = 0, g_p_refl = 0, g_s_lin = 0, g_s_near = 0;
GLuint g_tex_o = 0, g_tex_f[2] = {0, 0}, g_fb_o = 0, g_fb_f[2] = {0, 0};
GLuint g_p_pmip = 0, g_p_glow = 0, g_tex_p = 0, g_fb_p = 0;   // probe and glow
unsigned g_lights_frames = 0, g_parts_frames = 0;
GLuint g_p_part = 0;   // particles
GLuint g_p_ng = 0, g_p_ngd = 0, g_tex_q = 0, g_fb_q = 0; int g_qw = 0, g_qh = 0; unsigned g_ng_frames = 0;   // Next-Gen
float g_probe_t = -1.0f; char g_probe_room[32] = {0};   // time and room of the last probe average
int g_w = 0, g_h = 0, g_cells = 0; GLint g_ifmt = 0;
GLuint g_mask = 0;                // Last R32F character depth mask seen bound to present (reused if unbound for a frame)
GLuint g_bgz = 0; int g_bgz_state = -1;   // Z of the background R16F seen at present; logged state (0 absent, 1 found, 2 off)
GLuint g_col_prog = 0; GLint g_col_unit = -1;
int g_pending_unit = -1; GLuint g_pending_tex = 0;
unsigned g_frames = 0, g_skip_log = 0;
// GPU times: 8 timestamp pairs read without waiting (4+ frames later)
GLuint g_q[8][2]; bool g_q_used[8]; unsigned g_qi = 0; bool g_q_ok = false;
float g_us[600]; int g_us_n = 0; char g_us_room[32] = {0};
// timestamp before the particles (time of the particles alone = pass end - this)
GLuint g_qp[8]; bool g_qp_used[8]; float g_pus[600]; int g_pus_n = 0; int g_pq = 0;

template <class T> bool res(T& f, HMODULE m, PFN_wglGetProcAddress wgpa, const char* n) {
    f = (T)GetProcAddress(m, n);
    if (!f && wgpa) { void* p = wgpa(n); if (p && (size_t)p > 3 && p != (void*)-1) f = (T)p; }
    return f != 0;
}

bool load(char* why, int whyn) {
    HMODULE o = GetModuleHandleA("opengl32.dll");
    if (!o) { snprintf(why, whyn, "scene: opengl32 not available"); return false; }
    PFN_wglGetProcAddress wgpa = (PFN_wglGetProcAddress)GetProcAddress(o, "wglGetProcAddress");
    if (!wgpa) { snprintf(why, whyn, "scene: wglGetProcAddress missing"); return false; }
#define R(name) if (!res(name##_, o, wgpa, #name)) { snprintf(why, whyn, "scene: missing GL function: %s", #name); return false; }
    R(glGetIntegerv) R(glGetBooleanv) R(glIsEnabled) R(glIsTexture) R(glEnable) R(glDisable) R(glColorMask) R(glViewport) R(glScissor)
    R(glBindTexture) R(glGenTextures) R(glTexImage2D) R(glTexParameteri) R(glGetTexParameteriv) R(glGetTexLevelParameteriv) R(glDrawArrays)
    R(glGetError) R(glReadBuffer) R(glDrawBuffer) R(glActiveTexture) R(glBindFramebuffer) R(glGenFramebuffers) R(glFramebufferTexture2D)
    R(glCheckFramebufferStatus) R(glCreateShader) R(glShaderSource) R(glCompileShader) R(glGetShaderiv) R(glGetShaderInfoLog) R(glDeleteShader)
    R(glCreateProgram) R(glAttachShader) R(glLinkProgram) R(glGetProgramiv) R(glGetProgramInfoLog) R(glUseProgram) R(glGetUniformLocation)
    R(glGetUniformiv) R(glUniform1i) R(glUniform1f) R(glUniform2f) R(glUniform4f) R(glUniform2fv) R(glGenVertexArrays) R(glBindVertexArray)
    R(glBindBuffer) R(glBindSampler) R(glGenSamplers) R(glSamplerParameteri)
    R(glUniform3f) R(glUniform3fv) R(glUniform4fv) R(glBlendFuncSeparate) R(glBlendEquationSeparate)
#undef R
    // optional GPU timings: without these functions the pass still runs (only no time lines)
    g_q_ok = res(glGenQueries_, o, wgpa, "glGenQueries") && res(glQueryCounter_, o, wgpa, "glQueryCounter") &&
             res(glGetQueryObjectiv_, o, wgpa, "glGetQueryObjectiv") && res(glGetQueryObjectui64v_, o, wgpa, "glGetQueryObjectui64v");
    return true;
}

GLuint compile(GLenum type, const char* src, const char* name) {
    GLuint s = glCreateShader_(type);
    glShaderSource_(s, 1, &src, 0);
    glCompileShader_(s);
    GLint ok = 0; glGetShaderiv_(s, COMPILE_ST, &ok);
    if (!ok) {
        char info[512] = {0}, line[640];
        glGetShaderInfoLog_(s, sizeof(info) - 1, 0, info);
        snprintf(line, sizeof(line), "scene: shader %s does not compile: %s", name, info); say(line);
        glDeleteShader_(s); return 0;
    }
    return s;
}
GLuint program(const char* vs, const char* fs, const char* name) {
    GLuint v = compile(VS_T, vs, "vs"); if (!v) return 0;
    GLuint f = compile(FS_T, fs, name); if (!f) { glDeleteShader_(v); return 0; }
    GLuint p = glCreateProgram_();
    glAttachShader_(p, v); glAttachShader_(p, f); glLinkProgram_(p);
    glDeleteShader_(v); glDeleteShader_(f);
    GLint ok = 0; glGetProgramiv_(p, LINK_ST, &ok);
    if (!ok) {
        char info[512] = {0}, line[640];
        glGetProgramInfoLog_(p, sizeof(info) - 1, 0, info);
        snprintf(line, sizeof(line), "scene: program %s does not link: %s", name, info); say(line);
        return 0;
    }
    return p;
}

int build(const RetrOrbisSceneSrc* src) {
    g_p_feet = program(src->vs, src->feet, "feet"); if (!g_p_feet) return 11;
    g_p_feet2 = program(src->vs, src->feet2, "feet2"); if (!g_p_feet2) return 12;
    g_p_refl = program(src->vs, src->refl, "reflection"); if (!g_p_refl) return 13;
    g_p_pmip = program(src->vs, src->pmip, "probe mip"); if (!g_p_pmip) return 17;
    g_p_glow = program(src->vs, src->glow, "glow"); if (!g_p_glow) return 18;
    g_p_part = program(src->pvs, src->pfs, "particelle"); if (!g_p_part) return 22;
    g_p_ngd = program(src->vs, src->ngdown, "ng_downsample"); if (!g_p_ngd) return 23;
    g_p_ng = program(src->vs, src->ng, "ng next-gen"); if (!g_p_ng) return 24;
    glGenTextures_(1, &g_tex_q); glGenFramebuffers_(1, &g_fb_q);
    if (!g_tex_q || !g_fb_q) { say("scene: Next-Gen GL resources not created"); return 14; }
    glGenVertexArrays_(1, &g_vao);
    glGenTextures_(1, &g_tex_o); glGenTextures_(2, g_tex_f);
    glGenFramebuffers_(1, &g_fb_o); glGenFramebuffers_(2, g_fb_f);
    glGenSamplers_(1, &g_s_lin); glGenSamplers_(1, &g_s_near);
    if (!g_vao || !g_tex_o || !g_tex_f[0] || !g_tex_f[1] || !g_fb_o || !g_fb_f[0] || !g_fb_f[1] || !g_s_lin || !g_s_near) { say("scene: GL resources not created"); return 14; }
    GLuint sm[2] = {g_s_lin, g_s_near}; GLint flt[2] = {LINEAR, NEAREST};
    for (int i = 0; i < 2; i++) {
        glSamplerParameteri_(sm[i], MIN_F, flt[i]); glSamplerParameteri_(sm[i], MAG_F, flt[i]);
        glSamplerParameteri_(sm[i], WRAP_S, CLAMP_EDGE); glSamplerParameteri_(sm[i], WRAP_T, CLAMP_EDGE);
    }
    if (g_q_ok) { glGenQueries_(16, &g_q[0][0]); memset(g_q_used, 0, sizeof(g_q_used)); glGenQueries_(8, g_qp); memset(g_qp_used, 0, sizeof(g_qp_used)); }
    // Light probe 20x15 RGBA8 mip target (linear filtering via sampler g_s_lin).
    glGenTextures_(1, &g_tex_p); glGenFramebuffers_(1, &g_fb_p);
    if (!g_tex_p || !g_fb_p) { say("scene: probe GL resources not created"); return 14; }
    glBindTexture_(TEX2D, g_tex_p);
    glTexParameteri_(TEX2D, MIN_F, LINEAR); glTexParameteri_(TEX2D, MAG_F, LINEAR);
    glTexParameteri_(TEX2D, WRAP_S, CLAMP_EDGE); glTexParameteri_(TEX2D, WRAP_T, CLAMP_EDGE);
    glTexImage2D_(TEX2D, 0, RGBA16F, 20, 15, 0, RGBA, FLOATT, 0);   // RGBA16F for smooth exponential moving average
    glBindFramebuffer_(FB, g_fb_p);
    glFramebufferTexture2D_(FB, COLOR0, TEX2D, g_tex_p, 0);
    if (glCheckFramebufferStatus_(FB) != FB_COMPLETE) { say("scene: probe framebuffer incomplete"); return 21; }
    return 0;
}

// Offscreen color copy matching the game texture's format and filter parameters.
int resize(GLuint col, int w, int h, GLint ifmt) {
    GLint mn = LINEAR, mg = LINEAR, ws = CLAMP_EDGE, wt = CLAMP_EDGE;
    glBindTexture_(TEX2D, col);
    glGetTexParameteriv_(TEX2D, MIN_F, &mn); glGetTexParameteriv_(TEX2D, MAG_F, &mg);
    glGetTexParameteriv_(TEX2D, WRAP_S, &ws); glGetTexParameteriv_(TEX2D, WRAP_T, &wt);
    if (mn != NEAREST && mn != LINEAR) mn = LINEAR;   // Copy has no mipmaps, use linear filter
    glBindTexture_(TEX2D, g_tex_o);
    glTexParameteri_(TEX2D, MIN_F, mn); glTexParameteri_(TEX2D, MAG_F, mg); glTexParameteri_(TEX2D, WRAP_S, ws); glTexParameteri_(TEX2D, WRAP_T, wt);
    glTexImage2D_(TEX2D, 0, ifmt, w, h, 0, RGBA, FLOATT, 0);
    glBindFramebuffer_(FB, g_fb_o);
    glFramebufferTexture2D_(FB, COLOR0, TEX2D, g_tex_o, 0);
    if (glCheckFramebufferStatus_(FB) != FB_COMPLETE) { say("scene: colour copy framebuffer incomplete"); return 15; }
    int cells = (w + 3) / 4;
    for (int i = 0; i < 2; i++) {
        glBindTexture_(TEX2D, g_tex_f[i]);
        glTexParameteri_(TEX2D, MIN_F, NEAREST); glTexParameteri_(TEX2D, MAG_F, NEAREST);
        glTexParameteri_(TEX2D, WRAP_S, CLAMP_EDGE); glTexParameteri_(TEX2D, WRAP_T, CLAMP_EDGE);
        glTexImage2D_(TEX2D, 0, R32F, cells, 1, 0, RED, FLOATT, 0);
        glBindFramebuffer_(FB, g_fb_f[i]);
        glFramebufferTexture2D_(FB, COLOR0, TEX2D, g_tex_f[i], 0);
        if (glCheckFramebufferStatus_(FB) != FB_COMPLETE) { say("scene: feet framebuffer incomplete"); return 16; }
    }
    // Quarter-res RGBA16F downsample target for Next-Gen pass (1440p: 480x360 = 1.4 MB).
    g_qw = (w + 3) / 4; g_qh = (h + 3) / 4;
    glBindTexture_(TEX2D, g_tex_q);
    glTexParameteri_(TEX2D, MIN_F, LINEAR); glTexParameteri_(TEX2D, MAG_F, LINEAR);
    glTexParameteri_(TEX2D, WRAP_S, CLAMP_EDGE); glTexParameteri_(TEX2D, WRAP_T, CLAMP_EDGE);
    glTexImage2D_(TEX2D, 0, RGBA16F, g_qw, g_qh, 0, RGBA, FLOATT, 0);
    glBindFramebuffer_(FB, g_fb_q);
    glFramebufferTexture2D_(FB, COLOR0, TEX2D, g_tex_q, 0);
    if (glCheckFramebufferStatus_(FB) != FB_COMPLETE) { say("scene: Next-Gen framebuffer incomplete"); return 25; }
    g_w = w; g_h = h; g_ifmt = ifmt; g_cells = cells;
    char line[200]; snprintf(line, sizeof(line), "scene: surfaces %dx%d format 0x%X (feet columns %d)", w, h, (unsigned)ifmt, cells); say(line);
    return 0;
}

struct Saved {
    GLint prog, vao, abuf, ubuf, active, tex[5], smp[5], fbd, fbr, vp[4], sb[4], dbuf, bf[4], be[2];
    GLboolean cmask[4], blend, depth, stencil, cull, scissor, srgb;
};
void save(Saved& s) {
    memset(&s, 0, sizeof(s));
    glGetIntegerv_(Q_PROGRAM, &s.prog); glGetIntegerv_(Q_VAO, &s.vao); glGetIntegerv_(Q_ARRAY_BUF, &s.abuf); glGetIntegerv_(Q_UNPACK_BUF, &s.ubuf);
    glGetIntegerv_(Q_ACTIVE_TEX, &s.active);
    for (int i = 0; i < 5; i++) { glActiveTexture_(TEXTURE0 + i); glGetIntegerv_(Q_TEX2D, &s.tex[i]); glGetIntegerv_(Q_SAMPLER, &s.smp[i]); }  // +unit 4 (Z background)
    glActiveTexture_((GLenum)s.active);
    glGetIntegerv_(Q_DRAW_FB, &s.fbd); glGetIntegerv_(Q_READ_FB, &s.fbr); glGetIntegerv_(Q_VIEWPORT, s.vp); glGetIntegerv_(Q_SCISSOR_BOX, s.sb);
    glGetIntegerv_(Q_DRAW_BUF, &s.dbuf);
    glGetIntegerv_(Q_BLEND_SRC_RGB, &s.bf[0]); glGetIntegerv_(Q_BLEND_DST_RGB, &s.bf[1]); glGetIntegerv_(Q_BLEND_SRC_A, &s.bf[2]); glGetIntegerv_(Q_BLEND_DST_A, &s.bf[3]);
    glGetIntegerv_(Q_BLEND_EQ_RGB, &s.be[0]); glGetIntegerv_(Q_BLEND_EQ_A, &s.be[1]);
    glGetBooleanv_(Q_COLOR_MASK, s.cmask);
    s.blend = glIsEnabled_(BLEND); s.depth = glIsEnabled_(DEPTH_TEST); s.stencil = glIsEnabled_(STENCIL_TEST);
    s.cull = glIsEnabled_(CULL); s.scissor = glIsEnabled_(SCISSOR); s.srgb = glIsEnabled_(SRGB);
}
void en(GLenum cap, GLboolean on) { if (on) glEnable_(cap); else glDisable_(cap); }
void restore(const Saved& s) {
    glUseProgram_((GLuint)s.prog);
    glBindVertexArray_((GLuint)s.vao);
    glBindBuffer_(ARRAY_BUF, (GLuint)s.abuf);
    glBindBuffer_(UNPACK_BUF, (GLuint)s.ubuf);
    for (int i = 0; i < 5; i++) { glActiveTexture_(TEXTURE0 + i); glBindTexture_(TEX2D, (GLuint)s.tex[i]); glBindSampler_(i, (GLuint)s.smp[i]); }
    glActiveTexture_((GLenum)s.active);
    glBindFramebuffer_(READ_FB, (GLuint)s.fbr);
    glBindFramebuffer_(DRAW_FB, (GLuint)s.fbd);
    if (s.fbd == 0 && s.dbuf) glDrawBuffer_((GLenum)s.dbuf);
    glViewport_(s.vp[0], s.vp[1], s.vp[2], s.vp[3]);
    glScissor_(s.sb[0], s.sb[1], s.sb[2], s.sb[3]);
    glColorMask_(s.cmask[0], s.cmask[1], s.cmask[2], s.cmask[3]);
    glBlendFuncSeparate_((GLenum)s.bf[0], (GLenum)s.bf[1], (GLenum)s.bf[2], (GLenum)s.bf[3]);
    glBlendEquationSeparate_((GLenum)s.be[0], (GLenum)s.be[1]);
    en(BLEND, s.blend); en(DEPTH_TEST, s.depth); en(STENCIL_TEST, s.stencil); en(CULL, s.cull); en(SCISSOR, s.scissor); en(SRGB, s.srgb);
    while (glGetError_() != 0) {}
}
void bind(int unit, GLuint t, GLuint smp) { glActiveTexture_(TEXTURE0 + unit); glBindTexture_(TEX2D, t); glBindSampler_(unit, smp); }
GLint U(GLuint p, const char* n) { return glGetUniformLocation_(p, n); }

void skip_log(const char* s) { if (g_skip_log++ < 40) say(s); }

// Queries format and dimensions of the texture currently bound on the active unit.
void tex_info(int* w, int* h, GLint* fmt) {
    *w = 0; *h = 0; *fmt = 0;
    glGetTexLevelParameteriv_(TEX2D, 0, TEX_W, w); glGetTexLevelParameteriv_(TEX2D, 0, TEX_H, h); glGetTexLevelParameteriv_(TEX2D, 0, TEX_IFMT, fmt);
}

void time_read(const char* room) {
    if (!g_q_ok) return;
    if (strncmp(room, g_us_room, sizeof(g_us_room)) != 0) { g_us_n = 0; strncpy(g_us_room, room, sizeof(g_us_room) - 1); }
    unsigned slot = g_qi % 8;
    if (g_q_used[slot]) {
        GLint av = 0; glGetQueryObjectiv_(g_q[slot][1], Q_AVAIL, &av);
        if (av) {
            GLuint64 a = 0, b = 0; glGetQueryObjectui64v_(g_q[slot][0], Q_RESULT, &a); glGetQueryObjectui64v_(g_q[slot][1], Q_RESULT, &b);
            if (b >= a && g_us_n < 600) g_us[g_us_n++] = (float)((b - a) / 1000.0);
            if (g_qp_used[slot]) {
                GLuint64 m = 0; glGetQueryObjectui64v_(g_qp[slot], Q_RESULT, &m);
                if (b >= m && m >= a && g_pus_n < 600) g_pus[g_pus_n++] = (float)((b - m) / 1000.0);
            }
        }
        g_q_used[slot] = false; g_qp_used[slot] = false;
    }
    if (g_us_n >= 600) {
        // median and p99 (insertion sort: 600 values every ~10 s)
        for (int i = 1; i < g_us_n; i++) { float v = g_us[i]; int j = i - 1; while (j >= 0 && g_us[j] > v) { g_us[j + 1] = g_us[j]; j--; } g_us[j + 1] = v; }
        char line[200];
        snprintf(line, sizeof(line), "scene: reflections GPU time median %.1f us p99 %.1f us max %.1f us over %d frames (room %s, scene %dx%d)",
                 g_us[g_us_n / 2], g_us[(g_us_n * 99) / 100], g_us[g_us_n - 1], g_us_n, g_us_room, g_w, g_h);
        say(line);
        g_us_n = 0;
    }
    if (g_pus_n >= 600) {
        for (int i = 1; i < g_pus_n; i++) { float v = g_pus[i]; int j = i - 1; while (j >= 0 && g_pus[j] > v) { g_pus[j + 1] = g_pus[j]; j--; } g_pus[j + 1] = v; }
        char line[220];
        snprintf(line, sizeof(line), "scene: particles GPU time median %.1f us p99 %.1f us max %.1f us over %d frames (room %s, %d quads, scene %dx%d; cap 150 us)",
                 g_pus[g_pus_n / 2], g_pus[(g_pus_n * 99) / 100], g_pus[g_pus_n - 1], g_pus_n, g_us_room, g_pq, g_w, g_h);
        say(line);
        g_pus_n = 0;
    }
}
}  // namespace

extern "C" int retrorbis_scene_pre(const RetrOrbisScene* p, const RetrOrbisSceneRow* row, const RetrOrbisSceneLights* L, const RetrOrbisSceneParts* P, const RetrOrbisSceneSrc* src, RetrOrbisSceneLogFn logfn, unsigned prog, float time, const RetrOrbisSceneNg* ng) {
    g_log = logfn;
    g_pending_unit = -1;
    if (!g_loaded) {
        char why[160] = {0};
        if (!load(why, sizeof(why))) { say(why); return 10; }
        g_loaded = true;
    }
    if (!p || !row || !L) return 1;
    // Run only when at least one surface, lamp, probe, particle, or Next-Gen effect is active.
    const bool refl = row->npoly >= 3 && row->npoly <= 8 && row->kind != 2;
    const int nl = L->nlamp < 0 ? 0 : (L->nlamp > 24 ? 24 : L->nlamp);
    const bool probe = L->probe_on != 0;
    // Particle quad count (capped at 2000) and emitter count.
    const int npq = (!P || P->ne <= 0 || P->total <= 0) ? 0 : (P->total > 2000 ? 2000 : P->total);
    const int npe = npq ? (P->ne > 8 ? 8 : P->ne) : 0;
    const bool ngon = ng && ng->active != 0;
    if (!refl && nl == 0 && !probe && npq == 0 && !ngon) return 1;
    // Present color texture unit from ps_Texture0 uniform (cached once per program).
    if (prog != g_col_prog) {
        g_col_prog = prog; g_col_unit = -1;
        GLint loc = glGetUniformLocation_(prog, "ps_Texture0");
        if (loc >= 0) { GLint u = -1; glGetUniformiv_(prog, loc, &u); if (u >= 0 && u < 16) g_col_unit = u; }
        char line[160]; snprintf(line, sizeof(line), "scene: present prog %u, scene colour on unit %d", prog, g_col_unit); say(line);
    }
    if (g_col_unit < 0) { skip_log("scene: present colour unit not found: no reflection"); return 1; }
    GLint act = 0; glGetIntegerv_(Q_ACTIVE_TEX, &act);
    GLint col = 0, cw = 0, ch = 0, cf = 0;
    glActiveTexture_(TEXTURE0 + g_col_unit); glGetIntegerv_(Q_TEX2D, &col);
    if (col) tex_info(&cw, &ch, &cf);
    // R32F mask of the same size on another unit (0..7); if there is none the last one seen is reused (if it still exists)
    GLuint mask = 0;
    for (int u = 0; u < 8 && col; u++) {
        if (u == g_col_unit) continue;
        GLint t = 0; glActiveTexture_(TEXTURE0 + u); glGetIntegerv_(Q_TEX2D, &t);
        if (!t || (GLuint)t == (GLuint)col) continue;
        int mw, mh; GLint mf; tex_info(&mw, &mh, &mf);
        if (mf == (GLint)R32F && mw == cw && mh == ch) { mask = (GLuint)t; break; }
    }
    if (!mask && g_mask && glIsTexture_(g_mask)) {
        glActiveTexture_(TEXTURE0 + g_col_unit);
        GLint keep = col; glBindTexture_(TEX2D, g_mask);
        int mw, mh; GLint mf; tex_info(&mw, &mh, &mf);
        glBindTexture_(TEX2D, (GLuint)keep);
        if (mf == (GLint)R32F && mw == cw && mh == ch) mask = g_mask;
    }
    // Background Z texture = matching-size R16F bound to present (game shader reads it on unit 4).
    // the one from a previous frame is not reused: without R16F in this frame the occlusion is off
    GLuint bgz = 0;
    for (int u = 0; u < 8 && col && p->occl; u++) {
        if (u == g_col_unit) continue;
        GLint t = 0; glActiveTexture_(TEXTURE0 + u); glGetIntegerv_(Q_TEX2D, &t);
        if (!t || (GLuint)t == (GLuint)col || (GLuint)t == mask) continue;
        int zw, zh; GLint zf; tex_info(&zw, &zh, &zf);
        if (zf == (GLint)R16F && zw == cw && zh == ch) { bgz = (GLuint)t; break; }
    }
    glActiveTexture_((GLenum)act);
    {
        int st = !p->occl ? 2 : (bgz ? 1 : 0);
        if (st != g_bgz_state || (bgz && bgz != g_bgz)) {
            char line[200];
            if (st == 1) snprintf(line, sizeof(line), "scene: occlusion ON: background Z R16F tex %u %dx%d (visible mask = character Z > background Z - %.4f)", bgz, cw, ch, p->occl_eps);
            else if (st == 0) snprintf(line, sizeof(line), "scene: occlusion: no background Z R16F %dx%d at present: full mask as before", cw, ch);
            else snprintf(line, sizeof(line), "scene: occlusion OFF (scene_occl): full mask as before");
            say(line);
            g_bgz_state = st; g_bgz = bgz;
        }
    }
    const float occ = bgz ? 1.0f : 0.0f;
    if (!col || cw < 16 || ch < 16) { skip_log("scene: present without a colour texture: no reflection"); return 1; }
    if (!mask) { skip_log("scene: no R32F scene mask at present: no reflection in this frame"); return 1; }
    if (mask != g_mask) {
        g_mask = mask;
        char line[200]; snprintf(line, sizeof(line), "scene: colour tex %d %dx%d format 0x%X, R32F mask tex %u", col, cw, ch, (unsigned)cf, mask); say(line);
    }

    Saved s; save(s);
    en(BLEND, 0); en(DEPTH_TEST, 0); en(STENCIL_TEST, 0); en(CULL, 0); en(SCISSOR, 0); en(SRGB, 0);
    glColorMask_(1, 1, 1, 1);
    glBindBuffer_(UNPACK_BUF, 0);
    if (!g_ready) {
        int r = build(src);
        if (r) { restore(s); return r; }
        g_ready = true;
        say("scene: our shaders compiled (feet, smoothed feet, reflection with probe, probe mip, glow, particles), pass ready");
    }
    if (cw != g_w || ch != g_h || cf != g_ifmt) {
        glActiveTexture_(TEXTURE0);
        int r = resize((GLuint)col, cw, ch, cf);
        if (r) { restore(s); return r; }
    }
    time_read(row->room);
    unsigned slot = g_qi % 8;
    if (g_q_ok) glQueryCounter_(g_q[slot][0], TIMESTAMP);

    // Geometry in OpenGL pixel coordinates (matches scene::geom).
    float W = (float)cw, H = (float)ch, sc = H / 1440.0f;
    float poly[16]; float bx0 = 1e9f, by0 = 1e9f, bx1 = -1e9f, by1 = -1e9f;
    for (int i = 0; refl && i < row->npoly; i++) {
        float x = row->poly[2 * i] * W, y = (1.0f - row->poly[2 * i + 1]) * H;
        poly[2 * i] = x; poly[2 * i + 1] = y;
        if (x < bx0) bx0 = x; if (x > bx1) bx1 = x; if (y < by0) by0 = y; if (y > by1) by1 = y;
    }
    // Foreground occluder polygon in OpenGL pixel coordinates (active when scene_occl is on).
    int nocc = p->occl ? L->nocc : 0; if (nocc < 3 || nocc > 8) nocc = 0;
    float occp[16];
    for (int i = 0; i < nocc; i++) { occp[2 * i] = L->occ[i][0] * W; occp[2 * i + 1] = (1.0f - L->occ[i][1]) * H; }
    auto setocc = [&](GLuint pr) { glUniform1i_(U(pr, "u_nocc"), nocc); if (nocc) glUniform2fv_(U(pr, "u_occp"), nocc, occp); };
    float fade = row->fade * H; if (fade < 1.0f) fade = 1.0f;
    float blur = row->blur * 12.0f * sc, rip = row->ripple * 4.0f * sc;
    int R = (int)(96.0f * sc / 4.0f); if ((float)R < 96.0f * sc / 4.0f) R++;
    glBindVertexArray_(g_vao);

    // 0) mip 20x15 of the probe from the game's colour, without the mask pixels
    if (probe) {
        glBindFramebuffer_(DRAW_FB, g_fb_p); glDrawBuffer_(COLOR0);
        glViewport_(0, 0, 20, 15);
        glUseProgram_(g_p_pmip);
        bind(0, (GLuint)col, g_s_near); bind(1, mask, g_s_near); bind(4, bgz ? bgz : mask, g_s_near);
        glUniform1i_(U(g_p_pmip, "u_col"), 0); glUniform1i_(U(g_p_pmip, "u_mask"), 1);
        glUniform1i_(U(g_p_pmip, "u_bgz"), 4); glUniform2f_(U(g_p_pmip, "u_occ"), occ, p->occl_eps); setocc(g_p_pmip);
        glUniform2f_(U(g_p_pmip, "u_size"), W, H);
        // Exponential temporal smoothing (tau = 0.25 s = lights::PROBE_TAU); hard reset on room change or dt > 0.5 s.
        float dt = time - g_probe_t, tk = 1.0f;
        if (g_probe_t >= 0.0f && dt >= 0.0f && dt <= 0.5f && strncmp(g_probe_room, row->room, 31) == 0) tk = 1.0f - expf(-dt / 0.25f);
        g_probe_t = time; strncpy(g_probe_room, row->room, 31); g_probe_room[31] = 0;
        glUniform1f_(U(g_p_pmip, "u_tk"), tk);
        en(BLEND, 1); glBlendEquationSeparate_(FUNC_ADD, FUNC_ADD); glBlendFuncSeparate_(SRC_ALPHA_, ONE_MINUS_SRC_ALPHA_, ZERO_, ONE_);
        glDrawArrays_(TRIANGLES, 0, 3);
        en(BLEND, 0);
    }
    if (refl) {
    // 1) Detect character feet per 4-pixel column.
    glBindFramebuffer_(DRAW_FB, g_fb_f[0]); glDrawBuffer_(COLOR0);
    glViewport_(0, 0, g_cells, 1);
    glUseProgram_(g_p_feet);
    bind(0, mask, g_s_near);
    glUniform1i_(U(g_p_feet, "u_mask"), 0);
    glUniform2f_(U(g_p_feet, "u_size"), W, H);
    glUniform4f_(U(g_p_feet, "u_band"), by0, (1.0f - row->contact) * H, row->zmin, row->zmax);
    glUniform1i_(U(g_p_feet, "u_npoly"), row->npoly);
    glUniform2fv_(U(g_p_feet, "u_poly"), row->npoly, poly);
    glDrawArrays_(TRIANGLES, 0, 3);
    // 2) smoothed feet
    glBindFramebuffer_(DRAW_FB, g_fb_f[1]); glDrawBuffer_(COLOR0);
    glUseProgram_(g_p_feet2);
    bind(0, g_tex_f[0], g_s_near);
    glUniform1i_(U(g_p_feet2, "u_feet"), 0);
    glUniform1i_(U(g_p_feet2, "u_cells"), g_cells);
    glUniform1i_(U(g_p_feet2, "u_r"), R);
    glDrawArrays_(TRIANGLES, 0, 3);
    }
    // 3) reflection in the copies our of the color (without reflection: box empty = copies exact of the color)
    glBindFramebuffer_(DRAW_FB, g_fb_o); glDrawBuffer_(COLOR0);
    glViewport_(0, 0, cw, ch);
    glUseProgram_(g_p_refl);
    bind(0, (GLuint)col, g_s_lin); bind(1, mask, g_s_near); bind(2, g_tex_f[1], g_s_near); bind(3, g_tex_p, g_s_lin); bind(4, bgz ? bgz : mask, g_s_near);
    GLuint c = g_p_refl;
    glUniform1i_(U(c, "u_col"), 0); glUniform1i_(U(c, "u_mask"), 1); glUniform1i_(U(c, "u_feet"), 2); glUniform1i_(U(c, "u_probe"), 3);
    glUniform1i_(U(c, "u_bgz"), 4); glUniform2f_(U(c, "u_occ"), occ, p->occl_eps); setocc(c);   // probe only on visible pixels
    // probe on the mask pixels inside the same pass (the reflection never goes on mask pixels)
    glUniform3f_(U(c, "u_pv"), probe ? 1.0f : 0.0f, 1.0f - L->probe_v, L->probe_strength);
    glUniform2f_(U(c, "u_size"), W, H);
    glUniform4f_(U(c, "u_z"), row->zmin, row->zmax, fade, blur);
    glUniform4f_(U(c, "u_k"), row->strength, rip, time, (float)g_cells);
    glUniform4f_(U(c, "u_bbox"), bx0, by0, bx1, by1);
    glUniform1i_(U(c, "u_npoly"), refl ? row->npoly : 0);
    if (refl) glUniform2fv_(U(c, "u_poly"), row->npoly, poly);
    glDrawArrays_(TRIANGLES, 0, 3);
    // 4) glow of the lamps (screen: GL_ONE, GL_ONE_MINUS_SRC_COLOR), one draw per lamp with the scissor on its square
    //    (Screen blending is associative, matching lights::glow_px up to 8-bit rounding.)
    if (nl > 0) {
        glUseProgram_(g_p_glow);
        bind(1, mask, g_s_near); bind(4, bgz ? bgz : mask, g_s_near);
        glUniform1i_(U(g_p_glow, "u_mask"), 1);
        glUniform1i_(U(g_p_glow, "u_bgz"), 4); glUniform2f_(U(g_p_glow, "u_occ"), occ, p->occl_eps); setocc(g_p_glow);   // glow covered only by visible pixels
        glUniform2f_(U(g_p_glow, "u_size"), W, H);
        glUniform1i_(U(g_p_glow, "u_n"), 1);
        bind(0, (GLuint)col, g_s_near); glUniform1i_(U(g_p_glow, "u_col"), 0);   // volumetric rays
        glUniform2f_(U(g_p_glow, "u_rays"), p->rays ? 1.0f : 0.0f, p->rays_strength < 0.0f ? 0.0f : (p->rays_strength > 2.0f ? 2.0f : p->rays_strength));
        GLint ul = U(g_p_glow, "u_lamp"), uc = U(g_p_glow, "u_lcol");
        glUniform1f_(U(g_p_glow, "u_time"), time);   // streaks and haze of the beams
        GLint ucone = U(g_p_glow, "u_cone");
        const bool cone_on = p->rays && p->rays_strength > 0.0f;
        en(SCISSOR, 1); en(BLEND, 1); glBlendEquationSeparate_(FUNC_ADD, FUNC_ADD); glBlendFuncSeparate_(ONE_, ONE_MINUS_SRC_COLOR, ZERO_, ONE_);
        for (int i = 0; i < nl; i++) {
            float lx = L->lamp[i][0] * W, ly = (1.0f - L->lamp[i][1]) * H, r = L->lamp[i][2] * H;
            if (r < 1.0f || L->lamp[i][3] <= 0.0f) continue;
            float rw = r * 2.6f; if (rw > 0.40f * H) rw = 0.40f * H; if (rw < r) rw = r;   // Wide outer halo (lights::wide_r)
            // square of the lamp +1 px, inside the scene (same formulas as lights::glow_boxes)
            float fx0 = lx - rw - 1.0f, fy0 = ly - rw - 1.0f, fx1 = lx + rw + 1.0f, fy1 = ly + rw + 1.0f;
            // fan beam towards the floor (GL: y down = towards 0): box from lights::cone_box
            const float cwt = L->lcol[i][3];
            if (cone_on && cwt > 0.0f) {
                float lc = 1.0f * H, hx = 0.58f * (lc + 0.6f * r) + 1.0f;
                if (lx - hx < fx0) fx0 = lx - hx;
                if (lx + hx > fx1) fx1 = lx + hx;
                if (ly - lc - 1.0f < fy0) fy0 = ly - lc - 1.0f;
            }
            int x0 = fx0 < 0.0f ? 0 : (int)fx0, y0 = fy0 < 0.0f ? 0 : (int)fy0;
            int x1 = fx1 > W ? cw : (int)fx1 + 1, y1 = fy1 > H ? ch : (int)fy1 + 1;
            if (x1 > cw) x1 = cw; if (y1 > ch) y1 = ch;
            if (x1 <= x0 || y1 <= y0) continue;
            float lamp[4] = {lx, ly, r, L->lamp[i][3]}, lcol[3] = {L->lcol[i][0], L->lcol[i][1], L->lcol[i][2]};
            glUniform4fv_(ul, 1, lamp); glUniform3fv_(uc, 1, lcol); glUniform1f_(ucone, cone_on ? cwt : 0.0f);
            glScissor_(x0, y0, x1 - x0, y1 - y0);
            glDrawArrays_(TRIANGLES, 0, 3);
        }
        en(SCISSOR, 0);
    }
    // 5) Stateless particles: single draw of 6*N vertices (empty VAO, gl_VertexID), screen-blended like lamp halos.
    if (npq > 0) {
        if (g_q_ok) { glQueryCounter_(g_qp[slot], TIMESTAMP); g_qp_used[slot] = true; g_pq = npq; }
        glUseProgram_(g_p_part);
        bind(0, (GLuint)col, g_s_lin); bind(1, mask, g_s_near); bind(4, bgz ? bgz : mask, g_s_near);
        GLuint q = g_p_part;
        glUniform1i_(U(q, "u_col"), 0); glUniform1i_(U(q, "u_mask"), 1); glUniform1i_(U(q, "u_bgz"), 4);
        glUniform2f_(U(q, "u_occ"), occ, p->occl_eps); setocc(q);   // Behind layer: occluded by visible character pixels
        glUniform2f_(U(q, "u_size"), W, H);
        glUniform1i_(U(q, "u_ne"), npe);
        glUniform1f_(U(q, "u_t"), P->time);
        glUniform4fv_(U(q, "u_ea"), 8, &P->ea[0][0]); glUniform4fv_(U(q, "u_eb"), 8, &P->eb[0][0]);
        glUniform4fv_(U(q, "u_ec"), 8, &P->ec[0][0]); glUniform4fv_(U(q, "u_ed"), 8, &P->ed[0][0]);
        glUniform4fv_(U(q, "u_cum"), 8, &P->cum[0][0]);
        glUniform2fv_(U(q, "u_poly"), 48, &P->poly[0][0]);
        en(SCISSOR, 0); en(BLEND, 1); glBlendEquationSeparate_(FUNC_ADD, FUNC_ADD); glBlendFuncSeparate_(ONE_, ONE_MINUS_SRC_COLOR, ZERO_, ONE_);
        glDrawArrays_(TRIANGLES, 0, 6 * npq);
    }
    // 6) Next-Gen pass: quarter-res downsample followed by fullscreen composite (GL_ONE, GL_SRC_ALPHA).
    if (ngon) {
        en(SCISSOR, 0); en(BLEND, 0);
        glBindFramebuffer_(DRAW_FB, g_fb_q); glDrawBuffer_(COLOR0);
        glViewport_(0, 0, g_qw, g_qh);
        glUseProgram_(g_p_ngd);
        bind(0, (GLuint)col, g_s_lin);
        glUniform1i_(U(g_p_ngd, "u_col"), 0); glUniform2f_(U(g_p_ngd, "u_texel"), 1.0f / W, 1.0f / H);
        glDrawArrays_(TRIANGLES, 0, 3);
        glBindFramebuffer_(DRAW_FB, g_fb_o); glDrawBuffer_(COLOR0);
        glViewport_(0, 0, cw, ch);
        GLuint n = g_p_ng;
        glUseProgram_(n);
        bind(0, (GLuint)col, g_s_near); bind(1, mask, g_s_near); bind(3, g_tex_q, g_s_lin); bind(4, bgz ? bgz : mask, g_s_near);
        glUniform1i_(U(n, "u_col"), 0); glUniform1i_(U(n, "u_mask"), 1); glUniform1i_(U(n, "u_q"), 3); glUniform1i_(U(n, "u_bgz"), 4);
        glUniform2f_(U(n, "u_occ"), occ, p->occl_eps); setocc(n);
        glUniform2f_(U(n, "u_size"), W, H);
        glUniform1f_(U(n, "u_time"), time);
        glUniform4fv_(U(n, "u_on"), 1, ng->on); glUniform4fv_(U(n, "u_on2"), 1, ng->on2); glUniform4fv_(U(n, "u_on3"), 1, ng->on3); glUniform4fv_(U(n, "u_on4"), 1, ng->on4);   /* */
        glUniform4f_(U(n, "u_key"), ng->key[0] * W, (1.0f - ng->key[1]) * H, ng->key[2], ng->key[3]);
        glUniform4f_(U(n, "u_keyc"), ng->keyc[0], ng->keyc[1], ng->keyc[2], ng->keyc[3]);   // w = real seafloor
        int nw = ng->nwin < 0 ? 0 : (ng->nwin > 4 ? 4 : ng->nwin);
        float win[16], wdir[16], wcol[16];
        for (int i = 0; i < nw; i++) {
            win[4 * i] = ng->win[i][0] * W; win[4 * i + 1] = (1.0f - ng->win[i][3]) * H; win[4 * i + 2] = ng->win[i][2] * W; win[4 * i + 3] = (1.0f - ng->win[i][1]) * H;
            float dx = ng->wdir[i][0] * W, dy = -ng->wdir[i][1] * H, dl = sqrtf(dx * dx + dy * dy); if (dl < 1e-4f) { dx = 0.0f; dy = -1.0f; dl = 1.0f; }
            wdir[4 * i] = dx / dl; wdir[4 * i + 1] = dy / dl; wdir[4 * i + 2] = ng->wdir[i][2] * H; wdir[4 * i + 3] = ng->wdir[i][3];
            for (int k = 0; k < 4; k++) wcol[4 * i + k] = ng->wcol[i][k];
        }
        glUniform1i_(U(n, "u_nwin"), nw);
        if (nw) { glUniform4fv_(U(n, "u_win"), nw, win); glUniform4fv_(U(n, "u_wdir"), nw, wdir); glUniform4fv_(U(n, "u_wcol"), nw, wcol); }
        int np2 = (ng->npoly >= 3 && ng->npoly <= 8) ? ng->npoly : 0;
        float gp[16];
        for (int i = 0; i < np2; i++) { gp[2 * i] = ng->poly[i][0] * W; gp[2 * i + 1] = (1.0f - ng->poly[i][1]) * H; }
        glUniform1i_(U(n, "u_npoly"), np2); if (np2) glUniform2fv_(U(n, "u_poly"), np2, gp);
        glUniform1f_(U(n, "u_wkind"), ng->kind == 1 ? 1.0f : 0.0f);
        en(BLEND, 1); glBlendEquationSeparate_(FUNC_ADD, FUNC_ADD); glBlendFuncSeparate_(ONE_, SRC_ALPHA_, ZERO_, ONE_);
        glDrawArrays_(TRIANGLES, 0, 3);
        if (g_ng_frames++ == 0) {
            char line[200]; snprintf(line, sizeof(line), "scene: first Next-Gen frame (reduction %dx%d RGBA16F, %d windows, backdrop %d)", g_qw, g_qh, nw, ng->on3[3] > 0.5f ? 1 : 0); say(line);
        }
    }
    en(BLEND, 0);
    if (g_q_ok) { glQueryCounter_(g_q[slot][1], TIMESTAMP); g_q_used[slot] = true; g_qi++; }

    GLenum err = glGetError_();
    restore(s);
    if (err != 0) {
        char line[96]; snprintf(line, sizeof(line), "scene: GL error 0x%04X in the pass", err); say(line);
        return 20;
    }
    // Present reads our color copy (keeping the game's sampler); retrorbis_scene_post restores the game texture.
    glActiveTexture_(TEXTURE0 + g_col_unit); glBindTexture_(TEX2D, g_tex_o); glActiveTexture_((GLenum)s.active);
    g_pending_unit = g_col_unit; g_pending_tex = (GLuint)col;
    if (g_frames++ == 0) say(refl ? "scene: first frame with the reflection" : "scene: first frame of the pass (no reflection: lights only)");
    if (npq > 0 && g_parts_frames++ == 0) {
        char line[200]; snprintf(line, sizeof(line), "scene: first frame with particles (%d emitters, %d quads, one draw of %d vertices); GPU time of the particles alone on a separate line", npe, npq, 6 * npq); say(line);
    }
    if ((nl > 0 || probe) && g_lights_frames++ == 0) {
        char line[160]; snprintf(line, sizeof(line), "scene: first frame with lights (%d lamps, probe %s); the pass GPU times include reflection, glow and probe", nl, probe ? "on" : "off"); say(line);
    }
    return 0;
}

extern "C" void retrorbis_scene_post(void) {
    if (g_pending_unit < 0) return;
    GLint act = 0; glGetIntegerv_(Q_ACTIVE_TEX, &act);
    glActiveTexture_(TEXTURE0 + g_pending_unit); glBindTexture_(TEX2D, g_pending_tex); glActiveTexture_((GLenum)act);
    g_pending_unit = -1;
}
