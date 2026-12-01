use std::io::ErrorKind;
use std::os::windows::process::CommandExt;
use std::process::Command;

use winreg::enums::{RegType, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_SET_VALUE};
use winreg::RegKey as WinRegKey;

use crate::hardware::RawHardware;
use crate::os::{Hive, OsContext, RegKey, RegValue};
use crate::{CoreError, Result};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const HARDWARE_QUERY_SCRIPT: &str = "\
$ErrorActionPreference='SilentlyContinue'
[pscustomobject]@{
 cpus=@(Get-CimInstance Win32_Processor | Select-Object Name,Manufacturer,NumberOfCores,NumberOfLogicalProcessors)
 gpus=@(Get-CimInstance Win32_VideoController | Select-Object Name,AdapterCompatibility)
 total_memory_bytes=[uint64](Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory
 chassis_types=@((Get-CimInstance Win32_SystemEnclosure).ChassisTypes)
 has_battery=[bool](Get-CimInstance Win32_Battery)
 disks=@(Get-CimInstance -Namespace root\\Microsoft\\Windows\\Storage MSFT_PhysicalDisk | Select-Object FriendlyName,MediaType,BusType,Size)
} | ConvertTo-Json -Depth 4 -Compress";

pub struct WindowsOs;

fn hive_root(hive: Hive) -> WinRegKey {
    match hive {
        Hive::Hklm => WinRegKey::predef(HKEY_LOCAL_MACHINE),
        Hive::Hkcu => WinRegKey::predef(HKEY_CURRENT_USER),
    }
}

fn decode_utf16_sz(bytes: &[u8]) -> String {
    let mut units: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    while units.last() == Some(&0) {
        units.pop();
    }
    String::from_utf16_lossy(&units)
}

fn run_powershell(script: &str) -> Result<Vec<u8>> {
    let output = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(CoreError::Command(if stderr.is_empty() {
            format!("powershell exited with status {}", output.status)
        } else {
            stderr
        }));
    }
    Ok(output.stdout)
}

impl OsContext for WindowsOs {
    fn reg_get(&self, key: &RegKey) -> Result<Option<RegValue>> {
        let subkey = match hive_root(key.hive).open_subkey(&key.path) {
            Ok(k) => k,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(CoreError::Io(e)),
        };

        let raw = match subkey.get_raw_value(&key.name) {
            Ok(v) => v,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(CoreError::Io(e)),
        };

        match raw.vtype {
            RegType::REG_DWORD => {
                let bytes: [u8; 4] = raw.bytes.as_ref().try_into().map_err(|_| {
                    CoreError::UnsupportedRegType("invalid REG_DWORD byte length".into())
                })?;
                Ok(Some(RegValue::Dword(u32::from_le_bytes(bytes))))
            }
            RegType::REG_QWORD => {
                let bytes: [u8; 8] = raw.bytes.as_ref().try_into().map_err(|_| {
                    CoreError::UnsupportedRegType("invalid REG_QWORD byte length".into())
                })?;
                Ok(Some(RegValue::Qword(u64::from_le_bytes(bytes))))
            }
            RegType::REG_SZ => Ok(Some(RegValue::Sz(decode_utf16_sz(raw.bytes.as_ref())))),
            other => Err(CoreError::UnsupportedRegType(format!("{other:?}"))),
        }
    }

    fn reg_set(&self, key: &RegKey, value: &RegValue) -> Result<()> {
        let (subkey, _) = hive_root(key.hive).create_subkey(&key.path)?;
        match value {
            RegValue::Dword(v) => subkey.set_value(&key.name, v)?,
            RegValue::Qword(v) => subkey.set_value(&key.name, v)?,
            RegValue::Sz(s) => subkey.set_value(&key.name, s)?,
        }
        Ok(())
    }

    fn reg_delete(&self, key: &RegKey) -> Result<()> {
        let subkey = match hive_root(key.hive).open_subkey_with_flags(&key.path, KEY_SET_VALUE) {
            Ok(k) => k,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(CoreError::Io(e)),
        };

        match subkey.delete_value(&key.name) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
            Err(e) => Err(CoreError::Io(e)),
        }
    }

    fn create_restore_point(&self, description: &str) -> Result<()> {
        let safe_desc: String = description
            .chars()
            .filter(|&c| c != '\'' && !c.is_control())
            .collect();
        let cmd = format!(
            "Checkpoint-Computer -Description '{safe_desc}' -RestorePointType MODIFY_SETTINGS"
        );
        run_powershell(&cmd)?;
        Ok(())
    }

    fn query_hardware(&self) -> Result<RawHardware> {
        let stdout = run_powershell(HARDWARE_QUERY_SCRIPT)?;
        Ok(serde_json::from_slice::<RawHardware>(&stdout)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "writes to HKCU\\Software\\EXBooster\\SelfTest on real Windows"]
    fn windows_registry_roundtrip_hkcu() {
        let path = r"Software\EXBooster\SelfTest";
        let os = WindowsOs;

        let cases = [
            (
                RegKey {
                    hive: Hive::Hkcu,
                    path: path.into(),
                    name: "TestDword".into(),
                },
                RegValue::Dword(0xDEAD_BEEF),
            ),
            (
                RegKey {
                    hive: Hive::Hkcu,
                    path: path.into(),
                    name: "TestQword".into(),
                },
                RegValue::Qword(0x0123_4567_89AB_CDEF),
            ),
            (
                RegKey {
                    hive: Hive::Hkcu,
                    path: path.into(),
                    name: "TestSz".into(),
                },
                RegValue::Sz("EXBooster-Test".into()),
            ),
        ];

        for (key, val) in &cases {
            os.reg_set(key, val).expect("reg_set failed");
            let read = os.reg_get(key).expect("reg_get failed");
            assert_eq!(read.as_ref(), Some(val));
            os.reg_delete(key).expect("reg_delete failed");
            assert_eq!(os.reg_get(key).expect("reg_get after delete"), None);
            // Deleting a missing value must succeed.
            os.reg_delete(key).expect("reg_delete missing failed");
        }

        WinRegKey::predef(HKEY_CURRENT_USER)
            .delete_subkey_all(path)
            .expect("cleanup SelfTest subkey");
    }
}
