//! Manual restore helper — the main exe also supports `--recover-watch` / `--recover-now`.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use desktop_hub_lib::shell_recovery;
use std::env;

fn main() {
    let args: Vec<String> = env::args().collect();
    let mapped: Vec<String> = args
        .iter()
        .map(|a| {
            if a == "--watch" {
                "--recover-watch".to_string()
            } else if a == "--now" {
                "--recover-now".to_string()
            } else {
                a.clone()
            }
        })
        .collect();
    if shell_recovery::try_cli_recovery_from_args(&mapped) {
        return;
    }
    eprintln!("Usage: desktop-hub-recover --now [--state-dir <path>]");
    eprintln!("       desktop-hub-recover --watch <pid> --state-dir <path>");
    std::process::exit(2);
}
