import { invoke } from "@tauri-apps/api/core";
import type { DesktopLayout } from "@/widgets/types";
import type {
  AmbientSettings,
  AmbientStatus,
  AppSettings,
  Article,
  ConnectionInfo,
  DesktopIconItem,
  EventItem,
  DockSnapshot,
  TaskbarApp,
  ForegroundApp,
  KeyboardLayouts,
  AppHit,
  AppVolume,
  Lyrics,
  ShelfItem,
  WindowPreview,
  Feed,
  MailBody,
  MailMessage,
  MorningBrief,
  MusicTrack,
  Note,
  PinLayer,
  PinSettings,
  PinSource,
  SpotifyPlayback,
  NetworkStatus,
  ConnectivitySnapshot,
  WifiSnapshot,
  MediaSessionInfo,
  AudioMeterSnapshot,
  DesktopAgentContext,
  SystemControlsSnapshot,
  SystemNotificationsSnapshot,
  SystemStats,
  IslandSignalsSnapshot,
  Topic,
  YoutubeChannel,
  YoutubeVideo,
} from "./types";

export type InstalledApp = { name: string; path: string; category: string };
export type ShijimaStatus = { enabled: boolean; running: boolean; mascots: string[] };

export const api = {
  getSettings: () => invoke<AppSettings>("get_settings"),
  setSetting: (key: string, value: string) =>
    invoke<void>("set_setting_value", { key, value }),
  setPollingPaused: (paused: boolean) =>
    invoke<void>("set_polling_paused", { paused }),

  listNotes: () => invoke<Note[]>("list_notes"),
  upsertNote: (payload: {
    id?: number | null;
    title: string;
    body: string;
    pinned: boolean;
    checklistJson: string;
  }) =>
    invoke<Note>("upsert_note", {
      id: payload.id ?? null,
      title: payload.title,
      body: payload.body,
      pinned: payload.pinned,
      checklistJson: payload.checklistJson,
    }),
  deleteNote: (id: number) => invoke<void>("delete_note", { id }),

  listEvents: () => invoke<EventItem[]>("list_events"),
  upsertEvent: (payload: {
    id?: number | null;
    eventType: string;
    title: string;
    occursOn: string;
    annual: boolean;
    notifyMinutesBefore: number;
    done: boolean;
  }) =>
    invoke<EventItem>("upsert_event", {
      id: payload.id ?? null,
      eventType: payload.eventType,
      title: payload.title,
      occursOn: payload.occursOn,
      annual: payload.annual,
      notifyMinutesBefore: payload.notifyMinutesBefore,
      done: payload.done,
    }),
  deleteEvent: (id: number) => invoke<void>("delete_event", { id }),

  listFeeds: () => invoke<Feed[]>("list_feeds"),
  addFeed: (label: string, url: string) =>
    invoke<Feed>("add_feed", { label, url }),
  deleteFeed: (id: number) => invoke<void>("delete_feed", { id }),
  listArticles: (topicOnly = false, limit = 80) =>
    invoke<Article[]>("list_articles", { topicOnly, limit }),
  markArticleSeen: (id: number, seen: boolean) =>
    invoke<void>("mark_article_seen", { id, seen }),
  refreshNews: () => invoke<number>("refresh_news"),
  refreshTopics: () => invoke<number>("refresh_topics"),

  listTopics: () => invoke<Topic[]>("list_topics"),
  addTopic: (name: string, query: string) =>
    invoke<Topic>("add_topic", { name, query }),
  deleteTopic: (id: number) => invoke<void>("delete_topic", { id }),
  setTopicActive: (id: number, active: boolean) =>
    invoke<void>("set_topic_active", { id, active }),

  getMorningBrief: () => invoke<MorningBrief>("get_morning_brief"),
  dismissMorningBrief: () => invoke<void>("dismiss_morning_brief"),
  shouldShowBriefFirst: () => invoke<boolean>("should_show_brief_first"),

  setMusicFolder: (folder: string) =>
    invoke<void>("set_music_folder", { folder }),
  listMusicTracks: () => invoke<MusicTrack[]>("list_music_tracks"),
  setLastMusicTrack: (path: string) =>
    invoke<void>("set_last_music_track", { path }),

  listConnections: () => invoke<ConnectionInfo[]>("list_connections"),
  saveConnectionCredentials: (
    provider: string,
    clientId: string,
    clientSecret: string,
  ) =>
    invoke<ConnectionInfo>("save_connection_credentials", {
      provider,
      clientId,
      clientSecret,
    }),
  connectProvider: (provider: string) =>
    invoke<ConnectionInfo>("connect_provider", { provider }),
  disconnectProvider: (provider: string) =>
    invoke<void>("disconnect_provider", { provider }),
  oauthRedirectUri: () => invoke<string>("oauth_redirect_uri"),

  getMailInbox: (provider = "all", limit = 12) =>
    invoke<MailMessage[]>("get_mail_inbox", { provider, limit }),
  getMailBody: (provider: string, id: string) =>
    invoke<MailBody>("get_mail_body", { provider, id }),
  getSpotifyPlayback: () =>
    invoke<SpotifyPlayback | null>("get_spotify_playback"),
  spotifyControl: (action: "play" | "pause" | "next" | "previous") =>
    invoke<void>("spotify_playback_control", { action }),
  getYoutubeFeed: (limit = 12) =>
    invoke<YoutubeVideo[]>("get_youtube_feed", { limit }),
  listYoutubeChannels: () => invoke<YoutubeChannel[]>("list_youtube_channels"),
  addYoutubeChannel: (url: string) =>
    invoke<YoutubeChannel>("add_youtube_channel", { url }),
  deleteYoutubeChannel: (id: number) =>
    invoke<void>("delete_youtube_channel", { id }),

  getAmbientStatus: () => invoke<AmbientStatus>("get_ambient_status"),
  setAmbientSettings: (payload: {
    enabled: boolean;
    keyboard: boolean;
    wallpaper: boolean;
    openrgbHost: string;
  }) =>
    invoke<AmbientSettings>("set_ambient_settings", {
      enabled: payload.enabled,
      keyboard: payload.keyboard,
      wallpaper: payload.wallpaper,
      openrgbHost: payload.openrgbHost,
    }),
  applyAmbientColor: (r: number, g: number, b: number, reason: string, force = false) =>
    invoke<AmbientStatus>("apply_ambient_color", { r, g, b, reason, force }),
  pulseAmbient: (kind: string) => invoke<AmbientStatus>("pulse_ambient", { kind }),

  getPinSettings: () => invoke<PinSettings>("get_pin_settings"),
  setPinSettings: (source: PinSource, notifications: boolean) =>
    invoke<PinSettings>("set_pin_settings", { source, notifications }),
  setShellTopBar: (mode: string) => invoke<PinSettings>("set_shell_top_bar", { mode }),
  setPinLayer: (layer: PinLayer) =>
    invoke<PinSettings>("set_pin_layer", { layer }),
  openPinWidget: (source?: PinSource) =>
    invoke<PinSettings>("open_pin_widget", { source: source ?? null }),
  closePinWidget: () => invoke<void>("close_pin_widget"),
  pinIsOpen: () => invoke<boolean>("pin_is_open"),
  sendNotification: (title: string, body: string) =>
    invoke<void>("send_user_notification", { title, body }),
  getSystemStats: () => invoke<SystemStats>("get_system_stats"),
  getIslandSignals: () => invoke<IslandSignalsSnapshot>("get_island_signals"),
  islandSignalsSubscribe: () => invoke<void>("island_signals_subscribe"),
  islandSignalsUnsubscribe: () => invoke<void>("island_signals_unsubscribe"),
  statsStreamSubscribe: () => invoke<void>("stats_stream_subscribe"),
  statsStreamUnsubscribe: () => invoke<void>("stats_stream_unsubscribe"),
  getNetworkStatus: () => invoke<NetworkStatus>("get_network_status"),
  listWifiNetworks: () => invoke<WifiSnapshot>("list_wifi_networks"),
  getConnectivityPanel: () => invoke<ConnectivitySnapshot>("get_connectivity_panel"),
  setConnectivityToggle: (setting: string, enabled: boolean) =>
    invoke<ConnectivitySnapshot>("set_connectivity_toggle", { setting, enabled }),
  launchConnectivityAction: (setting: string) =>
    invoke<void>("launch_connectivity_action", { setting }),
  connectWifi: (ssid: string, password?: string | null) =>
    invoke<void>("connect_wifi", { ssid, password: password ?? null }),
  openWifiSettings: () => invoke<void>("open_wifi_settings"),
  openConnectivitySetting: (setting: string) =>
    invoke<void>("open_connectivity_setting", { setting }),
  openSystemSearch: (query?: string) =>
    invoke<void>("open_system_search", { query: query ?? null }),
  getMediaSession: () => invoke<MediaSessionInfo | null>("get_media_session"),
  captureVideoPreviewArtwork: (title: string, app?: string) =>
    invoke<string | null>("capture_video_preview_artwork", { title, app: app ?? null }),
  getAudioMeter: () => invoke<AudioMeterSnapshot>("get_audio_meter"),
  getDesktopAgentContext: () => invoke<DesktopAgentContext>("get_desktop_agent_context"),
  getSystemControls: () => invoke<SystemControlsSnapshot>("get_system_controls"),
  getSystemControlsQuick: () => invoke<SystemControlsSnapshot>("get_system_controls_quick"),
  setMasterVolume: (level: number) =>
    invoke<SystemControlsSnapshot>("set_master_volume", { level }),
  adjustMasterVolume: (delta: number) =>
    invoke<SystemControlsSnapshot>("adjust_master_volume", { delta }),
  volumeNudge: (direction: "up" | "down" | "mute") =>
    invoke<SystemControlsSnapshot>("volume_nudge", { direction }),
  setMute: (muted: boolean) => invoke<SystemControlsSnapshot>("set_mute", { muted }),
  voiceIsAvailable: () => invoke<boolean>("voice_is_available"),
  voiceListenOnce: (timeoutSecs = 8) =>
    invoke<string>("voice_listen_once", { timeoutSecs }),
  setBrightness: (level: number) =>
    invoke<SystemControlsSnapshot>("set_brightness", { level }),
  powerAction: (action: string) => invoke<void>("power_action", { action }),
  mediaTransport: (action: string) => invoke<void>("media_transport", { action }),
  getSystemNotifications: () => invoke<SystemNotificationsSnapshot>("get_system_notifications"),
  requestSystemNotificationAccess: () =>
    invoke<string>("request_system_notification_access"),
  clearSystemAppNotifications: (appId: string, notificationIds: number[]) =>
    invoke<void>("clear_system_app_notifications", { appId, notificationIds }),
  desktopShellReady: () => invoke<void>("desktop_shell_ready"),
  desktopPinReady: () => invoke<void>("desktop_pin_ready"),
  enterDesktopEdit: () => invoke<void>("enter_desktop_edit"),
  shijimaStatus: () => invoke<ShijimaStatus>("shijima_status"),
  shijimaSetEnabled: (enabled: boolean) => invoke<ShijimaStatus>("shijima_set_enabled", { enabled }),
  openWidgetGallery: () => invoke<void>("open_widget_gallery"),
  toggleWidgetPanel: () => invoke<void>("toggle_widget_panel"),
  setDesktopInteractive: (interactive: boolean) =>
    invoke<void>("set_desktop_interactive", { interactive }),
  raiseDesktopOverlay: () => invoke<void>("raise_desktop_overlay"),
  setShellOverlayHint: (overlay: boolean) =>
    invoke<void>("set_shell_overlay_hint_cmd", { overlay }),
  setShellPanelHint: (panel: boolean) =>
    invoke<void>("set_shell_panel_hint_cmd", { panel }),
  setShellGalleryHint: (gallery: boolean) =>
    invoke<void>("set_shell_gallery_hint_cmd", { gallery }),
  setShellMenubarHint: (visible: boolean, expanded: boolean) =>
    invoke<void>("set_shell_menubar_hint_cmd", { visible, expanded }),
  setShellControlsOpen: (open: boolean) =>
    invoke<void>("set_shell_controls_open_cmd", { open }),
  setShellPointerLock: (locked: boolean) =>
    invoke<void>("set_shell_pointer_lock_cmd", { locked }),
  setShellIslandHint: (left: number, top: number, right: number, bottom: number) =>
    invoke<void>("set_shell_island_hint_cmd", { left, top, right, bottom }),
  menubarUnderCursor: () => invoke<boolean>("menubar_under_cursor"),
  menubarPeekUnderCursor: () => invoke<boolean>("menubar_peek_under_cursor"),
  dockUnderCursor: (includePreview: boolean) =>
    invoke<boolean>("dock_under_cursor", { includePreview }),
  setShellDockHint: (left: number, top: number, right: number, bottom: number) =>
    invoke<void>("set_shell_dock_hint_cmd", { left, top, right, bottom }),
  setShellNowPlayingHint: (left: number, top: number, right: number, bottom: number) =>
    invoke<void>("set_shell_now_playing_hint_cmd", { left, top, right, bottom }),
  /** While a desktop icon is dragged, the widget layer keeps the pointer everywhere. */
  setPinDrag: (active: boolean) => invoke<void>("set_pin_drag", { active }),
  setPinWidgetHints: (
    rects: Array<{ left: number; top: number; right: number; bottom: number }>,
  ) => invoke<void>("set_pin_widget_hints_cmd", { rects }),
  getDesktopLayout: () => invoke<DesktopLayout>("get_desktop_layout"),
  setDesktopLayout: (layout: DesktopLayout) =>
    invoke<void>("set_desktop_layout", { layout }),
  listDesktopIcons: () => invoke<DesktopIconItem[]>("list_desktop_icons"),
  getDesktopIcon: (path: string, kind?: string) =>
    invoke<string | null>("get_desktop_icon", { path, kind: kind ?? null }),
  openDesktopItem: (path: string) => invoke<void>("open_desktop_item", { path }),
  listInstalledApps: () => invoke<InstalledApp[]>("list_installed_apps"),
  liveChipCatalog: () => invoke<{ id: string; label: string; group: string }[]>("live_chip_catalog"),
  currentWallpaper: () => invoke<string | null>("current_wallpaper"),
  openDesktopFolder: () => invoke<void>("open_desktop_folder"),
  listDockItems: () => invoke<DockSnapshot>("list_dock_items"),
  listTaskbarApps: () => invoke<TaskbarApp[]>("list_taskbar_apps"),
  menubarForegroundApp: () => invoke<ForegroundApp>("menubar_foreground_app"),
  setMenubarReserve: (height: number) => invoke<void>("set_menubar_reserve", { height }),
  keyboardLayouts: () => invoke<KeyboardLayouts>("keyboard_layouts"),
  switchKeyboardLayout: (id: number | null) =>
    invoke<KeyboardLayouts>("switch_keyboard_layout", { id }),
  shellKeyboardFocus: (take: boolean, window?: string) => invoke<void>("shell_keyboard_focus", { take, window: window ?? null }),
  searchApps: (query: string) => invoke<AppHit[]>("search_apps", { query }),
  setDockReserve: (height: number) => invoke<void>("set_dock_reserve", { height }),
  /** Steps the (native) Hub aside, e.g. for widget edit mode. */
  hideHub: () => invoke<void>("hide_native_hub"),
  nativeBarActive: () => invoke<boolean>("native_bar_active"),
  nativeBarHold: (hold: boolean) => invoke<void>("native_bar_hold", { hold }),
  nativeBarSuspend: (suspend: boolean) => invoke<void>("native_bar_suspend", { suspend }),
  nativeBarRefresh: () => invoke<void>("native_bar_refresh"),
  appVolumeAdjust: (target: string, delta: number) =>
    invoke<AppVolume | null>("app_volume_adjust", { target, delta }),
  appVolumeGet: (target: string) => invoke<AppVolume | null>("app_volume_get", { target }),
  showDesktop: () => invoke<void>("show_desktop"),
  getLyrics: (title: string, artist: string, durationMs: number | null) =>
    invoke<Lyrics | null>("get_lyrics", { title, artist, durationMs }),
  shelfList: () => invoke<ShelfItem[]>("shelf_list"),
  shelfAdd: (paths: string[]) => invoke<ShelfItem[]>("shelf_add", { paths }),
  shelfRemove: (name: string) => invoke<ShelfItem[]>("shelf_remove", { name }),
  shelfClear: () => invoke<ShelfItem[]>("shelf_clear"),
  shelfRename: (name: string, to: string) => invoke<ShelfItem[]>("shelf_rename", { name, to }),
  shelfCopy: (paths: string[]) => invoke<void>("shelf_copy", { paths }),
  shelfPaste: () => invoke<ShelfItem[]>("shelf_paste"),
  shelfReveal: (path: string) => invoke<void>("shelf_reveal", { path }),
  focusTaskbarApp: (hwnd: number) => invoke<void>("focus_taskbar_app", { hwnd }),
  activateDockApp: (hwnd: number | null, launchPath: string | null) =>
    invoke<void>("activate_dock_app", { hwnd, launchPath }),
  setDockWindowState: (
    hwnd: number,
    action: "close" | "minimize" | "maximize" | "restore",
  ) => invoke<void>("set_dock_window_state", { hwnd, action }),
  getWindowPreviews: (hwnds: number[], forceRefresh = false) =>
    invoke<WindowPreview[]>("get_window_previews", { hwnds, forceRefresh }),
  getWindowPreviewFull: (
    hwnd: number,
    maxWidth?: number,
    maxHeight?: number,
    forceRefresh = false,
  ) =>
    invoke<WindowPreview>("get_window_preview_full", {
      hwnd,
      maxWidth:
        maxWidth ?? Math.min(Math.round(window.innerWidth * 0.94), 1920),
      maxHeight:
        maxHeight ?? Math.min(Math.round(window.innerHeight * 0.82), 1200),
      forceRefresh,
    }),
  clickTrayIcon: (toolbarHwnd: number, buttonIndex: number) =>
    invoke<void>("click_tray_icon", { toolbarHwnd, buttonIndex }),
  showHub: () => invoke<void>("show_hub"),
  openMorningBrief: () => invoke<void>("open_morning_brief"),
  focusDesktop: () => invoke<void>("focus_desktop"),
  getSetting: (key: string) => invoke<string | null>("get_setting_cmd", { key }),
};
