use crate::hardware::HardwareProfile;
use crate::os::{Hive, RegKey, RegValue};
use crate::snapshot::Session;
use crate::tweaks::common::{reg_hklm, NicTargetValue, NicTweak, RegTweak};
use crate::tweaks::{Pillar, Tier, Tweak, TweakCtx, TweakMeta};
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
        Box::new(TcpNoDelayTweak),
        Box::new(DnsFastTweak),
        Box::new(NicTweak {
            meta: TweakMeta {
                id: "net.nic_buffers",
                pillar: Pillar::Network,
                tier: Tier::Expert,
                requires_reboot: false,
            },
            keywords: &[
                ("*InterruptModeration", NicTargetValue::Fixed("0")),
                ("*ReceiveBuffers", NicTargetValue::Max),
                ("*TransmitBuffers", NicTargetValue::Max),
            ],
            smart_fn: |_| false,
        }),
    ]
}
