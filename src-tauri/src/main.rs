#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;

use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

use exbooster_core::hardware::HardwareProfile;
use exbooster_core::os::windows::WindowsOs;
use exbooster_core::os::OsContext;
use exbooster_core::settings::{self, Settings};
use exbooster_core::snapshot::{default_dir, SnapshotStore};
use exbooster_core::telemetry;
use exbooster_core::telemetry::windows::Sampler;

pub(crate) struct AppState {
    pub os: Arc<dyn OsContext>,
    pub store: SnapshotStore,
    pub op_lock: Mutex<()>,
    pub hw: OnceLock<HardwareProfile>,
    pub settings: Mutex<Settings>,
    pub settings_path: PathBuf,
    pub sampler: Mutex<Option<Sampler>>,
    pub reports_dir: PathBuf,
}

fn main() {
    let settings_path = settings::default_path();
    let initial_settings = settings::load(&settings_path);
    let state = AppState {
        os: Arc::new(WindowsOs),
        store: SnapshotStore::new(default_dir()),
        op_lock: Mutex::new(()),
        hw: OnceLock::new(),
        settings: Mutex::new(initial_settings),
        settings_path,
        sampler: Mutex::new(None),
        reports_dir: telemetry::reports_dir(),
    };

    tauri::Builder::default()
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            commands::get_hardware_profile,
            commands::list_snapshots,
            commands::is_elevated,
            commands::list_tweaks,
            commands::apply_tweak,
            commands::revert_tweak,
            commands::smart_boost,
            commands::restore_snapshot,
            commands::restore_all,
            commands::get_settings,
            commands::save_settings,
            commands::run_action,
            commands::measure_dns,
            commands::list_startup,
            commands::set_startup,
            commands::list_index_drives,
            commands::set_index_excluded,
            commands::cleaner_scan,
            commands::cleaner_clean,
            commands::get_telemetry,
            commands::capture_benchmark,
            commands::save_benchmark_report,
            commands::list_reports,
        ])
        .run(tauri::generate_context!())
        .expect("error while running EXBooster");
}
