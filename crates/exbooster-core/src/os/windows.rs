use std::io::ErrorKind;
use std::net::Ipv4Addr;
use std::os::windows::process::CommandExt;
use std::process::Command;

use serde::Deserialize;
use winreg::enums::{RegType, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_SET_VALUE};
use winreg::{RegKey as WinRegKey, RegValue as WinRegValue};

use crate::hardware::RawHardware;
use crate::os::{
    adlx, native, nvapi, Action, Hive, NicAdapter, NicProp, OsContext, PowerScheme, ProcInfo,
    RegKey, RegValue,
};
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

fn encode_utf16_sz(s: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity((s.len() + 1) * 2);
    for unit in s.encode_utf16().chain(std::iter::once(0)) {
        out.extend_from_slice(&unit.to_le_bytes());
    }
    out
}

fn decode_raw_reg_value(raw: WinRegValue) -> Result<RegValue> {
    match raw.vtype {
        RegType::REG_DWORD => {
            let bytes: [u8; 4] = raw.bytes.as_ref().try_into().map_err(|_| {
                CoreError::UnsupportedRegType("invalid REG_DWORD byte length".into())
            })?;
            Ok(RegValue::Dword(u32::from_le_bytes(bytes)))
        }
        RegType::REG_QWORD => {
            let bytes: [u8; 8] = raw.bytes.as_ref().try_into().map_err(|_| {
                CoreError::UnsupportedRegType("invalid REG_QWORD byte length".into())
            })?;
            Ok(RegValue::Qword(u64::from_le_bytes(bytes)))
        }
        RegType::REG_SZ => Ok(RegValue::Sz(decode_utf16_sz(raw.bytes.as_ref()))),
        RegType::REG_EXPAND_SZ => Ok(RegValue::ExpandSz(decode_utf16_sz(raw.bytes.as_ref()))),
        RegType::REG_BINARY => Ok(RegValue::Binary(raw.bytes.into_owned())),
        other => Err(CoreError::UnsupportedRegType(format!("{other:?}"))),
    }
}

pub fn ps_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

pub fn run_powershell(script: &str) -> Result<Vec<u8>> {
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

fn run_exe(program: &str, args: &[&str]) -> Result<String> {
    let output = Command::new(program)
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let msg = if !stderr.is_empty() { stderr } else { stdout };
        return Err(CoreError::Command(if msg.is_empty() {
            format!("{program} exited with status {}", output.status)
        } else {
            msg
        }));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn is_guid(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 36 {
        return false;
    }
    for (i, &c) in b.iter().enumerate() {
        if matches!(i, 8 | 13 | 18 | 23) {
            if c != b'-' {
                return false;
            }
        } else if !c.is_ascii_hexdigit() {
            return false;
        }
    }
    true
}

fn extract_guids(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    if bytes.len() < 36 {
        return out;
    }
    let mut i = 0;
    while i + 36 <= bytes.len() {
        if let Ok(slice) = std::str::from_utf8(&bytes[i..i + 36]) {
            if is_guid(slice) {
                let prev_ok = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
                let next_ok =
                    i + 36 == bytes.len() || !bytes[i + 36].is_ascii_alphanumeric();
                if prev_ok && next_ok {
                    out.push(slice.to_lowercase());
                    i += 36;
                    continue;
                }
            }
        }
        i += 1;
    }
    out
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RawNetAdapter {
    name: String,
    interface_index: u32,
    interface_guid: String,
    status: Option<String>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum StringOrVec {
    One(String),
    Many(Vec<String>),
}

impl StringOrVec {
    fn first(&self) -> Option<String> {
        match self {
            StringOrVec::One(s) => Some(s.clone()),
            StringOrVec::Many(v) => v.first().cloned(),
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RawNicProp {
    registry_value: Option<StringOrVec>,
    valid_registry_values: Option<Vec<String>>,
    numeric_parameter_max_value: Option<serde_json::Value>,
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

        decode_raw_reg_value(raw).map(Some)
    }

    fn reg_set(&self, key: &RegKey, value: &RegValue) -> Result<()> {
        let (subkey, _) = hive_root(key.hive).create_subkey(&key.path)?;
        match value {
            RegValue::Dword(v) => subkey.set_value(&key.name, v)?,
            RegValue::Qword(v) => subkey.set_value(&key.name, v)?,
            RegValue::Sz(s) => subkey.set_value(&key.name, s)?,
            RegValue::ExpandSz(s) => subkey.set_raw_value(
                &key.name,
                &WinRegValue {
                    bytes: encode_utf16_sz(s).into(),
                    vtype: RegType::REG_EXPAND_SZ,
                },
            )?,
            RegValue::Binary(b) => subkey.set_raw_value(
                &key.name,
                &WinRegValue {
                    bytes: b.clone().into(),
                    vtype: RegType::REG_BINARY,
                },
            )?,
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

    fn reg_subkeys(&self, hive: Hive, path: &str) -> Result<Vec<String>> {
        let subkey = match hive_root(hive).open_subkey(path) {
            Ok(k) => k,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(CoreError::Io(e)),
        };
        let mut out = Vec::new();
        for res in subkey.enum_keys() {
            if let Ok(name) = res {
                out.push(name);
            }
        }
        Ok(out)
    }

    fn reg_values(&self, hive: Hive, path: &str) -> Result<Vec<(String, RegValue)>> {
        let subkey = match hive_root(hive).open_subkey(path) {
            Ok(k) => k,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(CoreError::Io(e)),
        };
        let mut out = Vec::new();
        for res in subkey.enum_values() {
            if let Ok((name, raw)) = res {
                if let Ok(val) = decode_raw_reg_value(raw) {
                    out.push((name, val));
                }
            }
        }
        Ok(out)
    }

    fn power_schemes(&self) -> Result<Vec<PowerScheme>> {
        let active_guid = self.power_active().unwrap_or_default();
        let out = run_exe("powercfg.exe", &["/list"])?;
        let mut schemes = Vec::new();
        for line in out.lines() {
            let guids = extract_guids(line);
            let Some(guid) = guids.into_iter().next() else {
                continue;
            };
            let name = match (line.find('('), line.rfind(')')) {
                (Some(s), Some(e)) if e > s => line[s + 1..e].trim().to_string(),
                _ => String::new(),
            };
            let active = guid.eq_ignore_ascii_case(&active_guid);
            schemes.push(PowerScheme { guid, name, active });
        }
        Ok(schemes)
    }

    fn power_active(&self) -> Result<String> {
        let out = run_exe("powercfg.exe", &["/getactivescheme"])?;
        extract_guids(&out)
            .into_iter()
            .next()
            .ok_or_else(|| CoreError::Command("could not parse active power scheme GUID".into()))
    }

    fn power_set_active(&self, guid: &str) -> Result<()> {
        run_exe("powercfg.exe", &["/setactive", guid])?;
        Ok(())
    }

    fn power_duplicate(&self, source: &str, name: &str) -> Result<String> {
        let out = run_exe("powercfg.exe", &["/duplicatescheme", source])?;
        let guid = extract_guids(&out)
            .into_iter()
            .next()
            .ok_or_else(|| CoreError::Command("could not parse duplicated scheme GUID".into()))?;
        run_exe("powercfg.exe", &["/changename", &guid, name])?;
        Ok(guid)
    }

    fn power_get(&self, scheme: &str, sub: &str, setting: &str) -> Result<(u32, u32)> {
        let out = run_exe("powercfg.exe", &["/query", scheme, sub, setting])?;
        let vals: Vec<u32> = out
            .split_whitespace()
            .filter_map(|tok| {
                let hex = tok
                    .strip_prefix("0x")
                    .or_else(|| tok.strip_prefix("0X"))?;
                u32::from_str_radix(hex, 16).ok()
            })
            .collect();
        if vals.len() < 2 {
            return Err(CoreError::Command(format!(
                "could not parse AC/DC values from powercfg /query {scheme} {sub} {setting}"
            )));
        }
        let n = vals.len();
        Ok((vals[n - 2], vals[n - 1]))
    }

    fn power_set(&self, scheme: &str, sub: &str, setting: &str, ac: u32, dc: u32) -> Result<()> {
        let ac_s = ac.to_string();
        let dc_s = dc.to_string();
        run_exe("powercfg.exe", &["/setacvalueindex", scheme, sub, setting, &ac_s])?;
        run_exe("powercfg.exe", &["/setdcvalueindex", scheme, sub, setting, &dc_s])?;
        if let Ok(active) = self.power_active() {
            if active.eq_ignore_ascii_case(scheme) {
                run_exe("powercfg.exe", &["/setactive", scheme])?;
            }
        }
        Ok(())
    }

    fn bcd_get(&self, name: &str) -> Result<Option<String>> {
        let out = run_exe("bcdedit.exe", &["/enum", "{current}"])?;
        for line in out.lines() {
            let trimmed = line.trim();
            let mut parts = trimmed.split_whitespace();
            if let Some(first) = parts.next() {
                if first.eq_ignore_ascii_case(name) {
                    let rest = trimmed[first.len()..].trim().to_string();
                    return Ok(Some(rest));
                }
            }
        }
        Ok(None)
    }

    fn bcd_set(&self, name: &str, value: Option<&str>) -> Result<()> {
        match value {
            Some(val) => {
                run_exe("bcdedit.exe", &["/set", "{current}", name, val])?;
            }
            None => {
                run_exe("bcdedit.exe", &["/deletevalue", "{current}", name])?;
            }
        }
        Ok(())
    }

    fn nic_adapters(&self) -> Result<Vec<NicAdapter>> {
        let stdout = run_powershell(
            "$ErrorActionPreference='SilentlyContinue'; @(Get-NetAdapter -Physical | Select-Object Name,InterfaceIndex,InterfaceGuid,Status) | ConvertTo-Json -Compress",
        )?;
        let raw_text = String::from_utf8_lossy(&stdout);
        let trimmed = raw_text.trim();
        if trimmed.is_empty() || trimmed == "null" {
            return Ok(Vec::new());
        }
        let raw: Vec<RawNetAdapter> = serde_json::from_str(trimmed)?;
        Ok(raw
            .into_iter()
            .map(|r| NicAdapter {
                name: r.name,
                if_index: r.interface_index,
                guid: r.interface_guid,
                up: r
                    .status
                    .as_deref()
                    .map(|s| s.eq_ignore_ascii_case("Up"))
                    .unwrap_or(false),
            })
            .collect())
    }

    fn nic_get(&self, adapter: &str, keyword: &str) -> Result<Option<NicProp>> {
        let script = format!(
            "$ErrorActionPreference='SilentlyContinue'; Get-NetAdapterAdvancedProperty -Name {} -ErrorAction SilentlyContinue | Where-Object {{ $_.RegistryKeyword -eq {} }} | Select-Object -First 1 -Property RegistryValue,ValidRegistryValues,NumericParameterMaxValue | ConvertTo-Json -Compress; exit 0",
            ps_quote(adapter),
            ps_quote(keyword)
        );
        let stdout = run_powershell(&script)?;
        let text = String::from_utf8_lossy(&stdout);
        let trimmed = text.trim();
        if trimmed.is_empty() || trimmed == "null" {
            return Ok(None);
        }
        let raw: RawNicProp = serde_json::from_str(trimmed)?;
        let Some(value) = raw.registry_value.and_then(|v| v.first()) else {
            return Ok(None);
        };
        let max = raw
            .numeric_parameter_max_value
            .and_then(|v| match v {
                serde_json::Value::Number(n) => Some(n.to_string()),
                serde_json::Value::String(s) if !s.is_empty() => Some(s),
                _ => None,
            })
            .or_else(|| {
                raw.valid_registry_values.and_then(|vals| {
                    vals.iter()
                        .filter_map(|s| s.parse::<u64>().ok().map(|n| (n, s.clone())))
                        .max_by_key(|(n, _)| *n)
                        .map(|(_, s)| s)
                        .or_else(|| vals.last().cloned())
                })
            });
        Ok(Some(NicProp { value, max }))
    }

    fn nic_set(&self, adapter: &str, keyword: &str, value: &str) -> Result<()> {
        let script = format!(
            "Set-NetAdapterAdvancedProperty -Name {} -RegistryKeyword {} -RegistryValue {}",
            ps_quote(adapter),
            ps_quote(keyword),
            ps_quote(value)
        );
        run_powershell(&script)?;
        Ok(())
    }

    fn dns_get_static(&self, nic: &NicAdapter) -> Result<Vec<String>> {
        let guid = if nic.guid.starts_with('{') {
            nic.guid.clone()
        } else {
            format!("{{{}}}", nic.guid)
        };
        let key = RegKey {
            hive: Hive::Hklm,
            path: format!(
                r"SYSTEM\CurrentControlSet\Services\Tcpip\Parameters\Interfaces\{guid}"
            ),
            name: "NameServer".into(),
        };
        match self.reg_get(&key)? {
            Some(RegValue::Sz(s)) => Ok(s
                .split(|c: char| c == ',' || c.is_whitespace())
                .map(str::trim)
                .filter(|p| !p.is_empty())
                .map(str::to_string)
                .collect()),
            _ => Ok(Vec::new()),
        }
    }

    fn dns_set(&self, nic: &NicAdapter, servers: &[String]) -> Result<()> {
        let script = if servers.is_empty() {
            format!(
                "Set-DnsClientServerAddress -InterfaceIndex {} -ResetServerAddresses",
                nic.if_index
            )
        } else {
            let quoted: Vec<String> = servers.iter().map(|s| ps_quote(s)).collect();
            format!(
                "Set-DnsClientServerAddress -InterfaceIndex {} -ServerAddresses @({})",
                nic.if_index,
                quoted.join(",")
            )
        };
        run_powershell(&script)?;
        Ok(())
    }

    fn mem_compression_get(&self) -> Result<bool> {
        let stdout = run_powershell("(Get-MMAgent).MemoryCompression")?;
        let text = String::from_utf8_lossy(&stdout).trim().to_ascii_lowercase();
        match text.as_str() {
            "true" => Ok(true),
            "false" => Ok(false),
            _ => Err(CoreError::Command(format!(
                "unexpected Get-MMAgent output: {text}"
            ))),
        }
    }

    fn mem_compression_set(&self, on: bool) -> Result<()> {
        let cmd = if on {
            "Enable-MMAgent -MemoryCompression"
        } else {
            "Disable-MMAgent -MemoryCompression"
        };
        run_powershell(cmd)?;
        Ok(())
    }

    fn nv_drs_get(&self, setting_id: u32) -> Result<Option<u32>> {
        nvapi::drs_get(setting_id)
    }

    fn nv_drs_set(&self, setting_id: u32, value: Option<u32>) -> Result<()> {
        nvapi::drs_set(setting_id, value)
    }

    fn amd_chill_get(&self) -> Result<Option<bool>> {
        adlx::chill_get()
    }

    fn amd_chill_set(&self, on: bool) -> Result<()> {
        adlx::chill_set(on)
    }

    fn is_elevated(&self) -> bool {
        native::is_elevated()
    }

    fn run_action(&self, action: Action) -> Result<String> {
        match action {
            Action::TrimNow => {
                let script = "$ErrorActionPreference='SilentlyContinue'; $ssds = Get-PhysicalDisk | Where-Object MediaType -eq 'SSD'; $letters = Get-Volume | Where-Object { $_.DriveType -eq 'Fixed' -and $_.DriveLetter } | ForEach-Object { $_.DriveLetter }; foreach ($l in $letters) { Optimize-Volume -DriveLetter $l -ReTrim -ErrorAction SilentlyContinue | Out-Null; $l }";
                let out = run_powershell(script)?;
                let trimmed: Vec<&str> = std::str::from_utf8(&out)
                    .unwrap_or("")
                    .lines()
                    .map(str::trim)
                    .filter(|l| !l.is_empty())
                    .collect();
                Ok(if trimmed.is_empty() {
                    "TRIM completed".into()
                } else {
                    format!("TRIM completed on: {}", trimmed.join(", "))
                })
            }
            Action::PurgeStandby => {
                native::purge_standby_list()?;
                Ok("Purged standby memory list".into())
            }
            Action::AmdResetShaderCache => adlx::reset_shader_cache(),
        }
    }

    fn ping_ms(&self, ip: Ipv4Addr, timeout_ms: u32) -> Option<u32> {
        native::ping(ip, timeout_ms)
    }

    fn list_processes(&self) -> Result<Vec<ProcInfo>> {
        let raw = native::list_processes()?;
        Ok(raw
            .into_iter()
            .map(|(pid, name)| ProcInfo { pid, name })
            .collect())
    }

    fn set_priority_high(&self, pid: u32) -> Result<()> {
        native::set_priority_high(pid)
    }

    fn suspend_process(&self, pid: u32) -> Result<()> {
        native::suspend_process(pid)
    }

    fn resume_process(&self, pid: u32) -> Result<()> {
        native::resume_process(pid)
    }

    fn set_timer_resolution(&self, resolution_100ns: Option<u32>) -> Result<()> {
        native::set_timer_resolution(resolution_100ns)
    }

    fn memory_available_mb(&self) -> u64 {
        native::memory_available_mb()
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
            os.reg_delete(key).expect("reg_delete missing failed");
        }

        WinRegKey::predef(HKEY_CURRENT_USER)
            .delete_subkey_all(path)
            .expect("cleanup SelfTest subkey");
    }

    #[test]
    fn extract_guids_works_for_localized_output() {
        let sample = "Scheme nguồn: e9a42b02-d5df-448d-aa00-03f14749eb61  (Hiệu năng tối đa) *";
        assert_eq!(
            extract_guids(sample),
            vec!["e9a42b02-d5df-448d-aa00-03f14749eb61"]
        );
    }
}
