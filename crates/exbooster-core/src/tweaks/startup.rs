use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::os::{Hive, OsContext, RegKey, RegValue};
use crate::tweaks::TweakCtx;
use crate::{CoreError, Result};

const PROTECTED_MARKERS: &[&str] = &[
    "securityhealth",
    "windows defender",
    "vanguard",
    "vgtray",
    "faceit",
    "easyanticheat",
    "battleye",
    "rtkaud",
    "realtek",
    "bluetooth",
];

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

fn is_protected(name: &str, command: &str) -> bool {
    let combined = format!("{name} {command}").to_lowercase();
    PROTECTED_MARKERS.iter().any(|m| combined.contains(m))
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
