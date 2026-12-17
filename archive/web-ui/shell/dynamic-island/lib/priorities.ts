import type { IslandSceneId } from "@/shell/dynamic-island/types/scenes";

/** Higher wins. Gaps leave room for sub-priorities later. */
export const ISLAND_PRIORITIES: Record<IslandSceneId, number> = {
  alert: 1000,
  call: 900,
  voice: 850,
  ai: 800,
  gaming: 750,
  download: 700,
  hardware: 720,
  notification: 650,
  edit: 550,
  agent: 500,
  music: 400,
  video: 390,
  performance: 300,
  network: 250,
  productivity: 200,
  idle: 0,
};

export const ISLAND_DEFAULT_TTL: Partial<Record<IslandSceneId, number>> = {
  alert: 8000,
  notification: 5000,
  hardware: 4000,
  agent: 6000,
};
