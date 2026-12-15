#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod system;

#[tauri::command]
fn inspect_system() -> system::SystemSnapshot {
    system::inspect()
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![inspect_system])
        .run(tauri::generate_context!())
        .expect("failed to run Sia desktop application");
}
