use crate::hardware::FormFactor;
use crate::os::RegValue;
use crate::tweaks::common::{
    reg_hkcu, reg_hklm, BcdTweak, MsiTweak, PowerValueItem, PowerValueTweak, RegTweak,
};
use crate::tweaks::{Pillar, RollbackKind, Tier, Tweak, TweakMeta};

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
                anti_cheat_safe: true,
                brief_network_drop: false,
                rollback_kind: RollbackKind::Registry,
                targets: &[
                    r"HKCU\Control Panel\Mouse\{MouseSpeed,MouseThreshold1,MouseThreshold2}",
                ],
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
                anti_cheat_safe: true,
                brief_network_drop: false,
                rollback_kind: RollbackKind::PowerValue,
                targets: &[
                    "PowerCfg SUB_USB / USBSELECTIVESUSPEND (48e6b7a6-50f5-4782-a5d4-53bb8f07e226)",
                ],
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
        Box::new(RegTweak {
            meta: TweakMeta {
                id: "input.accessibility_hotkeys_off",
                pillar: Pillar::InputLatency,
                tier: Tier::Safe,
                requires_reboot: false,
                anti_cheat_safe: true,
                brief_network_drop: false,
                rollback_kind: RollbackKind::Registry,
                targets: &[
                    r"HKCU\Control Panel\Accessibility\StickyKeys\Flags",
                    r"HKCU\Control Panel\Accessibility\Keyboard Response\Flags",
                    r"HKCU\Control Panel\Accessibility\ToggleKeys\Flags",
                ],
            },
            writes: vec![
                (
                    reg_hkcu(r"Control Panel\Accessibility\StickyKeys", "Flags"),
                    RegValue::Sz("506".into()),
                ),
                (
                    reg_hkcu(r"Control Panel\Accessibility\Keyboard Response", "Flags"),
                    RegValue::Sz("122".into()),
                ),
                (
                    reg_hkcu(r"Control Panel\Accessibility\ToggleKeys", "Flags"),
                    RegValue::Sz("58".into()),
                ),
            ],
            guard_fn: |_| None,
            smart_fn: |_| true,
        }),
        Box::new(RegTweak {
            meta: TweakMeta {
                id: "input.global_timer_res",
                pillar: Pillar::InputLatency,
                tier: Tier::Expert,
                requires_reboot: true,
                anti_cheat_safe: true,
                brief_network_drop: false,
                rollback_kind: RollbackKind::Registry,
                targets: &[
                    r"HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\kernel\GlobalTimerResolutionRequests",
                ],
            },
            writes: vec![(
                reg_hklm(
                    r"SYSTEM\CurrentControlSet\Control\Session Manager\kernel",
                    "GlobalTimerResolutionRequests",
                ),
                RegValue::Dword(1),
            )],
            guard_fn: |_| None,
            smart_fn: |_| false,
        }),
        Box::new(BcdTweak {
            meta: TweakMeta {
                id: "input.bcd_dynamic_tick",
                pillar: Pillar::InputLatency,
                tier: Tier::Expert,
                requires_reboot: true,
                anti_cheat_safe: true,
                brief_network_drop: false,
                rollback_kind: RollbackKind::Bcd,
                targets: &["bcdedit /set {current} disabledynamictick yes"],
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
                anti_cheat_safe: true,
                brief_network_drop: false,
                rollback_kind: RollbackKind::Bcd,
                targets: &["bcdedit /set {current} useplatformtick yes"],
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
                anti_cheat_safe: true,
                brief_network_drop: false,
                rollback_kind: RollbackKind::Registry,
                targets: &[
                    r"HKLM\SYSTEM\CurrentControlSet\Enum\PCI\<USB|MEDIA>\...\MessageSignaledInterruptProperties\MSISupported",
                ],
            },
            classes: &["USB", "MEDIA"],
        }),
    ]
}
