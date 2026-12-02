use std::net::Ipv4Addr;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;
use tauri::State;

use exbooster_core::cleaner::{self, CleanReport, ScanEntry};
use exbooster_core::gamemode::GameStateView;
use exbooster_core::hardware::{detect, HardwareProfile};
use exbooster_core::os::Action;
use exbooster_core::settings::{self, DnsProvider, Settings};
use exbooster_core::snapshot::{RestoreReport, Session};
use exbooster_core::telemetry::windows::{capture_benchmark as win_capture_benchmark, Sampler};
use exbooster_core::telemetry::{self, Benchmark, BenchmarkReport, GameServerPing, Sample};
use exbooster_core::tweaks::indexing::{self, IndexDrive};
use exbooster_core::tweaks::network::{
    self, AutoDnsReport, NetworkDiagnosticReport, NetworkFixReport,
};
use exbooster_core::tweaks::startup::{self, AutoSelectTargets, DeepScanReport, StartupEntry};
use exbooster_core::tweaks::{self, Pillar, RollbackKind, SmartBoostReport, Tier, TweakCtx};

use crate::AppState;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TweakView {
    pub id: &'static str,
    pub pillar: Pillar,
    pub tier: Tier,
    pub requires_reboot: bool,
    pub anti_cheat_safe: bool,
    pub brief_network_drop: bool,
    pub rollback_kind: RollbackKind,
    pub targets: &'static [&'static str],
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
                    anti_cheat_safe: meta.anti_cheat_safe,
                    brief_network_drop: meta.brief_network_drop,
                    rollback_kind: meta.rollback_kind,
                    targets: meta.targets,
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
            anti_cheat_safe: meta.anti_cheat_safe,
            brief_network_drop: meta.brief_network_drop,
            rollback_kind: meta.rollback_kind,
            targets: meta.targets,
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
    let mut cfg = state.settings.lock().map_err(|e| e.to_string())?.clone();
    let report = {
        let ctx = TweakCtx {
            os: state.os.as_ref(),
            store: &state.store,
            hw: &hw,
            settings: &cfg,
        };
        tweaks::smart_boost(&ctx).map_err(|e| e.to_string())?
    };

    if let Ok(dns_rep) = network::auto_select_and_apply_dns(state.os.as_ref(), &state.store) {
        if dns_rep.applied {
            cfg.dns_provider = dns_rep.chosen;
        }
    }
    if let Ok(scan) = startup::deep_scan(state.os.as_ref()) {
        for exe in startup::auto_select_safe_exes(&scan) {
            if !cfg
                .suspend_exes
                .iter()
                .any(|existing| existing.eq_ignore_ascii_case(&exe))
            {
                cfg.suspend_exes.push(exe);
            }
        }
    }
    cfg.game_mode_enabled = true;
    settings::sanitize(&mut cfg);
    let _ = settings::save(&state.settings_path, &cfg);
    *state.settings.lock().map_err(|e| e.to_string())? = cfg;

    Ok(report)
}

#[tauri::command(async)]
pub fn apply_tweaks_batch(
    state: State<'_, AppState>,
    ids: Vec<String>,
) -> Result<SmartBoostReport, String> {
    let _guard = state.op_lock.lock().map_err(|e| e.to_string())?;
    let hw = get_hw(&state)?;
    let cfg = state.settings.lock().map_err(|e| e.to_string())?.clone();
    let ctx = TweakCtx {
        os: state.os.as_ref(),
        store: &state.store,
        hw: &hw,
        settings: &cfg,
    };
    tweaks::apply_batch(&ctx, &ids).map_err(|e| e.to_string())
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
    let mut cleaned = settings;
    settings::sanitize(&mut cleaned);
    settings::save(&state.settings_path, &cleaned).map_err(|e| e.to_string())?;
    *state.settings.lock().map_err(|e| e.to_string())? = cleaned;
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
        DnsProvider::Quad9,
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
pub fn auto_dns(state: State<'_, AppState>) -> Result<AutoDnsReport, String> {
    let _guard = state.op_lock.lock().map_err(|e| e.to_string())?;
    let report = network::auto_select_and_apply_dns(state.os.as_ref(), &state.store)
        .map_err(|e| e.to_string())?;
    if report.applied {
        let mut cfg = state.settings.lock().map_err(|e| e.to_string())?.clone();
        cfg.dns_provider = report.chosen;
        settings::save(&state.settings_path, &cfg).map_err(|e| e.to_string())?;
        *state.settings.lock().map_err(|e| e.to_string())? = cfg;
    }
    Ok(report)
}

#[tauri::command(async)]
pub fn network_check(state: State<'_, AppState>) -> Result<NetworkDiagnosticReport, String> {
    network::diagnose_network(state.os.as_ref()).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn fix_network(
    state: State<'_, AppState>,
    reset_stack: bool,
) -> Result<NetworkFixReport, String> {
    let _guard = state.op_lock.lock().map_err(|e| e.to_string())?;
    network::fix_network(state.os.as_ref(), &state.store, reset_stack).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn auto_select_background(state: State<'_, AppState>) -> Result<AutoSelectTargets, String> {
    let scan = startup::deep_scan(state.os.as_ref()).map_err(|e| e.to_string())?;
    Ok(startup::auto_select_safe_targets(&scan))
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
pub fn deep_scan_background(state: State<'_, AppState>) -> Result<DeepScanReport, String> {
    startup::deep_scan(state.os.as_ref()).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn set_persistence_enabled(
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
    startup::set_persistence_enabled(&ctx, &id, enabled).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn suspend_process_safe(state: State<'_, AppState>, pid: u32) -> Result<(), String> {
    let _guard = state.op_lock.lock().map_err(|e| e.to_string())?;
    startup::suspend_background_process(state.os.as_ref(), pid).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn resume_process_safe(state: State<'_, AppState>, pid: u32) -> Result<(), String> {
    let _guard = state.op_lock.lock().map_err(|e| e.to_string())?;
    startup::resume_background_process(state.os.as_ref(), pid).map_err(|e| e.to_string())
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

#[tauri::command(async)]
pub fn cleaner_scan() -> Vec<ScanEntry> {
    let targets = cleaner::default_targets();
    cleaner::scan(&targets)
}

#[tauri::command(async)]
pub fn cleaner_clean(state: State<'_, AppState>, ids: Vec<String>) -> Result<CleanReport, String> {
    let _guard = state.op_lock.lock().map_err(|e| e.to_string())?;
    let targets = cleaner::default_targets();
    Ok(cleaner::clean(&targets, &ids))
}

#[tauri::command(async)]
pub fn get_telemetry(state: State<'_, AppState>) -> Result<Sample, String> {
    let mut guard = state.sampler.lock().map_err(|e| e.to_string())?;
    if guard.is_none() {
        *guard = Some(Sampler::new().map_err(|e| e.to_string())?);
    }
    let sampler = guard.as_mut().ok_or("sampler unavailable")?;
    Ok(sampler.sample(Ipv4Addr::new(1, 1, 1, 1)))
}

#[tauri::command(async)]
pub fn measure_game_servers(state: State<'_, AppState>) -> Result<Vec<GameServerPing>, String> {
    Ok(telemetry::measure_game_servers(state.os.as_ref()))
}

#[tauri::command(async)]
pub fn capture_benchmark(seconds: Option<u64>) -> Result<Benchmark, String> {
    win_capture_benchmark(seconds.unwrap_or(5), Ipv4Addr::new(1, 1, 1, 1))
        .map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn save_benchmark_report(
    state: State<'_, AppState>,
    before: Benchmark,
    after: Benchmark,
    smart_boost: SmartBoostReport,
) -> Result<BenchmarkReport, String> {
    let _guard = state.op_lock.lock().map_err(|e| e.to_string())?;
    let id = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .to_string();
    let deltas = telemetry::compare(&before, &after);
    let report = BenchmarkReport {
        id,
        before,
        after,
        deltas,
        smart_boost,
    };
    telemetry::save_report(&state.reports_dir, &report).map_err(|e| e.to_string())?;
    Ok(report)
}

#[tauri::command(async)]
pub fn list_reports(state: State<'_, AppState>) -> Result<Vec<BenchmarkReport>, String> {
    telemetry::list_reports(&state.reports_dir).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn get_game_state(state: State<'_, AppState>) -> Result<GameStateView, String> {
    Ok(state.game_state.lock().map_err(|e| e.to_string())?.clone())
}
