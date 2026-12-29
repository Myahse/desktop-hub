// The game's window while Momo plays. Minimised, the game stands still (and still takes three cores), so a
// minimised window is put beside the screen instead: you don't see it, he plays on. A click on it in the
// taskbar brings it back.
using System;
using System.Runtime.InteropServices;

namespace Momo
{
    public static class Window1
    {
        delegate bool Each(IntPtr w, IntPtr l);
        struct Rect { public int l, t, r, b; }
        [DllImport("user32.dll")] static extern bool EnumWindows(Each e, IntPtr l);
        [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr w, out uint p);
        [DllImport("kernel32.dll")] static extern uint GetCurrentProcessId();
        [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr w);
        [DllImport("user32.dll")] static extern bool IsIconic(IntPtr w);
        [DllImport("user32.dll")] static extern bool ShowWindow(IntPtr w, int n);
        [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr w, out Rect r);
        [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr w, IntPtr after, int x, int y, int cx, int cy, uint f);
        [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();

        static IntPtr own;
        static bool away;
        static int x, y;
        static uint me;
        static bool Look(IntPtr w, IntPtr l)
        {
            uint p;
            GetWindowThreadProcessId(w, out p);
            if (p == me && IsWindowVisible(w)) { own = w; return false; }
            return true;
        }

        public static bool Front { get { return own != IntPtr.Zero && GetForegroundWindow() == own; } }

        [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr w);
        [DllImport("user32.dll")] static extern int GetWindowTextLengthW(IntPtr w);
        static bool sent;
        static IntPtr next;
        static bool Next(IntPtr w, IntPtr l)
        {
            uint p;
            GetWindowThreadProcessId(w, out p);
            if (p == me || !IsWindowVisible(w) || IsIconic(w) || GetWindowTextLengthW(w) == 0) return true;
            next = w;
            return false;
        }

        /// He trains by himself: once, at the start, the game goes behind your windows and yours is in front again.
        public static void Behind()
        {
            if (sent || own == IntPtr.Zero) return;
            sent = true;
            bool front = Front;
            SetWindowPos(own, (IntPtr)1, 0, 0, 0, 0, 0x0001 | 0x0002 | 0x0010 | 0x4000);
            if (!front) return;
            next = IntPtr.Zero;
            EnumWindows(Next, IntPtr.Zero);
            if (next != IntPtr.Zero) SetForegroundWindow(next);
        }
        public static void Again() { sent = false; }

        /// Once in a while, from the second thread (the game's own stands still while it is minimised).
        public static void Tend(bool plays)
        {
            if (own == IntPtr.Zero) { me = GetCurrentProcessId(); EnumWindows(Look, IntPtr.Zero); if (own == IntPtr.Zero) return; }
            const uint quiet = 0x0001 | 0x0010 | 0x4000; // no size, not active, don't wait
            if (plays && IsIconic(own))
            {
                ShowWindow(own, 4);
                Rect r;
                GetWindowRect(own, out r);
                if (!away) { x = r.l; y = r.t; }
                away = true;
                SetWindowPos(own, (IntPtr)1, -12000, y, 0, 0, quiet);
            }
            else if (away && (Front || !plays))
            {
                away = false;
                SetWindowPos(own, Front ? IntPtr.Zero : (IntPtr)1, x, y, 0, 0, quiet);
                if (!Front) ShowWindow(own, 7); // minimised, as you left it
            }
        }
    }
}
