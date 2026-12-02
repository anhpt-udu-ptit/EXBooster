use crate::hardware::HardwareProfile;
use crate::os::{Hive, OsContext, RegKey, RegValue};
use crate::snapshot::Session;
use crate::tweaks::{Tweak, TweakCtx, TweakMeta};
use crate::{CoreError, Result};

pub struct RegTweak {
    pub meta: TweakMeta,
    pub writes: Vec<(RegKey, RegValue)>,
    pub guard_fn: fn(&HardwareProfile) -> Option<&'static str>,
    pub smart_fn: fn(&HardwareProfile) -> bool,
}

impl Tweak for RegTweak {
    fn meta(&self) -> TweakMeta {
        self.meta
    }

    fn guard(&self, hw: &HardwareProfile) -> Option<&'static str> {
        (self.guard_fn)(hw)
    }

    fn smart(&self, hw: &HardwareProfile) -> bool {
        (self.smart_fn)(hw)
    }

    fn inspect(&self, ctx: &TweakCtx) -> Result<bool> {
        for (key, target) in &self.writes {
            if ctx.os.reg_get(key)?.as_ref() != Some(target) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn apply(&self, ctx: &TweakCtx, session: &mut Session) -> Result<()> {
        for (key, target) in &self.writes {
            ctx.store
                .record_and_set(ctx.os, session, self.meta.id, key, target)?;
        }
        Ok(())
    }
}

pub struct PowerValueItem {
    pub sub: &'static str,
    pub setting: &'static str,
    pub ac: u32,
    pub dc: Option<u32>,
}

pub struct PowerValueTweak {
    pub meta: TweakMeta,
    pub items: Vec<PowerValueItem>,
    pub guard_fn: fn(&HardwareProfile) -> Option<&'static str>,
    pub smart_fn: fn(&HardwareProfile) -> bool,
    pub dc_from_hw: Option<fn(&HardwareProfile) -> Option<u32>>,
}

impl PowerValueTweak {
    fn target_dc(&self, item: &PowerValueItem, hw: &HardwareProfile, current_dc: u32) -> u32 {
        if let Some(f) = self.dc_from_hw {
            if let Some(v) = f(hw) {
                return v;
            }
        }
        item.dc.unwrap_or(current_dc)
    }
}

impl Tweak for PowerValueTweak {
    fn meta(&self) -> TweakMeta {
        self.meta
    }

    fn guard(&self, hw: &HardwareProfile) -> Option<&'static str> {
        (self.guard_fn)(hw)
    }

    fn smart(&self, hw: &HardwareProfile) -> bool {
        (self.smart_fn)(hw)
    }

    fn inspect(&self, ctx: &TweakCtx) -> Result<bool> {
        let scheme = ctx.os.power_active()?;
        for item in &self.items {
            let (ac, dc) = ctx.os.power_get(&scheme, item.sub, item.setting)?;
            if ac != item.ac {
                return Ok(false);
            }
            let desired_dc = self.target_dc(item, ctx.hw, dc);
            if dc != desired_dc {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn apply(&self, ctx: &TweakCtx, session: &mut Session) -> Result<()> {
        let scheme = ctx.os.power_active()?;
        for item in &self.items {
            let (_, cur_dc) = ctx.os.power_get(&scheme, item.sub, item.setting)?;
            let desired_dc = self.target_dc(item, ctx.hw, cur_dc);
            ctx.store.record_power_value(
                ctx.os,
                session,
                self.meta.id,
                &scheme,
                item.sub,
                item.setting,
                item.ac,
                desired_dc,
            )?;
        }
        Ok(())
    }
}

pub struct BcdTweak {
    pub meta: TweakMeta,
    pub name: &'static str,
    pub value: &'static str,
    pub guard_fn: fn(&HardwareProfile) -> Option<&'static str>,
}

impl Tweak for BcdTweak {
    fn meta(&self) -> TweakMeta {
        self.meta
    }

    fn guard(&self, hw: &HardwareProfile) -> Option<&'static str> {
        (self.guard_fn)(hw)
    }

    fn smart(&self, _hw: &HardwareProfile) -> bool {
        false
    }

    fn inspect(&self, ctx: &TweakCtx) -> Result<bool> {
        Ok(ctx
            .os
            .bcd_get(self.name)?
            .map(|v| v.eq_ignore_ascii_case(self.value))
            .unwrap_or(false))
    }

    fn apply(&self, ctx: &TweakCtx, session: &mut Session) -> Result<()> {
        ctx.store
            .record_bcd(ctx.os, session, self.meta.id, self.name, Some(self.value))
    }
}

pub struct MsiTweak {
    pub meta: TweakMeta,
    pub classes: &'static [&'static str],
}

impl MsiTweak {
    fn matching_keys(&self, os: &dyn OsContext) -> Result<Vec<RegKey>> {
        const PCI_ROOT: &str = r"SYSTEM\CurrentControlSet\Enum\PCI";
        let mut keys = Vec::new();
        for dev in os.reg_subkeys(Hive::Hklm, PCI_ROOT)? {
            let dev_path = format!(r"{PCI_ROOT}\{dev}");
            for inst in os.reg_subkeys(Hive::Hklm, &dev_path)? {
                let inst_path = format!(r"{dev_path}\{inst}");
                let class_key = RegKey {
                    hive: Hive::Hklm,
                    path: inst_path.clone(),
                    name: "Class".into(),
                };
                if let Some(RegValue::Sz(class_name)) = os.reg_get(&class_key)? {
                    if self
                        .classes
                        .iter()
                        .any(|c| c.eq_ignore_ascii_case(class_name.trim()))
                    {
                        keys.push(RegKey {
                            hive: Hive::Hklm,
                            path: format!(
                                r"{inst_path}\Device Parameters\Interrupt Management\MessageSignaledInterruptProperties"
                            ),
                            name: "MSISupported".into(),
                        });
                    }
                }
            }
        }
        Ok(keys)
    }
}

impl Tweak for MsiTweak {
    fn meta(&self) -> TweakMeta {
        self.meta
    }

    fn guard(&self, _hw: &HardwareProfile) -> Option<&'static str> {
        None
    }

    fn smart(&self, _hw: &HardwareProfile) -> bool {
        false
    }

    fn inspect(&self, ctx: &TweakCtx) -> Result<bool> {
        let keys = self.matching_keys(ctx.os)?;
        if keys.is_empty() {
            return Ok(false);
        }
        for key in &keys {
            if ctx.os.reg_get(key)? != Some(RegValue::Dword(1)) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn apply(&self, ctx: &TweakCtx, session: &mut Session) -> Result<()> {
        let keys = self.matching_keys(ctx.os)?;
        if keys.is_empty() {
            return Err(CoreError::NotFound(format!(
                "no PCI devices matching {:?}",
                self.classes
            )));
        }
        for key in &keys {
            ctx.store
                .record_and_set(ctx.os, session, self.meta.id, key, &RegValue::Dword(1))?;
        }
        Ok(())
    }
}

#[derive(Clone, Copy)]
pub enum NicTargetValue {
    Fixed(&'static str),
    Max,
}

pub struct NicTweak {
    pub meta: TweakMeta,
    pub keywords: &'static [(&'static str, NicTargetValue)],
    pub smart_fn: fn(&HardwareProfile) -> bool,
}

impl NicTweak {
    fn collect_targets(&self, os: &dyn OsContext) -> Result<Vec<(String, &'static str, String, String)>> {
        let mut targets = Vec::new();
        for nic in os.nic_adapters()? {
            if !nic.up {
                continue;
            }
            let props = os.nic_props(&nic.name)?;
            for &(kw, mode) in self.keywords {
                if let Some((_, prop)) = props.iter().find(|(k, _)| k.eq_ignore_ascii_case(kw)) {
                    let desired = match mode {
                        NicTargetValue::Fixed(v) => v.to_string(),
                        NicTargetValue::Max => match &prop.max {
                            Some(m) => m.clone(),
                            None => continue,
                        },
                    };
                    targets.push((nic.name.clone(), kw, prop.value.clone(), desired));
                }
            }
        }
        Ok(targets)
    }
}

impl Tweak for NicTweak {
    fn meta(&self) -> TweakMeta {
        self.meta
    }

    fn guard(&self, _hw: &HardwareProfile) -> Option<&'static str> {
        None
    }

    fn unsupported(&self, ctx: &TweakCtx) -> Result<Option<&'static str>> {
        if self.collect_targets(ctx.os)?.is_empty() {
            Ok(Some("noNic"))
        } else {
            Ok(None)
        }
    }

    fn smart(&self, hw: &HardwareProfile) -> bool {
        (self.smart_fn)(hw)
    }

    fn inspect(&self, ctx: &TweakCtx) -> Result<bool> {
        let targets = self.collect_targets(ctx.os)?;
        if targets.is_empty() {
            return Ok(false);
        }
        Ok(targets.iter().all(|(_, _, cur, desired)| cur == desired))
    }

    fn apply(&self, ctx: &TweakCtx, session: &mut Session) -> Result<()> {
        let targets = self.collect_targets(ctx.os)?;
        if targets.is_empty() {
            return Err(CoreError::NotFound("no supported physical NIC property".into()));
        }
        for (adapter, kw, _, desired) in targets {
            ctx.store
                .record_nic(ctx.os, session, self.meta.id, &adapter, kw, &desired)?;
        }
        Ok(())
    }
}

pub struct ScheduledTaskTweak {
    pub meta: TweakMeta,
    pub tasks: &'static [(&'static str, &'static str)],
    pub smart_fn: fn(&HardwareProfile) -> bool,
}

impl ScheduledTaskTweak {
    fn matching_tasks(&self, os: &dyn OsContext) -> Result<Vec<(String, String, bool)>> {
        let existing = os.list_scheduled_tasks()?;
        let mut out = Vec::new();
        for &(path, name) in self.tasks {
            if let Some(found) = existing
                .iter()
                .find(|t| t.path.eq_ignore_ascii_case(path) && t.name.eq_ignore_ascii_case(name))
            {
                out.push((found.path.clone(), found.name.clone(), found.enabled));
            }
        }
        Ok(out)
    }
}

impl Tweak for ScheduledTaskTweak {
    fn meta(&self) -> TweakMeta {
        self.meta
    }

    fn guard(&self, _hw: &HardwareProfile) -> Option<&'static str> {
        None
    }

    fn unsupported(&self, ctx: &TweakCtx) -> Result<Option<&'static str>> {
        if self.matching_tasks(ctx.os)?.is_empty() {
            Ok(Some("noTasks"))
        } else {
            Ok(None)
        }
    }

    fn smart(&self, hw: &HardwareProfile) -> bool {
        (self.smart_fn)(hw)
    }

    fn inspect(&self, ctx: &TweakCtx) -> Result<bool> {
        let tasks = self.matching_tasks(ctx.os)?;
        if tasks.is_empty() {
            return Ok(false);
        }
        Ok(tasks.iter().all(|(_, _, enabled)| !enabled))
    }

    fn apply(&self, ctx: &TweakCtx, session: &mut Session) -> Result<()> {
        let tasks = self.matching_tasks(ctx.os)?;
        if tasks.is_empty() {
            return Err(CoreError::NotFound("no matching scheduled tasks".into()));
        }
        for (path, name, _) in tasks {
            ctx.store.record_scheduled_task(
                ctx.os,
                session,
                self.meta.id,
                &path,
                &name,
                false,
            )?;
        }
        Ok(())
    }
}

pub fn reg_hklm(path: &str, name: &str) -> RegKey {
    RegKey {
        hive: Hive::Hklm,
        path: path.into(),
        name: name.into(),
    }
}

pub fn reg_hkcu(path: &str, name: &str) -> RegKey {
    RegKey {
        hive: Hive::Hkcu,
        path: path.into(),
        name: name.into(),
    }
}
