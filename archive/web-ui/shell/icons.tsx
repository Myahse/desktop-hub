import type { ReactNode, SVGProps } from "react";

/**
 * Shell icon set: one 24px grid, one 1.7 stroke with round caps for line icons,
 * solid shapes for media transport (as system media controls draw them).
 */
type IconProps = SVGProps<SVGSVGElement> & { size?: number };

function Line({ size = 18, children, ...rest }: IconProps & { children: ReactNode }) {
  return (
    <svg
      viewBox="0 0 24 24"
      width={size}
      height={size}
      fill="none"
      stroke="currentColor"
      strokeWidth={1.7}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      focusable="false"
      {...rest}
    >
      {children}
    </svg>
  );
}

function Solid({ size = 18, children, ...rest }: IconProps & { children: ReactNode }) {
  return (
    <svg viewBox="0 0 24 24" width={size} height={size} fill="currentColor" aria-hidden="true" focusable="false" {...rest}>
      {children}
    </svg>
  );
}

export const MicIcon = (p: IconProps) => (
  <Line {...p}>
    <rect x="9" y="3" width="6" height="11" rx="3" />
    <path d="M5.5 11a6.5 6.5 0 0 0 13 0M12 17.5V21" />
  </Line>
);

export const SlidersIcon = (p: IconProps) => (
  <Line {...p}>
    <path d="M4 7h9M17 7h3M4 17h3M11 17h9" />
    <circle cx="15" cy="7" r="2" />
    <circle cx="9" cy="17" r="2" />
  </Line>
);

export const PlayIcon = (p: IconProps) => (
  <Solid {...p}>
    <path d="M8 5.6v12.8a1 1 0 0 0 1.5.86l10.2-6.4a1 1 0 0 0 0-1.72L9.5 4.74A1 1 0 0 0 8 5.6Z" />
  </Solid>
);

export const PauseIcon = (p: IconProps) => (
  <Solid {...p}>
    <rect x="6.5" y="5" width="4" height="14" rx="1.2" />
    <rect x="13.5" y="5" width="4" height="14" rx="1.2" />
  </Solid>
);

/* Back and next: a triangle against a bar, as in the reference video. */
export const PreviousIcon = (p: IconProps) => (
  <Solid {...p}>
    <rect x="5" y="5.5" width="2.6" height="13" rx="1.1" />
    <path d="M19 6.9v10.2a.9.9 0 0 1-1.38.76L9.6 12.76a.9.9 0 0 1 0-1.52l8.02-5.1A.9.9 0 0 1 19 6.9Z" />
  </Solid>
);

export const NextIcon = (p: IconProps) => (
  <Solid {...p}>
    <rect x="16.4" y="5.5" width="2.6" height="13" rx="1.1" />
    <path d="M5 6.9v10.2a.9.9 0 0 0 1.38.76l8.02-5.1a.9.9 0 0 0 0-1.52L6.38 6.14A.9.9 0 0 0 5 6.9Z" />
  </Solid>
);

export const VolumeIcon = (p: IconProps) => (
  <Line {...p}>
    <path d="M4 9.5v5h3.5L12 18.5v-13L7.5 9.5H4Z" />
    <path d="M15.5 9a4 4 0 0 1 0 6M18 6.5a7.5 7.5 0 0 1 0 11" />
  </Line>
);

export const MuteIcon = (p: IconProps) => (
  <Line {...p}>
    <path d="M4 9.5v5h3.5L12 18.5v-13L7.5 9.5H4Z" />
    <path d="M16 9.5l5 5M21 9.5l-5 5" />
  </Line>
);

export const MusicIcon = (p: IconProps) => (
  <Line {...p}>
    <path d="M9 18V6l10-2v12" />
    <circle cx="6.5" cy="18" r="2.5" />
    <circle cx="16.5" cy="16" r="2.5" />
  </Line>
);

export const HomeIcon = (p: IconProps) => (
  <Line {...p}>
    <path d="M4 10.5 12 4l8 6.5V19a1 1 0 0 1-1 1h-4.5v-5.5h-5V20H5a1 1 0 0 1-1-1v-8.5Z" />
  </Line>
);

export const FolderIcon = (p: IconProps) => (
  <Line {...p}>
    <path d="M3.5 7.5a2 2 0 0 1 2-2h4l2 2.2h7a2 2 0 0 1 2 2v7.8a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2V7.5Z" />
  </Line>
);

export const WidgetsIcon = (p: IconProps) => (
  <Line {...p}>
    <rect x="4" y="4" width="7" height="7" rx="2" />
    <rect x="13" y="4" width="7" height="7" rx="2" />
    <rect x="4" y="13" width="7" height="7" rx="2" />
    <rect x="13" y="13" width="7" height="7" rx="2" />
  </Line>
);

export const SidebarIcon = (p: IconProps) => (
  <Line {...p}>
    <rect x="3.5" y="4.5" width="17" height="15" rx="2.5" />
    <path d="M14.5 4.5v15" />
  </Line>
);

export const EyeOffIcon = (p: IconProps) => (
  <Line {...p}>
    <path d="M3 12s3.2-6 9-6c1.6 0 3 .45 4.2 1.1M21 12s-3.2 6-9 6c-1.6 0-3-.45-4.2-1.1" />
    <path d="M9.9 9.9a3 3 0 0 0 4.2 4.2M4 4l16 16" />
  </Line>
);

export const CheckIcon = (p: IconProps) => (
  <Line {...p}>
    <path d="M5 12.5 10 17.5 19 7" />
  </Line>
);

export const CloseIcon = (p: IconProps) => (
  <Line {...p}>
    <path d="M6.5 6.5l11 11M17.5 6.5l-11 11" />
  </Line>
);

export const PlusIcon = (p: IconProps) => (
  <Line {...p}>
    <path d="M12 5v14M5 12h14" />
  </Line>
);

export const BellIcon = (p: IconProps) => (
  <Line {...p}>
    <path d="M6.5 16.5V11a5.5 5.5 0 0 1 11 0v5.5l1.5 1.5H5l1.5-1.5ZM10 20.5a2.2 2.2 0 0 0 4 0" />
  </Line>
);

export const AlertIcon = (p: IconProps) => (
  <Line {...p}>
    <path d="M10.3 4.6 3.4 16.8A2 2 0 0 0 5.1 19.8h13.8a2 2 0 0 0 1.7-3L13.7 4.6a2 2 0 0 0-3.4 0Z" />
    <path d="M12 9.5v4M12 16.8h.01" />
  </Line>
);

export const WifiIcon = (p: IconProps) => (
  <Line {...p}>
    <path d="M3.5 9.5a12 12 0 0 1 17 0M6.5 12.8a7.7 7.7 0 0 1 11 0M9.5 16a3.4 3.4 0 0 1 5 0" />
    <path d="M12 19.2h.01" />
  </Line>
);

export const GamepadIcon = (p: IconProps) => (
  <Line {...p}>
    <path d="M7 7.5h10a4 4 0 0 1 3.9 4.8l-.9 4.2a2.4 2.4 0 0 1-4.2.9L14 15.5h-4l-1.8 1.9a2.4 2.4 0 0 1-4.2-.9l-.9-4.2A4 4 0 0 1 7 7.5Z" />
    <path d="M8 10.5v3M6.5 12h3M15.5 11h.01M17.5 13h.01" />
  </Line>
);

export const SunIcon = (p: IconProps) => (
  <Line {...p}>
    <circle cx="12" cy="12" r="3.8" />
    <path d="M12 3v1.8M12 19.2V21M3 12h1.8M19.2 12H21M5.6 5.6l1.3 1.3M17.1 17.1l1.3 1.3M18.4 5.6l-1.3 1.3M6.9 17.1l-1.3 1.3" />
  </Line>
);

export const BoltIcon = (p: IconProps) => (
  <Solid {...p}>
    <path d="M13.2 2.8 5.6 13.1a.6.6 0 0 0 .5 1h4.7l-1.3 7a.4.4 0 0 0 .7.3l7.6-10.3a.6.6 0 0 0-.5-1h-4.7l1.3-7a.4.4 0 0 0-.7-.3Z" />
  </Solid>
);

export const SparkleIcon = (p: IconProps) => (
  <Line {...p}>
    <path d="M12 4v4M12 16v4M4 12h4M16 12h4M7 7l2 2M15 15l2 2M17 7l-2 2M9 15l-2 2" />
  </Line>
);

export const PlugIcon = (p: IconProps) => (
  <Line {...p}>
    <path d="M9 3v4M15 3v4M7 7h10v3.5a5 5 0 0 1-10 0V7ZM12 15.5V21" />
  </Line>
);

export const BluetoothIcon = (p: IconProps) => (
  <Line {...p}>
    <path d="m7 7.5 10 9-5 4.5V3l5 4.5-10 9" />
  </Line>
);

export const KeyboardIcon = (p: IconProps) => (
  <Line {...p}>
    <rect x="3" y="6" width="18" height="12" rx="2.5" />
    <path d="M7 10h.01M10.3 10h.01M13.7 10h.01M17 10h.01M8 14h8" />
  </Line>
);

export const MouseIcon = (p: IconProps) => (
  <Line {...p}>
    <rect x="6.5" y="3" width="11" height="18" rx="5.5" />
    <path d="M12 7v3" />
  </Line>
);

export const HeadphonesIcon = (p: IconProps) => (
  <Line {...p}>
    <path d="M4 15v-3a8 8 0 0 1 16 0v3" />
    <rect x="3.5" y="14" width="4" height="6" rx="1.6" />
    <rect x="16.5" y="14" width="4" height="6" rx="1.6" />
  </Line>
);

export const DriveIcon = (p: IconProps) => (
  <Line {...p}>
    <rect x="3.5" y="13" width="17" height="6.5" rx="2" />
    <path d="M5.2 13 7.6 5.6A1.5 1.5 0 0 1 9 4.5h6a1.5 1.5 0 0 1 1.4 1.1l2.4 7.4M16.5 16.3h.01" />
  </Line>
);

export const CameraIcon = (p: IconProps) => (
  <Line {...p}>
    <path d="M4 8.5A1.5 1.5 0 0 1 5.5 7h2.3l1.5-2h5.4l1.5 2h2.3A1.5 1.5 0 0 1 20 8.5v9a1.5 1.5 0 0 1-1.5 1.5h-13A1.5 1.5 0 0 1 4 17.5v-9Z" />
    <circle cx="12" cy="12.8" r="3.3" />
  </Line>
);

export const SearchIcon = (p: IconProps) => (
  <Line {...p}>
    <circle cx="10.5" cy="10.5" r="6" />
    <path d="m15 15 5 5" />
  </Line>
);

export const ChipIcon = (p: IconProps) => (
  <Line {...p}>
    <rect x="6" y="6" width="12" height="12" rx="2.2" />
    <rect x="9.5" y="9.5" width="5" height="5" rx="0.8" />
    <path d="M9.5 3v3M14.5 3v3M9.5 18v3M14.5 18v3M3 9.5h3M3 14.5h3M18 9.5h3M18 14.5h3" />
  </Line>
);

export const ChevronUpIcon = (p: IconProps) => (
  <Line {...p}>
    <path d="m6 14.5 6-6 6 6" />
  </Line>
);

export const StartIcon = (p: IconProps) => (
  <Solid {...p}>
    <rect x="4" y="4" width="7" height="7" rx="2" />
    <rect x="13" y="4" width="7" height="7" rx="2" />
    <rect x="4" y="13" width="7" height="7" rx="2" />
    <rect x="13" y="13" width="7" height="7" rx="2" />
  </Solid>
);

export const LockIcon = (p: IconProps) => (
  <Line {...p}>
    <rect x="5" y="10.5" width="14" height="10" rx="2.4" />
    <path d="M8 10.5V8a4 4 0 0 1 8 0v2.5" />
  </Line>
);

export const PowerIcon = (p: IconProps) => (
  <Line {...p}>
    <path d="M12 3.5v8" />
    <path d="M7.4 6.4a7.5 7.5 0 1 0 9.2 0" />
  </Line>
);

export const RestartIcon = (p: IconProps) => (
  <Line {...p}>
    <path d="M19.5 12a7.5 7.5 0 1 1-2.2-5.3" />
    <path d="M19.5 4.5v4.2h-4.2" />
  </Line>
);

export const MoonIcon = (p: IconProps) => (
  <Line {...p}>
    <path d="M19.5 14.5A7.5 7.5 0 0 1 9.5 4.5a7.5 7.5 0 1 0 10 10Z" />
  </Line>
);

export const PaletteIcon = (p: IconProps) => (
  <Line {...p}>
    <path d="M12 3.5a8.5 8.5 0 0 0 0 17c1.3 0 1.9-.9 1.6-2-.3-1.2.4-2.3 1.7-2.3H17a3.5 3.5 0 0 0 3.5-3.5c0-5.1-3.8-9.2-8.5-9.2Z" />
    <circle cx="7.8" cy="11" r="1.1" />
    <circle cx="10.5" cy="7.4" r="1.1" />
    <circle cx="15" cy="7.6" r="1.1" />
  </Line>
);

/** Window lifting off: the music player torn off the bar. */
export const DetachIcon = (p: IconProps) => (
  <Line {...p}>
    <rect x="3.5" y="9" width="11.5" height="11.5" rx="2.2" />
    <path d="M12 4h8v8M20 4l-7.5 7.5" />
  </Line>
);

export const CalendarIcon = (p: IconProps) => (
  <Line {...p}>
    <rect x="4" y="5.5" width="16" height="15" rx="2.6" />
    <path d="M4 10h16M8.5 3.5v4M15.5 3.5v4" />
  </Line>
);

export const ChevronLeftIcon = (p: IconProps) => (
  <Line {...p}>
    <path d="m14.5 6-6 6 6 6" />
  </Line>
);

export const ChevronRightIcon = (p: IconProps) => (
  <Line {...p}>
    <path d="m9.5 6 6 6-6 6" />
  </Line>
);

export const DesktopIcon = (p: IconProps) => (
  <Line {...p}>
    <rect x="3.5" y="4.5" width="17" height="11.5" rx="2" />
    <path d="M9 20h6M12 16v4" />
  </Line>
);
