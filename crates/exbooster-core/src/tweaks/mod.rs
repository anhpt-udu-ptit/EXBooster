use serde::{Deserialize, Serialize};

use crate::hardware::HardwareProfile;
use crate::os::OsContext;
use crate::settings::Settings;
use crate::snapshot::{RestoreReport, Session, SnapshotStore};
use crate::{CoreError, Result};

pub mod common;
pub mod cpu_power;
pub mod debloat;
pub mod gpu_display;
pub mod indexing;
pub mod input_latency;
pub mod network;
pub mod ram_storage;
pub mod startup;

pub const PROTECTED_SERVICES: &[&str] = &[
    "Audiosrv",
    "AudioEndpointBuilder",
    "bthserv",
    "BthAvctpSvc",
    "WlanSvc",
    "Spooler",
    "WinDefend",
    "mpssvc",
    "wscsvc",
    "SecurityHealthService",
    "vgc",
    "vgk",
    "FACEIT",
    "EasyAntiCheat",
    "EasyAntiCheat_EOS",
    "BEService",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Pillar {
    CpuPower,
    RamStorage,
    GpuDisplay,
    Debloat,
    InputLatency,
    Network,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Tier {
    Safe,
    Expert,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RollbackKind {
    Registry,
    PowerPlan,
    PowerValue,
    Bcd,
    NicProperty,
    Dns,
    MemoryCompression,
    NvDrs,
    AmdAdlx,
    ScheduledTask,
    Mixed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TweakMeta {
    pub id: &'static str,
    pub pillar: Pillar,
    pub tier: Tier,
    pub requires_reboot: bool,
    pub anti_cheat_safe: bool,
    pub brief_network_drop: bool,
    pub rollback_kind: RollbackKind,
    pub targets: &'static [&'static str],
}

pub struct TweakCtx<'a> {
    pub os: &'a dyn OsContext,
    pub store: &'a SnapshotStore,
    pub hw: &'a HardwareProfile,
    pub settings: &'a Settings,
}

pub trait Tweak: Send + Sync {
    fn meta(&self) -> TweakMeta;
    fn guard(&self, hw: &HardwareProfile) -> Option<&'static str>;
    fn unsupported(&self, ctx: &TweakCtx) -> Result<Option<&'static str>> {
        Ok(self.guard(ctx.hw))
    }
    fn smart(&self, hw: &HardwareProfile) -> bool;
    fn inspect(&self, ctx: &TweakCtx) -> Result<bool>;
    fn apply(&self, ctx: &TweakCtx, session: &mut Session) -> Result<()>;
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SmartBoostReport {
    pub session_id: String,
    pub applied: Vec<String>,
    pub already: Vec<String>,
    pub failed: Vec<(String, String)>,
    pub reboot_required: bool,
}

pub fn all() -> Vec<Box<dyn Tweak>> {
    let mut list = Vec::new();
    list.extend(cpu_power::tweaks());
    list.extend(ram_storage::tweaks());
    list.extend(gpu_display::tweaks());
    list.extend(debloat::tweaks());
    list.extend(input_latency::tweaks());
    list.extend(network::tweaks());
    list
}

pub fn find(id: &str) -> Option<Box<dyn Tweak>> {
    all().into_iter().find(|t| t.meta().id == id)
}

pub fn apply_one(ctx: &TweakCtx, id: &str) -> Result<Session> {
    let tweak = find(id).ok_or_else(|| CoreError::NotFound(format!("tweak {id}")))?;
    if let Some(reason) = tweak.unsupported(ctx)? {
        return Err(CoreError::Command(format!(
            "tweak {id} is unsupported: {reason}"
        )));
    }
    let mut session = ctx.store.begin(ctx.os, &format!("tweak:{id}"))?;
    if let Err(e) = tweak.apply(ctx, &mut session) {
        if !session.entries.is_empty() {
            let _ = ctx.store.restore_session(ctx.os, &session.id);
        } else {
            let _ = ctx.store.discard_if_empty(&session);
        }
        return Err(e);
    }
    ctx.store.discard_if_empty(&session)?;
    Ok(session)
}

pub fn revert(ctx: &TweakCtx, id: &str) -> Result<RestoreReport> {
    ctx.store.restore_tweak(ctx.os, id)
}

pub fn apply_batch(ctx: &TweakCtx, ids: &[String]) -> Result<SmartBoostReport> {
    let mut session: Option<Session> = None;
    let mut applied = Vec::new();
    let mut already = Vec::new();
    let mut failed = Vec::new();
    let mut reboot_required = false;

    for id in ids {
        let Some(tweak) = find(id) else {
            failed.push((id.clone(), format!("Unknown tweak: {id}")));
            continue;
        };
        let meta = tweak.meta();
        if meta.tier == Tier::Expert && !ctx.settings.expert_unlocked {
            failed.push((meta.id.to_string(), "Expert mode is locked".into()));
            continue;
        }
        match tweak.unsupported(ctx) {
            Ok(Some(reason)) => {
                failed.push((meta.id.to_string(), format!("unsupported: {reason}")));
                continue;
            }
            Ok(None) => {}
            Err(e) => {
                failed.push((meta.id.to_string(), e.to_string()));
                continue;
            }
        }
        match tweak.inspect(ctx) {
            Ok(true) => already.push(meta.id.to_string()),
            Ok(false) => {
                let s = match session.as_mut() {
                    Some(existing) => existing,
                    None => session.insert(ctx.store.begin(ctx.os, "Batch Apply")?),
                };
                match tweak.apply(ctx, s) {
                    Ok(()) => {
                        if meta.requires_reboot {
                            reboot_required = true;
                        }
                        applied.push(meta.id.to_string());
                    }
                    Err(e) => failed.push((meta.id.to_string(), e.to_string())),
                }
            }
            Err(e) => failed.push((meta.id.to_string(), e.to_string())),
        }
    }

    if let Some(ref s) = session {
        ctx.store.discard_if_empty(s)?;
    }
    let session_id = session
        .filter(|s| !s.entries.is_empty())
        .map(|s| s.id)
        .unwrap_or_default();

    Ok(SmartBoostReport {
        session_id,
        applied,
        already,
        failed,
        reboot_required,
    })
}

pub fn smart_boost(ctx: &TweakCtx) -> Result<SmartBoostReport> {
    let mut session: Option<Session> = None;
    let mut applied = Vec::new();
    let mut already = Vec::new();
    let mut failed = Vec::new();
    let mut reboot_required = false;

    for tweak in all() {
        let meta = tweak.meta();
        if meta.tier != Tier::Safe || !tweak.smart(ctx.hw) {
            continue;
        }
        match tweak.unsupported(ctx) {
            Ok(Some(_)) => continue,
            Ok(None) => {}
            Err(e) => {
                failed.push((meta.id.to_string(), e.to_string()));
                continue;
            }
        }
        match tweak.inspect(ctx) {
            Ok(true) => already.push(meta.id.to_string()),
            Ok(false) => {
                let s = match session.as_mut() {
                    Some(existing) => existing,
                    None => session.insert(ctx.store.begin(ctx.os, "Smart Boost")?),
                };
                match tweak.apply(ctx, s) {
                    Ok(()) => {
                        if meta.requires_reboot {
                            reboot_required = true;
                        }
                        applied.push(meta.id.to_string());
                    }
                    Err(e) => failed.push((meta.id.to_string(), e.to_string())),
                }
            }
            Err(e) => failed.push((meta.id.to_string(), e.to_string())),
        }
    }

    if let Some(ref s) = session {
        ctx.store.discard_if_empty(s)?;
    }
    let session_id = session
        .filter(|s| !s.entries.is_empty())
        .map(|s| s.id)
        .unwrap_or_default();

    Ok(SmartBoostReport {
        session_id,
        applied,
        already,
        failed,
        reboot_required,
    })
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;
    use crate::hardware::{classify, RawCpu, RawDisk, RawGpu, RawHardware};
    use crate::os::mock::MockOsContext;
    use crate::os::{Hive, NicAdapter, RegKey, RegValue};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    struct TempDir(PathBuf);
    impl TempDir {
        fn new(name: &str) -> Self {
            let n = COUNTER.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "exb-tweak-test-{}-{}-{}",
                std::process::id(),
                name,
                n
            ));
            let _ = fs::remove_dir_all(&dir);
            Self(dir)
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn desktop_raw() -> RawHardware {
        RawHardware {
            cpus: vec![RawCpu {
                name: Some("AMD Ryzen 9 7950X3D".into()),
                manufacturer: Some("AuthenticAMD".into()),
                number_of_cores: Some(16),
                number_of_logical_processors: Some(32),
            }],
            gpus: vec![RawGpu {
                name: Some("NVIDIA GeForce RTX 4080".into()),
                adapter_compatibility: None,
            }],
            total_memory_bytes: 32 * 1024 * 1024 * 1024,
            chassis_types: vec![3],
            has_battery: false,
            disks: vec![RawDisk {
                friendly_name: Some("NVMe SSD".into()),
                media_type: Some(4),
                bus_type: Some(17),
                size: Some(1_000_000_000_000),
            }],
        }
    }

    fn laptop_raw() -> RawHardware {
        RawHardware {
            cpus: vec![RawCpu {
                name: Some("13th Gen Intel(R) Core(TM) i5-13450HX".into()),
                manufacturer: Some("GenuineIntel".into()),
                number_of_cores: Some(10),
                number_of_logical_processors: Some(16),
            }],
            gpus: vec![RawGpu {
                name: Some("NVIDIA GeForce RTX 3050 6GB Laptop GPU".into()),
                adapter_compatibility: None,
            }],
            total_memory_bytes: 16 * 1024 * 1024 * 1024,
            chassis_types: vec![10],
            has_battery: true,
            disks: vec![RawDisk {
                friendly_name: Some("NVMe SSD".into()),
                media_type: Some(4),
                bus_type: Some(17),
                size: Some(1_000_000_000_000),
            }],
        }
    }

    fn seed_os(raw: RawHardware) -> MockOsContext {
        let nic = NicAdapter {
            name: "Ethernet".into(),
            if_index: 1,
            guid: "{11111111-1111-1111-1111-111111111111}".into(),
            up: true,
        };
        MockOsContext::new(raw)
            .with_nic(nic)
            .with_nic_prop("Ethernet", "*EEE", "1", None)
            .with_value(
                RegKey {
                    hive: Hive::Hklm,
                    path: r"SYSTEM\CurrentControlSet\Services\Tcpip\Parameters\Interfaces\{11111111-1111-1111-1111-111111111111}".into(),
                    name: "TcpAckFrequency".into(),
                },
                RegValue::Dword(0),
            )
            .with_value(
                RegKey {
                    hive: Hive::Hklm,
                    path: r"SYSTEM\CurrentControlSet\Services\Fax".into(),
                    name: "Start".into(),
                },
                RegValue::Dword(3),
            )
    }

    #[test]
    fn smart_boost_desktop_vs_laptop_and_idempotent() {
        let tmp_d = TempDir::new("sb-desktop");
        let os_d = seed_os(desktop_raw());
        let hw_d = classify(&os_d.query_hardware().unwrap());
        let store_d = SnapshotStore::new(tmp_d.0.clone());
        let settings = Settings::default();
        let ctx_d = TweakCtx {
            os: &os_d,
            store: &store_d,
            hw: &hw_d,
            settings: &settings,
        };

        let r1 = smart_boost(&ctx_d).unwrap();
        assert!(r1.failed.is_empty(), "failed: {:?}", r1.failed);
        assert!(r1.applied.contains(&"cpu.power_throttling_off".to_string()));
        assert!(r1.applied.contains(&"gpu.nv_max_performance".to_string()));
        // Never applies Expert tweaks
        for t in all() {
            if t.meta().tier == Tier::Expert {
                assert!(!r1.applied.contains(&t.meta().id.to_string()));
            }
        }
        // Second Smart Boost leaves applied empty
        let r2 = smart_boost(&ctx_d).unwrap();
        assert!(r2.applied.is_empty(), "expected empty applied, got {:?}", r2.applied);

        // Laptop should skip cpu.power_throttling_off and gpu.nv_max_performance
        let tmp_l = TempDir::new("sb-laptop");
        let os_l = seed_os(laptop_raw());
        let hw_l = classify(&os_l.query_hardware().unwrap());
        let store_l = SnapshotStore::new(tmp_l.0.clone());
        let ctx_l = TweakCtx {
            os: &os_l,
            store: &store_l,
            hw: &hw_l,
            settings: &settings,
        };
        let rl = smart_boost(&ctx_l).unwrap();
        assert!(rl.failed.is_empty(), "failed: {:?}", rl.failed);
        assert!(!rl.applied.contains(&"cpu.power_throttling_off".to_string()));
        assert!(!rl.applied.contains(&"gpu.nv_max_performance".to_string()));
    }

    #[test]
    fn restore_all_restores_exact_mock_state() {
        let tmp = TempDir::new("restore-all-state");
        let os = seed_os(desktop_raw());
        let initial_regs = os.regs_snapshot();
        let initial_active = os.power_active().unwrap();
        let hw = classify(&os.query_hardware().unwrap());
        let store = SnapshotStore::new(tmp.0.clone());
        let settings = Settings::default();
        let ctx = TweakCtx {
            os: &os,
            store: &store,
            hw: &hw,
            settings: &settings,
        };

        let rep = smart_boost(&ctx).unwrap();
        assert!(!rep.applied.is_empty());

        let rest = store.restore_all(&os).unwrap();
        assert!(rest.failed.is_empty());
        assert_eq!(os.regs_snapshot(), initial_regs);
        assert_eq!(os.power_active().unwrap(), initial_active);
    }

    #[test]
    fn guarded_tweaks_do_not_run_in_smart_boost() {
        let tmp = TempDir::new("guarded");
        let mut raw = desktop_raw();
        raw.gpus.clear();
        raw.disks[0].bus_type = Some(11);
        raw.disks[0].media_type = Some(3); // HDD only, no SSD
        let os = MockOsContext::new(raw);
        let hw = classify(&os.query_hardware().unwrap());
        let store = SnapshotStore::new(tmp.0.clone());
        let settings = Settings::default();
        let ctx = TweakCtx {
            os: &os,
            store: &store,
            hw: &hw,
            settings: &settings,
        };

        let r = smart_boost(&ctx).unwrap();
        assert!(!r.applied.contains(&"ram.trim_enabled".to_string()));
        assert!(!r.applied.contains(&"gpu.nv_shader_cache".to_string()));
        assert!(!r.applied.contains(&"net.nic_power_off".to_string()));
    }

    #[test]
    fn no_tweak_writes_to_protected_services() {
        let tmp = TempDir::new("protected-svcs");
        let mut os = seed_os(desktop_raw());
        for svc in PROTECTED_SERVICES {
            os = os.with_value(
                RegKey {
                    hive: Hive::Hklm,
                    path: format!(r"SYSTEM\CurrentControlSet\Services\{svc}"),
                    name: "Start".into(),
                },
                RegValue::Dword(2),
            );
        }
        let hw = classify(&os.query_hardware().unwrap());
        let store = SnapshotStore::new(tmp.0.clone());
        let settings = Settings::default();
        let ctx = TweakCtx {
            os: &os,
            store: &store,
            hw: &hw,
            settings: &settings,
        };

        for t in all() {
            if t.unsupported(&ctx).unwrap().is_none() {
                let _ = apply_one(&ctx, t.meta().id);
            }
        }

        for svc in PROTECTED_SERVICES {
            let k = RegKey {
                hive: Hive::Hklm,
                path: format!(r"SYSTEM\CurrentControlSet\Services\{svc}"),
                name: "Start".into(),
            };
            assert_eq!(os.value(&k), Some(RegValue::Dword(2)), "service {svc} was modified!");
        }
    }

    #[test]
    fn startup_disable_revert_and_protected_rejection() {
        let tmp = TempDir::new("startup");
        let os = MockOsContext::new(desktop_raw())
            .with_value(
                RegKey {
                    hive: Hive::Hkcu,
                    path: r"Software\Microsoft\Windows\CurrentVersion\Run".into(),
                    name: "Discord".into(),
                },
                RegValue::Sz(r"C:\Discord\Update.exe".into()),
            )
            .with_value(
                RegKey {
                    hive: Hive::Hklm,
                    path: r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run".into(),
                    name: "SecurityHealth".into(),
                },
                RegValue::ExpandSz(r"%windir%\system32\SecurityHealthSystray.exe".into()),
            );
        let hw = classify(&os.query_hardware().unwrap());
        let store = SnapshotStore::new(tmp.0.clone());
        let settings = Settings::default();
        let ctx = TweakCtx {
            os: &os,
            store: &store,
            hw: &hw,
            settings: &settings,
        };

        let entries = startup::list_with_folders(&os, None, None).unwrap();
        assert_eq!(entries.len(), 2);
        assert!(entries.iter().find(|e| e.name == "SecurityHealth").unwrap().protected);

        startup::set_startup_with_folders(&ctx, None, None, "hkcu_run:Discord", false).unwrap();
        let after = startup::list_with_folders(&os, None, None).unwrap();
        assert!(!after.iter().find(|e| e.name == "Discord").unwrap().enabled);

        store.restore_tweak(&os, "startup:hkcu_run:Discord").unwrap();
        let approved_key = RegKey {
            hive: Hive::Hkcu,
            path: r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run".into(),
            name: "Discord".into(),
        };
        assert_eq!(os.value(&approved_key), None);

        let err = startup::set_startup_with_folders(&ctx, None, None, "hklm_run:SecurityHealth", false)
            .unwrap_err();
        assert!(matches!(err, CoreError::Command(_)));
    }

    #[test]
    fn msi_mode_only_touches_matching_device_class() {
        let tmp = TempDir::new("msi-mode");
        let os = MockOsContext::new(desktop_raw())
            .with_value(
                RegKey {
                    hive: Hive::Hklm,
                    path: r"SYSTEM\CurrentControlSet\Enum\PCI\VEN_10DE\DEV_001".into(),
                    name: "Class".into(),
                },
                RegValue::Sz("Display".into()),
            )
            .with_value(
                RegKey {
                    hive: Hive::Hklm,
                    path: r"SYSTEM\CurrentControlSet\Enum\PCI\VEN_8086\DEV_002".into(),
                    name: "Class".into(),
                },
                RegValue::Sz("Net".into()),
            );
        let hw = classify(&os.query_hardware().unwrap());
        let store = SnapshotStore::new(tmp.0.clone());
        let settings = Settings::default();
        let ctx = TweakCtx {
            os: &os,
            store: &store,
            hw: &hw,
            settings: &settings,
        };

        apply_one(&ctx, "gpu.msi_mode").unwrap();
        assert_eq!(
            os.value(&RegKey {
                hive: Hive::Hklm,
                path: r"SYSTEM\CurrentControlSet\Enum\PCI\VEN_10DE\DEV_001\Device Parameters\Interrupt Management\MessageSignaledInterruptProperties".into(),
                name: "MSISupported".into(),
            }),
            Some(RegValue::Dword(1))
        );
        assert_eq!(
            os.value(&RegKey {
                hive: Hive::Hklm,
                path: r"SYSTEM\CurrentControlSet\Enum\PCI\VEN_8086\DEV_002\Device Parameters\Interrupt Management\MessageSignaledInterruptProperties".into(),
                name: "MSISupported".into(),
            }),
            None
        );
    }

    #[test]
    fn nic_power_off_skips_unsupported_keywords() {
        let tmp = TempDir::new("nic-kw");
        let os = MockOsContext::new(desktop_raw())
            .with_nic(NicAdapter {
                name: "Wi-Fi".into(),
                if_index: 2,
                guid: "{2222}".into(),
                up: true,
            })
            .with_nic_prop("Wi-Fi", "*EEE", "1", None);
        let hw = classify(&os.query_hardware().unwrap());
        let store = SnapshotStore::new(tmp.0.clone());
        let settings = Settings::default();
        let ctx = TweakCtx {
            os: &os,
            store: &store,
            hw: &hw,
            settings: &settings,
        };

        apply_one(&ctx, "net.nic_power_off").unwrap();
        assert_eq!(os.nic_get("Wi-Fi", "*EEE").unwrap().unwrap().value, "0");
        assert!(os.nic_get("Wi-Fi", "GreenEthernet").unwrap().is_none());
    }

    #[test]
    fn indexing_exclude_and_revert() {
        let tmp = TempDir::new("indexing");
        let os = MockOsContext::new(desktop_raw());
        let hw = classify(&os.query_hardware().unwrap());
        let store = SnapshotStore::new(tmp.0.clone());
        let settings = Settings::default();
        let ctx = TweakCtx {
            os: &os,
            store: &store,
            hw: &hw,
            settings: &settings,
        };

        let drives = indexing::list_drives_from_raw(
            &os,
            &[("C".into(), "OS".into()), ("D".into(), "Games".into())],
        )
        .unwrap();
        assert_eq!(drives.len(), 1);
        assert_eq!(drives[0].letter, "D");
        assert!(!drives[0].excluded);

        indexing::set_excluded(&ctx, "D", true).unwrap();
        assert!(indexing::is_excluded(&os, "D").unwrap());

        indexing::set_excluded(&ctx, "D", false).unwrap();
        assert!(!indexing::is_excluded(&os, "D").unwrap());
    }

    #[test]
    fn smart_boost_twice_does_not_create_empty_session() {
        let tmp = TempDir::new("sb-no-empty");
        let os = seed_os(desktop_raw());
        let hw = classify(&os.query_hardware().unwrap());
        let store = SnapshotStore::new(tmp.0.clone());
        let settings = Settings::default();
        let ctx = TweakCtx {
            os: &os,
            store: &store,
            hw: &hw,
            settings: &settings,
        };

        let r1 = smart_boost(&ctx).unwrap();
        assert!(!r1.session_id.is_empty());
        let count_after_first = store.list().unwrap().len();

        let r2 = smart_boost(&ctx).unwrap();
        assert!(r2.applied.is_empty());
        assert!(r2.session_id.is_empty());
        assert_eq!(store.list().unwrap().len(), count_after_first);
    }

    #[test]
    fn apply_one_partial_failure_rolls_back_automatically() {
        let tmp = TempDir::new("apply-partial-fail");
        let os = seed_os(desktop_raw());
        let initial_regs = os.regs_snapshot();
        os.fail_next_set.store(true, Ordering::SeqCst);
        let hw = classify(&os.query_hardware().unwrap());
        let store = SnapshotStore::new(tmp.0.clone());
        let settings = Settings::default();
        let ctx = TweakCtx {
            os: &os,
            store: &store,
            hw: &hw,
            settings: &settings,
        };

        let res = apply_one(&ctx, "cpu.mmcss_games");
        assert!(res.is_err());
        assert!(store.list().unwrap().is_empty());
        assert_eq!(os.regs_snapshot(), initial_regs);
    }

    #[test]
    fn indexing_unexclude_preexisting_key_is_restorable() {
        let tmp = TempDir::new("indexing-preexisting");
        let pre_key = RegKey {
            hive: Hive::Hklm,
            path: indexing::PREVENT_INDEXING_PATH.into(),
            name: indexing::exclusion_uri("D"),
        };
        let os = MockOsContext::new(desktop_raw())
            .with_value(pre_key, RegValue::Sz(indexing::exclusion_uri("D")));
        let hw = classify(&os.query_hardware().unwrap());
        let store = SnapshotStore::new(tmp.0.clone());
        let settings = Settings::default();
        let ctx = TweakCtx {
            os: &os,
            store: &store,
            hw: &hw,
            settings: &settings,
        };

        assert!(indexing::is_excluded(&os, "D").unwrap());
        indexing::set_excluded(&ctx, "D", false).unwrap();
        assert!(!indexing::is_excluded(&os, "D").unwrap());

        let rep = store.restore_all(&os).unwrap();
        assert_eq!(rep.restored, 1);
        assert!(indexing::is_excluded(&os, "D").unwrap());
    }

    #[test]
    fn round2_hardware_guards_and_scheduled_task_roundtrip() {
        let tmp = TempDir::new("round2-guards");
        let os_amd_x3d = seed_os(desktop_raw())
            .with_nic_prop("Ethernet", "*RSS", "0", None)
            .with_scheduled_task(crate::os::ScheduledTaskInfo {
                path: r"\Microsoft\Windows\Application Experience\".into(),
                name: "Microsoft Compatibility Appraiser".into(),
                command: "compattelrunner.exe".into(),
                enabled: true,
                author: Some("Microsoft".into()),
            });
        let hw_x3d = classify(&os_amd_x3d.query_hardware().unwrap());
        let store = SnapshotStore::new(tmp.0.clone());
        let settings = Settings::default();
        let ctx_x3d = TweakCtx {
            os: &os_amd_x3d,
            store: &store,
            hw: &hw_x3d,
            settings: &settings,
        };

        // AMD Multi-CCD X3D guards core_parking_off, gamebar_dvr_off, and hetero_policy_perf
        assert_eq!(
            find("cpu.core_parking_off").unwrap().guard(&hw_x3d),
            Some("amdX3dMultiCcd")
        );
        assert_eq!(
            find("debloat.gamebar_dvr_off").unwrap().guard(&hw_x3d),
            Some("amdX3dMultiCcd")
        );
        assert_eq!(
            find("cpu.hetero_policy_perf").unwrap().guard(&hw_x3d),
            Some("notIntelHybrid")
        );

        // ScheduledTask tweak applies, inspects true, and reverts cleanly
        assert!(!find("debloat.telemetry_tasks_off")
            .unwrap()
            .inspect(&ctx_x3d)
            .unwrap());
        apply_one(&ctx_x3d, "debloat.telemetry_tasks_off").unwrap();
        assert!(find("debloat.telemetry_tasks_off")
            .unwrap()
            .inspect(&ctx_x3d)
            .unwrap());
        revert(&ctx_x3d, "debloat.telemetry_tasks_off").unwrap();
        assert!(!find("debloat.telemetry_tasks_off")
            .unwrap()
            .inspect(&ctx_x3d)
            .unwrap());

        // Laptop guards pcie_aspm_off, nvme_idle_off, disable_paging_executive (<32GB)
        let os_lap = seed_os(laptop_raw());
        let hw_lap = classify(&os_lap.query_hardware().unwrap());
        assert_eq!(find("cpu.pcie_aspm_off").unwrap().guard(&hw_lap), Some("laptop"));
        assert_eq!(find("ram.nvme_idle_off").unwrap().guard(&hw_lap), Some("laptop"));
        assert_eq!(
            find("ram.disable_paging_executive").unwrap().guard(&hw_lap),
            Some("ramBelow32")
        );
        // Intel Hybrid laptop ALLOWS cpu.hetero_policy_perf
        assert_eq!(find("cpu.hetero_policy_perf").unwrap().guard(&hw_lap), None);
    }

    #[test]
    fn all_tweaks_unique_valid_meta_idempotent_apply_and_exact_revert() {
        use std::collections::HashSet;

        let list = all();
        assert_eq!(list.len(), 48, "expected 48 audited tweaks");
        let mut ids = HashSet::new();
        for t in &list {
            let m = t.meta();
            assert!(ids.insert(m.id), "duplicate tweak id {}", m.id);
            assert!(!m.targets.is_empty(), "tweak {} has empty targets", m.id);
            assert!(m.anti_cheat_safe, "tweak {} must be anti-cheat safe", m.id);
        }

        // Seed 2 complementary Desktop profiles so 100% of 47 tweaks are exercised:
        // Profile A: Non-hybrid 8-core AMD + NVIDIA + AMD GPU + NVMe + 32 GB RAM
        // Profile B: Intel Hybrid Desktop + NVIDIA + AMD GPU + NVMe + 32 GB RAM
        let mut raw_a = desktop_raw();
        raw_a.cpus[0].name = Some("AMD Ryzen 7 7800X3D".into());
        raw_a.cpus[0].number_of_cores = Some(8);
        raw_a.cpus[0].number_of_logical_processors = Some(16);
        raw_a.gpus.push(RawGpu {
            name: Some("AMD Radeon RX 7800 XT".into()),
            adapter_compatibility: None,
        });

        let mut raw_b = raw_a.clone();
        raw_b.cpus = vec![RawCpu {
            name: Some("Intel(R) Core(TM) i9-14900K".into()),
            manufacturer: Some("GenuineIntel".into()),
            number_of_cores: Some(24),
            number_of_logical_processors: Some(32),
        }];

        fn build_full_mock(raw: RawHardware) -> MockOsContext {
            seed_os(raw)
                .with_power_value(
                    "381b4222-f694-41f0-9685-ff5bb260df2e",
                    "501a4d13-42af-4429-9fd1-a8218c268e20",
                    "ee12f906-d277-404b-b6da-e5fa1a576df5",
                    2,
                    2,
                )
                .with_power_value(
                    "381b4222-f694-41f0-9685-ff5bb260df2e",
                    "0012ee47-9041-4b5d-9b77-535fba8b1442",
                    "d639518a-e56d-4345-8af2-b9f32fb26109",
                    100,
                    100,
                )
                .with_power_value(
                    "381b4222-f694-41f0-9685-ff5bb260df2e",
                    "0012ee47-9041-4b5d-9b77-535fba8b1442",
                    "d3d55efd-c1ff-424e-9dc3-441be7833010",
                    100,
                    100,
                )
                .with_power_value(
                    "381b4222-f694-41f0-9685-ff5bb260df2e",
                    "2a737441-1930-4402-8d77-b2bebba308a3",
                    "48e6b7a6-50f5-4782-a5d4-53bb8f07e226",
                    1,
                    1,
                )
                .with_nic_prop("Ethernet", "*RSS", "0", None)
                .with_nic_prop("Ethernet", "*InterruptModeration", "1", None)
                .with_nic_prop("Ethernet", "*ReceiveBuffers", "256", Some("2048"))
                .with_nic_prop("Ethernet", "*TransmitBuffers", "256", Some("2048"))
                .with_nic_prop("Ethernet", "*FlowControl", "3", None)
                .with_nic_prop("Ethernet", "*PacketCoalescing", "1", None)
                .with_nic_prop("Ethernet", "*LsoV2IPv4", "1", None)
                .with_nic_prop("Ethernet", "*LsoV2IPv6", "1", None)
                .with_nic_prop("Ethernet", "*PMARPOffload", "1", None)
                .with_nic_prop("Ethernet", "*PMNSOffload", "1", None)
                .with_value(
                    RegKey {
                        hive: Hive::Hklm,
                        path: r"SYSTEM\CurrentControlSet\Enum\PCI\VEN_10DE\DEV_01".into(),
                        name: "Class".into(),
                    },
                    RegValue::Sz("Display".into()),
                )
                .with_value(
                    RegKey {
                        hive: Hive::Hklm,
                        path: r"SYSTEM\CurrentControlSet\Enum\PCI\VEN_8086\DEV_02".into(),
                        name: "Class".into(),
                    },
                    RegValue::Sz("USB".into()),
                )
                .with_value(
                    RegKey {
                        hive: Hive::Hklm,
                        path: r"SYSTEM\CurrentControlSet\Services\WerSvc".into(),
                        name: "Start".into(),
                    },
                    RegValue::Dword(3),
                )
                .with_scheduled_task(crate::os::ScheduledTaskInfo {
                    path: r"\Microsoft\Windows\Application Experience\".into(),
                    name: "Microsoft Compatibility Appraiser".into(),
                    command: "compattelrunner.exe".into(),
                    enabled: true,
                    author: Some("Microsoft".into()),
                })
        }

        let mut exercised = HashSet::new();
        for (idx, raw) in [raw_a, raw_b].into_iter().enumerate() {
            for t in all() {
                let id = t.meta().id;
                let tmp = TempDir::new(&format!("audit-{idx}-{id}"));
                let os = build_full_mock(raw.clone());
                let hw = classify(&os.query_hardware().unwrap());
                let store = SnapshotStore::new(tmp.0.clone());
                let settings = Settings::default();
                let ctx = TweakCtx {
                    os: &os,
                    store: &store,
                    hw: &hw,
                    settings: &settings,
                };
                if t.unsupported(&ctx).unwrap().is_some() {
                    continue;
                }
                let baseline_regs = os.regs_snapshot();
                let baseline_power = os.power_active().unwrap();
                let baseline_mem = os.mem_compression_get().unwrap();

                assert!(
                    !t.inspect(&ctx).unwrap(),
                    "tweak {id} should inspect false before apply"
                );
                apply_one(&ctx, id).unwrap_or_else(|e| panic!("apply {id} failed: {e}"));
                assert!(
                    t.inspect(&ctx).unwrap(),
                    "tweak {id} should inspect true after apply"
                );
                // Idempotent re-apply
                apply_one(&ctx, id).unwrap_or_else(|e| panic!("re-apply {id} failed: {e}"));
                assert!(
                    t.inspect(&ctx).unwrap(),
                    "tweak {id} should still inspect true after re-apply"
                );
                // Revert restores exact baseline
                let rep = revert(&ctx, id).unwrap_or_else(|e| panic!("revert {id} failed: {e}"));
                assert!(rep.failed.is_empty(), "revert {id} had failures: {:?}", rep.failed);
                assert!(
                    !t.inspect(&ctx).unwrap(),
                    "tweak {id} should inspect false after revert"
                );
                assert_eq!(os.regs_snapshot(), baseline_regs, "regs mismatch after revert {id}");
                assert_eq!(os.power_active().unwrap(), baseline_power, "power mismatch after revert {id}");
                assert_eq!(os.mem_compression_get().unwrap(), baseline_mem, "mem mismatch after revert {id}");
                exercised.insert(id);
            }
        }
        assert_eq!(
            exercised.len(),
            all().len(),
            "not all tweaks were exercised in audit!"
        );
    }
}
