use std::collections::{HashMap, HashSet};
use std::io::{ErrorKind, Write};
use std::net::Ipv4Addr;
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};

use serde::Deserialize;
use winreg::enums::{RegType, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_SET_VALUE};
use winreg::{RegKey as WinRegKey, RegValue as WinRegValue};

use crate::hardware::RawHardware;
use crate::os::{
    adlx, native, nvapi, Action, DetailedProcInfo, GatewayInfo, Hive, NicAdapter, NicProp,
    OsContext, PowerScheme, ProcInfo, RegKey, RegValue, ScheduledTaskInfo, ServiceInfo,
    SignatureStatus, WmiSubscriptionInfo,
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
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&c| u16::from_le_bytes(c))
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

fn run_powershell_with_stdin(script: &str, stdin_data: &str) -> Result<Vec<u8>> {
    let mut child = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;

    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(stdin_data.as_bytes());
    }
    let output = child.wait_with_output()?;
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

fn extract_cn(subject: &str) -> Option<String> {
    for part in subject.split(',') {
        let trimmed = part.trim();
        if let Some(cn) = trimmed.strip_prefix("CN=") {
            let clean = cn.trim().trim_matches('"');
            if !clean.is_empty() {
                return Some(clean.to_string());
            }
        }
    }
    None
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
    registry_keyword: Option<String>,
    registry_value: Option<StringOrVec>,
    valid_registry_values: Option<Vec<String>>,
    numeric_parameter_max_value: Option<serde_json::Value>,
}

fn raw_to_nic_prop(raw: RawNicProp) -> Option<NicProp> {
    let value = raw.registry_value.and_then(|v| v.first())?;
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
    Some(NicProp { value, max })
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
        for name in subkey.enum_keys().flatten() {
            out.push(name);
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
        for (name, raw) in subkey.enum_values().flatten() {
            if let Ok(val) = decode_raw_reg_value(raw) {
                out.push((name, val));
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
            "$ErrorActionPreference='SilentlyContinue'; Get-NetAdapterAdvancedProperty -Name {} -ErrorAction SilentlyContinue | Where-Object {{ $_.RegistryKeyword -eq {} }} | Select-Object -First 1 -Property RegistryKeyword,RegistryValue,ValidRegistryValues,NumericParameterMaxValue | ConvertTo-Json -Compress; exit 0",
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
        Ok(raw_to_nic_prop(raw))
    }

    fn nic_props(&self, adapter: &str) -> Result<std::collections::HashMap<String, NicProp>> {
        let script = format!(
            "$ErrorActionPreference='SilentlyContinue'; @(Get-NetAdapterAdvancedProperty -Name {} -ErrorAction SilentlyContinue | Select-Object RegistryKeyword,RegistryValue,ValidRegistryValues,NumericParameterMaxValue) | ConvertTo-Json -Compress; exit 0",
            ps_quote(adapter)
        );
        let stdout = run_powershell(&script)?;
        let text = String::from_utf8_lossy(&stdout);
        let trimmed = text.trim();
        if trimmed.is_empty() || trimmed == "null" {
            return Ok(std::collections::HashMap::new());
        }
        let raws: Vec<RawNicProp> = serde_json::from_str(trimmed)?;
        let mut out = std::collections::HashMap::new();
        for raw in raws {
            let kw = match raw.registry_keyword.clone() {
                Some(k) if !k.is_empty() => k,
                _ => continue,
            };
            if let Some(prop) = raw_to_nic_prop(raw) {
                out.insert(kw, prop);
            }
        }
        Ok(out)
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

    fn default_gateway(&self) -> Result<GatewayInfo> {
        #[derive(Deserialize)]
        #[serde(rename_all = "PascalCase")]
        struct RawGw {
            ip: Option<String>,
            is_wifi: Option<bool>,
            wifi_signal: Option<u8>,
            alias: Option<String>,
        }

        let script = r#"
$ErrorActionPreference='SilentlyContinue'
$rt = Get-NetRoute -DestinationPrefix '0.0.0.0/0' -AddressFamily IPv4 | Sort-Object RouteMetric, InterfaceMetric | Select-Object -First 1
if (-not $rt) { [pscustomobject]@{ Ip=$null; IsWifi=$false; WifiSignal=$null; Alias=$null } | ConvertTo-Json -Compress; exit 0 }
$nic = Get-NetAdapter -InterfaceIndex $rt.InterfaceIndex | Select-Object -First 1
$isWifi = $false
if ($nic) {
  if ($nic.PhysicalMediaType -like '*802.11*' -or $nic.InterfaceDescription -match 'Wi-Fi|Wireless|WLAN' -or $nic.Name -match 'Wi-Fi|Wireless|WLAN') {
    $isWifi = $true
  }
}
$sig = $null
if ($isWifi) {
  $wlan = (netsh wlan show interfaces) -join "`n"
  if ($wlan -match 'Signal\s*:\s*(\d+)\s*%') { $sig = [int]$matches[1] }
}
[pscustomobject]@{ Ip=$rt.NextHop; IsWifi=$isWifi; WifiSignal=$sig; Alias=$nic.Name } | ConvertTo-Json -Compress
"#;
        let out = run_powershell(script)?;
        let raw_str = String::from_utf8_lossy(&out).trim().to_string();
        if raw_str.is_empty() {
            return Ok(GatewayInfo::default());
        }
        let parsed: RawGw = serde_json::from_str(&raw_str).unwrap_or(RawGw {
            ip: None,
            is_wifi: None,
            wifi_signal: None,
            alias: None,
        });
        Ok(GatewayInfo {
            ip: parsed.ip.filter(|s| !s.is_empty() && s != "0.0.0.0"),
            is_wifi: parsed.is_wifi.unwrap_or(false),
            wifi_signal_pct: parsed.wifi_signal,
            interface_alias: parsed.alias,
        })
    }

    fn check_mtu_ok(&self, ip: Ipv4Addr, payload_bytes: u16) -> Result<bool> {
        let len_arg = payload_bytes.to_string();
        let ip_arg = ip.to_string();
        let out = Command::new("ping")
            .args(["-n", "1", "-f", "-l", &len_arg, "-w", "1200", &ip_arg])
            .creation_flags(CREATE_NO_WINDOW)
            .output()?;
        let stdout = String::from_utf8_lossy(&out.stdout).to_lowercase();
        Ok(!stdout.contains("fragment"))
    }

    fn run_network_fix(&self, reset_stack: bool) -> Result<Vec<String>> {
        let mut completed = Vec::new();
        if run_exe("ipconfig", &["/flushdns"]).is_ok() {
            completed.push("flushdns".into());
        }
        // `arp -d *` clears the neighbor cache; non-zero exit when empty or restricted is ignored.
        let _ = run_exe("arp", &["-d", "*"]);
        completed.push("arp_clear".into());
        if reset_stack {
            if run_exe("netsh", &["winsock", "reset"]).is_ok() {
                completed.push("winsock_reset".into());
            }
            if run_exe("netsh", &["int", "ip", "reset"]).is_ok() {
                completed.push("tcpip_reset".into());
            }
        }
        Ok(completed)
    }

    fn list_processes(&self) -> Result<Vec<ProcInfo>> {
        let raw = native::list_processes()?;
        Ok(raw
            .into_iter()
            .map(|(pid, name)| ProcInfo { pid, name })
            .collect())
    }

    fn list_detailed_processes(&self) -> Result<Vec<DetailedProcInfo>> {
        #[derive(Deserialize)]
        #[serde(rename_all = "PascalCase")]
        struct RawSig {
            path: Option<String>,
            status: Option<String>,
            subject: Option<String>,
        }

        let raw = native::list_detailed_processes()?;
        let mut unique_paths: Vec<String> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        for p in &raw {
            if let Some(ref ep) = p.exe_path {
                let low = ep.to_lowercase();
                if seen.insert(low) {
                    unique_paths.push(ep.clone());
                }
            }
        }

        let mut sig_map: HashMap<String, (SignatureStatus, Option<String>)> = HashMap::new();
        if !unique_paths.is_empty() {
            if let Ok(json_in) = serde_json::to_string(&unique_paths) {
                let script = "\
$ErrorActionPreference='SilentlyContinue'
$raw = [Console]::In.ReadToEnd()
$paths = $raw | ConvertFrom-Json
$out = foreach ($p in @($paths)) {
  if ([string]::IsNullOrWhiteSpace($p) -or !(Test-Path -LiteralPath $p)) { continue }
  $s = Get-AuthenticodeSignature -LiteralPath $p
  [pscustomobject]@{
    Path = $p
    Status = [string]$s.Status
    Subject = if ($s.SignerCertificate) { [string]$s.SignerCertificate.Subject } else { $null }
  }
}
@($out) | ConvertTo-Json -Compress";
                if let Ok(stdout) = run_powershell_with_stdin(script, &json_in) {
                    let txt = String::from_utf8_lossy(&stdout);
                    let trimmed = txt.trim();
                    if !trimmed.is_empty() && trimmed != "null" {
                        if let Ok(items) = serde_json::from_str::<Vec<RawSig>>(trimmed) {
                            for item in items {
                                let Some(path) = item.path else { continue };
                                let status_str = item.status.unwrap_or_default();
                                let subject = item.subject;
                                let publisher = subject.as_deref().and_then(extract_cn);
                                let sig = if status_str.eq_ignore_ascii_case("Valid") {
                                    let subj_low = subject.as_deref().unwrap_or("").to_lowercase();
                                    if subj_low.contains("microsoft") {
                                        SignatureStatus::Microsoft
                                    } else {
                                        SignatureStatus::Verified
                                    }
                                } else if status_str.eq_ignore_ascii_case("NotSigned")
                                    || status_str.eq_ignore_ascii_case("HashMismatch")
                                    || status_str.eq_ignore_ascii_case("NotTrusted")
                                {
                                    SignatureStatus::Unsigned
                                } else {
                                    SignatureStatus::Unknown
                                };
                                sig_map.insert(path.to_lowercase(), (sig, publisher));
                            }
                        }
                    }
                }
            }
        }

        Ok(raw
            .into_iter()
            .map(|p| {
                let (signature, publisher) = p
                    .exe_path
                    .as_ref()
                    .and_then(|ep| sig_map.get(&ep.to_lowercase()).cloned())
                    .unwrap_or((SignatureStatus::Unknown, None));
                DetailedProcInfo {
                    pid: p.pid,
                    parent_pid: p.parent_pid,
                    name: p.name,
                    exe_path: p.exe_path,
                    session_id: p.session_id,
                    has_visible_window: p.has_visible_window,
                    memory_mb: p.memory_mb,
                    cpu_time_ms: p.cpu_time_ms,
                    cpu_pct: p.cpu_pct,
                    gpu_pct: p.gpu_pct,
                    net_kbps: p.net_kbps,
                    signature,
                    publisher,
                }
            })
            .collect())
    }

    fn list_scheduled_tasks(&self) -> Result<Vec<ScheduledTaskInfo>> {
        #[derive(Deserialize)]
        #[serde(rename_all = "PascalCase")]
        struct RawTask {
            task_path: Option<String>,
            task_name: Option<String>,
            state: Option<String>,
            author: Option<String>,
            command: Option<String>,
        }

        let script = "\
$ErrorActionPreference='SilentlyContinue'
@(Get-ScheduledTask | ForEach-Object {
  $cmd = ($_.Actions | ForEach-Object { ($_.Execute + ' ' + $_.Arguments).Trim() } | Where-Object { $_ }) -join '; '
  [pscustomobject]@{
    TaskPath = $_.TaskPath
    TaskName = $_.TaskName
    State = [string]$_.State
    Author = $_.Author
    Command = $cmd
  }
}) | ConvertTo-Json -Compress";
        let stdout = run_powershell(script)?;
        let txt = String::from_utf8_lossy(&stdout);
        let trimmed = txt.trim();
        if trimmed.is_empty() || trimmed == "null" {
            return Ok(Vec::new());
        }
        let raw: Vec<RawTask> = serde_json::from_str(trimmed)?;
        Ok(raw
            .into_iter()
            .filter_map(|t| {
                let path = t.task_path?;
                let name = t.task_name?;
                let state = t.state.unwrap_or_default();
                let enabled = !state.eq_ignore_ascii_case("Disabled") && state != "1";
                Some(ScheduledTaskInfo {
                    path,
                    name,
                    command: t.command.unwrap_or_default(),
                    enabled,
                    author: t.author.filter(|a| !a.trim().is_empty()),
                })
            })
            .collect())
    }

    fn set_scheduled_task_enabled(&self, path: &str, name: &str, enabled: bool) -> Result<()> {
        let cmdlet = if enabled {
            "Enable-ScheduledTask"
        } else {
            "Disable-ScheduledTask"
        };
        let script = format!(
            "{cmdlet} -TaskPath {} -TaskName {} -ErrorAction Stop | Out-Null",
            ps_quote(path),
            ps_quote(name)
        );
        run_powershell(&script)?;
        Ok(())
    }

    fn list_non_ms_services(&self) -> Result<Vec<ServiceInfo>> {
        #[derive(Deserialize)]
        #[serde(rename_all = "PascalCase")]
        struct RawSvc {
            name: Option<String>,
            display_name: Option<String>,
            path_name: Option<String>,
            start_mode: Option<String>,
            state: Option<String>,
        }

        let script = "\
$ErrorActionPreference='SilentlyContinue'
@(Get-CimInstance Win32_Service | Select-Object Name,DisplayName,PathName,StartMode,State) | ConvertTo-Json -Compress";
        let stdout = run_powershell(script)?;
        let txt = String::from_utf8_lossy(&stdout);
        let trimmed = txt.trim();
        if trimmed.is_empty() || trimmed == "null" {
            return Ok(Vec::new());
        }
        let raw: Vec<RawSvc> = serde_json::from_str(trimmed)?;
        let mut out = Vec::new();
        for s in raw {
            let Some(name) = s.name else { continue };
            let image_path = s.path_name.unwrap_or_default();
            let path_low = image_path.to_lowercase();
            let is_microsoft = path_low.contains(r"\windows\system32\")
                || path_low.contains(r"\windows\syswow64\")
                || path_low.contains(r"\windows\servicing\")
                || path_low.contains(r"\windows defender\")
                || path_low.contains("svchost.exe");
            if is_microsoft {
                continue;
            }
            let start_type = match s.start_mode.as_deref() {
                Some("Auto") => 2,
                Some("Manual") => 3,
                Some("Disabled") => 4,
                _ => {
                    let k = RegKey {
                        hive: Hive::Hklm,
                        path: format!(r"SYSTEM\CurrentControlSet\Services\{name}"),
                        name: "Start".into(),
                    };
                    match self.reg_get(&k).ok().flatten() {
                        Some(RegValue::Dword(v)) => v,
                        _ => 3,
                    }
                }
            };
            let running = s
                .state
                .as_deref()
                .map(|st| st.eq_ignore_ascii_case("Running"))
                .unwrap_or(false);
            out.push(ServiceInfo {
                display_name: s.display_name.unwrap_or_else(|| name.clone()),
                name,
                image_path,
                start_type,
                running,
                is_microsoft,
            });
        }
        Ok(out)
    }

    fn list_wmi_subscriptions(&self) -> Result<Vec<WmiSubscriptionInfo>> {
        #[derive(Deserialize)]
        #[serde(rename_all = "PascalCase")]
        struct RawWmi {
            kind: Option<String>,
            name: Option<String>,
            details: Option<String>,
        }

        let script = "\
$ErrorActionPreference='SilentlyContinue'
$out = @()
$out += Get-CimInstance -Namespace root\\subscription -ClassName __EventFilter | ForEach-Object { [pscustomobject]@{ Kind='EventFilter'; Name=[string]$_.Name; Details=[string]$_.Query } }
$out += Get-CimInstance -Namespace root\\subscription -ClassName __EventConsumer | ForEach-Object { [pscustomobject]@{ Kind='EventConsumer'; Name=[string]$_.Name; Details=[string]($_.CommandLineTemplate + $_.ScriptText) } }
$out += Get-CimInstance -Namespace root\\subscription -ClassName __FilterToConsumerBinding | ForEach-Object { [pscustomobject]@{ Kind='Binding'; Name=[string]$_.Filter.Name; Details=[string]$_.Consumer.Name } }
@($out) | ConvertTo-Json -Compress";
        let stdout = run_powershell(script)?;
        let txt = String::from_utf8_lossy(&stdout);
        let trimmed = txt.trim();
        if trimmed.is_empty() || trimmed == "null" {
            return Ok(Vec::new());
        }
        let raw: Vec<RawWmi> = serde_json::from_str(trimmed)?;
        Ok(raw
            .into_iter()
            .filter_map(|w| {
                Some(WmiSubscriptionInfo {
                    kind: w.kind?,
                    name: w.name.unwrap_or_default(),
                    details: w.details.unwrap_or_default(),
                })
            })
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
