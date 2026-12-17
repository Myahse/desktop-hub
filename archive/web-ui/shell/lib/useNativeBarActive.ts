import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api } from "@/lib/api";

/**
 * Whether the native taskbar runs. While it does, it also draws the island at the
 * top of the screen, so the web layer steps aside for both.
 */
export function useNativeBarActive(): boolean {
  const [active, setActive] = useState(false);
  useEffect(() => {
    let alive = true;
    let off: (() => void) | undefined;
    void api
      .nativeBarActive()
      .then((on) => {
        if (alive) setActive(on);
      })
      .catch(() => undefined);
    void listen<{ active: boolean }>("native-bar-state", (e) => setActive(e.payload.active)).then((unlisten) => {
      if (alive) off = unlisten;
      else unlisten();
    });
    return () => {
      alive = false;
      off?.();
    };
  }, []);
  return active;
}
