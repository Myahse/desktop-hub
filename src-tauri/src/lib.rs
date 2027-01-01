mod ambient;
mod app_search;
mod bar_native;
mod boot_log;
#[cfg(windows)]
mod code;
mod commands;
mod connections;
mod db;
mod device_art;
pub mod feed_service;
mod game;
mod game_mode;
#[cfg(windows)]
mod background;
#[cfg(windows)]
pub mod helper;
mod memory;
#[cfg(windows)]
mod momo_do;
mod momo_link;
mod updater;
mod gmail_imap;
mod models;
pub mod native;
mod network;
mod oauth;
mod openrgb;
mod desktop_icons;
mod desktop_layout;
mod pin;
pub mod shell_recovery;
mod single_instance;
mod taskbar_apps;
mod scheduler;
mod shelf;
mod sysmon;
mod system_control;
#[cfg(windows)]
mod media_native;
pub mod system_notifications;
mod desktop_agent;
mod audio_endpoint;
mod island_signals;
mod keyboard;
mod lyrics;
mod menubar;
mod native_bar;
mod native_desk;
mod native_hub;
mod notch_panel;
mod notch_native;
mod audio_out;
mod autostart;
mod backup;
mod otaku;
mod design;
mod game_start;
mod gamer;
mod wallpaper;
mod devtools;
mod trash;
mod shortcuts;
mod spectrum;
mod looks;
mod seethrough;
mod spotify_here;
mod bluetooth;
mod pads;
mod calls;
mod island_extras;
pub mod outside;
mod local_music;
mod lyric_desk;
mod lyric_screen;
mod lyric_styles;
mod recent;
mod song_search;
mod goals;
mod todo;
mod pet;
mod screen_rec;
mod voice;
mod youtube;

use db::open_db;
use scheduler::POLLING_PAUSED;

use std::sync::atomic::Ordering;
use std::thread;
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Manager, WindowEvent,
};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(not(debug_assertions))]
    if !single_instance::acquire_or_focus_existing() {
        return;
    }

    // a few threads wait for the network, not one for every core of the processor
    if let Ok(few) = tokio::runtime::Builder::new_multi_thread().worker_threads(4).enable_all().build() {
        tauri::async_runtime::set(few.handle().clone());
        // (as long as the app)
        std::mem::forget(few);
    }

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let data_dir = app
                .path()
                .app_data_dir()
                .map_err(|e| e.to_string())?;
            boot_log::init(&data_dir);
            boot_log::watch_crashes(&data_dir);
            boot_log::step("setup:start");
            let db = open_db(data_dir.clone())?;
            boot_log::step("setup:db");
            let crashed = shell_recovery::recover_if_crashed(&data_dir, &db);
            shell_recovery::install_exit_guard(data_dir.clone());
            // Drop stale pin flag — desktop mode is opt-in each session via Show desktop.
            if !data_dir.join("shell_hidden").is_file() {
                let _ = db::set_setting(&db.lock(), "pin_active", "0");
            }
            app.manage(db.clone());
            app.manage(sysmon::SysMon::new());
            boot_log::step("setup:sysmon");
            app.manage(island_signals::IslandSignals::new());
            boot_log::step("setup:island_signals");
            sysmon::spawn_stats_stream(app.handle().clone());
            island_signals::spawn_island_signals_stream(app.handle().clone());
            boot_log::step("setup:streams");

            if let Ok(v) = db::get_setting(&db.lock(), "polling_paused") {
                POLLING_PAUSED.store(v == "1", Ordering::Relaxed);
            }

            let show_i = MenuItem::with_id(app, "show", "Show Hub", true, None::<&str>)?;
            let music_i = MenuItem::with_id(app, "music", "Music", true, None::<&str>)?;
            let games_i = MenuItem::with_id(app, "games", "Games", true, None::<&str>)?;
            let tasks_i = MenuItem::with_id(app, "tasks", "Tasks", true, None::<&str>)?;
            let goals_i = MenuItem::with_id(app, "goals", "Goals", true, None::<&str>)?;
            let code_i = MenuItem::with_id(app, "code", "Code", true, None::<&str>)?;
            let pin_i = MenuItem::with_id(app, "pin", "Show desktop", true, None::<&str>)?;
            let hide_i = MenuItem::with_id(app, "hide", "Hide Hub", true, None::<&str>)?;
            let pause_i = MenuItem::with_id(app, "pause", "Pause polling", true, None::<&str>)?;
            let restore_i = MenuItem::with_id(
                app,
                "restore_shell",
                "Restore Windows shell",
                true,
                None::<&str>,
            )?;
            let update_i = MenuItem::with_id(app, "check_update", "Check for updates", true, None::<&str>)?;
            let quit_i = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[
                &show_i,
                &music_i,
                &games_i,
                &tasks_i,
                &goals_i,
                &code_i,
                &pin_i,
                &hide_i,
                &restore_i,
                &pause_i,
                &update_i,
                &quit_i,
            ])?;

            let _tray = TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .menu(&menu)
                // Left click toggles the Hub (below); the menu belongs to right click.
                .show_menu_on_left_click(false)
                .tooltip("Desktop Hub")
                .on_menu_event(move |app, event| match event.id.as_ref() {
                    "show" => native_hub::open(app),
                    "music" => native_hub::open_music(app),
                    "games" => native_hub::open_games(app),
                    "tasks" => native_hub::open_tasks(app),
                    "goals" => native_hub::open_goals(app),
                    "code" => native_hub::open_code(app),
                    // Desktop-layer work can create windows and wait on them; inside a
                    // menu handler that would block (or deadlock) the main thread.
                    "pin" => {
                        if let Some(state) = app.try_state::<db::DbState>() {
                            let app = app.clone();
                            let db = state.inner().clone();
                            thread::spawn(move || {
                                let _ = pin::open_pin(&app, &db, None, true);
                            });
                        }
                    }
                    "hide" => native_hub::hide(),
                    "pause" => {
                        let next = !POLLING_PAUSED.load(Ordering::Relaxed);
                        POLLING_PAUSED.store(next, Ordering::Relaxed);
                        if let Some(state) = app.try_state::<db::DbState>() {
                            let _ = db::set_setting(
                                &state.lock(),
                                "polling_paused",
                                if next { "1" } else { "0" },
                            );
                        }
                    }
                    "restore_shell" => {
                        let app = app.clone();
                        thread::spawn(move || {
                            if let Some(db) = app.try_state::<db::DbState>() {
                                pin::keep_desktop(&db, false);
                            }
                            pin::shutdown_desktop_layer(&app)
                        });
                    }
                    "check_update" => updater::check_now(),
                    "quit" => {
                        let app = app.clone();
                        thread::spawn(move || {
                            pin::shutdown_desktop_layer(&app);
                            app.exit(0);
                        });
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        native_hub::toggle(tray.app_handle());
                    }
                })
                .build(app)?;
            boot_log::step("setup:tray");
            updater::start(app.handle().clone());
            otaku::start_alerts(app.handle().clone());
            gamer::start_alerts(app.handle().clone());
            gamer::start_overlay(app.handle().clone());
            wallpaper::start(app.handle().clone());
            devtools::start(app.handle());
            // the first start: the welcome tour (once)
            {
                let h = app.handle().clone();
                let seen = h.try_state::<db::DbState>().and_then(|d| db::get_setting(&d.lock(), "welcome_seen").ok()).is_some();
                if !seen || std::env::var("LUCENT_PROBE_WELCOME").is_ok_and(|v| v == "1") {
                    if let Some(d) = h.try_state::<db::DbState>() {
                        let _ = db::set_setting(&d.lock(), "welcome_seen", "1");
                    }
                    std::thread::spawn(move || {
                        std::thread::sleep(std::time::Duration::from_secs(10));
                        native_hub::open_page(&h, "welcome");
                    });
                }
            }
            // LUCENT_PROBE_PAGE=learn (any page): opens the Hub on it shortly after start (testing)
            if let Ok(page) = std::env::var("LUCENT_PROBE_PAGE") {
                let h = app.handle().clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_secs(10));
                    native_hub::open_page(&h, &page);
                });
            }
            // LUCENT_PROBE_SLEEP=1: a small sleep screen behind the windows (testing)
            if std::env::var_os("LUCENT_PROBE_SLEEP").is_some() {
                std::thread::spawn(|| {
                    std::thread::sleep(std::time::Duration::from_secs(10));
                    lyric_screen::open();
                });
            }
            // LUCENT_PROBE_SETTINGS=1: opens Hub → Settings shortly after start (testing)
            if std::env::var("LUCENT_PROBE_SETTINGS").is_ok_and(|v| v == "1") {
                let h = app.handle().clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_secs(12));
                    native_hub::open_page(&h, "settings");
                });
            }

            native::prepare_overlay_windows(app.handle());

            // (the desktop layers are native: nothing to prewarm)

            scheduler::start(app.handle().clone(), db.clone());
            pin::start_pin_notifier(app.handle().clone(), db.clone());

            // The Hub is native (src/native_hub); the old web Hub window is no longer created.
            // Started in desktop mode (with Windows), it isn't opened at all: it would only be
            // put away again, holding its whole drawing engine. It opens when asked for.
            // Without the argument (the Start menu, an update): as you left it, unless it crashed.
            let desktop_mode = std::env::args().any(|a| a == "--desktop") || std::env::var_os("LUCENT_PROBE_DESKTOP").is_some() || (!crashed && pin::was_desktop(&db));
            if !desktop_mode || std::env::var_os("LUCENT_PROBE_SETTINGS").is_some() || std::env::var_os("LUCENT_PROBE_WELCOME").is_some() {
                native_hub::open(app.handle());
            }
            // `--desktop` (the startup shortcut, see scripts/startup.ps1) or the test variable:
            // go straight into desktop mode, with the Hub window put away.
            if desktop_mode {
                let probe = app.handle().clone();
                thread::spawn(move || {
                    thread::sleep(std::time::Duration::from_secs(3));
                    if let Some(db) = probe.try_state::<db::DbState>() {
                        let _ = pin::open_pin(&probe, &db, None, true);
                    }
                });
            }
            if std::env::args().any(|a| a == shell_recovery::AGAIN) {
                thread::spawn(|| {
                    thread::sleep(std::time::Duration::from_secs(9));
                    #[cfg(windows)]
                    native_bar::notch_toast("Desktop Hub is back", "It stopped by accident and started again", "refresh");
                });
            }
            // LUCENT_PROBE_SONG (testing): a song starts, then two clicks on the taskbar's music card
            if std::env::var_os("LUCENT_PROBE_SONG").is_some() {
                let app = app.handle().clone();
                thread::spawn(move || {
                    let steps: [fn(&tauri::AppHandle); 3] = [native_hub::music_started, native_hub::toggle_music, native_hub::toggle_music];
                    if std::env::var("LUCENT_PROBE_SONG").is_ok_and(|v| v == "end") {
                        thread::sleep(std::time::Duration::from_secs(8));
                        native_hub::music_started(&app);
                        thread::sleep(std::time::Duration::from_secs(8));
                        return native_hub::music_ended();
                    }
                    for step in steps {
                        thread::sleep(std::time::Duration::from_secs(8));
                        step(&app);
                    }
                });
            }
            // LUCENT_PROBE_CRASH=<seconds> (testing): stops as a crash does
            if let Some(s) = std::env::var("LUCENT_PROBE_CRASH").ok().and_then(|s| s.parse().ok()) {
                thread::spawn(move || {
                    thread::sleep(std::time::Duration::from_secs(s));
                    std::process::abort();
                });
            }
            boot_log::step("setup:main_window");

            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let label = window.label().to_string();
                if label == "pin" {
                    api.prevent_close();
                    let app = window.app_handle().clone();
                    thread::spawn(move || pin::shutdown_desktop_layer(&app));
                } else {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::set_setting_value,
            commands::set_polling_paused,
            commands::list_notes,
            commands::upsert_note,
            commands::delete_note,
            commands::list_events,
            commands::upsert_event,
            commands::delete_event,
            commands::list_feeds,
            commands::add_feed,
            commands::delete_feed,
            commands::list_articles,
            commands::mark_article_seen,
            commands::list_topics,
            commands::add_topic,
            commands::delete_topic,
            commands::set_topic_active,
            commands::refresh_news,
            commands::refresh_topics,
            commands::topic_rss_preview,
            commands::get_morning_brief,
            commands::dismiss_morning_brief,
            commands::should_show_brief_first,
            commands::set_music_folder,
            commands::list_music_tracks,
            commands::set_last_music_track,
            commands::get_setting_cmd,
            connections::list_connections,
            connections::save_connection_credentials,
            connections::connect_provider,
            connections::disconnect_provider,
            connections::get_mail_inbox,
            connections::get_mail_body,
            connections::get_spotify_playback,
            connections::spotify_playback_control,
            connections::get_youtube_feed,
            connections::oauth_redirect_uri,
            youtube::list_youtube_channels,
            youtube::add_youtube_channel,
            youtube::delete_youtube_channel,
            ambient::get_ambient_status,
            ambient::set_ambient_settings,
            ambient::apply_ambient_color,
            ambient::pulse_ambient,
            pin::get_pin_settings,
            pin::set_pin_settings,
            pin::set_shell_top_bar,
            pin::set_pin_layer,
            pin::open_pin_widget,
            pin::enter_desktop_edit,
            pin::open_widget_gallery,
            pin::toggle_widget_panel,
            pin::set_desktop_interactive,
            pin::raise_desktop_overlay,
            pin::set_shell_overlay_hint_cmd,
            pin::set_shell_panel_hint_cmd,
            pin::set_shell_gallery_hint_cmd,
            pin::set_shell_menubar_hint_cmd,
            pin::set_shell_controls_open_cmd,
            pin::set_shell_pointer_lock_cmd,
            pin::menubar_under_cursor,
            pin::menubar_peek_under_cursor,
            pin::dock_under_cursor,
            pin::set_shell_island_hint_cmd,
            pin::set_shell_dock_hint_cmd,
            pin::set_shell_now_playing_hint_cmd,
            pin::set_pin_widget_hints_cmd,
            pin::set_pin_drag,
            pin::close_pin_widget,
            pin::restore_native_shell,
            pin::send_user_notification,
            pin::pin_is_open,
            desktop_layout::get_desktop_layout,
            desktop_layout::set_desktop_layout,
            desktop_icons::list_desktop_icons,
            desktop_icons::get_desktop_icon,
            desktop_icons::open_desktop_folder,
            desktop_icons::open_desktop_item,
            desktop_icons::list_installed_apps,
            desktop_icons::current_wallpaper,
            native_bar::live::live_chip_catalog,
            native_desk::native_desk_edit,
            native_desk::native_desk_gallery,
            pin::show_hub,
            pin::open_morning_brief,
            pin::focus_desktop,
            pin::desktop_shell_ready,
            pin::desktop_pin_ready,
            sysmon::get_system_stats,
            sysmon::stats_stream_subscribe,
            sysmon::stats_stream_unsubscribe,
            island_signals::get_island_signals,
            island_signals::island_signals_subscribe,
            island_signals::island_signals_unsubscribe,
            network::get_network_status,
            network::list_wifi_networks,
            network::get_connectivity_panel,
            network::set_connectivity_toggle,
            network::launch_connectivity_action,
            network::connect_wifi,
            network::open_wifi_settings,
            network::open_connectivity_setting,
            network::open_system_search,
            system_control::get_media_session,
            system_control::capture_video_preview_artwork,
            system_control::get_audio_meter,
            desktop_agent::get_desktop_agent_context,
            system_control::get_system_controls,
            system_control::get_system_controls_quick,
            system_control::set_master_volume,
            system_control::adjust_master_volume,
            system_control::volume_nudge,
            system_control::set_mute,
            voice::voice_is_available,
            voice::voice_listen_once,
            system_control::set_brightness,
            system_control::power_action,
            system_control::media_transport,
            system_notifications::get_system_notifications,
            system_notifications::request_system_notification_access,
            system_notifications::clear_system_app_notifications,
            taskbar_apps::list_dock_items,
            taskbar_apps::list_taskbar_apps,
            taskbar_apps::focus_taskbar_app,
            taskbar_apps::activate_dock_app,
            taskbar_apps::get_window_previews,
            taskbar_apps::get_window_preview_full,
            taskbar_apps::set_dock_window_state,
            taskbar_apps::click_tray_icon,
            menubar::set_menubar_reserve,
            menubar::menubar_foreground_app,
            keyboard::keyboard_layouts,
            keyboard::switch_keyboard_layout,
            keyboard::shell_keyboard_focus,
            app_search::search_apps,
            menubar::set_dock_reserve,
            pet::shijima_status,
            pet::shijima_set_enabled,
            native_hub::open_native_hub,
            native_hub::show_native_hub,
            native_hub::hide_native_hub,
            native_bar::native_bar_active,
            native_bar::native_bar_hold,
            native_bar::native_bar_suspend,
            native_bar::native_bar_refresh,
            bar_native::app_volume_adjust,
            bar_native::app_volume_get,
            bar_native::show_desktop,
            lyrics::get_lyrics,
            shelf::shelf_list,
            shelf::shelf_add,
            shelf::shelf_remove,
            shelf::shelf_clear,
            shelf::shelf_rename,
            shelf::shelf_copy,
            shelf::shelf_paste,
            shelf::shelf_reveal,
        ])
        .build(tauri::generate_context!())
        .expect("error while running tauri application")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                pin::release_pin_shell(app);
                single_instance::release_lock();
            }
        });
}
