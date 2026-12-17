import { useCallback, useEffect, useRef, useState } from "react";
import { api } from "@/lib/api";
import type { SystemNotificationBadge } from "@/lib/types";

const POLL_MS = 8000;

export function useSystemNotifications(enabled = true) {
  const [badges, setBadges] = useState<SystemNotificationBadge[]>([]);
  const [access, setAccess] = useState<string>("unknown");
  const requested = useRef(false);

  const refresh = useCallback(async () => {
    if (!enabled) return;
    try {
      const snap = await api.getSystemNotifications();
      setAccess(snap.access);
      setBadges(snap.badges);
      if (snap.access !== "Allowed" && !requested.current) {
        requested.current = true;
        const next = await api.requestSystemNotificationAccess();
        setAccess(next);
        if (next === "Allowed") {
          const again = await api.getSystemNotifications();
          setBadges(again.badges);
        }
      }
    } catch {
      setBadges([]);
    }
  }, [enabled]);

  const clearApp = useCallback(
    async (badge: SystemNotificationBadge) => {
      try {
        await api.clearSystemAppNotifications(badge.appId, badge.notificationIds);
        setBadges((prev) => prev.filter((item) => item.appId !== badge.appId));
        void refresh();
      } catch {
        /* keep badge visible */
      }
    },
    [refresh],
  );

  useEffect(() => {
    if (!enabled) {
      setBadges([]);
      return;
    }
    void refresh();
    const timer = window.setInterval(() => void refresh(), POLL_MS);
    return () => window.clearInterval(timer);
  }, [enabled, refresh]);

  return { badges, access, refresh, clearApp };
}
