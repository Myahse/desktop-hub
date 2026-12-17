import { ISLAND_DEFAULT_TTL, ISLAND_PRIORITIES } from "@/shell/dynamic-island/lib/priorities";
import type { ActiveIslandScene, IslandSceneId } from "@/shell/dynamic-island/types/scenes";

export function islandScene<T extends ActiveIslandScene>(
  scene: T,
): T {
  const ttlMs = scene.ttlMs ?? ISLAND_DEFAULT_TTL[scene.id as IslandSceneId];
  return {
    ...scene,
    priority: scene.priority ?? ISLAND_PRIORITIES[scene.id as IslandSceneId],
    transient: scene.transient ?? (ttlMs != null && ttlMs > 0),
    ttlMs,
  };
}
