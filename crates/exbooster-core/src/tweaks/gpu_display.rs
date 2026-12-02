use crate::hardware::{FormFactor, GpuVendor, HardwareProfile};
use crate::os::RegValue;
use crate::snapshot::Session;
use crate::tweaks::common::{reg_hkcu, reg_hklm, MsiTweak, RegTweak};
use crate::tweaks::{Pillar, RollbackKind, Tier, Tweak, TweakCtx, TweakMeta};
use crate::{CoreError, Result};

// Verified against NVIDIA/nvapi (NvApiDriverSettings.h)
pub const NV_PREFERRED_PSTATE_ID: u32 = 0x1057_EB71;
const NV_PREFERRED_PSTATE_PREFER_MAX: u32 = 0x0000_0001;
pub const NV_PS_SHADERDISKCACHE_MAX_SIZE_ID: u32 = 0x00AC_8497;
const NV_PS_SHADERDISKCACHE_MAX_SIZE_MAX: u32 = 0xFFFF_FFFF;
pub const NV_PRERENDERLIMIT_ID: u32 = 0x007B_A09E;
const NV_PRERENDERLIMIT_ONE: u32 = 0x0000_0001;

fn has_nvidia(hw: &HardwareProfile) -> bool {
    hw.gpus.iter().any(|g| g.vendor == GpuVendor::Nvidia)
}

fn has_amd(hw: &HardwareProfile) -> bool {
    hw.gpus.iter().any(|g| g.vendor == GpuVendor::Amd)
}

struct NvDrsTweak {
    meta: TweakMeta,
    setting_id: u32,
    value: u32,
    smart_fn: fn(&HardwareProfile) -> bool,
}

impl Tweak for NvDrsTweak {
    fn meta(&self) -> TweakMeta {
        self.meta
    }

    fn guard(&self, hw: &HardwareProfile) -> Option<&'static str> {
        if has_nvidia(hw) {
            None
        } else {
            Some("noNvidia")
        }
    }

    fn smart(&self, hw: &HardwareProfile) -> bool {
        (self.smart_fn)(hw)
    }

    fn inspect(&self, ctx: &TweakCtx) -> Result<bool> {
        Ok(ctx.os.nv_drs_get(self.setting_id)? == Some(self.value))
    }

    fn apply(&self, ctx: &TweakCtx, session: &mut Session) -> Result<()> {
        ctx.store
            .record_nv_drs(ctx.os, session, self.meta.id, self.setting_id, Some(self.value))
    }
}

struct AmdChillOffTweak;

impl Tweak for AmdChillOffTweak {
    fn meta(&self) -> TweakMeta {
        TweakMeta {
            id: "gpu.amd_chill_off",
            pillar: Pillar::GpuDisplay,
            tier: Tier::Safe,
            requires_reboot: false,
            anti_cheat_safe: true,
            brief_network_drop: false,
            rollback_kind: RollbackKind::AmdAdlx,
            targets: &["ADLX IADLX3DChill::SetEnabled(false)"],
        }
    }

    fn guard(&self, hw: &HardwareProfile) -> Option<&'static str> {
        if has_amd(hw) {
            None
        } else {
            Some("noAmd")
        }
    }

    fn unsupported(&self, ctx: &TweakCtx) -> Result<Option<&'static str>> {
        if let Some(g) = self.guard(ctx.hw) {
            return Ok(Some(g));
        }
        match ctx.os.amd_chill_get() {
            Ok(Some(_)) => Ok(None),
            Ok(None) | Err(CoreError::NotFound(_)) => Ok(Some("noAmd")),
            Err(e) => Err(e),
        }
    }

    fn smart(&self, hw: &HardwareProfile) -> bool {
        hw.form_factor == FormFactor::Desktop
    }

    fn inspect(&self, ctx: &TweakCtx) -> Result<bool> {
        Ok(ctx.os.amd_chill_get()? == Some(false))
    }

    fn apply(&self, ctx: &TweakCtx, session: &mut Session) -> Result<()> {
        ctx.store
            .record_amd_chill(ctx.os, session, self.meta().id, false)
    }
}

pub fn tweaks() -> Vec<Box<dyn Tweak>> {
    vec![
        Box::new(RegTweak {
            meta: TweakMeta {
                id: "gpu.game_mode_on",
                pillar: Pillar::GpuDisplay,
                tier: Tier::Safe,
                requires_reboot: false,
                anti_cheat_safe: true,
                brief_network_drop: false,
                rollback_kind: RollbackKind::Registry,
                targets: &[
                    r"HKCU\Software\Microsoft\GameBar\AutoGameModeEnabled",
                    r"HKCU\Software\Microsoft\GameBar\AllowAutoGameMode",
                ],
            },
            writes: vec![
                (
                    reg_hkcu(r"Software\Microsoft\GameBar", "AutoGameModeEnabled"),
                    RegValue::Dword(1),
                ),
                (
                    reg_hkcu(r"Software\Microsoft\GameBar", "AllowAutoGameMode"),
                    RegValue::Dword(1),
                ),
            ],
            guard_fn: |_| None,
            smart_fn: |_| true,
        }),
        Box::new(RegTweak {
            meta: TweakMeta {
                id: "gpu.hags_on",
                pillar: Pillar::GpuDisplay,
                tier: Tier::Safe,
                requires_reboot: true,
                anti_cheat_safe: true,
                brief_network_drop: false,
                rollback_kind: RollbackKind::Registry,
                targets: &[r"HKLM\SYSTEM\CurrentControlSet\Control\GraphicsDrivers\HwSchMode"],
            },
            writes: vec![(
                reg_hklm(
                    r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers",
                    "HwSchMode",
                ),
                RegValue::Dword(2),
            )],
            guard_fn: |hw| {
                if has_nvidia(hw) || has_amd(hw) {
                    None
                } else {
                    Some("noDgpu")
                }
            },
            smart_fn: |_| false,
        }),
        Box::new(NvDrsTweak {
            meta: TweakMeta {
                id: "gpu.nv_max_performance",
                pillar: Pillar::GpuDisplay,
                tier: Tier::Safe,
                requires_reboot: false,
                anti_cheat_safe: true,
                brief_network_drop: false,
                rollback_kind: RollbackKind::NvDrs,
                targets: &["NVAPI DRS Base Profile / PREFERRED_PSTATE (0x1057EB71)"],
            },
            setting_id: NV_PREFERRED_PSTATE_ID,
            value: NV_PREFERRED_PSTATE_PREFER_MAX,
            smart_fn: |hw| hw.form_factor == FormFactor::Desktop,
        }),
        Box::new(NvDrsTweak {
            meta: TweakMeta {
                id: "gpu.nv_shader_cache",
                pillar: Pillar::GpuDisplay,
                tier: Tier::Safe,
                requires_reboot: false,
                anti_cheat_safe: true,
                brief_network_drop: false,
                rollback_kind: RollbackKind::NvDrs,
                targets: &["NVAPI DRS Base Profile / PS_SHADERDISKCACHE_MAX_SIZE (0x00AC8497)"],
            },
            setting_id: NV_PS_SHADERDISKCACHE_MAX_SIZE_ID,
            value: NV_PS_SHADERDISKCACHE_MAX_SIZE_MAX,
            smart_fn: |_| true,
        }),
        Box::new(NvDrsTweak {
            meta: TweakMeta {
                id: "gpu.nv_low_latency_on",
                pillar: Pillar::GpuDisplay,
                tier: Tier::Safe,
                requires_reboot: false,
                anti_cheat_safe: true,
                brief_network_drop: false,
                rollback_kind: RollbackKind::NvDrs,
                targets: &["NVAPI DRS Base Profile / PRERENDERLIMIT (0x007BA09E = 1)"],
            },
            setting_id: NV_PRERENDERLIMIT_ID,
            value: NV_PRERENDERLIMIT_ONE,
            smart_fn: |_| true,
        }),
        Box::new(RegTweak {
            meta: TweakMeta {
                id: "gpu.windowed_opt_on",
                pillar: Pillar::GpuDisplay,
                tier: Tier::Safe,
                requires_reboot: false,
                anti_cheat_safe: true,
                brief_network_drop: false,
                rollback_kind: RollbackKind::Registry,
                targets: &[
                    r"HKCU\System\GameConfigStore\GameDVR_FSEBehaviorMode",
                    r"HKCU\System\GameConfigStore\GameDVR_HonorUserFSEBehaviorMode",
                    r"HKCU\System\GameConfigStore\GameDVR_DXGIHonorFSEWindowsCompatible",
                ],
            },
            writes: vec![
                (
                    reg_hkcu(r"System\GameConfigStore", "GameDVR_FSEBehaviorMode"),
                    RegValue::Dword(2),
                ),
                (
                    reg_hkcu(
                        r"System\GameConfigStore",
                        "GameDVR_HonorUserFSEBehaviorMode",
                    ),
                    RegValue::Dword(1),
                ),
                (
                    reg_hkcu(
                        r"System\GameConfigStore",
                        "GameDVR_DXGIHonorFSEWindowsCompatible",
                    ),
                    RegValue::Dword(1),
                ),
            ],
            guard_fn: |_| None,
            smart_fn: |_| true,
        }),
        Box::new(RegTweak {
            meta: TweakMeta {
                id: "gpu.dwm_transparency_off",
                pillar: Pillar::GpuDisplay,
                tier: Tier::Safe,
                requires_reboot: false,
                anti_cheat_safe: true,
                brief_network_drop: false,
                rollback_kind: RollbackKind::Registry,
                targets: &[
                    r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize\EnableTransparency",
                ],
            },
            writes: vec![(
                reg_hkcu(
                    r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
                    "EnableTransparency",
                ),
                RegValue::Dword(0),
            )],
            guard_fn: |_| None,
            smart_fn: |_| false,
        }),
        Box::new(AmdChillOffTweak),
        Box::new(RegTweak {
            meta: TweakMeta {
                id: "gpu.mpo_off",
                pillar: Pillar::GpuDisplay,
                tier: Tier::Expert,
                requires_reboot: true,
                anti_cheat_safe: true,
                brief_network_drop: false,
                rollback_kind: RollbackKind::Registry,
                targets: &[r"HKLM\SOFTWARE\Microsoft\Windows\Dwm\OverlayTestMode"],
            },
            writes: vec![(
                reg_hklm(r"SOFTWARE\Microsoft\Windows\Dwm", "OverlayTestMode"),
                RegValue::Dword(5),
            )],
            guard_fn: |_| None,
            smart_fn: |_| false,
        }),
        Box::new(MsiTweak {
            meta: TweakMeta {
                id: "gpu.msi_mode",
                pillar: Pillar::GpuDisplay,
                tier: Tier::Expert,
                requires_reboot: true,
                anti_cheat_safe: true,
                brief_network_drop: false,
                rollback_kind: RollbackKind::Registry,
                targets: &[
                    r"HKLM\SYSTEM\CurrentControlSet\Enum\PCI\<Display>\...\MessageSignaledInterruptProperties\MSISupported",
                ],
            },
            classes: &["Display"],
        }),
    ]
}
