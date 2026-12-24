// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    #[cfg(windows)]
    if desktop_hub_lib::helper::try_cli() {
        return;
    }
    if desktop_hub_lib::feed_service::try_cli() {
        return;
    }
    if desktop_hub_lib::system_notifications::try_cli() {
        return;
    }
    if desktop_hub_lib::shell_recovery::try_cli_recovery() {
        return;
    }
    // started from inside another app: start again outside it, on the real settings
    if desktop_hub_lib::outside::move_out() {
        return;
    }
    desktop_hub_lib::outside::take_env();
    desktop_hub_lib::run()
}
