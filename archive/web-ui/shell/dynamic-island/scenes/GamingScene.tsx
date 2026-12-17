import type { IslandGamingScene } from "@/shell/dynamic-island/types/scenes";
import { GamepadIcon } from "@/shell/icons";

type Props = {
  scene: IslandGamingScene;
  expanded: boolean;
};

export function GamingScene({ scene, expanded }: Props) {
  if (!expanded) {
    return (
      <div className="di-hub__row di-hub__row--gaming">
        <span className="di-hub__glyph"><GamepadIcon size={15} /></span>
        <span className="di-hub__title">{scene.game}</span>
        {scene.fps != null ? (
          <span className="di-hub__badge di-hub__badge--gaming">{Math.round(scene.fps)} FPS</span>
        ) : null}
        {scene.gpuPct != null ? (
          <span className="di-hub__badge di-hub__badge--gaming">{Math.round(scene.gpuPct)}% GPU</span>
        ) : null}
        {scene.gpuTempC != null ? (
          <span className="di-hub__badge di-hub__badge--gaming">{Math.round(scene.gpuTempC)}°C</span>
        ) : null}
      </div>
    );
  }

  return (
    <div className="di-hub__gaming-grid">
      <span className="di-hub__gaming-title">
        <GamepadIcon size={15} />
        {scene.game}
      </span>
      <div className="di-hub__gaming-stats">
        {scene.fps != null ? <span>{Math.round(scene.fps)} FPS</span> : null}
        {scene.gpuPct != null ? <span>{Math.round(scene.gpuPct)}% GPU</span> : null}
        {scene.gpuTempC != null ? <span>{Math.round(scene.gpuTempC)}°C</span> : null}
      </div>
    </div>
  );
}
