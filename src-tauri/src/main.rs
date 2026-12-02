#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod tray;

use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tauri::{Emitter, Manager, RunEvent, WindowEvent};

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
    pub op_lock: Arc<Mutex<()>>,
    pub hw: OnceLock<HardwareProfile>,
    pub settings: Arc<Mutex<Settings>>,
    pub settings_path: PathBuf,
    pub sampler: Mutex<Option<Sampler>>,
    pub reports_dir: PathBuf,
    pub gamemode: Arc<Mutex<GameModeEngine>>,
    pub game_state: Arc<Mutex<GameStateView>>,
}

pub(crate) fn stop_gamemode(state: &AppState) {
    if let Ok(_op) = state.op_lock.lock() {
        if let Ok(mut engine) = state.gamemode.lock() {
            engine.force_stop(state.os.as_ref());
            let view = engine.view();
            if let Ok(mut gs) = state.game_state.lock() {
                *gs = view;
            }
        }
    }
}

fn main() {
    let Some(_single_instance_guard) =
        exbooster_core::os::native::acquire_single_instance("EXBooster_SingleInstance")
    else {
        exbooster_core::os::native::signal_wake_event("EXBooster_ShowMain");
        return;
    };

    let settings_path = settings::default_path();
    let initial_settings = settings::load(&settings_path);
    let os: Arc<dyn OsContext> = Arc::new(WindowsOs);
    let op_lock_arc = Arc::new(Mutex::new(()));
    let settings_arc = Arc::new(Mutex::new(initial_settings));
    let gm_path = gamemode::default_state_path();
    let gamemode_arc = Arc::new(Mutex::new(GameModeEngine::new(gm_path.clone())));
    let game_state_arc = Arc::new(Mutex::new(GameStateView::default()));

    let state = AppState {
        os: Arc::clone(&os),
        store: SnapshotStore::new(default_dir()),
        op_lock: Arc::clone(&op_lock_arc),
        hw: OnceLock::new(),
        settings: Arc::clone(&settings_arc),
        settings_path,
        sampler: Mutex::new(None),
        reports_dir: telemetry::reports_dir(),
        gamemode: Arc::clone(&gamemode_arc),
        game_state: Arc::clone(&game_state_arc),
    };

    let app = tauri::Builder::default()
        .manage(state)
        .setup(move |app| {
            let _ = gamemode::recover(os.as_ref(), &gm_path);
            tray::setup_tray(app)?;

            if let Some(wake_ev) =
                exbooster_core::os::native::create_wake_event("EXBooster_ShowMain")
            {
                let wake_handle = app.handle().clone();
                std::thread::spawn(move || {
                    while wake_ev.wait_forever() {
                        tray::open_or_create_main(&wake_handle);
                    }
                });
            }

            let app_handle = app.handle().clone();
            let os_w = Arc::clone(&os);
            let op_lock_w = Arc::clone(&op_lock_arc);
            let cfg_w = Arc::clone(&settings_arc);
            let gm_w = Arc::clone(&gamemode_arc);
            let gs_w = Arc::clone(&game_state_arc);

            std::thread::spawn(move || {
                loop {
                    std::thread::sleep(Duration::from_secs(2));
                    let Ok(_op) = op_lock_w.try_lock() else {
                        continue;
                    };
                    let cfg = cfg_w.lock().map(|s| s.clone()).unwrap_or_default();
                    let mut engine = match gm_w.lock() {
                        Ok(g) => g,
                        Err(_) => continue,
                    };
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
            commands::apply_tweaks_batch,
            commands::revert_tweak,
            commands::smart_boost,
            commands::restore_snapshot,
            commands::restore_all,
            commands::get_settings,
            commands::save_settings,
            commands::run_action,
            commands::measure_dns,
            commands::auto_dns,
            commands::network_check,
            commands::fix_network,
            commands::list_startup,
            commands::set_startup,
            commands::deep_scan_background,
            commands::auto_select_background,
            commands::set_persistence_enabled,
            commands::suspend_process_safe,
            commands::resume_process_safe,
            commands::list_index_drives,
            commands::set_index_excluded,
            commands::cleaner_scan,
            commands::cleaner_clean,
            commands::get_telemetry,
            commands::measure_game_servers,
            commands::capture_benchmark,
            commands::save_benchmark_report,
            commands::list_reports,
            commands::get_game_state,
        ])
        .build(tauri::generate_context!())
        .expect("error while building EXBooster");

    app.run(|app_handle, event| match event {
        RunEvent::WindowEvent {
            label,
            event: WindowEvent::Destroyed,
            ..
        } if label == "main" => {
            if let Ok(mut s) = app_handle.state::<AppState>().sampler.lock() {
                *s = None;
            }
        }
        RunEvent::ExitRequested { code, api, .. } => {
            let state = app_handle.state::<AppState>();
            let run_bg = state
                .settings
                .lock()
                .map(|s| s.run_in_background)
                .unwrap_or(true);
            if code.is_none() && run_bg {
                api.prevent_exit();
            } else {
                stop_gamemode(&state);
            }
        }
        _ => {}
    });
}
