import { useEffect, useState } from "react";
import { api } from "@/lib/api";
import type { NetworkStatus } from "@/lib/types";

/** Lightweight network poll for activity sync (~5s). */
export function useShellNetwork(enabled = true) {
  const [network, setNetwork] = useState<NetworkStatus | null>(null);

  useEffect(() => {
    if (!enabled) return;

    let alive = true;
    const poll = async () => {
      try {
        const status = await api.getNetworkStatus();
        if (alive) setNetwork(status);
      } catch {
        if (alive) setNetwork(null);
      }
    };

    void poll();
    const timer = window.setInterval(() => void poll(), 5000);
    return () => {
      alive = false;
      window.clearInterval(timer);
    };
  }, [enabled]);

  return network;
}
