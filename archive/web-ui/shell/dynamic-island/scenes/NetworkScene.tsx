import type { IslandNetworkScene } from "@/shell/dynamic-island/types/scenes";
import { AlertIcon, WifiIcon } from "@/shell/icons";

type Props = {
  scene: IslandNetworkScene;
};

export function NetworkScene({ scene }: Props) {
  return (
    <div className="di-hub__row di-hub__row--network">
      <span className="di-hub__glyph">{scene.connected ? <WifiIcon size={15} /> : <AlertIcon size={15} />}</span>
      <div className="di-hub__copy">
        <span className="di-hub__title">{scene.connected ? scene.ssid ?? "Connected" : "Offline"}</span>
        {!scene.connected ? <span className="di-hub__sub">No network connection</span> : null}
      </div>
    </div>
  );
}
