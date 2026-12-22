// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
// custom post-process pass for retrorbis-grim-loader (4:3 box only, bands untouched: colour group). Our own code and shaders, no third-party libraries.
// Runs inside SDL_GL_SwapWindow hook, BEFORE the ImGui overlay and AFTER engine lighting + FXAA.
// When p->master == 0 the Rust caller skips this pass completely (zero GL calls).
// GL functions resolved at runtime with the real opengl32/wglGetProcAddress (not the loader wrappers): the state that the
// loader tracks (texture/sampler per unit, program) is saved and restored exactly as it was.
#include <windows.h>
#include <string.h>
#include <stdio.h>
#include "retrorbis_grim_fx.h"

typedef unsigned GLenum; typedef unsigned GLuint; typedef int GLint; typedef int GLsizei; typedef float GLfloat; typedef unsigned char GLboolean; typedef char GLchar;
#define F(ret, name, args) typedef ret(WINAPI* PFN_##name) args; static PFN_##name name##_;
F(void, glGetIntegerv, (GLenum, GLint*))
F(void, glGetBooleanv, (GLenum, GLboolean*))
F(GLboolean, glIsEnabled, (GLenum))
F(void, glEnable, (GLenum))
F(void, glDisable, (GLenum))
F(void, glColorMask, (GLboolean, GLboolean, GLboolean, GLboolean))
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
    Q_UNPACK_BUF = 0x88EF, Q_SCISSOR_BOX = 0x0C10
};

namespace {
RetrOrbisFxLogFn g_log = 0;
void say(const char* s) { if (g_log) g_log(s); }
bool g_ready = false;
HWND g_hwnd = 0;
PFN_GetClientRect f_gcr = 0;
GLuint g_vao = 0, g_prog_bright = 0, g_prog_blur = 0, g_prog_comp = 0;
GLuint g_tex_scene = 0, g_tex_b[2] = {0, 0}, g_fb_b[2] = {0, 0};
int g_w = 0, g_h = 0, g_bw = 0, g_bh = 0;
unsigned g_frames = 0;
int g_rect_log[4] = {-1, -1, -1, -1};

// Centered 4:3 viewport rectangle (x, y, w, h; bottom-left origin). Matches fx::area_43 in src/fx.rs.
void area43(int w, int h, int* x, int* y, int* gw, int* gh) {
    if (w <= 0 || h <= 0) { *x = 0; *y = 0; *gw = w > 0 ? w : 0; *gh = h > 0 ? h : 0; return; }
    long long W = w, H = h;
    if (W * 3 > H * 4) { long long g = (H * 4 + 1) / 3; if (g > W) g = W; *gw = (int)g; *gh = h; *x = (w - *gw) / 2; *y = 0; }
    else if (W * 3 < H * 4) { long long g = (W * 3 + 2) / 4; if (g > H) g = H; *gw = w; *gh = (int)g; *x = 0; *y = (h - *gh) / 2; }
    else { *x = 0; *y = 0; *gw = w; *gh = h; }
}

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
    R(glGetIntegerv) R(glGetBooleanv) R(glIsEnabled) R(glEnable) R(glDisable) R(glColorMask) R(glViewport) R(glScissor) R(glBindTexture)
    R(glGenTextures) R(glTexImage2D) R(glTexParameteri) R(glCopyTexSubImage2D) R(glDrawArrays) R(glGetError) R(glReadBuffer)
    R(glDrawBuffer) R(glActiveTexture) R(glBindFramebuffer) R(glGenFramebuffers) R(glFramebufferTexture2D) R(glCheckFramebufferStatus)
    R(glCreateShader) R(glShaderSource) R(glCompileShader) R(glGetShaderiv) R(glGetShaderInfoLog) R(glDeleteShader) R(glCreateProgram)
    R(glAttachShader) R(glLinkProgram) R(glGetProgramiv) R(glGetProgramInfoLog) R(glUseProgram) R(glGetUniformLocation) R(glUniform1i)
    R(glUniform1f) R(glUniform2f) R(glUniform3f) R(glUniform4f) R(glGenVertexArrays) R(glBindVertexArray) R(glBindBuffer) R(glBindSampler)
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
// 0 ok; 10 = functions o window missing
int resources() {
    if (g_loaded) return 0;
    char why[160] = {0};
    if (!load(why, sizeof(why))) { say(why); return 10; }
    g_loaded = true;
    return 0;
}

int build(const RetrOrbisFxSrc* src) {
    g_prog_bright = program(src->vs, src->bright, "bright"); if (!g_prog_bright) return 11;
    g_prog_blur = program(src->vs, src->blur, "blur"); if (!g_prog_blur) return 12;
    g_prog_comp = program(src->vs, src->composite, "composite"); if (!g_prog_comp) return 13;
    glGenVertexArrays_(1, &g_vao);
    glGenTextures_(1, &g_tex_scene);
    glGenTextures_(2, g_tex_b);
    glGenFramebuffers_(2, g_fb_b);
    if (!g_vao || !g_tex_scene || !g_tex_b[0] || !g_tex_b[1] || !g_fb_b[0] || !g_fb_b[1]) { say("effects: GL resources not created"); return 14; }
    return 0;
}

int resize(int w, int h) {
    g_w = w; g_h = h;
    g_bw = w / 4 > 0 ? w / 4 : 1; g_bh = h / 4 > 0 ? h / 4 : 1;
    tex_alloc(g_tex_scene, w, h);
    for (int i = 0; i < 2; i++) {
        tex_alloc(g_tex_b[i], g_bw, g_bh);
        glBindFramebuffer_(FB, g_fb_b[i]);
        glFramebufferTexture2D_(FB, COLOR0, TEX2D, g_tex_b[i], 0);
        if (glCheckFramebufferStatus_(FB) != FB_COMPLETE) { say("effects: bloom framebuffer incomplete"); return 15; }
    }
    char line[160]; snprintf(line, sizeof(line), "effects: surfaces %dx%d (bloom %dx%d)", w, h, g_bw, g_bh); say(line);
    return 0;
}

struct Saved {
    GLint prog, vao, abuf, ubuf, active, tex[2], smp[2], fbd, fbr, vp[4], sb[4], rbuf, dbuf;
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
    en(BLEND, s.blend); en(DEPTH_TEST, s.depth); en(STENCIL_TEST, s.stencil); en(CULL, s.cull); en(SCISSOR, s.scissor); en(SRGB, s.srgb);
    while (glGetError_() != 0) {}
}

void bind_tex(int unit, GLuint t) { glActiveTexture_(TEXTURE0 + unit); glBindTexture_(TEX2D, t); glBindSampler_(unit, 0); }
GLint U(GLuint p, const char* n) { return glGetUniformLocation_(p, n); }
}  // namespace

extern "C" int retrorbis_fx_frame(const RetrOrbisFx* p, const RetrOrbisFxSrc* src, RetrOrbisFxLogFn logfn) {
    g_log = logfn;
    int r0 = resources();
    if (r0) return r0;
    RECT rc;
    if (!f_gcr(g_hwnd, &rc)) return 0;
    int w = rc.right - rc.left, h = rc.bottom - rc.top;
    if (w < 16 || h < 16) return 0; // window reduced to an icon: no pass, no error

    Saved s; save(s);
    // neutral state for our pass
    en(BLEND, 0); en(DEPTH_TEST, 0); en(STENCIL_TEST, 0); en(CULL, 0); en(SCISSOR, 0); en(SRGB, 0);
    glColorMask_(1, 1, 1, 1);
    glBindBuffer_(UNPACK_BUF, 0);
    if (!g_ready) {
        int r = build(src);
        if (r) { restore(s); return r; }
        g_ready = true;
        say("effects: our shaders compiled, pass ready");
    }
    if (w != g_w || h != g_h) {
        int r = resize(w, h);
        if (r) { restore(s); return r; }
    }
    glBindVertexArray_(g_vao);

    // box of the game (4:3 to the center) if area43, otherwise all the screen as before
    int rx = 0, ry = 0, rw = w, rh = h;
    if (p->area43) area43(w, h, &rx, &ry, &rw, &rh);
    if (rx != g_rect_log[0] || ry != g_rect_log[1] || rw != g_rect_log[2] || rh != g_rect_log[3]) {
        g_rect_log[0] = rx; g_rect_log[1] = ry; g_rect_log[2] = rw; g_rect_log[3] = rh;
        char line[200];
        snprintf(line, sizeof(line), "effects: area %dx%d+%d+%d on window %dx%d (%s)", rw, rh, rx, ry, w, h,
                 p->area43 ? "4:3 only, Remastered bars untouched" : "full screen as in 0.12.0");
        say(line);
    }
    float u0 = (float)rx / w, v0 = (float)ry / h, u1 = (float)(rx + rw) / w, v1 = (float)(ry + rh) / h;

    // 1) Copy finished back buffer (after engine lighting + FXAA) into our source texture.
    glBindFramebuffer_(READ_FB, 0);
    glReadBuffer_(BACK);
    bind_tex(0, g_tex_scene);
    glCopyTexSubImage2D_(TEX2D, 0, 0, 0, 0, 0, w, h);

    // 2) Quarter-res bloom: bright-pass threshold followed by two separable blur passes.
    bool m = p->master != 0;
    bool bloom = m && p->bloom && p->bloom_strength > 0.0f;
    // the lens flare reads the texture of the glow also with the glow off
    bool flare = m && p->flare && p->flare_amount > 0.0f;
    if (bloom || flare) {
        glViewport_(0, 0, g_bw, g_bh);
        glUseProgram_(g_prog_bright);
        glUniform1i_(U(g_prog_bright, "u_src"), 0);
        glUniform2f_(U(g_prog_bright, "u_texel"), 1.0f / w, 1.0f / h);
        glUniform1f_(U(g_prog_bright, "u_threshold"), p->bloom_threshold);
        glUniform4f_(U(g_prog_bright, "u_rect"), u0, v0, u1, v1);
        glBindFramebuffer_(DRAW_FB, g_fb_b[0]);
        glDrawArrays_(TRIANGLES, 0, 3);
        glUseProgram_(g_prog_blur);
        glUniform1i_(U(g_prog_blur, "u_src"), 0);
        GLint dir = U(g_prog_blur, "u_dir");
        for (int it = 0; it < 2; it++) {
            bind_tex(0, g_tex_b[0]); glBindFramebuffer_(DRAW_FB, g_fb_b[1]);
            glUniform2f_(dir, 1.0f / g_bw, 0.0f); glDrawArrays_(TRIANGLES, 0, 3);
            bind_tex(0, g_tex_b[1]); glBindFramebuffer_(DRAW_FB, g_fb_b[0]);
            glUniform2f_(dir, 0.0f, 1.0f / g_bh); glDrawArrays_(TRIANGLES, 0, 3);
        }
    }

    // 3) composition onto the back buffer
    glBindFramebuffer_(DRAW_FB, 0);
    glDrawBuffer_(BACK);
    glViewport_(0, 0, w, h);
    bind_tex(0, g_tex_scene);
    bind_tex(1, g_tex_b[0]);
    GLuint c = g_prog_comp;
    glUseProgram_(c);
    glUniform1i_(U(c, "u_scene"), 0);
    glUniform1i_(U(c, "u_bloom"), 1);
    glUniform2f_(U(c, "u_texel"), 1.0f / w, 1.0f / h);
    glUniform2f_(U(c, "u_size"), (float)w, (float)h);
    glUniform4f_(U(c, "u_on"), bloom ? 1.0f : 0.0f, (m && p->grade) ? 1.0f : 0.0f, (m && p->sharpen) ? 1.0f : 0.0f, (m && p->vignette) ? 1.0f : 0.0f);
    glUniform1f_(U(c, "u_grain_on"), (m && p->grain) ? 1.0f : 0.0f);
    glUniform1f_(U(c, "u_bloom_strength"), p->bloom_strength);
    glUniform1f_(U(c, "u_exposure"), p->exposure);
    glUniform1f_(U(c, "u_contrast"), p->contrast);
    glUniform1f_(U(c, "u_saturation"), p->saturation);
    glUniform1f_(U(c, "u_warmth"), p->warmth);
    glUniform1f_(U(c, "u_sharpen"), p->sharpen_amount);
    glUniform1f_(U(c, "u_grain"), p->grain_amount);
    glUniform1f_(U(c, "u_vignette"), p->vignette_amount);
    glUniform1f_(U(c, "u_frame"), (float)(p->frame % 4096u));
    glUniform4f_(U(c, "u_rect"), u0, v0, u1, v1);
    // CRT scanlines: integer pixel period derived from viewport height (480 original lines), minimum 2.
    int per = (rh + 240) / 480; if (per < 2) per = 2;
    glUniform4f_(U(c, "u_on2"), (m && p->crt) ? 1.0f : 0.0f, (m && p->ca) ? 1.0f : 0.0f, (m && p->lut) ? 1.0f : 0.0f, flare ? 1.0f : 0.0f);
    glUniform4f_(U(c, "u_crt"), p->crt_amount, p->crt_mask, p->crt_curve, (float)per);
    glUniform1f_(U(c, "u_degauss"), (m && p->crt) ? p->degauss : 0.0f);
    glUniform1f_(U(c, "u_demake"), p->demake);   // PS1 1998 Demake Mode 0..1
    glUniform1f_(U(c, "u_noir"), p->noir);       // Calavera Silver Screen Noir Mode 0..1
    glUniform2f_(U(c, "u_rpx"), (float)rx, (float)ry);
    glUniform1f_(U(c, "u_ca"), p->ca_amount);
    glUniform2f_(U(c, "u_grain2"), p->grain_size, p->grain_mid);
    glUniform3f_(U(c, "u_lut_lift"), p->lut_lift[0], p->lut_lift[1], p->lut_lift[2]);
    glUniform3f_(U(c, "u_lut_gamma"), p->lut_gamma[0], p->lut_gamma[1], p->lut_gamma[2]);
    glUniform3f_(U(c, "u_lut_gain"), p->lut_gain[0], p->lut_gain[1], p->lut_gain[2]);
    glUniform1f_(U(c, "u_lut_sat"), p->lut_sat);
    glUniform1f_(U(c, "u_flare"), p->flare_amount);
    // Write only inside the 4:3 box; pillarbox areas stay bit-identical to the game output.
    glScissor_(rx, ry, rw, rh); glEnable_(SCISSOR);
    glDrawArrays_(TRIANGLES, 0, 3);
    glDisable_(SCISSOR);

    GLenum err = glGetError_();
    restore(s);
    if (err != 0) {
        char line[96]; snprintf(line, sizeof(line), "effects: GL error 0x%04X in the pass", err); say(line);
        return 20;
    }
    if (g_frames++ == 0) say("effects: first frame with the pass");
    return 0;
}
