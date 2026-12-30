#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // No custom IPC, node daemon, persistence or wallet access.
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("could not open the Orvion Desktop prototype");
}
