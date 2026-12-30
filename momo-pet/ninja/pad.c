// Momo's controller for Mini Ninjas: this file stands where the game looks for the controller part of Windows.
// Without Momo it hands everything on to the real one. No file of the game is changed.
#define COBJMACROS
#include <windows.h>
#include <d3d9.h>
#define DIRECTINPUT_VERSION 0x0800
#include <dinput.h>
#define AWAY (-12000) // beside the screen: he plays there, you never see the window
typedef struct { WORD buttons; BYTE lt, rt; SHORT lx, ly, rx, ry; } Pad;
typedef struct { DWORD packet; Pad pad; } State;
typedef struct { DWORD magic, wanted, tick, reads, windowed; Pad pad; DWORD hwnd, creates, hr, fixed, bad, stops[16], frames, snap, snaphr, scenes, size, gave, lists; } Shared;
static Shared *sh; static HMODULE real; static DWORD packet; static Pad last;
typedef DWORD (WINAPI *Get)(DWORD, State *); typedef DWORD (WINAPI *Set)(DWORD, void *);
static FARPROC Real(int n) {
    if (!real) { char p[MAX_PATH]; UINT l = GetSystemDirectoryA(p, MAX_PATH - 20); lstrcpyA(p + l, "\\xinput1_3.dll"); real = LoadLibraryA(p); }
    return real ? GetProcAddress(real, (char *)(size_t)n) : 0;
}
// "wanted" is renewed by Momo; three seconds of silence and the pad is let go
static BOOL Mine(void) { return sh && sh->wanted && GetTickCount() - sh->tick < 3000; }
DWORD WINAPI PadGet(DWORD i, State *s) {
    if (sh) sh->reads++;
    if (i == 0 && Mine()) {
        Pad p = sh->pad;
        if (memcmp(&p, &last, sizeof p)) { last = p; packet++; }
        s->packet = packet + 1000; s->pad = p; return 0;
    }
    { Get g = (Get)Real(2); return g ? g(i, s) : ERROR_DEVICE_NOT_CONNECTED; }
}
DWORD WINAPI PadSet(DWORD i, void *v) { if (i == 0 && Mine()) return 0; { Set g = (Set)Real(3); return g ? g(i, v) : ERROR_DEVICE_NOT_CONNECTED; } }

// Behind your windows the game would fall asleep: it is told that it is still in front. Your mouse stays yours.
static HWND own; static WNDPROC was; static HWND (WINAPI *front)(void); static BOOL (WINAPI *setpos)(int, int); static BOOL (WINAPI *clip)(const RECT *); static HWND (WINAPI *active)(void), (WINAPI *focus)(void); static BOOL (WINAPI *tofront)(HWND); static SHORT (WINAPI *keys)(int);
static BOOL Behind(void) { return own && GetForegroundWindow() != own; }
static HWND WINAPI MyFront(void) { return own ? own : front(); }
static HWND WINAPI MyActive(void) { return own ? own : active(); }
static HWND WINAPI MyFocus(void) { return own ? own : focus(); }
static BOOL WINAPI MyPos(int x, int y) { return Behind() ? TRUE : setpos(x, y); }
static BOOL WINAPI MyClip(const RECT *r) { return Behind() ? TRUE : clip(r); }
static BOOL WINAPI MyToFront(HWND w) { return TRUE; }
static SHORT WINAPI MyKeys(int k) { return Behind() ? 0 : keys(k); }
static LRESULT CALLBACK MyProc(HWND w, UINT m, WPARAM a, LPARAM b) {
    if (m == WM_ACTIVATEAPP && !a || m == WM_ACTIVATE && !LOWORD(a) || m == WM_KILLFOCUS || m == WM_NCACTIVATE && !a) return m == WM_NCACTIVATE;
    return CallWindowProcA(was, w, m, a, b);
}

// in a window while Momo plays, so that it can stay behind yours
typedef HRESULT (WINAPI *Create)(IDirect3D9 *, UINT, D3DDEVTYPE, HWND, DWORD, D3DPRESENT_PARAMETERS *, IDirect3DDevice9 **);
typedef HRESULT (WINAPI *Reset)(IDirect3DDevice9 *, D3DPRESENT_PARAMETERS *);
static Create create; static Reset reset; static IDirect3D9 *(WINAPI *make)(UINT);
static void Swap(void **at, void *to, void **was) { DWORD o; if (*at == to) return; *was = *at; VirtualProtect(at, 4, PAGE_EXECUTE_READWRITE, &o); *at = to; VirtualProtect(at, 4, o, &o); }
static void Win(D3DPRESENT_PARAMETERS *p) { p->Windowed = TRUE; p->FullScreen_RefreshRateInHz = 0; p->BackBufferFormat = D3DFMT_UNKNOWN; if (p->BackBufferCount > 1) p->BackBufferCount = 1; }
static HRESULT WINAPI MyReset(IDirect3DDevice9 *d, D3DPRESENT_PARAMETERS *p) { Win(p); return reset(d, p); }
// what is on the game's own picture, small (640 x 400), when Momo asks for it
static void Snap(IDirect3DDevice9 *d, IDirect3DSurface9 *b) {
    IDirect3DSurface9 *t = 0, *m = 0; D3DLOCKED_RECT l; HRESULT h; int y;
    h = IDirect3DDevice9_CreateRenderTarget(d, 640, 400, D3DFMT_X8R8G8B8, D3DMULTISAMPLE_NONE, 0, FALSE, &t, 0);
    if (SUCCEEDED(h)) h = IDirect3DDevice9_StretchRect(d, b, 0, t, 0, D3DTEXF_LINEAR);
    if (SUCCEEDED(h)) h = IDirect3DDevice9_CreateOffscreenPlainSurface(d, 640, 400, D3DFMT_X8R8G8B8, D3DPOOL_SYSTEMMEM, &m, 0);
    if (SUCCEEDED(h)) h = IDirect3DDevice9_GetRenderTargetData(d, t, m);
    if (SUCCEEDED(h)) h = IDirect3DSurface9_LockRect(m, &l, 0, D3DLOCK_READONLY);
    if (SUCCEEDED(h)) { for (y = 0; y < 400; y++) memcpy((BYTE *)sh + 4096 + y * 2560, (BYTE *)l.pBits + y * l.Pitch, 2560); IDirect3DSurface9_UnlockRect(m); }
    if (m) IDirect3DSurface9_Release(m); if (t) IDirect3DSurface9_Release(t);
    sh->snaphr = h; sh->snap = 0;
}
// (when the last of a picture is drawn. Not at "Present": Steam's overlay stands there, and the two would call each other for ever)
typedef HRESULT (WINAPI *End)(IDirect3DDevice9 *);
static End end;
static HRESULT WINAPI MyEnd(IDirect3DDevice9 *d) {
    HRESULT h = end(d);
    if (sh) {
        IDirect3DSurface9 *t = 0; D3DSURFACE_DESC z;
        sh->scenes++;
        if (sh->snap && SUCCEEDED(IDirect3DDevice9_GetRenderTarget(d, 0, &t))) {
            if (SUCCEEDED(IDirect3DSurface9_GetDesc(t, &z))) { sh->size = z.Width << 16 | z.Height; if (z.Width >= 640 && z.Width > z.Height) Snap(d, t); }
            IDirect3DSurface9_Release(t);
        }
    }
    return h;
}
static HRESULT WINAPI MyCreate(IDirect3D9 *t, UINT a, D3DDEVTYPE y, HWND w, DWORD f, D3DPRESENT_PARAMETERS *p, IDirect3DDevice9 **o) {
    HRESULT h; Win(p); h = create(t, a, y, w, f, p, o);
    if (sh) { sh->hwnd = (DWORD)(p->hDeviceWindow ? p->hDeviceWindow : w); sh->creates++; sh->hr = h; }
    if (!own) { own = p->hDeviceWindow ? p->hDeviceWindow : w; was = (WNDPROC)SetWindowLongA(own, GWL_WNDPROC, (LONG)MyProc); SetWindowPos(own, HWND_BOTTOM, AWAY, 0, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS); PostMessageA(own, WM_ACTIVATEAPP, 1, 0); PostMessageA(own, WM_ACTIVATE, 1, 0); PostMessageA(own, WM_SETFOCUS, 0, 0); }
    if (SUCCEEDED(h)) Swap((void **)&(*o)->lpVtbl->Reset, MyReset, (void **)&reset), Swap((void **)&(*o)->lpVtbl->EndScene, MyEnd, (void **)&end);
    return h;
}
// from its first moment under your windows: never in front, never taking the keyboard
static HWND (WINAPI *make1)(DWORD, LPCSTR, LPCSTR, DWORD, int, int, int, int, HWND, HMENU, HINSTANCE, void *); static BOOL (WINAPI *show)(HWND, int); static BOOL (WINAPI *place)(HWND, HWND, int, int, int, int, UINT); static BOOL (WINAPI *movew)(HWND, int, int, int, int, BOOL); static HWND (WINAPI *setfocus)(HWND);
static HWND WINAPI MyWindow(DWORD x, LPCSTR c, LPCSTR n, DWORD s, int a, int b, int w, int h, HWND p, HMENU m, HINSTANCE i, void *v) {
    HWND r = make1((x & ~WS_EX_TOPMOST) | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, c, n, s & ~WS_VISIBLE, s & WS_CHILD ? a : AWAY, b, w, h, p, m, i, v);
    if (r && s & WS_VISIBLE) SetWindowPos(r, HWND_BOTTOM, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
    return r;
}
static BOOL WINAPI MyShow(HWND w, int n) { return SetWindowPos(w, HWND_BOTTOM, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | (n ? SWP_SHOWWINDOW : SWP_HIDEWINDOW)); }
static BOOL WINAPI MyPlace(HWND w, HWND z, int a, int b, int c, int d, UINT f) { return place(w, HWND_BOTTOM, AWAY, b, c, d, (f & ~SWP_NOZORDER) | SWP_NOACTIVATE); }
static BOOL WINAPI MyMove(HWND w, int a, int b, int c, int d, BOOL r) { return movew(w, AWAY, b, c, d, r); }
static HWND WINAPI MySetFocus(HWND w) { return w; }
// should Windows put the game in front all the same: at once back to the window you were in
static BOOL CALLBACK Next(HWND w, LPARAM to) {
    char n[80]; DWORD p; LONG x = GetWindowLongA(w, GWL_EXSTYLE);
    if (w == own || !IsWindowVisible(w) || IsIconic(w) || x & (WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW) || !GetWindowTextLengthA(w)) return TRUE;
    GetWindowThreadProcessId(w, &p); GetClassNameA(w, n, 80);
    if (p == GetCurrentProcessId() || !lstrcmpA(n, "Progman")) return TRUE;
    *(HWND *)to = w; return FALSE;
}
// nobody hears it either: the game's own sound library is asked to be quiet (nothing changes in Windows' mixer)
static void Quiet(void) {
    static void (__cdecl *gain)(int, float); static HMODULE al;
    if (!al && (al = GetModuleHandleA("openal32.dll"))) gain = (void (__cdecl *)(int, float))GetProcAddress(al, "alListenerf");
    if (gain) gain(0x100A, 0.0f);
}
static DWORD WINAPI Guard(void *v) {
    HWND last1 = 0, f; DWORD told = 0, silent = 0, n = 0;
    for (;; Sleep(15)) {
        DWORD p = 0;
        // out of sight, so it must never stay on alone: a minute without a word from Momo (three before the first) and it closes
        // (counted in rounds, not by the clock: a laptop that slept is no silence)
        if (sh) { if (sh->tick != told) { told = sh->tick; silent = 0; } else if (++silent > (sh->wanted ? 3800u : 11500u)) TerminateProcess(GetCurrentProcess(), 0); }
        if (++n % 16 == 0) Quiet();
         f = GetForegroundWindow(); if (f) GetWindowThreadProcessId(f, &p);
        if (f && p != GetCurrentProcessId()) { last1 = f; continue; }
        if (!f) continue;
        if (!last1 || !IsWindowVisible(last1) || IsIconic(last1)) { last1 = 0; EnumWindows(Next, (LPARAM)&last1); }
        if (last1) { SetForegroundWindow(last1); if (sh) sh->gave++; }
    }
}
// The game takes a controller only when Windows lists one with exactly this name: Momo's is added to the list.
typedef HRESULT (WINAPI *List)(IDirectInput8A *, DWORD, LPDIENUMDEVICESCALLBACKA, void *, DWORD);
static List list; static HRESULT (WINAPI *input)(HINSTANCE, DWORD, REFIID, void **, IUnknown *);
static HRESULT WINAPI MyList(IDirectInput8A *d, DWORD k, LPDIENUMDEVICESCALLBACKA f, void *v, DWORD g) {
    static const GUID his = { 0x4d6f6d6f, 0x5061, 0x6421, { 1, 2, 3, 4, 5, 6, 7, 8 } };
    HRESULT h = list(d, k, f, v, g); DIDEVICEINSTANCEA i;
    if (sh) sh->lists++;
    ZeroMemory(&i, sizeof i); i.dwSize = sizeof i; i.guidInstance = his; i.guidProduct = his; i.dwDevType = 0x10000 | 2 << 8 | DI8DEVTYPE_GAMEPAD;
    lstrcpyA(i.tszInstanceName, "*xbox*"); lstrcpyA(i.tszProductName, i.tszInstanceName);
    if (k == DI8DEVCLASS_ALL || k == DI8DEVCLASS_GAMECTRL) f(&i, v);
    return h;
}
static HRESULT WINAPI MyInput(HINSTANCE i, DWORD v, REFIID r, void **o, IUnknown *u) { HRESULT h = input(i, v, r, o, u); if (SUCCEEDED(h)) Swap((void **)&((IDirectInput8A *)*o)->lpVtbl->EnumDevices, MyList, (void **)&list); return h; }
static IDirect3D9 *WINAPI MyMake(UINT v) { IDirect3D9 *d = make(v); if (d) Swap((void **)&d->lpVtbl->CreateDevice, MyCreate, (void **)&create); return d; }
static void Hook(void) {
    BYTE *b = (BYTE *)GetModuleHandleA(0); IMAGE_NT_HEADERS *n = (IMAGE_NT_HEADERS *)(b + ((IMAGE_DOS_HEADER *)b)->e_lfanew);
    IMAGE_IMPORT_DESCRIPTOR *i = (IMAGE_IMPORT_DESCRIPTOR *)(b + n->OptionalHeader.DataDirectory[1].VirtualAddress);
    static const struct { const char *name; void *to, **was; } all[] = { { "Direct3DCreate9", MyMake, (void **)&make }, { "GetForegroundWindow", MyFront, (void **)&front }, { "GetActiveWindow", MyActive, (void **)&active }, { "GetFocus", MyFocus, (void **)&focus },
        { "SetCursorPos", MyPos, (void **)&setpos }, { "ClipCursor", MyClip, (void **)&clip }, { "SetForegroundWindow", MyToFront, (void **)&tofront }, { "GetAsyncKeyState", MyKeys, (void **)&keys },
        { "CreateWindowExA", MyWindow, (void **)&make1 }, { "ShowWindow", MyShow, (void **)&show }, { "SetWindowPos", MyPlace, (void **)&place }, { "MoveWindow", MyMove, (void **)&movew }, { "DirectInput8Create", MyInput, (void **)&input }, { "SetFocus", MySetFocus, (void **)&setfocus } };
    for (; i->Name; i++) {
        DWORD *n1 = (DWORD *)(b + (i->OriginalFirstThunk ? i->OriginalFirstThunk : i->FirstThunk)); void **at = (void **)(b + i->FirstThunk); int k;
        for (; *n1; n1++, at++) if (!(*n1 >> 31)) for (k = 0; k < 14; k++) if (!lstrcmpA((char *)b + *n1 + 2, all[k].name)) Swap(at, all[k].to, all[k].was);
    }
}
// The very first start: the game applies its screen settings before a screen shape was picked, and stops itself (int 3).
// The shape that fits the picture is filled in, and it goes on.
static LONG CALLBACK Shape(EXCEPTION_POINTERS *e) {
    if (e->ExceptionRecord->ExceptionCode == EXCEPTION_BREAKPOINT && e->ContextRecord->Eip == 0x579128) {
        static const float all[4] = { 1.33333f, 1.25f, 1.77778f, 1.6f };
        BYTE *g = *(BYTE **)0x863810; float w = (float)*(int *)(g + 0x80), h = (float)*(int *)(g + 0x84), d, near1 = 99; int i, at = 0;
        for (i = 0; i < 4; i++) { d = h > 0 ? w / h - all[i] : 9; if (d < 0) d = -d; if (d < near1) { near1 = d; at = i; } }
        *(int *)(e->ContextRecord->Esi + 0xE8) = at; e->ContextRecord->Eip++;
        if (sh) sh->fixed++;
        return EXCEPTION_CONTINUE_EXECUTION;
    }
    // (its makers' other checks, left in: the code behind each goes on by itself)
    if (e->ExceptionRecord->ExceptionCode == EXCEPTION_BREAKPOINT && e->ContextRecord->Eip > 0x401000 && e->ContextRecord->Eip < 0x762000) {
        if (sh) { sh->stops[sh->fixed & 15] = e->ContextRecord->Eip; sh->fixed++; }
        e->ContextRecord->Eip++;
        return EXCEPTION_CONTINUE_EXECUTION;
    }
    if (sh && e->ExceptionRecord->ExceptionCode == EXCEPTION_ACCESS_VIOLATION) sh->bad = e->ContextRecord->Eip;
    return EXCEPTION_CONTINUE_SEARCH;
}
// he asked for it just now (a word left lying about for longer counts for nothing: you opened the game yourself)
static BOOL Asked(const char *p) {
    WIN32_FILE_ATTRIBUTE_DATA d; FILETIME n; ULARGE_INTEGER a, b;
    if (!GetFileAttributesExA(p, GetFileExInfoStandard, &d)) return FALSE;
    GetSystemTimeAsFileTime(&n); a.LowPart = n.dwLowDateTime; a.HighPart = n.dwHighDateTime; b.LowPart = d.ftLastWriteTime.dwLowDateTime; b.HighPart = d.ftLastWriteTime.dwHighDateTime;
    return a.QuadPart < b.QuadPart + 3000000000ull; // five minutes
}
BOOL WINAPI DllMain(HINSTANCE h, DWORD why, void *r) {
    if (why == DLL_PROCESS_ATTACH) {
        char p[MAX_PATH]; HANDLE m;
        DisableThreadLibraryCalls(h);
        m = CreateFileMappingA(INVALID_HANDLE_VALUE, 0, PAGE_READWRITE, 0, 4096 + 1024000, "Local\\MomoNinja");
        if (m) sh = (Shared *)MapViewOfFile(m, FILE_MAP_ALL_ACCESS, 0, 0, 0);
        if (sh) sh->magic = 0x4e4d;
        AddVectoredExceptionHandler(1, Shape);
        if (GetEnvironmentVariableA("LOCALAPPDATA", p, 200)) { lstrcatA(p, "\\MomoPet\\ninja\\play"); if (Asked(p)) { if (sh) sh->windowed = 1; Hook(); CloseHandle(CreateThread(0, 0, Guard, 0, 0, 0)); } }
    }
    return TRUE;
}
