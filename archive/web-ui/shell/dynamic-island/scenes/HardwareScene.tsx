import type { IslandHardwareScene } from "@/shell/dynamic-island/types/scenes";
import {
  BluetoothIcon,
  CameraIcon,
  DriveIcon,
  HeadphonesIcon,
  KeyboardIcon,
  MouseIcon,
  PlugIcon,
  WifiIcon,
} from "@/shell/icons";

type HardwareIcon = typeof PlugIcon;

const KIND_ICON: Record<string, HardwareIcon> = {
  USB: PlugIcon,
  Bluetooth: BluetoothIcon,
  Media: CameraIcon,
  MEDIA: CameraIcon,
  Image: CameraIcon,
  Camera: CameraIcon,
  DiskDrive: DriveIcon,
  Volume: DriveIcon,
  AudioEndpoint: HeadphonesIcon,
  HIDClass: KeyboardIcon,
  Keyboard: KeyboardIcon,
  Mouse: MouseIcon,
  Net: WifiIcon,
};

type Props = {
  scene: IslandHardwareScene;
};

export function HardwareScene({ scene }: Props) {
  const Icon = KIND_ICON[scene.kind] ?? PlugIcon;
  const verb = scene.event === "connected" ? "Connected" : "Disconnected";

  return (
    <div className={`di-hub__row di-hub__row--hardware di-hub__row--hardware-${scene.event}`}>
      <span className="di-hub__glyph" aria-hidden="true"><Icon size={15} /></span>
      <span className="di-hub__label">{verb}</span>
      <span className="di-hub__title">{scene.device}</span>
    </div>
  );
}
