use crate::hardware::{FormFactor, HardwareProfile};
use crate::os::RegValue;
use crate::snapshot::Session;
use crate::tweaks::common::{reg_hklm, PowerValueItem, PowerValueTweak, RegTweak};
use crate::tweaks::{Pillar, Tier, Tweak, TweakCtx, TweakMeta};
use crate::Result;

const GAMING_PLAN_NAME: &str = "EXBooster Gaming";
const GUID_ULTIMATE: &str = "e9a42b02-d5df-448d-aa00-03f14749eb61";
const GUID_HIGH_PERF: &str = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";
const GUID_BALANCED: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";
const SUB_PROCESSOR: &str = "54533251-82be-4824-96c1-47b60b740d00";
const SETTING_PERFEPP: &str = "36687f9e-e3a5-4dbf-b1dc-15eb381c6863";
const SETTING_CPMINCORES: &str = "0cc5b647-c1df-4637-891a-dec35c318583";
const SETTING_IDLEDEMOTE: &str = "4b92d758-5a24-4851-a470-815d78aee119";
const SETTING_IDLEPROMOTE: &str = "7b224883-b3cc-4d79-819f-8374152cbe7c";

struct GamingPlanTweak;

impl Tweak for GamingPlanTweak {
    fn meta(&self) -> TweakMeta {
        TweakMeta {
            id: "cpu.gaming_plan",
            pillar: Pillar::CpuPower,
            tier: Tier::Safe,
            requires_reboot: false,
        }
    }

    fn guard(&self, _hw: &HardwareProfile) -> Option<&'static str> {
        None
    }

    fn smart(&self, _hw: &HardwareProfile) -> bool {
        true
    }

    fn inspect(&self, ctx: &TweakCtx) -> Result<bool> {
        let schemes = ctx.os.power_schemes()?;
        Ok(schemes
            .iter()
            .any(|s| s.active && s.name.eq_ignore_ascii_case(GAMING_PLAN_NAME)))
    }

    fn apply(&self, ctx: &TweakCtx, session: &mut Session) -> Result<()> {
        let schemes = ctx.os.power_schemes()?;
        let guid = if let Some(existing) = schemes
            .iter()
            .find(|s| s.name.eq_ignore_ascii_case(GAMING_PLAN_NAME))
        {
            existing.guid.clone()
        } else {
            match ctx.hw.form_factor {
                FormFactor::Desktop => ctx
                    .os
                    .power_duplicate(GUID_ULTIMATE, GAMING_PLAN_NAME)
                    .or_else(|_| ctx.os.power_duplicate(GUID_HIGH_PERF, GAMING_PLAN_NAME))?,
                FormFactor::Laptop => {
                    let new_guid = ctx.os.power_duplicate(GUID_BALANCED, GAMING_PLAN_NAME)?;
                    let (_, dc) = ctx
                        .os
                        .power_get(&new_guid, SUB_PROCESSOR, SETTING_PERFEPP)
                        .unwrap_or((50, 50));
                    // No snapshot for PERFEPP on our own newly created plan
                    let _ = ctx
                        .os
                        .power_set(&new_guid, SUB_PROCESSOR, SETTING_PERFEPP, 20, dc);
                    new_guid
                }
            }
        };
        ctx.store
            .record_power_active(ctx.os, session, self.meta().id, &guid)
    }
}

pub fn tweaks() -> Vec<Box<dyn Tweak>> {
    vec![
        Box::new(GamingPlanTweak),
        Box::new(RegTweak {
            meta: TweakMeta {
                id: "cpu.mmcss_games",
                pillar: Pillar::CpuPower,
                tier: Tier::Safe,
                requires_reboot: true,
            },
            writes: vec![
                (
                    reg_hklm(
                        r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile\Tasks\Games",
                        "GPU Priority",
                    ),
                    RegValue::Dword(8),
                ),
                (
                    reg_hklm(
                        r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile\Tasks\Games",
                        "Priority",
                    ),
                    RegValue::Dword(6),
                ),
                (
                    reg_hklm(
                        r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile\Tasks\Games",
                        "Scheduling Category",
                    ),
                    RegValue::Sz("High".into()),
                ),
                (
                    reg_hklm(
                        r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile\Tasks\Games",
                        "SFIO Priority",
                    ),
                    RegValue::Sz("High".into()),
                ),
                (
                    reg_hklm(
                        r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile",
                        "SystemResponsiveness",
                    ),
                    RegValue::Dword(10),
                ),
            ],
            guard_fn: |_| None,
            smart_fn: |_| true,
        }),
        Box::new(RegTweak {
            meta: TweakMeta {
                id: "cpu.power_throttling_off",
                pillar: Pillar::CpuPower,
                tier: Tier::Safe,
                requires_reboot: true,
            },
            writes: vec![(
                reg_hklm(
                    r"SYSTEM\CurrentControlSet\Control\Power\PowerThrottling",
                    "PowerThrottlingOff",
                ),
                RegValue::Dword(1),
            )],
            guard_fn: |_| None,
            smart_fn: |hw| hw.form_factor == FormFactor::Desktop,
        }),
        Box::new(PowerValueTweak {
            meta: TweakMeta {
                id: "cpu.core_parking_off",
                pillar: Pillar::CpuPower,
                tier: Tier::Expert,
                requires_reboot: false,
            },
            items: vec![PowerValueItem {
                sub: SUB_PROCESSOR,
                setting: SETTING_CPMINCORES,
                ac: 100,
                dc: None,
            }],
            guard_fn: |hw| {
                if hw.cpu.intel_hybrid {
                    Some("hybridCpu")
                } else {
                    None
                }
            },
            smart_fn: |_| false,
            dc_from_hw: None,
        }),
        Box::new(PowerValueTweak {
            meta: TweakMeta {
                id: "cpu.idle_thresholds",
                pillar: Pillar::CpuPower,
                tier: Tier::Expert,
                requires_reboot: false,
            },
            items: vec![
                PowerValueItem {
                    sub: SUB_PROCESSOR,
                    setting: SETTING_IDLEDEMOTE,
                    ac: 100,
                    dc: None,
                },
                PowerValueItem {
                    sub: SUB_PROCESSOR,
                    setting: SETTING_IDLEPROMOTE,
                    ac: 100,
                    dc: None,
                },
            ],
            guard_fn: |hw| {
                if hw.form_factor == FormFactor::Laptop {
                    Some("laptop")
                } else {
                    None
                }
            },
            smart_fn: |_| false,
            dc_from_hw: None,
        }),
    ]
}
