import { useCallback, useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api } from "@/lib/api";
import type { ShellTopBarMode } from "@/lib/types";

function normalizeMode(value: string | undefined): ShellTopBarMode {
  return value === "minimal_bar" ? "minimal_bar" : "dynamic_island";
}

export function useShellTopBar() {
  const [mode, setMode] = useState<ShellTopBarMode>("dynamic_island");

  const refresh = useCallback(async () => {
    try {
      const pin = await api.getPinSettings();
      setMode(normalizeMode(pin.top_bar));
    } catch {
      setMode("dynamic_island");
    }
  }, []);

  useEffect(() => {
    void refresh();
    let disposed = false;
    let unlisten: (() => void) | undefined;
    void listen("shell-top-bar-changed", () => {
      if (!disposed) void refresh();
    }).then((fn) => {
      unlisten = fn;
    });
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, [refresh]);

  const setTopBar = useCallback(async (next: ShellTopBarMode) => {
    setMode(next);
    try {
      const pin = await api.setShellTopBar(next);
      setMode(normalizeMode(pin.top_bar));
    } catch {
      await refresh();
    }
  }, [refresh]);

  return { topBarMode: mode, setTopBar };
}
