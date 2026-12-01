#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod tray;

use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tauri::{Emitter, Manager, RunEvent};

use exbooster_core::gamemode::{self, GameModeEngine, GameStateView};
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
    pub settings: Arc<Mutex<Settings>>,
    pub settings_path: PathBuf,
    pub sampler: Mutex<Option<Sampler>>,
    pub reports_dir: PathBuf,
    pub game_state: Arc<Mutex<GameStateView>>,
}

fn main() {
    let settings_path = settings::default_path();
    let initial_settings = settings::load(&settings_path);
    let os: Arc<dyn OsContext> = Arc::new(WindowsOs);
    let settings_arc = Arc::new(Mutex::new(initial_settings));
    let game_state_arc = Arc::new(Mutex::new(GameStateView::default()));

    let state = AppState {
        os: Arc::clone(&os),
        store: SnapshotStore::new(default_dir()),
        op_lock: Mutex::new(()),
        hw: OnceLock::new(),
        settings: Arc::clone(&settings_arc),
        settings_path,
        sampler: Mutex::new(None),
        reports_dir: telemetry::reports_dir(),
        game_state: Arc::clone(&game_state_arc),
    };

    let app = tauri::Builder::default()
        .manage(state)
        .setup(move |app| {
            let gm_path = gamemode::default_state_path();
            let _ = gamemode::recover(os.as_ref(), &gm_path);
            tray::setup_tray(app)?;

            let app_handle = app.handle().clone();
            let os_w = Arc::clone(&os);
            let cfg_w = Arc::clone(&settings_arc);
            let gs_w = Arc::clone(&game_state_arc);

            std::thread::spawn(move || {
                let mut engine = GameModeEngine::new(gm_path);
                loop {
                    std::thread::sleep(Duration::from_secs(2));
                    let cfg = cfg_w.lock().map(|s| s.clone()).unwrap_or_default();
                    if !cfg.game_mode_enabled {
                        if engine.view().active {
                            engine.force_stop(os_w.as_ref());
                            let view = engine.view();
                            if let Ok(mut gs) = gs_w.lock() {
                                *gs = view.clone();
                            }
                            let _ = app_handle.emit("game-state", view);
                        }
                        continue;
                    }
                    let now = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_secs();
                    if engine.tick(os_w.as_ref(), &cfg, now).is_some() {
                        let view = engine.view();
                        if let Ok(mut gs) = gs_w.lock() {
                            *gs = view.clone();
                        }
                        let _ = app_handle.emit("game-state", view);
                    }
                }
            });

            Ok(())
        })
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
            commands::get_game_state,
        ])
        .build(tauri::generate_context!())
        .expect("error while building EXBooster");

    app.run(|app_handle, event| {
        if let RunEvent::ExitRequested { code: None, api, .. } = event {
            let run_bg = app_handle
                .state::<AppState>()
                .settings
                .lock()
                .map(|s| s.run_in_background)
                .unwrap_or(true);
            if run_bg {
                api.prevent_exit();
            }
        }
    });
}
