use serde::{Deserialize, Serialize};

use crate::os::{Hive, OsContext, RegKey, RegValue};
use crate::tweaks::TweakCtx;
use crate::{CoreError, Result};

// Verified against C:\Windows\PolicyDefinitions\Search.admx (PreventIndexingCertainPaths)
pub const PREVENT_INDEXING_PATH: &str =
    r"SOFTWARE\Policies\Microsoft\Windows\Windows Search\PreventIndexingCertainPaths";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexDrive {
    pub letter: String,
    pub label: String,
    pub excluded: bool,
}

pub fn exclusion_uri(letter: &str) -> String {
    let ch = letter.chars().next().unwrap_or('C').to_ascii_uppercase();
    format!("file:///{ch}:\\*")
}

fn system_drive_letter() -> String {
    std::env::var("SystemDrive")
        .ok()
        .and_then(|s| s.chars().next())
        .map(|c| c.to_ascii_uppercase().to_string())
        .unwrap_or_else(|| "C".into())
}

pub fn is_excluded(os: &dyn OsContext, letter: &str) -> Result<bool> {
    let target = exclusion_uri(letter);
    for (_, val) in os.reg_values(Hive::Hklm, PREVENT_INDEXING_PATH)? {
        if let RegValue::Sz(s) = val {
            if s.eq_ignore_ascii_case(&target) {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

pub fn list_drives_from_raw(
    os: &dyn OsContext,
    raw_drives: &[(String, String)],
) -> Result<Vec<IndexDrive>> {
    let sys = system_drive_letter();
    let mut out = Vec::new();
    for (letter, label) in raw_drives {
        let upper = letter
            .trim()
            .trim_end_matches(':')
            .to_ascii_uppercase();
        if upper.is_empty() || upper == sys {
            continue;
        }
        out.push(IndexDrive {
            excluded: is_excluded(os, &upper)?,
            letter: upper,
            label: label.clone(),
        });
    }
    Ok(out)
}

#[cfg(windows)]
pub fn list_drives(os: &dyn OsContext) -> Result<Vec<IndexDrive>> {
    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct RawVol {
        drive_letter: Option<String>,
        file_system_label: Option<String>,
    }

    let stdout = crate::os::windows::run_powershell(
        "$ErrorActionPreference='SilentlyContinue'; @(Get-Volume | Where-Object { $_.DriveType -eq 'Fixed' -and $_.DriveLetter } | Select-Object DriveLetter,FileSystemLabel) | ConvertTo-Json -Compress",
    )?;
    let text = String::from_utf8_lossy(&stdout);
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed == "null" {
        return Ok(Vec::new());
    }
    let vols: Vec<RawVol> = serde_json::from_str(trimmed)?;
    let raw: Vec<(String, String)> = vols
        .into_iter()
        .filter_map(|v| {
            v.drive_letter
                .map(|l| (l, v.file_system_label.unwrap_or_default()))
        })
        .collect();
    list_drives_from_raw(os, &raw)
}

#[cfg(not(windows))]
pub fn list_drives(_os: &dyn OsContext) -> Result<Vec<IndexDrive>> {
    Ok(Vec::new())
}

pub fn set_excluded(ctx: &TweakCtx, letter: &str, excluded: bool) -> Result<()> {
    let upper = letter
        .trim()
        .trim_end_matches(':')
        .to_ascii_uppercase();
    if upper.is_empty() || upper == system_drive_letter() {
        return Err(CoreError::Command(format!(
            "cannot exclude system or invalid drive '{letter}'"
        )));
    }
    let tweak_id = format!("indexing:{upper}");
    let uri = exclusion_uri(&upper);

    if excluded {
        let mut session = ctx.store.begin(ctx.os, &tweak_id)?;
        let key = RegKey {
            hive: Hive::Hklm,
            path: PREVENT_INDEXING_PATH.into(),
            name: uri.clone(),
        };
        ctx.store
            .record_and_set(ctx.os, &mut session, &tweak_id, &key, &RegValue::Sz(uri))?;
    } else {
        ctx.store.restore_tweak(ctx.os, &tweak_id)?;
        let remaining_keys: Vec<RegKey> = ctx
            .os
            .reg_values(Hive::Hklm, PREVENT_INDEXING_PATH)?
            .into_iter()
            .filter_map(|(name, val)| match val {
                RegValue::Sz(s) if s.eq_ignore_ascii_case(&uri) => Some(RegKey {
                    hive: Hive::Hklm,
                    path: PREVENT_INDEXING_PATH.into(),
                    name,
                }),
                _ => None,
            })
            .collect();
        if !remaining_keys.is_empty() {
            let rem_id = format!("indexing_remove:{upper}");
            let mut session = ctx.store.begin(ctx.os, &rem_id)?;
            for key in &remaining_keys {
                ctx.store
                    .record_and_delete(ctx.os, &mut session, &rem_id, key)?;
            }
            ctx.store.discard_if_empty(&session)?;
        }
    }
    Ok(())
}
