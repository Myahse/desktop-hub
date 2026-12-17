import { useState, type ReactElement } from "react";
import { api } from "@/lib/api";
import {
  DesktopIcon,
  EyeOffIcon,
  FolderIcon,
  HomeIcon,
  LockIcon,
  MoonIcon,
  PaletteIcon,
  PlusIcon,
  PowerIcon,
  RestartIcon,
  SidebarIcon,
  WidgetsIcon,
} from "@/shell/icons";

type Props = {
  onShowHub: () => void;
  onOpenDesktop: () => void;
  onEdit: () => void;
  onGallery: () => void;
  onTogglePanel: () => void;
  onSettings: () => void;
  onHideDesktop: () => void;
  onClose: () => void;
};

type Action = {
  id: string;
  label: string;
  Icon: (props: { size?: number }) => ReactElement;
  run: () => void;
};

type Power = "lock" | "sleep" | "restart" | "shutdown";

const POWER: { id: Power; label: string; Icon: Action["Icon"]; confirm?: string }[] = [
  { id: "lock", label: "Lock", Icon: LockIcon },
  { id: "sleep", label: "Sleep", Icon: MoonIcon },
  { id: "restart", label: "Restart", Icon: RestartIcon, confirm: "Restart now" },
  { id: "shutdown", label: "Shut down", Icon: PowerIcon, confirm: "Shut down now" },
];

/** What the Start button opens: the shell's own places, then power. */
export function StartMenu({
  onShowHub,
  onOpenDesktop,
  onEdit,
  onGallery,
  onTogglePanel,
  onSettings,
  onHideDesktop,
  onClose,
}: Props) {
  // Restart and Shut down ask for a second click, the row turning red in between.
  const [arming, setArming] = useState<Power | null>(null);
  const then = (fn: () => void) => () => {
    onClose();
    fn();
  };

  const actions: Action[] = [
    { id: "hub", label: "Hub", Icon: HomeIcon, run: then(onShowHub) },
    { id: "folder", label: "Desktop folder", Icon: FolderIcon, run: then(onOpenDesktop) },
    { id: "today", label: "Today", Icon: SidebarIcon, run: then(onTogglePanel) },
    { id: "edit", label: "Edit widgets", Icon: WidgetsIcon, run: then(onEdit) },
    { id: "add", label: "Add widget", Icon: PlusIcon, run: then(onGallery) },
    { id: "theme", label: "Taskbar & theme", Icon: PaletteIcon, run: onSettings },
  ];

  const power = (item: (typeof POWER)[number]) => {
    if (item.confirm && arming !== item.id) {
      setArming(item.id);
      return;
    }
    onClose();
    void api.powerAction(item.id);
  };

  return (
    <div className="bar-start">
      <div className="bar-start__grid">
        {actions.map(({ id, label, Icon, run }) => (
          <button key={id} type="button" className="bar-start__action" onClick={run}>
            <span className="bar-start__action-icon">
              <Icon size={20} />
            </span>
            <span className="bar-start__action-label">{label}</span>
          </button>
        ))}
      </div>
      <button type="button" className="bar-row bar-start__leave" onClick={then(onHideDesktop)}>
        <EyeOffIcon size={16} />
        <span>Leave desktop mode</span>
        <DesktopIcon size={14} className="bar-row__hint-icon" />
      </button>
      <div className="bar-start__power" onMouseLeave={() => setArming(null)}>
        {POWER.map((item) => (
          <button
            key={item.id}
            type="button"
            className={`bar-start__power-btn${arming === item.id ? " is-armed" : ""}`}
            onClick={() => power(item)}
            title={item.label}
          >
            <item.Icon size={16} />
            <span>{arming === item.id ? item.confirm : item.label}</span>
          </button>
        ))}
      </div>
    </div>
  );
}
