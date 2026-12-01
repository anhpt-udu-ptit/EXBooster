use crate::hardware::HardwareProfile;
use crate::os::{RegKey, RegValue};
use crate::snapshot::Session;
use crate::tweaks::common::{reg_hkcu, reg_hklm, RegTweak};
use crate::tweaks::{Pillar, Tier, Tweak, TweakCtx, TweakMeta};
use crate::Result;

const DEEP_DEBLOAT_SERVICES: &[&str] = &[
    "Fax",
    "MapsBroker",
    "RetailDemo",
    "RemoteRegistry",
    "DiagTrack",
    "dmwappushservice",
    "WMPNetworkSvc",
];

struct DeepServicesTweak;

impl DeepServicesTweak {
    fn existing_keys(ctx: &TweakCtx) -> Result<Vec<RegKey>> {
        let mut keys = Vec::new();
        for svc in DEEP_DEBLOAT_SERVICES {
            let k = reg_hklm(
                &format!(r"SYSTEM\CurrentControlSet\Services\{svc}"),
                "Start",
            );
            if ctx.os.reg_get(&k)?.is_some() {
                keys.push(k);
            }
        }
        Ok(keys)
    }
}

impl Tweak for DeepServicesTweak {
    fn meta(&self) -> TweakMeta {
        TweakMeta {
            id: "debloat.services_deep",
            pillar: Pillar::Debloat,
            tier: Tier::Expert,
            requires_reboot: true,
        }
    }

    fn guard(&self, _hw: &HardwareProfile) -> Option<&'static str> {
        None
    }

    fn smart(&self, _hw: &HardwareProfile) -> bool {
        false
    }

    fn inspect(&self, ctx: &TweakCtx) -> Result<bool> {
        let keys = Self::existing_keys(ctx)?;
        if keys.is_empty() {
            return Ok(false);
        }
        for k in &keys {
            if ctx.os.reg_get(k)? != Some(RegValue::Dword(4)) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn apply(&self, ctx: &TweakCtx, session: &mut Session) -> Result<()> {
        for k in Self::existing_keys(ctx)? {
            ctx.store
                .record_and_set(ctx.os, session, self.meta().id, &k, &RegValue::Dword(4))?;
        }
        Ok(())
    }
}

pub fn tweaks() -> Vec<Box<dyn Tweak>> {
    vec![
        Box::new(RegTweak {
            meta: TweakMeta {
                id: "debloat.telemetry_min",
                pillar: Pillar::Debloat,
                tier: Tier::Safe,
                requires_reboot: false,
            },
            writes: vec![(
                reg_hklm(
                    r"SOFTWARE\Policies\Microsoft\Windows\DataCollection",
                    "AllowTelemetry",
                ),
                RegValue::Dword(1),
            )],
            guard_fn: |_| None,
            smart_fn: |_| true,
        }),
        Box::new(RegTweak {
            meta: TweakMeta {
                id: "debloat.consumer_off",
                pillar: Pillar::Debloat,
                tier: Tier::Safe,
                requires_reboot: false,
            },
            writes: vec![
                (
                    reg_hklm(r"SOFTWARE\Policies\Microsoft\Dsh", "AllowNewsAndInterests"),
                    RegValue::Dword(0),
                ),
                (
                    reg_hklm(
                        r"SOFTWARE\Policies\Microsoft\Windows\CloudContent",
                        "DisableWindowsConsumerFeatures",
                    ),
                    RegValue::Dword(1),
                ),
                (
                    reg_hkcu(
                        r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager",
                        "SubscribedContent-338389Enabled",
                    ),
                    RegValue::Dword(0),
                ),
                (
                    reg_hkcu(
                        r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager",
                        "SoftLandingEnabled",
                    ),
                    RegValue::Dword(0),
                ),
                (
                    reg_hkcu(
                        r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager",
                        "SystemPaneSuggestionsEnabled",
                    ),
                    RegValue::Dword(0),
                ),
            ],
            guard_fn: |_| None,
            smart_fn: |_| true,
        }),
        Box::new(RegTweak {
            meta: TweakMeta {
                id: "debloat.gamebar_dvr_off",
                pillar: Pillar::Debloat,
                tier: Tier::Safe,
                requires_reboot: false,
            },
            writes: vec![
                (
                    reg_hkcu(r"System\GameConfigStore", "GameDVR_Enabled"),
                    RegValue::Dword(0),
                ),
                (
                    reg_hklm(
                        r"SOFTWARE\Policies\Microsoft\Windows\GameDVR",
                        "AllowGameDVR",
                    ),
                    RegValue::Dword(0),
                ),
            ],
            guard_fn: |_| None,
            smart_fn: |_| false,
        }),
        Box::new(DeepServicesTweak),
    ]
}
