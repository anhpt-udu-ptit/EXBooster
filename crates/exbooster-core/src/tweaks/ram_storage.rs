use crate::hardware::{DiskKind, FormFactor, HardwareProfile};
use crate::os::RegValue;
use crate::snapshot::Session;
use crate::tweaks::common::{reg_hklm, PowerValueItem, PowerValueTweak, RegTweak};
use crate::tweaks::{Pillar, RollbackKind, Tier, Tweak, TweakCtx, TweakMeta};
use crate::Result;

const SUB_DISK: &str = "0012ee47-9041-4b5d-9b77-535fba8b1442";
const SETTING_NVME_IDLE_PRIMARY: &str = "d639518a-e56d-4345-8af2-b9f32fb26109";
const SETTING_NVME_IDLE_SECONDARY: &str = "d3d55efd-c1ff-424e-9dc3-441be7833010";

struct MemoryCompressionOffTweak;

impl Tweak for MemoryCompressionOffTweak {
    fn meta(&self) -> TweakMeta {
        TweakMeta {
            id: "ram.memory_compression_off",
            pillar: Pillar::RamStorage,
            tier: Tier::Expert,
            requires_reboot: true,
            anti_cheat_safe: true,
            brief_network_drop: false,
            rollback_kind: RollbackKind::MemoryCompression,
            targets: &["MMAgent (Disable-MMAgent -MemoryCompression)"],
        }
    }

    fn guard(&self, hw: &HardwareProfile) -> Option<&'static str> {
        if hw.total_memory_bytes < 32 * 1024 * 1024 * 1024 {
            Some("ramBelow32")
        } else {
            None
        }
    }

    fn smart(&self, _hw: &HardwareProfile) -> bool {
        false
    }

    fn inspect(&self, ctx: &TweakCtx) -> Result<bool> {
        Ok(!ctx.os.mem_compression_get()?)
    }

    fn apply(&self, ctx: &TweakCtx, session: &mut Session) -> Result<()> {
        ctx.store
            .record_mem_compression(ctx.os, session, self.meta().id, false)
    }
}

pub fn tweaks() -> Vec<Box<dyn Tweak>> {
    vec![
        Box::new(RegTweak {
            meta: TweakMeta {
                id: "ram.trim_enabled",
                pillar: Pillar::RamStorage,
                tier: Tier::Safe,
                requires_reboot: false,
                anti_cheat_safe: true,
                brief_network_drop: false,
                rollback_kind: RollbackKind::Registry,
                targets: &[
                    r"HKLM\SYSTEM\CurrentControlSet\Control\FileSystem\DisableDeleteNotification",
                ],
            },
            writes: vec![(
                reg_hklm(
                    r"SYSTEM\CurrentControlSet\Control\FileSystem",
                    "DisableDeleteNotification",
                ),
                RegValue::Dword(0),
            )],
            guard_fn: |hw| {
                let has_ssd = hw
                    .disks
                    .iter()
                    .any(|d| matches!(d.kind, DiskKind::Nvme | DiskKind::Ssd));
                if has_ssd {
                    None
                } else {
                    Some("noSsd")
                }
            },
            smart_fn: |_| true,
        }),
        Box::new(RegTweak {
            meta: TweakMeta {
                id: "ram.ntfs_last_access_off",
                pillar: Pillar::RamStorage,
                tier: Tier::Safe,
                requires_reboot: false,
                anti_cheat_safe: true,
                brief_network_drop: false,
                rollback_kind: RollbackKind::Registry,
                targets: &[
                    r"HKLM\SYSTEM\CurrentControlSet\Control\FileSystem\NtfsDisableLastAccessUpdate",
                ],
            },
            writes: vec![(
                reg_hklm(
                    r"SYSTEM\CurrentControlSet\Control\FileSystem",
                    "NtfsDisableLastAccessUpdate",
                ),
                RegValue::Dword(0x8000_0001),
            )],
            guard_fn: |hw| {
                let has_ssd = hw
                    .disks
                    .iter()
                    .any(|d| matches!(d.kind, DiskKind::Nvme | DiskKind::Ssd));
                if has_ssd {
                    None
                } else {
                    Some("noSsd")
                }
            },
            smart_fn: |_| true,
        }),
        Box::new(PowerValueTweak {
            meta: TweakMeta {
                id: "ram.nvme_idle_off",
                pillar: Pillar::RamStorage,
                tier: Tier::Safe,
                requires_reboot: false,
                anti_cheat_safe: true,
                brief_network_drop: false,
                rollback_kind: RollbackKind::PowerValue,
                targets: &[
                    "PowerCfg SUB_DISK / NVME_IDLE_PRIMARY (d639518a-e56d-4345-8af2-b9f32fb26109)",
                    "PowerCfg SUB_DISK / NVME_IDLE_SECONDARY (d3d55efd-c1ff-424e-9dc3-441be7833010)",
                ],
            },
            items: vec![
                PowerValueItem {
                    sub: SUB_DISK,
                    setting: SETTING_NVME_IDLE_PRIMARY,
                    ac: 0,
                    dc: None,
                },
                PowerValueItem {
                    sub: SUB_DISK,
                    setting: SETTING_NVME_IDLE_SECONDARY,
                    ac: 0,
                    dc: None,
                },
            ],
            guard_fn: |hw| {
                if hw.form_factor == FormFactor::Laptop {
                    return Some("laptop");
                }
                if !hw.disks.iter().any(|d| d.kind == DiskKind::Nvme) {
                    return Some("noNvme");
                }
                None
            },
            smart_fn: |hw| {
                hw.form_factor == FormFactor::Desktop
                    && hw.disks.iter().any(|d| d.kind == DiskKind::Nvme)
            },
            dc_from_hw: None,
        }),
        Box::new(RegTweak {
            meta: TweakMeta {
                id: "ram.ntfs_8dot3_off",
                pillar: Pillar::RamStorage,
                tier: Tier::Safe,
                requires_reboot: true,
                anti_cheat_safe: true,
                brief_network_drop: false,
                rollback_kind: RollbackKind::Registry,
                targets: &[
                    r"HKLM\SYSTEM\CurrentControlSet\Control\FileSystem\NtfsDisable8dot3NameCreation",
                ],
            },
            writes: vec![(
                reg_hklm(
                    r"SYSTEM\CurrentControlSet\Control\FileSystem",
                    "NtfsDisable8dot3NameCreation",
                ),
                RegValue::Dword(1),
            )],
            guard_fn: |hw| {
                let has_ssd = hw
                    .disks
                    .iter()
                    .any(|d| matches!(d.kind, DiskKind::Nvme | DiskKind::Ssd));
                if has_ssd {
                    None
                } else {
                    Some("noSsd")
                }
            },
            smart_fn: |_| false,
        }),
        Box::new(MemoryCompressionOffTweak),
        Box::new(RegTweak {
            meta: TweakMeta {
                id: "ram.disable_paging_executive",
                pillar: Pillar::RamStorage,
                tier: Tier::Expert,
                requires_reboot: true,
                anti_cheat_safe: true,
                brief_network_drop: false,
                rollback_kind: RollbackKind::Registry,
                targets: &[
                    r"HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management\DisablePagingExecutive",
                ],
            },
            writes: vec![(
                reg_hklm(
                    r"SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management",
                    "DisablePagingExecutive",
                ),
                RegValue::Dword(1),
            )],
            guard_fn: |hw| {
                if hw.total_memory_bytes < 32 * 1024 * 1024 * 1024 {
                    Some("ramBelow32")
                } else {
                    None
                }
            },
            smart_fn: |_| false,
        }),
        Box::new(RegTweak {
            meta: TweakMeta {
                id: "ram.sysmain_manual",
                pillar: Pillar::RamStorage,
                tier: Tier::Expert,
                requires_reboot: true,
                anti_cheat_safe: true,
                brief_network_drop: false,
                rollback_kind: RollbackKind::Registry,
                targets: &[r"HKLM\SYSTEM\CurrentControlSet\Services\SysMain\Start"],
            },
            writes: vec![(
                reg_hklm(r"SYSTEM\CurrentControlSet\Services\SysMain", "Start"),
                RegValue::Dword(3),
            )],
            guard_fn: |hw| {
                if hw.disks.iter().any(|d| d.kind == DiskKind::Hdd) {
                    Some("hasHdd")
                } else {
                    None
                }
            },
            smart_fn: |_| false,
        }),
    ]
}
