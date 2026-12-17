import { useMemo } from "react";
import type { SystemNotificationBadge } from "@/lib/types";

export type IslandBadge = {
  id: string;
  label: string;
  icon?: string;
  glyph?: string;
  count: number;
  onClick: () => void;
};

type Options = {
  unreadMail: number;
  onOpenMail: () => void;
  systemBadges: SystemNotificationBadge[];
  onClearSystemBadge: (badge: SystemNotificationBadge) => void;
};

export function useIslandBadges({
  unreadMail,
  onOpenMail,
  systemBadges,
  onClearSystemBadge,
}: Options): IslandBadge[] {
  return useMemo(() => {
    const badges: IslandBadge[] = [];

    for (const badge of systemBadges) {
      badges.push({
        id: `sys-${badge.appId}`,
        label:
          badge.count === 1
            ? `${badge.appName}: 1 notification`
            : `${badge.appName}: ${badge.count} notifications`,
        icon: badge.icon ?? undefined,
        glyph: badge.icon ? undefined : badge.appName.slice(0, 1).toUpperCase() || "?",
        count: badge.count,
        onClick: () => onClearSystemBadge(badge),
      });
    }

    if (unreadMail > 0) {
      badges.push({
        id: "mail",
        label: unreadMail === 1 ? "1 unread email" : `${unreadMail} unread emails`,
        glyph: "✉",
        count: unreadMail,
        onClick: onOpenMail,
      });
    }

    return badges;
  }, [unreadMail, onOpenMail, systemBadges, onClearSystemBadge]);
}
