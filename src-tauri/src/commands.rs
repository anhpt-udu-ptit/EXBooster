use std::net::Ipv4Addr;

use serde::Serialize;
use tauri::State;

use exbooster_core::hardware::{detect, HardwareProfile};
use exbooster_core::os::Action;
use exbooster_core::settings::{self, DnsProvider, Settings};
use exbooster_core::snapshot::{RestoreReport, Session};
use exbooster_core::tweaks::indexing::{self, IndexDrive};
use exbooster_core::tweaks::startup::{self, StartupEntry};
use exbooster_core::tweaks::{self, Pillar, SmartBoostReport, Tier, TweakCtx};

use crate::AppState;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TweakView {
    pub id: &'static str,
    pub pillar: Pillar,
    pub tier: Tier,
    pub requires_reboot: bool,
    pub smart: bool,
    pub applied: Option<bool>,
    pub unsupported: Option<String>,
    pub error: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DnsPingResult {
    pub provider: DnsProvider,
    pub ms: Option<u32>,
}

fn get_hw(state: &AppState) -> Result<HardwareProfile, String> {
    if let Some(hw) = state.hw.get() {
        return Ok(hw.clone());
    }
    let hw = detect(state.os.as_ref()).map_err(|e| e.to_string())?;
    let _ = state.hw.set(hw.clone());
    Ok(hw)
}

#[tauri::command(async)]
pub fn get_hardware_profile(state: State<'_, AppState>) -> Result<HardwareProfile, String> {
    get_hw(&state)
}

#[tauri::command(async)]
pub fn list_snapshots(state: State<'_, AppState>) -> Result<Vec<Session>, String> {
    state.store.list().map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn is_elevated(state: State<'_, AppState>) -> bool {
    state.os.is_elevated()
}

#[tauri::command(async)]
pub fn list_tweaks(state: State<'_, AppState>) -> Result<Vec<TweakView>, String> {
    let hw = get_hw(&state)?;
    let cfg = state.settings.lock().map_err(|e| e.to_string())?.clone();
    let ctx = TweakCtx {
        os: state.os.as_ref(),
        store: &state.store,
        hw: &hw,
        settings: &cfg,
    };

    let mut out = Vec::new();
    for tweak in tweaks::all() {
        let meta = tweak.meta();
        let smart = tweak.smart(&hw);
        let unsupported = match tweak.unsupported(&ctx) {
            Ok(u) => u.map(str::to_string),
            Err(e) => {
                out.push(TweakView {
                    id: meta.id,
                    pillar: meta.pillar,
                    tier: meta.tier,
                    requires_reboot: meta.requires_reboot,
                    smart,
                    applied: None,
                    unsupported: None,
                    error: Some(e.to_string()),
                });
                continue;
            }
        };

        let (applied, error) = if unsupported.is_some() {
            (None, None)
        } else {
            match tweak.inspect(&ctx) {
                Ok(b) => (Some(b), None),
                Err(e) => (None, Some(e.to_string())),
            }
        };

        out.push(TweakView {
            id: meta.id,
            pillar: meta.pillar,
            tier: meta.tier,
            requires_reboot: meta.requires_reboot,
            smart,
            applied,
            unsupported,
            error,
        });
    }
    Ok(out)
}

#[tauri::command(async)]
pub fn apply_tweak(state: State<'_, AppState>, id: String) -> Result<Session, String> {
    let _guard = state.op_lock.lock().map_err(|e| e.to_string())?;
    let hw = get_hw(&state)?;
    let cfg = state.settings.lock().map_err(|e| e.to_string())?.clone();
    let tweak = tweaks::find(&id).ok_or_else(|| format!("Unknown tweak: {id}"))?;
    if tweak.meta().tier == Tier::Expert && !cfg.expert_unlocked {
        return Err("Expert mode is locked".into());
    }
    let ctx = TweakCtx {
        os: state.os.as_ref(),
        store: &state.store,
        hw: &hw,
        settings: &cfg,
    };
    tweaks::apply_one(&ctx, &id).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn revert_tweak(state: State<'_, AppState>, id: String) -> Result<RestoreReport, String> {
    let _guard = state.op_lock.lock().map_err(|e| e.to_string())?;
    let hw = get_hw(&state)?;
    let cfg = state.settings.lock().map_err(|e| e.to_string())?.clone();
    let ctx = TweakCtx {
        os: state.os.as_ref(),
        store: &state.store,
        hw: &hw,
        settings: &cfg,
    };
    tweaks::revert(&ctx, &id).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn smart_boost(state: State<'_, AppState>) -> Result<SmartBoostReport, String> {
    let _guard = state.op_lock.lock().map_err(|e| e.to_string())?;
    let hw = get_hw(&state)?;
    let cfg = state.settings.lock().map_err(|e| e.to_string())?.clone();
    let ctx = TweakCtx {
        os: state.os.as_ref(),
        store: &state.store,
        hw: &hw,
        settings: &cfg,
    };
    tweaks::smart_boost(&ctx).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn restore_snapshot(state: State<'_, AppState>, id: String) -> Result<RestoreReport, String> {
    let _guard = state.op_lock.lock().map_err(|e| e.to_string())?;
    state
        .store
        .restore_session(state.os.as_ref(), &id)
        .map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn restore_all(state: State<'_, AppState>) -> Result<RestoreReport, String> {
    let _guard = state.op_lock.lock().map_err(|e| e.to_string())?;
    state
        .store
        .restore_all(state.os.as_ref())
        .map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn get_settings(state: State<'_, AppState>) -> Result<Settings, String> {
    Ok(state.settings.lock().map_err(|e| e.to_string())?.clone())
}

#[tauri::command(async)]
pub fn save_settings(state: State<'_, AppState>, settings: Settings) -> Result<(), String> {
    let _guard = state.op_lock.lock().map_err(|e| e.to_string())?;
    settings::save(&state.settings_path, &settings).map_err(|e| e.to_string())?;
    *state.settings.lock().map_err(|e| e.to_string())? = settings;
    Ok(())
}

#[tauri::command(async)]
pub fn run_action(state: State<'_, AppState>, action: Action) -> Result<String, String> {
    let _guard = state.op_lock.lock().map_err(|e| e.to_string())?;
    state.os.run_action(action).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn measure_dns(state: State<'_, AppState>) -> Result<Vec<DnsPingResult>, String> {
    let providers = [
        DnsProvider::Cloudflare,
        DnsProvider::Google,
        DnsProvider::NextDns,
    ];
    let mut results = Vec::with_capacity(providers.len());
    for provider in providers {
        let ip: Ipv4Addr = provider
            .primary_ip()
            .parse()
            .map_err(|e: std::net::AddrParseError| e.to_string())?;
        let ms = state.os.ping_ms(ip, 1500);
        results.push(DnsPingResult { provider, ms });
    }
    Ok(results)
}

#[tauri::command(async)]
pub fn list_startup(state: State<'_, AppState>) -> Result<Vec<StartupEntry>, String> {
    startup::list(state.os.as_ref()).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn set_startup(
    state: State<'_, AppState>,
    id: String,
    enabled: bool,
) -> Result<(), String> {
    let _guard = state.op_lock.lock().map_err(|e| e.to_string())?;
    let hw = get_hw(&state)?;
    let cfg = state.settings.lock().map_err(|e| e.to_string())?.clone();
    let ctx = TweakCtx {
        os: state.os.as_ref(),
        store: &state.store,
        hw: &hw,
        settings: &cfg,
    };
    startup::set_startup(&ctx, &id, enabled).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn list_index_drives(state: State<'_, AppState>) -> Result<Vec<IndexDrive>, String> {
    indexing::list_drives(state.os.as_ref()).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn set_index_excluded(
    state: State<'_, AppState>,
    letter: String,
    excluded: bool,
) -> Result<(), String> {
    let _guard = state.op_lock.lock().map_err(|e| e.to_string())?;
    let hw = get_hw(&state)?;
    let cfg = state.settings.lock().map_err(|e| e.to_string())?.clone();
    let ctx = TweakCtx {
        os: state.os.as_ref(),
        store: &state.store,
        hw: &hw,
        settings: &cfg,
    };
    indexing::set_excluded(&ctx, &letter, excluded).map_err(|e| e.to_string())
}
