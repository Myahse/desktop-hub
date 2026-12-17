import type { SystemStats } from "@/lib/types";
import { IslandControlsStrip } from "@/shell/dynamic-island/components/IslandControlsStrip";
import type { IslandPinMode } from "@/shell/dynamic-island/types/behavior";
import { BoltIcon, SlidersIcon } from "@/shell/icons";

type Props = {
  time: string;
  date: string;
  battery: string | null;
  charging?: boolean;
  /** null until the first network poll answers, so "unknown" never reads as offline. */
  connected: boolean | null;
  wifi: boolean;
  bars: number;
  stats: SystemStats | null;
  agentStatus: string;
  agentDetail?: string;
  voiceListening?: boolean;
  pinMode: IslandPinMode;
  expanded: boolean;
  controlsOpen: boolean;
  onToggleControls: () => void;
  onToggleExpanded: () => void;
};

function miniStats(stats: SystemStats | null) {
  if (!stats) return null;
  const parts = [`CPU ${Math.round(stats.cpu_pct)}%`];
  if (stats.gpu_pct != null) parts.push(`GPU ${Math.round(stats.gpu_pct)}%`);
  if (stats.gpu_temp_c != null) parts.push(`${Math.round(stats.gpu_temp_c)}°C`);
  return parts.join(" · ");
}

export function DynamicIslandIdle({
  time,
  date,
  battery,
  charging = false,
  connected,
  wifi,
  bars,
  stats,
  agentStatus,
  agentDetail,
  voiceListening = false,
  pinMode,
  expanded,
  controlsOpen,
  onToggleControls,
  onToggleExpanded,
}: Props) {
  const agentLabel = agentDetail?.trim() || agentStatus;
  const perf = miniStats(stats);
  const pinLabel =
    pinMode === "performance" ? "Performance pinned" : pinMode === "network" ? "Network pinned" : "Pin mode";

  return (
    <div
      className={`di-hub di-hub--idle${expanded ? " is-expanded" : ""}${controlsOpen ? " is-open" : ""}${voiceListening ? " is-listening" : ""}${pinMode !== "none" ? " is-pinned" : ""}`}
      onClick={onToggleExpanded}
      onKeyDown={(e) => {
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          onToggleExpanded();
        }
      }}
      role="button"
      tabIndex={0}
      aria-expanded={expanded}
    >
      <div className="di-hub__layers">
        {/* At rest the pill shows the time, and the battery on a laptop. */}
        <div className={`di-hub__layer di-hub__layer--compact${expanded ? " is-hidden" : " is-visible"}`}>
          <span className="di-pill">
            {voiceListening ? <span className="di-hub__idle-agent-dot" aria-label="Voice agent listening" /> : null}
            {pinMode !== "none" ? <span className="di-hub__idle-pin" title={pinLabel} aria-label={pinLabel} /> : null}
            <span className="di-pill__time">{time}</span>
            {battery ? (
              <span className="di-pill__battery">
                {charging ? <BoltIcon size={10} aria-label="Charging" /> : null}
                {battery}
              </span>
            ) : null}
          </span>
        </div>
        <div className={`di-hub__layer di-hub__layer--expanded${expanded ? " is-visible" : " is-hidden"}`}>
          <div className="di-hub__idle-stack">
            <span className="di-hub__idle-time di-hub__idle-time--hero">{time}</span>
            <div className="di-hub__idle-meta di-hub__idle-meta--open">
              <span className="di-hub__idle-date">{date}</span>
              {battery ? (
                <span className="di-hub__idle-stat">
                  {battery}
                  {charging ? <BoltIcon size={11} aria-label="Charging" /> : null}
                </span>
              ) : null}
              {perf ? <span className="di-hub__idle-stat di-hub__idle-perf">{perf}</span> : null}
              {connected !== null ? (
                <span className={`di-hub__idle-stat di-hub__idle-net${connected ? " is-online" : ""}`}>
                  <span className={`macbar__wifi${connected ? "" : " is-off"}`} data-bars={bars}>
                    <i /><i /><i />
                  </span>
                  {!connected ? <span className="di-hub__idle-net-label">Offline</span> : wifi ? null : (
                    <span className="di-hub__idle-net-label">LAN</span>
                  )}
                </span>
              ) : null}
              <span className="macbar__agent macbar__agent--idle" title={agentLabel}>
                <span className="macbar__agent-dot" aria-hidden="true" />
                <span className="macbar__agent-label">{agentLabel}</span>
              </span>
            </div>
            <IslandControlsStrip />
          </div>
        </div>
      </div>
      <button
        type="button"
        className={`di-hub__gear di-hub__gear--idle${controlsOpen ? " is-open" : ""}${expanded ? " is-visible" : ""}`}
        title={controlsOpen ? "Close Control Center" : "Control Center"}
        aria-label={controlsOpen ? "Close Control Center" : "Control Center"}
        aria-expanded={controlsOpen}
        onClick={(e) => {
          e.stopPropagation();
          onToggleControls();
        }}
      >
        <SlidersIcon size={15} />
      </button>
    </div>
  );
}
