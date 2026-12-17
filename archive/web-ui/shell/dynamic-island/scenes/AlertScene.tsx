import type { IslandAlertScene } from "@/shell/dynamic-island/types/scenes";
import { AlertIcon } from "@/shell/icons";

type Props = {
  scene: IslandAlertScene;
};

export function AlertScene({ scene }: Props) {
  return (
    <div className={`di-hub__row di-hub__row--alert di-hub__row--alert-${scene.level}`}>
      <span className="di-hub__glyph">{scene.level === "critical" ? <AlertIcon size={15} /> : <span className="di-hub__dot" />}</span>
      <div className="di-hub__copy">
        <span className="di-hub__title">{scene.title}</span>
        {scene.detail ? <span className="di-hub__sub">{scene.detail}</span> : null}
      </div>
    </div>
  );
}
