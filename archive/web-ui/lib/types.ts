export type ModuleId =
  | "brief"
  | "news"
  | "topics"
  | "youtube"
  | "mail"
  | "notes"
  | "music"
  | "events"
  | "ambient"
  | "connect";

export type ProviderId = "spotify" | "youtube" | "gmail" | "outlook";

export interface Feed {
  id: number;
  label: string;
  url: string;
  active: boolean;
}

export interface Article {
  id: number;
  title: string;
  url: string;
  source: string | null;
  summary: string | null;
  image_url: string | null;
  published_at: string | null;
  feed_id: number | null;
  topic_id: number | null;
  seen: boolean;
  fetched_at: string;
}

export interface Topic {
  id: number;
  name: string;
  query: string;
  active: boolean;
  created_at: string;
}

export interface ChecklistItem {
  id: string;
  text: string;
  done: boolean;
}

export interface Note {
  id: number;
  title: string;
  body: string;
  pinned: boolean;
  checklist_json: string;
  updated_at: string;
  created_at: string;
}

export interface EventItem {
  id: number;
  event_type: "birthday" | "event" | "reminder" | string;
  title: string;
  occurs_on: string;
  annual: boolean;
  notify_minutes_before: number;
  done: boolean;
  last_notified_on: string | null;
  created_at: string;
}

export interface MorningBrief {
  date: string;
  dismissed: boolean;
  events_today: EventItem[];
  upcoming_events: EventItem[];
  overnight_articles: Article[];
  pinned_notes: Note[];
}

export interface MusicTrack {
  name: string;
  path: string;
}

export interface AppSettings {
  news_refresh_minutes: number;
  topic_refresh_minutes: number;
  music_folder: string;
  last_music_track: string;
  brief_dismissed_day: string;
  polling_paused: boolean;
  always_on_top: boolean;
}

export interface ConnectionInfo {
  provider: ProviderId | string;
  client_id: string;
  has_secret: boolean;
  connected: boolean;
  account_label: string | null;
  expires_at: string | null;
}

export interface MailMessage {
  id: string;
  provider: string;
  subject: string;
  from: string;
  preview: string;
  received_at: string;
  is_unread: boolean;
  web_link: string | null;
}

export interface MailBody {
  body: string;
}

export interface SpotifyPlayback {
  is_playing: boolean;
  track_name: string;
  artists: string;
  album_name: string;
  image_url: string | null;
  progress_ms: number;
  duration_ms: number;
}

export interface YoutubeVideo {
  id: string;
  title: string;
  channel: string;
  thumbnail: string | null;
  published_at: string | null;
  url: string;
}

export interface YoutubeChannel {
  id: number;
  label: string;
  source_url: string;
  rss_url: string;
}

export interface AmbientSettings {
  enabled: boolean;
  keyboard: boolean;
  wallpaper: boolean;
  openrgb_host: string;
  last_r: number;
  last_g: number;
  last_b: number;
  last_reason: string;
}

export interface AmbientStatus {
  settings: AmbientSettings;
  openrgb: {
    ok: boolean;
    message: string;
    devices: number;
  };
  wallpaper_path: string | null;
}

export type PinSource = "news" | "mail" | "youtube" | "spotify";

export type PinLayer = "float" | "desktop";

export type ShellTopBarMode = "dynamic_island" | "minimal_bar";

export interface PinSettings {
  source: PinSource;
  notifications: boolean;
  pinned: boolean;
  layer: PinLayer | string;
  top_bar: ShellTopBarMode | string;
}

export interface DesktopIconItem {
  name: string;
  path: string;
  isDir: boolean;
  kind: string;
}

export interface DockWindow {
  hwnd: number;
  title: string;
  minimized: boolean;
  focused: boolean;
}

export interface WindowPreview {
  hwnd: number;
  title: string;
  thumbnail: string | null;
  thumbWidth: number;
  thumbHeight: number;
  live: boolean;
}

export interface TaskbarApp {
  id: string;
  launchPath: string | null;
  exeName: string;
  icon: string | null;
  minimized: boolean;
  focused: boolean;
  pinned: boolean;
  windows: DockWindow[];
}

export interface DockTrayIcon {
  id: string;
  label: string;
  icon: string | null;
  toolbarHwnd: number;
  buttonIndex: number;
}

/** The app in front, as the menu bar names it. */
export interface ForegroundApp {
  name: string;
  /** Window the app menu acts on; null for the desktop and the Hub. */
  hwnd: number | null;
  fullscreen: boolean;
}

/** Volume of one app's audio sessions (scroll on its icon or on the music chip). */
export interface AppVolume {
  level: number;
  muted: boolean;
}

export interface LyricLine {
  atMs: number;
  text: string;
}

export interface Lyrics {
  lines: LyricLine[];
  instrumental: boolean;
}

/** A file kept on the taskbar's File Shelf (a copy in the app's own folder). */
export interface ShelfItem {
  name: string;
  path: string;
  size: number;
  isDir: boolean;
}

/** An app found by the taskbar search (a Start Menu or Desktop shortcut). */
export interface AppHit {
  name: string;
  path: string;
  icon: string | null;
}

/** One keyboard layout, as the taskbar's layout chip shows it. */
export interface KeyboardLayoutInfo {
  id: number;
  /** Three-letter tag, such as "FRA". */
  short: string;
  name: string;
}

export interface KeyboardLayouts {
  current: KeyboardLayoutInfo | null;
  layouts: KeyboardLayoutInfo[];
}

export interface DockSnapshot {
  apps: TaskbarApp[];
  trayIcons: DockTrayIcon[];
}

export interface NetworkStatus {
  connected: boolean;
  wifi: boolean;
  ssid: string | null;
  signal: number | null;
}

export interface WifiNetwork {
  ssid: string;
  signal: number | null;
  secured: boolean;
  connected: boolean;
  saved: boolean;
  inRange: boolean;
  auth: string | null;
  encryption: string | null;
}

export interface WifiSnapshot {
  current: NetworkStatus;
  networks: WifiNetwork[];
}

export interface BluetoothDevice {
  name: string;
  connected: boolean;
}

export interface BluetoothStatus {
  available: boolean;
  enabled: boolean;
  devices: BluetoothDevice[];
}

export interface ConnectivityLink {
  id: string;
  label: string;
  detail?: string | null;
  enabled?: boolean | null;
  toggleable: boolean;
}

export interface ConnectivitySnapshot {
  wifi: WifiSnapshot;
  wifiEnabled: boolean;
  bluetooth: BluetoothStatus;
  links: ConnectivityLink[];
}

export interface MediaSessionInfo {
  title: string;
  artist?: string | null;
  playing: boolean;
  app?: string | null;
  artwork?: string | null;
  positionMs?: number | null;
  durationMs?: number | null;
}

export interface SystemNotificationBadge {
  appId: string;
  appName: string;
  count: number;
  icon?: string | null;
  notificationIds: number[];
  latestTitle?: string | null;
  latestBody?: string | null;
}

export interface SystemNotificationsSnapshot {
  access: string;
  badges: SystemNotificationBadge[];
}

export interface AudioMeterSnapshot {
  peak: number;
  channels: number[];
}

export interface DesktopAgentContext {
  foreground: string;
  foregroundApp?: string | null;
  widgetsVisible: boolean;
  cursorNearBottom: boolean;
  cursorNearTop: boolean;
}

export interface SystemControlsSnapshot {
  volume: number;
  muted: boolean;
  brightness?: number | null;
  media?: MediaSessionInfo | null;
}

export interface SystemStats {
  cpu_pct: number;
  ram_used: number;
  ram_total: number;
  gpu_name: string | null;
  gpu_pct: number | null;
  vram_used: number | null;
  vram_total: number | null;
  disk_label: string | null;
  disk_used: number | null;
  disk_total: number | null;
  battery_pct: number | null;
  battery_secs_left: number | null;
  battery_charging: boolean | null;
  gpu_temp_c: number | null;
}

export interface IslandDownloadProgress {
  label: string;
  title: string;
  pct: number;
  receivedBytes?: number;
  totalBytes?: number | null;
  speedBps?: number;
  etaSec?: number | null;
  /** Bytes moving but total size unknown — show indeterminate bar + received size */
  indeterminate?: boolean;
}

export interface IslandHardwareEvent {
  event: "connected" | "disconnected" | string;
  device: string;
  kind: string;
}

export interface IslandSignalsSnapshot {
  fps?: number | null;
  download?: IslandDownloadProgress | null;
  hardwareEvents: IslandHardwareEvent[];
}
