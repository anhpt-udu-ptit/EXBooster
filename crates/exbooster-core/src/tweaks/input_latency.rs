use crate::hardware::FormFactor;
use crate::os::RegValue;
use crate::tweaks::common::{
    reg_hkcu, BcdTweak, MsiTweak, PowerValueItem, PowerValueTweak, RegTweak,
};
use crate::tweaks::{Pillar, Tier, Tweak, TweakMeta};

const SUB_USB: &str = "2a737441-1930-4402-8d77-b2bebba308a3";
const SETTING_USB_SUSPEND: &str = "48e6b7a6-50f5-4782-a5d4-53bb8f07e226";

pub fn tweaks() -> Vec<Box<dyn Tweak>> {
    vec![
        Box::new(RegTweak {
            meta: TweakMeta {
                id: "input.mouse_accel_off",
                pillar: Pillar::InputLatency,
                tier: Tier::Safe,
                requires_reboot: true,
            },
            writes: vec![
                (
                    reg_hkcu(r"Control Panel\Mouse", "MouseSpeed"),
                    RegValue::Sz("0".into()),
                ),
                (
                    reg_hkcu(r"Control Panel\Mouse", "MouseThreshold1"),
                    RegValue::Sz("0".into()),
                ),
                (
                    reg_hkcu(r"Control Panel\Mouse", "MouseThreshold2"),
                    RegValue::Sz("0".into()),
                ),
            ],
            guard_fn: |_| None,
            smart_fn: |_| true,
        }),
        Box::new(PowerValueTweak {
            meta: TweakMeta {
                id: "input.usb_suspend_off",
                pillar: Pillar::InputLatency,
                tier: Tier::Safe,
                requires_reboot: false,
            },
            items: vec![PowerValueItem {
                sub: SUB_USB,
                setting: SETTING_USB_SUSPEND,
                ac: 0,
                dc: None,
            }],
            guard_fn: |_| None,
            smart_fn: |_| true,
            dc_from_hw: Some(|hw| {
                if hw.form_factor == FormFactor::Desktop {
                    Some(0)
                } else {
                    None
                }
            }),
        }),
        Box::new(BcdTweak {
            meta: TweakMeta {
                id: "input.bcd_dynamic_tick",
                pillar: Pillar::InputLatency,
                tier: Tier::Expert,
                requires_reboot: true,
            },
            name: "disabledynamictick",
            value: "yes",
            guard_fn: |_| None,
        }),
        Box::new(BcdTweak {
            meta: TweakMeta {
                id: "input.bcd_platform_tick",
                pillar: Pillar::InputLatency,
                tier: Tier::Expert,
                requires_reboot: true,
            },
            name: "useplatformtick",
            value: "yes",
            guard_fn: |hw| {
                if hw.form_factor == FormFactor::Laptop {
                    Some("laptop")
                } else {
                    None
                }
            },
        }),
        Box::new(MsiTweak {
            meta: TweakMeta {
                id: "input.msi_usb_audio",
                pillar: Pillar::InputLatency,
                tier: Tier::Expert,
                requires_reboot: true,
            },
            classes: &["USB", "MEDIA"],
        }),
    ]
}
