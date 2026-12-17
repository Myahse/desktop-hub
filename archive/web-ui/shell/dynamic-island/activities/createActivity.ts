import { ISLAND_DEFAULT_TTL, ISLAND_PRIORITIES } from "@/shell/dynamic-island/lib/priorities";
import type { IslandSceneId } from "@/shell/dynamic-island/types/scenes";
import type { ActivityKind, IslandActivity } from "@/shell/dynamic-island/activities/types";

const KIND_SCENE: Record<ActivityKind, IslandSceneId> = {
  media: "music",
  download: "download",
  call: "call",
  timer: "productivity",
  gaming: "gaming",
  system: "alert",
  notification: "notification",
  hardware: "hardware",
};

type Input = Omit<IslandActivity, "priority" | "persistent"> & {
  priority?: number;
  persistent?: boolean;
  sceneId?: IslandSceneId;
};

/** Factory — fills priority defaults and transient duration from scene registry. */
export function createActivity(input: Input): IslandActivity {
  const sceneId = input.sceneId ?? KIND_SCENE[input.kind];
  const duration = input.duration ?? ISLAND_DEFAULT_TTL[sceneId];
  const persistent = input.persistent ?? (duration == null || duration <= 0);

  return {
    ...input,
    priority: input.priority ?? ISLAND_PRIORITIES[sceneId],
    persistent,
    duration: persistent ? undefined : duration,
  };
}
