import type { StatsDisplayStyle } from "../types";
import type { StatMetric } from "./statsMetrics";
import { Dial } from "./shared";

type ViewProps = {
  metrics: StatMetric[];
  style: StatsDisplayStyle;
};

export function StatsViews({ metrics, style }: ViewProps) {
  switch (style) {
    case "bar":
      return <StatsBarView metrics={metrics} />;
    case "compact":
      return <StatsCompactView metrics={metrics} />;
    case "glass":
      return <StatsGlassView metrics={metrics} />;
    case "minimal":
      return <StatsMinimalView metrics={metrics} />;
    case "terminal":
      return <StatsTerminalView metrics={metrics} />;
    case "dial":
    default:
      return <StatsDialView metrics={metrics} />;
  }
}

function StatsDialView({ metrics }: { metrics: StatMetric[] }) {
  return (
    <div className="dt-stats dt-stats--dial">
      {metrics.map((m) => (
        <Dial
          key={m.id}
          label={m.label}
          pct={m.pct}
          title={[
            m.detail ?? m.label,
            m.secondary === "%" ? `${m.primary}%` : `${m.primary} of ${m.secondary}`,
          ].join(" · ")}
        />
      ))}
    </div>
  );
}

function StatsBarView({ metrics }: { metrics: StatMetric[] }) {
  return (
    <div className="dt-stats dt-stats--bar">
      {metrics.map((m) => (
        <div key={m.id} className="dt-stat-bar">
          <div className="dt-stat-bar__head">
            <span className="dt-stat-bar__label">{m.label}</span>
            <span className="dt-stat-bar__value">
              {m.primary}
              <em>{m.secondary !== "%" ? ` / ${m.secondary}` : m.secondary}</em>
            </span>
          </div>
          <div className="dt-stat-bar__track">
            <div className="dt-stat-bar__fill" style={{ width: `${Math.min(100, m.pct)}%` }} />
          </div>
        </div>
      ))}
    </div>
  );
}

function StatsCompactView({ metrics }: { metrics: StatMetric[] }) {
  return (
    <div className="dt-stats dt-stats--compact">
      {metrics.map((m) => (
        <div key={m.id} className="dt-stat-row">
          <span className="dt-stat-row__label">{m.label}</span>
          <div className="dt-stat-row__track">
            <div className="dt-stat-row__fill" style={{ width: `${Math.min(100, m.pct)}%` }} />
          </div>
          <span className="dt-stat-row__pct">{m.primary}</span>
        </div>
      ))}
    </div>
  );
}

function StatsGlassView({ metrics }: { metrics: StatMetric[] }) {
  return (
    <div className="dt-stats dt-stats--glass">
      {metrics.map((m) => (
        <div key={m.id} className="dt-stat-glass">
          <div className="dt-stat-glass__ring" style={{ ["--pct" as string]: String(m.pct) }}>
            <svg viewBox="0 0 40 40" aria-hidden="true">
              <circle className="dt-stat-glass__track" cx="20" cy="20" r="16" />
              <circle className="dt-stat-glass__fill" cx="20" cy="20" r="16" />
            </svg>
            <strong>{m.primary}</strong>
          </div>
          <span className="dt-stat-glass__label">{m.label}</span>
          <span className="dt-stat-glass__sub">{m.secondary !== "%" ? m.secondary : ""}</span>
        </div>
      ))}
    </div>
  );
}

function StatsMinimalView({ metrics }: { metrics: StatMetric[] }) {
  return (
    <div className="dt-stats dt-stats--minimal">
      {metrics.map((m) => (
        <div key={m.id} className="dt-stat-mini">
          <span className="dt-stat-mini__label">{m.label}</span>
          <strong className="dt-stat-mini__value">{m.primary}</strong>
          {m.secondary !== "%" ? <span className="dt-stat-mini__sub">{m.secondary}</span> : null}
        </div>
      ))}
    </div>
  );
}

function StatsTerminalView({ metrics }: { metrics: StatMetric[] }) {
  return (
    <div className="dt-stats dt-stats--terminal">
      {metrics.map((m) => (
        <div key={m.id} className="dt-stat-term">
          <span className="dt-stat-term__key">{m.label.padEnd(5, " ")}</span>
          <span className="dt-stat-term__bar">
            {"█".repeat(Math.round(m.pct / 10))}
            {"░".repeat(10 - Math.round(m.pct / 10))}
          </span>
          <span className="dt-stat-term__val">
            {m.primary}
            {m.secondary === "%" ? "%" : `/${m.secondary}`}
          </span>
        </div>
      ))}
    </div>
  );
}
