import { createActivity } from "@/shell/dynamic-island/activities/createActivity";
import type { ActivityContext } from "@/shell/dynamic-island/activities/context";
import type { GamingActivity } from "@/shell/dynamic-island/activities/types";
import { isLikelyGame } from "@/shell/dynamic-island/activities/providers/shared";

/** Foreground game + GPU/FPS → GamingActivity */
export function gamingActivityProvider(ctx: ActivityContext): GamingActivity | null {
  if (!ctx.enabled || !isLikelyGame(ctx.agentContext, ctx.stats)) return null;

  const game = ctx.agentContext?.foregroundApp ?? "Game";
  const fps = ctx.islandSignals?.fps;
  const cpuPct = ctx.stats?.cpu_pct;
  const gpuPct = ctx.stats?.gpu_pct ?? undefined;
  const gpuTempC = ctx.stats?.gpu_temp_c ?? undefined;

  const parts: string[] = [];
  if (fps != null && fps > 0) parts.push(`${Math.round(fps)} FPS`);
  if (cpuPct != null) parts.push(`${Math.round(cpuPct)}% CPU`);
  if (gpuPct != null) parts.push(`${Math.round(gpuPct)}% GPU`);
  if (gpuTempC != null) parts.push(`${Math.round(gpuTempC)}°C`);

  return createActivity({
    id: "gaming:active",
    kind: "gaming",
    icon: "🎮",
    title: game,
    subtitle: parts.length ? parts.join(" · ") : undefined,
    state: "active",
    expandable: true,
    persistent: true,
    source: "GPU",
    payload: {
      game,
      fps: fps != null && fps > 0 ? fps : undefined,
      cpuPct,
      gpuPct,
      gpuTempC,
    },
  }) as GamingActivity;
}
