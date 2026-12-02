use std::collections::BTreeSet;
use std::net::Ipv4Addr;

use serde::{Deserialize, Serialize};

use crate::hardware::HardwareProfile;
use crate::os::{Hive, OsContext, RegKey, RegValue};
use crate::settings::DnsProvider;
use crate::snapshot::{Session, SnapshotStore};
use crate::tweaks::common::{reg_hklm, NicTargetValue, NicTweak, RegTweak};
use crate::tweaks::startup::protected_process_reason;
use crate::tweaks::{Pillar, RollbackKind, Tier, Tweak, TweakCtx, TweakMeta};
use crate::{CoreError, Result};

struct TcpNoDelayTweak;

impl TcpNoDelayTweak {
    fn interface_paths(ctx: &TweakCtx) -> Result<Vec<String>> {
        const ROOT: &str = r"SYSTEM\CurrentControlSet\Services\Tcpip\Parameters\Interfaces";
        let subs = ctx.os.reg_subkeys(Hive::Hklm, ROOT)?;
        Ok(subs
            .into_iter()
            .map(|s| format!(r"{ROOT}\{s}"))
            .collect())
    }
}

impl Tweak for TcpNoDelayTweak {
    fn meta(&self) -> TweakMeta {
        TweakMeta {
            id: "net.tcp_nodelay",
            pillar: Pillar::Network,
            tier: Tier::Safe,
            requires_reboot: true,
            anti_cheat_safe: true,
            brief_network_drop: false,
            rollback_kind: RollbackKind::Registry,
            targets: &[
                r"HKLM\SYSTEM\CurrentControlSet\Services\Tcpip\Parameters\Interfaces\<GUID>\{TcpAckFrequency,TCPNoDelay}",
            ],
        }
    }

    fn guard(&self, _hw: &HardwareProfile) -> Option<&'static str> {
        None
    }

    fn smart(&self, _hw: &HardwareProfile) -> bool {
        true
    }

    fn inspect(&self, ctx: &TweakCtx) -> Result<bool> {
        let paths = Self::interface_paths(ctx)?;
        if paths.is_empty() {
            return Ok(false);
        }
        for path in paths {
            let k1 = RegKey {
                hive: Hive::Hklm,
                path: path.clone(),
                name: "TcpAckFrequency".into(),
            };
            let k2 = RegKey {
                hive: Hive::Hklm,
                path,
                name: "TCPNoDelay".into(),
            };
            if ctx.os.reg_get(&k1)? != Some(RegValue::Dword(1))
                || ctx.os.reg_get(&k2)? != Some(RegValue::Dword(1))
            {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn apply(&self, ctx: &TweakCtx, session: &mut Session) -> Result<()> {
        let paths = Self::interface_paths(ctx)?;
        if paths.is_empty() {
            return Err(CoreError::NotFound("no TCP/IP interfaces found".into()));
        }
        for path in paths {
            let k1 = RegKey {
                hive: Hive::Hklm,
                path: path.clone(),
                name: "TcpAckFrequency".into(),
            };
            let k2 = RegKey {
                hive: Hive::Hklm,
                path,
                name: "TCPNoDelay".into(),
            };
            ctx.store
                .record_and_set(ctx.os, session, self.meta().id, &k1, &RegValue::Dword(1))?;
            ctx.store
                .record_and_set(ctx.os, session, self.meta().id, &k2, &RegValue::Dword(1))?;
        }
        Ok(())
    }
}

struct DnsFastTweak;

impl Tweak for DnsFastTweak {
    fn meta(&self) -> TweakMeta {
        TweakMeta {
            id: "net.dns_fast",
            pillar: Pillar::Network,
            tier: Tier::Safe,
            requires_reboot: false,
            anti_cheat_safe: true,
            brief_network_drop: false,
            rollback_kind: RollbackKind::Dns,
            targets: &["Set-DnsClientServerAddress (Active Physical NICs)"],
        }
    }

    fn guard(&self, _hw: &HardwareProfile) -> Option<&'static str> {
        None
    }

    fn smart(&self, _hw: &HardwareProfile) -> bool {
        false
    }

    fn inspect(&self, ctx: &TweakCtx) -> Result<bool> {
        let up_nics: Vec<_> = ctx
            .os
            .nic_adapters()?
            .into_iter()
            .filter(|n| n.up)
            .collect();
        if up_nics.is_empty() {
            return Ok(false);
        }
        let target: Vec<String> = ctx
            .settings
            .dns_provider
            .servers()
            .iter()
            .map(|s| (*s).to_string())
            .collect();
        for nic in up_nics {
            if ctx.os.dns_get_static(&nic)? != target {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn apply(&self, ctx: &TweakCtx, session: &mut Session) -> Result<()> {
        let up_nics: Vec<_> = ctx
            .os
            .nic_adapters()?
            .into_iter()
            .filter(|n| n.up)
            .collect();
        if up_nics.is_empty() {
            return Err(CoreError::NotFound("no active physical NIC".into()));
        }
        let target: Vec<String> = ctx
            .settings
            .dns_provider
            .servers()
            .iter()
            .map(|s| (*s).to_string())
            .collect();
        for nic in up_nics {
            ctx.store
                .record_dns(ctx.os, session, self.meta().id, &nic, &target)?;
        }
        Ok(())
    }
}

pub fn tweaks() -> Vec<Box<dyn Tweak>> {
    vec![
        Box::new(RegTweak {
            meta: TweakMeta {
                id: "net.throttling_off",
                pillar: Pillar::Network,
                tier: Tier::Safe,
                requires_reboot: false,
                anti_cheat_safe: true,
                brief_network_drop: false,
                rollback_kind: RollbackKind::Registry,
                targets: &[
                    r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile\NetworkThrottlingIndex",
                ],
            },
            writes: vec![(
                reg_hklm(
                    r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile",
                    "NetworkThrottlingIndex",
                ),
                RegValue::Dword(0xFFFF_FFFF),
            )],
            guard_fn: |_| None,
            smart_fn: |_| true,
        }),
        Box::new(NicTweak {
            meta: TweakMeta {
                id: "net.nic_power_off",
                pillar: Pillar::Network,
                tier: Tier::Safe,
                requires_reboot: false,
                anti_cheat_safe: true,
                brief_network_drop: true,
                rollback_kind: RollbackKind::NicProperty,
                targets: &[
                    "Set-NetAdapterAdvancedProperty (*EEE, GreenEthernet, PowerSavingMode, *SelectiveSuspend = 0)",
                ],
            },
            keywords: &[
                ("*EEE", NicTargetValue::Fixed("0")),
                ("EnableGreenEthernet", NicTargetValue::Fixed("0")),
                ("GreenEthernet", NicTargetValue::Fixed("0")),
                ("PowerSavingMode", NicTargetValue::Fixed("0")),
                ("*SelectiveSuspend", NicTargetValue::Fixed("0")),
            ],
            smart_fn: |_| true,
        }),
        Box::new(RegTweak {
            meta: TweakMeta {
                id: "net.delivery_opt_off",
                pillar: Pillar::Network,
                tier: Tier::Safe,
                requires_reboot: false,
                anti_cheat_safe: true,
                brief_network_drop: false,
                rollback_kind: RollbackKind::Registry,
                targets: &[
                    r"HKLM\SOFTWARE\Policies\Microsoft\Windows\DeliveryOptimization\DODownloadMode",
                ],
            },
            writes: vec![(
                reg_hklm(
                    r"SOFTWARE\Policies\Microsoft\Windows\DeliveryOptimization",
                    "DODownloadMode",
                ),
                RegValue::Dword(0),
            )],
            guard_fn: |_| None,
            smart_fn: |_| true,
        }),
        Box::new(NicTweak {
            meta: TweakMeta {
                id: "net.rss_enabled",
                pillar: Pillar::Network,
                tier: Tier::Safe,
                requires_reboot: false,
                anti_cheat_safe: true,
                brief_network_drop: true,
                rollback_kind: RollbackKind::NicProperty,
                targets: &["Set-NetAdapterAdvancedProperty (*RSS = 1)"],
            },
            keywords: &[("*RSS", NicTargetValue::Fixed("1"))],
            smart_fn: |_| true,
        }),
        Box::new(TcpNoDelayTweak),
        Box::new(DnsFastTweak),
        Box::new(NicTweak {
            meta: TweakMeta {
                id: "net.nic_buffers",
                pillar: Pillar::Network,
                tier: Tier::Expert,
                requires_reboot: false,
                anti_cheat_safe: true,
                brief_network_drop: true,
                rollback_kind: RollbackKind::NicProperty,
                targets: &[
                    "Set-NetAdapterAdvancedProperty (*InterruptModeration = 0, *ReceiveBuffers = Max, *TransmitBuffers = Max)",
                ],
            },
            keywords: &[
                ("*InterruptModeration", NicTargetValue::Fixed("0")),
                ("*ReceiveBuffers", NicTargetValue::Max),
                ("*TransmitBuffers", NicTargetValue::Max),
            ],
            smart_fn: |_| false,
        }),
        Box::new(NicTweak {
            meta: TweakMeta {
                id: "net.flow_control_off",
                pillar: Pillar::Network,
                tier: Tier::Expert,
                requires_reboot: false,
                anti_cheat_safe: true,
                brief_network_drop: true,
                rollback_kind: RollbackKind::NicProperty,
                targets: &[
                    "Set-NetAdapterAdvancedProperty (*FlowControl = 0, *PacketCoalescing = 0)",
                ],
            },
            keywords: &[
                ("*FlowControl", NicTargetValue::Fixed("0")),
                ("*PacketCoalescing", NicTargetValue::Fixed("0")),
            ],
            smart_fn: |_| false,
        }),
        Box::new(NicTweak {
            meta: TweakMeta {
                id: "net.nic_offloads",
                pillar: Pillar::Network,
                tier: Tier::Expert,
                requires_reboot: false,
                anti_cheat_safe: true,
                brief_network_drop: true,
                rollback_kind: RollbackKind::NicProperty,
                targets: &[
                    "Set-NetAdapterAdvancedProperty (*LsoV2IPv4 = 0, *LsoV2IPv6 = 0, *PMARPOffload = 0, *PMNSOffload = 0)",
                ],
            },
            keywords: &[
                ("*LsoV2IPv4", NicTargetValue::Fixed("0")),
                ("*LsoV2IPv6", NicTargetValue::Fixed("0")),
                ("*PMARPOffload", NicTargetValue::Fixed("0")),
                ("*PMNSOffload", NicTargetValue::Fixed("0")),
            ],
            smart_fn: |_| false,
        }),
    ]
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProbeStats {
    pub avg_ms: Option<f64>,
    pub jitter_ms: Option<f64>,
    pub loss_pct: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DnsDetailedResult {
    pub provider: DnsProvider,
    pub primary_ip: String,
    pub avg_ms: Option<f64>,
    pub jitter_ms: Option<f64>,
    pub loss_pct: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoDnsReport {
    pub chosen: DnsProvider,
    pub results: Vec<DnsDetailedResult>,
    pub applied: bool,
    pub snapshot_id: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NetworkVerdict {
    Healthy,
    LocalPc,
    LocalWifiOrRouter,
    IspOrGameServer,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BandwidthHog {
    pub pid: u32,
    pub name: String,
    pub exe_path: Option<String>,
    pub memory_mb: u64,
    pub category: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkDiagnosticReport {
    pub gateway_ip: Option<String>,
    pub is_wifi: bool,
    pub wifi_signal_pct: Option<u8>,
    pub interface_alias: Option<String>,
    pub gateway_stats: ProbeStats,
    pub external_stats: ProbeStats,
    pub mtu_ok: bool,
    pub bandwidth_hogs: Vec<BandwidthHog>,
    pub verdict: NetworkVerdict,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkFixReport {
    pub steps: Vec<String>,
    pub paused_pids: Vec<u32>,
    pub paused_names: Vec<String>,
    pub snapshot_id: Option<String>,
}

pub fn probe_ip(os: &dyn OsContext, ip: Ipv4Addr, count: usize, timeout_ms: u32) -> ProbeStats {
    let total = count.max(1);
    let mut samples = Vec::with_capacity(total);
    for _ in 0..total {
        if let Some(ms) = os.ping_ms(ip, timeout_ms) {
            samples.push(ms as f64);
        }
    }
    let lost = total - samples.len();
    let loss_pct = (lost as f64 / total as f64) * 100.0;
    let avg_ms = if samples.is_empty() {
        None
    } else {
        Some(samples.iter().sum::<f64>() / samples.len() as f64)
    };
    let jitter_ms = if samples.len() < 2 {
        None
    } else {
        let diffs: f64 = samples.windows(2).map(|w| (w[1] - w[0]).abs()).sum();
        Some(diffs / (samples.len() - 1) as f64)
    };
    ProbeStats {
        avg_ms,
        jitter_ms,
        loss_pct,
    }
}

pub fn all_dns_providers() -> [DnsProvider; 4] {
    [
        DnsProvider::Cloudflare,
        DnsProvider::Google,
        DnsProvider::Quad9,
        DnsProvider::NextDns,
    ]
}

pub fn measure_dns_detailed(os: &dyn OsContext) -> Vec<DnsDetailedResult> {
    all_dns_providers()
        .into_iter()
        .map(|provider| {
            let primary_ip = provider.primary_ip().to_string();
            let stats = primary_ip
                .parse::<Ipv4Addr>()
                .map(|ip| probe_ip(os, ip, 3, 1000))
                .unwrap_or(ProbeStats {
                    avg_ms: None,
                    jitter_ms: None,
                    loss_pct: 100.0,
                });
            DnsDetailedResult {
                provider,
                primary_ip,
                avg_ms: stats.avg_ms,
                jitter_ms: stats.jitter_ms,
                loss_pct: stats.loss_pct,
            }
        })
        .collect()
}

pub fn auto_select_and_apply_dns(os: &dyn OsContext, store: &SnapshotStore) -> Result<AutoDnsReport> {
    let results = measure_dns_detailed(os);
    let chosen = results
        .iter()
        .filter(|r| r.avg_ms.is_some())
        .min_by(|a, b| {
            let loss_cmp = a
                .loss_pct
                .partial_cmp(&b.loss_pct)
                .unwrap_or(std::cmp::Ordering::Equal);
            if loss_cmp != std::cmp::Ordering::Equal {
                return loss_cmp;
            }
            let score_a = a.avg_ms.unwrap_or(9999.0) + a.jitter_ms.unwrap_or(0.0) * 1.5;
            let score_b = b.avg_ms.unwrap_or(9999.0) + b.jitter_ms.unwrap_or(0.0) * 1.5;
            score_a
                .partial_cmp(&score_b)
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|r| r.provider)
        .unwrap_or(DnsProvider::Cloudflare);

    let up_nics: Vec<_> = os.nic_adapters()?.into_iter().filter(|n| n.up).collect();
    if up_nics.is_empty() {
        return Ok(AutoDnsReport {
            chosen,
            results,
            applied: false,
            snapshot_id: None,
        });
    }

    let servers: Vec<String> = chosen.servers().iter().map(|s| (*s).to_string()).collect();
    let mut session = store.begin(os, "net.auto_dns")?;
    for nic in up_nics {
        store.record_dns(os, &mut session, "net.dns_fast", &nic, &servers)?;
    }
    store.discard_if_empty(&session)?;
    let snapshot_id = if session.entries.is_empty() {
        None
    } else {
        Some(session.id)
    };

    Ok(AutoDnsReport {
        chosen,
        results,
        applied: true,
        snapshot_id,
    })
}

fn is_valorant_or_comms_protected(name: &str, exe_path: Option<&str>) -> bool {
    let low = format!("{} {}", name, exe_path.unwrap_or("")).to_lowercase();
    low.contains("riotclient")
        || low.contains("valorant")
        || low.contains("discord")
        || low.contains("vgc")
        || low.contains("vgk")
        || low.contains("vgtray")
}

fn classify_bandwidth_hog(name: &str, exe_path: Option<&str>) -> Option<&'static str> {
    let low_name = name.to_lowercase();
    let low_all = format!("{} {}", low_name, exe_path.unwrap_or("").to_lowercase());
    const CLOUD: &[&str] = &["onedrive.exe", "dropbox.exe", "googledrivesync.exe", "gdrive.exe"];
    const LAUNCHERS: &[&str] = &[
        "epicgameslauncher.exe",
        "battle.net.exe",
        "ubisoftconnect.exe",
        "upc.exe",
        "eaapp.exe",
        "eadesktop.exe",
        "steamwebhelper.exe",
    ];
    const DOWNLOADERS: &[&str] = &[
        "qbittorrent.exe",
        "utorrent.exe",
        "bittorrent.exe",
        "idman.exe",
        "jdownloader",
    ];
    const UPDATERS: &[&str] = &[
        "usoclient.exe",
        "tiworker.exe",
        "creative cloud.exe",
        "adobeupdateservice.exe",
        "googleupdate.exe",
        "edgeupdate.exe",
        "microsoftedgeupdate.exe",
    ];

    if CLOUD.iter().any(|k| low_name == *k || low_all.contains(k)) {
        return Some("cloudSync");
    }
    if LAUNCHERS.iter().any(|k| low_name == *k) {
        return Some("launcher");
    }
    if DOWNLOADERS.iter().any(|k| low_all.contains(k)) {
        return Some("download");
    }
    if UPDATERS.iter().any(|k| low_name == *k) {
        return Some("updater");
    }
    None
}

fn collect_bandwidth_hogs(os: &dyn OsContext) -> Result<Vec<BandwidthHog>> {
    let procs = os.list_detailed_processes()?;
    let mut hogs = Vec::new();
    let mut seen_pids = BTreeSet::new();
    for p in procs {
        if !seen_pids.insert(p.pid) {
            continue;
        }
        if protected_process_reason(p.pid, &p.name, p.exe_path.as_deref()).is_some()
            || is_valorant_or_comms_protected(&p.name, p.exe_path.as_deref())
        {
            continue;
        }
        if let Some(category) = classify_bandwidth_hog(&p.name, p.exe_path.as_deref()) {
            hogs.push(BandwidthHog {
                pid: p.pid,
                name: p.name,
                exe_path: p.exe_path,
                memory_mb: p.memory_mb,
                category: category.to_string(),
            });
        }
    }
    Ok(hogs)
}

pub fn diagnose_network(os: &dyn OsContext) -> Result<NetworkDiagnosticReport> {
    let gw = os.default_gateway()?;
    let gateway_stats = match gw.ip.as_deref().and_then(|s| s.parse::<Ipv4Addr>().ok()) {
        Some(ip) => probe_ip(os, ip, 5, 1000),
        None => ProbeStats {
            avg_ms: None,
            jitter_ms: None,
            loss_pct: 100.0,
        },
    };
    let ext_ip = Ipv4Addr::new(1, 1, 1, 1);
    let external_stats = probe_ip(os, ext_ip, 5, 1500);
    let mtu_ok = os.check_mtu_ok(ext_ip, 1472).unwrap_or(true);
    let bandwidth_hogs = collect_bandwidth_hogs(os)?;

    let local_wifi_or_router = gateway_stats.loss_pct >= 2.0
        || gateway_stats.jitter_ms.is_some_and(|j| j >= 8.0)
        || gateway_stats.avg_ms.is_some_and(|a| a >= 15.0)
        || gateway_stats.avg_ms.is_none()
        || (gw.is_wifi && gw.wifi_signal_pct.is_some_and(|s| s < 60));

    let isp_issue = external_stats.avg_ms.is_none()
        || external_stats.loss_pct >= 2.0
        || external_stats.jitter_ms.is_some_and(|j| j >= 15.0)
        || external_stats.avg_ms.is_some_and(|a| a >= 90.0);

    let verdict = if !bandwidth_hogs.is_empty() || !mtu_ok {
        NetworkVerdict::LocalPc
    } else if local_wifi_or_router {
        NetworkVerdict::LocalWifiOrRouter
    } else if isp_issue {
        NetworkVerdict::IspOrGameServer
    } else {
        NetworkVerdict::Healthy
    };

    Ok(NetworkDiagnosticReport {
        gateway_ip: gw.ip,
        is_wifi: gw.is_wifi,
        wifi_signal_pct: gw.wifi_signal_pct,
        interface_alias: gw.interface_alias,
        gateway_stats,
        external_stats,
        mtu_ok,
        bandwidth_hogs,
        verdict,
    })
}

pub fn fix_network(
    os: &dyn OsContext,
    store: &SnapshotStore,
    reset_stack: bool,
) -> Result<NetworkFixReport> {
    let mut steps = os.run_network_fix(reset_stack)?;
    let dns_report = auto_select_and_apply_dns(os, store)?;
    if dns_report.applied {
        steps.push("auto_dns".into());
    }

    let hogs = collect_bandwidth_hogs(os)?;
    let mut paused_pids = Vec::new();
    let mut paused_names = Vec::new();
    for hog in hogs {
        // Double-check Red-Line safety guards before suspending.
        if protected_process_reason(hog.pid, &hog.name, hog.exe_path.as_deref()).is_some()
            || is_valorant_or_comms_protected(&hog.name, hog.exe_path.as_deref())
        {
            continue;
        }
        if os.suspend_process(hog.pid).is_ok() {
            paused_pids.push(hog.pid);
            paused_names.push(hog.name);
        }
    }
    if !paused_pids.is_empty() {
        steps.push("pause_bandwidth_hogs".into());
    }

    Ok(NetworkFixReport {
        steps,
        paused_pids,
        paused_names,
        snapshot_id: dns_report.snapshot_id,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hardware::{classify, RawHardware};
    use crate::os::mock::MockOsContext;
    use crate::os::{DetailedProcInfo, GatewayInfo, NicAdapter, SignatureStatus};
    use crate::tweaks::find;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(tag: &str) -> Self {
            let n = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos();
            let dir = std::env::temp_dir().join(format!("exb-net-{tag}-{n}"));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn nic_offloads_apply_and_revert_exact() {
        let tmp = TempDir::new("offloads");
        let os = MockOsContext::new(RawHardware::default())
            .with_nic(NicAdapter {
                name: "Ethernet".into(),
                if_index: 1,
                guid: "{NIC-1}".into(),
                up: true,
            })
            .with_nic_prop("Ethernet", "*LsoV2IPv4", "1", None)
            .with_nic_prop("Ethernet", "*LsoV2IPv6", "1", None)
            .with_nic_prop("Ethernet", "*PMARPOffload", "1", None)
            .with_nic_prop("Ethernet", "*PMNSOffload", "1", None);
        let hw = classify(&os.query_hardware().unwrap());
        let store = SnapshotStore::new(tmp.0.clone());
        let settings = crate::settings::Settings::default();
        let ctx = TweakCtx {
            os: &os,
            store: &store,
            hw: &hw,
            settings: &settings,
        };

        let tw = find("net.nic_offloads").unwrap();
        assert!(!tw.inspect(&ctx).unwrap());
        let mut session = store.begin(&os, "test").unwrap();
        tw.apply(&ctx, &mut session).unwrap();
        assert!(tw.inspect(&ctx).unwrap());
        // Idempotent apply
        tw.apply(&ctx, &mut session).unwrap();
        assert!(tw.inspect(&ctx).unwrap());

        store.restore_session(&os, &session.id).unwrap();
        assert!(!tw.inspect(&ctx).unwrap());
        assert_eq!(os.nic_get("Ethernet", "*LsoV2IPv4").unwrap().map(|p| p.value).as_deref(), Some("1"));
        assert_eq!(os.nic_get("Ethernet", "*PMNSOffload").unwrap().map(|p| p.value).as_deref(), Some("1"));
    }

    #[test]
    fn auto_dns_picks_fastest_and_rolls_back_cleanly() {
        let tmp = TempDir::new("autodns");
        let nic = NicAdapter {
            name: "Ethernet".into(),
            if_index: 1,
            guid: "{NIC-DNS}".into(),
            up: true,
        };
        let os = MockOsContext::new(RawHardware::default())
            .with_nic(nic.clone())
            .with_dns("{NIC-DNS}", vec!["192.168.1.1".into()])
            .with_ping(Ipv4Addr::new(1, 1, 1, 1), Some(32))
            .with_ping(Ipv4Addr::new(8, 8, 8, 8), Some(24))
            .with_ping(Ipv4Addr::new(9, 9, 9, 9), Some(9))
            .with_ping(Ipv4Addr::new(45, 90, 28, 0), Some(40));
        let store = SnapshotStore::new(tmp.0.clone());

        let rep = auto_select_and_apply_dns(&os, &store).unwrap();
        assert!(rep.applied);
        assert_eq!(rep.chosen, DnsProvider::Quad9);
        assert_eq!(
            os.dns_get_static(&nic).unwrap(),
            vec!["9.9.9.9".to_string(), "149.112.112.112".to_string()]
        );

        let snap_id = rep.snapshot_id.unwrap();
        store.restore_session(&os, &snap_id).unwrap();
        assert_eq!(os.dns_get_static(&nic).unwrap(), vec!["192.168.1.1".to_string()]);
    }

    #[test]
    fn network_verdicts_distinguish_local_router_isp_and_healthy() {
        // 1. Healthy wired
        let os_ok = MockOsContext::new(RawHardware::default())
            .with_gateway(GatewayInfo {
                ip: Some("192.168.1.1".into()),
                is_wifi: false,
                wifi_signal_pct: None,
                interface_alias: Some("Ethernet".into()),
            })
            .with_ping(Ipv4Addr::new(192, 168, 1, 1), Some(1))
            .with_ping(Ipv4Addr::new(1, 1, 1, 1), Some(15));
        assert_eq!(diagnose_network(&os_ok).unwrap().verdict, NetworkVerdict::Healthy);

        // 2. Weak Wi-Fi / Router issue
        let os_wifi = MockOsContext::new(RawHardware::default())
            .with_gateway(GatewayInfo {
                ip: Some("192.168.1.1".into()),
                is_wifi: true,
                wifi_signal_pct: Some(42),
                interface_alias: Some("Wi-Fi".into()),
            })
            .with_ping(Ipv4Addr::new(192, 168, 1, 1), Some(4))
            .with_ping(Ipv4Addr::new(1, 1, 1, 1), Some(20));
        assert_eq!(
            diagnose_network(&os_wifi).unwrap().verdict,
            NetworkVerdict::LocalWifiOrRouter
        );

        // 3. ISP / External loss while gateway is healthy
        let os_isp = MockOsContext::new(RawHardware::default())
            .with_ping(Ipv4Addr::new(192, 168, 1, 1), Some(1))
            .with_ping(Ipv4Addr::new(1, 1, 1, 1), None);
        assert_eq!(
            diagnose_network(&os_isp).unwrap().verdict,
            NetworkVerdict::IspOrGameServer
        );

        // 4. Local PC (MTU fragmented or OneDrive/Epic running)
        let os_pc = MockOsContext::new(RawHardware::default())
            .with_ping(Ipv4Addr::new(192, 168, 1, 1), Some(1))
            .with_ping(Ipv4Addr::new(1, 1, 1, 1), Some(14))
            .with_detailed_proc(DetailedProcInfo {
                pid: 4444,
                parent_pid: 1,
                name: "OneDrive.exe".into(),
                exe_path: Some(r"C:\Users\Me\OneDrive\OneDrive.exe".into()),
                session_id: 1,
                has_visible_window: false,
                memory_mb: 120,
                cpu_time_ms: 500,
                cpu_pct: 0.0,
                gpu_pct: 0.0,
                net_kbps: 0.0,
                signature: SignatureStatus::Microsoft,
                publisher: Some("Microsoft".into()),
            });
        let diag_pc = diagnose_network(&os_pc).unwrap();
        assert_eq!(diag_pc.verdict, NetworkVerdict::LocalPc);
        assert_eq!(diag_pc.bandwidth_hogs.len(), 1);
    }

    #[test]
    fn fix_network_never_suspends_vanguard_riot_defender_or_discord() {
        let tmp = TempDir::new("fixnet");
        let os = MockOsContext::new(RawHardware::default())
            .with_nic(NicAdapter {
                name: "Ethernet".into(),
                if_index: 1,
                guid: "{NIC-FIX}".into(),
                up: true,
            })
            .with_detailed_proc(DetailedProcInfo {
                pid: 101,
                parent_pid: 4,
                name: "vgc.exe".into(),
                exe_path: Some(r"C:\Program Files\Riot Vanguard\vgc.exe".into()),
                session_id: 0,
                has_visible_window: false,
                memory_mb: 40,
                cpu_time_ms: 100,
                cpu_pct: 0.0,
                gpu_pct: 0.0,
                net_kbps: 0.0,
                signature: SignatureStatus::Verified,
                publisher: Some("Riot Games".into()),
            })
            .with_detailed_proc(DetailedProcInfo {
                pid: 102,
                parent_pid: 1,
                name: "RiotClientServices.exe".into(),
                exe_path: Some(r"C:\Riot Games\Riot Client\RiotClientServices.exe".into()),
                session_id: 1,
                has_visible_window: false,
                memory_mb: 85,
                cpu_time_ms: 200,
                cpu_pct: 0.0,
                gpu_pct: 0.0,
                net_kbps: 0.0,
                signature: SignatureStatus::Verified,
                publisher: Some("Riot Games".into()),
            })
            .with_detailed_proc(DetailedProcInfo {
                pid: 103,
                parent_pid: 1,
                name: "Discord.exe".into(),
                exe_path: Some(r"C:\Users\Me\AppData\Local\Discord\Discord.exe".into()),
                session_id: 1,
                has_visible_window: true,
                memory_mb: 250,
                cpu_time_ms: 800,
                cpu_pct: 0.0,
                gpu_pct: 0.0,
                net_kbps: 0.0,
                signature: SignatureStatus::Verified,
                publisher: Some("Discord Inc.".into()),
            })
            .with_detailed_proc(DetailedProcInfo {
                pid: 104,
                parent_pid: 4,
                name: "MsMpEng.exe".into(),
                exe_path: Some(r"C:\ProgramData\Microsoft\Windows Defender\MsMpEng.exe".into()),
                session_id: 0,
                has_visible_window: false,
                memory_mb: 190,
                cpu_time_ms: 900,
                cpu_pct: 0.0,
                gpu_pct: 0.0,
                net_kbps: 0.0,
                signature: SignatureStatus::Microsoft,
                publisher: Some("Microsoft".into()),
            })
            .with_detailed_proc(DetailedProcInfo {
                pid: 200,
                parent_pid: 1,
                name: "OneDrive.exe".into(),
                exe_path: Some(r"C:\Program Files\Microsoft OneDrive\OneDrive.exe".into()),
                session_id: 1,
                has_visible_window: false,
                memory_mb: 140,
                cpu_time_ms: 400,
                cpu_pct: 0.0,
                gpu_pct: 0.0,
                net_kbps: 0.0,
                signature: SignatureStatus::Microsoft,
                publisher: Some("Microsoft".into()),
            });
        let store = SnapshotStore::new(tmp.0.clone());

        let rep = fix_network(&os, &store, true).unwrap();
        assert_eq!(rep.paused_pids, vec![200]);
        assert_eq!(rep.paused_names, vec!["OneDrive.exe".to_string()]);
        let suspended = os.suspended_pids.lock().unwrap();
        assert!(!suspended.contains(&101));
        assert!(!suspended.contains(&102));
        assert!(!suspended.contains(&103));
        assert!(!suspended.contains(&104));
        assert!(suspended.contains(&200));
        assert_eq!(*os.network_fix_runs.lock().unwrap(), vec![true]);
    }
}
