import { useCallback, useEffect, useRef, useState } from "react";
import type { ActiveIslandScene, IslandScene } from "@/shell/dynamic-island/types/scenes";

type Options = {
  scene: ActiveIslandScene | null;
  /** Scene key changes reset transient dismiss timers */
  sceneKey?: string;
};

/**
 * Manages transient island scenes (notifications, alerts, agent toasts).
 * Returns an effective scene with auto-dismiss after TTL.
 */
export function useIslandSession({ scene, sceneKey }: Options) {
  const [heldScene, setHeldScene] = useState<ActiveIslandScene | null>(null);
  const timerRef = useRef<number | undefined>(undefined);

  const dismiss = useCallback(() => {
    setHeldScene(null);
  }, []);

  useEffect(() => {
    window.clearTimeout(timerRef.current);

    if (!scene) {
      setHeldScene(null);
      return;
    }

    if (!scene.transient) {
      setHeldScene(scene);
      return;
    }

    setHeldScene(scene);

    if (scene.ttlMs && scene.ttlMs > 0) {
      timerRef.current = window.setTimeout(() => {
        setHeldScene((current) => (current?.id === scene.id ? null : current));
      }, scene.ttlMs);
    }

    return () => window.clearTimeout(timerRef.current);
  }, [scene, sceneKey]);

  const injectTransient = useCallback((next: IslandScene) => {
    setHeldScene(next as ActiveIslandScene);
    window.clearTimeout(timerRef.current);
    if (next.ttlMs && next.ttlMs > 0) {
      timerRef.current = window.setTimeout(dismiss, next.ttlMs);
    }
  }, [dismiss]);

  return { scene: heldScene ?? scene, dismiss, injectTransient };
}
