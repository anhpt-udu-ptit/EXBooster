use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::os::{Hive, OsContext, RegKey, RegValue, SignatureStatus};
use crate::tweaks::{TweakCtx, PROTECTED_SERVICES};
use crate::{CoreError, Result};

const PROTECTED_MARKERS: &[&str] = &[
    "securityhealth",
    "windows defender",
    "defenderaiplatform",
    "msmpeng",
    "nissrv",
    "mpdefendercore",
    "vanguard",
    "vgtray",
    "vgc",
    "vgk",
    "riotclient",
    "faceit",
    "easyanticheat",
    "battleye",
    "beservice",
    "bedaisy",
    "ricochet",
    "rtkaud",
    "realtek",
    "nahimic",
    "intelaudioservice",
    "bluetooth",
    "bthserv",
    "wlansvc",
    "wlanext",
    "audiosrv",
    "audiodg",
    "spooler",
    "spoolsv",
    "exbooster",
    // GPU / Graphics / Display & Thermal / OEM Hardware Platform Drivers
    "nvcontainer",
    "nvdisplay",
    "amdrsserv",
    "intelgraphicssoftware",
    "intelcphdcpsvc",
    "igfx",
    "ipfsvc",
    "ipf_uf",
    "ipf_helper",
    "xtuservice",
    "jhi_service",
    "presentmonservice",
    "lenovovantage",
    "lenovoutilityservice",
    "gamingservices",
    // Input / RawInput / IME / Global Hook Apps (prevent system-wide input freeze)
    "unikey",
    "evkey",
    "openkey",
    "gameinput",
    "fnhotkey",
    "textinputhost",
    "tabtip",
    "autohotkey",
    "powertoys",
    "razer",
    "synapse",
    "icue",
    "corsair",
    "steelseries",
    "wooting",
];

pub const PROTECTED_PROCESS_EXES: &[&str] = &[
    "system",
    "idle",
    "system idle process",
    "registry",
    "memcompression",
    "memory compression",
    "secure system",
    "lsaiso.exe",
    "smss.exe",
    "csrss.exe",
    "wininit.exe",
    "winlogon.exe",
    "services.exe",
    "lsass.exe",
    "svchost.exe",
    "dwm.exe",
    "explorer.exe",
    "sihost.exe",
    "fontdrvhost.exe",
    "ctfmon.exe",
    "conhost.exe",
    "dllhost.exe",
    "runtimebroker.exe",
    "applicationframehost.exe",
    "shellexperiencehost.exe",
    "startmenuexperiencehost.exe",
    "shellhost.exe",
    "searchhost.exe",
    "searchindexer.exe",
    "backgroundtaskhost.exe",
    "useroobebroker.exe",
    "locator.exe",
    "taskhostw.exe",
    "wudfhost.exe",
    "wlanext.exe",
    "wmiprvse.exe",
    "wmiapsrv.exe",
    "unsecapp.exe",
    "wmiregistrationservice.exe",
    "chxsmartscreen.exe",
    "audiodg.exe",
    "spoolsv.exe",
    "msmpeng.exe",
    "nissrv.exe",
    "mpdefendercoreService.exe",
    "defenderaiplatformhost.exe",
    "securityhealthservice.exe",
    "securityhealthsystray.exe",
    "sgrmbroker.exe",
    "vgc.exe",
    "vgtray.exe",
    "riotclientservices.exe",
    "easyanticheat.exe",
    "easyanticheat_eos.exe",
    "beservice.exe",
    "bedaisy.sys",
    "faceitservice.exe",
    "faceitclient.exe",
    "steamservice.exe",
    "nvdisplay.container.exe",
    "nvcontainer.exe",
    "amdrsserv.exe",
    "intelgraphicssoftware.service.exe",
    "intelgraphicssoftware.service.graphics.exe",
    "intelcphdcpsvc.exe",
    "intelaudioservice.exe",
    "nahimicservice.exe",
    "nahimicapo4volume.exe",
    "ipfsvc.exe",
    "ipf_uf.exe",
    "ipf_helper.exe",
    "xtuservice.exe",
    "jhi_service.exe",
    "presentmonservice.exe",
    "lenovovantageservice.exe",
    "lenovoutilityservice.exe",
    "gamingservices.exe",
    "gamingservicesnet.exe",
    "xboxservice.exe",
    "unikeynt.exe",
    "unikey.exe",
    "evkey64.exe",
    "evkey32.exe",
    "openkey64.exe",
    "openkey32.exe",
    "gameinputrawinputproxy.exe",
    "gameinputredistservice.exe",
    "gameinputsvc.exe",
    "fnhotkeyutility.exe",
    "fnhotkeycapslknumlk.exe",
    "textinputhost.exe",
    "tabtip.exe",
    "exbooster.exe",
];

const TELEMETRY_OR_UPDATER_HINTS: &[&str] = &[
    "updater",
    "update",
    "telemetry",
    "appraiser",
    "consolidator",
    "usbceip",
    "queuereporting",
    "crashhandler",
    "crashreporter",
    "feedback",
    "autoupdate",
    "softwareupdate",
];

const BENIGN_WMI_NAMES: &[&str] = &["scm event log consumer", "scm event log filter", "bvtfilter"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StartupSource {
    HkcuRun,
    HklmRun,
    HklmRun32,
    UserFolder,
    CommonFolder,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartupEntry {
    pub id: String,
    pub name: String,
    pub command: String,
    pub source: StartupSource,
    pub enabled: bool,
    pub protected: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PersistenceKind {
    HkcuRun,
    HklmRun,
    HklmRun32,
    HkcuRunOnce,
    HklmRunOnce,
    HklmRunOnce32,
    HkcuPolicyRun,
    HklmPolicyRun,
    UserFolder,
    CommonFolder,
    ScheduledTask,
    NonMsService,
    UwpBackground,
    WmiSubscription,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WindowVisibility {
    Visible,
    HiddenTray,
    Windowless,
    SessionZero,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RiskLevel {
    Protected,
    Low,
    Medium,
    High,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackgroundProcessItem {
    pub pid: u32,
    pub parent_pid: u32,
    pub name: String,
    pub exe_path: Option<String>,
    pub session_id: u32,
    pub visibility: WindowVisibility,
    pub memory_mb: u64,
    pub cpu_time_ms: u64,
    #[serde(default)]
    pub cpu_pct: f32,
    #[serde(default)]
    pub gpu_pct: f32,
    #[serde(default)]
    pub net_kbps: f32,
    pub signature: SignatureStatus,
    pub publisher: Option<String>,
    pub trigger_source: Option<String>,
    pub risk: RiskLevel,
    pub protected: bool,
    pub protected_reason: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PersistenceItem {
    pub id: String,
    pub name: String,
    pub command: String,
    pub kind: PersistenceKind,
    pub location: String,
    pub enabled: bool,
    pub protected: bool,
    pub read_only: bool,
    pub risk: RiskLevel,
    pub detail: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeepScanSummary {
    pub total_processes: usize,
    pub hidden_or_windowless: usize,
    pub session_zero_count: usize,
    pub unsigned_processes: usize,
    pub total_persistence: usize,
    pub wmi_warnings: usize,
    pub protected_count: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeepScanReport {
    pub summary: DeepScanSummary,
    pub processes: Vec<BackgroundProcessItem>,
    pub persistence: Vec<PersistenceItem>,
}

fn is_protected_name(name: &str, command: &str) -> bool {
    let combined = format!("{name} {command}").to_lowercase();
    if PROTECTED_MARKERS.iter().any(|m| combined.contains(m)) {
        return true;
    }
    PROTECTED_SERVICES
        .iter()
        .any(|svc| name.eq_ignore_ascii_case(svc))
}

pub fn protected_process_reason(pid: u32, name: &str, exe_path: Option<&str>) -> Option<&'static str> {
    if pid == 0 || pid == 4 {
        return Some("kernelSystem");
    }
    if pid == std::process::id() || name.eq_ignore_ascii_case("exbooster.exe") {
        return Some("selfApp");
    }
    if PROTECTED_PROCESS_EXES
        .iter()
        .any(|p| p.eq_ignore_ascii_case(name))
    {
        let low = name.to_lowercase();
        if low.contains("vgc")
            || low.contains("vgtray")
            || low.contains("faceit")
            || low.contains("easyanticheat")
            || low.contains("beservice")
            || low.contains("bedaisy")
        {
            return Some("antiCheat");
        }
        if low.contains("msmpeng")
            || low.contains("nissrv")
            || low.contains("securityhealth")
            || low.contains("mpdefender")
            || low.contains("sgrmbroker")
        {
            return Some("windowsSecurity");
        }
        return Some("coreSystem");
    }
    let path_str = exe_path.unwrap_or("");
    if is_protected_name(name, path_str) {
        let low = format!("{name} {path_str}").to_lowercase();
        if low.contains("vanguard")
            || low.contains("faceit")
            || low.contains("easyanticheat")
            || low.contains("battleye")
            || low.contains("ricochet")
        {
            return Some("antiCheat");
        }
        if low.contains("defender") || low.contains("securityhealth") {
            return Some("windowsSecurity");
        }
        return Some("essentialDriver");
    }
    None
}

fn is_protected(name: &str, command: &str) -> bool {
    is_protected_name(name, command)
}

fn value_to_command(v: &RegValue) -> Option<String> {
    match v {
        RegValue::Sz(s) | RegValue::ExpandSz(s) => Some(s.clone()),
        _ => None,
    }
}

fn is_approved_enabled(os: &dyn OsContext, hive: Hive, approved_path: &str, name: &str) -> bool {
    let key = RegKey {
        hive,
        path: approved_path.into(),
        name: name.into(),
    };
    match os.reg_get(&key) {
        Ok(Some(RegValue::Binary(bytes))) if !bytes.is_empty() => (bytes[0] & 1) == 0,
        _ => true,
    }
}

fn approved_target(source: StartupSource) -> (Hive, &'static str) {
    match source {
        StartupSource::HkcuRun => (
            Hive::Hkcu,
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run",
        ),
        StartupSource::HklmRun => (
            Hive::Hklm,
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run",
        ),
        StartupSource::HklmRun32 => (
            Hive::Hklm,
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run32",
        ),
        StartupSource::UserFolder => (
            Hive::Hkcu,
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder",
        ),
        StartupSource::CommonFolder => (
            Hive::Hklm,
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder",
        ),
    }
}

fn default_startup_folders() -> (PathBuf, PathBuf) {
    let user = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_default()
        .join(r"Microsoft\Windows\Start Menu\Programs\Startup");
    let common = std::env::var_os("ProgramData")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"))
        .join(r"Microsoft\Windows\Start Menu\Programs\Startup");
    (user, common)
}

pub fn list(os: &dyn OsContext) -> Result<Vec<StartupEntry>> {
    let (user_dir, common_dir) = default_startup_folders();
    list_with_folders(os, Some(&user_dir), Some(&common_dir))
}

pub fn list_with_folders(
    os: &dyn OsContext,
    user_folder: Option<&Path>,
    common_folder: Option<&Path>,
) -> Result<Vec<StartupEntry>> {
    let mut entries = Vec::new();

    let reg_sources = [
        (
            StartupSource::HkcuRun,
            "hkcu_run",
            Hive::Hkcu,
            r"Software\Microsoft\Windows\CurrentVersion\Run",
        ),
        (
            StartupSource::HklmRun,
            "hklm_run",
            Hive::Hklm,
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run",
        ),
        (
            StartupSource::HklmRun32,
            "hklm_run32",
            Hive::Hklm,
            r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Run",
        ),
    ];

    for (source, prefix, hive, run_path) in reg_sources {
        let (app_hive, app_path) = approved_target(source);
        for (name, val) in os.reg_values(hive, run_path)? {
            let Some(command) = value_to_command(&val) else {
                continue;
            };
            let enabled = is_approved_enabled(os, app_hive, app_path, &name);
            let protected = is_protected(&name, &command);
            entries.push(StartupEntry {
                id: format!("{prefix}:{name}"),
                name,
                command,
                source,
                enabled,
                protected,
            });
        }
    }

    let folder_sources = [
        (StartupSource::UserFolder, "user_folder", user_folder),
        (StartupSource::CommonFolder, "common_folder", common_folder),
    ];

    for (source, prefix, maybe_dir) in folder_sources {
        let Some(dir) = maybe_dir else { continue };
        if !dir.exists() {
            continue;
        }
        let (app_hive, app_path) = approved_target(source);
        if let Ok(rd) = fs::read_dir(dir) {
            for item in rd.flatten() {
                let path = item.path();
                if path.is_dir() {
                    continue;
                }
                let Some(fname) = path.file_name().and_then(|s| s.to_str()) else {
                    continue;
                };
                if fname.eq_ignore_ascii_case("desktop.ini") {
                    continue;
                }
                let command = path.display().to_string();
                let enabled = is_approved_enabled(os, app_hive, app_path, fname);
                let protected = is_protected(fname, &command);
                entries.push(StartupEntry {
                    id: format!("{prefix}:{fname}"),
                    name: fname.to_string(),
                    command,
                    source,
                    enabled,
                    protected,
                });
            }
        }
    }

    Ok(entries)
}

fn current_filetime_le() -> [u8; 8] {
    let unix_100ns = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos()
        / 100;
    let filetime = (unix_100ns as u64).saturating_add(116_444_736_000_000_000);
    filetime.to_le_bytes()
}

pub fn set_startup(ctx: &TweakCtx, id: &str, enabled: bool) -> Result<()> {
    let (user_dir, common_dir) = default_startup_folders();
    set_startup_with_folders(ctx, Some(&user_dir), Some(&common_dir), id, enabled)
}

pub fn set_startup_with_folders(
    ctx: &TweakCtx,
    user_folder: Option<&Path>,
    common_folder: Option<&Path>,
    id: &str,
    enabled: bool,
) -> Result<()> {
    let entries = list_with_folders(ctx.os, user_folder, common_folder)?;
    let entry = entries
        .into_iter()
        .find(|e| e.id == id)
        .ok_or_else(|| CoreError::NotFound(format!("startup entry {id}")))?;

    if entry.protected {
        return Err(CoreError::Command(format!(
            "startup entry '{}' is protected",
            entry.name
        )));
    }

    let (hive, app_path) = approved_target(entry.source);
    let key = RegKey {
        hive,
        path: app_path.into(),
        name: entry.name.clone(),
    };
    let bytes = if enabled {
        vec![0x02, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]
    } else {
        let mut b = vec![0x03, 0, 0, 0];
        b.extend_from_slice(&current_filetime_le());
        b
    };

    let mut session = ctx
        .store
        .begin(ctx.os, &format!("startup:{}", entry.name))?;
    ctx.store.record_and_set(
        ctx.os,
        &mut session,
        &format!("startup:{id}"),
        &key,
        &RegValue::Binary(bytes),
    )
}

fn is_suspicious_exe_path(path: &str) -> bool {
    let low = path.to_lowercase();
    low.contains(r"\appdata\local\temp\")
        || low.contains(r"\users\public\")
        || low.contains(r"\programdata\temp\")
}

fn is_standard_program_dir(path: &str) -> bool {
    let low = path.to_lowercase();
    low.contains(r"\program files\")
        || low.contains(r"\program files (x86)\")
        || low.contains(r"\windows\system32\")
        || low.contains(r"\windows\syswow64\")
}

fn is_suspicious_path(path: &str) -> bool {
    let low = path.to_lowercase();
    is_suspicious_exe_path(path)
        || low.contains("powershell")
        || low.contains("wscript.exe")
        || low.contains("cscript.exe")
        || low.contains("mshta.exe")
}

fn is_updater_or_telemetry(name: &str, command: &str) -> bool {
    let low = format!("{name} {command}").to_lowercase();
    TELEMETRY_OR_UPDATER_HINTS.iter().any(|h| low.contains(h))
}

fn extract_exe_stem(command: &str) -> Option<String> {
    let trimmed = command.trim();
    if trimmed.is_empty() {
        return None;
    }
    let token = if let Some(rest) = trimmed.strip_prefix('"') {
        rest.split('"').next().unwrap_or(rest)
    } else {
        trimmed.split_whitespace().next().unwrap_or(trimmed)
    };
    Path::new(token)
        .file_name()
        .and_then(|s| s.to_str())
        .map(|s| s.to_lowercase())
}

fn classify_persistence_risk(
    protected: bool,
    kind: PersistenceKind,
    name: &str,
    command: &str,
) -> RiskLevel {
    if protected {
        return RiskLevel::Protected;
    }
    if kind == PersistenceKind::WmiSubscription {
        let low = name.to_lowercase();
        if BENIGN_WMI_NAMES.iter().any(|b| low.contains(b)) {
            return RiskLevel::Low;
        }
        return RiskLevel::High;
    }
    if is_suspicious_path(command)
        || matches!(
            kind,
            PersistenceKind::HkcuPolicyRun | PersistenceKind::HklmPolicyRun
        )
    {
        return RiskLevel::High;
    }
    if is_updater_or_telemetry(name, command)
        || matches!(
            kind,
            PersistenceKind::ScheduledTask | PersistenceKind::NonMsService
        )
    {
        return RiskLevel::Medium;
    }
    RiskLevel::Low
}

fn classify_process_risk(
    protected: bool,
    visibility: WindowVisibility,
    signature: SignatureStatus,
    exe_path: Option<&str>,
    memory_mb: u64,
) -> RiskLevel {
    if protected {
        return RiskLevel::Protected;
    }
    let path_str = exe_path.unwrap_or("");
    if is_suspicious_exe_path(path_str) {
        return RiskLevel::High;
    }
    let is_hidden = matches!(
        visibility,
        WindowVisibility::Windowless
            | WindowVisibility::HiddenTray
            | WindowVisibility::SessionZero
    );
    if signature == SignatureStatus::Unsigned && is_hidden {
        return RiskLevel::High;
    }
    if signature == SignatureStatus::Unsigned {
        return RiskLevel::Medium;
    }
    // Anti-false-positive: Verified / Microsoft apps installed in standard directories
    // are Low risk unless consuming heavy memory (>= 512 MB).
    if matches!(
        signature,
        SignatureStatus::Microsoft | SignatureStatus::Verified
    ) && is_standard_program_dir(path_str)
    {
        return if memory_mb >= 512 {
            RiskLevel::Medium
        } else {
            RiskLevel::Low
        };
    }
    if memory_mb >= 350 || (is_hidden && signature != SignatureStatus::Microsoft) {
        return RiskLevel::Medium;
    }
    RiskLevel::Low
}

fn should_include_task(path: &str, name: &str, command: &str) -> bool {
    let path_low = path.to_lowercase();
    if !path_low.starts_with(r"\microsoft\windows\") {
        return true;
    }
    is_updater_or_telemetry(name, command)
}

pub fn deep_scan(os: &dyn OsContext) -> Result<DeepScanReport> {
    let (user_dir, common_dir) = default_startup_folders();
    deep_scan_with_folders(os, Some(&user_dir), Some(&common_dir))
}

pub fn deep_scan_with_folders(
    os: &dyn OsContext,
    user_folder: Option<&Path>,
    common_folder: Option<&Path>,
) -> Result<DeepScanReport> {
    let mut persistence: Vec<PersistenceItem> = Vec::new();

    // 1. Standard Startup (Run + Startup Folders)
    for entry in list_with_folders(os, user_folder, common_folder)? {
        let (kind, location) = match entry.source {
            StartupSource::HkcuRun => (
                PersistenceKind::HkcuRun,
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
            ),
            StartupSource::HklmRun => (
                PersistenceKind::HklmRun,
                r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Run",
            ),
            StartupSource::HklmRun32 => (
                PersistenceKind::HklmRun32,
                r"HKLM\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Run",
            ),
            StartupSource::UserFolder => (PersistenceKind::UserFolder, "User Startup Folder"),
            StartupSource::CommonFolder => (PersistenceKind::CommonFolder, "Common Startup Folder"),
        };
        let risk = classify_persistence_risk(entry.protected, kind, &entry.name, &entry.command);
        persistence.push(PersistenceItem {
            id: entry.id,
            name: entry.name,
            command: entry.command,
            kind,
            location: location.into(),
            enabled: entry.enabled,
            protected: entry.protected,
            read_only: entry.protected,
            risk,
            detail: None,
        });
    }

    // 2. RunOnce & Policies\Explorer\Run (stealth auto-run vectors)
    let extra_reg_sources = [
        (
            PersistenceKind::HkcuRunOnce,
            "hkcu_runonce",
            Hive::Hkcu,
            r"Software\Microsoft\Windows\CurrentVersion\RunOnce",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\RunOnce",
        ),
        (
            PersistenceKind::HklmRunOnce,
            "hklm_runonce",
            Hive::Hklm,
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\RunOnce",
            r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\RunOnce",
        ),
        (
            PersistenceKind::HklmRunOnce32,
            "hklm_runonce32",
            Hive::Hklm,
            r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\RunOnce",
            r"HKLM\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\RunOnce",
        ),
        (
            PersistenceKind::HkcuPolicyRun,
            "hkcu_policy_run",
            Hive::Hkcu,
            r"Software\Microsoft\Windows\CurrentVersion\Policies\Explorer\Run",
            r"HKCU\...\Policies\Explorer\Run",
        ),
        (
            PersistenceKind::HklmPolicyRun,
            "hklm_policy_run",
            Hive::Hklm,
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\Explorer\Run",
            r"HKLM\...\Policies\Explorer\Run",
        ),
    ];

    for (kind, prefix, hive, reg_path, label) in extra_reg_sources {
        for (name, val) in os.reg_values(hive, reg_path)? {
            let Some(command) = value_to_command(&val) else {
                continue;
            };
            let protected = is_protected(&name, &command);
            let risk = classify_persistence_risk(protected, kind, &name, &command);
            persistence.push(PersistenceItem {
                id: format!("{prefix}:{name}"),
                name,
                command,
                kind,
                location: label.into(),
                enabled: true,
                protected,
                read_only: protected,
                risk,
                detail: None,
            });
        }
    }

    // 3. Windows Scheduled Tasks (third-party + telemetry/updater tasks)
    for task in os.list_scheduled_tasks().unwrap_or_default() {
        if !should_include_task(&task.path, &task.name, &task.command) {
            continue;
        }
        let full_task = format!("{}{}", task.path, task.name);
        let protected = is_protected(&task.name, &format!("{} {}", task.path, task.command))
            || task.path.to_lowercase().contains("windows defender");
        let risk = classify_persistence_risk(
            protected,
            PersistenceKind::ScheduledTask,
            &task.name,
            &task.command,
        );
        persistence.push(PersistenceItem {
            id: format!("task:{full_task}"),
            name: task.name,
            command: task.command,
            kind: PersistenceKind::ScheduledTask,
            location: task.path,
            enabled: task.enabled,
            protected,
            read_only: protected,
            risk,
            detail: task.author,
        });
    }

    // 4. Non-Microsoft Windows Services
    for svc in os.list_non_ms_services().unwrap_or_default() {
        let protected = is_protected(&svc.name, &svc.image_path)
            || is_protected(&svc.display_name, &svc.image_path);
        let risk = classify_persistence_risk(
            protected,
            PersistenceKind::NonMsService,
            &svc.name,
            &svc.image_path,
        );
        persistence.push(PersistenceItem {
            id: format!("svc:{}", svc.name),
            name: svc.display_name,
            command: svc.image_path,
            kind: PersistenceKind::NonMsService,
            location: format!(r"HKLM\SYSTEM\CurrentControlSet\Services\{}", svc.name),
            enabled: svc.start_type != 4,
            protected,
            read_only: protected,
            risk,
            detail: Some(if svc.running {
                "Running".into()
            } else {
                "Stopped".into()
            }),
        });
    }

    // 5. UWP Background Apps
    const UWP_BG_ROOT: &str =
        r"Software\Microsoft\Windows\CurrentVersion\BackgroundAccessApplications";
    for pkg in os.reg_subkeys(Hive::Hkcu, UWP_BG_ROOT)? {
        let pkg_path = format!(r"{UWP_BG_ROOT}\{pkg}");
        let disabled_key = RegKey {
            hive: Hive::Hkcu,
            path: pkg_path.clone(),
            name: "Disabled".into(),
        };
        let disabled = matches!(os.reg_get(&disabled_key)?, Some(RegValue::Dword(1)));
        let low = pkg.to_lowercase();
        let protected = is_protected(&pkg, "")
            || low.starts_with("microsoft.windows.sechealthui")
            || low.starts_with("microsoft.windows.shellexperiencehost")
            || low.starts_with("microsoft.windows.startmenuexperiencehost");
        let risk = classify_persistence_risk(protected, PersistenceKind::UwpBackground, &pkg, "");
        persistence.push(PersistenceItem {
            id: format!("uwp_bg:{pkg}"),
            name: pkg.clone(),
            command: pkg,
            kind: PersistenceKind::UwpBackground,
            location: format!(r"HKCU\{pkg_path}"),
            enabled: !disabled,
            protected,
            read_only: protected,
            risk,
            detail: None,
        });
    }

    // 6. WMI Event Subscriptions (strictly Read-Only / Warning)
    for wmi in os.list_wmi_subscriptions().unwrap_or_default() {
        let risk = classify_persistence_risk(
            false,
            PersistenceKind::WmiSubscription,
            &wmi.name,
            &wmi.details,
        );
        persistence.push(PersistenceItem {
            id: format!("wmi:{}:{}", wmi.kind, wmi.name),
            name: wmi.name,
            command: wmi.details,
            kind: PersistenceKind::WmiSubscription,
            location: format!(r"root\subscription ({})", wmi.kind),
            enabled: true,
            protected: false,
            read_only: true,
            risk,
            detail: Some(wmi.kind),
        });
    }

    // Build trigger lookup map (exe filename -> persistence location)
    let mut trigger_map: HashMap<String, String> = HashMap::new();
    for item in &persistence {
        if let Some(stem) = extract_exe_stem(&item.command) {
            trigger_map
                .entry(stem)
                .or_insert_with(|| item.location.clone());
        }
    }

    // 7. Running Background Processes
    let mut processes: Vec<BackgroundProcessItem> = Vec::new();
    for proc in os.list_detailed_processes()? {
        let protected_reason =
            protected_process_reason(proc.pid, &proc.name, proc.exe_path.as_deref()).or_else(
                || {
                    if proc.session_id == 0 && proc.exe_path.is_none() {
                        Some("coreSystem")
                    } else {
                        None
                    }
                },
            );
        let protected = protected_reason.is_some();

        let visibility = if proc.session_id == 0 {
            WindowVisibility::SessionZero
        } else if proc.has_visible_window {
            WindowVisibility::Visible
        } else {
            let path_low = proc.exe_path.as_deref().unwrap_or("").to_lowercase();
            let is_win_sys = path_low.contains(r"\windows\system32\")
                || path_low.contains(r"\windows\syswow64\");
            if !is_win_sys && proc.exe_path.is_some() {
                WindowVisibility::HiddenTray
            } else {
                WindowVisibility::Windowless
            }
        };

        let trigger_source = trigger_map.get(&proc.name.to_lowercase()).cloned();
        let risk = classify_process_risk(
            protected,
            visibility,
            proc.signature,
            proc.exe_path.as_deref(),
            proc.memory_mb,
        );

        processes.push(BackgroundProcessItem {
            pid: proc.pid,
            parent_pid: proc.parent_pid,
            name: proc.name,
            exe_path: proc.exe_path,
            session_id: proc.session_id,
            visibility,
            memory_mb: proc.memory_mb,
            cpu_time_ms: proc.cpu_time_ms,
            cpu_pct: proc.cpu_pct,
            gpu_pct: proc.gpu_pct,
            net_kbps: proc.net_kbps,
            signature: proc.signature,
            publisher: proc.publisher,
            trigger_source,
            risk,
            protected,
            protected_reason: protected_reason.map(str::to_string),
        });
    }

    // Sort: High -> Medium -> Low -> Protected, then RAM descending
    fn risk_rank(r: RiskLevel) -> u8 {
        match r {
            RiskLevel::High => 0,
            RiskLevel::Medium => 1,
            RiskLevel::Low => 2,
            RiskLevel::Protected => 3,
        }
    }
    processes.sort_by(|a, b| {
        risk_rank(a.risk)
            .cmp(&risk_rank(b.risk))
            .then_with(|| b.memory_mb.cmp(&a.memory_mb))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    persistence.sort_by(|a, b| {
        risk_rank(a.risk)
            .cmp(&risk_rank(b.risk))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    let summary = DeepScanSummary {
        total_processes: processes.len(),
        hidden_or_windowless: processes
            .iter()
            .filter(|p| {
                matches!(
                    p.visibility,
                    WindowVisibility::HiddenTray | WindowVisibility::Windowless
                )
            })
            .count(),
        session_zero_count: processes
            .iter()
            .filter(|p| p.visibility == WindowVisibility::SessionZero)
            .count(),
        unsigned_processes: processes
            .iter()
            .filter(|p| !p.protected && p.signature == SignatureStatus::Unsigned)
            .count(),
        total_persistence: persistence.len(),
        wmi_warnings: persistence
            .iter()
            .filter(|p| p.kind == PersistenceKind::WmiSubscription && p.risk == RiskLevel::High)
            .count(),
        protected_count: processes.iter().filter(|p| p.protected).count()
            + persistence.iter().filter(|p| p.protected).count(),
    };

    Ok(DeepScanReport {
        summary,
        processes,
        persistence,
    })
}

pub fn set_persistence_enabled(ctx: &TweakCtx, id: &str, enabled: bool) -> Result<()> {
    let (user_dir, common_dir) = default_startup_folders();
    set_persistence_enabled_with_folders(ctx, Some(&user_dir), Some(&common_dir), id, enabled)
}

pub fn set_persistence_enabled_with_folders(
    ctx: &TweakCtx,
    user_folder: Option<&Path>,
    common_folder: Option<&Path>,
    id: &str,
    enabled: bool,
) -> Result<()> {
    if id.starts_with("wmi:") {
        return Err(CoreError::Command(
            "WMI Event Subscriptions are read-only for safety".into(),
        ));
    }

    if id.starts_with("hkcu_run:")
        || id.starts_with("hklm_run:")
        || id.starts_with("hklm_run32:")
        || id.starts_with("user_folder:")
        || id.starts_with("common_folder:")
    {
        return set_startup_with_folders(ctx, user_folder, common_folder, id, enabled);
    }

    // Policy Run / RunOnce (disable = snapshot & delete; re-enable = restore from snapshot)
    let delete_reg_prefixes = [
        (
            "hkcu_runonce:",
            Hive::Hkcu,
            r"Software\Microsoft\Windows\CurrentVersion\RunOnce",
        ),
        (
            "hklm_runonce:",
            Hive::Hklm,
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\RunOnce",
        ),
        (
            "hklm_runonce32:",
            Hive::Hklm,
            r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\RunOnce",
        ),
        (
            "hkcu_policy_run:",
            Hive::Hkcu,
            r"Software\Microsoft\Windows\CurrentVersion\Policies\Explorer\Run",
        ),
        (
            "hklm_policy_run:",
            Hive::Hklm,
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\Explorer\Run",
        ),
    ];

    for (prefix, hive, path) in delete_reg_prefixes {
        if let Some(name) = id.strip_prefix(prefix) {
            let key = RegKey {
                hive,
                path: path.into(),
                name: name.into(),
            };
            let current_cmd = ctx
                .os
                .reg_get(&key)?
                .and_then(|v| value_to_command(&v))
                .unwrap_or_default();
            if is_protected(name, &current_cmd) {
                return Err(CoreError::Command(format!(
                    "persistence entry '{name}' is protected"
                )));
            }
            let tweak_id = format!("persistence:{id}");
            if enabled {
                ctx.store.restore_tweak(ctx.os, &tweak_id)?;
            } else {
                let mut session = ctx.store.begin(ctx.os, &format!("persistence:{name}"))?;
                ctx.store
                    .record_and_delete(ctx.os, &mut session, &tweak_id, &key)?;
                ctx.store.discard_if_empty(&session)?;
            }
            return Ok(());
        }
    }

    // Scheduled Task
    if let Some(full) = id.strip_prefix("task:") {
        let tasks = ctx.os.list_scheduled_tasks()?;
        let task = tasks
            .into_iter()
            .find(|t| format!("{}{}", t.path, t.name).eq_ignore_ascii_case(full))
            .ok_or_else(|| CoreError::NotFound(format!("scheduled task {full}")))?;
        if is_protected(&task.name, &format!("{} {}", task.path, task.command))
            || task.path.to_lowercase().contains("windows defender")
        {
            return Err(CoreError::Command(format!(
                "scheduled task '{}' is protected",
                task.name
            )));
        }
        let tweak_id = format!("persistence:{id}");
        let mut session = ctx.store.begin(ctx.os, &format!("task:{}", task.name))?;
        ctx.store.record_scheduled_task(
            ctx.os,
            &mut session,
            &tweak_id,
            &task.path,
            &task.name,
            enabled,
        )?;
        ctx.store.discard_if_empty(&session)?;
        return Ok(());
    }

    // Non-Microsoft Service
    if let Some(svc_name) = id.strip_prefix("svc:") {
        let svcs = ctx.os.list_non_ms_services()?;
        let svc = svcs
            .into_iter()
            .find(|s| s.name.eq_ignore_ascii_case(svc_name))
            .ok_or_else(|| CoreError::NotFound(format!("service {svc_name}")))?;
        if is_protected(&svc.name, &svc.image_path)
            || is_protected(&svc.display_name, &svc.image_path)
        {
            return Err(CoreError::Command(format!(
                "service '{}' is protected",
                svc.name
            )));
        }
        let key = RegKey {
            hive: Hive::Hklm,
            path: format!(r"SYSTEM\CurrentControlSet\Services\{}", svc.name),
            name: "Start".into(),
        };
        let target_start = if enabled { 3 } else { 4 };
        let tweak_id = format!("persistence:{id}");
        let mut session = ctx.store.begin(ctx.os, &format!("service:{}", svc.name))?;
        ctx.store.record_and_set(
            ctx.os,
            &mut session,
            &tweak_id,
            &key,
            &RegValue::Dword(target_start),
        )?;
        ctx.store.discard_if_empty(&session)?;
        return Ok(());
    }

    // UWP Background App
    if let Some(pkg) = id.strip_prefix("uwp_bg:") {
        let low = pkg.to_lowercase();
        if is_protected(pkg, "")
            || low.starts_with("microsoft.windows.sechealthui")
            || low.starts_with("microsoft.windows.shellexperiencehost")
            || low.starts_with("microsoft.windows.startmenuexperiencehost")
        {
            return Err(CoreError::Command(format!(
                "UWP background app '{pkg}' is protected"
            )));
        }
        let key = RegKey {
            hive: Hive::Hkcu,
            path: format!(
                r"Software\Microsoft\Windows\CurrentVersion\BackgroundAccessApplications\{pkg}"
            ),
            name: "Disabled".into(),
        };
        let tweak_id = format!("persistence:{id}");
        let mut session = ctx.store.begin(ctx.os, &format!("uwp:{pkg}"))?;
        ctx.store.record_and_set(
            ctx.os,
            &mut session,
            &tweak_id,
            &key,
            &RegValue::Dword(if enabled { 0 } else { 1 }),
        )?;
        ctx.store.discard_if_empty(&session)?;
        return Ok(());
    }

    Err(CoreError::NotFound(format!("persistence entry {id}")))
}

pub fn suspend_background_process(os: &dyn OsContext, pid: u32) -> Result<()> {
    let procs = os.list_detailed_processes()?;
    let target = procs
        .iter()
        .find(|p| p.pid == pid)
        .ok_or_else(|| CoreError::NotFound(format!("process PID {pid}")))?;
    if let Some(reason) =
        protected_process_reason(target.pid, &target.name, target.exe_path.as_deref())
    {
        return Err(CoreError::Command(format!(
            "process '{}' (PID {pid}) is protected ({reason}) and cannot be suspended",
            target.name
        )));
    }
    os.suspend_process(pid)
}

pub fn resume_background_process(os: &dyn OsContext, pid: u32) -> Result<()> {
    let procs = os.list_detailed_processes()?;
    let target = procs
        .iter()
        .find(|p| p.pid == pid)
        .ok_or_else(|| CoreError::NotFound(format!("process PID {pid}")))?;
    if let Some(reason) =
        protected_process_reason(target.pid, &target.name, target.exe_path.as_deref())
    {
        return Err(CoreError::Command(format!(
            "process '{}' (PID {pid}) is protected ({reason})",
            target.name
        )));
    }
    os.resume_process(pid)
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoSelectTargets {
    pub safe_pids: Vec<u32>,
    pub bandwidth_pids: Vec<u32>,
    pub updater_pids: Vec<u32>,
    pub safe_exes: Vec<String>,
    pub safe_persistence_ids: Vec<String>,
}

pub fn classify_background_category(name: &str, path_or_cmd: &str) -> &'static str {
    let low = format!("{name} {path_or_cmd}").to_lowercase();
    const BANDWIDTH_HINTS: &[&str] = &[
        "onedrive",
        "dropbox",
        "googledrivesync",
        "gdrive",
        "epicgameslauncher",
        "battle.net",
        "ubisoft",
        "eaapp",
        "eadesktop",
        "steamwebhelper",
        "qbittorrent",
        "utorrent",
        "bittorrent",
        "idman",
    ];
    if BANDWIDTH_HINTS.iter().any(|h| low.contains(h)) {
        return "bandwidth";
    }
    if TELEMETRY_OR_UPDATER_HINTS.iter().any(|h| low.contains(h))
        || low.contains("adobe")
        || low.contains("armoury")
        || low.contains("usoclient")
        || low.contains("tiworker")
    {
        return "updater";
    }
    "other"
}

fn is_auto_select_excluded(name: &str, path_or_cmd: &str) -> bool {
    let low = format!("{name} {path_or_cmd}").to_lowercase();
    const EXCLUDED: &[&str] = &[
        "discord",
        "riotclient",
        "valorant",
        "vgc",
        "vgk",
        "vgtray",
        "exbooster",
        "obs64",
        "obs32",
        "powershell",
        "cmd.exe",
        "searchhost",
        "lghub",
    ];
    EXCLUDED.iter().any(|k| low.contains(k))
}

fn is_safe_optional_helper(name: &str) -> bool {
    const SAFE_OPTIONAL_HELPERS: &[&str] = &[
        "rgbsynchelper.exe",
        "vendorautoupdater.exe",
        "widgetboard.exe",
        "widgetservice.exe",
        "crossdeviceresume.exe",
        "phoneexperiencehost.exe",
        "yourphone.exe",
        "cortana.exe",
    ];
    SAFE_OPTIONAL_HELPERS
        .iter()
        .any(|h| name.eq_ignore_ascii_case(h))
}

pub fn auto_select_safe_targets(report: &DeepScanReport) -> AutoSelectTargets {
    let mut out = AutoSelectTargets::default();
    let mut seen_exes: Vec<String> = Vec::new();

    for p in &report.processes {
        if p.protected || p.risk == RiskLevel::Protected {
            continue;
        }
        let path_str = p.exe_path.as_deref().unwrap_or("");
        if protected_process_reason(p.pid, &p.name, Some(path_str)).is_some()
            || is_auto_select_excluded(&p.name, path_str)
        {
            continue;
        }
        let path_low = path_str.to_lowercase();
        let in_win_sys = path_low.starts_with(r"c:\windows\system32\")
            || path_low.starts_with(r"c:\windows\syswow64\");
        if path_str.is_empty() || in_win_sys {
            continue;
        }
        let cat = classify_background_category(&p.name, path_str);
        if cat == "bandwidth" {
            out.bandwidth_pids.push(p.pid);
        } else if cat == "updater" {
            out.updater_pids.push(p.pid);
        }

        // Strict Safe-to-Pause Allowlist: never auto-pause arbitrary unknown,
        // developer, IME/input, or driver processes.
        let is_safe_target =
            cat == "bandwidth" || cat == "updater" || is_safe_optional_helper(&p.name);

        if is_safe_target {
            out.safe_pids.push(p.pid);
            if !seen_exes.iter().any(|e| e.eq_ignore_ascii_case(&p.name)) {
                seen_exes.push(p.name.clone());
            }
        }
    }
    out.safe_exes = seen_exes;

    for item in &report.persistence {
        if !item.enabled || item.protected || item.read_only || item.risk == RiskLevel::Protected {
            continue;
        }
        if is_auto_select_excluded(&item.name, &item.command) {
            continue;
        }
        let cat = classify_background_category(&item.name, &item.command);
        if cat == "bandwidth" || cat == "updater" || item.risk == RiskLevel::High {
            out.safe_persistence_ids.push(item.id.clone());
        }
    }

    out
}

pub fn auto_select_safe_exes(report: &DeepScanReport) -> Vec<String> {
    auto_select_safe_targets(report).safe_exes
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;
    use crate::hardware::{classify, RawHardware};
    use crate::os::mock::MockOsContext;
    use crate::os::{DetailedProcInfo, ScheduledTaskInfo, ServiceInfo, WmiSubscriptionInfo};
    use crate::settings::Settings;
    use crate::snapshot::SnapshotStore;

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    struct TempDir(PathBuf);
    impl TempDir {
        fn new(name: &str) -> Self {
            let n = COUNTER.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "exb-scanner-test-{}-{}-{}",
                std::process::id(),
                name,
                n
            ));
            let _ = fs::remove_dir_all(&dir);
            Self(dir)
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn deep_scan_detects_all_vectors_and_protects_anticheat_and_system() {
        let os = MockOsContext::new(RawHardware::default())
            .with_detailed_proc(DetailedProcInfo {
                pid: 4,
                parent_pid: 0,
                name: "System".into(),
                exe_path: None,
                session_id: 0,
                has_visible_window: false,
                memory_mb: 12,
                cpu_time_ms: 5000,
                cpu_pct: 0.0,
                gpu_pct: 0.0,
                net_kbps: 0.0,
                signature: SignatureStatus::Unknown,
                publisher: None,
            })
            .with_detailed_proc(DetailedProcInfo {
                pid: 1200,
                parent_pid: 600,
                name: "vgc.exe".into(),
                exe_path: Some(r"C:\Program Files\Riot Vanguard\vgc.exe".into()),
                session_id: 0,
                has_visible_window: false,
                memory_mb: 45,
                cpu_time_ms: 800,
                cpu_pct: 0.0,
                gpu_pct: 0.0,
                net_kbps: 0.0,
                signature: SignatureStatus::Verified,
                publisher: Some("Riot Games".into()),
            })
            .with_detailed_proc(DetailedProcInfo {
                pid: 4500,
                parent_pid: 1000,
                name: "stealth_upd.exe".into(),
                exe_path: Some(r"C:\Users\Gamer\AppData\Local\Temp\stealth_upd.exe".into()),
                session_id: 1,
                has_visible_window: false,
                memory_mb: 88,
                cpu_time_ms: 120,
                cpu_pct: 0.0,
                gpu_pct: 0.0,
                net_kbps: 0.0,
                signature: SignatureStatus::Unsigned,
                publisher: None,
            })
            .with_value(
                RegKey {
                    hive: Hive::Hkcu,
                    path: r"Software\Microsoft\Windows\CurrentVersion\Policies\Explorer\Run".into(),
                    name: "StealthUpd".into(),
                },
                RegValue::Sz(r"C:\Users\Gamer\AppData\Local\Temp\stealth_upd.exe".into()),
            )
            .with_scheduled_task(ScheduledTaskInfo {
                path: r"\Vendor\".into(),
                name: "VendorUpdater".into(),
                command: r"C:\Vendor\upd.exe".into(),
                enabled: true,
                author: Some("Vendor".into()),
            })
            .with_service(ServiceInfo {
                name: "ThirdPartyTelemetry".into(),
                display_name: "Third Party Telemetry".into(),
                image_path: r"C:\Program Files\ThirdParty\telem.exe".into(),
                start_type: 2,
                running: true,
                is_microsoft: false,
            })
            .with_value(
                RegKey {
                    hive: Hive::Hkcu,
                    path: r"Software\Microsoft\Windows\CurrentVersion\BackgroundAccessApplications\Vendor.BloatApp".into(),
                    name: "Disabled".into(),
                },
                RegValue::Dword(0),
            )
            .with_wmi_subscription(WmiSubscriptionInfo {
                kind: "EventConsumer".into(),
                name: "SuspiciousConsumer".into(),
                details: "powershell.exe -enc ...".into(),
            });

        let report = deep_scan_with_folders(&os, None, None).unwrap();
        assert_eq!(report.summary.total_processes, 3);
        assert_eq!(report.summary.unsigned_processes, 1);
        assert_eq!(report.summary.wmi_warnings, 1);

        let vgc = report.processes.iter().find(|p| p.name == "vgc.exe").unwrap();
        assert!(vgc.protected);
        assert_eq!(vgc.risk, RiskLevel::Protected);

        let stealth = report
            .processes
            .iter()
            .find(|p| p.name == "stealth_upd.exe")
            .unwrap();
        assert!(!stealth.protected);
        assert_eq!(stealth.risk, RiskLevel::High);
        assert_eq!(stealth.visibility, WindowVisibility::HiddenTray);
        assert!(stealth
            .trigger_source
            .as_deref()
            .unwrap_or("")
            .contains("Policies\\Explorer\\Run"));

        // Refuses suspending protected anti-cheat process
        assert!(suspend_background_process(&os, 1200).is_err());
        // Allows suspending and resuming non-protected process
        suspend_background_process(&os, 4500).unwrap();
        assert!(os.suspended_pids.lock().unwrap().contains(&4500));
        resume_background_process(&os, 4500).unwrap();
        assert!(!os.suspended_pids.lock().unwrap().contains(&4500));
    }

    #[test]
    fn persistence_toggles_are_snapshot_reversible_and_block_protected_and_wmi() {
        let tmp = TempDir::new("persist-toggle");
        let os = MockOsContext::new(RawHardware::default())
            .with_value(
                RegKey {
                    hive: Hive::Hkcu,
                    path: r"Software\Microsoft\Windows\CurrentVersion\Policies\Explorer\Run".into(),
                    name: "HiddenApp".into(),
                },
                RegValue::Sz(r"C:\Apps\hidden.exe".into()),
            )
            .with_scheduled_task(ScheduledTaskInfo {
                path: r"\Vendor\".into(),
                name: "Updater".into(),
                command: r"C:\Vendor\upd.exe".into(),
                enabled: true,
                author: None,
            })
            .with_service(ServiceInfo {
                name: "CustomUpdateSvc".into(),
                display_name: "Custom Updater".into(),
                image_path: r"C:\Custom\svc.exe".into(),
                start_type: 2,
                running: true,
                is_microsoft: false,
            })
            .with_service(ServiceInfo {
                name: "vgc".into(),
                display_name: "Riot Vanguard".into(),
                image_path: r"C:\Program Files\Riot Vanguard\vgc.exe".into(),
                start_type: 2,
                running: true,
                is_microsoft: false,
            })
            .with_value(
                RegKey {
                    hive: Hive::Hkcu,
                    path: r"Software\Microsoft\Windows\CurrentVersion\BackgroundAccessApplications\Demo.App".into(),
                    name: "Disabled".into(),
                },
                RegValue::Dword(0),
            );

        let hw = classify(&os.query_hardware().unwrap());
        let store = SnapshotStore::new(tmp.0.clone());
        let settings = Settings::default();
        let ctx = TweakCtx {
            os: &os,
            store: &store,
            hw: &hw,
            settings: &settings,
        };

        // Block WMI and Protected service
        assert!(set_persistence_enabled_with_folders(&ctx, None, None, "wmi:EventConsumer:X", false).is_err());
        assert!(set_persistence_enabled_with_folders(&ctx, None, None, "svc:vgc", false).is_err());

        // Disable Policy Run, Task, Service, UWP -> then restore_all returns exact baseline
        set_persistence_enabled_with_folders(&ctx, None, None, "hkcu_policy_run:HiddenApp", false)
            .unwrap();
        set_persistence_enabled_with_folders(&ctx, None, None, r"task:\Vendor\Updater", false)
            .unwrap();
        set_persistence_enabled_with_folders(&ctx, None, None, "svc:CustomUpdateSvc", false)
            .unwrap();
        set_persistence_enabled_with_folders(&ctx, None, None, "uwp_bg:Demo.App", false).unwrap();

        assert!(!os.list_scheduled_tasks().unwrap()[0].enabled);
        assert_eq!(
            os.value(&RegKey {
                hive: Hive::Hklm,
                path: r"SYSTEM\CurrentControlSet\Services\CustomUpdateSvc".into(),
                name: "Start".into(),
            }),
            Some(RegValue::Dword(4))
        );

        let rep = store.restore_all(&os).unwrap();
        assert_eq!(rep.restored, 4);
        assert!(rep.failed.is_empty());
        assert!(os.list_scheduled_tasks().unwrap()[0].enabled);
        assert_eq!(
            os.value(&RegKey {
                hive: Hive::Hklm,
                path: r"SYSTEM\CurrentControlSet\Services\CustomUpdateSvc".into(),
                name: "Start".into(),
            }),
            Some(RegValue::Dword(2))
        );
        assert_eq!(
            os.value(&RegKey {
                hive: Hive::Hkcu,
                path: r"Software\Microsoft\Windows\CurrentVersion\Policies\Explorer\Run".into(),
                name: "HiddenApp".into(),
            }),
            Some(RegValue::Sz(r"C:\Apps\hidden.exe".into()))
        );
        assert_eq!(
            os.value(&RegKey {
                hive: Hive::Hkcu,
                path: r"Software\Microsoft\Windows\CurrentVersion\BackgroundAccessApplications\Demo.App".into(),
                name: "Disabled".into(),
            }),
            Some(RegValue::Dword(0))
        );
    }

    #[test]
    fn anti_false_positive_signed_program_files_tray_app_is_low_risk() {
        let os = MockOsContext::new(RawHardware::default())
            .with_detailed_proc(DetailedProcInfo {
                pid: 3100,
                parent_pid: 1000,
                name: "lghub_agent.exe".into(),
                exe_path: Some(r"C:\Program Files\LGHUB\lghub_agent.exe".into()),
                session_id: 1,
                has_visible_window: false,
                memory_mb: 95,
                cpu_time_ms: 400,
                cpu_pct: 0.0,
                gpu_pct: 0.0,
                net_kbps: 0.0,
                signature: SignatureStatus::Verified,
                publisher: Some("Logitech Inc.".into()),
            })
            .with_detailed_proc(DetailedProcInfo {
                pid: 3200,
                parent_pid: 1000,
                name: "powershell.exe".into(),
                exe_path: Some(
                    r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe".into(),
                ),
                session_id: 1,
                has_visible_window: true,
                memory_mb: 72,
                cpu_time_ms: 200,
                cpu_pct: 0.0,
                gpu_pct: 0.0,
                net_kbps: 0.0,
                signature: SignatureStatus::Microsoft,
                publisher: Some("Microsoft Windows".into()),
            })
            .with_detailed_proc(DetailedProcInfo {
                pid: 3300,
                parent_pid: 1000,
                name: "miner_dropper.exe".into(),
                exe_path: Some(r"C:\Users\Public\miner_dropper.exe".into()),
                session_id: 1,
                has_visible_window: false,
                memory_mb: 140,
                cpu_time_ms: 9000,
                cpu_pct: 0.0,
                gpu_pct: 0.0,
                net_kbps: 0.0,
                signature: SignatureStatus::Unsigned,
                publisher: None,
            });

        let report = deep_scan_with_folders(&os, None, None).unwrap();
        let lghub = report
            .processes
            .iter()
            .find(|p| p.name == "lghub_agent.exe")
            .unwrap();
        assert_eq!(lghub.risk, RiskLevel::Low);

        let ps = report
            .processes
            .iter()
            .find(|p| p.name == "powershell.exe")
            .unwrap();
        assert_eq!(ps.risk, RiskLevel::Low);

        let miner = report
            .processes
            .iter()
            .find(|p| p.name == "miner_dropper.exe")
            .unwrap();
        assert_eq!(miner.risk, RiskLevel::High);
    }

    #[test]
    fn auto_select_safe_excludes_protected_riot_and_discord() {
        let os = MockOsContext::new(RawHardware::default())
            .with_detailed_proc(DetailedProcInfo {
                pid: 10,
                parent_pid: 4,
                name: "vgc.exe".into(),
                exe_path: Some(r"C:\Program Files\Riot Vanguard\vgc.exe".into()),
                session_id: 0,
                has_visible_window: false,
                memory_mb: 50,
                cpu_time_ms: 100,
                cpu_pct: 0.0,
                gpu_pct: 0.0,
                net_kbps: 0.0,
                signature: SignatureStatus::Verified,
                publisher: Some("Riot Games".into()),
            })
            .with_detailed_proc(DetailedProcInfo {
                pid: 11,
                parent_pid: 1,
                name: "RiotClientServices.exe".into(),
                exe_path: Some(r"C:\Riot Games\Riot Client\RiotClientServices.exe".into()),
                session_id: 1,
                has_visible_window: false,
                memory_mb: 120,
                cpu_time_ms: 200,
                cpu_pct: 0.0,
                gpu_pct: 0.0,
                net_kbps: 0.0,
                signature: SignatureStatus::Verified,
                publisher: Some("Riot Games".into()),
            })
            .with_detailed_proc(DetailedProcInfo {
                pid: 12,
                parent_pid: 1,
                name: "Discord.exe".into(),
                exe_path: Some(r"C:\Users\Me\AppData\Local\Discord\Discord.exe".into()),
                session_id: 1,
                has_visible_window: true,
                memory_mb: 240,
                cpu_time_ms: 600,
                cpu_pct: 0.0,
                gpu_pct: 0.0,
                net_kbps: 0.0,
                signature: SignatureStatus::Verified,
                publisher: Some("Discord Inc.".into()),
            })
            .with_detailed_proc(DetailedProcInfo {
                pid: 20,
                parent_pid: 1,
                name: "OneDrive.exe".into(),
                exe_path: Some(r"C:\Users\Me\AppData\Local\Microsoft\OneDrive\OneDrive.exe".into()),
                session_id: 1,
                has_visible_window: false,
                memory_mb: 150,
                cpu_time_ms: 300,
                cpu_pct: 0.0,
                gpu_pct: 0.0,
                net_kbps: 0.0,
                signature: SignatureStatus::Microsoft,
                publisher: Some("Microsoft".into()),
            })
            .with_detailed_proc(DetailedProcInfo {
                pid: 21,
                parent_pid: 1,
                name: "AdobeUpdateService.exe".into(),
                exe_path: Some(r"C:\Program Files (x86)\Common Files\Adobe\AdobeUpdateService.exe".into()),
                session_id: 0,
                has_visible_window: false,
                memory_mb: 45,
                cpu_time_ms: 120,
                cpu_pct: 0.0,
                gpu_pct: 0.0,
                net_kbps: 0.0,
                signature: SignatureStatus::Verified,
                publisher: Some("Adobe".into()),
            });

        let report = deep_scan_with_folders(&os, None, None).unwrap();
        let targets = auto_select_safe_targets(&report);
        assert!(targets.safe_pids.contains(&20));
        assert!(targets.safe_pids.contains(&21));
        assert!(targets.bandwidth_pids.contains(&20));
        assert!(targets.updater_pids.contains(&21));
        assert!(!targets.safe_pids.contains(&10));
        assert!(!targets.safe_pids.contains(&11));
        assert!(!targets.safe_pids.contains(&12));
        assert!(targets.safe_exes.contains(&"OneDrive.exe".to_string()));
        assert!(!targets.safe_exes.iter().any(|e| e.eq_ignore_ascii_case("Discord.exe")));
        assert!(!targets.safe_exes.iter().any(|e| e.eq_ignore_ascii_case("vgc.exe")));
    }

    #[test]
    fn protects_input_hooks_drivers_and_unknown_apps_from_auto_select() {
        let mk_proc = |pid: u32, name: &str, path: Option<&str>, session_id: u32| DetailedProcInfo {
            pid,
            parent_pid: 1,
            name: name.into(),
            exe_path: path.map(str::to_string),
            session_id,
            has_visible_window: false,
            memory_mb: 120,
            cpu_time_ms: 400,
            cpu_pct: 1.0,
            gpu_pct: 0.0,
            net_kbps: 0.0,
            signature: SignatureStatus::Unknown,
            publisher: None,
        };

        let os = MockOsContext::new(RawHardware::default())
            .with_detailed_proc(mk_proc(101, "UniKeyNT.exe", Some(r"C:\Tools\UniKeyNT.exe"), 1))
            .with_detailed_proc(mk_proc(102, "GameInputRawInputProxy.exe", Some(r"C:\Windows\System32\GameInputRawInputProxy.exe"), 1))
            .with_detailed_proc(mk_proc(103, "FnHotkeyUtility.exe", Some(r"C:\Program Files\Lenovo\FnHotkeyUtility.exe"), 1))
            .with_detailed_proc(mk_proc(104, "WUDFHost.exe", None, 0))
            .with_detailed_proc(mk_proc(105, "nvcontainer.exe", Some(r"C:\Program Files\NVIDIA Corporation\nvcontainer.exe"), 0))
            .with_detailed_proc(mk_proc(106, "IntelGraphicsSoftware.Service.exe", Some(r"C:\Program Files\Intel\IGS.exe"), 0))
            .with_detailed_proc(mk_proc(107, "wlanext.exe", None, 0))
            .with_detailed_proc(mk_proc(108, "NahimicService.exe", Some(r"C:\Program Files\Nahimic\NahimicService.exe"), 0))
            .with_detailed_proc(mk_proc(109, "Memory Compression", None, 0))
            .with_detailed_proc(mk_proc(110, "LsaIso.exe", None, 0))
            .with_detailed_proc(mk_proc(111, "ipfsvc.exe", Some(r"C:\Windows\System32\ipfsvc.exe"), 0))
            .with_detailed_proc(mk_proc(112, "LenovoVantageService.exe", Some(r"C:\Program Files\Lenovo\Vantage.exe"), 0))
            .with_detailed_proc(mk_proc(200, "python.exe", Some(r"C:\Users\Me\python.exe"), 1))
            .with_detailed_proc(mk_proc(201, "OneDrive.exe", Some(r"C:\Users\Me\AppData\Local\Microsoft\OneDrive\OneDrive.exe"), 1));

        let report = deep_scan_with_folders(&os, None, None).unwrap();
        for pid in 101..=112 {
            let p = report.processes.iter().find(|x| x.pid == pid).unwrap();
            assert!(p.protected, "{} should be protected", p.name);
        }

        let targets = auto_select_safe_targets(&report);
        assert_eq!(targets.safe_exes, vec!["OneDrive.exe".to_string()]);
        assert_eq!(targets.safe_pids, vec![201]);
    }
}
