// The starter: Broforce loads "version.dll" when it opens. This one stands next to the game, hands
// every real call on to Windows' own version.dll, and, once the game is up, lets Momo's player in
// (MomoBro.dll, next to it). It changes no file of the game. Delete both and the game is as before.
#include <windows.h>

#define F(n) __pragma(comment(linker, "/EXPORT:" #n "=C:\\Windows\\System32\\version." #n))
F(GetFileVersionInfoA) F(GetFileVersionInfoByHandle) F(GetFileVersionInfoExA) F(GetFileVersionInfoExW)
F(GetFileVersionInfoSizeA) F(GetFileVersionInfoSizeExA) F(GetFileVersionInfoSizeExW) F(GetFileVersionInfoSizeW)
F(GetFileVersionInfoW) F(VerFindFileA) F(VerFindFileW) F(VerInstallFileA) F(VerInstallFileW)
F(VerLanguageNameA) F(VerLanguageNameW) F(VerQueryValueA) F(VerQueryValueW)

static HMODULE me;
static char dll[MAX_PATH];

static DWORD WINAPI go(LPVOID x) {
    (void)x;
    HMODULE m = 0;
    for (int i = 0; i < 1200 && !(m = GetModuleHandleA("mono.dll")); i++) Sleep(100);
    if (!m) return 0;
#define G(t, n, a) t(*n) a = (t(*) a)GetProcAddress(m, #n)
    G(void *, mono_get_root_domain, (void));
    G(void *, mono_thread_attach, (void *));
    G(void, mono_thread_detach, (void *));
    G(void *, mono_image_loaded, (const char *));
    G(void *, mono_domain_assembly_open, (void *, const char *));
    G(void *, mono_assembly_get_image, (void *));
    G(void *, mono_class_from_name, (void *, const char *, const char *));
    G(void *, mono_class_get_method_from_name, (void *, const char *, int));
    G(void *, mono_runtime_invoke, (void *, void *, void **, void **));
    if (!mono_get_root_domain || !mono_thread_attach || !mono_thread_detach || !mono_image_loaded || !mono_domain_assembly_open || !mono_assembly_get_image || !mono_class_from_name || !mono_class_get_method_from_name || !mono_runtime_invoke) return 0;
    for (int i = 0; i < 1200 && !mono_get_root_domain(); i++) Sleep(100);
    if (!mono_get_root_domain()) return 0;
    // (the game's own code first, and a moment for it to settle)
    Sleep(4000);
    void *t = mono_thread_attach(mono_get_root_domain());
    for (int i = 0; i < 600 && !mono_image_loaded("Assembly-CSharp"); i++) Sleep(100);
    if (mono_image_loaded("Assembly-CSharp")) {
        void *a = mono_domain_assembly_open(mono_get_root_domain(), dll);
        void *k = a ? mono_class_from_name(mono_assembly_get_image(a), "Momo", "Start") : 0;
        void *f = k ? mono_class_get_method_from_name(k, "Go", 0) : 0;
        void *bad = 0;
        if (f) mono_runtime_invoke(f, 0, 0, &bad);
    }
    mono_thread_detach(t);
    return 0;
}

BOOL WINAPI DllMain(HINSTANCE h, DWORD why, LPVOID x) {
    (void)x;
    if (why == DLL_PROCESS_ATTACH) {
        char exe[MAX_PATH];
        me = h;
        DisableThreadLibraryCalls(h);
        GetModuleFileNameA(0, exe, MAX_PATH);
        char *n = exe;
        for (char *p = exe; *p; p++) if (*p == '\\') n = p + 1;
        // (only in Broforce)
        if (CompareStringA(LOCALE_INVARIANT, NORM_IGNORECASE, n, 8, "Broforce", 8) != CSTR_EQUAL) return TRUE;
        DWORD k = GetModuleFileNameA(h, dll, MAX_PATH - 16);
        while (k && dll[k - 1] != '\\') k--;
        lstrcpyA(dll + k, "MomoBro.dll");
        HANDLE t = CreateThread(0, 0, go, 0, 0, 0);
        if (t) CloseHandle(t);
    }
    return TRUE;
}
