use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::fsutil::write_atomic;
use crate::Result;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DnsProvider {
    #[default]
    Cloudflare,
    Google,
    Quad9,
    NextDns,
}

impl DnsProvider {
    pub fn servers(&self) -> [&'static str; 2] {
        match self {
            DnsProvider::Cloudflare => ["1.1.1.1", "1.0.0.1"],
            DnsProvider::Google => ["8.8.8.8", "8.8.4.4"],
            DnsProvider::Quad9 => ["9.9.9.9", "149.112.112.112"],
            DnsProvider::NextDns => ["45.90.28.0", "45.90.30.0"],
        }
    }

    pub fn primary_ip(&self) -> &'static str {
        self.servers()[0]
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub expert_unlocked: bool,
    pub run_in_background: bool,
    pub game_mode_enabled: bool,
    pub game_exes: Vec<String>,
    pub suspend_exes: Vec<String>,
    pub dns_provider: DnsProvider,
    pub standby_threshold_mb: u64,
    pub timer_resolution_100ns: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            expert_unlocked: false,
            run_in_background: true,
            game_mode_enabled: true,
            game_exes: Vec::new(),
            suspend_exes: Vec::new(),
            dns_provider: DnsProvider::Cloudflare,
            standby_threshold_mb: 1024,
            timer_resolution_100ns: 5000,
        }
    }
}

pub fn default_path() -> PathBuf {
    std::env::var_os("ProgramData")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"))
        .join("EXBooster")
        .join("settings.json")
}

pub fn load(path: &Path) -> Settings {
    let Ok(bytes) = fs::read(path) else {
        return Settings::default();
    };
    serde_json::from_slice(&bytes).unwrap_or_default()
}

pub fn save(path: &Path, settings: &Settings) -> Result<()> {
    let bytes = serde_json::to_vec_pretty(settings)?;
    write_atomic(path, &bytes)
}
