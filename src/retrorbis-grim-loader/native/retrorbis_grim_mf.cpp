// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
// Decodes HD H.264/MP4 movies using Windows Media Foundation (Source Reader).
// Our own code. No new libraries in the DLL: mfplat.dll and mfreadwrite.dll are loaded at runtime with LoadLibrary
// (If unavailable, e.g. Windows N without Media Feature Pack, the DLL still loads and movies stay 640x480.)
// Output: top-down BGRA8 (RGB32 from Source Reader video processor; alpha byte unused).
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <objbase.h>
#include <mfapi.h>
#include <mfidl.h>
#include <mfreadwrite.h>
#include <string.h>

// GUIDs copied as values (same as mfapi.h / mfreadwrite.h / mfobjects.h): no dependency on libmfuuid.
static const GUID kMajorType = {0x48eba18e, 0xf8c9, 0x4687, {0xbf, 0x11, 0x0a, 0x74, 0xc9, 0xf9, 0x6a, 0x8f}};
static const GUID kSubtype = {0xf7e34c9a, 0x42e8, 0x4714, {0xb7, 0x4b, 0xcb, 0x29, 0xd7, 0x2c, 0x35, 0xe5}};
static const GUID kFrameSize = {0x1652c33d, 0xd6b2, 0x4012, {0xb8, 0x34, 0x72, 0x03, 0x08, 0x49, 0xa3, 0x7d}};
static const GUID kDefaultStride = {0x644b4e48, 0x1e02, 0x4516, {0xb0, 0xeb, 0xc0, 0x1c, 0xa9, 0xd4, 0x9a, 0xc6}};
static const GUID kVideoProcessing = {0xfb394f3d, 0xccf1, 0x42ee, {0xbb, 0xb3, 0xf9, 0xb8, 0x45, 0xd5, 0x68, 0x1d}};
static const GUID kVideo = {0x73646976, 0x0000, 0x0010, {0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71}};
static const GUID kRGB32 = {0x00000016, 0x0000, 0x0010, {0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71}};
static const GUID kIID2D = {0x7dc9d5f9, 0x9ed9, 0x44ec, {0x9b, 0xbf, 0x06, 0x00, 0xbb, 0x58, 0x9f, 0xbb}};
static const GUID kNull = {0, 0, 0, {0, 0, 0, 0, 0, 0, 0, 0}};
static const DWORD kFirstVideo = 0xFFFFFFFC; // MF_SOURCE_READER_FIRST_VIDEO_STREAM
static const DWORD kAllStreams = 0xFFFFFFFE; // MF_SOURCE_READER_ALL_STREAMS

typedef HRESULT(WINAPI* PFN_MFStartup)(ULONG, DWORD);
typedef HRESULT(WINAPI* PFN_MFCreateAttributes)(IMFAttributes**, UINT32);
typedef HRESULT(WINAPI* PFN_MFCreateMediaType)(IMFMediaType**);
typedef HRESULT(WINAPI* PFN_MFCreateSourceReaderFromURL)(LPCWSTR, IMFAttributes*, IMFSourceReader**);
typedef HRESULT(WINAPI* PFN_CoInitializeEx)(LPVOID, DWORD);

static PFN_MFCreateAttributes pAttr;
static PFN_MFCreateMediaType pType;
static PFN_MFCreateSourceReaderFromURL pReader;
static volatile LONG g_init; // 0 never tried, 1 ok, <0 error

struct RetrOrbisMf {
    IMFSourceReader* r;
    UINT32 w, h;
    LONG stride;
};

static void read_type(RetrOrbisMf* m) {
    IMFMediaType* cur = 0;
    if (FAILED(m->r->GetCurrentMediaType(kFirstVideo, &cur)) || !cur) return;
    UINT64 fs = 0;
    if (SUCCEEDED(cur->GetUINT64(kFrameSize, &fs))) {
        m->w = (UINT32)(fs >> 32);
        m->h = (UINT32)(fs & 0xffffffffu);
    }
    UINT32 st = 0;
    m->stride = SUCCEEDED(cur->GetUINT32(kDefaultStride, &st)) ? (LONG)st : (LONG)(m->w * 4);
    cur->Release();
}

extern "C" {
// 1 = ready; -1 = mfplat/mfreadwrite missing; -2 = entry points missing; -3 = MFStartup failed.
int retrorbis_mf_init(void) {
    if (g_init) return (int)g_init;
    HMODULE a = LoadLibraryW(L"mfplat.dll");
    HMODULE b = LoadLibraryW(L"mfreadwrite.dll");
    if (!a || !b) { g_init = -1; return -1; }
    PFN_MFStartup st = (PFN_MFStartup)(void*)GetProcAddress(a, "MFStartup");
    pAttr = (PFN_MFCreateAttributes)(void*)GetProcAddress(a, "MFCreateAttributes");
    pType = (PFN_MFCreateMediaType)(void*)GetProcAddress(a, "MFCreateMediaType");
    pReader = (PFN_MFCreateSourceReaderFromURL)(void*)GetProcAddress(b, "MFCreateSourceReaderFromURL");
    if (!st || !pAttr || !pType || !pReader) { g_init = -2; return -2; }
    if (FAILED(st(0x00020070, 0))) { g_init = -3; return -3; }
    g_init = 1;
    return 1;
}

// Initialize multithreaded COM on the decode thread (once per thread).
int retrorbis_mf_thread_init(void) {
    HMODULE o = LoadLibraryW(L"ole32.dll");
    PFN_CoInitializeEx f = o ? (PFN_CoInitializeEx)(void*)GetProcAddress(o, "CoInitializeEx") : 0;
    if (!f) return -1;
    return (int)f(0, 0 /* COINIT_MULTITHREADED */);
}

void* retrorbis_mf_open(const wchar_t* path, int* w, int* h, int* hr_out) {
    *hr_out = 0;
    if (g_init != 1) { *hr_out = (int)E_FAIL; return 0; }
    IMFAttributes* at = 0;
    HRESULT hr = pAttr(&at, 2);
    if (FAILED(hr)) { *hr_out = (int)hr; return 0; }
    at->SetUINT32(kVideoProcessing, TRUE);
    IMFSourceReader* r = 0;
    hr = pReader(path, at, &r);
    at->Release();
    if (FAILED(hr) || !r) { *hr_out = (int)hr; return 0; }
    r->SetStreamSelection(kAllStreams, FALSE);
    r->SetStreamSelection(kFirstVideo, TRUE);
    IMFMediaType* mt = 0;
    hr = pType(&mt);
    if (SUCCEEDED(hr)) {
        mt->SetGUID(kMajorType, kVideo);
        mt->SetGUID(kSubtype, kRGB32);
        hr = r->SetCurrentMediaType(kFirstVideo, 0, mt);
        mt->Release();
    }
    if (FAILED(hr)) { r->Release(); *hr_out = (int)hr; return 0; }
    RetrOrbisMf* m = (RetrOrbisMf*)HeapAlloc(GetProcessHeap(), HEAP_ZERO_MEMORY, sizeof(RetrOrbisMf)); // nothing new/delete: no runtime C++ in the DLL
    if (!m) { r->Release(); *hr_out = (int)E_OUTOFMEMORY; return 0; }
    m->r = r; m->w = 0; m->h = 0; m->stride = 0;
    read_type(m);
    if (!m->w || !m->h) { r->Release(); HeapFree(GetProcessHeap(), 0, m); *hr_out = (int)E_FAIL; return 0; }
    *w = (int)m->w; *h = (int)m->h;
    return m;
}

// Copies one decoded sample into dst (w*h*4, top-down): 1 = ok, 0 = error; always releases sample.
static int copy_sample(RetrOrbisMf* m, IMFSample* s, unsigned char* dst) {
    IMFMediaBuffer* b = 0;
    HRESULT hr = s->ConvertToContiguousBuffer(&b);
    if (FAILED(hr) || !b) { s->Release(); return 0; }
    int ok = 0;
    IMF2DBuffer* b2 = 0;
    if (SUCCEEDED(b->QueryInterface(kIID2D, (void**)&b2)) && b2) {
        BYTE* scan = 0; LONG pitch = 0;
        if (SUCCEEDED(b2->Lock2D(&scan, &pitch))) {
            LONG ap = pitch < 0 ? -pitch : pitch;
            if (ap >= (LONG)(m->w * 4)) {
                for (UINT32 y = 0; y < m->h; y++) memcpy(dst + (size_t)y * m->w * 4, scan + (LONG)y * pitch, m->w * 4);
                ok = 1;
            }
            b2->Unlock2D();
        }
        b2->Release();
    }
    if (!ok) {
        BYTE* p = 0; DWORD mx = 0, len = 0;
        if (SUCCEEDED(b->Lock(&p, &mx, &len))) {
            LONG st = m->stride ? m->stride : (LONG)(m->w * 4);
            LONG ast = st < 0 ? -st : st;
            if (ast >= (LONG)(m->w * 4) && (DWORD)ast * m->h <= len) {
                for (UINT32 y = 0; y < m->h; y++) {
                    const BYTE* row = st > 0 ? p + (size_t)y * ast : p + (size_t)(m->h - 1 - y) * ast;
                    memcpy(dst + (size_t)y * m->w * 4, row, m->w * 4);
                }
                ok = 1;
            }
            b->Unlock();
        }
    }
    b->Release();
    s->Release();
    return ok;
}

// 1 = frame in dst (w*h*4, from top), 0 = fine of the video, <0 = error (HRESULT in the ts if needed),
// 2 = dimensions changed (new w/h, no frame), 3 = dimensions changed and frame already written to dst.
int retrorbis_mf_read(void* hh, unsigned char* dst, int cap, long long* ts, int* w, int* h) {
    RetrOrbisMf* m = (RetrOrbisMf*)hh;
    for (int guard = 0; guard < 64; guard++) {
        DWORD idx = 0, flags = 0;
        LONGLONG t = 0;
        IMFSample* s = 0;
        HRESULT hr = m->r->ReadSample(kFirstVideo, 0, &idx, &flags, &t, &s);
        if (FAILED(hr)) { if (s) s->Release(); *ts = (long long)hr; return -1; }
        if (flags & 0x2 /* MF_SOURCE_READERF_ENDOFSTREAM */) { if (s) s->Release(); return 0; }
        if (flags & 0x20 /* MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED */) {
            read_type(m);
            *w = (int)m->w; *h = (int)m->h;
            if (!s) return 2;
            if ((long long)m->w * m->h * 4 > (long long)cap) { s->Release(); return 2; }
            if (!copy_sample(m, s, dst)) return 2;
            *ts = (long long)t;
            return 3;
        }
        if (!s) continue;
        if ((long long)m->w * m->h * 4 > (long long)cap) { s->Release(); return -2; }
        if (!copy_sample(m, s, dst)) return -3;
        *ts = (long long)t;
        return 1;
    }
    return -4;
}

int retrorbis_mf_seek(void* hh, long long t) {
    RetrOrbisMf* m = (RetrOrbisMf*)hh;
    PROPVARIANT pv;
    memset(&pv, 0, sizeof(pv));
    pv.vt = VT_I8;
    pv.hVal.QuadPart = t;
    return (int)m->r->SetCurrentPosition(kNull, pv);
}

void retrorbis_mf_close(void* hh) {
    RetrOrbisMf* m = (RetrOrbisMf*)hh;
    if (!m) return;
    if (m->r) m->r->Release();
    HeapFree(GetProcessHeap(), 0, m);
}
}
