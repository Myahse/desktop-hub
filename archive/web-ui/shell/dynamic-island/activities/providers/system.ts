import { createActivity } from "@/shell/dynamic-island/activities/createActivity";
import type { ActivityContext } from "@/shell/dynamic-island/activities/context";
import type { SystemActivity } from "@/shell/dynamic-island/activities/types";
import { ISLAND_PRIORITIES } from "@/shell/dynamic-island/lib/priorities";

/** Alerts, voice, AI, agent, edit, performance pin, network → SystemActivity */
export function systemActivityProvider(ctx: ActivityContext): SystemActivity[] {
  if (!ctx.enabled) return [];

  const out: SystemActivity[] = [];

  const cpu = ctx.stats?.cpu_pct ?? 0;
  const gpu = ctx.stats?.gpu_pct ?? 0;
  const gpuTemp = ctx.stats?.gpu_temp_c ?? null;

  if (gpuTemp != null && gpuTemp >= 88) {
    out.push(
      createActivity({
        id: "system:alert:gpu-temp",
        kind: "system",
        sceneId: "alert",
        icon: "🌡",
        title: "GPU hot",
        subtitle: `${Math.round(gpuTemp)}°C`,
        state: gpuTemp >= 92 ? "critical" : "warning",
        duration: 8000,
        expandable: false,
        source: "GPU",
        payload: {
          sceneId: "alert",
          level: gpuTemp >= 92 ? "critical" : "warn",
          detail: `${Math.round(gpuTemp)}°C`,
        },
      }) as SystemActivity,
    );
  } else if (cpu >= 95) {
    out.push(
      createActivity({
        id: "system:alert:cpu",
        kind: "system",
        sceneId: "alert",
        icon: "⚠",
        title: "CPU overload",
        subtitle: `${Math.round(cpu)}%`,
        state: "critical",
        duration: 8000,
        expandable: false,
        source: "Windows",
        payload: {
          sceneId: "alert",
          level: "critical",
          detail: `${Math.round(cpu)}%`,
        },
      }) as SystemActivity,
    );
  } else if (gpu >= 95) {
    out.push(
      createActivity({
        id: "system:alert:gpu",
        kind: "system",
        sceneId: "alert",
        icon: "⚠",
        title: "GPU maxed",
        subtitle: `${Math.round(gpu)}%`,
        state: "warning",
        duration: 8000,
        expandable: false,
        source: "GPU",
        payload: {
          sceneId: "alert",
          level: "warn",
          detail: `${Math.round(gpu)}%`,
        },
      }) as SystemActivity,
    );
  }

  if (ctx.transient.network) {
    out.push(ctx.transient.network as SystemActivity);
  }

  if (ctx.edit) {
    out.push(
      createActivity({
        id: "system:edit",
        kind: "system",
        sceneId: "edit",
        priority: ISLAND_PRIORITIES.edit,
        icon: "✦",
        title: "Editing widgets",
        state: "active",
        expandable: false,
        persistent: true,
        source: "Desktop Hub",
        payload: { sceneId: "edit" },
      }) as SystemActivity,
    );
  }

  if (ctx.aiProcessing) {
    out.push(
      createActivity({
        id: "system:ai",
        kind: "system",
        sceneId: "ai",
        priority: ISLAND_PRIORITIES.ai,
        icon: "✨",
        title: "Processing…",
        state: "active",
        expandable: false,
        persistent: true,
        source: "Agent",
        payload: { sceneId: "ai", aiPhase: "thinking", aiLabel: "Processing…" },
      }) as SystemActivity,
    );
  }

  if (ctx.voiceListening) {
    out.push(
      createActivity({
        id: "system:voice",
        kind: "system",
        sceneId: "voice",
        priority: ISLAND_PRIORITIES.voice,
        icon: "🎙",
        title: "Listening",
        subtitle: ctx.voiceTranscript ? `“${ctx.voiceTranscript}”` : undefined,
        state: "active",
        expandable: false,
        persistent: true,
        source: "Agent",
        payload: { sceneId: "voice", transcript: ctx.voiceTranscript },
      }) as SystemActivity,
    );
  }

  if (ctx.agentDetail?.trim()) {
    out.push(
      createActivity({
        id: "system:agent",
        kind: "system",
        sceneId: "agent",
        priority: ISLAND_PRIORITIES.agent,
        icon: "●",
        title: ctx.agentDetail,
        subtitle: ctx.agentStatus ?? "Agent",
        state: "active",
        duration: 6000,
        expandable: false,
        source: "Agent",
        payload: {
          sceneId: "agent",
          detail: ctx.agentDetail,
          agentStatus: ctx.agentStatus ?? "Agent",
        },
      }) as SystemActivity,
    );
  }

  if (ctx.pinMode === "performance" && ctx.stats) {
    out.push(
      createActivity({
        id: "system:performance",
        kind: "system",
        sceneId: "performance",
        priority: ISLAND_PRIORITIES.performance + 50,
        icon: "📊",
        title: "Performance",
        subtitle: `${Math.round(ctx.stats.cpu_pct)}% CPU · ${Math.round(ctx.stats.gpu_pct ?? 0)}% GPU`,
        state: "active",
        expandable: true,
        persistent: true,
        source: "Windows",
        payload: { sceneId: "performance", stats: ctx.stats },
      }) as SystemActivity,
    );
  }

  return out;
}
