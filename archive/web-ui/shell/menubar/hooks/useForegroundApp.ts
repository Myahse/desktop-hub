import { useEffect, useState } from "react";
import { api } from "@/lib/api";
import type { ForegroundApp } from "@/lib/types";

const POLL_MS = 1000;

function sameApp(a: ForegroundApp | null, b: ForegroundApp) {
  return a?.name === b.name && a.hwnd === b.hwnd && a.fullscreen === b.fullscreen;
}

/** The app in front, for the menu bar's bold app name and app menu. */
export function useForegroundApp(enabled: boolean) {
  const [app, setApp] = useState<ForegroundApp | null>(null);

  useEffect(() => {
    if (!enabled) return;
    let alive = true;
    const poll = async () => {
      try {
        const next = await api.menubarForegroundApp();
        if (alive) setApp((prev) => (sameApp(prev, next) ? prev : next));
      } catch {
        // Keep the last known app; the next poll will try again.
      }
    };
    void poll();
    const timer = window.setInterval(() => void poll(), POLL_MS);
    return () => {
      alive = false;
      window.clearInterval(timer);
    };
  }, [enabled]);

  return app;
}
