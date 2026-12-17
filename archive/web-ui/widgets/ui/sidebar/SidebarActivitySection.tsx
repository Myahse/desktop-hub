import type { IslandActivity } from "@/shell/dynamic-island/activities/types";
import {
  formatDownloadProgress,
  formatEta,
  formatSpeed,
} from "@/shell/dynamic-island/lib/downloadFormat";

const KIND_ICON: Record<string, string> = {
  media: "🎵",
  download: "⬇",
  call: "📞",
  timer: "⏱",
  gaming: "🎮",
  system: "⚙",
  notification: "🔔",
  hardware: "🔌",
};

type Props = {
  activities: IslandActivity[];
  activeId?: string | null;
};

function activityIcon(activity: IslandActivity): string {
  if (activity.icon && activity.icon.length <= 2) return activity.icon;
  return KIND_ICON[activity.kind] ?? "●";
}

export function SidebarActivitySection({ activities, activeId }: Props) {
  const sorted = [...activities].sort((a, b) => b.priority - a.priority);

  if (sorted.length === 0) {
    return <p className="wp-section__empty">Nothing active right now.</p>;
  }

  return (
    <ul className="wp-activity-list">
      {sorted.map((activity) => {
        const isActive = activity.id === activeId;
        const indeterminate = Boolean(activity.progress?.indeterminate);
        const pct = activity.progress?.value;
        const received = activity.progress?.receivedBytes ?? 0;
        const total = activity.progress?.totalBytes;
        const speedBps = activity.progress?.speedBps;
        const etaSec = activity.progress?.etaSec;
        const showBar = indeterminate || (pct != null && pct > 0);
        const isDownload = activity.kind === "download";
        const downloadMeta = isDownload
          ? [
              formatSpeed(speedBps) || null,
              formatEta(etaSec) || null,
              formatDownloadProgress(received, total),
            ].filter(Boolean).join(" · ")
          : "";

        return (
          <li key={activity.id}>
            <div
              className={`wp-activity-item${isActive ? " is-active" : ""}${activity.state === "critical" ? " is-critical" : ""}${activity.state === "warning" ? " is-warn" : ""}`}
            >
              <span className="wp-activity-item__icon" aria-hidden="true">
                {activityIcon(activity)}
              </span>
              <div className="wp-activity-item__body">
                <div className="wp-activity-item__row">
                  <span className="wp-activity-item__title">{activity.title}</span>
                  {activity.source ? (
                    <span className="wp-activity-item__source">{activity.source}</span>
                  ) : null}
                </div>
                {downloadMeta || activity.subtitle ? (
                  <span className="wp-activity-item__subtitle">
                    {downloadMeta || activity.subtitle}
                  </span>
                ) : null}
                {showBar ? (
                  <>
                    <div
                      className={`wp-activity-item__bar${indeterminate ? " wp-activity-item__bar--indeterminate" : ""}`}
                      aria-hidden="true"
                    >
                      {indeterminate ? (
                        <span className="wp-activity-item__fill wp-activity-item__fill--indeterminate" />
                      ) : (
                        <span
                          className="wp-activity-item__fill"
                          style={{ width: `${Math.min(100, pct ?? 0)}%` }}
                        />
                      )}
                    </div>
                    <span className="wp-activity-item__pct">
                      {indeterminate
                        ? "Downloading…"
                        : `${Math.round(pct ?? 0)}%`}
                    </span>
                  </>
                ) : null}
              </div>
            </div>
          </li>
        );
      })}
    </ul>
  );
}
