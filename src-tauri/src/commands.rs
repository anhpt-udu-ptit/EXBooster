use tauri::State;

use exbooster_core::hardware::{detect, HardwareProfile};
use exbooster_core::snapshot::Session;

use crate::AppState;

#[tauri::command]
pub fn get_hardware_profile(state: State<AppState>) -> Result<HardwareProfile, String> {
    detect(state.os.as_ref()).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_snapshots(state: State<AppState>) -> Result<Vec<Session>, String> {
    state.store.list().map_err(|e| e.to_string())
}
