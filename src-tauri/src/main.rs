// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    if desktop_hub_lib::feed_service::try_cli() {
        return;
    }
    if desktop_hub_lib::system_notifications::try_cli() {
        return;
    }
    if desktop_hub_lib::shell_recovery::try_cli_recovery() {
        return;
    }
    desktop_hub_lib::run()
}
