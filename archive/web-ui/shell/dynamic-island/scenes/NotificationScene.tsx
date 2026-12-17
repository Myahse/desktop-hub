import type { IslandNotificationScene } from "@/shell/dynamic-island/types/scenes";
import { BellIcon } from "@/shell/icons";

type Props = {
  scene: IslandNotificationScene;
  expanded: boolean;
};

export function NotificationScene({ scene, expanded }: Props) {
  return (
    <div className={`di-hub__row di-hub__row--notif${expanded ? " di-hub__row--notif-open" : ""}`}>
      {scene.icon ? (
        <img className="di-hub__notif-icon" src={scene.icon} alt="" draggable={false} />
      ) : (
        <span className="di-hub__notif-glyph"><BellIcon size={15} /></span>
      )}
      <div className="di-hub__copy">
        <span className="di-hub__title">{scene.title}</span>
        {scene.body && expanded ? <span className="di-hub__sub">{scene.body}</span> : null}
        {!expanded && scene.body ? (
          <span className="di-hub__sub di-hub__sub--compact">{scene.body}</span>
        ) : null}
      </div>
    </div>
  );
}
