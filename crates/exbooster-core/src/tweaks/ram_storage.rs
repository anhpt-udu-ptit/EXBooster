use crate::hardware::{DiskKind, HardwareProfile};
use crate::os::RegValue;
use crate::snapshot::Session;
use crate::tweaks::common::{reg_hklm, RegTweak};
use crate::tweaks::{Pillar, Tier, Tweak, TweakCtx, TweakMeta};
use crate::Result;

struct MemoryCompressionOffTweak;

impl Tweak for MemoryCompressionOffTweak {
    fn meta(&self) -> TweakMeta {
        TweakMeta {
            id: "ram.memory_compression_off",
            pillar: Pillar::RamStorage,
            tier: Tier::Expert,
            requires_reboot: true,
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
        Box::new(MemoryCompressionOffTweak),
        Box::new(RegTweak {
            meta: TweakMeta {
                id: "ram.sysmain_manual",
                pillar: Pillar::RamStorage,
                tier: Tier::Expert,
                requires_reboot: true,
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
