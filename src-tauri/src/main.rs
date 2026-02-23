// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // Load .env file (ignore errors if file doesn't exist)
    let _ = dotenvy::dotenv();

    rg_toolkit_lib::run()
}
