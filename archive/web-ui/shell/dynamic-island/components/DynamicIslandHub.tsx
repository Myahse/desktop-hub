import type { ActiveIslandScene } from "@/shell/dynamic-island/types/scenes";
import { IslandSceneView } from "@/shell/dynamic-island/scenes/IslandSceneView";

type Props = {
  scene: ActiveIslandScene;
  mediaBusy: boolean;
  expanded: boolean;
  onMedia: (action: string) => void;
  onDismissPreview?: () => void;
  onToggleControls: () => void;
  controlsOpen: boolean;
};

export function DynamicIslandHub({
  scene,
  mediaBusy,
  expanded,
  onMedia,
  onDismissPreview,
  onToggleControls,
  controlsOpen,
}: Props) {
  return (
    <IslandSceneView
      scene={scene}
      mediaBusy={mediaBusy}
      expanded={expanded}
      onMedia={onMedia}
      onDismissPreview={onDismissPreview}
      onToggleControls={onToggleControls}
      controlsOpen={controlsOpen}
    />
  );
}
