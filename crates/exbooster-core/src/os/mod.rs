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
}

pub trait OsContext: Send + Sync {
    /// Returns `Ok(None)` if the key or value is missing; `Err(UnsupportedRegType)` for other registry types.
    fn reg_get(&self, key: &RegKey) -> Result<Option<RegValue>>;
    /// Creates the subkey if missing and sets the value.
    fn reg_set(&self, key: &RegKey, value: &RegValue) -> Result<()>;
    /// Deletes the value; missing key or value returns `Ok(())`.
    fn reg_delete(&self, key: &RegKey) -> Result<()>;
    fn create_restore_point(&self, description: &str) -> Result<()>;
    fn query_hardware(&self) -> Result<crate::hardware::RawHardware>;
}

pub mod mock;
#[cfg(windows)]
pub mod windows;
