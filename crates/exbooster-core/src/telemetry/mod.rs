use std::fs;
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::fsutil::write_atomic;
use crate::os::OsContext;
use crate::tweaks::network::probe_ip;
use crate::tweaks::SmartBoostReport;
use crate::Result;

#[cfg(windows)]
pub mod windows;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GpuSample {
    pub name: String,
    pub util_pct: f64,
    pub temp_c: Option<f64>,
    pub vram_used_mb: Option<u64>,
    #[serde(default)]
    pub vram_total_mb: Option<u64>,
    #[serde(default)]
    pub clock_mhz: Option<u32>,
    #[serde(default)]
    pub power_w: Option<f64>,
    #[serde(default)]
    pub fan_pct: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Sample {
    pub cpu_pct: f64,
    pub gpu: Vec<GpuSample>,
    pub ram_used_mb: u64,
    pub ram_total_mb: u64,
    #[serde(default)]
    pub ram_available_mb: u64,
    #[serde(default)]
    pub ram_commit_used_mb: u64,
    #[serde(default)]
    pub ram_commit_total_mb: u64,
    #[serde(default)]
    pub cpu_freq_mhz: Option<u32>,
    #[serde(default)]
    pub disk_read_mbps: f64,
    #[serde(default)]
    pub disk_write_mbps: f64,
    #[serde(default)]
    pub net_recv_mbps: f64,
    #[serde(default)]
    pub net_sent_mbps: f64,
    #[serde(default)]
    pub process_count: usize,
    #[serde(default)]
    pub uptime_secs: u64,
    pub ping_ms: Option<u32>,
    pub timer_res_ms: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Benchmark {
    pub taken_at: u64,
    pub cpu_avg: f64,
    pub gpu_avg: f64,
    pub ram_used_mb: u64,
    pub process_count: usize,
    pub ping_avg: Option<f64>,
    pub ping_jitter: Option<f64>,
    pub ping_loss_pct: f64,
    pub timer_res_ms: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Delta {
    pub metric: String,
    pub before: f64,
    pub after: f64,
    pub better: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BenchmarkReport {
    pub id: String,
    pub before: Benchmark,
    pub after: Benchmark,
    pub deltas: Vec<Delta>,
    pub smart_boost: SmartBoostReport,
}

pub fn summarize(samples: &[Sample], pings: &[Option<u32>], process_count: usize) -> Benchmark {
    let taken_at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    let n = samples.len().max(1) as f64;
    let cpu_avg = if samples.is_empty() {
        0.0
    } else {
        samples.iter().map(|s| s.cpu_pct).sum::<f64>() / n
    };

    let gpu_avg = if samples.is_empty() {
        0.0
    } else {
        samples
            .iter()
            .map(|s| {
                s.gpu
                    .iter()
                    .map(|g| g.util_pct)
                    .fold(0.0f64, f64::max)
            })
            .sum::<f64>()
            / n
    };

    let ram_used_mb = if samples.is_empty() {
        0
    } else {
        (samples.iter().map(|s| s.ram_used_mb as u128).sum::<u128>() / samples.len() as u128)
            as u64
    };

    let timer_res_ms = if samples.is_empty() {
        0.0
    } else {
        samples.iter().map(|s| s.timer_res_ms).sum::<f64>() / n
    };

    let valid_pings: Vec<f64> = pings.iter().filter_map(|p| p.map(|v| v as f64)).collect();
    let ping_loss_pct = if pings.is_empty() {
        0.0
    } else {
        let lost = pings.len() - valid_pings.len();
        (lost as f64 / pings.len() as f64) * 100.0
    };
    let ping_avg = if valid_pings.is_empty() {
        None
    } else {
        Some(valid_pings.iter().sum::<f64>() / valid_pings.len() as f64)
    };
    let ping_jitter = if valid_pings.len() < 2 {
        None
    } else {
        let diffs: f64 = valid_pings
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .sum();
        Some(diffs / (valid_pings.len() - 1) as f64)
    };

    Benchmark {
        taken_at,
        cpu_avg,
        gpu_avg,
        ram_used_mb,
        process_count,
        ping_avg,
        ping_jitter,
        ping_loss_pct,
        timer_res_ms,
    }
}

pub fn compare(before: &Benchmark, after: &Benchmark) -> Vec<Delta> {
    let mut deltas = vec![
        Delta {
            metric: "cpuAvg".into(),
            before: before.cpu_avg,
            after: after.cpu_avg,
            better: after.cpu_avg < before.cpu_avg,
        },
        Delta {
            metric: "gpuAvg".into(),
            before: before.gpu_avg,
            after: after.gpu_avg,
            better: after.gpu_avg < before.gpu_avg,
        },
        Delta {
            metric: "ramUsedMb".into(),
            before: before.ram_used_mb as f64,
            after: after.ram_used_mb as f64,
            better: after.ram_used_mb < before.ram_used_mb,
        },
        Delta {
            metric: "processCount".into(),
            before: before.process_count as f64,
            after: after.process_count as f64,
            better: after.process_count < before.process_count,
        },
        Delta {
            metric: "pingLossPct".into(),
            before: before.ping_loss_pct,
            after: after.ping_loss_pct,
            better: after.ping_loss_pct < before.ping_loss_pct,
        },
        Delta {
            metric: "timerResMs".into(),
            before: before.timer_res_ms,
            after: after.timer_res_ms,
            better: after.timer_res_ms < before.timer_res_ms,
        },
    ];

    if let (Some(b), Some(a)) = (before.ping_avg, after.ping_avg) {
        deltas.push(Delta {
            metric: "pingAvg".into(),
            before: b,
            after: a,
            better: a < b,
        });
    }
    if let (Some(b), Some(a)) = (before.ping_jitter, after.ping_jitter) {
        deltas.push(Delta {
            metric: "pingJitter".into(),
            before: b,
            after: a,
            better: a < b,
        });
    }

    deltas
}

pub fn reports_dir() -> PathBuf {
    std::env::var_os("ProgramData")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"))
        .join("EXBooster")
        .join("reports")
}

pub fn save_report(dir: &Path, report: &BenchmarkReport) -> Result<()> {
    let path = dir.join(format!("{}.json", report.id));
    let bytes = serde_json::to_vec_pretty(report)?;
    write_atomic(&path, &bytes)
}

pub fn list_reports(dir: &Path) -> Result<Vec<BenchmarkReport>> {
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let bytes = fs::read(&path)?;
        if let Ok(r) = serde_json::from_slice::<BenchmarkReport>(&bytes) {
            out.push(r);
        }
    }
    out.sort_by(|a, b| b.before.taken_at.cmp(&a.before.taken_at).then_with(|| b.id.cmp(&a.id)));
    Ok(out)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GameServerStatus {
    Good,
    Ok,
    High,
    Unreachable,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameServerPing {
    pub id: String,
    pub game: String,
    pub region: String,
    pub ip: String,
    pub avg_ms: Option<f64>,
    pub jitter_ms: Option<f64>,
    pub loss_pct: f64,
    pub status: GameServerStatus,
}

struct ServerSpec {
    id: &'static str,
    game: &'static str,
    region: &'static str,
    ip: &'static str,
}

const GAME_SERVERS: &[ServerSpec] = &[
    ServerSpec { id: "val_sg", game: "Valorant / SEA", region: "Singapore", ip: "35.187.224.1" },
    ServerSpec { id: "val_hk", game: "Valorant / Asia", region: "Hong Kong", ip: "35.221.64.1" },
    ServerSpec { id: "val_tyo", game: "Valorant / Japan", region: "Tokyo", ip: "35.200.0.1" },
    ServerSpec { id: "cs2_sg", game: "CS2 / Dota 2", region: "Singapore", ip: "103.28.54.1" },
    ServerSpec { id: "cs2_tyo", game: "CS2 / Dota 2", region: "Tokyo", ip: "45.121.184.1" },
    ServerSpec { id: "cs2_syd", game: "CS2 / Oceania", region: "Sydney", ip: "103.10.125.1" },
    ServerSpec { id: "cs2_eu", game: "CS2 / EU", region: "Frankfurt", ip: "146.66.152.1" },
    ServerSpec { id: "edge_cf", game: "Cloudflare Edge", region: "Nearest", ip: "1.1.1.1" },
];

pub fn classify_server_status(avg_ms: Option<f64>, loss_pct: f64) -> GameServerStatus {
    let Some(ms) = avg_ms else {
        return GameServerStatus::Unreachable;
    };
    if loss_pct >= 50.0 {
        return GameServerStatus::Unreachable;
    }
    if ms <= 60.0 && loss_pct == 0.0 {
        GameServerStatus::Good
    } else if ms <= 110.0 && loss_pct < 5.0 {
        GameServerStatus::Ok
    } else {
        GameServerStatus::High
    }
}

pub fn measure_game_servers(os: &dyn OsContext) -> Vec<GameServerPing> {
    std::thread::scope(|scope| {
        let handles: Vec<_> = GAME_SERVERS
            .iter()
            .map(|spec| {
                scope.spawn(move || {
                    let parsed: Ipv4Addr = spec.ip.parse().unwrap_or(Ipv4Addr::LOCALHOST);
                    let stats = probe_ip(os, parsed, 3, 1000);
                    let status = classify_server_status(stats.avg_ms, stats.loss_pct);
                    GameServerPing {
                        id: spec.id.to_string(),
                        game: spec.game.to_string(),
                        region: spec.region.to_string(),
                        ip: spec.ip.to_string(),
                        avg_ms: stats.avg_ms,
                        jitter_ms: stats.jitter_ms,
                        loss_pct: stats.loss_pct,
                        status,
                    }
                })
            })
            .collect();

        handles.into_iter().filter_map(|h| h.join().ok()).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hardware::RawHardware;
    use crate::os::mock::MockOsContext;

    fn sample(cpu: f64, gpu: f64, ram: u64, timer: f64) -> Sample {
        Sample {
            cpu_pct: cpu,
            gpu: vec![GpuSample {
                name: "GPU".into(),
                util_pct: gpu,
                temp_c: Some(50.0),
                vram_used_mb: Some(1024),
                vram_total_mb: Some(8192),
                clock_mhz: Some(1900),
                power_w: Some(115.0),
                fan_pct: Some(45),
            }],
            ram_used_mb: ram,
            ram_total_mb: 16384,
            ram_available_mb: 16384u64.saturating_sub(ram),
            ram_commit_used_mb: ram + 1200,
            ram_commit_total_mb: 24576,
            cpu_freq_mhz: Some(4200),
            disk_read_mbps: 12.5,
            disk_write_mbps: 3.2,
            net_recv_mbps: 4.1,
            net_sent_mbps: 0.8,
            process_count: 120,
            uptime_secs: 3600,
            ping_ms: Some(10),
            timer_res_ms: timer,
        }
    }

    #[test]
    fn game_server_ping_classifies_statuses_accurately() {
        let os = MockOsContext::new(RawHardware::default())
            .with_ping("35.187.224.1".parse().unwrap(), Some(28))
            .with_ping("35.221.64.1".parse().unwrap(), Some(85))
            .with_ping("103.10.125.1".parse().unwrap(), Some(150))
            .with_ping("146.66.152.1".parse().unwrap(), None);

        let res = measure_game_servers(&os);
        assert_eq!(res.len(), 8);
        let by_id = |id: &str| res.iter().find(|r| r.id == id).unwrap();
        assert_eq!(by_id("val_sg").status, GameServerStatus::Good);
        assert_eq!(by_id("val_hk").status, GameServerStatus::Ok);
        assert_eq!(by_id("cs2_syd").status, GameServerStatus::High);
        assert_eq!(by_id("cs2_eu").status, GameServerStatus::Unreachable);
    }

    #[test]
    fn summarize_computes_averages_jitter_and_loss() {
        let samples = vec![sample(10.0, 20.0, 4000, 15.6), sample(20.0, 40.0, 6000, 0.5)];
        let pings = vec![Some(10), Some(14), None, Some(12)];
        let b = summarize(&samples, &pings, 120);

        assert!((b.cpu_avg - 15.0).abs() < 1e-6);
        assert!((b.gpu_avg - 30.0).abs() < 1e-6);
        assert_eq!(b.ram_used_mb, 5000);
        assert_eq!(b.process_count, 120);
        assert!((b.ping_avg.unwrap() - 12.0).abs() < 1e-6);
        // consecutive valid pings: |14-10|=4, |12-14|=2 => mean = 3.0
        assert!((b.ping_jitter.unwrap() - 3.0).abs() < 1e-6);
        assert!((b.ping_loss_pct - 25.0).abs() < 1e-6);
    }

    #[test]
    fn compare_marks_lower_metrics_as_better() {
        let before = Benchmark {
            taken_at: 1,
            cpu_avg: 18.0,
            gpu_avg: 10.0,
            ram_used_mb: 7000,
            process_count: 150,
            ping_avg: Some(20.0),
            ping_jitter: Some(4.0),
            ping_loss_pct: 5.0,
            timer_res_ms: 15.6,
        };
        let after = Benchmark {
            taken_at: 2,
            cpu_avg: 12.0,
            gpu_avg: 12.0,
            ram_used_mb: 6500,
            process_count: 140,
            ping_avg: Some(15.0),
            ping_jitter: Some(2.0),
            ping_loss_pct: 0.0,
            timer_res_ms: 0.5,
        };

        let deltas = compare(&before, &after);
        let find = |m: &str| deltas.iter().find(|d| d.metric == m).unwrap().better;
        assert!(find("cpuAvg"));
        assert!(!find("gpuAvg"));
        assert!(find("ramUsedMb"));
        assert!(find("processCount"));
        assert!(find("pingAvg"));
        assert!(find("pingJitter"));
        assert!(find("pingLossPct"));
        assert!(find("timerResMs"));
    }
}
