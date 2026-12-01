use serde::{Deserialize, Serialize};

use crate::Result;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Hive {
    Hklm,
    Hkcu,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RegKey {
    pub hive: Hive,
    pub path: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum RegValue {
    Dword(u32),
    Qword(u64),
    Sz(String),
    ExpandSz(String),
    Binary(Vec<u8>),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PowerScheme {
    pub guid: String,
    pub name: String,
    pub active: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NicAdapter {
    pub name: String,
    pub if_index: u32,
    pub guid: String,
    pub up: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NicProp {
    pub value: String,
    pub max: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    TrimNow,
    PurgeStandby,
    AmdResetShaderCache,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcInfo {
    pub pid: u32,
    pub name: String,
}

pub trait OsContext: Send + Sync {
    /// Returns `Ok(None)` if the key or value is missing; `Err(UnsupportedRegType)` for other registry types.
    fn reg_get(&self, key: &RegKey) -> Result<Option<RegValue>>;
    /// Creates the subkey if missing and sets the value.
    fn reg_set(&self, key: &RegKey, value: &RegValue) -> Result<()>;
    /// Deletes the value; missing key or value returns `Ok(())`.
    fn reg_delete(&self, key: &RegKey) -> Result<()>;
    /// Lists subkey names under `path`; missing key returns `vec![]`.
    fn reg_subkeys(&self, hive: Hive, path: &str) -> Result<Vec<String>>;
    /// Lists `(name, value)` under `path`, skipping unsupported types; missing key returns `vec![]`.
    fn reg_values(&self, hive: Hive, path: &str) -> Result<Vec<(String, RegValue)>>;

    fn power_schemes(&self) -> Result<Vec<PowerScheme>>;
    fn power_active(&self) -> Result<String>;
    fn power_set_active(&self, guid: &str) -> Result<()>;
    fn power_duplicate(&self, source: &str, name: &str) -> Result<String>;
    fn power_get(&self, scheme: &str, sub: &str, setting: &str) -> Result<(u32, u32)>;
    fn power_set(&self, scheme: &str, sub: &str, setting: &str, ac: u32, dc: u32) -> Result<()>;

    fn bcd_get(&self, name: &str) -> Result<Option<String>>;
    fn bcd_set(&self, name: &str, value: Option<&str>) -> Result<()>;

    fn nic_adapters(&self) -> Result<Vec<NicAdapter>>;
    fn nic_get(&self, adapter: &str, keyword: &str) -> Result<Option<NicProp>>;
    fn nic_set(&self, adapter: &str, keyword: &str, value: &str) -> Result<()>;

    fn dns_get_static(&self, nic: &NicAdapter) -> Result<Vec<String>>;
    fn dns_set(&self, nic: &NicAdapter, servers: &[String]) -> Result<()>;

    fn mem_compression_get(&self) -> Result<bool>;
    fn mem_compression_set(&self, on: bool) -> Result<()>;

    fn nv_drs_get(&self, setting_id: u32) -> Result<Option<u32>>;
    fn nv_drs_set(&self, setting_id: u32, value: Option<u32>) -> Result<()>;

    fn amd_chill_get(&self) -> Result<Option<bool>>;
    fn amd_chill_set(&self, on: bool) -> Result<()>;

    fn is_elevated(&self) -> bool;
    fn run_action(&self, action: Action) -> Result<String>;
    fn ping_ms(&self, ip: std::net::Ipv4Addr, timeout_ms: u32) -> Option<u32>;

    fn list_processes(&self) -> Result<Vec<ProcInfo>>;
    fn set_priority_high(&self, pid: u32) -> Result<()>;
    fn suspend_process(&self, pid: u32) -> Result<()>;
    fn resume_process(&self, pid: u32) -> Result<()>;
    fn set_timer_resolution(&self, resolution_100ns: Option<u32>) -> Result<()>;
    fn memory_available_mb(&self) -> u64;

    fn create_restore_point(&self, description: &str) -> Result<()>;
    fn query_hardware(&self) -> Result<crate::hardware::RawHardware>;
}

pub mod mock;
#[cfg(windows)]
pub mod native;
#[cfg(windows)]
pub mod nvapi;
#[cfg(windows)]
pub mod adlx;
#[cfg(windows)]
pub mod windows;
