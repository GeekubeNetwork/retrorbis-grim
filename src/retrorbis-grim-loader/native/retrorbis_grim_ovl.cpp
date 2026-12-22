// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
// RetrOrbis for Grim Fandango (retrorbis_grim) - retrorbis-grim-loader Dear ImGui overlay (F10 panel and welcome box).
// Developer: Geekube Network. Our code; Dear ImGui v1.93.1 (MIT) in src/third_party/imgui.
// No new static imports from user32/gdi32: everything through GetProcAddress at runtime.
// Lazy initialisation: until the key is pressed, the game runs no line of this file.
#include <windows.h>
#include <string.h>
#include <stdio.h>
#include <stdarg.h>
#include <math.h>
#include "imgui.h"
#include "imgui_internal.h"   // window title bar geometry for the custom title text
extern "C" void retrorbis_ovl_degauss_note();
#include "backends/imgui_impl_opengl3.h"
#include "retrorbis_grim_fx.h"
#include "retrorbis_grim_wide.h"
#include "retrorbis_grim_scene.h"
#include "retrorbis_grim_strings.h"   // all UI texts, English and Italian (one table)
#ifndef RETRORBIS_DEV_TOOLS
#define RETRORBIS_DEV_TOOLS 0
#endif
#include "retrorbis_grim_logo_data.h" // official RetrOrbis banner (Lockup C), QOI data from tools/r6b2b_logo.py
#include "retrorbis_grim_fonts.h"     // Cinzel + Inter (SIL OFL 1.1), embedded: this build has no file functions

extern "C" {
typedef void (*RetrOrbisLogFn)(const char*);
struct RetrOrbisOvl {
    // in (filled by Rust every frame)
    const char* version;
    char room[64];
    int room_state;          // 0 = none, 1 = HD active, 2 = asset missing, 3 = HD off, 4 = unlisted, 5 = original A/B, 6 = HD matched by content, 7 = HD + .bm animation
    unsigned replaced, missing, frame, anim_frames;   // anim_frames: active HD .bm animation frames
    int key_vk;              // Overlay toggle key (VK code)
    int start_shader_fix, start_gl_trace;
    int save_status;         // 0 none, 1 saved, 2 error
    // in/out
    int hd_images, hd_shader_fix, hd_sampler_fix, gl_trace, hd_anim_patch, ab_orig;
    // out
    int req_capture, req_save;
    int visible;
    // effects. fx points to the live parameters (Rust copies them before and after); fx_dead = init failed in this session
    RetrOrbisFx* fx;
    int fx_dead;
    int req_fx_reset;        // out: reset effect sliders to defaults (keeps toggles)
    // HD .snm movies
    int snm_on;
    unsigned snm_frames;
    char snm_video[32];
    // HD background depth
    int hd_depth;            // in/out: live switch
    int hd_depth_state;      // in: 0 patch not active, 1 active, 2 without HD guide, 3 off, 4 no Z draw now
    // text scales, depth diagnostic line, Look
    float ui_scale;          // in/out: overlay UI text scale (0.6..1.5)
    int diag_on;             // in: diag = true
    char zf_text[200];       // in: last cost line of the Z (only with diag)
    int req_look;            // out: 1 = user selected a Look preset (index in fx->look); Rust applies values
    char look_items[400];    // in: selector entries, NUL-separated, double-NUL terminated
    // true fake 16:9
    RetrOrbisWide* wide;     // in/out: live widescreen/CRT parameters (null if unavailable)
    int wide_state;          // in: 0 off from config, 1 Q2 active, 2 off from te, 3 window not 16:9, 4 present not recognized, 5 pass CRT/glass failed
    int wide_mode;           // in: 0 = unknown, 1 = 4:3 quad, 2 = native 16:9
    int wide_key_vk;         // in: dedicated key (VK)
    int req_wide_reset;      // out: reset CRT/glass sliders to defaults
    int wide_cursor_fix;     // in/out: the cursor of the game follows the pointer true
    int welcome_show;        // in: Rust requests the Welcome dialog to be shown
    int welcome_on;          // in/out: welcome_on_start
    int welcome_close;       // out: the box is state closed
    int welcome_never;       // out: user checked 'Do Not Show Again'
    int req_shot;            // out: screenshot PNG
    int shot_vk, capture_vk; // in: keys (0 = none)
    int screen_kind;         // in: 0 startup logos, 1 menu, 2 scene
    char shot_path[200];     // in: last screenshot saved
    int req_tut_reset;       // out: user clicked 'Reset Tutorial'
    int req_welcome_now;     // out: «Shows now the welcome»
    // category «Scene»
    RetrOrbisScene* scene;   // in/out: live scene effect parameters (null if unavailable)
    int scene_state;         // in: 0 off, 1 active here, 2 room without line, 3 outside scene, 4 pass failed, 5 in wait of the first frame
    int scene_key_vk;        // in: key scene_key (0 = none)
    char scene_row[200];     // in: line of the room used (text of the log)
    // teleport probe
    int tp_on;               // in: 1 = teleport probe enabled, 2 = automated tour running
    int tp_req;              // out: 0 no, 1..N destination, 100 Probe 0, 101 Probe 1, 102 returns, 200 tour, 201..204 year, 205 resume, 206 stop, 207 recovery, 208 light tour
    char tp_items[1024];     // in: destination entries, NUL-separated, double-NUL terminated
    char tp_state[200];      // in: last teleport status message
    // Master switch for the entire mod at the top of F10.
    int master_on;           // in/out: 1 = mod active, 0 = 100% original game
    int master_key_vk;       // in: key master_key (VK)
    char tp_bgs[6144];       // in: 259 room entries (year TAB bg TAB set), NUL-separated, double-NUL terminated; tp_req = 1000 + index
    int f12_degauss;         // in/out: Degauss also in the F12 dissolve
    int frame_cap;           // in/out: FPS cap (0 = uncapped)
    float degauss_volume;    // in/out: Degauss sound volume 0..1
    int fps_counter;         // in/out: FPS counter toggle (F10 > Interface)
    float fps_value;         // in: average fps (~0.5 s)
    float fps_ms;            // in: average frame time in ms
    int movie_fx;            // in/out: effects on the movies in the list (Intro)
    int movie_fx_wide;       // in/out: 16:9 curve on the movie (sub-checkbox)
    int movie_state;         // in: 1 movie in progress, 2 16:9 curve only after a restart
    // list Movies (test)
    int debug_tools;         // in: debug_tools = true (1)
    int mv_req;              // out: movie index + 1 (0 = no request)
    char mv_items[800];      // in: movie entries 'name TAB ef', NUL-separated, double-NUL terminated
    char mv_state[200];      // in: last movie launch status
    // debanding / CAS sharpening on the movies
    int movie_deband;        // in/out
    int movie_cas;           // in/out
    float movie_cas_strength; // in/out 0..2
    float movie_deband_strength; // in/out 0.5..2
    // CAS sharpening on the game scene
    int game_cas;            // in/out
    float game_cas_strength; // in/out 0..2
    int game_cas_state;      // in: 0 ok, 2 restart needed, 3 shader failed
    // out: 1 on the frame the Game sharpness slider is released after an edit
    int game_cas_released;
    // in/out: UI language of the overlay, 0 = English (default), 1 = Italian (toml ui_language)
    int ui_lang;
    // welcome date, Debug open been, "Saved" fade, user presets (same order as win.rs)
    const char* build_date;  // in: release date shown in the welcome box
    int debug_open;          // in/out: Debug category open (toml ui_debug_open)
    float save_alpha;        // in: 1..0 fade of "Saved" / "Save Failed"
    int preset_req;          // out: 1 save, 2 load, 3 delete, 4 reset to the built-in Look
    char preset_name[64];    // out: preset name for preset_req
    char preset_items[1100]; // in: preset names separated by NUL, double NUL at the end
    int preset_msg_code;     // in: last preset result, index + 1 in S::PRESET_MSGS (0 = none)
    char preset_msg_name[64];// in: name shown in that message
    float preset_msg_alpha;  // in: 1..0 fade of that message
    // out: 1 on the frame Ctrl+Shift+D is pressed while F10 is open (toggle debug_tools)
    int req_debug_toggle;
    // palette, panel opacity, Custom look (same order as the Rust side)
    int ui_palette;          // in/out: 0 = Noir & Gold, 1 = Calavera Café, 2 = Calavera Café Royale (default) (toml ui_palette)
    float ui_opacity;        // in/out: F10 panel background opacity 0.40..1.00 (toml ui_opacity, default 1.00 = opaque)
    int custom_active;       // in: 1 = a user preset is the active look ("Custom" selected)
    char custom_last[64];    // in: last used user preset ("" = none)
    // global Transition Speed (same order as win.rs)
    int look_fade_ms;        // in/out: dissolve duration in ms, 0..1000 (toml look_fade_ms, default 500; 0 = Instant)
    // playtime tracker, 1998 PS1 Demake Mode, top-right pre-CRT HUD button (same order as win.rs)
    unsigned playtime_session_sec; // in: current session playtime in seconds
    unsigned playtime_total_sec;   // in: cumulative total playtime in seconds
    unsigned playtime_launches;    // in: cumulative launch count
    int demake_on;           // in/out: 1 = PS1 1998 Demake Mode active (session toggle, never overwrites saved Look)
    int noir_on;             // in/out: 1 = Calavera Silver Screen Noir Mode active (session toggle, never overwrites saved Look)
    int ui_hud_button;       // in/out: 1 = show top-right RetrOrbis HUD button (toml ui_hud_button, default 1)
    int movie_playing;       // in: 1 = any movie playing right now (auto-hide HUD button)
    int want_text_input;     // out: 1 = an F10 text field currently has keyboard focus (suppresses global hotkeys)
    // formatted display labels for the 9 user hotkeys (same order as win/overlay.rs)
    char key_overlay[16];
    char key_degauss[16];
    char key_crt[16];
    char key_scene_all[16];
    char key_scene[16];
    char key_wide[16];
    char key_ab[16];
    char key_screenshot[16];
    char key_master[16];
};
}

typedef SHORT(WINAPI* PFN_GetAsyncKeyState)(int);
typedef HWND(WINAPI* PFN_WindowFromDC)(HDC);
typedef HWND(WINAPI* PFN_GetForegroundWindow)(void);
typedef BOOL(WINAPI* PFN_GetClientRect)(HWND, RECT*);
typedef LONG(WINAPI* PFN_SetWindowLongA)(HWND, int, LONG);
typedef LRESULT(WINAPI* PFN_CallWindowProcA)(WNDPROC, HWND, UINT, WPARAM, LPARAM);
typedef HDC(WINAPI* PFN_wglGetCurrentDC)(void);
typedef void*(WINAPI* PFN_wglGetProcAddress)(const char*);
typedef void(WINAPI* PFN_glGetIntegerv)(unsigned, int*);
typedef void(WINAPI* PFN_glGetBooleanv)(unsigned, unsigned char*);
typedef unsigned char(WINAPI* PFN_glIsEnabled)(unsigned);
typedef void(WINAPI* PFN_glEnable)(unsigned);
typedef void(WINAPI* PFN_glDisable)(unsigned);
typedef void(WINAPI* PFN_glColorMask)(unsigned char, unsigned char, unsigned char, unsigned char);
typedef void(WINAPI* PFN_glDepthMask)(unsigned char);
typedef void(WINAPI* PFN_glPixelStorei)(unsigned, int);
typedef unsigned(WINAPI* PFN_glGetError)(void);
typedef void(WINAPI* PFN_glBindFramebuffer)(unsigned, unsigned);
typedef void(WINAPI* PFN_glBindBuffer)(unsigned, unsigned);
typedef void(WINAPI* PFN_glDrawBuffer)(unsigned);
// GL 1.1 texture functions for the RetrOrbis banner (opengl32 exports, resolved at init; optional)
typedef void(WINAPI* PFN_glGenTextures)(int, unsigned*);
typedef void(WINAPI* PFN_glBindTexture)(unsigned, unsigned);
typedef void(WINAPI* PFN_glTexParameteri)(unsigned, unsigned, int);
typedef void(WINAPI* PFN_glTexImage2D)(unsigned, int, int, int, int, int, unsigned, unsigned, const void*);
typedef unsigned char(WINAPI* PFN_glIsTexture)(unsigned);

namespace {
struct Ev { int type; int a; int b; unsigned c; };
const int kMaxEv = 256;
Ev g_ev[kMaxEv];
volatile int g_ev_n = 0;
volatile long g_lock = 0;
void lock() { while (__sync_lock_test_and_set(&g_lock, 1)) { Sleep(0); } }
void unlock() { __sync_lock_release(&g_lock); }
void push(int type, int a, int b, unsigned c) {
    lock();
    if (g_ev_n < kMaxEv) { g_ev[g_ev_n].type = type; g_ev[g_ev_n].a = a; g_ev[g_ev_n].b = b; g_ev[g_ev_n].c = c; g_ev_n++; }
    unlock();
}

bool g_init_tried = false, g_ok = false, g_visible = false, g_key_prev = false;
volatile int g_swallow = 0;
// top-right pre-CRT RetrOrbis HUD toggle button hit-test & click consumption
volatile int g_hud_active = 0;
volatile int g_hud_rect[4] = { 0, 0, 0, 0 };
volatile int g_hud_w = 0;
volatile int g_hud_h = 0;
volatile float g_hud_crt_k = 0.0f;
volatile int g_hud_down = 0;
volatile int g_hud_hover = 0;
volatile DWORD g_last_mouse_ms = 0;
volatile int g_last_mouse_x = -99999;
volatile int g_last_mouse_y = -99999;
volatile long g_hud_toggle_req = 0;
volatile long g_shutdown_req = 0;
static inline void note_mouse_move(int mx, int my) {
    if (mx != g_last_mouse_x || my != g_last_mouse_y) {
        g_last_mouse_x = mx;
        g_last_mouse_y = my;
        g_last_mouse_ms = GetTickCount();
    }
}
static inline bool in_hud_btn(int mx, int my) {
    if (!g_hud_active) return false;
    float px = (float)mx, py = (float)my;
    float k = g_hud_crt_k;
    int w = g_hud_w, h = g_hud_h;
    if (k > 0.0f && w > 16 && h > 16) {
        float fw = (float)w, fh = (float)h;
        float u = px / fw * 2.0f - 1.0f;
        float v = py / fh * 2.0f - 1.0f;
        float su = u * (1.0f + k * v * v) * (1.0f - 2.0f / fw);
        float sv = v * (1.0f + k * u * u) * (1.0f - 2.0f / fh);
        px = (su + 1.0f) * 0.5f * fw;
        py = (sv + 1.0f) * 0.5f * fh;
    }
    return px >= (float)g_hud_rect[0] && px <= (float)g_hud_rect[2] && py >= (float)g_hud_rect[1] && py <= (float)g_hud_rect[3];
}
// Welcome box without panel (mouse swallowed like F10, see ovl_wndproc);
// keyboard stays with the game. Never a permanent input lock.
volatile int g_welcome = 0, g_want_mouse = 0;
// old probe buttons hidden from F10 > Debug; their code and commands stay (set to 1 to show them again)
const int kShowDebugProbes = 0;
// secret Debug Mode toggle (Ctrl+Shift+D with F10 open) and its toast
bool g_dbgkey_prev = false;
int g_toast = 0;                 // 0 none, 1 Debug Mode On, 2 Debug Mode Off
DWORD g_toast_t0 = 0;
int g_dbg_tools_seen = -1;       // last debug_tools value seen from Rust
bool g_wel_never = false, g_tut_done = false;
int g_toggle_vk = 0x79;
HWND g_hwnd = 0;
WNDPROC g_old_proc = 0;
RetrOrbisLogFn g_log = 0;
PFN_GetAsyncKeyState f_gaks; PFN_WindowFromDC f_wfdc; PFN_GetForegroundWindow f_gfw; PFN_GetClientRect f_gcr;
PFN_SetWindowLongA f_swl; PFN_CallWindowProcA f_cwp; PFN_wglGetCurrentDC f_wgcdc; PFN_wglGetProcAddress f_wgpa;
PFN_glGetIntegerv f_gi; PFN_glGetBooleanv f_gb; PFN_glIsEnabled f_ie; PFN_glEnable f_en; PFN_glDisable f_di;
PFN_glColorMask f_cm; PFN_glDepthMask f_dm; PFN_glPixelStorei f_ps; PFN_glGetError f_ge;
PFN_glBindFramebuffer f_bfb; PFN_glBindBuffer f_bb; PFN_glDrawBuffer f_db;
PFN_glGenTextures f_gentex; PFN_glBindTexture f_bindtex; PFN_glTexParameteri f_texp; PFN_glTexImage2D f_teximg; PFN_glIsTexture f_istex;

void say(const char* s) { if (g_log) g_log(s); }

ImGuiKey vk_to_key(int vk) {
    if (vk >= 'A' && vk <= 'Z') return (ImGuiKey)(ImGuiKey_A + (vk - 'A'));
    if (vk >= '0' && vk <= '9') return (ImGuiKey)(ImGuiKey_0 + (vk - '0'));
    switch (vk) {
        case 0x25: return ImGuiKey_LeftArrow; case 0x27: return ImGuiKey_RightArrow;
        case 0x26: return ImGuiKey_UpArrow; case 0x28: return ImGuiKey_DownArrow;
        case 0x0D: return ImGuiKey_Enter; case 0x20: return ImGuiKey_Space; case 0x09: return ImGuiKey_Tab;
        case 0x1B: return ImGuiKey_Escape; case 0x08: return ImGuiKey_Backspace; case 0x2E: return ImGuiKey_Delete;
        case 0x24: return ImGuiKey_Home; case 0x23: return ImGuiKey_End;
        default: return ImGuiKey_None;
    }
}

LRESULT WINAPI ovl_wndproc(HWND h, UINT m, WPARAM w, LPARAM l) {
    if (m == WM_CLOSE || m == WM_DESTROY) __sync_lock_test_and_set(&g_shutdown_req, 1);
    // Toggle key is never forwarded to the game (detected by polling in retrorbis_ovl_frame).
    if ((m == WM_KEYDOWN || m == WM_KEYUP || m == WM_SYSKEYDOWN || m == WM_SYSKEYUP) && (int)w == g_toggle_vk) return 0;
    if (m == WM_MOUSEMOVE) {
        note_mouse_move((short)(l & 0xFFFF), (short)((l >> 16) & 0xFFFF));
    }
    // top-right HUD button click consumption while F10 and Welcome are closed (click never reaches the game)
    if (!g_swallow && !g_welcome && g_hud_active) {
        if (m == WM_MOUSEMOVE) {
            int mx = (short)(l & 0xFFFF), my = (short)((l >> 16) & 0xFFFF);
            g_hud_hover = in_hud_btn(mx, my) ? 1 : 0;
        } else if (m == WM_LBUTTONDOWN || m == WM_LBUTTONDBLCLK) {
            int mx = (short)(l & 0xFFFF), my = (short)((l >> 16) & 0xFFFF);
            if (in_hud_btn(mx, my)) { g_hud_down = 1; return 0; }
        } else if (m == WM_LBUTTONUP) {
            if (g_hud_down) {
                g_hud_down = 0;
                int mx = (short)(l & 0xFFFF), my = (short)((l >> 16) & 0xFFFF);
                if (in_hud_btn(mx, my)) __sync_lock_test_and_set(&g_hud_toggle_req, 1);
                return 0;
            }
        }
    }
    // while the welcome is shown (F10 closed) the mouse is swallowed exactly like with F10 open, so the game
    // cursor stays still; the events still reach ImGui, so the welcome buttons work. The keyboard stays with the game.
    if (!g_swallow && g_welcome) {
        switch (m) {
            case WM_MOUSEMOVE: push(1, (short)(l & 0xFFFF), (short)((l >> 16) & 0xFFFF), 0); return 0;
            case WM_LBUTTONDOWN: case WM_LBUTTONDBLCLK: push(2, 0, 1, 0); return 0;
            case WM_LBUTTONUP: push(2, 0, 0, 0); return 0;
            case WM_RBUTTONDOWN: case WM_RBUTTONDBLCLK: push(2, 1, 1, 0); return 0;
            case WM_RBUTTONUP: push(2, 1, 0, 0); return 0;
            case WM_MOUSEWHEEL: push(3, (short)((w >> 16) & 0xFFFF), 0, 0); return 0;
            default: break;
        }
    }
    if (g_swallow) {
        switch (m) {
            case WM_MOUSEMOVE: push(1, (short)(l & 0xFFFF), (short)((l >> 16) & 0xFFFF), 0); return 0;
            case WM_LBUTTONDOWN: case WM_LBUTTONDBLCLK: push(2, 0, 1, 0); return 0;
            case WM_LBUTTONUP: push(2, 0, 0, 0); return 0;
            case WM_RBUTTONDOWN: case WM_RBUTTONDBLCLK: push(2, 1, 1, 0); return 0;
            case WM_RBUTTONUP: push(2, 1, 0, 0); return 0;
            case WM_MOUSEWHEEL: push(3, (short)((w >> 16) & 0xFFFF), 0, 0); return 0;
            case WM_CHAR: push(5, 0, 0, (unsigned)w); return 0;
            case WM_KEYDOWN: push(4, (int)w, 1, 0); return 0;
            case WM_SYSKEYDOWN:
                if (l & (1 << 29)) break; // Alt held (e.g. Alt+F4): forward to the game
                push(4, (int)w, 1, 0); return 0;
            case WM_KEYUP: case WM_SYSKEYUP: push(4, (int)w, 0, 0); break; // Always forward KEYUP to the game
            default: break;
        }
    }
    return f_cwp(g_old_proc, h, m, w, l);
}

template <class T> bool res(T& f, HMODULE m, const char* n) { f = (T)GetProcAddress(m, n); return f != 0; }

bool setup(char* why, int whyn) {
    HMODULE u = LoadLibraryA("user32.dll");
    HMODULE o = GetModuleHandleA("opengl32.dll");
    if (!u || !o) { snprintf(why, whyn, "user32/opengl32 not available"); return false; }
    bool ok = res(f_gaks, u, "GetAsyncKeyState") && res(f_wfdc, u, "WindowFromDC") && res(f_gfw, u, "GetForegroundWindow") &&
              res(f_gcr, u, "GetClientRect") && res(f_swl, u, "SetWindowLongA") && res(f_cwp, u, "CallWindowProcA") &&
              res(f_wgcdc, o, "wglGetCurrentDC") && res(f_wgpa, o, "wglGetProcAddress") && res(f_gi, o, "glGetIntegerv") &&
              res(f_gb, o, "glGetBooleanv") && res(f_ie, o, "glIsEnabled") && res(f_en, o, "glEnable") && res(f_di, o, "glDisable") &&
              res(f_cm, o, "glColorMask") && res(f_dm, o, "glDepthMask") && res(f_ps, o, "glPixelStorei") && res(f_ge, o, "glGetError") &&
              res(f_db, o, "glDrawBuffer");
    if (!ok) { snprintf(why, whyn, "system function not found"); return false; }
    f_bfb = (PFN_glBindFramebuffer)f_wgpa("glBindFramebuffer");
    f_bb = (PFN_glBindBuffer)f_wgpa("glBindBuffer");
    if (!f_bfb || !f_bb) { snprintf(why, whyn, "glBindFramebuffer/glBindBuffer not available"); return false; }
    HDC dc = f_wgcdc();
    g_hwnd = dc ? f_wfdc(dc) : 0;
    if (!g_hwnd) { snprintf(why, whyn, "GL context window not found"); return false; }
    return true;
}

void feed_events() {
    ImGuiIO& io = ImGui::GetIO();
    Ev local[kMaxEv];
    int n;
    lock();
    n = g_ev_n;
    memcpy(local, g_ev, sizeof(Ev) * n);
    g_ev_n = 0;
    unlock();
    for (int i = 0; i < n; i++) {
        const Ev& e = local[i];
        switch (e.type) {
            case 1: io.AddMousePosEvent((float)e.a, (float)e.b); break;
            case 2: io.AddMouseButtonEvent(e.a, e.b != 0); break;
            case 3: io.AddMouseWheelEvent(0.0f, (float)e.a / 120.0f); break;
            case 4: { ImGuiKey k = vk_to_key(e.a); if (k != ImGuiKey_None) io.AddKeyEvent(k, e.b != 0); break; }
            case 5: if (e.c >= 32 && e.c < 127) io.AddInputCharacter(e.c); break;
        }
    }
}

struct Saved {
    int fbo_d, fbo_r, ubuf, rowlen, skip_px, skip_rows, align, drawbuf;
    unsigned char cmask[4], dmask, srgb;
};

ImVec4 kGold(0.79f, 0.66f, 0.44f, 1.0f);   // section title colour, follows the palette

// ---- palettes, embedded fonts, Art Deco frame, code-drawn logo, iOS-style toggles
struct Pal { ImVec4 bg, panel, line, dim, text, text2, accent, header, track_off, track_on, knob; };
Pal g_pal;
int g_pal_idx = -1;              // palette applied to the style (0 = Noir & Gold, 1 = Calavera Café, 2 = Calavera Café Royale, default)
float g_frame_alpha = 1.0f;      // frame, corner ornaments and banner follow the F10 panel opacity (1 = welcome)
float g_bg_alpha = 1.0f;         // window background alpha (welcome 0.97, F10 ui_opacity), used by the Royale silhouette
float g_scale_pending = 0.69f;   // Text Size shown by the top slider while it is dragged (applied on release)
bool g_scale_drag = false;
float g_f10_nat_w = 0.0f;        // natural F10 window width fitted at the last Text Size (0 = not known yet)
float g_f10_nat_font = 0.0f;     // font size of that fit
ImFont* g_fb = nullptr;          // Inter (body and controls)
ImFont* g_ft = nullptr;          // Cinzel (titles, headers, logo)
ImVec4 hexv(unsigned h, float a = 1.0f) { return ImVec4(((h >> 16) & 255) / 255.0f, ((h >> 8) & 255) / 255.0f, (h & 255) / 255.0f, a); }
ImVec4 wa(const ImVec4& c, float a) { return ImVec4(c.x, c.y, c.z, a); }
ImVec4 mix(const ImVec4& a, const ImVec4& b, float t) { return ImVec4(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t, a.z + (b.z - a.z) * t, a.w + (b.w - a.w) * t); }
ImU32 col_a(const ImVec4& c, float a) { return ImGui::GetColorU32(ImVec4(c.x, c.y, c.z, c.w * a)); }
void apply_theme(int idx) {
    if (idx != 0 && idx != 1) idx = 2;   // 2 = Calavera Café Royale (default)
    if (idx == g_pal_idx) return;
    g_pal_idx = idx;
    Pal p;
    if (idx == 2) {   // Calavera Café Royale (default): deeper obsidian backdrop, brighter antique gold, warm ivory text
        p.bg = hexv(0x0B0806); p.panel = hexv(0x16110C); p.line = hexv(0xD0A862); p.dim = hexv(0x8C7049); p.text = hexv(0xF7EEDA); p.text2 = hexv(0xAD9B7E);
        p.accent = hexv(0xF0BC5E); p.header = hexv(0xC6954F); p.track_off = hexv(0x2C231B); p.track_on = hexv(0xE0AC52); p.knob = hexv(0xFBF4E4);
    } else if (idx == 1) {   // Calavera Café (default): obsidian-espresso backdrop, burnished antique gold, cream-ivory text, amber-gold highlights
        p.bg = hexv(0x0E0A08); p.panel = hexv(0x15100C); p.line = hexv(0xC29B5C); p.dim = hexv(0x846A49); p.text = hexv(0xF4E9D3); p.text2 = hexv(0xA6957A);
        p.accent = hexv(0xE3AE52); p.header = hexv(0xB98A4B); p.track_off = hexv(0x2C231B); p.track_on = hexv(0xD9A34D); p.knob = hexv(0xF7EFDD);
    } else {          // A Noir & Gold (default)
        p.bg = hexv(0x07090A); p.panel = hexv(0x0C0D0F); p.line = hexv(0xC9A970); p.dim = hexv(0xA28E73); p.text = hexv(0xF3ECD0); p.text2 = hexv(0x9A9280);
        p.accent = hexv(0xCCB17E); p.header = hexv(0xC9A970); p.track_off = hexv(0x25231F); p.track_on = hexv(0xCCB17E); p.knob = hexv(0xF3ECD0);
    }
    g_pal = p;
    kGold = p.line;
    ImVec4* c = ImGui::GetStyle().Colors;
    c[ImGuiCol_Text] = p.text; c[ImGuiCol_TextDisabled] = p.text2;
    c[ImGuiCol_WindowBg] = p.bg; c[ImGuiCol_ChildBg] = p.panel; c[ImGuiCol_PopupBg] = wa(p.panel, 0.98f);
    c[ImGuiCol_Border] = wa(p.line, 0.55f); c[ImGuiCol_BorderShadow] = ImVec4(0, 0, 0, 0);
    c[ImGuiCol_FrameBg] = mix(p.panel, p.line, 0.10f); c[ImGuiCol_FrameBgHovered] = mix(p.panel, p.line, 0.20f); c[ImGuiCol_FrameBgActive] = mix(p.panel, p.line, 0.30f);
    c[ImGuiCol_TitleBg] = p.bg; c[ImGuiCol_TitleBgActive] = mix(p.bg, p.line, 0.14f); c[ImGuiCol_TitleBgCollapsed] = p.bg; c[ImGuiCol_MenuBarBg] = p.panel;
    c[ImGuiCol_ScrollbarBg] = wa(p.bg, 0.6f); c[ImGuiCol_ScrollbarGrab] = wa(p.dim, 0.45f); c[ImGuiCol_ScrollbarGrabHovered] = wa(p.dim, 0.7f); c[ImGuiCol_ScrollbarGrabActive] = p.accent;
    c[ImGuiCol_CheckMark] = p.accent; c[ImGuiCol_SliderGrab] = p.accent; c[ImGuiCol_SliderGrabActive] = mix(p.accent, p.text, 0.35f);
    c[ImGuiCol_Button] = wa(p.header, 0.22f); c[ImGuiCol_ButtonHovered] = wa(p.header, 0.38f); c[ImGuiCol_ButtonActive] = wa(p.header, 0.55f);
    c[ImGuiCol_Header] = wa(p.header, 0.18f); c[ImGuiCol_HeaderHovered] = wa(p.header, 0.30f); c[ImGuiCol_HeaderActive] = wa(p.header, 0.42f);
    c[ImGuiCol_Separator] = wa(p.line, 0.35f); c[ImGuiCol_SeparatorHovered] = wa(p.line, 0.6f); c[ImGuiCol_SeparatorActive] = wa(p.line, 0.8f);
    c[ImGuiCol_ResizeGrip] = wa(p.line, 0.2f); c[ImGuiCol_ResizeGripHovered] = wa(p.line, 0.5f); c[ImGuiCol_ResizeGripActive] = wa(p.line, 0.8f);
    c[ImGuiCol_TableHeaderBg] = mix(p.panel, p.line, 0.12f); c[ImGuiCol_TableBorderStrong] = wa(p.line, 0.30f); c[ImGuiCol_TableBorderLight] = wa(p.line, 0.15f);
    c[ImGuiCol_TableRowBg] = ImVec4(0, 0, 0, 0); c[ImGuiCol_TableRowBgAlt] = wa(p.text, 0.03f);
    c[ImGuiCol_TextSelectedBg] = wa(p.accent, 0.35f); c[ImGuiCol_NavCursor] = p.accent; c[ImGuiCol_DragDropTarget] = p.accent;
}
// Royale golds warmed toward the amber-gold orbital ring of the RetrOrbis logo (was #D8AC52 / #9E7934, slightly lemony).
static const unsigned ROY_GOLD = 0xE29F3C, ROY_BRONZE = 0xA46C28, ROY_AMBER = 0xF0B256;
void style_once() {
    ImGuiStyle& st = ImGui::GetStyle();
    st.WindowRounding = 3.0f; st.ChildRounding = 2.0f; st.FrameRounding = 3.0f; st.GrabRounding = 3.0f; st.PopupRounding = 3.0f;
    st.WindowBorderSize = 1.0f; st.FrameBorderSize = 0.0f;
    st.WindowPadding = ImVec2(16.0f, 14.0f); st.FramePadding = ImVec2(8.0f, 4.0f);
    st.ItemSpacing = ImVec2(8.0f, 6.0f); st.ItemInnerSpacing = ImVec2(6.0f, 4.0f);
    st.WindowTitleAlign = ImVec2(0.5f, 0.5f); st.GrabMinSize = 10.0f; st.ScrollbarSize = 12.0f;
}
void title_push(float k) { ImGui::PushFont(g_ft, ImGui::GetStyle().FontSizeBase * k); }
// faux bold for Cinzel (only Cinzel Regular is embedded): redraw the glyphs of the last text item 0.6 px to the right.
void faux_bold_last(const char* t, const char* tend = nullptr) {
    ImVec2 mn = ImGui::GetItemRectMin();
    ImU32 col = ImGui::GetColorU32(ImGuiCol_Text);
    if (tend) { const char* e = t; while (e < tend && !(e[0] == '#' && e[1] == '#')) e++; tend = e; }
    ImGui::GetWindowDrawList()->AddText(ImGui::GetFont(), ImGui::GetFontSize(), ImVec2(mn.x + 0.6f, mn.y), col, t, tend);
}
static const float SEC_SHIFT = 9.0f;   // F10 section bars: left diamond, arrow and title moved right by 9u
bool section_header(const char* label, ImGuiTreeNodeFlags flags);
void title_pop() { ImGui::PopFont(); }
void draw_centered_wrapped_dim(const char* text, float scale, bool bold_prefix = false) {
    if (!text || !text[0]) return;
    ImGui::PushFont(g_fb, ImGui::GetStyle().FontSizeBase * scale);
    float av = ImGui::GetContentRegionAvail().x;
    if (av < 60.0f) av = 60.0f;
    float base_x = ImGui::GetCursorPosX();
    const char* p = text;
    bool first = true;
    while (*p) {
        while (*p == ' ') p++;
        if (!*p) break;
        const char* line_end = p;
        const char* scan = p;
        while (*scan) {
            const char* wend = scan;
            while (*wend && *wend != ' ') wend++;
            float w = ImGui::CalcTextSize(p, wend).x;
            if (w > av && line_end > p) break;
            line_end = wend;
            scan = wend;
            while (*scan == ' ') scan++;
        }
        float lw = ImGui::CalcTextSize(p, line_end).x;
        float off = (av - lw) * 0.5f;
        ImGui::SetCursorPosX(base_x + (off > 0.0f ? off : 0.0f));
        const char* colon = nullptr;
        if (first && bold_prefix) {
            for (const char* q = p; q < line_end; q++) { if (*q == ':') { colon = q; break; } }
        }
        if (colon) {
            ImVec4 dim_col = ImGui::GetStyleColorVec4(ImGuiCol_TextDisabled);
            ImVec4 bcol = g_pal.text2;
            ImGui::PushStyleColor(ImGuiCol_Text, bcol);
            ImGui::TextUnformatted(p, colon + 1);
            ImVec2 mn = ImGui::GetItemRectMin();
            ImGui::GetWindowDrawList()->AddText(ImGui::GetFont(), ImGui::GetFontSize(), ImVec2(mn.x + 0.6f, mn.y), ImGui::GetColorU32(bcol), p, colon + 1);
            ImGui::PopStyleColor();
            if (colon + 1 < line_end) {
                ImGui::SameLine(0.0f, 0.0f);
                ImGui::PushStyleColor(ImGuiCol_Text, dim_col);
                ImGui::TextUnformatted(colon + 1, line_end);
                ImGui::PopStyleColor();
            }
        } else {
            ImGui::PushStyleColor(ImGuiCol_Text, ImGui::GetStyleColorVec4(ImGuiCol_TextDisabled));
            ImGui::TextUnformatted(p, line_end);
            ImGui::PopStyleColor();
        }
        first = false;
        p = line_end;
    }
    ImGui::PopFont();
}
void text_centered(const char* t, const ImVec4& col, bool title, float k) {
    if (title) title_push(k);
    float tw = ImGui::CalcTextSize(t).x, av = ImGui::GetContentRegionAvail().x;
    if (tw < av) ImGui::SetCursorPosX(ImGui::GetCursorPosX() + (av - tw) * 0.5f);
    ImGui::PushStyleColor(ImGuiCol_Text, col);
    ImGui::TextUnformatted(t);
    ImGui::PopStyleColor();
    if (title) title_pop();
}
// geometric calavera (octagon cranium, diamond eye sockets, nose, jaw with teeth), always upright; s = size unit.
void deco_skull(ImDrawList* dl, ImVec2 c, float s, ImU32 gold, ImU32 hole) {
    dl->AddNgonFilled(ImVec2(c.x, c.y - 0.9f * s), 3.4f * s, gold, 8);
    dl->AddRectFilled(ImVec2(c.x - 2.1f * s, c.y + 1.2f * s), ImVec2(c.x + 2.1f * s, c.y + 4.0f * s), gold, 0.6f * s);
    float e = 1.05f * s, ex = 1.35f * s, ey = c.y - 1.0f * s;
    dl->AddQuadFilled(ImVec2(c.x - ex, ey - e), ImVec2(c.x - ex + e, ey), ImVec2(c.x - ex, ey + e), ImVec2(c.x - ex - e, ey), hole);
    dl->AddQuadFilled(ImVec2(c.x + ex, ey - e), ImVec2(c.x + ex + e, ey), ImVec2(c.x + ex, ey + e), ImVec2(c.x + ex - e, ey), hole);
    dl->AddTriangleFilled(ImVec2(c.x, c.y + 0.25f * s), ImVec2(c.x + 0.55f * s, c.y + 1.15f * s), ImVec2(c.x - 0.55f * s, c.y + 1.15f * s), hole);
    for (int i = -1; i <= 1; i += 2) dl->AddLine(ImVec2(c.x + i * 0.7f * s, c.y + 2.2f * s), ImVec2(c.x + i * 0.7f * s, c.y + 4.0f * s), hole, fmaxf(1.0f, 0.7f * s));
}
// Calavera Café frame: heavy gold outer line, dim hairline and thin gold inner line (stepped double frame), a gold
// cartouche with a calavera in each corner and two Art Deco steps running out of it along both edges. The top centre stays
// free for the banner. Everything scales with the text size (u) and fades with the panel opacity (al).
void deco_calavera(ImDrawList* dl, ImVec2 a, ImVec2 b, float u, float al) {
    ImU32 gold = col_a(g_pal.line, 0.95f * al), dim = col_a(g_pal.dim, 0.65f * al), amber = col_a(g_pal.accent, 0.92f * al), hole = col_a(g_pal.bg, al);
    dl->AddRect(ImVec2(a.x + 2.0f * u, a.y + 2.0f * u), ImVec2(b.x - 2.0f * u, b.y - 2.0f * u), gold, 0.0f, 0, 1.0f + 0.6f * u);
    dl->AddRect(ImVec2(a.x + 4.5f * u, a.y + 4.5f * u), ImVec2(b.x - 4.5f * u, b.y - 4.5f * u), dim, 0.0f, 0, 1.0f);
    dl->AddRect(ImVec2(a.x + 6.5f * u, a.y + 6.5f * u), ImVec2(b.x - 6.5f * u, b.y - 6.5f * u), gold, 0.0f, 0, 1.0f);
    const ImVec2 cs[4] = { a, ImVec2(b.x, a.y), ImVec2(a.x, b.y), b };
    const float sg[4][2] = { { 1.0f, 1.0f }, { -1.0f, 1.0f }, { 1.0f, -1.0f }, { -1.0f, -1.0f } };
    for (int i = 0; i < 4; i++) {
        ImVec2 c = cs[i];
        float sx = sg[i][0], sy = sg[i][1];
        ImVec2 q0(c.x + sx * 1.0f * u, c.y + sy * 1.0f * u), q1(c.x + sx * 25.0f * u, c.y + sy * 25.0f * u);   // larger cartouche
        ImVec2 mn(fminf(q0.x, q1.x), fminf(q0.y, q1.y)), mx(fmaxf(q0.x, q1.x), fmaxf(q0.y, q1.y));
        dl->AddRectFilled(mn, mx, hole);
        dl->AddRect(mn, mx, gold, 0.0f, 0, 1.0f);
        dl->AddRect(ImVec2(mn.x + 2.5f * u, mn.y + 2.5f * u), ImVec2(mx.x - 2.5f * u, mx.y - 2.5f * u), dim, 0.0f, 0, 1.0f);
        for (int k = 0; k < 2; k++) {   // Art Deco steps out of the cartouche, shorter as they go inwards
            float off = (13.0f + 4.0f * k) * u, len = (46.0f - 11.0f * k) * u;
            ImU32 col = k == 0 ? gold : dim;
            dl->AddLine(ImVec2(c.x + sx * 25.0f * u, c.y + sy * off), ImVec2(c.x + sx * len, c.y + sy * off), col, 1.0f);
            dl->AddLine(ImVec2(c.x + sx * off, c.y + sy * 25.0f * u), ImVec2(c.x + sx * off, c.y + sy * len), col, 1.0f);
        }
        float r = 2.4f * u;   // small amber diamonds at the end of the first steps (moved out with the larger cartouche)
        ImVec2 d1(c.x + sx * 50.0f * u, c.y + sy * 13.0f * u), d2(c.x + sx * 13.0f * u, c.y + sy * 50.0f * u);
        dl->AddQuadFilled(ImVec2(d1.x, d1.y - r), ImVec2(d1.x + r, d1.y), ImVec2(d1.x, d1.y + r), ImVec2(d1.x - r, d1.y), amber);
        dl->AddQuadFilled(ImVec2(d2.x, d2.y - r), ImVec2(d2.x + r, d2.y), ImVec2(d2.x, d2.y + r), ImVec2(d2.x - r, d2.y), amber);
        deco_skull(dl, ImVec2(c.x + sx * 13.0f * u, c.y + sy * 13.0f * u - 0.4f * u), 1.9f * u, amber, hole);   // ~1.7x larger
    }
}
// Calavera Café windows get a little more padding so the corner cartouches never touch the content (scales with u).
bool deco_pad_push() {
    if (g_pal_idx < 1) return false;   // Calavera Café and Calavera Café Royale
    float u = ImGui::GetFontSize() / 13.5f; if (u < 0.7f) u = 0.7f; if (u > 1.6f) u = 1.6f;
    // larger cartouches (25u) -> more padding (sides 27u, bottom 20u) so they never touch the content or Save to TOML
    // Royale stepped silhouette + corner calaveras: a little more room at the bottom (26u)
    float pb = g_pal_idx == 2 ? 26.0f : 20.0f;
    ImGui::PushStyleVar(ImGuiStyleVar_WindowPadding, ImVec2(fmaxf(16.0f, 27.0f * u), fmaxf(14.0f, pb * u)));
    return true;
}
// forward declarations (definitions at the end of this namespace)
bool cafe_family();
void royale_background();
void royale_frame_extras(ImDrawList* dl, ImVec2 a, ImVec2 b, float u, float al);
void royale_header_caps();
void royale_divider_mark();
void degauss_osd_draw(int w);
int secret_code();
void secret_card(RetrOrbisOvl* s);
void sproutella_petals();
void golden_embers();
void track_visited_room(const char* room);
void draw_title_bar(const char* title);
void diamond(ImDrawList* dl, ImVec2 c, float r, ImU32 col);
bool deeds_variant(int month, int day, unsigned roll);
extern DWORD g_session_t0;
extern bool g_dg_osd_on;
extern long g_dg_seen;
extern volatile long g_dg_note;
extern bool g_wel_prev, g_f10_prev, g_wel_deeds, g_f10_deeds, g_deeds_unlocked;
extern int g_quip;
extern int g_f10_clue;
void local_date(int& y, int& m, int& d);
unsigned egg_roll();
enum { SEC_NONE = 0, SEC_RUBACAVA, SEC_NUMBER9, SEC_GLOTTIS, SEC_SPROUTELLA, SEC_DEEDS, SEC_1998, SEC_RETRORBIS, SEC_PLAYTIME, SEC_CALAVERA, SEC_BLUECASKET, SEC_BONEWAGON, SEC_MECHE, SEC_SCYTHE };
void osd_show(const char* text);
void osd_draw(int w);
void fmt_dur(unsigned sec, char* out, int cap);

// Art Deco double-line border with stepped corners and small diamonds, drawn over the window edges (palette colours).
void deco_corner(ImDrawList* dl, ImVec2 c, float sx, float sy, ImU32 col, float u) {
    for (int i = 0; i < 3; i++) {
        float o = (2.0f + i * 3.0f) * u, L = (18.0f - i * 5.0f) * u;
        dl->AddLine(ImVec2(c.x + sx * o, c.y + sy * o), ImVec2(c.x + sx * (o + L), c.y + sy * o), col, 1.0f);
        dl->AddLine(ImVec2(c.x + sx * o, c.y + sy * o), ImVec2(c.x + sx * o, c.y + sy * (o + L)), col, 1.0f);
    }
    ImVec2 d(c.x + sx * 14.0f * u, c.y + sy * 14.0f * u);
    float r = 2.4f * u;
    dl->AddQuadFilled(ImVec2(d.x, d.y - r), ImVec2(d.x + r, d.y), ImVec2(d.x, d.y + r), ImVec2(d.x - r, d.y), col);
}
// Calavera Cafe title bars: the title text is drawn FramePadding.y below the window top, right under the inner gold
// line of the double frame (6.5u). Extra title padding (5u, at least 4 px) moves the text down and makes the title bar taller
// by twice that, so the text sits centred with dark padding between the gold line and the text. Push before Begin, pop after.
bool title_pad_push() {
    // all 3 themes (the title is redrawn larger in Cinzel and centred vertically in the title bar)
    float u = ImGui::GetFontSize() / 13.5f; if (u < 0.7f) u = 0.7f; if (u > 1.6f) u = 1.6f;
    ImGuiStyle& st = ImGui::GetStyle();
    ImGui::PushStyleVar(ImGuiStyleVar_FramePadding, ImVec2(st.FramePadding.x, st.FramePadding.y + fmaxf(4.0f, 5.0f * u)));
    return true;
}
// Royale only: transparent square window background, title bar and border (the stepped silhouette is drawn instead),
// plus thin warm-gold borders and dark-espresso hover states on controls. Push before Begin, pop after End.
int royale_style_push() {
    if (g_pal_idx != 2) return 0;
    const ImVec4 clear(0, 0, 0, 0);
    ImGui::PushStyleColor(ImGuiCol_WindowBg, clear);
    ImGui::PushStyleColor(ImGuiCol_TitleBg, clear);
    ImGui::PushStyleColor(ImGuiCol_TitleBgActive, clear);
    ImGui::PushStyleColor(ImGuiCol_Border, wa(hexv(ROY_GOLD), 0.75f));   // thin warm-gold borders on controls (orbital-ring amber gold)
    ImGui::PushStyleColor(ImGuiCol_BorderShadow, clear);
    ImGui::PushStyleColor(ImGuiCol_Button, hexv(0x1C150E));
    ImGui::PushStyleColor(ImGuiCol_ButtonHovered, hexv(0x3A2A18));
    ImGui::PushStyleColor(ImGuiCol_ButtonActive, hexv(0x54401F));
    ImGui::PushStyleColor(ImGuiCol_FrameBg, hexv(0x17110B));
    ImGui::PushStyleColor(ImGuiCol_FrameBgHovered, hexv(0x2A2014));
    ImGui::PushStyleColor(ImGuiCol_FrameBgActive, hexv(0x3A2C1A));
    ImGui::PushStyleVar(ImGuiStyleVar_FrameBorderSize, 1.0f);
    ImGui::PushStyleVar(ImGuiStyleVar_WindowBorderSize, 0.0f);   // no square window border behind the stepped silhouette
    return 1;
}
void royale_style_pop(int pushed) {
    if (!pushed) return;
    ImGui::PopStyleVar(2);
    ImGui::PopStyleColor(11);
}
void deco_frame() {
    ImDrawList* dl = ImGui::GetWindowDrawList();
    ImVec2 a = ImGui::GetWindowPos(), sz = ImGui::GetWindowSize();
    ImVec2 b(a.x + sz.x, a.y + sz.y);
    float u = ImGui::GetFontSize() / 13.5f; if (u < 0.7f) u = 0.7f; if (u > 1.6f) u = 1.6f;
    float al = g_frame_alpha;
    ImU32 line = ImGui::GetColorU32(wa(g_pal.line, 0.95f * al)), dim = ImGui::GetColorU32(wa(g_pal.dim, 0.55f * al));
    dl->PushClipRect(a, b, false);
    if (g_pal_idx == 1) deco_calavera(dl, a, b, u, al);   // Calavera Café frame
    if (g_pal_idx == 2) royale_frame_extras(dl, a, b, u, al);   // Royale stepped Art Deco silhouette border
    else {
        dl->AddRect(ImVec2(a.x + 3.0f * u, a.y + 3.0f * u), ImVec2(b.x - 3.0f * u, b.y - 3.0f * u), line, 0.0f, 0, 1.0f);
        dl->AddRect(ImVec2(a.x + 6.0f * u, a.y + 6.0f * u), ImVec2(b.x - 6.0f * u, b.y - 6.0f * u), dim, 0.0f, 0, 1.0f);
        deco_corner(dl, a, 1.0f, 1.0f, line, u);
        deco_corner(dl, ImVec2(b.x, a.y), -1.0f, 1.0f, line, u);
        deco_corner(dl, ImVec2(a.x, b.y), 1.0f, -1.0f, line, u);
        deco_corner(dl, b, -1.0f, -1.0f, line, u);
    }
    dl->PopClipRect();
}
// RetrOrbis logo drawn in code (no image files, no game assets): sunburst, sun disk, tilted orbit with a small planet,
// "RETRORBIS" in Cinzel between two Art Deco rules. big = welcome size; otherwise the compact header/Credits size.
void draw_logo(bool big) {
    ImDrawList* dl = ImGui::GetWindowDrawList();
    float fs = ImGui::GetFontSize(), u = fs / 13.5f;
    float av = ImGui::GetContentRegionAvail().x; if (av < 60.0f * u) av = 60.0f * u;
    ImVec2 p = ImGui::GetCursorScreenPos();
    float R = (big ? 20.0f : 11.0f) * u;
    ImVec2 c(p.x + av * 0.5f, p.y + R * 1.45f);
    ImU32 gold = ImGui::GetColorU32(g_pal.line), cream = ImGui::GetColorU32(g_pal.text), hdr = ImGui::GetColorU32(g_pal.header), dim = ImGui::GetColorU32(wa(g_pal.dim, 0.8f));
    for (int i = 0; i < 24; i++) {
        float an = 6.2831853f * i / 24.0f, r0 = R * 0.66f, r1 = (i & 1) ? R * 1.05f : R * 1.42f;
        dl->AddLine(ImVec2(c.x + cosf(an) * r0, c.y + sinf(an) * r0), ImVec2(c.x + cosf(an) * r1, c.y + sinf(an) * r1), (i & 1) ? dim : gold, (big ? 1.4f : 1.0f) * u);
    }
    dl->AddCircleFilled(c, R * 0.52f, gold, 32);
    dl->AddCircle(c, R * 0.62f, cream, 32, 1.0f * u);
    dl->AddEllipse(c, ImVec2(R * 1.85f, R * 0.52f), hdr, -0.32f, 48, 1.5f * u);
    float pa = 0.55f, cr = cosf(-0.32f), sr = sinf(-0.32f), ex = cosf(pa) * R * 1.85f, ey = sinf(pa) * R * 0.52f;
    dl->AddCircleFilled(ImVec2(c.x + ex * cr - ey * sr, c.y + ex * sr + ey * cr), 2.6f * u * (big ? 1.2f : 0.9f), cream, 12);
    float y = c.y + R * 1.55f;
    if (g_ft) {
        float ts = fs * (big ? 1.9f : 1.15f);
        const char* wm = "RETRORBIS";
        ImVec2 tz = g_ft->CalcTextSizeA(ts, 1e9f, 0.0f, wm);
        float tx = c.x - tz.x * 0.5f;
        dl->AddText(g_ft, ts, ImVec2(tx, y), gold, wm);
        float ly = y + tz.y * 0.55f, gap = 10.0f * u, len = (big ? 70.0f : 34.0f) * u;
        dl->AddLine(ImVec2(tx - gap - len, ly), ImVec2(tx - gap, ly), dim, 1.0f);
        dl->AddLine(ImVec2(tx + tz.x + gap, ly), ImVec2(tx + tz.x + gap + len, ly), dim, 1.0f);
        float r = 2.2f * u;
        dl->AddQuadFilled(ImVec2(tx - gap - len - r * 2.0f, ly - r), ImVec2(tx - gap - len - r, ly), ImVec2(tx - gap - len - r * 2.0f, ly + r), ImVec2(tx - gap - len - r * 3.0f, ly), gold);
        dl->AddQuadFilled(ImVec2(tx + tz.x + gap + len + r * 2.0f, ly - r), ImVec2(tx + tz.x + gap + len + r * 3.0f, ly), ImVec2(tx + tz.x + gap + len + r * 2.0f, ly + r), ImVec2(tx + tz.x + gap + len + r, ly), gold);
        y += tz.y;
    }
    // a Dummy as wide as the available width kept an auto-resized window locked at its current width
    ImGui::Dummy(ImVec2(1.0f, y - p.y + 4.0f * u));   // height only: never locks the window width
}
// official RetrOrbis banner (Lockup C) from the embedded QOI data, decoded and uploaded once as a GL_TEXTURE_2D
// (GL_LINEAR, GL_CLAMP_TO_EDGE). A reset GL context invalidates the name (glIsTexture fails): the texture is then created again.
unsigned g_logo_tex = 0;
bool g_logo_failed = false;
unsigned char* qoi_rgba(const unsigned char* d, unsigned n, int w, int h) {
    if (n < 22 || memcmp(d, "qoif", 4) != 0) return nullptr;
    unsigned qw = ((unsigned)d[4] << 24) | ((unsigned)d[5] << 16) | ((unsigned)d[6] << 8) | d[7];
    unsigned qh = ((unsigned)d[8] << 24) | ((unsigned)d[9] << 16) | ((unsigned)d[10] << 8) | d[11];
    if ((int)qw != w || (int)qh != h || d[12] != 4) return nullptr;
    unsigned total = (unsigned)w * (unsigned)h * 4u;
    unsigned char* px = (unsigned char*)ImGui::MemAlloc(total);
    if (!px) return nullptr;
    unsigned char ix[64][4];
    memset(ix, 0, sizeof ix);
    int r = 0, g = 0, b = 0, a = 255, run = 0;
    unsigned p = 14, end = n - 8;
    for (unsigned i = 0; i < total; i += 4) {
        if (run > 0) run--;
        else if (p < end) {
            int c = d[p++];
            if (c == 0xFE) { r = d[p]; g = d[p + 1]; b = d[p + 2]; p += 3; }
            else if (c == 0xFF) { r = d[p]; g = d[p + 1]; b = d[p + 2]; a = d[p + 3]; p += 4; }
            else if ((c >> 6) == 0) { r = ix[c][0]; g = ix[c][1]; b = ix[c][2]; a = ix[c][3]; }
            else if ((c >> 6) == 1) { r = (r + ((c >> 4) & 3) - 2) & 255; g = (g + ((c >> 2) & 3) - 2) & 255; b = (b + (c & 3) - 2) & 255; }
            else if ((c >> 6) == 2) { int e = d[p++], vg = (c & 63) - 32; r = (r + vg - 8 + ((e >> 4) & 15)) & 255; g = (g + vg) & 255; b = (b + vg - 8 + (e & 15)) & 255; }
            else run = c & 63;
            int hs = (r * 3 + g * 5 + b * 7 + a * 11) % 64;
            ix[hs][0] = (unsigned char)r; ix[hs][1] = (unsigned char)g; ix[hs][2] = (unsigned char)b; ix[hs][3] = (unsigned char)a;
        }
        px[i] = (unsigned char)r; px[i + 1] = (unsigned char)g; px[i + 2] = (unsigned char)b; px[i + 3] = (unsigned char)a;
    }
    return px;
}
unsigned logo_texture() {
    if (g_logo_failed || !f_gentex) return 0;
    if (g_logo_tex && f_istex(g_logo_tex)) return g_logo_tex;
    bool again = g_logo_tex != 0;
    g_logo_tex = 0;
    unsigned char* px = qoi_rgba(retrorbis_logo_qoi, retrorbis_logo_qoi_size, retrorbis_logo_w, retrorbis_logo_h);
    if (!px) { g_logo_failed = true; say("logo: embedded banner data invalid, code-drawn logo used"); return 0; }
    // Save/reset pixel unpack state because logo_texture() can be called from hud_pre_crt_draw() outside retrorbis_ovl_frame().
    int prev = 0, prev_ubuf = 0, prev_rl = 0, prev_sp = 0, prev_sr = 0, prev_al = 4, prev_sw = 0;
    f_gi(0x8069, &prev);      // GL_TEXTURE_BINDING_2D
    f_gi(0x88EF, &prev_ubuf); // GL_PIXEL_UNPACK_BUFFER_BINDING
    f_gi(0x0CF2, &prev_rl);   // GL_UNPACK_ROW_LENGTH
    f_gi(0x0CF4, &prev_sp);   // GL_UNPACK_SKIP_PIXELS
    f_gi(0x0CF3, &prev_sr);   // GL_UNPACK_SKIP_ROWS
    f_gi(0x0CF5, &prev_al);   // GL_UNPACK_ALIGNMENT
    f_gi(0x0CF0, &prev_sw);   // GL_UNPACK_SWAP_BYTES
    if (f_bb && prev_ubuf != 0) f_bb(0x88EC, 0); // GL_PIXEL_UNPACK_BUFFER = 0
    if (f_ps) { f_ps(0x0CF2, 0); f_ps(0x0CF4, 0); f_ps(0x0CF3, 0); f_ps(0x0CF5, 1); f_ps(0x0CF0, 0); }
    unsigned t = 0;
    f_gentex(1, &t);
    if (t) {
        f_bindtex(0x0DE1, t);   // GL_TEXTURE_2D
        f_texp(0x0DE1, 0x2801, 0x2601); f_texp(0x0DE1, 0x2800, 0x2601);   // MIN/MAG_FILTER = GL_LINEAR
        f_texp(0x0DE1, 0x2802, 0x812F); f_texp(0x0DE1, 0x2803, 0x812F);   // WRAP_S/T = GL_CLAMP_TO_EDGE
        f_teximg(0x0DE1, 0, 0x8058, retrorbis_logo_w, retrorbis_logo_h, 0, 0x1908, 0x1401, px);   // GL_RGBA8 from GL_RGBA / GL_UNSIGNED_BYTE
        f_bindtex(0x0DE1, (unsigned)prev);
    }
    if (f_ps) { f_ps(0x0CF2, prev_rl); f_ps(0x0CF4, prev_sp); f_ps(0x0CF3, prev_sr); f_ps(0x0CF5, prev_al); f_ps(0x0CF0, prev_sw); }
    if (f_bb && prev_ubuf != 0) f_bb(0x88EC, (unsigned)prev_ubuf);
    ImGui::MemFree(px);
    if (!t) { g_logo_failed = true; say("logo: glGenTextures failed, code-drawn logo used"); return 0; }
    g_logo_tex = t;
    char m[200];
    snprintf(m, sizeof m, "logo: RetrOrbis banner %dx%d uploaded as a GL texture (QOI %u bytes)%s", retrorbis_logo_w, retrorbis_logo_h, retrorbis_logo_qoi_size, again ? " again after a GL context reset" : "");
    say(m);
    return t;
}
// Banner centred in the current window, base_w pixels wide at the default text size (scales with ui_scale, never wider than
// the window). false = no texture (the caller draws the code-drawn logo).
bool draw_banner(float base_w) {
    unsigned tex = logo_texture();
    if (!tex) return false;
    float u = ImGui::GetFontSize() / 13.5f;
    float av = ImGui::GetContentRegionAvail().x;
    float bw = base_w * u;
    if (bw > av) bw = av;
    if (bw < 40.0f) return false;
    float bh = bw * (float)retrorbis_logo_h / (float)retrorbis_logo_w;
    ImVec2 p = ImGui::GetCursorScreenPos();
    float x = p.x + (av - bw) * 0.5f;
    ImU32 tint = IM_COL32(255, 255, 255, (int)(255.0f * g_frame_alpha + 0.5f));
    ImGui::GetWindowDrawList()->AddImage(ImTextureRef((ImTextureID)(ImU64)tex), ImVec2(x, p.y), ImVec2(x + bw, p.y + bh), ImVec2(0, 0), ImVec2(1, 1), tint);
    // reserve only the banner width, centred: a full-width Dummy kept the auto-resized F10 window locked at its
    // current width, so after a Text Size change (wider content) the window never shrank back.
    float boff = (av - bw) * 0.5f;
    if (boff > 0.0f) ImGui::SetCursorPosX(ImGui::GetCursorPosX() + boff);
    ImGui::Dummy(ImVec2(bw, bh + 4.0f * u));
    return true;
}
// iOS-style on/off switch: pill track (palette colour when on), sliding knob, clickable track + label, disabled-aware.
bool toggle_raw(const char* label, bool* v) {
    ImGuiStyle& st = ImGui::GetStyle();
    const char* end = strstr(label, "##");
    ImVec2 ts = ImGui::CalcTextSize(label, end);
    float fh = ImGui::GetFrameHeight(), th = fh * 0.74f, tw = th * 1.85f;
    ImVec2 p = ImGui::GetCursorScreenPos();
    bool clicked = ImGui::InvisibleButton(label, ImVec2(tw + (ts.x > 0.0f ? st.ItemInnerSpacing.x + ts.x : 0.0f), fh));
    if (clicked) *v = !*v;
    bool hov = ImGui::IsItemHovered();
    ImGuiStorage* sto = ImGui::GetStateStorage();
    ImGuiID id = ImGui::GetItemID();
    float target = *v ? 1.0f : 0.0f, t = sto->GetFloat(id, target), spd = ImGui::GetIO().DeltaTime * 9.0f;
    if (t < target) { t += spd; if (t > target) t = target; } else if (t > target) { t -= spd; if (t < target) t = target; }
    sto->SetFloat(id, t);
    ImDrawList* dl = ImGui::GetWindowDrawList();
    float y0 = p.y + (fh - th) * 0.5f;
    ImVec4 tc = mix(g_pal.track_off, g_pal.track_on, t);
    if (hov) tc = mix(tc, g_pal.text, 0.10f);
    dl->AddRectFilled(ImVec2(p.x, y0), ImVec2(p.x + tw, y0 + th), ImGui::GetColorU32(tc), th * 0.5f);
    dl->AddRect(ImVec2(p.x, y0), ImVec2(p.x + tw, y0 + th), ImGui::GetColorU32(wa(g_pal.line, 0.45f + 0.3f * t)), th * 0.5f, 0, 1.0f);
    float rr = th * 0.5f - 2.0f;
    dl->AddCircleFilled(ImVec2(p.x + th * 0.5f + (tw - th) * t, y0 + th * 0.5f), rr, ImGui::GetColorU32(g_pal.knob), 20);
    if (ts.x > 0.0f) dl->AddText(ImVec2(p.x + tw + st.ItemInnerSpacing.x, p.y + (fh - ImGui::GetFontSize()) * 0.5f), ImGui::GetColorU32(ImGuiCol_Text), label, end);
    return clicked;
}

// ---- UI language (T) and F10 search filter (F:: wrappers, categories)
int g_lang = 0;                  // 0 = English, 1 = Italian (RetrOrbisOvl.ui_lang, toml ui_language)
#include "retrorbis_grim_lang.h"   // external language files RetrOrbis\grim\lang\en.toml + it.toml (built-in fallback)
inline const char* T(const S::Tr& t) {
    int li = g_lang == 1 ? 1 : 0;
    const char* o = lang_override(t, li);   // text from the language file, if present and valid
    return o ? o : (li == 1 ? t.it : t.en);
}
char g_search[64] = "";          // text typed in the Search box
char g_q[64] = "";               // lower-case query
bool g_searching = false;        // query not empty
bool g_was_searching = false;
bool g_count_only = false;       // category header hidden: count matches, draw nothing
bool g_cat_all = false;          // the category name matches: show all its controls
bool g_last_shown = true;        // last F:: item was drawn
int g_hits = 0;                  // matches in the current category
int g_total_hits = 0;            // matches in all categories this frame
int g_cat_hits_prev[16] = {0};   // matches per category in the previous frame
bool g_cat_reset[16] = {false};  // close the category again when a search ends (first one stays open)
const int kCatDebug = 10;        // the Debug category remembers its open been (toml ui_debug_open)
bool g_dbg_open = false, g_dbg_loaded = false;

bool label_match(const char* label) {
    if (!g_searching || g_cat_all) return true;
    char buf[640]; int n = 0;
    for (const char* p = label; *p && n < 639; p++) {
        if (p[0] == '#' && p[1] == '#') break;   // Dear ImGui ID suffix: not visible
        char c = *p; if (c >= 'A' && c <= 'Z') c = (char)(c - 'A' + 'a');
        if ((unsigned char)p[0] == 0xC3 && p[1]) {   // fold à è é ì ò ù (and capitals) to a e i o u
            unsigned char d = (unsigned char)p[1] | 0x20;
            c = (d >= 0xA0 && d <= 0xA5) ? 'a' : (d >= 0xA8 && d <= 0xAB) ? 'e' : (d >= 0xAC && d <= 0xAF) ? 'i' : (d >= 0xB2 && d <= 0xB6) ? 'o' : (d >= 0xB9 && d <= 0xBC) ? 'u' : (d == 0xA7 ? 'c' : '?');
            p++;
        }
        buf[n++] = c;
    }
    buf[n] = 0;
    return strstr(buf, g_q) != nullptr;
}
bool show(const char* label) {
    bool m = label_match(label);
    if (g_searching && m) g_hits++;
    g_last_shown = m && !g_count_only;
    return g_last_shown;
}
void search_begin_frame() {
    int n = 0;
    for (int k = 0; g_search[k] && n < 63; k++) { char c = g_search[k]; if (c >= 'A' && c <= 'Z') c = (char)(c - 'A' + 'a'); g_q[n++] = c; }
    while (n > 0 && g_q[n - 1] == ' ') n--;
    g_q[n] = 0;
    int st = 0; while (g_q[st] == ' ') st++;
    if (st) memmove(g_q, g_q + st, strlen(g_q + st) + 1);
    g_searching = g_q[0] != 0;
    if (g_was_searching && !g_searching) for (int i = 0; i < 16; i++) g_cat_reset[i] = true;
    if (!g_searching || secret_code() != SEC_NONE) for (int i = 0; i < 16; i++) g_cat_hits_prev[i] = 0;
    g_was_searching = g_searching;
    g_total_hits = 0;
}
void search_end_frame() {
    if (g_searching && g_total_hits == 0) ImGui::TextDisabled(T(S::SEARCH_NONE_FMT), g_search);
}
// Collapsible category with a stable ID in both languages. All closed except the first; while searching,
// categories with matches (or whose name matches) are forced open, the others are hidden but still counted.
// F10 collapsible section bar, same behaviour as ImGui::CollapsingHeader (open been in the window storage,
// SetNextItemOpen, DefaultOpen, click toggles) but with the arrow and the title moved right by SEC_SHIFT and a faux-bold title.
bool section_header(const char* label, ImGuiTreeNodeFlags flags) {
    ImGuiWindow* window = ImGui::GetCurrentWindow();
    if (window->SkipItems) return false;
    ImGuiContext& g = *GImGui;
    const ImGuiStyle& style = g.Style;
    ImGuiID id = window->GetID(label);
    float u = ImGui::GetFontSize() / 13.5f; if (u < 0.7f) u = 0.7f; if (u > 1.6f) u = 1.6f;
    float shift = SEC_SHIFT * u;
    const ImVec2 padding = style.FramePadding;
    const char* label_end = ImGui::FindRenderedTextEnd(label);
    const ImVec2 label_size = ImGui::CalcTextSize(label, label_end, false);
    const float icon_width = g.FontSize + padding.x * 2.0f;
    const float text_offset_x = icon_width + padding.x + shift;
    const float text_offset_y = ImMax(padding.y, window->DC.CurrLineTextBaseOffset);
    const float frame_height = label_size.y + padding.y * 2.0f;
    ImRect frame_bb;
    frame_bb.Min.x = window->WorkRect.Min.x;
    frame_bb.Max.x = window->WorkRect.Max.x;
    frame_bb.Min.y = window->DC.CursorPos.y + (text_offset_y - padding.y);
    frame_bb.Max.y = frame_bb.Min.y + frame_height;
    const float base_x = window->DC.CursorPos.x;
    const ImVec2 text_pos(base_x + text_offset_x, window->DC.CursorPos.y + text_offset_y);
    ImGui::ItemSize(ImVec2(icon_width + label_size.x + padding.x * 2.0f + shift, frame_height), padding.y);
    // open been (same rules as TreeNodeUpdateNextOpen)
    ImGuiStorage* storage = window->DC.StateStorage;
    bool is_open;
    if (g.NextItemData.HasFlags & ImGuiNextItemDataFlags_HasOpen) {
        int stored = storage->GetInt(id, -1);
        if ((g.NextItemData.OpenCond & ImGuiCond_Always) || stored == -1) { is_open = g.NextItemData.OpenVal; storage->SetInt(id, is_open ? 1 : 0); }
        else is_open = stored != 0;
    } else {
        is_open = storage->GetInt(id, (flags & ImGuiTreeNodeFlags_DefaultOpen) ? 1 : 0) != 0;
    }
    bool hovered = false, held = false;
    bool visible = ImGui::ItemAdd(frame_bb, id);
    if (visible && ImGui::ButtonBehavior(frame_bb, id, &hovered, &held)) { is_open = !is_open; storage->SetInt(id, is_open ? 1 : 0); }
    if (visible) {
        ImU32 bg = ImGui::GetColorU32((held && hovered) ? ImGuiCol_HeaderActive : hovered ? ImGuiCol_HeaderHovered : ImGuiCol_Header);
        ImGui::RenderFrame(frame_bb.Min, frame_bb.Max, bg, true, style.FrameRounding);
        ImU32 tc = ImGui::GetColorU32(ImGuiCol_Text);
        ImGui::RenderArrow(window->DrawList, ImVec2(base_x + padding.x + shift, text_pos.y), tc, is_open ? ImGuiDir_Down : ImGuiDir_Right, 1.0f);
        window->DrawList->AddText(text_pos, tc, label, label_end);
        window->DrawList->AddText(ImVec2(text_pos.x + 0.6f, text_pos.y), tc, label, label_end);   // faux bold
    }
    return is_open;
}
bool cat_begin(int idx, const S::Tr& name) {
    char lb[128]; snprintf(lb, sizeof lb, "%s###retrorbis_cat%d", T(name), idx);
    g_hits = 0; g_count_only = false; g_cat_all = false;
    if (!g_searching) {
        if (idx == kCatDebug) ImGui::SetNextItemOpen(g_dbg_open, ImGuiCond_Once);
        if (g_cat_reset[idx]) { ImGui::SetNextItemOpen(idx == kCatDebug ? g_dbg_open : idx == 0, ImGuiCond_Always); g_cat_reset[idx] = false; }
        title_push(1.16f);   // section headers in Cinzel: slightly larger (was 1.08)
        bool open = section_header(lb, idx == 0 ? ImGuiTreeNodeFlags_DefaultOpen : 0);
        title_pop();
        royale_header_caps();
        if (idx == kCatDebug) g_dbg_open = open;
        return open;
    }
    if (secret_code() != SEC_NONE) { g_count_only = false; g_cat_all = false; return false; }
    g_cat_all = label_match(T(name));
    if (g_cat_hits_prev[idx] > 0 || g_cat_all) { ImGui::SetNextItemOpen(true, ImGuiCond_Always); title_push(1.16f); section_header(lb, 0); title_pop(); royale_header_caps(); }
    else g_count_only = true;
    return true;
}
void cat_end(int idx) {
    if (g_searching) { g_cat_hits_prev[idx] = g_hits; g_total_hits += g_hits; }
    g_count_only = false; g_cat_all = false;
}

// short description at the top of each F10 category (dimmed, 1-2 lines). Drawn with plain ImGui calls, so the
// Search never counts it as a control; hidden while searching and while a category is only counted.
void cat_desc(const S::Tr& d) {
    if (g_searching || g_count_only) return;
    ImGui::PushTextWrapPos(0.0f);
    ImGui::TextDisabled("%s", T(d));
    ImGui::PopTextWrapPos();
    ImGui::Spacing();
}
namespace F {
void fmt_to(char* out, int n, const char* fmt, va_list ap) { vsnprintf(out, n, fmt, ap); out[n - 1] = 0; }
bool Toggle(const char* l, bool* v) { return show(l) && toggle_raw(l, v); }   // iOS-style switch instead of the checkbox
bool SliderFloat(const char* l, float* v, float a, float b, const char* f) { return show(l) && ImGui::SliderFloat(l, v, a, b, f); }
bool SliderInt(const char* l, int* v, int a, int b, const char* f) { return show(l) && ImGui::SliderInt(l, v, a, b, f); }
bool Button(const char* l) { return show(l) && ImGui::Button(l); }
bool Combo(const char* l, int* v, const char* items) { return show(l) && ImGui::Combo(l, v, items); }
bool Combo(const char* l, int* v, const char* const items[], int n) { return show(l) && ImGui::Combo(l, v, items, n); }
void Text(const char* fmt, ...) { char b[1024]; va_list ap; va_start(ap, fmt); fmt_to(b, sizeof b, fmt, ap); va_end(ap); if (show(b)) ImGui::TextUnformatted(b); }
void TextLive(const char* match_label, const char* fmt, ...) { char b[1024]; va_list ap; va_start(ap, fmt); fmt_to(b, sizeof b, fmt, ap); va_end(ap); if (show(match_label)) ImGui::TextUnformatted(b); }
void TextDisabled(const char* fmt, ...) { char b[1024]; va_list ap; va_start(ap, fmt); fmt_to(b, sizeof b, fmt, ap); va_end(ap); if (show(b)) ImGui::TextDisabled("%s", b); }
void TextWrapped(const char* fmt, ...) { char b[1024]; va_list ap; va_start(ap, fmt); fmt_to(b, sizeof b, fmt, ap); va_end(ap); if (show(b)) ImGui::TextWrapped("%s", b); }
void TextColored(const ImVec4& c, const char* fmt, ...) {
    char b[1024]; va_list ap; va_start(ap, fmt); fmt_to(b, sizeof b, fmt, ap); va_end(ap);
    if (!show(b)) return;
    bool ttl = &c == &kGold;   // section titles in Cinzel
    if (ttl) title_push(1.16f);   // sub-headers slightly larger (was 1.10)
    ImGui::TextColored(c, "%s", b);
    if (ttl) faux_bold_last(b);   // bolder
    if (ttl) title_pop();
}
// While searching, sub-trees are flattened (no node, children filtered one by one).
bool TreeNode(const char* l) {
    if (g_searching) return true;
    if (g_count_only) return false;
    title_push(1.10f);   // sub-group headers slightly larger
    bool o = ImGui::TreeNode(l);
    // faux bold: the label starts after the arrow (FramePadding.x + FontSize + ItemInnerSpacing.x)
    ImVec2 mn = ImGui::GetItemRectMin();
    float lx = mn.x + ImGui::GetFontSize() + ImGui::GetStyle().FramePadding.x * 2.0f;   // unframed tree node label start
    ImGui::GetWindowDrawList()->AddText(ImGui::GetFont(), ImGui::GetFontSize(), ImVec2(lx + 0.6f, mn.y), ImGui::GetColorU32(ImGuiCol_Text), l, ImGui::FindRenderedTextEnd(l));
    title_pop();
    return o;
}
void TreePop() { if (!g_searching) ImGui::TreePop(); }
void Separator() { if (!g_searching && !g_count_only) { ImGui::Separator(); royale_divider_mark(); } }   // Royale diamond
void SameLine() { if (!g_searching && !g_count_only && g_last_shown) ImGui::SameLine(); }
bool RadioButton(const char* l, bool active) { return show(l) && ImGui::RadioButton(l, active); }
}  // namespace F

// ---- user presets (names checked here and again in Rust, src/presets.rs)
char g_pname[40] = "";           // name typed in the preset field
int g_del_armed = -1;            // preset row whose Delete was clicked once (second click = Confirm Delete)
bool preset_name_ok(const char* n) {
    while (*n == ' ') n++;
    int len = (int)strlen(n);
    while (len > 0 && n[len - 1] == ' ') len--;
    if (len < 1 || len > 32) return false;
    for (int i = 0; i < len; i++) {
        char c = n[i];
        if (c < 32 || c > 126 || c == '#' || c == '[' || c == ']' || c == '"' || c == '\'' || c == '\\') return false;
    }
    return true;
}
// ---- third theme "Calavera Café Royale", title bar redraw, easter eggs and secret F10 Search codes

// Degauss OSD handshake with Rust (only the F4 key calls retrorbis_ovl_degauss_note)
DWORD g_session_t0 = 0;   // tick at the first overlay frame (session uptime of the badge card)
volatile long g_dg_note = 0;
volatile long g_dg_req = 0;
volatile long g_dg_skip_on = 0;   // set by the 1998 preview when it turns the CRT on
long g_dg_seen = 0;
DWORD g_dg_osd_t0 = 0;
bool g_dg_osd_on = false;

bool cafe_family() { return g_pal_idx >= 1; }   // 1 = Calavera Café, 2 = Calavera Café Royale (same frame family)

// local date (SYSTEMTIME from kernel32)
void local_date(int& y, int& m, int& d) {
    SYSTEMTIME st; GetLocalTime(&st);
    y = st.wYear; m = st.wMonth; d = st.wDay;
}
// easter egg: "Deeds of the Dead" title variant: always on 2 November, otherwise 1 open in 20 (roll 0..19 == 0).
bool deeds_variant(int month, int day, unsigned roll) { return (month == 11 && day == 2) || roll % 20u == 0u; }
unsigned g_egg_counter = 0;
unsigned egg_roll() {
    DWORD t = GetTickCount();
    unsigned x = (unsigned)t ^ (++g_egg_counter * 2654435761u);
    x ^= x >> 13; x *= 0x5bd1e995u; x ^= x >> 15;
    return x % 20u;
}
bool g_wel_prev = false, g_f10_prev = false;   // open edges (roll once per open, never per frame)
bool g_wel_deeds = false, g_f10_deeds = false;
bool g_deeds_unlocked = false;                 // secret codes "deeds" / "el marrow": rest of the session
int g_quip = -1;                               // rotating welcome line, chosen once per launch
int g_f10_clue = 0;                            // rotating F10 footer noir whisper, advanced on each F10 open
int g_bc_verse = 0;                            // Blue Casket beatnik verse index
int g_bw_revs = 0;                             // Bone Wagon Overdrive session rev counter
bool g_embers_on = false;                      // Meche Golden Embers session toggle
DWORD g_scythe_t0 = 0;                         // Scythe sharpen gleam timestamp
char g_visited_rooms[256][16] = {{0}};         // fixed-size unique room tracker (no heap allocation)
int g_visited_count = 0;

void track_visited_room(const char* room) {
    if (!room || !room[0] || room[0] == '-') return;
    for (int i = 0; i < g_visited_count; i++) {
        if (strcmp(g_visited_rooms[i], room) == 0) return;
    }
    if (g_visited_count < 256) {
        snprintf(g_visited_rooms[g_visited_count], sizeof(g_visited_rooms[0]), "%s", room);
        g_visited_count++;
    }
}

// Secret code ids
int secret_code() {
    if (!g_searching) return SEC_NONE;
    if (!strcmp(g_q, "rubacava")) return SEC_RUBACAVA;
    if (!strcmp(g_q, "number9")) return SEC_NUMBER9;
    if (!strcmp(g_q, "glottis")) return SEC_GLOTTIS;
    if (!strcmp(g_q, "sproutella")) return SEC_SPROUTELLA;
    if (!strcmp(g_q, "deeds") || !strcmp(g_q, "el marrow")) return SEC_DEEDS;
    if (!strcmp(g_q, "1998")) return SEC_1998;
    if (!strcmp(g_q, "retrorbis") || !strcmp(g_q, "geekube")) return SEC_RETRORBIS;
    if (!strcmp(g_q, "playtime") || !strcmp(g_q, "played") || !strcmp(g_q, "/played")) return SEC_PLAYTIME;
    if (!strcmp(g_q, "calavera")) return SEC_CALAVERA;
    if (!strcmp(g_q, "bluecasket")) return SEC_BLUECASKET;
    if (!strcmp(g_q, "bonewagon")) return SEC_BONEWAGON;
    if (!strcmp(g_q, "meche") || !strcmp(g_q, "mercedes")) return SEC_MECHE;
    if (!strcmp(g_q, "scythe")) return SEC_SCYTHE;
    return SEC_NONE;
}

// custom title bar text for Welcome and F10: Cinzel, ~1.15x larger, centred vertically in the band between the
// inner gold line of the frame (Calavera themes) or the window top (Noir & Gold) and the bottom of the title bar.
static const float TITLE_RAISE_U = 6.0f;   // title hairline raised by 6u (playtest of)
void draw_title_bar(const char* title) {
    ImGuiWindow* win = ImGui::GetCurrentWindow();
    float tbh = win->TitleBarHeight;
    if (tbh <= 0.0f || win->Collapsed) return;
    float fs = ImGui::GetFontSize();
    float u = fs / 13.5f; if (u < 0.7f) u = 0.7f; if (u > 1.6f) u = 1.6f;
    float top = win->Pos.y + (cafe_family() ? 6.5f * u : 1.0f);
    float bot = win->Pos.y + tbh;
    // Royale draws the hairline under the title TITLE_RAISE_U above the bottom of the title bar, so the title is
    // centred between the top inner rail and that raised hairline (equal space above and below the capitals).
    float raise = g_pal_idx == 2 ? TITLE_RAISE_U * u : 0.0f;
    float band_top = g_pal_idx == 2 ? win->Pos.y + 6.5f * u : win->Pos.y;
    float band_mid = (band_top + bot - raise) * 0.5f;
    ImFont* f = g_ft ? g_ft : ImGui::GetFont();
    float tfs = fs * 1.15f;
    const char* tend = title;
    while (*tend && !(tend[0] == (char)35 && tend[1] == (char)35)) tend++;   // stop at the hidden "##" ID suffix
    ImVec2 ts = f->CalcTextSizeA(tfs, FLT_MAX, 0.0f, title, tend);
    float x = win->Pos.x + (win->Size.x - ts.x) * 0.5f;
    (void)top; (void)bot;
    // vertically centred in the whole title bar; the content clip rect (which starts below the title bar) is ignored,
    // otherwise the title was clipped away entirely. Opaque theme text colour.
    float y = band_mid - ts.y * 0.5f;
    // centre the visible glyphs (capitals), not the em box: Cinzel capitals sit in the upper part of the em box,
    // so the em-box centring left more space below the text than above. y so that (glyph top + glyph bottom) / 2 = band centre.
    {
        ImFontBaked* bk = f->GetFontBaked(tfs);
        float gy0 = FLT_MAX, gy1 = -FLT_MAX;
        for (const char* q = title; q < tend; q++) {
            if (((unsigned char)*q & 0xC0) == 0x80) continue;   // UTF-8 continuation byte
            const ImFontGlyph* gl = bk->FindGlyph((ImWchar)(unsigned char)*q);
            if (!gl || !gl->Visible) continue;
            gy0 = fminf(gy0, gl->Y0); gy1 = fmaxf(gy1, gl->Y1);
        }
        if (gy1 > gy0) y = band_mid - (gy0 + gy1) * 0.5f;
    }
    ImVec4 tc = g_pal.text; tc.w = 1.0f;
    win->DrawList->PushClipRect(ImVec2(win->Pos.x + 28.0f * u, win->Pos.y), ImVec2(win->Pos.x + win->Size.x - 28.0f * u, win->Pos.y + tbh), false);
    win->DrawList->AddText(f, tfs, ImVec2(x, y), ImGui::GetColorU32(tc), title, tend);
    if (g_pal_idx == 2) {   // minimal golden hairline + small diamond flanking the title, well spaced, never touching the text
        ImDrawList* dl = win->DrawList;
        float cy = band_mid, gap = 16.0f * u, len = 34.0f * u;
        ImU32 g2 = col_a(hexv(ROY_GOLD), 0.95f), dm = col_a(hexv(ROY_AMBER), 0.95f);
        float lx = x - gap, rx = x + ts.x + gap;
        float lim_l = win->Pos.x + 40.0f * u, lim_r = win->Pos.x + win->Size.x - 40.0f * u;
        if (lx - 8.0f * u - len > lim_l) {
            diamond(dl, ImVec2(lx, cy), 2.6f * u, dm);
            dl->AddLine(ImVec2(lx - 8.0f * u, cy), ImVec2(lx - 8.0f * u - len, cy), g2, 1.0f);
            diamond(dl, ImVec2(lx - 12.0f * u - len, cy), 1.6f * u, g2);
        }
        if (rx + 8.0f * u + len < lim_r) {
            diamond(dl, ImVec2(rx, cy), 2.6f * u, dm);
            dl->AddLine(ImVec2(rx + 8.0f * u, cy), ImVec2(rx + 8.0f * u + len, cy), g2, 1.0f);
            diamond(dl, ImVec2(rx + 12.0f * u + len, cy), 1.6f * u, g2);
        }
    }
    win->DrawList->PopClipRect();
}

void diamond(ImDrawList* dl, ImVec2 c, float r, ImU32 col) {
    dl->AddQuadFilled(ImVec2(c.x, c.y - r), ImVec2(c.x + r, c.y), ImVec2(c.x, c.y + r), ImVec2(c.x - r, c.y), col);
}

// Calavera Café Royale: stepped Art Deco window silhouette (Concept B style). The ImGui square background,
// title bar and border are transparent for Royale; the silhouette is filled here from 3 overlapping rectangles
// (full-height inner rect + full-width middle rect + intermediate stepped corner rect), giving crisp 2-step corners.
static const float ROY_S1 = 6.0f, ROY_S2 = 12.0f;   // step depths in u (text-size units)
void royale_silhouette(ImVec2* pts, ImVec2 a, ImVec2 b, float s1, float s2, float m) {
    // clockwise from the left end of the top edge; m = inward offset of the rail
    const float X0 = a.x + m, Y0 = a.y + m, X1 = b.x - m, Y1 = b.y - m;
    const ImVec2 p[20] = {
        ImVec2(X0 + s2, Y0), ImVec2(X1 - s2, Y0),
        ImVec2(X1 - s2, Y0 + s1), ImVec2(X1 - s1, Y0 + s1), ImVec2(X1 - s1, Y0 + s2), ImVec2(X1, Y0 + s2),
        ImVec2(X1, Y1 - s2),
        ImVec2(X1 - s1, Y1 - s2), ImVec2(X1 - s1, Y1 - s1), ImVec2(X1 - s2, Y1 - s1), ImVec2(X1 - s2, Y1),
        ImVec2(X0 + s2, Y1),
        ImVec2(X0 + s2, Y1 - s1), ImVec2(X0 + s1, Y1 - s1), ImVec2(X0 + s1, Y1 - s2), ImVec2(X0, Y1 - s2),
        ImVec2(X0, Y0 + s2),
        ImVec2(X0 + s1, Y0 + s2), ImVec2(X0 + s1, Y0 + s1), ImVec2(X0 + s2, Y0 + s1),
    };
    for (int i = 0; i < 20; i++) pts[i] = p[i];
}
void royale_background() {
    if (g_pal_idx != 2) return;
    ImGuiWindow* win = ImGui::GetCurrentWindow();
    ImDrawList* dl = win->DrawList;
    ImVec2 a = win->Pos, sz = win->Size, b(a.x + sz.x, a.y + sz.y);
    float fs = ImGui::GetFontSize();
    float u = fs / 13.5f; if (u < 0.7f) u = 0.7f; if (u > 1.6f) u = 1.6f;
    float s1 = ROY_S1 * u, s2 = ROY_S2 * u, tbh = win->TitleBarHeight;
    float al = g_bg_alpha;
    ImU32 bg = col_a(hexv(0x0D0A08), al), band = col_a(hexv(0x1C150E), al);
    dl->PushClipRect(a, b, false);
    // smooth velvety espresso-black silhouette (no fan-filigree grid)
    dl->AddRectFilled(ImVec2(a.x + s2, a.y), ImVec2(b.x - s2, b.y), bg);            // full-height inner rect
    dl->AddRectFilled(ImVec2(a.x, a.y + s2), ImVec2(b.x, b.y - s2), bg);            // full-width middle rect
    dl->AddRectFilled(ImVec2(a.x + s1, a.y + s1), ImVec2(b.x - s1, b.y - s1), bg);  // intermediate stepped corner rect
    // title bar band inside the top stepped region + thin gold hairline below it
    if (tbh > 0.0f) {
        dl->AddRectFilled(ImVec2(a.x + s2, a.y + 1.0f), ImVec2(b.x - s2, a.y + s1), band);
        dl->AddRectFilled(ImVec2(a.x + s1, a.y + s1), ImVec2(b.x - s1, a.y + s2), band);
        float hb = a.y + tbh - TITLE_RAISE_U * u;   // hairline raised so the space below the title matches the space above
        dl->AddRectFilled(ImVec2(a.x + 1.0f, a.y + s2), ImVec2(b.x - 1.0f, hb), band);
        dl->AddLine(ImVec2(a.x + 1.0f, hb), ImVec2(b.x - 1.0f, hb), col_a(hexv(ROY_GOLD), 0.55f * g_frame_alpha), 1.0f);
    }
    // golden sunburst rays behind the RetrOrbis logo (a touch stronger on the smooth background)
    ImU32 ray = col_a(g_pal.accent, 0.13f * g_frame_alpha);
    ImVec2 hc((a.x + b.x) * 0.5f, a.y + tbh);
    float RL = fminf(sz.x * 0.48f, 230.0f * u);
    for (int i = 0; i <= 24; i++) {
        float an = 3.14159265f * (0.08f + 0.84f * i / 24.0f);
        float r1 = (i & 1) ? RL * 0.62f : RL;
        dl->AddLine(ImVec2(hc.x + cosf(an) * 10.0f * u, hc.y + sinf(an) * 10.0f * u), ImVec2(hc.x + cosf(an) * r1, hc.y + sinf(an) * r1), ray, (i & 1) ? 1.0f : 1.5f);
    }
    dl->PopClipRect();
}

// Royale frame: crisp interlocking double-gold stepped border following the silhouette (no chevrons, no keystone),
// 4 vector calaveras seated inside the stepped corners, clear of the title, the bottom buttons and Save to TOML.
void royale_frame_extras(ImDrawList* dl, ImVec2 a, ImVec2 b, float u, float al) {
    float s1 = ROY_S1 * u, s2 = ROY_S2 * u;
    ImU32 gold = col_a(hexv(ROY_GOLD), 0.98f * al), bronze = col_a(hexv(ROY_BRONZE), 0.95f * al);   // warm orbital gold
    ImU32 amber = col_a(hexv(ROY_AMBER), 0.95f * al), hole = col_a(hexv(0x0D0A08), al), dim = col_a(g_pal.dim, 0.8f * al);
    ImVec2 pts[20];
    // outer rail: bright warm gold, ~1.9 px
    royale_silhouette(pts, a, b, s1, s2, 1.0f);
    dl->AddPolyline(pts, 20, gold, ImDrawFlags_Closed, 1.2f + 0.7f * u);
    // inner parallel rail: warm bronze-gold, ~1.1 px, inset ~4.5 px
    float m = 1.0f + 4.5f * u;
    royale_silhouette(pts, a, b, s1, s2, m);
    dl->AddPolyline(pts, 20, bronze, ImDrawFlags_Closed, 1.0f + 0.15f * u);
    // subtle 45 degree inner chamfers across the 4 inner corners of the inner rail
    float ch = 4.0f * u;
    const ImVec2 ic[4] = { ImVec2(a.x + s2 + m, a.y + s1 + m), ImVec2(b.x - s2 - m, a.y + s1 + m), ImVec2(a.x + s2 + m, b.y - s1 - m), ImVec2(b.x - s2 - m, b.y - s1 - m) };
    const float ig[4][2] = { { 1, 1 }, { -1, 1 }, { 1, -1 }, { -1, -1 } };
    for (int i = 0; i < 4; i++)
        dl->AddLine(ImVec2(ic[i].x + ig[i][0] * ch, ic[i].y), ImVec2(ic[i].x, ic[i].y + ig[i][1] * ch), bronze, 1.0f);
    // 4 corner calaveras in small diamond-cornered medallions inside the stepped corners
    const ImVec2 cs[4] = { a, ImVec2(b.x, a.y), ImVec2(a.x, b.y), b };
    const float sg[4][2] = { { 1.0f, 1.0f }, { -1.0f, 1.0f }, { 1.0f, -1.0f }, { -1.0f, -1.0f } };
    for (int i = 0; i < 4; i++) {
        float sx = sg[i][0], sy = sg[i][1];
        ImVec2 c(cs[i].x + sx * 17.0f * u, cs[i].y + sy * 17.0f * u);
        float r = 8.5f * u;
        ImVec2 q[4] = { ImVec2(c.x, c.y - r), ImVec2(c.x + r, c.y), ImVec2(c.x, c.y + r), ImVec2(c.x - r, c.y) };
        dl->AddConvexPolyFilled(q, 4, hole);
        dl->AddPolyline(q, 4, gold, ImDrawFlags_Closed, 1.0f);
        float r2 = r - 2.0f * u;
        ImVec2 q2[4] = { ImVec2(c.x, c.y - r2), ImVec2(c.x + r2, c.y), ImVec2(c.x, c.y + r2), ImVec2(c.x - r2, c.y) };
        dl->AddPolyline(q2, 4, dim, ImDrawFlags_Closed, 1.0f);
        deco_skull(dl, ImVec2(c.x, c.y - 0.3f * u), 1.25f * u, amber, hole);
    }
}

// Royale section headers: diamond / spear end-caps at both ends of the header bar (last item).
void royale_header_caps() {
    if (g_pal_idx != 2 || g_count_only) return;
    ImVec2 mn = ImGui::GetItemRectMin(), mx = ImGui::GetItemRectMax();
    if (mx.x <= mn.x) return;
    float u = ImGui::GetFontSize() / 13.5f; if (u < 0.7f) u = 0.7f; if (u > 1.6f) u = 1.6f;
    ImDrawList* dl = ImGui::GetWindowDrawList();
    ImU32 gold = col_a(hexv(ROY_GOLD), 0.9f * g_frame_alpha), amber = col_a(hexv(ROY_AMBER), 0.9f * g_frame_alpha);
    float cy = (mn.y + mx.y) * 0.5f, r = 2.6f * u;
    diamond(dl, ImVec2(mx.x - 9.0f * u, cy), r, amber);
    dl->AddLine(ImVec2(mx.x - 22.0f * u, cy), ImVec2(mx.x - 14.0f * u, cy), gold, 1.0f);
    // left diamond moved right with the arrow and the title (SEC_SHIFT), clear of the left edge of the bar
    diamond(dl, ImVec2(mn.x + 4.0f * u + SEC_SHIFT * u, cy), r * 0.8f, gold);
}
// Royale major dividers: centred golden diamond on the separator (last item).
void royale_divider_mark() {
    if (g_pal_idx != 2 || g_count_only) return;
    ImVec2 mn = ImGui::GetItemRectMin(), mx = ImGui::GetItemRectMax();
    if (mx.x - mn.x < 20.0f) return;
    float u = ImGui::GetFontSize() / 13.5f; if (u < 0.7f) u = 0.7f; if (u > 1.6f) u = 1.6f;
    ImDrawList* dl = ImGui::GetWindowDrawList();
    float cx = (mn.x + mx.x) * 0.5f, cy = mn.y;
    dl->AddRectFilled(ImVec2(cx - 7.0f * u, cy - 2.0f * u), ImVec2(cx + 7.0f * u, cy + 2.0f * u), col_a(hexv(0x0D0A08), g_bg_alpha));   // Royale window bg is transparent
    diamond(dl, ImVec2(cx, cy), 3.0f * u, col_a(hexv(ROY_AMBER), 0.95f * g_frame_alpha));   // warm orbital gold
    diamond(dl, ImVec2(cx - 11.0f * u, cy), 1.5f * u, col_a(hexv(ROY_GOLD), 0.8f * g_frame_alpha));
    diamond(dl, ImVec2(cx + 11.0f * u, cy), 1.5f * u, col_a(hexv(ROY_GOLD), 0.8f * g_frame_alpha));
}

// Degauss OSD.: compact borderless retro CRT monitor banner at the top centre of the screen (top margin 32 px),
// F4 only. No box and no border lines: a soft translucent dark-green scrim (peak alpha 0.36) lets the game scene show through,
// phosphor-green foreground at peak alpha 0.83. Timing ~2.2 s: the 15-block bar fills 0 -> 100% in 1.50 s, holds at 100% for
// 0.35 s, then the OSD fades out over 0.35 s. Subtle RGB chromatic aberration on the coil icon, the title and the bar:
// faint red pass shifted -dx and faint cyan pass +dx behind the green pass, dx from 2.5 px at the start to 1.0 px at 1.5 s.
void degauss_osd_draw(int w) {
    long n = g_dg_note;
    if (n != g_dg_seen) { g_dg_seen = n; g_dg_osd_t0 = GetTickCount(); g_dg_osd_on = true; }
    if (!g_dg_osd_on) return;
    DWORD age = GetTickCount() - g_dg_osd_t0;
    float a = age < 1850 ? 1.0f : (age < 2200 ? 1.0f - (float)(age - 1850) / 350.0f : 0.0f);
    if (a <= 0.0f) { g_dg_osd_on = false; return; }
    const char* t = T(S::DEGAUSS_OSD_TITLE);   // DEGAUSSING... / (Italian: SMAGNETIZZAZIONE...)
    ImDrawList* dl = ImGui::GetForegroundDrawList();
    float fs = ImGui::GetFontSize();
    float k = fs / 15.0f; if (k < 0.8f) k = 0.8f; if (k > 2.0f) k = 2.0f;
    ImFont* f = g_ft ? g_ft : ImGui::GetFont();
    float tfs = fs * 1.30f;   // compact banner title, wide letter spacing
    float track = 4.0f * k, tw = 0.0f;
    for (const char* q = t; *q; q++) { char one[2] = { *q, 0 }; tw += f->CalcTextSizeA(tfs, FLT_MAX, 0.0f, one).x + track; }
    tw -= track;
    float th = f->CalcTextSizeA(tfs, FLT_MAX, 0.0f, t).y;
    float icon = th * 1.0f, gap = 10.0f * k;
    float content_w = icon + gap + tw;
    float bar_h = 7.0f * k, pad_x = 18.0f * k, pad_y = 8.0f * k, row_gap = 7.0f * k;
    float bw = content_w + pad_x * 2.0f + 24.0f * k, bh = th + row_gap + bar_h + pad_y * 2.0f;
    if (bw < 250.0f * k) bw = 250.0f * k;
    (void)w;
    ImVec2 ds = ImGui::GetIO().DisplaySize;
    if (bw > ds.x - 40.0f) bw = ds.x - 40.0f;
    float x0 = (ds.x - bw) * 0.5f, y0 = 32.0f * k;   // top centre, clean top margin
    ImVec2 p0(x0, y0), p1(x0 + bw, y0 + bh);
    float fg = 0.83f * a;   // peak foreground alpha
    auto G = [&](int r, int g, int b, float al) { return IM_COL32(r, g, b, (int)(al * fg)); };
    // soft borderless scrim: stacked rounded rects with decreasing alpha toward the edges (no border lines)
    for (int i = 3; i >= 0; i--) {
        float e = (float)i * 4.0f * k;
        float al = (i == 0 ? 0.36f : 0.07f) * a;
        dl->AddRectFilled(ImVec2(p0.x - e, p0.y - e * 0.6f), ImVec2(p1.x + e, p1.y + e * 0.6f), IM_COL32(3, 16, 7, (int)(255.0f * al)), 6.0f * k + e);
    }
    // chromatic aberration offset: 2.5 px -> 1.0 px over the loading
    float ph = (float)age / 1500.0f; if (ph > 1.0f) ph = 1.0f;
    float dx = (3.8f - 2.1f * ph) * k;   // 3.8 px -> 1.7 px (was 2.5 -> 1.0)
    float ca = 0.52f;   // fringe alpha relative to the main pass (was 0.33), more visible RGB separation
    const float offs[3] = { -dx, dx, 0.0f };
    float cx0 = p0.x + (bw - content_w) * 0.5f, ty = p0.y + pad_y;
    float tx = cx0 + icon + gap;
    float prog = (float)age / 1500.0f; if (prog > 1.0f) prog = 1.0f;
    const int NB = 15;
    float bar_w = content_w + 24.0f * k, bxp = p0.x + (bw - bar_w) * 0.5f, byp = ty + th + row_gap;
    float seg = bar_w / NB, lit = prog * NB;
    for (int pass = 0; pass < 3; pass++) {
        float ox = offs[pass];
        float m = pass == 2 ? 1.0f : ca;
        ImU32 c_main = pass == 0 ? G(255, 60, 110, 240 * m) : pass == 1 ? G(40, 220, 255, 240 * m) : G(96, 255, 140, 245);
        ImU32 c_soft = pass == 0 ? G(255, 60, 110, 200 * m) : pass == 1 ? G(40, 220, 255, 200 * m) : G(120, 255, 150, 210);
        // coil icon
        ImVec2 ic(cx0 + icon * 0.5f + ox, ty + th * 0.5f);
        float ir = icon * 0.36f;
        dl->AddCircle(ic, ir, c_main, 28, 1.6f * k);
        dl->AddCircle(ic, ir * 0.55f, c_soft, 20, 1.2f * k);
        for (int i = 0; i < 8; i++) {
            float an = 6.2831853f * i / 8.0f;
            dl->AddLine(ImVec2(ic.x + cosf(an) * ir * 0.55f, ic.y + sinf(an) * ir * 0.55f), ImVec2(ic.x + cosf(an) * ir, ic.y + sinf(an) * ir), c_soft, 1.3f * k);
        }
        dl->AddLine(ImVec2(ic.x - ir * 0.5f, ic.y + ir), ImVec2(ic.x - ir * 0.9f, ic.y + ir * 1.45f), c_main, 1.3f * k);
        dl->AddLine(ImVec2(ic.x + ir * 0.5f, ic.y + ir), ImVec2(ic.x + ir * 0.9f, ic.y + ir * 1.45f), c_main, 1.3f * k);
        // title: soft dark shadow only on the main pass, then the coloured pass
        float px = tx + ox;
        for (const char* q = t; *q; q++) {
            char one[2] = { *q, 0 };
            if (pass == 2) dl->AddText(f, tfs, ImVec2(px + 1.2f * k, ty + 1.2f * k), G(0, 20, 6, 200), one);
            dl->AddText(f, tfs, ImVec2(px, ty), pass == 2 ? G(130, 255, 160, 255) : c_main, one);
            px += f->CalcTextSizeA(tfs, FLT_MAX, 0.0f, one).x + track;
        }
        // segmented bar
        for (int i = 0; i < NB; i++) {
            float f_i = lit - (float)i; if (f_i < 0.0f) f_i = 0.0f; if (f_i > 1.0f) f_i = 1.0f;
            ImVec2 q0(bxp + i * seg + 1.5f * k + ox, byp), q1(bxp + (i + 1) * seg - 1.5f * k + ox, byp + bar_h);
            dl->AddRectFilled(q0, q1, pass == 2 ? G(56, 255, 114, 45) : c_soft);
            if (f_i > 0.0f) dl->AddRectFilled(q0, ImVec2(q0.x + (q1.x - q0.x) * f_i, q1.y), pass == 2 ? G(90, 255, 135, 240) : c_main);
        }
    }
}

// sproutella: lightweight golden / marigold petals drifting gently over the F10 panel while the code stays typed.
void sproutella_petals() {
    ImGuiWindow* win = ImGui::GetCurrentWindow();
    ImDrawList* dl = win->DrawList;
    ImVec2 a = win->Pos, sz = win->Size;
    float t = (float)GetTickCount() / 1000.0f;
    float u = ImGui::GetFontSize() / 13.5f;
    dl->PushClipRect(ImVec2(a.x + 8.0f * u, a.y + win->TitleBarHeight), ImVec2(a.x + sz.x - 8.0f * u, a.y + sz.y - 8.0f * u), true);
    for (int i = 0; i < 18; i++) {
        float seed = (float)i * 12.9898f;
        float fx = fmodf(fabsf(sinf(seed) * 43758.5453f), 1.0f);
        float sp = 14.0f + 10.0f * fmodf(fabsf(cosf(seed) * 1234.5f), 1.0f);
        float y = fmodf(fx * sz.y + t * sp, sz.y + 20.0f) - 10.0f;
        float x = fx * sz.x + sinf(t * 0.8f + seed) * 14.0f * u;
        float rot = t * 0.9f + seed;
        float L = 5.0f * u, W = 2.6f * u;
        ImVec2 c(a.x + x, a.y + y);
        ImVec2 q[4] = { ImVec2(0, -L), ImVec2(W, 0), ImVec2(0, L), ImVec2(-W, 0) };
        for (int k = 0; k < 4; k++) { float px = q[k].x, py = q[k].y; q[k] = ImVec2(c.x + px * cosf(rot) - py * sinf(rot), c.y + px * sinf(rot) + py * cosf(rot)); }
        ImU32 col = (i % 3 == 0) ? IM_COL32(255, 196, 64, 120) : IM_COL32(232, 176, 82, 105);
        dl->AddQuadFilled(q[0], q[1], q[2], q[3], col);
    }
    dl->PopClipRect();
}

// meche / mercedes: gentle golden Art Deco stardust/embers drifting across the F10 panel while enabled.
void golden_embers() {
    ImGuiWindow* win = ImGui::GetCurrentWindow();
    ImDrawList* dl = win->DrawList;
    ImVec2 a = win->Pos, sz = win->Size;
    float t = (float)GetTickCount() / 1000.0f;
    float u = ImGui::GetFontSize() / 13.5f;
    dl->PushClipRect(ImVec2(a.x + 8.0f * u, a.y + win->TitleBarHeight), ImVec2(a.x + sz.x - 8.0f * u, a.y + sz.y - 8.0f * u), true);
    for (int i = 0; i < 24; i++) {
        float seed = (float)i * 19.3713f + 3.1f;
        float fx = fmodf(fabsf(sinf(seed) * 29713.5453f), 1.0f);
        float sp = 10.0f + 12.0f * fmodf(fabsf(cosf(seed) * 913.7f), 1.0f);
        float y = sz.y - fmodf(fx * sz.y + t * sp, sz.y + 16.0f) + 8.0f;
        float x = fx * sz.x + sinf(t * 0.65f + seed) * 10.0f * u;
        float pulse = 0.55f + 0.45f * sinf(t * 2.4f + seed);
        float r = (1.6f + (float)(i % 3) * 0.65f) * u;
        int al = (int)((65.0f + 75.0f * pulse) * g_frame_alpha);
        if (al > 200) al = 200;
        ImU32 col = (i % 3 == 0) ? IM_COL32(255, 224, 128, al) : IM_COL32(236, 184, 72, al);
        diamond(dl, ImVec2(a.x + x, a.y + y), r, col);
    }
    dl->PopClipRect();
}

int count_nul_list(const char* p, const char* end) {
    int n = 0;
    while (p < end && *p) { n++; p += strlen(p) + 1; }
    return n;
}
const char* nth_nul_list(const char* p, const char* end, int idx) {
    int n = 0;
    while (p < end && *p) { if (n == idx) return p; n++; p += strlen(p) + 1; }
    return "";
}

// secret card frame (gold accents of the current theme), drawn around the card content after it is laid out.
void secret_card_begin() {
    ImGui::Spacing();
    ImGui::GetWindowDrawList()->ChannelsSplit(2);
    ImGui::GetWindowDrawList()->ChannelsSetCurrent(1);   // content in front, card background behind
    ImGui::BeginGroup();
    ImGui::Indent(10.0f);
    ImGui::Spacing();
}
void secret_card_end(ImU32 border_override = 0, bool scythe_gleam = false) {
    ImGui::Spacing();
    ImGui::Unindent(10.0f);
    ImGui::EndGroup();
    ImVec2 mn = ImGui::GetItemRectMin(), mx = ImGui::GetItemRectMax();
    float pad = ImGui::GetStyle().WindowPadding.x;
    mn.x -= 4.0f; mx.x = ImGui::GetWindowPos().x + ImGui::GetWindowSize().x - pad + 4.0f;
    ImDrawList* dl = ImGui::GetWindowDrawList();
    dl->ChannelsSetCurrent(0);
    dl->AddRectFilled(mn, mx, col_a(g_pal.panel, 0.85f), 3.0f);
    ImU32 bcol = border_override ? border_override : col_a(g_pal.line, 0.95f);
    dl->AddRect(mn, mx, bcol, 3.0f, 0, 1.5f);
    dl->AddRect(ImVec2(mn.x + 3.0f, mn.y + 3.0f), ImVec2(mx.x - 3.0f, mx.y - 3.0f), border_override ? IM_COL32(72, 168, 255, 110) : col_a(g_pal.dim, 0.7f), 2.0f, 0, 1.0f);
    float r = 3.0f;
    ImU32 dcol = border_override ? border_override : col_a(g_pal.accent, 1.0f);
    diamond(dl, ImVec2((mn.x + mx.x) * 0.5f, mn.y), r, dcol);
    diamond(dl, ImVec2((mn.x + mx.x) * 0.5f, mx.y), r, dcol);
    dl->ChannelsMerge();
    if (scythe_gleam && g_scythe_t0 != 0) {
        DWORD age = GetTickCount() - g_scythe_t0;
        if (age < 650u) {
            float p = (float)age / 650.0f;
            float w = mx.x - mn.x, h = mx.y - mn.y;
            float sx = mn.x - h * 0.5f + p * (w + h * 1.4f);
            float bw = 22.0f;
            int al = (int)(165.0f * sinf(p * 3.1415926f));
            dl->PushClipRect(mn, mx, true);
            ImVec2 q[4] = {
                ImVec2(sx, mn.y),
                ImVec2(sx + bw, mn.y),
                ImVec2(sx + bw - h * 0.55f, mx.y),
                ImVec2(sx - h * 0.55f, mx.y)
            };
            dl->AddQuadFilled(q[0], q[1], q[2], q[3], IM_COL32(228, 238, 250, al));
            dl->PopClipRect();
        } else {
            g_scythe_t0 = 0;
        }
    }
    ImGui::Spacing();
}
void secret_title(const S::Tr& t) { text_centered(T(t), kGold, true, 1.18f); }
void secret_wrapped(const S::Tr& t) {
    ImGui::PushTextWrapPos(0.0f);
    ImGui::TextUnformatted(T(t));
    ImGui::PopTextWrapPos();
}
bool secret_button(const S::Tr& t) {
    float bw = ImGui::CalcTextSize(T(t), strstr(T(t), "##")).x + ImGui::GetStyle().FramePadding.x * 2.0f;
    float off = (ImGui::GetContentRegionAvail().x - bw) * 0.5f;
    if (off > 0.0f) ImGui::SetCursorPosX(ImGui::GetCursorPosX() + off);
    return ImGui::Button(T(t));
}

char g_osd_text[192] = "";
DWORD g_osd_t0 = 0;
int g_sec_prev = SEC_NONE;

void fmt_dur(unsigned sec, char* out, int cap) {
    unsigned h = sec / 3600u, m = (sec % 3600u) / 60u, sc = sec % 60u;
    if (h > 0u) snprintf(out, cap, "%uh %02um %02us", h, m, sc);
    else if (m > 0u) snprintf(out, cap, "%um %02us", m, sc);
    else snprintf(out, cap, "%us", sc);
}

void osd_show(const char* text) {
    if (!text || !text[0]) return;
    snprintf(g_osd_text, sizeof g_osd_text, "%s", text);
    g_osd_t0 = GetTickCount();
}

void osd_draw(int w) {
    if (!g_osd_text[0]) return;
    DWORD age = GetTickCount() - g_osd_t0;
    float a = age < 3500u ? 1.0f : (age < 4100u ? 1.0f - (float)(age - 3500u) / 600.0f : 0.0f);
    if (a <= 0.0f) { g_osd_text[0] = 0; return; }
    ImDrawList* dl = ImGui::GetForegroundDrawList();
    ImVec2 ts = ImGui::CalcTextSize(g_osd_text);
    float x0 = ((float)w - ts.x) * 0.5f, y0 = 18.0f;
    if (g_toast) y0 += ts.y + 18.0f;
    dl->AddRectFilled(ImVec2(x0 - 14.0f, y0 - 6.0f), ImVec2(x0 + ts.x + 14.0f, y0 + ts.y + 6.0f), col_a(g_pal.bg, 0.90f * a), 4.0f);
    dl->AddRect(ImVec2(x0 - 14.0f, y0 - 6.0f), ImVec2(x0 + ts.x + 14.0f, y0 + ts.y + 6.0f), col_a(g_pal.line, 0.90f * a), 4.0f);
    dl->AddText(ImVec2(x0, y0), col_a(g_pal.text, a), g_osd_text);
}

// the secret F10 Search codes, shown inside F10 while the code stays typed in Search Settings.
void secret_card(RetrOrbisOvl* s) {
    int code = secret_code();
    if (code != g_sec_prev) {
        if (code == SEC_PLAYTIME) {
            char sb[32], tb[32], ob[192];
            fmt_dur(s->playtime_session_sec, sb, sizeof sb);
            fmt_dur(s->playtime_total_sec, tb, sizeof tb);
            snprintf(ob, sizeof ob, T(S::SEC_PLAYTIME_OSD_FMT), sb, tb);
            osd_show(ob);
        }
        g_sec_prev = code;
    }
    if (code == SEC_NONE) return;
    if (code == SEC_DEEDS) g_deeds_unlocked = true;
    secret_card_begin();
    char buf[200];
    switch (code) {
    case SEC_RUBACAVA:
        secret_title(S::SECRET_TITLE);
        secret_wrapped(S::SECRET_NOTE);
        secret_wrapped(S::SECRET_QUIP);
        ImGui::Spacing();
        if (secret_button(S::SECRET_BUTTON)) __sync_lock_test_and_set(&g_dg_req, 1);
        break;
    case SEC_NUMBER9: {
        secret_title(S::SEC_N9_TITLE);
        text_centered(T(S::SEC_N9_LINE), g_pal.accent, false, 1.0f);
        int y, m, d; local_date(y, m, d);
        snprintf(buf, sizeof buf, T(S::SEC_N9_DATE_FMT), y, m, d);
        text_centered(buf, g_pal.text, false, 1.0f);
        snprintf(buf, sizeof buf, T(S::SEC_N9_VER_FMT), s->version ? s->version : "?");
        text_centered(buf, g_pal.text2, false, 1.0f);
        break;
    }
    case SEC_GLOTTIS:
        secret_title(S::SEC_GL_TITLE);
        secret_wrapped(S::SEC_GL_QUIP);
        ImGui::Spacing();
        if (secret_button(S::SEC_GL_BUTTON)) __sync_lock_test_and_set(&g_dg_req, 1);
        break;
    case SEC_SPROUTELLA:
        secret_title(S::SEC_SP_TITLE);
        secret_wrapped(S::SEC_SP_NOTE);
        break;
    case SEC_DEEDS:
        secret_title(S::SEC_DEEDS_TITLE);
        secret_wrapped(S::SEC_DEEDS_NOTE);
        break;
    case SEC_1998:
        secret_title(S::SEC_1998_TITLE);
        secret_wrapped(S::SEC_1998_NOTE);
        ImGui::Spacing();
        if (secret_button(s->demake_on ? S::SEC_1998_BUTTON_OFF : S::SEC_1998_BUTTON)) {
            s->demake_on = s->demake_on ? 0 : 1;
            osd_show(T(s->demake_on ? S::DEMAKE_OSD_ON : S::DEMAKE_OSD_OFF));
        }
        if (s->demake_on) text_centered(T(S::SEC_1998_ON), g_pal.accent, false, 1.0f);
        break;
    case SEC_PLAYTIME: {
        secret_title(S::SEC_PLAYTIME_TITLE);
        char sb[32], tb[32];
        fmt_dur(s->playtime_session_sec, sb, sizeof sb);
        fmt_dur(s->playtime_total_sec, tb, sizeof tb);
        snprintf(buf, sizeof buf, T(S::SEC_PLAYTIME_SESSION_FMT), sb);
        text_centered(buf, g_pal.text, false, 1.0f);
        snprintf(buf, sizeof buf, T(S::SEC_PLAYTIME_TOTAL_FMT), tb);
        text_centered(buf, g_pal.accent, false, 1.0f);
        snprintf(buf, sizeof buf, T(S::SEC_PLAYTIME_LAUNCHES_FMT), s->playtime_launches);
        text_centered(buf, g_pal.text2, false, 1.0f);
        break;
    }
    case SEC_RETRORBIS: {
        secret_title(S::SEC_RB_TITLE);
        DWORD ms = GetTickCount() - g_session_t0;
        unsigned sec = (unsigned)(ms / 1000);
        snprintf(buf, sizeof buf, T(S::SEC_RB_UPTIME_FMT), sec / 3600, (sec / 60) % 60, sec % 60);
        text_centered(buf, g_pal.text, false, 1.0f);
        snprintf(buf, sizeof buf, T(S::SEC_RB_ROOM_FMT), s->room[0] ? s->room : "-");
        text_centered(buf, g_pal.text, false, 1.0f);
        snprintf(buf, sizeof buf, T(S::SEC_RB_PRESETS_FMT), count_nul_list(s->preset_items, s->preset_items + sizeof(s->preset_items)));
        text_centered(buf, g_pal.text, false, 1.0f);
        const char* look = s->custom_active ? s->custom_last : (s->fx ? nth_nul_list(s->look_items, s->look_items + sizeof(s->look_items), s->fx->look) : "-");
        snprintf(buf, sizeof buf, T(S::SEC_RB_LOOK_FMT), look[0] ? look : "-");
        text_centered(buf, g_pal.text, false, 1.0f);
        int pi = s->ui_palette == 0 ? 0 : (s->ui_palette == 1 ? 1 : 2);
        snprintf(buf, sizeof buf, T(S::SEC_RB_THEME_FMT), T(S::PALETTE_NAMES[pi]));
        text_centered(buf, g_pal.text, false, 1.0f);
        break;
    }
    case SEC_CALAVERA:
        secret_title(S::SEC_CALAVERA_TITLE);
        secret_wrapped(S::SEC_CALAVERA_NOTE);
        ImGui::Spacing();
        if (secret_button(s->noir_on ? S::SEC_CALAVERA_BUTTON_OFF : S::SEC_CALAVERA_BUTTON)) {
            s->noir_on = s->noir_on ? 0 : 1;
            osd_show(T(s->noir_on ? S::NOIR_OSD_ON : S::NOIR_OSD_OFF));
        }
        if (s->noir_on) text_centered(T(S::SEC_CALAVERA_ON), g_pal.accent, false, 1.0f);
        break;
    case SEC_BLUECASKET:
        secret_title(S::SEC_BC_TITLE);
        secret_wrapped(S::SEC_BC_NOTE);
        ImGui::Spacing();
        ImGui::PushTextWrapPos(0.0f);
        ImGui::TextColored(ImVec4(0.56f, 0.80f, 1.00f, 1.0f), "\"%s\"", T(S::SEC_BC_VERSES[g_bc_verse % 5]));
        ImGui::PopTextWrapPos();
        ImGui::Spacing();
        if (secret_button(S::SEC_BC_BUTTON)) g_bc_verse = (g_bc_verse + 1) % 5;
        break;
    case SEC_BONEWAGON:
        secret_title(S::SEC_BW_TITLE);
        secret_wrapped(S::SEC_BW_NOTE);
        ImGui::Spacing();
        snprintf(buf, sizeof buf, T(S::SEC_BW_REVS_FMT), g_bw_revs);
        text_centered(buf, g_pal.accent, false, 1.0f);
        ImGui::Spacing();
        if (secret_button(S::SEC_BW_BUTTON)) {
            g_bw_revs++;
            __sync_lock_test_and_set(&g_dg_req, 1);
            osd_show(T(S::SEC_BW_OSD));
        }
        break;
    case SEC_MECHE:
        secret_title(S::SEC_MECHE_TITLE);
        secret_wrapped(S::SEC_MECHE_NOTE);
        ImGui::Spacing();
        if (secret_button(g_embers_on ? S::SEC_MECHE_BUTTON_OFF : S::SEC_MECHE_BUTTON)) g_embers_on = !g_embers_on;
        if (g_embers_on) text_centered(T(S::SEC_MECHE_ON), g_pal.accent, false, 1.0f);
        break;
    case SEC_SCYTHE:
        secret_title(S::SEC_SCYTHE_TITLE);
        secret_wrapped(S::SEC_SCYTHE_NOTE);
        ImGui::Spacing();
        snprintf(buf, sizeof buf, T(S::SEC_SCYTHE_ROOMS_FMT), g_visited_count);
        text_centered(buf, g_pal.accent, false, 1.0f);
        snprintf(buf, sizeof buf, T(S::SEC_SCYTHE_CUR_FMT), s->room[0] ? s->room : "-");
        text_centered(buf, g_pal.text, false, 1.0f);
        ImGui::Spacing();
        if (secret_button(S::SEC_SCYTHE_BUTTON)) g_scythe_t0 = GetTickCount();
        break;
    default: break;
    }
    if (code >= SEC_RUBACAVA && code <= SEC_SCYTHE) {
        ImGui::Spacing();
        ImGui::PushTextWrapPos(0.0f);
        ImGui::TextDisabled("%s", T(S::SEC_CLUES[code - 1]));
        ImGui::PopTextWrapPos();
    }
    secret_card_end(code == SEC_BLUECASKET ? IM_COL32(72, 168, 255, 235) : 0, code == SEC_SCYTHE);
}



}  // namespace

// Degauss OSD handshake with Rust (F4 key and the secret buttons)
extern "C" void retrorbis_ovl_degauss_note() { __sync_fetch_and_add(&g_dg_note, 1); }
extern "C" int retrorbis_ovl_degauss_take() { return (int)__sync_lock_test_and_set(&g_dg_req, 0); }
extern "C" int retrorbis_ovl_shutdown_take() { return (int)__sync_lock_test_and_set(&g_shutdown_req, 0); }
extern "C" int retrorbis_ovl_degauss_skip_on_take() { return (int)__sync_lock_test_and_set(&g_dg_skip_on, 0); }

extern "C" {
// 0 = ok, other = error (the caller logs it and does not retry)
int retrorbis_ovl_init(RetrOrbisLogFn logfn) {
    g_log = logfn;
    char why[160] = {0};
    if (!setup(why, sizeof(why))) { say(why); return 1; }
    IMGUI_CHECKVERSION();
    ImGui::CreateContext();
    ImGuiIO& io = ImGui::GetIO();
    io.IniFilename = nullptr;
    io.LogFilename = nullptr;
    io.ConfigFlags |= ImGuiConfigFlags_NavEnableKeyboard;
    io.MouseDrawCursor = true;
    ImGui::StyleColorsDark();
    ImGui::GetStyle().FontScaleMain = 1.5f * 0.69f;   // Initial scale; updated every frame from ui_scale
    ImGui::GetStyle().WindowRounding = 4.0f;
    style_once();   // spacing, rounding, borders; colours as from apply_theme every frame
    {   // embedded OFL fonts (no file functions in this build): Inter for text and controls, Cinzel for titles
        ImFontConfig fb; fb.FontDataOwnedByAtlas = false; fb.PixelSnapH = true; fb.OversampleH = 3; fb.OversampleV = 2;
        g_fb = io.Fonts->AddFontFromMemoryTTF((void*)retrorbis_font_inter_data, (int)retrorbis_font_inter_size, 14.0f, &fb);
        ImFontConfig ft; ft.FontDataOwnedByAtlas = false; ft.PixelSnapH = true; ft.OversampleH = 3; ft.OversampleV = 2;
        g_ft = io.Fonts->AddFontFromMemoryTTF((void*)retrorbis_font_cinzel_data, (int)retrorbis_font_cinzel_size, 14.0f, &ft);
        bool ok = g_fb && g_ft;
        if (g_fb) io.FontDefault = g_fb; else g_fb = io.Fonts->AddFontDefault();
        if (!g_ft) g_ft = g_fb;
        say(ok ? "fonts: Inter (text) and Cinzel (titles) embedded, SIL OFL 1.1" : "fonts: embedded fonts failed, built-in font used");
    }
    if (!ImGui_ImplOpenGL3_Init("#version 330 core")) { say("ImGui_ImplOpenGL3_Init failed"); ImGui::DestroyContext(); return 2; }
    {   // texture functions for the RetrOrbis banner (optional: without them the code-drawn logo stays)
        HMODULE gl = GetModuleHandleA("opengl32.dll");
        bool ok = gl && res(f_gentex, gl, "glGenTextures") && res(f_bindtex, gl, "glBindTexture") && res(f_texp, gl, "glTexParameteri") &&
                  res(f_teximg, gl, "glTexImage2D") && res(f_istex, gl, "glIsTexture");
        if (!ok) { f_gentex = 0; say("logo: GL texture functions not found, code-drawn logo used"); }
    }
    g_old_proc = (WNDPROC)f_swl(g_hwnd, GWL_WNDPROC, (LONG)ovl_wndproc);
    if (!g_old_proc) { say("WndProc subclass failed"); ImGui_ImplOpenGL3_Shutdown(); ImGui::DestroyContext(); return 3; }
    return 0;
}

// Called every frame from swap_hook; returns 0 on success. Saves and restores OpenGL state.
int retrorbis_ovl_frame(RetrOrbisOvl* s, RetrOrbisLogFn logfn) {
    g_toggle_vk = s->key_vk;
    g_lang = s->ui_lang == 1 ? 1 : 0;   // UI language from Rust (toml / last F10 choice)
    lang_load_all(logfn);   // external language files, read once
    if (!g_dbg_loaded) { g_dbg_open = s->debug_open != 0; g_dbg_loaded = true; }
    // Open/close toggle via falling-edge key polling when the game window is in the foreground.
    if (!g_init_tried) {
        if (!f_gaks) {
            HMODULE u = LoadLibraryA("user32.dll");
            if (u) { res(f_gaks, u, "GetAsyncKeyState"); res(f_gfw, u, "GetForegroundWindow"); res(f_wfdc, u, "WindowFromDC"); }
            if (u) { res(f_gcr, u, "GetClientRect"); }
        }
        if (!f_gaks) return 0;
    }
    bool typing_prev = g_visible && g_ok && ImGui::GetIO().WantTextInput;
    bool down = s->key_vk != 0 && (f_gaks(s->key_vk) & 0x8000) != 0;
    bool edge = down && !g_key_prev;
    g_key_prev = down;
    if (__sync_lock_test_and_set(&g_hud_toggle_req, 0)) {
        g_visible = !g_visible;
        g_swallow = g_visible ? 1 : 0;
    }
    if (edge && !typing_prev) {
        bool fg = true;
        if (g_hwnd && f_gfw) fg = (f_gfw() == g_hwnd);
        if (fg || !g_hwnd) { g_visible = !g_visible; g_swallow = g_visible ? 1 : 0; }
    }
    s->visible = g_visible ? 1 : 0;
    if (!g_visible) s->want_text_input = 0;
    g_welcome = s->welcome_show ? 1 : 0;
    if (!g_welcome) g_want_mouse = 0;
    bool fps_on = s->fps_counter != 0;   // FPS counter also with F10 closed
    bool osd_on = g_dg_osd_on || g_dg_note != g_dg_seen || g_osd_text[0] != 0;   // OSDs also with F10 closed
    bool hud_on = s->ui_hud_button != 0 && s->movie_playing == 0 && !g_welcome;   // top-right pre-CRT HUD button
    if (!hud_on) { g_hud_active = 0; g_hud_down = 0; g_hud_hover = 0; }
    if (!g_visible && !g_welcome && !fps_on && !osd_on && !hud_on) return 0;
    if (!g_init_tried) {
        g_init_tried = true;
        g_log = logfn;
        int r = retrorbis_ovl_init(logfn);
        if (r != 0) { g_ok = false; g_visible = false; g_swallow = 0; g_welcome = 0; s->visible = 0; return r; }
        g_ok = true;
        say("Dear ImGui initialised");   // ovl_log already adds "overlay: "
    }
    if (!g_ok) return 0;
    RECT rc;
    if (!f_gcr(g_hwnd, &rc)) return 0;
    int w = rc.right - rc.left, h = rc.bottom - rc.top;
    if (w < 16 || h < 16) return 0;

    // ---- saves the state GL that the backend not saves
    Saved v; memset(&v, 0, sizeof(v));
    f_gi(0x8CA6, &v.fbo_d); f_gi(0x8CAA, &v.fbo_r); f_gi(0x88EF, &v.ubuf);
    f_gi(0x0CF2, &v.rowlen); f_gi(0x0CF4, &v.skip_px); f_gi(0x0CF3, &v.skip_rows); f_gi(0x0CF5, &v.align);
    f_gi(0x0C01, &v.drawbuf);
    f_gb(0x0C23, v.cmask); f_gb(0x0B72, &v.dmask); v.srgb = f_ie(0x8DB9);
    f_bfb(0x8D40, 0);          // GL_FRAMEBUFFER = backbuffer
    f_bb(0x88EC, 0);           // GL_PIXEL_UNPACK_BUFFER = 0
    f_cm(1, 1, 1, 1); f_dm(1); f_di(0x8DB9);
    f_ps(0x0CF2, 0); f_ps(0x0CF4, 0); f_ps(0x0CF3, 0); f_ps(0x0CF5, 4);
    f_db(0x0405);              // GL_BACK

    ImGuiIO& io = ImGui::GetIO();
    io.DisplaySize = ImVec2((float)w, (float)h);
    io.DeltaTime = 1.0f / 60.0f;
    feed_events();
    ImGui_ImplOpenGL3_NewFrame();
    ImGui::NewFrame();
    apply_theme(s->ui_palette);   // palette before anything is drawn (toast, FPS counter, windows)
#if RETRORBIS_DEV_TOOLS
    // secret toggle of Debug Mode: Ctrl+Shift+D, only while F10 is open, not while a text field has focus.
    // Keys are read by polling; with F10 open the window procedure already keeps all key presses away from the game.
    {
        bool combo = g_visible && (f_gaks(0x11) & 0x8000) && (f_gaks(0x10) & 0x8000) && (f_gaks('D') & 0x8000);
        bool fire = combo && !g_dbgkey_prev;
        g_dbgkey_prev = combo;
        if (fire && g_ok && !ImGui::GetIO().WantTextInput) s->req_debug_toggle = 1;
    }
#endif
    if (g_dbg_tools_seen < 0) g_dbg_tools_seen = s->debug_tools;
    else if (s->debug_tools != g_dbg_tools_seen) {   // Rust applied the toggle: show the toast
        g_dbg_tools_seen = s->debug_tools;
        g_toast = s->debug_tools ? 1 : 2;
        g_toast_t0 = GetTickCount();
    }
    // the welcome box draws the overlay cursor too, like F10 (was: game cursor only while only the welcome was shown).
    // The game hides the system cursor and draws its own sprite, so there is no double cursor (same as F10).
    io.MouseDrawCursor = g_visible || g_welcome;
    // FPS counter at the top right, drawn here (swap after fx/CRT/glass and the F12 dissolve: it is not curved)
    if (fps_on && s->fps_ms > 0.0f) {
        char fb[48];
        snprintf(fb, sizeof(fb), "%.0f fps | %.1f ms", s->fps_value, s->fps_ms);
        ImDrawList* dl = ImGui::GetForegroundDrawList();
        ImVec2 ts = ImGui::CalcTextSize(fb);
        float pad = 6.0f, x1 = (float)w - pad - 8.0f, y0 = pad;
        ImVec2 a(x1 - ts.x - 6.0f, y0), b(x1 + 6.0f, y0 + ts.y + 4.0f);
        dl->AddRectFilled(a, b, IM_COL32(0, 0, 0, 140), 3.0f);
        dl->AddText(ImVec2(x1 - ts.x, y0 + 2.0f), IM_COL32(235, 235, 220, 235), fb);
    }
    if (g_toast) {   // toast top centre, same timing as "Saved" (1.5 s + 0.5 s fade)
        DWORD age = GetTickCount() - g_toast_t0;
        float a = age < 1500 ? 1.0f : (age < 2000 ? 1.0f - (float)(age - 1500) / 500.0f : 0.0f);
        if (a <= 0.0f) g_toast = 0;
        else {
            const char* tt = T(g_toast == 1 ? S::DEBUG_MODE_ON : S::DEBUG_MODE_OFF);
            ImDrawList* dl = ImGui::GetForegroundDrawList();
            ImVec2 ts = ImGui::CalcTextSize(tt);
            float x0 = ((float)w - ts.x) * 0.5f, y0 = 14.0f;
            dl->AddRectFilled(ImVec2(x0 - 12.0f, y0 - 5.0f), ImVec2(x0 + ts.x + 12.0f, y0 + ts.y + 5.0f), col_a(g_pal.bg, 0.86f * a), 4.0f);
            dl->AddRect(ImVec2(x0 - 12.0f, y0 - 5.0f), ImVec2(x0 + ts.x + 12.0f, y0 + ts.y + 5.0f), col_a(g_pal.line, 0.86f * a), 4.0f);
            dl->AddText(ImVec2(x0, y0), col_a(g_pal.text, a), tt);
        }
    }
    {
        float us = s->ui_scale; if (!(us >= 0.6f)) us = 0.6f; if (us > 1.5f) us = 1.5f;
        ImGui::GetStyle().FontScaleMain = 1.5f * us;      // text scale, immediate
        s->ui_scale = us;
    }
    bool b;
    apply_theme(s->ui_palette);   // palette from Rust (toml ui_palette / last F10 choice)
    if (g_session_t0 == 0) g_session_t0 = GetTickCount();
    degauss_osd_draw(w);   // Degauss OSD
    osd_draw(w);       // playtime & 1998 Demake OSD
    // top-right pre-CRT clickable RetrOrbis logo icon button (auto-hidden during movies and Welcome)
    if (hud_on) {
        // icon is rendered pre-CRT via retrorbis_wide_hud_icon (pure transparent emblem, resolution-independent 4:3 anchor).
        // Overlay only handles click-to-close while the panel is open and the hover tooltip with the active overlay key.
        ImDrawList* dl = ImGui::GetForegroundDrawList();
        ImVec2 mp = ImGui::GetIO().MousePos;
        bool hov = g_visible ? in_hud_btn((int)mp.x, (int)mp.y) : (g_hud_hover != 0);
        if (g_visible) g_hud_hover = hov ? 1 : 0;
        if (g_visible && hov && ImGui::IsMouseClicked(0)) {
            g_visible = false;
            g_swallow = 0;
            s->visible = 0;
        }
        if (hov) {
            const char* tip = (s->key_overlay[0] && strcmp(s->key_overlay, "Off") != 0 && _stricmp(s->key_overlay, "none") != 0) ? s->key_overlay : "RetrOrbis";
            ImVec2 ts = ImGui::CalcTextSize(tip);
            float tpx = 7.0f, tpy = 2.5f;
            float tw = ts.x + tpx * 2.0f, th = ts.y + tpy * 2.0f;
            float tx0 = ((float)g_hud_rect[0] + (float)g_hud_rect[2] - tw) * 0.5f;
            if (tx0 + tw > (float)w - 8.0f) tx0 = (float)w - 8.0f - tw;
            if (tx0 < 8.0f) tx0 = 8.0f;
            float ty0 = (float)g_hud_rect[3] + 6.0f;
            ImVec2 ta(tx0, ty0), tb(tx0 + tw, ty0 + th);
            dl->AddRectFilled(ta, tb, col_a(g_pal.bg, 0.90f), 4.0f);
            dl->AddRect(ta, tb, col_a(g_pal.accent, 0.80f), 4.0f, 0, 1.0f);
            dl->AddText(ImVec2(ta.x + tpx, ta.y + tpy), col_a(g_pal.accent, 1.0f), tip);
        }
    } else {
        g_hud_active = 0;
    }
    // "Deeds of the Dead" rolled once per open (welcome / F10), never per frame
    {
        int yy, mm, dd; local_date(yy, mm, dd);
        bool wv = g_welcome != 0;
        if (wv && !g_wel_prev) g_wel_deeds = deeds_variant(mm, dd, egg_roll());
        g_wel_prev = wv;
        bool fv = g_visible;
        track_visited_room(s->room);
        if (fv && !g_f10_prev) g_f10_deeds = deeds_variant(mm, dd, egg_roll());
        if (fv && !g_f10_prev) { int next_clue = (int)(egg_roll() % 13u); if (next_clue == g_f10_clue) next_clue = (g_f10_clue + 1) % 13; g_f10_clue = next_clue; }
        g_f10_prev = fv;
        if (mm == 11 && dd == 2) { g_wel_deeds = true; g_f10_deeds = true; }
        if (g_quip < 0) g_quip = (int)((GetTickCount() / 7u + egg_roll()) % 8u);
    }
    // ---------------- Welcome box: centred on the 16:9 output; : no timer, it stays until Close, Open Panel or F10
    // landscape box (wider and shorter), keys in two balanced columns, Art Deco frame.
    if (g_welcome) {
        float us = s->ui_scale; if (!(us >= 0.6f)) us = 0.6f; if (us > 1.5f) us = 1.5f;
        float ww = 720.0f * us / 0.69f;
        if (ww > (float)w - 40.0f) ww = (float)w - 40.0f;
        if (ww < 420.0f) ww = 420.0f;
        ImGui::SetNextWindowPos(ImVec2(w * 0.5f, h * 0.5f), ImGuiCond_Always, ImVec2(0.5f, 0.5f));
        ImGui::SetNextWindowSizeConstraints(ImVec2(ww, 0.0f), ImVec2(ww, (float)h - 20.0f));
        if (g_pal_idx != 2) ImGui::SetNextWindowBgAlpha(0.97f);   // Royale: keep WindowBg fully transparent (BgAlpha would turn it black)
        g_frame_alpha = 1.0f;
        g_bg_alpha = 0.97f;
        bool wpad = deco_pad_push();
        bool wtpad = title_pad_push();   // breathing room between the title and the top gold line
        int wst = royale_style_push();   // Royale style
        ImGui::Begin("###retrorbis_welcome", nullptr, ImGuiWindowFlags_AlwaysAutoResize | ImGuiWindowFlags_NoMove | ImGuiWindowFlags_NoCollapse | ImGuiWindowFlags_NoSavedSettings);   // title drawn below
        if (wtpad) ImGui::PopStyleVar();
        if (wpad) ImGui::PopStyleVar();
        royale_background();   // silhouette + title band first, so the title text stays on top
        draw_title_bar(T((g_wel_deeds || g_deeds_unlocked) ? S::DEEDS_WELCOME : S::WIN_WELCOME));
        // the RetrOrbis logo (drawn with ImDrawList, no image files) above the title.
        if (!draw_banner(420.0f)) draw_logo(true);   // official banner, code-drawn logo as a fallback
        text_centered(T(S::WEL_TITLE), kGold, true, 1.35f);
        char vb[160];
        snprintf(vb, sizeof vb, T(S::WEL_VERSION_FMT), s->version ? s->version : "?", s->build_date ? s->build_date : "?");
        text_centered(vb, g_pal.text2, false, 1.0f);
        text_centered(T(S::WEL_BODY), g_pal.text, false, 1.0f);
        // rotating welcome line as a featured epigraph: 1.12x body size, framed by two hairline + diamond dividers
        ImGui::Spacing();
        ImGui::Separator();
        royale_divider_mark();
        ImGui::Spacing();
        ImGui::PushFont(NULL, ImGui::GetFontSize() * 1.12f);
        text_centered(T(S::WEL_QUIPS[g_quip < 0 ? 0 : g_quip]), g_pal.accent, false, 1.0f);   // rotating welcome line
        ImGui::PopFont();
        ImGui::Spacing();
        ImGui::Separator();
        royale_divider_mark();
        // keys in a fixed order: F10 (panel) first, then the other hotkeys in ascending F-key order.
        // two balanced side-by-side columns: left Panel (F10) + Display (F4 F5 F6 F7), right Display (F9 F11) + Tools (F8 F12).
        title_push(1.12f);
        ImGui::TextColored(kGold, "%s", T(S::WEL_KEYS_TITLE));
        title_pop();
        auto row = [](const char* key, const S::Tr& action) {
            ImGui::TableNextRow();
            ImGui::TableNextColumn();
            ImGui::TextColored(g_pal.accent, "%s", key);
            ImGui::TableNextColumn();
            ImGui::TextUnformatted(T(action));
        };
        auto head = [](const S::Tr& hd) {
            ImGui::TableNextRow();
            ImGui::TableNextColumn();
            ImGui::TextDisabled("%s", T(hd));
            ImGui::TableNextColumn();
        };
        auto kstr = [](const char* k, const char* def) -> const char* { return (k && k[0]) ? k : def; };
        if (ImGui::BeginTable("##retrorbis_wel_cols", 2, ImGuiTableFlags_SizingStretchSame | ImGuiTableFlags_NoSavedSettings | ImGuiTableFlags_BordersInnerV)) {
            ImGui::TableNextRow();
            ImGui::TableNextColumn();
            if (ImGui::BeginTable("##retrorbis_wel_keys_l", 2, ImGuiTableFlags_SizingFixedFit | ImGuiTableFlags_NoSavedSettings)) {
                head(S::WEL_GRP_PANEL);
                row(kstr(s->key_overlay, "F10"), S::WEL_A_PANEL);
                head(S::WEL_GRP_DISPLAY);
                row(kstr(s->key_degauss, "F4"), S::WEL_A_DEGAUSS);
                row(kstr(s->key_crt, "F5"), S::WEL_A_CRT);
                row(kstr(s->key_scene_all, "F6"), S::WEL_A_SCENE);
                row(kstr(s->key_scene, "F7"), S::WEL_A_REFLECT);
                ImGui::EndTable();
            }
            ImGui::TableNextColumn();
            if (ImGui::BeginTable("##retrorbis_wel_keys_r", 2, ImGuiTableFlags_SizingFixedFit | ImGuiTableFlags_NoSavedSettings)) {
                head(S::WEL_GRP_DISPLAY);
                row(kstr(s->key_wide, "F9"), S::WEL_A_WIDE);
                row(kstr(s->key_ab, "F11"), S::WEL_A_AB);
                head(S::WEL_GRP_TOOLS);
                row(kstr(s->key_screenshot, "F8"), S::WEL_A_SHOT);
                row(kstr(s->key_master, "F12"), S::WEL_A_MASTER);
                ImGui::EndTable();
            }
            ImGui::EndTable();
        }
        ImGui::Spacing();
        text_centered(T(S::WEL_SAVE_HINT), g_pal.text2, false, 1.0f);
        ImGui::Separator();
        royale_divider_mark();
        draw_centered_wrapped_dim(T(S::CREDITS_DISCLAIMER), 1.0f);   // unofficial-mod disclaimer
        ImGui::Separator();
        // buttons in order Close, Open Panel (<key>), Do Not Show Again (the last one closes and turns the welcome off at startup): centred
        char open_lbl[96];
        {
            const char* raw_open = T(S::WEL_OPEN_PANEL);
            const char* paren = strstr(raw_open, " (");
            int base_len = paren ? (int)(paren - raw_open) : (int)strlen(raw_open);
            const char* ovl_k = kstr(s->key_overlay, "F10");
            if (strcmp(ovl_k, "Off") == 0) {
                snprintf(open_lbl, sizeof open_lbl, "%.*s", base_len, raw_open);
            } else {
                snprintf(open_lbl, sizeof open_lbl, "%.*s (%s)", base_len, raw_open, ovl_k);
            }
            ImGuiStyle& st = ImGui::GetStyle();
            float bw = ImGui::CalcTextSize(T(S::WEL_CLOSE)).x + ImGui::CalcTextSize(open_lbl).x + ImGui::CalcTextSize(T(S::WEL_NEVER)).x + st.FramePadding.x * 6.0f + st.ItemSpacing.x * 2.0f;
            float off = (ImGui::GetContentRegionAvail().x - bw) * 0.5f;
            if (off > 0.0f) ImGui::SetCursorPosX(ImGui::GetCursorPosX() + off);
        }
        bool close = false;
        if (ImGui::Button(T(S::WEL_CLOSE))) close = true;
        ImGui::SameLine();
        if (ImGui::Button(open_lbl)) { close = true; g_visible = true; g_swallow = 1; }
        ImGui::SameLine();
        if (ImGui::Button(T(S::WEL_NEVER))) { close = true; g_wel_never = true; }
        if (g_visible) close = true;          // F10 open: the panel takes the place of the welcome
        if (close) { s->welcome_close = 1; s->welcome_never = g_wel_never ? 1 : 0; g_welcome = 0; }
        deco_frame();
        ImGui::End();
        royale_style_pop(wst);
    }
    if (g_visible) {
    // ---------------- F10 panel: top bar, then collapsible categories. Top left, draggable; position kept for the session (no ini file).
    // 5 sections (Looks & Presets, Graphic Settings, Input, Interface & Language, Credits) + hidden Debug; opacity from ui_opacity.
    ImGui::SetNextWindowPos(ImVec2(20, 20), ImGuiCond_FirstUseEver);
    ImGui::SetNextWindowSize(ImVec2(w < 900 ? (float)w - 40.0f : 760.0f, 0), ImGuiCond_FirstUseEver);
    {
        float op = s->ui_opacity; if (!(op >= 0.4f)) op = 0.4f; if (op > 1.0f) op = 1.0f;
        s->ui_opacity = op;
        if (g_pal_idx != 2) ImGui::SetNextWindowBgAlpha(op);   // Royale: keep WindowBg fully transparent (BgAlpha would turn it black)
        g_frame_alpha = 0.55f + 0.45f * op;   // frame, corner ornaments and banner follow the panel opacity
        g_bg_alpha = op;
    }
    bool pad = deco_pad_push();
    bool tpad = title_pad_push();
    int pst = royale_style_push();   // Royale style
    ImGui::Begin("###retrorbis_panel", nullptr, ImGuiWindowFlags_AlwaysAutoResize | (g_pal_idx >= 1 ? ImGuiWindowFlags_NoCollapse : 0));   // title drawn below
    if (tpad) ImGui::PopStyleVar();
    if (pad) ImGui::PopStyleVar();
    royale_background();   // silhouette + title band first, so the title text stays on top
    draw_title_bar(T((g_f10_deeds || g_deeds_unlocked) ? S::DEEDS_PANEL : S::WIN_PANEL));
    {   // natural width of the F10 window. The window is auto-resized; its width at Begin is the fit of the previous
        // frame. When the font size changes (Text Size applied on release) the natural width is scaled with the font, so the
        // right-aligned Search below is placed against the NEW natural width and never against a window that is still wide.
        float fnow = ImGui::GetFontSize(), wnow = ImGui::GetWindowSize().x;
        if (g_f10_nat_w <= 0.0f || g_f10_nat_font <= 0.0f) { g_f10_nat_w = wnow; g_f10_nat_font = fnow; }
        else if (fabsf(fnow - g_f10_nat_font) > 0.01f) { g_f10_nat_w *= fnow / g_f10_nat_font; g_f10_nat_font = fnow; }
        else g_f10_nat_w = wnow;
        if (g_f10_nat_w > (float)w - 8.0f) g_f10_nat_w = (float)w - 8.0f;
    }
    if (!draw_banner(300.0f)) draw_logo(false);   // official RetrOrbis banner (Lockup C); the code-drawn logo only as a fallback
    {   // Master of the whole mod, same switch as the F12 key
        bool mb = s->master_on != 0;
        char ml[200];
        snprintf(ml, sizeof ml, T(S::MASTER_FMT), (s->master_key_vk >= 0x70 && s->master_key_vk <= 0x87) ? s->master_key_vk - 0x6F : 0);
        if (toggle_raw(ml, &mb)) s->master_on = mb ? 1 : 0;
        if (!mb) ImGui::TextDisabled("%s", T(S::MASTER_OFF_NOTE));
    }
    // ---- top quick bar. Row 1: Language dropdown, Theme dropdown, Search Settings... at the right end (fills the row).
    // Row 2: Panel Opacity, FPS Counter, Text Size, always at hand. The Look/Preset dropdown of the top bar is gone:
    // Looks & Presets is the first section right below (open by default). Same values as Interface & Language (kept there too).
    ImGui::Text(T(S::VERSION_FMT), s->version ? s->version : "?");
    {
        float fs = ImGui::GetFontSize();
        // Row 1
        ImGui::AlignTextToFramePadding();
        ImGui::TextUnformatted(T(S::LANG_LABEL));
        ImGui::SameLine();
        {
            const char* ln[2] = { "English", "Italiano" };
            int lg = g_lang == 1 ? 1 : 0;
            float lw = fmaxf(ImGui::CalcTextSize(ln[0]).x, ImGui::CalcTextSize(ln[1]).x) + ImGui::GetFrameHeight() + ImGui::GetStyle().FramePadding.x * 2.0f + fs * 1.0f;
            ImGui::SetNextItemWidth(fmaxf(fs * 7.2f, lw));
            if (ImGui::Combo("##retrorbis_lang_top", &lg, ln, 2)) g_lang = lg;
        }
        ImGui::SameLine(0.0f, fs * 1.2f);
        ImGui::AlignTextToFramePadding();
        ImGui::TextUnformatted(T(S::QB_THEME));
        ImGui::SameLine();
        {
            const char* pn[3] = { T(S::PALETTE_NAMES[0]), T(S::PALETTE_NAMES[1]), T(S::PALETTE_NAMES[2]) };   // + Calavera Café Royale
            int pi = s->ui_palette == 0 ? 0 : (s->ui_palette == 1 ? 1 : 2);
            // width from the longest theme name + arrow + frame padding (fs * 7.0 truncated "Calavera Cafe")
            // longest of the 3 names ("Calavera Café Royale")
            float pw = fmaxf(ImGui::CalcTextSize(pn[0]).x, fmaxf(ImGui::CalcTextSize(pn[1]).x, ImGui::CalcTextSize(pn[2]).x)) + ImGui::GetFrameHeight() + fs * 1.2f;
            ImGui::SetNextItemWidth(fmaxf(fs * 9.0f, pw));
            if (ImGui::Combo("##retrorbis_pal_top", &pi, pn, 3)) s->ui_palette = pi;
        }
        ImGui::SameLine(0.0f, fs * 1.2f);
        {   // compact Search Settings (fs * 14, about 190 px), right-aligned at the end of row 1
            float sw = fs * 14.0f, av = ImGui::GetContentRegionAvail().x;
            // align to the right edge of the natural content width (window padding on the right), so the Search box
            // does not keep a too-wide window wide (right edge = current cursor + available width when the window is natural)
            float pad_r = ImGui::GetStyle().WindowPadding.x;
            float nat_right = g_f10_nat_w - pad_r;                       // local x of the natural right content edge
            float cur_right = ImGui::GetCursorPosX() + av;               // local x of the current right content edge
            float edge = fminf(nat_right, cur_right);
            float shift = edge - (sw + fs * 1.15f) - ImGui::GetCursorPosX();
            if (shift > 0.0f) ImGui::SetCursorPosX(ImGui::GetCursorPosX() + shift);
            ImGui::SetNextItemWidth(sw);
        }
        ImGui::InputTextWithHint("##retrorbis_search", T(S::SEARCH_HINT), g_search, sizeof(g_search));
        ImGui::SameLine(0.0f, fs * 0.35f);
        ImGui::TextDisabled("?");
        if (ImGui::IsItemHovered()) {
            ImGui::BeginTooltip();
            ImGui::TextUnformatted(T(S::SEARCH_CLUE_TIP));
            ImGui::EndTooltip();
        }
        // Row 2
        ImGui::AlignTextToFramePadding();
        ImGui::TextUnformatted(T(S::QB_OPACITY));
        ImGui::SameLine();
        {
            int pct = (int)(s->ui_opacity * 100.0f + 0.5f);
            ImGui::SetNextItemWidth(fs * 6.0f);
            if (ImGui::SliderInt("##retrorbis_opacity_top", &pct, 40, 100, "%d%%")) s->ui_opacity = (float)pct / 100.0f;
        }
        ImGui::SameLine(0.0f, fs * 1.2f);
        {
            bool fo = s->fps_counter != 0;
            if (toggle_raw(T(S::QB_FPS), &fo)) s->fps_counter = fo ? 1 : 0;
        }
        ImGui::SameLine(0.0f, fs * 1.2f);
        ImGui::AlignTextToFramePadding();
        ImGui::TextUnformatted(T(S::QB_TEXT_SIZE));
        ImGui::SameLine();
        {
            // wider slider; the value is applied on release, so the text (and this row) never resizes under the mouse
            float us = s->ui_scale; if (!(us >= 0.6f)) us = 0.6f; if (us > 1.5f) us = 1.5f;
            if (!g_scale_drag) g_scale_pending = us;
            ImGui::SetNextItemWidth(fs * 13.0f);
            ImGui::SliderFloat("##retrorbis_scale_top", &g_scale_pending, 0.6f, 1.5f, "%.2f");
            g_scale_drag = ImGui::IsItemActive();
            if (ImGui::IsItemDeactivatedAfterEdit()) s->ui_scale = g_scale_pending;
        }
    }
    search_begin_frame();
    ImGui::Separator();
    RetrOrbisWide* wd = s->wide;
    // ---- 1. Looks & Presets: built-in Looks, Custom, user presets and every preset-saved setting (moved here, not copied)
    if (cat_begin(0, S::CAT_LOOKS)) {
        cat_desc(S::DESC_LOOKS);
        F::TextDisabled("%s", T(S::FX_LOOK_HINT));
        if (s->fx_dead) F::TextColored(ImVec4(1, 0.4f, 0.4f, 1), "%s", T(S::FX_DEAD));
        if (s->fx) {   // built-in Look list, same value as the Look selector at the top (both ways): + Custom
            RetrOrbisFx* f = s->fx;
            F::TextColored(kGold, "%s", T(S::LOOKS_LIST_TITLE));
            const char* it = s->look_items; int li = 0;
            while (it < s->look_items + sizeof(s->look_items) && *it && li < 16) {
                if (li) F::SameLine();
                char lb[96]; snprintf(lb, sizeof lb, "%s##retrorbis_look%d", it, li);
                if (F::RadioButton(lb, !s->custom_active && f->look == li)) { f->look = li; s->req_look = 1; }
                it += strlen(it) + 1; li++;
            }
            {
                bool has = s->custom_last[0] != 0;
                char lb[96]; snprintf(lb, sizeof lb, "%s##retrorbis_look_custom", T(S::LOOK_CUSTOM));
                F::SameLine();
                if (!has) ImGui::BeginDisabled();
                if (F::RadioButton(lb, s->custom_active != 0) && has) { s->preset_req = 2; snprintf(s->preset_name, sizeof s->preset_name, "%s", s->custom_last); g_del_armed = -1; }
                if (!has) ImGui::EndDisabled();
                if (has) F::TextDisabled(T(S::LOOK_CUSTOM_LAST_FMT), s->custom_last);
                else F::TextDisabled("%s", T(S::LOOK_CUSTOM_NONE));
            }
            if (s->demake_on) {
                bool dm = s->demake_on != 0;
                if (F::Toggle(T(S::DEMAKE_TOGGLE), &dm)) {
                    s->demake_on = dm ? 1 : 0;
                    osd_show(T(s->demake_on ? S::DEMAKE_OSD_ON : S::DEMAKE_OSD_OFF));
                }
            }
            if (s->noir_on) {
                bool nr = s->noir_on != 0;
                if (F::Toggle(T(S::NOIR_TOGGLE), &nr)) {
                    s->noir_on = nr ? 1 : 0;
                    osd_show(T(s->noir_on ? S::NOIR_OSD_ON : S::NOIR_OSD_OFF));
                }
            }
            if (F::Button(T(S::PRESET_RESET))) { s->req_look = 1; s->preset_req = 4; }
            F::TextDisabled("   %s", T(S::PRESET_RESET_HINT));
        }
        F::Separator();
        // user presets, one file per preset (Rust reads/writes the files)
        F::TextColored(kGold, "%s", T(S::PRESETS_TITLE));
        F::TextDisabled("%s", T(S::PRESETS_HINT));
        bool name_ok = preset_name_ok(g_pname);
        if (show(T(S::PRESET_NAME_HINT)) || show(T(S::PRESET_SAVE))) {
            ImGui::SetNextItemWidth(ImGui::GetFontSize() * 14.0f);
            ImGui::InputTextWithHint("##retrorbis_preset_name", T(S::PRESET_NAME_HINT), g_pname, 33);
            ImGui::SameLine();
            if (!name_ok) ImGui::BeginDisabled();
            if (ImGui::Button(T(S::PRESET_SAVE))) { s->preset_req = 1; snprintf(s->preset_name, sizeof s->preset_name, "%s", g_pname); g_del_armed = -1; }
            if (!name_ok) ImGui::EndDisabled();
            if (!name_ok && g_pname[0]) ImGui::TextColored(ImVec4(1, 0.4f, 0.4f, 1), "%s", T(S::PRESET_BAD_NAME));
        }
        const char* pn = s->preset_items; int np = 0;
        while (pn < s->preset_items + sizeof(s->preset_items) && *pn && np < 32) {
            char lb[96]; snprintf(lb, sizeof lb, "%s##retrorbis_pn%d", pn, np);
            if (show(lb) || show(T(S::PRESET_LOAD)) || show(T(S::PRESET_DELETE))) {
                ImGui::PushID(9300 + np);
                if (ImGui::Button(T(S::PRESET_LOAD))) { s->preset_req = 2; snprintf(s->preset_name, sizeof s->preset_name, "%s", pn); g_del_armed = -1; }
                ImGui::SameLine();
                bool armed = g_del_armed == np;
                if (ImGui::Button(armed ? T(S::PRESET_CONFIRM) : T(S::PRESET_DELETE))) {
                    if (armed) { s->preset_req = 3; snprintf(s->preset_name, sizeof s->preset_name, "%s", pn); g_del_armed = -1; }
                    else g_del_armed = np;
                }
                ImGui::SameLine();
                bool cur = s->custom_active && strcmp(pn, s->custom_last) == 0;
                if (ImGui::Selectable(lb, cur || strcmp(pn, g_pname) == 0)) snprintf(g_pname, sizeof g_pname, "%s", pn);   // click = copy the name to the field
                ImGui::PopID();
            }
            pn += strlen(pn) + 1; np++;
        }
        if (np == 0) F::TextDisabled("%s", T(S::PRESET_NONE));
        int mc = s->preset_msg_code;
        if (!g_count_only && mc >= 1 && mc <= 9 && s->preset_msg_alpha > 0.0f) {
            bool err = mc == 4 || mc == 5 || mc == 6 || mc == 8 || mc == 9;
            ImVec4 c = err ? ImVec4(1, 0.4f, 0.4f, s->preset_msg_alpha) : ImVec4(0.4f, 1, 0.4f, s->preset_msg_alpha);
            ImGui::TextColored(c, T(S::PRESET_MSGS[mc - 1]), s->preset_msg_name);
        }
        F::Separator();
        // every setting a preset saves, in collapsible groups (moved from Color & Effects, CRT & Glass, Movies & Sharpness, Scene)
        F::TextColored(kGold, "%s", T(S::PRESET_SETTINGS_TITLE));
        F::TextDisabled("%s", T(S::PRESET_SETTINGS_HINT));
        // ---- a) Color & Effects
        if (s->fx && F::TreeNode(T(S::CAT_FX))) {
            RetrOrbisFx* f = s->fx;
            const char* lut_names[6];
            for (int i = 0; i < 6; i++) lut_names[i] = T(S::FX_LUT_NAMES[i]);
            b = f->master != 0; if (F::Toggle(T(S::FX_MASTER), &b)) f->master = b;
            if (!f->master) ImGui::BeginDisabled();
            if (F::TreeNode(T(S::FX_SUB_IMAGE))) {
                b = f->bloom != 0; if (F::Toggle(T(S::FX_BLOOM), &b)) f->bloom = b;
                F::SliderFloat(T(S::FX_BLOOM_STR), &f->bloom_strength, 0.0f, 1.0f, "%.2f");
                F::SliderFloat(T(S::FX_BLOOM_THR), &f->bloom_threshold, 0.5f, 0.98f, "%.2f");
                b = f->grade != 0; if (F::Toggle(T(S::FX_GRADE), &b)) f->grade = b;
                F::SliderFloat(T(S::FX_EXPOSURE), &f->exposure, -1.0f, 1.0f, "%.2f");
                F::SliderFloat(T(S::FX_CONTRAST), &f->contrast, -0.5f, 1.0f, "%.2f");
                F::SliderFloat(T(S::FX_SATURATION), &f->saturation, 0.0f, 2.0f, "%.2f");
                F::SliderFloat(T(S::FX_WARMTH), &f->warmth, -1.0f, 1.0f, "%.2f");
                b = f->sharpen != 0; if (F::Toggle(T(S::FX_SHARPEN), &b)) f->sharpen = b;
                F::SliderFloat(T(S::FX_SHARPEN_AMT), &f->sharpen_amount, 0.0f, 1.0f, "%.2f");
                b = f->vignette != 0; if (F::Toggle(T(S::FX_VIGNETTE), &b)) f->vignette = b;
                F::SliderFloat(T(S::FX_VIGNETTE_AMT), &f->vignette_amount, 0.0f, 1.0f, "%.2f");
                F::TreePop();
            }
            if (F::TreeNode(T(S::FX_SUB_RETRO))) {
                b = f->grain != 0; if (F::Toggle(T(S::FX_GRAIN), &b)) f->grain = b;
                F::SliderFloat(T(S::FX_GRAIN_AMT), &f->grain_amount, 0.0f, 0.1f, "%.3f");
                F::SliderFloat(T(S::FX_GRAIN_SIZE), &f->grain_size, 1.0f, 3.0f, "%.1f");
                F::SliderFloat(T(S::FX_GRAIN_MID), &f->grain_mid, 0.0f, 1.0f, "%.2f");
                b = f->ca != 0; if (F::Toggle(T(S::FX_CA), &b)) f->ca = b;
                F::SliderFloat(T(S::FX_CA_AMT), &f->ca_amount, 0.0f, 1.0f, "%.2f");
                F::TreePop();
            }
            if (F::TreeNode(T(S::FX_SUB_COLOR))) {
                b = f->lut != 0; if (F::Toggle(T(S::FX_LUT), &b)) f->lut = b;
                if (f->lut_preset < 0 || f->lut_preset > 4) f->lut_preset = 0;
                F::Combo(T(S::FX_LUT_PRESET), &f->lut_preset, lut_names, 6);
                F::SliderFloat(T(S::FX_LUT_STR), &f->lut_strength, 0.0f, 1.0f, "%.2f");
                if (f->lut && f->lut_cur >= 0) {
                    int pc = f->lut_cur % 10; if (pc < 0 || pc > 5) pc = 0;
                    F::Text(T(S::FX_LUT_ZONE_FMT), s->room[0] ? s->room : "?", T(S::FX_LUT_NAMES[pc]), f->lut_cur >= 10 ? T(S::FX_LUT_FROM_TABLE) : T(S::FX_LUT_FALLBACK));
                }
                b = f->flare != 0; if (F::Toggle(T(S::FX_FLARE), &b)) f->flare = b;
                F::SliderFloat(T(S::FX_FLARE_STR), &f->flare_amount, 0.0f, 1.0f, "%.2f");
                F::TreePop();
            }
            if (F::Button(T(S::FX_RESET))) s->req_fx_reset = 1;
            if (!f->master) ImGui::EndDisabled();
            F::TreePop();
        }
        // ---- b) CRT & Glass: a single CRT; this switch and F5 are the same (effects CRT + 16:9 CRT/glass together)
        if (wd && F::TreeNode(T(S::CAT_CRT))) {
            RetrOrbisFx* fxc = s->fx;
            b = (fxc ? fxc->crt : wd->crt) != 0;
            if (F::Toggle(T(S::CRT_ON), &b)) { wd->crt = b; if (fxc) fxc->crt = b; }
            F::SliderFloat(T(S::CRT_K), &wd->crt_k, 0.0f, 0.28f, "%.3f");
            F::SliderFloat(T(S::CRT_VIGNETTE), &wd->crt_vignette, 0.0f, 0.30f, "%.2f");
            F::SliderFloat(T(S::CRT_SCAN), &wd->crt_scan, 0.0f, 0.30f, "%.2f");
            F::SliderFloat(T(S::CRT_MASK), &wd->crt_mask, 0.0f, 0.25f, "%.2f");
            F::SliderFloat(T(S::CRT_ROUND), &wd->crt_round, 0.0f, 0.20f, "%.3f");
            if (fxc) {
                F::SliderFloat(T(S::FX_CRT_AMT), &fxc->crt_amount, 0.0f, 1.0f, "%.2f");
                F::SliderFloat(T(S::FX_CRT_MASK), &fxc->crt_mask, 0.0f, 1.0f, "%.2f");
            }
            F::Separator();
            b = wd->glass != 0; if (F::Toggle(T(S::GLASS_ON), &b)) wd->glass = b;
            F::SliderFloat(T(S::GLASS_REFLECT), &wd->glass_reflect, 0.0f, 0.12f, "%.3f");
            F::SliderFloat(T(S::GLASS_SHADOW), &wd->glass_shadow, 0.0f, 0.60f, "%.2f");
            F::SliderFloat(T(S::GLASS_GLARE), &wd->glass_glare, 0.0f, 0.30f, "%.2f");
            F::SliderFloat(T(S::GLASS_CA), &wd->glass_ca, 0.0f, 1.0f, "%.2f");
            b = wd->dither != 0; if (F::Toggle(T(S::GLASS_DITHER), &b)) wd->dither = b;
            if (F::Button(T(S::CRT_RESET))) s->req_wide_reset = 1;
            F::TreePop();
        }
        // ---- c) Scene lighting and effects (before Movies & Game Sharpness) (the artistic Scene options are saved in presets; master, occlusion and 3D AA stay in Graphic Settings)
        if (s->scene && F::TreeNode(T(S::GRP_SCENE))) {
            RetrOrbisScene* sc = s->scene;
            if (!sc->master) F::TextDisabled("%s", T(S::SCENE_OFF_NOTE));
            if (!sc->master) ImGui::BeginDisabled();
            b = sc->reflect != 0; if (F::Toggle(T(S::SC_REFLECT), &b)) sc->reflect = b;
            F::SliderFloat(T(S::SC_STRENGTH), &sc->strength, 0.0f, 2.0f, "%.2f");
            F::SliderFloat(T(S::SC_BLUR), &sc->blur, 0.0f, 2.0f, "%.2f");
            F::TextDisabled("   %s", T(S::SC_HINT));
            b = sc->glow != 0; if (F::Toggle(T(S::SC_GLOW), &b)) sc->glow = b;
            F::SliderFloat(T(S::SC_GLOW_STR), &sc->glow_strength, 0.0f, 2.0f, "%.2f");
            b = sc->rays != 0; if (F::Toggle(T(S::SC_RAYS), &b)) sc->rays = b;
            F::SliderFloat(T(S::SC_RAYS_STR), &sc->rays_strength, 0.0f, 2.0f, "%.2f");
            b = sc->probe != 0; if (F::Toggle(T(S::SC_PROBE), &b)) sc->probe = b;
            F::SliderFloat(T(S::SC_PROBE_STR), &sc->probe_strength, 0.0f, 2.0f, "%.2f");
            b = sc->flicker != 0; if (F::Toggle(T(S::SC_FLICKER), &b)) sc->flicker = b;
            F::SliderFloat(T(S::SC_FLICKER_STR), &sc->flicker_strength, 0.0f, 2.0f, "%.2f");
            F::TextDisabled("   %s", T(S::SC_LIGHTS_HINT));
            b = sc->particles != 0; if (F::Toggle(T(S::SC_PARTICLES), &b)) sc->particles = b;
            F::SliderFloat(T(S::SC_PARTICLES_STR), &sc->particles_strength, 0.0f, 2.0f, "%.2f");
            F::TextDisabled("   %s", T(S::SC_PARTICLES_HINT));
            F::TextDisabled("%s", T(S::SC_NG_TITLE));
            b = sc->rim != 0; if (F::Toggle(T(S::SC_NG_RIM), &b)) sc->rim = b;
            F::SliderFloat(T(S::SC_NG_RIM_STR), &sc->rim_strength, 0.0f, 2.0f, "%.2f");
            b = sc->contact != 0; if (F::Toggle(T(S::SC_NG_CONTACT), &b)) sc->contact = b;
            F::SliderFloat(T(S::SC_NG_CONTACT_STR), &sc->contact_strength, 0.0f, 2.0f, "%.2f");
            b = sc->bloom != 0; if (F::Toggle(T(S::SC_NG_BLOOM), &b)) sc->bloom = b;
            F::SliderFloat(T(S::SC_NG_BLOOM_STR), &sc->bloom_strength, 0.0f, 2.0f, "%.2f");
            b = sc->ssr != 0; if (F::Toggle(T(S::SC_NG_SSR), &b)) sc->ssr = b;
            F::SliderFloat(T(S::SC_NG_SSR_STR), &sc->ssr_strength, 0.0f, 2.0f, "%.2f");
            b = sc->fog != 0; if (F::Toggle(T(S::SC_NG_FOG), &b)) sc->fog = b;
            F::SliderFloat(T(S::SC_NG_FOG_STR), &sc->fog_strength, 0.0f, 2.0f, "%.2f");
            b = sc->caustics != 0; if (F::Toggle(T(S::SC_NG_CAUSTICS), &b)) sc->caustics = b;
            F::SliderFloat(T(S::SC_NG_CAUSTICS_STR), &sc->caustics_strength, 0.0f, 2.0f, "%.2f");
            b = sc->halation != 0; if (F::Toggle(T(S::SC_NG_HALATION), &b)) sc->halation = b;
            F::SliderFloat(T(S::SC_NG_HALATION_STR), &sc->halation_strength, 0.0f, 2.0f, "%.2f");
            b = sc->vignette != 0; if (F::Toggle(T(S::SC_NG_VIGNETTE), &b)) sc->vignette = b;
            F::SliderFloat(T(S::SC_NG_VIGNETTE_STR), &sc->vignette_strength, 0.0f, 2.0f, "%.2f");
            b = sc->windows != 0; if (F::Toggle(T(S::SC_NG_WINDOWS), &b)) sc->windows = b;
            F::SliderFloat(T(S::SC_NG_WINDOWS_STR), &sc->windows_strength, 0.0f, 2.0f, "%.2f");
            b = sc->flare != 0; if (F::Toggle(T(S::SC_NG_FLARE), &b)) sc->flare = b;
            F::SliderFloat(T(S::SC_NG_FLARE_STR), &sc->flare_strength, 0.0f, 2.0f, "%.2f");
            b = sc->air != 0; if (F::Toggle(T(S::SC_NG_AIR), &b)) sc->air = b;
            F::SliderFloat(T(S::SC_NG_AIR_STR), &sc->air_strength, 0.0f, 2.0f, "%.2f");
            if (!sc->master) ImGui::EndDisabled();
            F::TreePop();
        }
        // ---- d) Movie and game sharpness (moved after Scene Lighting & Effects) (movie debanding/CAS, game CAS)
        if (F::TreeNode(T(S::GRP_SHARP))) {
            bool md = s->movie_fx == 0;
            if (md) F::TextDisabled("%s", T(S::MOVIE_OFF_NOTE));
            if (md) ImGui::BeginDisabled();
            b = s->movie_deband != 0; if (F::Toggle(T(S::MOVIE_DEBAND), &b)) s->movie_deband = b ? 1 : 0;
            {   // deband strength slider (0.5 = deband, 1.0 = default, 2.0 = maximum)
                bool dd = s->movie_deband == 0;
                if (dd) ImGui::BeginDisabled();
                F::SliderFloat(T(S::MOVIE_DEBAND_STR), &s->movie_deband_strength, 0.5f, 2.0f, "%.2f");
                if (dd) ImGui::EndDisabled();
            }
            b = s->movie_cas != 0; if (F::Toggle(T(S::MOVIE_CAS), &b)) s->movie_cas = b ? 1 : 0;
            {
                bool cd = s->movie_cas == 0;
                if (cd) ImGui::BeginDisabled();
                F::SliderFloat(T(S::MOVIE_CAS_STR), &s->movie_cas_strength, 0.0f, 2.0f, "%.2f");   // max 2.0
                if (cd) ImGui::EndDisabled();
            }
            if (md) ImGui::EndDisabled();
            F::Separator();
            // CAS sharpening on the game scene, separate from the movie controls
            b = s->game_cas != 0; if (F::Toggle(T(S::GAME_CAS), &b)) s->game_cas = b ? 1 : 0;
            {
                bool gd = s->game_cas == 0;
                ImGui::Indent();
                if (gd) ImGui::BeginDisabled();
                F::SliderFloat(T(S::GAME_CAS_STR), &s->game_cas_strength, 0.0f, 2.0f, "%.2f");
                s->game_cas_released = (g_last_shown && ImGui::IsItemDeactivatedAfterEdit()) ? 1 : 0;
                if (gd) ImGui::EndDisabled();
                ImGui::Unindent();
                if (s->game_cas_state == 2) F::TextDisabled("%s", T(S::GAME_CAS_RESTART));
                else if (s->game_cas_state == 3) F::TextDisabled("%s", T(S::GAME_CAS_FAILED));
            }
            F::TreePop();
        }
    }
    cat_end(0);
    // ---- 2. Graphic Settings: display and PC settings, not saved in presets (Screen 16:9 + HD + the non-preset parts of CRT, Movies, Scene)
    if (cat_begin(1, S::CAT_GFX)) {
        cat_desc(S::DESC_GFX);
        if (wd) {
            F::TextColored(kGold, "%s", T(S::GFX_SUB_WIDE));
            int k = s->wide_state; if (k < 0 || k > 5) k = 0;
            F::TextDisabled(T(S::WIDE_STATE_FMT), T(S::WIDE_STATES[k]));
            if (s->wide_mode == 1) F::TextDisabled("%s", T(S::WIDE_SRC_43));
            else if (s->wide_mode == 2) F::TextDisabled("%s", T(S::WIDE_SRC_NATIVE));
            int sk = s->screen_kind; if (sk < 0 || sk > 2) sk = 0;
            F::TextDisabled(T(S::WIDE_SCREEN_FMT), T(S::WIDE_SCREENS[sk]));
            int vk = s->wide_key_vk;
            if (vk >= 0x70 && vk <= 0x87) F::TextDisabled(T(S::WIDE_KEY_FMT), vk - 0x6F);
            b = wd->q2 != 0; if (F::Toggle(T(S::WIDE_Q2), &b)) wd->q2 = b;
            F::SliderFloat(T(S::WIDE_BALANCE), &wd->balance, 0.0f, 1.0f, "%.2f");
            F::TextDisabled("   %s", T(S::WIDE_BALANCE_HINT));
        }
        if (s->fx) { RetrOrbisFx* f = s->fx; b = f->area43 != 0; if (F::Toggle(T(S::FX_AREA43), &b)) f->area43 = b; }   // display setting, not in presets
        F::Separator();
        F::TextColored(kGold, "%s", T(S::GFX_SUB_CRT));
        if (wd) {
            b = wd->crt_menu != 0; if (F::Toggle(T(S::CRT_MENU), &b)) wd->crt_menu = b;
            b = wd->crt_intro != 0; if (F::Toggle(T(S::CRT_INTRO), &b)) wd->crt_intro = b;
        }
        b = s->f12_degauss != 0; if (F::Toggle(T(S::F12_DEGAUSS), &b)) s->f12_degauss = b ? 1 : 0;
        F::SliderFloat(T(S::DEGAUSS_VOL), &s->degauss_volume, 0.0f, 1.0f, "%.2f");
        F::Separator();
        F::TextColored(kGold, "%s", T(S::GFX_SUB_MOVIES));
        // effects on the Intro + the 16:9 curve sub-switch
        b = s->movie_fx != 0; if (F::Toggle(T(S::MOVIE_FX), &b)) s->movie_fx = b ? 1 : 0;
        {
            bool md = s->movie_fx == 0;
            ImGui::Indent();
            if (md) ImGui::BeginDisabled();
            b = s->movie_fx_wide != 0; if (F::Toggle(T(S::MOVIE_FX_WIDE), &b)) s->movie_fx_wide = b ? 1 : 0;
            if (md) ImGui::EndDisabled();
            ImGui::Unindent();
            if (s->movie_state == 1) F::TextDisabled("%s", T(S::MOVIE_FX_NOW));
            else if (s->movie_state == 2) F::TextDisabled("%s", T(S::MOVIE_FX_RESTART));
        }
        if (s->scene) {
            F::Separator();
            F::TextColored(kGold, "%s", T(S::GFX_SUB_SCENE));
            RetrOrbisScene* sc = s->scene;
            int k = s->scene_state; if (k < 0 || k > 5) k = 0;
            F::TextDisabled(T(S::SC_STATE_FMT), T(S::SC_STATES[k]));
            int vk = s->scene_key_vk;
            if (vk >= 0x70 && vk <= 0x87) F::TextDisabled(T(S::SC_KEY_FMT), vk - 0x6F);
            b = sc->master != 0; if (F::Toggle(T(S::SC_MASTER), &b)) sc->master = b;
            if (!sc->master) ImGui::BeginDisabled();
            b = sc->occl != 0; if (F::Toggle(T(S::SC_OCCL), &b)) sc->occl = b;
            if (s->scene_row[0]) F::TextDisabled("   %s", s->scene_row);
            b = sc->aa != 0; if (F::Toggle(T(S::SC_NG_AA), &b)) sc->aa = b;
            F::SliderFloat(T(S::SC_NG_AA_STR), &sc->aa_strength, 0.0f, 2.0f, "%.2f");
            if (!sc->master) ImGui::EndDisabled();
        }
        F::Separator();
        F::TextColored(kGold, "%s", T(S::GFX_SUB_HD));
        int rs = s->room_state; if (rs < 0 || rs > 7) rs = 0;
        F::Text(T(S::HD_ROOM_FMT), s->room[0] ? s->room : "-", T(S::HD_ROOM_STATES[rs]));
        F::TextLive(T(S::HD_COUNTS_FMT), T(S::HD_COUNTS_FMT), s->replaced, s->missing, s->frame);
        if (s->hd_anim_patch) F::TextLive(T(S::HD_ANIM_FMT), T(S::HD_ANIM_FMT), s->anim_frames, s->hd_anim_patch - 1);
        else F::TextDisabled("%s", T(S::HD_ANIM_OFF));
        if (s->snm_on) F::TextLive(T(S::HD_SNM_FMT), T(S::HD_SNM_FMT), s->snm_frames, s->snm_video[0] ? s->snm_video : "-");
        else F::TextDisabled("%s", T(S::HD_SNM_OFF));
        b = s->hd_images != 0; if (F::Toggle(T(S::HD_IMAGES), &b)) s->hd_images = b;
        b = s->hd_sampler_fix != 0; if (F::Toggle(T(S::HD_SAMPLER), &b)) s->hd_sampler_fix = b;
        b = s->ab_orig != 0; if (F::Toggle(T(S::HD_AB), &b)) s->ab_orig = b;
        b = s->hd_shader_fix != 0; if (F::Toggle(T(S::HD_SHADER), &b)) s->hd_shader_fix = b;
        b = s->hd_depth != 0; if (F::Toggle(T(S::HD_DEPTH), &b)) s->hd_depth = b;
        int zk = s->hd_depth_state; if (zk < 0 || zk > 4) zk = 0;
        F::TextDisabled(T(S::HD_DEPTH_FMT), T(S::HD_DEPTH_STATES[zk]));
        if (s->diag_on) F::TextDisabled(T(S::HD_DIAG_FMT), s->zf_text[0] ? s->zf_text : T(S::HD_DIAG_NONE));
        else F::TextDisabled("%s", T(S::HD_DIAG_OFF));
    }
    cat_end(1);
    // ---- 3. Input
    if (cat_begin(7, S::CAT_INPUT)) {
        cat_desc(S::DESC_INPUT);
        b = s->wide_cursor_fix != 0; if (F::Toggle(T(S::IN_CURSOR), &b)) s->wide_cursor_fix = b;
        if (wd) { b = wd->click_edges != 0; if (F::Toggle(T(S::IN_EDGES), &b)) wd->click_edges = b; }
        F::TextDisabled("%s", T(S::IN_KEYS));
    }
    cat_end(7);
    // ---- 4. Interface & Language (language, palette, panel opacity, text size, FPS, welcome, screenshot)
    if (cat_begin(8, S::CAT_UI)) {
        cat_desc(S::DESC_UI);
        {   // language and palette (same values as the top bar), panel opacity (ui_opacity, 40..100%, default 100% = opaque)
            const char* ln[2] = { "English", "Italiano" };
            int lg = g_lang == 1 ? 1 : 0;
            if (F::Combo(T(S::UI_LANGUAGE), &lg, ln, 2)) g_lang = lg;
            const char* pn[3] = { T(S::PALETTE_NAMES[0]), T(S::PALETTE_NAMES[1]), T(S::PALETTE_NAMES[2]) };
            int pi = s->ui_palette == 0 ? 0 : (s->ui_palette == 1 ? 1 : 2);
            if (F::Combo(T(S::UI_PALETTE), &pi, pn, 3)) s->ui_palette = pi;
            int pct = (int)(s->ui_opacity * 100.0f + 0.5f);
            if (F::SliderInt(T(S::UI_OPACITY), &pct, 40, 100, "%d%%")) s->ui_opacity = (float)pct / 100.0f;
            F::TextDisabled("   %s", T(S::UI_OPACITY_HINT));
            {   // global Transition Speed (look_fade_ms): Look, Custom preset, Reset, Defaults, CRT On/Off (F5 / F10), F12
                const int ms[4] = { 0, 300, 500, 1000 };
                const char* tn[4] = { T(S::TRANSITION_NAMES[0]), T(S::TRANSITION_NAMES[1]), T(S::TRANSITION_NAMES[2]), T(S::TRANSITION_NAMES[3]) };
                int ti = 1, best = 1 << 30;
                for (int k = 0; k < 4; k++) { int d = s->look_fade_ms - ms[k]; if (d < 0) d = -d; if (d < best) { best = d; ti = k; } }
                if (F::Combo(T(S::TRANSITION_SPEED), &ti, tn, 4)) s->look_fade_ms = ms[ti];
                F::TextDisabled("   %s", T(S::TRANSITION_HINT));
            }
        }
        F::SliderInt(T(S::FRAME_CAP), &s->frame_cap, 0, 240, s->frame_cap == 0 ? T(S::FRAME_CAP_FREE) : T(S::FRAME_CAP_FPS));
        if (s->frame_cap > 0 && s->frame_cap < 30) s->frame_cap = 30;
        b = s->fps_counter != 0; if (F::Toggle(T(S::FPS_COUNTER), &b)) s->fps_counter = b;
        b = s->ui_hud_button != 0; if (F::Toggle(T(S::UI_HUD_BUTTON), &b)) s->ui_hud_button = b;
        F::TextDisabled("   %s", T(S::UI_HUD_BUTTON_HINT));
        F::SliderFloat(T(S::UI_SCALE), &s->ui_scale, 0.6f, 1.5f, "%.2f");
        b = s->welcome_on != 0; if (F::Toggle(T(S::UI_WELCOME), &b)) s->welcome_on = b;
        if (F::Button(T(S::UI_TUT_RESET))) { s->req_tut_reset = 1; s->welcome_on = 1; g_tut_done = true; g_wel_never = false; }
        if (g_tut_done) { F::SameLine(); F::TextColored(ImVec4(0.4f, 1, 0.4f, 1), "%s", T(S::UI_TUT_DONE)); }
        F::SameLine();
        if (F::Button(T(S::UI_WELCOME_NOW))) { s->req_welcome_now = 1; g_wel_never = false; g_visible = false; g_swallow = 0; }
        F::TextDisabled("   %s", T(S::UI_TUT_RESET_HINT));
        if (F::Button(T(S::DBG_SHOT))) s->req_shot = 1;
        if (s->shot_vk >= 0x70 && s->shot_vk <= 0x87) F::TextDisabled(T(S::DBG_SHOT_KEY_FMT), s->shot_vk - 0x6F);
        else if (s->shot_vk == 0) F::TextDisabled("%s", T(S::DBG_SHOT_NOKEY));
        if (s->shot_path[0]) F::TextDisabled(T(S::DBG_SHOT_LAST_FMT), s->shot_path);
    }
    cat_end(8);
 // ---- 5. Credits (logo drawn in code, embedded OFL fonts credited)
    if (cat_begin(9, S::CAT_CREDITS)) {
        cat_desc(S::DESC_CREDITS);
        // the RetrOrbis banner stays in the F10 header and on the welcome box only (no duplicate here)
        F::TextColored(kGold, "%s", T(S::CREDITS_NAME));
        F::Text(T(S::CREDITS_VERSION_FMT), s->version ? s->version : "?");
        F::Text("%s", T(S::CREDITS_DEV));
        F::TextWrapped("%s", T(S::CREDITS_DISCLAIMER));
        F::Separator();
        F::TextColored(kGold, "%s", T(S::CREDITS_LICENSES_TITLE));
        F::TextDisabled("%s", T(S::CREDITS_IMGUI));
        F::TextDisabled("%s", T(S::CREDITS_FONT));
        F::TextDisabled("%s", T(S::CREDITS_LICENSE_FILES));
    }
    cat_end(9);
    // ---- 11. Debug: only with debug_tools (or the teleport probe) on
#if RETRORBIS_DEV_TOOLS
    if ((s->debug_tools || s->tp_on) && cat_begin(10, S::CAT_DEBUG)) {
        cat_desc(S::DESC_DEBUG);
        if (F::Button(T(S::DBG_CAPTURE))) s->req_capture = 1;
        if (s->capture_vk >= 0x70 && s->capture_vk <= 0x87) F::TextDisabled(T(S::DBG_CAPTURE_KEY_FMT), s->capture_vk - 0x6F);
        else if (s->capture_vk == 0) F::TextDisabled("%s", T(S::DBG_CAPTURE_NOKEY));
        b = s->gl_trace != 0; if (F::Toggle(T(S::DBG_GLTRACE), &b)) s->gl_trace = b;
        if (!g_searching) {   // our test tools: not searchable, hidden while searching
        if (s->debug_tools && ImGui::TreeNode(T(S::MV_TITLE))) {   // movie test launcher (our own tool)
            ImGui::TextWrapped("%s", T(S::MV_WARN));
            if (s->mv_state[0]) ImGui::TextWrapped(T(S::MV_STATE_FMT), s->mv_state);
            ImGui::BeginChild("retrorbis_mv_list", ImVec2(0, 240.0f), true);
            const char* it = s->mv_items; int idx = 0;
            while (it < s->mv_items + sizeof(s->mv_items) && *it && idx < 64) {
                const char* tab = strchr(it, '\t');
                if (tab && tab[1] && tab[2]) {
                    char nm[40]; int nl = (int)(tab - it); if (nl > 39) nl = 39; if (nl < 0) nl = 0; memcpy(nm, it, nl); nm[nl] = 0;
                    char lb[64]; snprintf(lb, sizeof(lb), "> %s", nm);
                    ImGui::PushID(9100 + idx);
                    if (ImGui::Button(lb)) s->mv_req = 1 + idx;
                    ImGui::PopID();
                    ImGui::SameLine();
                    if (tab[1] == '0') ImGui::TextColored(ImVec4(1, 0.8f, 0.2f, 1), "%s", T(S::MV_NOFX));
                    else ImGui::TextDisabled("%s", T(S::MV_FX));
                    if (tab[2] == '0') { ImGui::SameLine(); ImGui::TextColored(ImVec4(1, 0.5f, 0.3f, 1), "%s", T(S::MV_UNKNOWN)); }
                }
                while (it < s->mv_items + sizeof(s->mv_items) && *it) it++;
                it++; idx++;
            }
            ImGui::EndChild();
            ImGui::TreePop();
        }
        if (s->tp_on || s->debug_tools) {   // also with Debug Mode (debug_tools) on
            ImGui::Separator();
            ImGui::TextColored(ImVec4(1, 0.8f, 0.2f, 1), "%s", T(S::TP_TITLE));
            ImGui::TextWrapped("%s", T(S::TP_WARN));
            if (s->tp_on == 2) {   // tour in progress, only stop and state
                ImGui::TextColored(ImVec4(0.4f, 1, 0.4f, 1), "%s", T(S::TOUR_RUNNING));
                if (ImGui::Button(T(S::TOUR_STOP))) s->tp_req = 206;
                if (s->tp_state[0]) ImGui::TextWrapped(T(S::TP_STATE_FMT), s->tp_state);
            } else {
            if (kShowDebugProbes) {   // hidden: Probe 0, Probe 1, Mini-probe (first 7 rooms), Probe 2 room list
            if (ImGui::Button(T(S::TP_S0))) s->tp_req = 100;
            ImGui::SameLine();
            if (ImGui::Button(T(S::TP_S1))) s->tp_req = 101;
            ImGui::TextDisabled("%s", T(S::TP_MINI));
            const char* it = s->tp_items; int i = 0;
            while (it < s->tp_items + sizeof(s->tp_items) && *it && i < 32) {
                if (i == 7) ImGui::TextDisabled("%s", T(S::TP_GO));
                ImGui::PushID(7000 + i);
                if (ImGui::Button(it)) s->tp_req = 1 + i;
                ImGui::PopID();
                while (it < s->tp_items + sizeof(s->tp_items) && *it) it++;
                it++; i++;
            }
            }
            if (ImGui::Button(T(S::TP_BACK))) s->tp_req = 102;
            ImGui::Separator();
            ImGui::TextColored(ImVec4(1, 0.8f, 0.2f, 1), "%s", T(S::TOUR_TITLE));
            ImGui::TextWrapped("%s", T(S::TOUR_WARN));
            if (ImGui::Button(T(S::TOUR_ALL))) s->tp_req = 200;
            for (int a = 1; a <= 4; a++) {
                ImGui::SameLine();
                char lb[32]; snprintf(lb, sizeof(lb), T(S::TOUR_YEAR_FMT), a);
                if (ImGui::Button(lb)) s->tp_req = 200 + a;
            }
            if (ImGui::Button(T(S::TOUR_RESUME))) s->tp_req = 205;
            if (kShowDebugProbes) {   // hidden: Recovery 13 rooms, Light Tour
            ImGui::SameLine();
            if (ImGui::Button(T(S::TOUR_RECOVER))) s->tp_req = 207;   // recovery list, always from pos 0
            if (ImGui::Button(T(S::TOUR_LIGHT))) s->tp_req = 208;     // tour light of the tester, always from pos 0
            }
            if (s->tp_state[0]) ImGui::TextWrapped(T(S::TP_STATE_FMT), s->tp_state);
            {   // Single jump to any of the 259 backgrounds (year + text filter), without running a tour.
                static int g_bg_year = 0; static char g_bg_q[32] = "";
                static const int cnt[5] = {259, 79, 90, 38, 52};
                ImGui::Separator();
                ImGui::TextColored(ImVec4(1, 0.8f, 0.2f, 1), "%s", T(S::BG_TITLE));
                ImGui::TextWrapped("%s", T(S::BG_WARN));
                for (int a = 0; a <= 4; a++) {
                    if (a) ImGui::SameLine();
                    char lb[40];
                    if (a == 0) snprintf(lb, sizeof(lb), T(S::BG_ALL_FMT), cnt[0]); else snprintf(lb, sizeof(lb), T(S::BG_YEAR_FMT), a, cnt[a]);
                    ImGui::PushID(7600 + a);
                    if (ImGui::RadioButton(lb, g_bg_year == a)) g_bg_year = a;
                    ImGui::PopID();
                }
                ImGui::InputText(T(S::BG_FILTER), g_bg_q, sizeof(g_bg_q));
                char q[32]; int qn = 0;
                for (int k = 0; g_bg_q[k] && qn < 31; k++) { char c = g_bg_q[k]; if (c == ' ') continue; if (c >= 'A' && c <= 'Z') c = (char)(c - 'A' + 'a'); q[qn++] = c; }
                q[qn] = 0;
                ImGui::BeginChild("retrorbis_bg_list", ImVec2(0, 260.0f), true);
                const char* it = s->tp_bgs; int idx = 0, shown = 0;
                while (it < s->tp_bgs + sizeof(s->tp_bgs) && *it && idx < 259) {
                    const char* stem = strchr(it, '\t'); const char* set = stem ? strchr(stem + 1, '\t') : 0;
                    if (stem && set) {
                        int anno = it[0] - '0';
                        char st[40]; int sl = (int)(set - stem - 1); if (sl > 39) sl = 39; if (sl < 0) sl = 0; memcpy(st, stem + 1, sl); st[sl] = 0;
                        bool ok = (g_bg_year == 0 || anno == g_bg_year) && (qn == 0 || strstr(st, q) || strstr(set + 1, q));
                        if (ok) {
                            char lb[56]; snprintf(lb, sizeof(lb), "[A%d] %s", anno, st);
                            if (shown % 3) ImGui::SameLine();
                            ImGui::PushID(8000 + idx);
                            if (ImGui::Button(lb)) s->tp_req = 1000 + idx;
                            ImGui::PopID();
                            shown++;
                        }
                    }
                    while (it < s->tp_bgs + sizeof(s->tp_bgs) && *it) it++;
                    it++; idx++;
                }
                if (shown == 0) ImGui::TextDisabled("%s", T(S::BG_NONE));
                ImGui::EndChild();
                ImGui::TextDisabled(T(S::BG_COUNT_FMT), shown);
            }
            }
        }
        }
    }
    cat_end(10);
#endif
    if (secret_code() == SEC_NONE) search_end_frame();   // a secret code is not a "no match"
    secret_card(s);
    if (s->hd_shader_fix != s->start_shader_fix || s->gl_trace != s->start_gl_trace) ImGui::TextColored(ImVec4(1, 0.8f, 0.2f, 1), "%s", T(S::DBG_RESTART));
    ImGui::Separator();
    if (ImGui::Button(T(S::SAVE))) s->req_save = 1;
    // the result fades out ~2 s after the click (alpha from Rust)
    if (s->save_status == 1 && s->save_alpha > 0.0f) { ImGui::SameLine(); ImGui::TextColored(ImVec4(0.4f, 1, 0.4f, s->save_alpha), "%s", T(S::SAVED)); }
    if (s->save_status == 2 && s->save_alpha > 0.0f) { ImGui::SameLine(); ImGui::TextColored(ImVec4(1, 0.4f, 0.4f, s->save_alpha), "%s", T(S::SAVE_ERR)); }
    ImGui::Spacing();
    draw_centered_wrapped_dim(T(S::F10_CLUES[g_f10_clue % 13]), 1.07f, true);
    if (secret_code() == SEC_SPROUTELLA) sproutella_petals();
    if (g_embers_on) golden_embers();
    deco_frame();
    ImGui::End();
    royale_style_pop(pst);
    }
    s->ui_lang = g_lang;
    s->debug_open = g_dbg_open ? 1 : 0;
    g_want_mouse = (g_welcome && io.WantCaptureMouse) ? 1 : 0;
    ImGui::Render();
    ImGui_ImplOpenGL3_RenderDrawData(ImGui::GetDrawData());

    // ---- Restore OpenGL state
    f_bfb(0x8CA8, (unsigned)v.fbo_r);               // GL_READ_FRAMEBUFFER (corrected constants, they were swapped before)
    f_bfb(0x8CA9, (unsigned)v.fbo_d);               // GL_DRAW_FRAMEBUFFER
    f_bb(0x88EC, (unsigned)v.ubuf);
    f_cm(v.cmask[0], v.cmask[1], v.cmask[2], v.cmask[3]); f_dm(v.dmask);
    if (v.srgb) f_en(0x8DB9);
    f_ps(0x0CF2, v.rowlen); f_ps(0x0CF4, v.skip_px); f_ps(0x0CF3, v.skip_rows); f_ps(0x0CF5, v.align);
    if (v.drawbuf) f_db((unsigned)v.drawbuf);
    while (f_ge() != 0) {}
    s->want_text_input = (g_visible && io.WantTextInput) ? 1 : 0;
    return 0;
}
}

// C exports for pre-CRT RetrOrbis HUD button
extern "C" unsigned retrorbis_ovl_logo_tex() { return logo_texture(); }
extern "C" int retrorbis_ovl_hud_hover() { return g_hud_hover ? 1 : 0; }
extern "C" unsigned retrorbis_ovl_mouse_idle_ms() {
    DWORD t = g_last_mouse_ms;
    if (!t) {
        t = GetTickCount();
        g_last_mouse_ms = t;
    }
    return (unsigned)(GetTickCount() - t);
}
extern "C" int retrorbis_ovl_is_visible() { return g_visible ? 1 : 0; }
extern "C" void retrorbis_ovl_logo_dims(int* w, int* h) { if (w) *w = retrorbis_logo_w; if (h) *h = retrorbis_logo_h; }
extern "C" void retrorbis_ovl_hud_set_rect(int active, int w, int h, float x0, float y0, float x1, float y1, float crt_k) {
    g_hud_active = active ? 1 : 0;
    g_hud_w = w;
    g_hud_h = h;
    g_hud_rect[0] = (int)x0;
    g_hud_rect[1] = (int)y0;
    g_hud_rect[2] = (int)x1;
    g_hud_rect[3] = (int)y1;
    g_hud_crt_k = crt_k;
}
