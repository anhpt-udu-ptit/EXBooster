#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;

use exbooster_core::os::windows::WindowsOs;
use exbooster_core::os::OsContext;
use exbooster_core::snapshot::{default_dir, SnapshotStore};

pub(crate) struct AppState {
    pub os: Box<dyn OsContext>,
    pub store: SnapshotStore,
}

fn main() {
    let state = AppState {
        os: Box::new(WindowsOs),
        store: SnapshotStore::new(default_dir()),
    };

    tauri::Builder::default()
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            commands::get_hardware_profile,
            commands::list_snapshots
        ])
        .run(tauri::generate_context!())
        .expect("error while running EXBooster");
}
