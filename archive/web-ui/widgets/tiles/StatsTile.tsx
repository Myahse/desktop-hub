import { useMemo } from "react";
import type { SystemStats } from "@/lib/types";
import type { StatsDisplayStyle } from "../types";
import { buildStatMetrics } from "./statsMetrics";
import { StatsViews } from "./StatsViews";

type Props = {
  stats: SystemStats | null;
  style?: StatsDisplayStyle;
};

export function StatsTile({ stats, style = "dial" }: Props) {
  const metrics = useMemo(() => (stats ? buildStatMetrics(stats) : []), [stats]);

  if (!stats) return <p className="dt-muted dt-stats-loading">Loading system…</p>;
  if (metrics.length === 0) return <p className="dt-muted">No metrics</p>;

  return <StatsViews metrics={metrics} style={style} />;
}
