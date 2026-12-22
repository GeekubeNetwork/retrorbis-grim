// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
// Extended 16:9 presentation pass: CRT curvature (k), vignette, scanlines, shadow mask, antialiased border,
// and curved glass reflection/glare on the finished back buffer, after post-FX and before the overlay.
// GL functions resolved at runtime with the real opengl32/wglGetProcAddress (as retrorbis_fx.cpp); GL state saved and restored as it was.
#include <windows.h>
#include <string.h>
#include <stdio.h>
#include "retrorbis_grim_wide.h"

typedef unsigned GLenum; typedef unsigned GLuint; typedef int GLint; typedef int GLsizei; typedef float GLfloat; typedef unsigned char GLboolean; typedef char GLchar;
#define F(ret, name, args) typedef ret(WINAPI* PFN_##name) args; static PFN_##name name##_;
F(void, glGetIntegerv, (GLenum, GLint*))
F(void, glGetBooleanv, (GLenum, GLboolean*))
F(GLboolean, glIsEnabled, (GLenum))
F(void, glEnable, (GLenum))
F(void, glDisable, (GLenum))
F(void, glColorMask, (GLboolean, GLboolean, GLboolean, GLboolean))
F(void, glBlendFunc, (GLenum, GLenum))
F(void, glBlendFuncSeparate, (GLenum, GLenum, GLenum, GLenum))
F(void, glViewport, (GLint, GLint, GLsizei, GLsizei))
F(void, glScissor, (GLint, GLint, GLsizei, GLsizei))
F(void, glBindTexture, (GLenum, GLuint))
F(void, glGenTextures, (GLsizei, GLuint*))
F(void, glTexImage2D, (GLenum, GLint, GLint, GLsizei, GLsizei, GLint, GLenum, GLenum, const void*))
F(void, glTexParameteri, (GLenum, GLenum, GLint))
F(void, glCopyTexSubImage2D, (GLenum, GLint, GLint, GLint, GLint, GLint, GLsizei, GLsizei))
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
F(void, glUniform1i, (GLint, GLint))
F(void, glUniform1f, (GLint, GLfloat))
F(void, glUniform2f, (GLint, GLfloat, GLfloat))
F(void, glUniform3f, (GLint, GLfloat, GLfloat, GLfloat))
F(void, glUniform4f, (GLint, GLfloat, GLfloat, GLfloat, GLfloat))
F(void, glGenVertexArrays, (GLsizei, GLuint*))
F(void, glBindVertexArray, (GLuint))
F(void, glBindBuffer, (GLenum, GLuint))
F(void, glBindSampler, (GLuint, GLuint))
F(void, glReadPixels, (GLint, GLint, GLsizei, GLsizei, GLenum, GLenum, void*))
F(void, glPixelStorei, (GLenum, GLint))
#undef F
typedef void*(WINAPI* PFN_wglGetProcAddress)(const char*);
typedef HDC(WINAPI* PFN_wglGetCurrentDC)(void);
typedef HWND(WINAPI* PFN_WindowFromDC)(HDC);
typedef BOOL(WINAPI* PFN_GetClientRect)(HWND, RECT*);

// GL constants used (standard values)
enum : GLenum {
    TEX2D = 0x0DE1, TEXTURE0 = 0x84C0, RGBA = 0x1908, RGBA8 = 0x8058, UBYTE = 0x1401, LINEAR = 0x2601, CLAMP_EDGE = 0x812F,
    MIN_F = 0x2801, MAG_F = 0x2800, WRAP_S = 0x2802, WRAP_T = 0x2803, FB = 0x8D40, READ_FB = 0x8CA8, DRAW_FB = 0x8CA9,
    COLOR0 = 0x8CE0, FB_COMPLETE = 0x8CD5, VS_T = 0x8B31, FS_T = 0x8B30, COMPILE_ST = 0x8B81, LINK_ST = 0x8B82, TRIANGLES = 0x0004,
    BACK = 0x0405, BLEND = 0x0BE2, DEPTH_TEST = 0x0B71, STENCIL_TEST = 0x0B90, CULL = 0x0B44, SCISSOR = 0x0C11, SRGB = 0x8DB9,
    ARRAY_BUF = 0x8892, UNPACK_BUF = 0x88EC,
    Q_PROGRAM = 0x8B8D, Q_VAO = 0x85B5, Q_ARRAY_BUF = 0x8894, Q_ACTIVE_TEX = 0x84E0, Q_TEX2D = 0x8069, Q_SAMPLER = 0x8919,
    Q_DRAW_FB = 0x8CA6, Q_READ_FB = 0x8CAA, Q_VIEWPORT = 0x0BA2, Q_COLOR_MASK = 0x0C23, Q_READ_BUF = 0x0C02, Q_DRAW_BUF = 0x0C01,
    Q_UNPACK_BUF = 0x88EF, Q_SCISSOR_BOX = 0x0C10, PACK_BUF = 0x88EB, Q_PACK_BUF = 0x88ED, PACK_ALIGN = 0x0D05, Q_PACK_ALIGN = 0x0D05,
    PACK_ROW = 0x0D02, Q_PACK_ROW = 0x0D02
};


namespace {
RetrOrbisWideLogFn g_log = 0;
void say(const char* s) { if (g_log) g_log(s); }
bool g_ready = false;
HWND g_hwnd = 0;
PFN_GetClientRect f_gcr = 0;
GLuint g_vao = 0, g_prog = 0, g_tex = 0;
int g_w = 0, g_h = 0;
unsigned g_frames = 0;

template <class T> bool res(T& f, HMODULE m, PFN_wglGetProcAddress wgpa, const char* n) {
    f = (T)GetProcAddress(m, n);
    if (!f && wgpa) { void* p = wgpa(n); if (p && (size_t)p > 3 && p != (void*)-1) f = (T)p; }
    return f != 0;
}

bool load(char* why, int whyn) {
    HMODULE o = GetModuleHandleA("opengl32.dll");
    HMODULE u = LoadLibraryA("user32.dll");
    if (!o || !u) { snprintf(why, whyn, "opengl32/user32 not available"); return false; }
    PFN_wglGetProcAddress wgpa = (PFN_wglGetProcAddress)GetProcAddress(o, "wglGetProcAddress");
    PFN_wglGetCurrentDC wgcdc = (PFN_wglGetCurrentDC)GetProcAddress(o, "wglGetCurrentDC");
    PFN_WindowFromDC wfdc = (PFN_WindowFromDC)GetProcAddress(u, "WindowFromDC");
    f_gcr = (PFN_GetClientRect)GetProcAddress(u, "GetClientRect");
    if (!wgpa || !wgcdc || !wfdc || !f_gcr) { snprintf(why, whyn, "wgl/user32: basic functions missing"); return false; }
#define R(name) if (!res(name##_, o, wgpa, #name)) { snprintf(why, whyn, "missing GL function: %s", #name); return false; }
    R(glGetIntegerv) R(glGetBooleanv) R(glIsEnabled) R(glEnable) R(glDisable) R(glColorMask) R(glBlendFunc) R(glBlendFuncSeparate) R(glViewport) R(glScissor) R(glBindTexture)
    R(glGenTextures) R(glTexImage2D) R(glTexParameteri) R(glCopyTexSubImage2D) R(glDrawArrays) R(glGetError) R(glReadBuffer)
    R(glDrawBuffer) R(glActiveTexture) R(glBindFramebuffer) R(glGenFramebuffers) R(glFramebufferTexture2D) R(glCheckFramebufferStatus)
    R(glCreateShader) R(glShaderSource) R(glCompileShader) R(glGetShaderiv) R(glGetShaderInfoLog) R(glDeleteShader) R(glCreateProgram)
    R(glAttachShader) R(glLinkProgram) R(glGetProgramiv) R(glGetProgramInfoLog) R(glUseProgram) R(glGetUniformLocation) R(glUniform1i)
    R(glUniform1f) R(glUniform2f) R(glUniform3f) R(glUniform4f) R(glGenVertexArrays) R(glBindVertexArray) R(glBindBuffer) R(glBindSampler) R(glReadPixels) R(glPixelStorei)
#undef R
    HDC dc = wgcdc();
    g_hwnd = dc ? wfdc(dc) : 0;
    if (!g_hwnd) { snprintf(why, whyn, "GL context window not found"); return false; }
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
        snprintf(line, sizeof(line), "effects: shader %s does not compile: %s", name, info);
        say(line);
        glDeleteShader_(s);
        return 0;
    }
    return s;
}

GLuint program(const char* vs, const char* fs, const char* name) {
    GLuint v = compile(VS_T, vs, "vs"); if (!v) return 0;
    GLuint f = compile(FS_T, fs, name); if (!f) { glDeleteShader_(v); return 0; }
    GLuint p = glCreateProgram_();
    glAttachShader_(p, v); glAttachShader_(p, f);
    glLinkProgram_(p);
    glDeleteShader_(v); glDeleteShader_(f);
    GLint ok = 0; glGetProgramiv_(p, LINK_ST, &ok);
    if (!ok) {
        char info[512] = {0}, line[640];
        glGetProgramInfoLog_(p, sizeof(info) - 1, 0, info);
        snprintf(line, sizeof(line), "effects: program %s does not link: %s", name, info);
        say(line);
        return 0;
    }
    return p;
}

void tex_alloc(GLuint t, int w, int h) {
    glBindTexture_(TEX2D, t);
    glTexParameteri_(TEX2D, MIN_F, LINEAR); glTexParameteri_(TEX2D, MAG_F, LINEAR);
    glTexParameteri_(TEX2D, WRAP_S, CLAMP_EDGE); glTexParameteri_(TEX2D, WRAP_T, CLAMP_EDGE);
    glTexImage2D_(TEX2D, 0, RGBA8, w, h, 0, RGBA, UBYTE, 0);
}


bool g_loaded = false;
int resources() {
    if (g_loaded) return 0;
    char why[160] = {0};
    if (!load(why, sizeof(why))) { say(why); return 10; }
    g_loaded = true;
    return 0;
}

struct Saved {
    GLint prog, vao, abuf, ubuf, active, tex[2], smp[2], fbd, fbr, vp[4], sb[4], rbuf, dbuf;
    GLint b_srgb, b_drgb, b_sa, b_da;
    GLboolean cmask[4], blend, depth, stencil, cull, scissor, srgb;
};
void save(Saved& s) {
    memset(&s, 0, sizeof(s));
    glGetIntegerv_(Q_PROGRAM, &s.prog); glGetIntegerv_(Q_VAO, &s.vao); glGetIntegerv_(Q_ARRAY_BUF, &s.abuf); glGetIntegerv_(Q_UNPACK_BUF, &s.ubuf);
    glGetIntegerv_(Q_ACTIVE_TEX, &s.active);
    for (int i = 0; i < 2; i++) { glActiveTexture_(TEXTURE0 + i); glGetIntegerv_(Q_TEX2D, &s.tex[i]); glGetIntegerv_(Q_SAMPLER, &s.smp[i]); }
    glActiveTexture_((GLenum)s.active);
    glGetIntegerv_(Q_DRAW_FB, &s.fbd); glGetIntegerv_(Q_READ_FB, &s.fbr); glGetIntegerv_(Q_VIEWPORT, s.vp); glGetIntegerv_(Q_SCISSOR_BOX, s.sb);
    glGetIntegerv_(Q_READ_BUF, &s.rbuf); glGetIntegerv_(Q_DRAW_BUF, &s.dbuf);
    glGetIntegerv_(0x80C9, &s.b_srgb); glGetIntegerv_(0x80C8, &s.b_drgb);
    glGetIntegerv_(0x80CB, &s.b_sa); glGetIntegerv_(0x80CA, &s.b_da);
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
    for (int i = 0; i < 2; i++) { glActiveTexture_(TEXTURE0 + i); glBindTexture_(TEX2D, (GLuint)s.tex[i]); glBindSampler_(i, (GLuint)s.smp[i]); }
    glActiveTexture_((GLenum)s.active);
    glBindFramebuffer_(READ_FB, (GLuint)s.fbr);
    glBindFramebuffer_(DRAW_FB, (GLuint)s.fbd);
    if (s.fbr == 0 && s.rbuf) glReadBuffer_((GLenum)s.rbuf);
    if (s.fbd == 0 && s.dbuf) glDrawBuffer_((GLenum)s.dbuf);
    glViewport_(s.vp[0], s.vp[1], s.vp[2], s.vp[3]);
    glScissor_(s.sb[0], s.sb[1], s.sb[2], s.sb[3]);
    glColorMask_(s.cmask[0], s.cmask[1], s.cmask[2], s.cmask[3]);
    if (s.b_srgb || s.b_drgb || s.b_sa || s.b_da) glBlendFuncSeparate_((GLenum)s.b_srgb, (GLenum)s.b_drgb, (GLenum)s.b_sa, (GLenum)s.b_da);
    en(BLEND, s.blend); en(DEPTH_TEST, s.depth); en(STENCIL_TEST, s.stencil); en(CULL, s.cull); en(SCISSOR, s.scissor); en(SRGB, s.srgb);
    while (glGetError_() != 0) {}
}

void bind_tex(int unit, GLuint t) { glActiveTexture_(TEXTURE0 + unit); glBindTexture_(TEX2D, t); glBindSampler_(unit, 0); }
GLint U(GLuint p, const char* n) { return glGetUniformLocation_(p, n); }
}  // namespace

extern "C" int retrorbis_wide_frame(const RetrOrbisWide* p, const float* r3, const RetrOrbisWideSrc* src, RetrOrbisWideLogFn logfn, int w, int h) {
    g_log = logfn;
    int r0 = resources();
    if (r0) return r0;
    if (w < 16 || h < 16) return 0;
    if (!p->crt && !p->glass) return 0;

    Saved s; save(s);
    en(BLEND, 0); en(DEPTH_TEST, 0); en(STENCIL_TEST, 0); en(CULL, 0); en(SCISSOR, 0); en(SRGB, 0);
    glColorMask_(1, 1, 1, 1);
    glBindBuffer_(UNPACK_BUF, 0);
    if (!g_ready) {
        g_prog = program(src->vs, src->fs, "wide");
        if (!g_prog) { restore(s); return 11; }
        glGenVertexArrays_(1, &g_vao);
        glGenTextures_(1, &g_tex);
        if (!g_vao || !g_tex) { say("16:9: GL resources not created"); restore(s); return 14; }
        g_ready = true;
        say("16:9: CRT/glass shader compiled, pass ready");
    }
    if (w != g_w || h != g_h) {
        g_w = w; g_h = h;
        tex_alloc(g_tex, w, h);
        char line[96]; snprintf(line, sizeof(line), "16:9: surface %dx%d", w, h); say(line);
    }
    glBindVertexArray_(g_vao);
    glBindFramebuffer_(READ_FB, 0);
    glReadBuffer_(BACK);
    bind_tex(0, g_tex);
    glCopyTexSubImage2D_(TEX2D, 0, 0, 0, 0, 0, w, h);
    glBindFramebuffer_(DRAW_FB, 0);
    glDrawBuffer_(BACK);
    glViewport_(0, 0, w, h);
    GLuint c = g_prog;
    glUseProgram_(c);
    glUniform1i_(U(c, "u_src"), 0);
    glUniform2f_(U(c, "u_size"), (float)w, (float)h);
    // scanline rows: integer period (2 at 1080p, 3 at 1440p, 4 at 2160p), mask: 3 px
    int per = (h + 270) / 540; if (per < 2) per = 2;
    glUniform4f_(U(c, "u_crt"), p->crt_k, p->crt_vignette, p->crt_scan, p->crt_mask);
    glUniform4f_(U(c, "u_crt2"), p->crt_round, (float)per, 3.0f, p->crt ? 1.0f : 0.0f);
    glUniform4f_(U(c, "u_glass"), p->glass_reflect, p->glass_shadow, p->glass_glare, p->glass_ca);
    glUniform4f_(U(c, "u_glass2"), p->glass ? 1.0f : 0.0f, p->dither ? 1.0f : 0.0f, 0.0f, 0.0f);
    // Reserved uniform u_r3 (-1 = inactive).
    if (r3) glUniform4f_(U(c, "u_r3"), r3[0], r3[1], r3[2], r3[3]);
    else glUniform4f_(U(c, "u_r3"), 0.0f, 0.0f, 0.0f, 0.0f);
    glDrawArrays_(TRIANGLES, 0, 3);
    GLenum err = glGetError_();
    restore(s);
    if (err != 0) {
        char line[96]; snprintf(line, sizeof(line), "16:9: GL error 0x%04X in the pass", err); say(line);
        return 20;
    }
    if (g_frames++ == 0) say("16:9: first frame with the CRT/glass pass");
    return 0;
}

// Smooth dissolve transition (e.g. Original <-> Remaster HD). Uses isolated GL objects and restores full GL state.
namespace { GLuint t_prog = 0, t_vao = 0, t_old = 0, t_cur = 0; int t_w = 0, t_h = 0, t_cw = 0, t_ch = 0; bool t_ready = false; }
extern "C" int retrorbis_trans_frame(int mode, float a, float dg, const RetrOrbisWideSrc* src, RetrOrbisWideLogFn logfn, int w, int h) {
    g_log = logfn;
    int r0 = resources();
    if (r0) return r0;
    if (w < 16 || h < 16) return 1;
    Saved s; save(s);
    while (glGetError_() != 0) {}
    en(BLEND, 0); en(DEPTH_TEST, 0); en(STENCIL_TEST, 0); en(CULL, 0); en(SCISSOR, 0); en(SRGB, 0);
    glColorMask_(1, 1, 1, 1);
    glBindBuffer_(UNPACK_BUF, 0);
    if (!t_ready) {
        t_prog = program(src->vs, src->fs, "trans");
        if (!t_prog) { restore(s); return 11; }
        glGenVertexArrays_(1, &t_vao);
        glGenTextures_(1, &t_old);
        glGenTextures_(1, &t_cur);
        if (!t_vao || !t_old || !t_cur) { say("F12 transition: GL resources not created"); restore(s); return 14; }
        t_ready = true;
        say("F12 transition: shader compiled");
    }
    glBindFramebuffer_(READ_FB, 0);
    glReadBuffer_(BACK);
    if (mode == 0) {
        if (w != t_w || h != t_h) { tex_alloc(t_old, w, h); t_w = w; t_h = h; }
        bind_tex(0, t_old);
        glCopyTexSubImage2D_(TEX2D, 0, 0, 0, 0, 0, w, h);
        GLenum e = glGetError_();
        restore(s);
        return e ? 20 : 0;
    }
    if (w != t_w || h != t_h) { restore(s); return 2; }
    if (w != t_cw || h != t_ch) { tex_alloc(t_cur, w, h); t_cw = w; t_ch = h; }
    bind_tex(0, t_cur);
    glCopyTexSubImage2D_(TEX2D, 0, 0, 0, 0, 0, w, h);
    bind_tex(1, t_old);
    glBindVertexArray_(t_vao);
    glBindFramebuffer_(DRAW_FB, 0);
    glDrawBuffer_(BACK);
    glViewport_(0, 0, w, h);
    glUseProgram_(t_prog);
    glUniform1i_(U(t_prog, "u_cur"), 0);
    glUniform1i_(U(t_prog, "u_old"), 1);
    glUniform2f_(U(t_prog, "u_size"), (float)w, (float)h);
    glUniform2f_(U(t_prog, "u_t"), a, dg);
    glDrawArrays_(TRIANGLES, 0, 3);
    GLenum e = glGetError_();
    restore(s);
    return e ? 20 : 0;
}

// Screenshot capture called from swap_hook after post-FX and CRT/glass, before the F10 overlay.
extern "C" int retrorbis_wide_readback(RetrOrbisWideLogFn logfn, int w, int h, unsigned char* out) {
    g_log = logfn;
    int r0 = resources();
    if (r0) return r0;
    if (w < 16 || h < 16 || !out) return 1;
    Saved s; save(s);
    GLint pbuf = 0, palign = 4, prow = 0;
    glGetIntegerv_(Q_PACK_BUF, &pbuf); glGetIntegerv_(Q_PACK_ALIGN, &palign); glGetIntegerv_(Q_PACK_ROW, &prow);
    glBindBuffer_(PACK_BUF, 0);
    glPixelStorei_(PACK_ALIGN, 1); glPixelStorei_(PACK_ROW, 0);
    glBindFramebuffer_(READ_FB, 0);
    glReadBuffer_(BACK);
    glReadPixels_(0, 0, w, h, RGBA, UBYTE, out);
    GLenum err = glGetError_();
    glPixelStorei_(PACK_ALIGN, palign); glPixelStorei_(PACK_ROW, prow);
    glBindBuffer_(PACK_BUF, (GLuint)pbuf);
    restore(s);
    if (err != 0) {
        char line[96]; snprintf(line, sizeof(line), "screenshot: GL error 0x%04X in glReadPixels", err); say(line);
        return 2;
    }
    return 0;
}

// pre-CRT pure-transparent RetrOrbis HUD emblem quad (drawn right before retrorbis_wide_frame so it receives CRT curvature, scanlines & glass)
namespace {
GLuint h_prog = 0, h_vao = 0;
bool h_ready = false;
const char* kHudVs =
    "#version 330 core\n"
    "uniform vec4 u_rect;\n"
    "uniform vec4 u_uv;\n"
    "out vec2 v_uv;\n"
    "void main() {\n"
    "    vec2 p[6] = vec2[6](vec2(0,0), vec2(1,0), vec2(1,1), vec2(0,0), vec2(1,1), vec2(0,1));\n"
    "    vec2 q = p[gl_VertexID];\n"
    "    vec2 ndc = mix(u_rect.xy, u_rect.zw, q);\n"
    "    v_uv = mix(u_uv.xy, u_uv.zw, q);\n"
    "    gl_Position = vec4(ndc, 0.0, 1.0);\n"
    "}\n";
const char* kHudFs =
    "#version 330 core\n"
    "uniform sampler2D u_tex;\n"
    "uniform float u_alpha;\n"
    "uniform float u_glow;\n"
    "in vec2 v_uv;\n"
    "out vec4 o_col;\n"
    "void main() {\n"
    "    vec4 c = texture(u_tex, v_uv);\n"
    "    vec3 hi = c.rgb * vec3(1.18, 1.10, 0.94) + vec3(0.10, 0.07, 0.01) * c.a;\n"
    "    vec3 rgb = mix(c.rgb, hi, u_glow);\n"
    "    o_col = vec4(rgb, c.a * u_alpha);\n"
    "}\n";
}
extern "C" int retrorbis_wide_hud_icon(unsigned tex, int w, int h, float x0, float y0, float x1, float y1, float u0, float v0, float u1, float v1, float alpha, float glow, RetrOrbisWideLogFn logfn) {
    if (!tex || w < 16 || h < 16) return 0;
    g_log = logfn;
    if (resources()) return 1;
    Saved s; save(s);
    if (!h_ready) {
        h_prog = program(kHudVs, kHudFs, "hud_icon");
        if (!h_prog) { restore(s); return 2; }
        glGenVertexArrays_(1, &h_vao);
        if (!h_vao) { restore(s); return 3; }
        h_ready = true;
    }
    en(DEPTH_TEST, 0); en(STENCIL_TEST, 0); en(CULL, 0); en(SCISSOR, 0); en(SRGB, 0);
    en(BLEND, 1);
    glBlendFunc_(0x0302, 0x0303); // GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA
    glColorMask_(1, 1, 1, 1);
    glBindFramebuffer_(DRAW_FB, 0);
    glDrawBuffer_(BACK);
    glViewport_(0, 0, w, h);
    glBindVertexArray_(h_vao);
    bind_tex(0, (GLuint)tex);
    glUseProgram_(h_prog);
    float nx0 = (x0 / (float)w) * 2.0f - 1.0f;
    float nx1 = (x1 / (float)w) * 2.0f - 1.0f;
    float ny0 = 1.0f - (y0 / (float)h) * 2.0f;
    float ny1 = 1.0f - (y1 / (float)h) * 2.0f;
    glUniform1i_(U(h_prog, "u_tex"), 0);
    glUniform4f_(U(h_prog, "u_rect"), nx0, ny0, nx1, ny1);
    glUniform4f_(U(h_prog, "u_uv"), u0, v0, u1, v1);
    glUniform1f_(U(h_prog, "u_alpha"), alpha);
    glUniform1f_(U(h_prog, "u_glow"), glow);
    glDrawArrays_(TRIANGLES, 0, 6);
    GLenum err = glGetError_();
    restore(s);
    return err ? 4 : 0;
}
