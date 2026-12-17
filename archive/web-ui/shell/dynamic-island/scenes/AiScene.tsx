import { LiveSoundBars } from "@/shell/dock/LiveSoundBars";
import type { IslandAiScene } from "@/shell/dynamic-island/types/scenes";

type Props = {
  scene: IslandAiScene;
};

export function AiScene({ scene }: Props) {
  return (
    <div className="di-hub__row di-hub__row--ai" aria-live="polite">
      <LiveSoundBars active />
      <span className="di-hub__label di-hub__label--pulse">{scene.label ?? "Thinking…"}</span>
      {scene.progress != null ? (
        <span className="di-hub__sub">{Math.round(scene.progress * 100)}%</span>
      ) : null}
    </div>
  );
}
