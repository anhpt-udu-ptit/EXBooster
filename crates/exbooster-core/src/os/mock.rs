use std::collections::{BTreeSet, HashMap};
use std::net::Ipv4Addr;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;

use crate::hardware::RawHardware;
use crate::os::{
    Action, DetailedProcInfo, GatewayInfo, Hive, NicAdapter, NicProp, OsContext, PowerScheme,
    ProcInfo, RegKey, RegValue, ScheduledTaskInfo, ServiceInfo, SignatureStatus,
    WmiSubscriptionInfo,
};
use crate::{CoreError, Result};

type PowerValueMap = HashMap<(String, String, String), (u32, u32)>;

pub struct MockOsContext {
    regs: Mutex<HashMap<RegKey, RegValue>>,
    power_schemes: Mutex<Vec<PowerScheme>>,
    power_values: Mutex<PowerValueMap>,
    bcd: Mutex<HashMap<String, String>>,
    nics: Mutex<Vec<NicAdapter>>,
    nic_props: Mutex<HashMap<(String, String), NicProp>>,
    dns_static: Mutex<HashMap<String, Vec<String>>>,
    mem_compression: AtomicBool,
    nv_drs: Mutex<HashMap<u32, u32>>,
    pub has_nvidia: AtomicBool,
    pub has_amd: AtomicBool,
    pub amd_chill_supported: AtomicBool,
    amd_chill_enabled: AtomicBool,
    pub elevated: AtomicBool,
    pub actions: Mutex<Vec<Action>>,
    pings: Mutex<HashMap<Ipv4Addr, Option<u32>>>,
    gateway_info: Mutex<GatewayInfo>,
    mtu_ok: AtomicBool,
    pub network_fix_runs: Mutex<Vec<bool>>,
    pub processes: Mutex<Vec<ProcInfo>>,
    pub detailed_processes: Mutex<Vec<DetailedProcInfo>>,
    pub scheduled_tasks: Mutex<Vec<ScheduledTaskInfo>>,
    pub services: Mutex<Vec<ServiceInfo>>,
    pub wmi_subscriptions: Mutex<Vec<WmiSubscriptionInfo>>,
    pub high_priority_pids: Mutex<BTreeSet<u32>>,
    pub fail_priority_pids: Mutex<BTreeSet<u32>>,
    pub suspended_pids: Mutex<BTreeSet<u32>>,
    pub timer_resolution: Mutex<Option<u32>>,
    pub avail_memory_mb: AtomicU64,
    pub restore_points: Mutex<Vec<String>>,
    pub fail_restore_point: AtomicBool,
    pub fail_next_set: AtomicBool,
    hardware: RawHardware,
    next_scheme_id: Mutex<u32>,
}

impl MockOsContext {
    pub fn new(hardware: RawHardware) -> Self {
        let has_nvidia = hardware.gpus.iter().any(|g| {
            format!(
                "{} {}",
                g.name.as_deref().unwrap_or(""),
                g.adapter_compatibility.as_deref().unwrap_or("")
            )
            .to_uppercase()
            .contains("NVIDIA")
        });
        let has_amd = hardware.gpus.iter().any(|g| {
            let s = format!(
                "{} {}",
                g.name.as_deref().unwrap_or(""),
                g.adapter_compatibility.as_deref().unwrap_or("")
            )
            .to_uppercase();
            s.contains("AMD") || s.contains("RADEON") || s.contains("ADVANCED MICRO")
        });

        Self {
            regs: Mutex::new(HashMap::new()),
            power_schemes: Mutex::new(vec![
                PowerScheme {
                    guid: "381b4222-f694-41f0-9685-ff5bb260df2e".into(),
                    name: "Balanced".into(),
                    active: true,
                },
                PowerScheme {
                    guid: "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c".into(),
                    name: "High performance".into(),
                    active: false,
                },
                PowerScheme {
                    guid: "e9a42b02-d5df-448d-aa00-03f14749eb61".into(),
                    name: "Ultimate Performance".into(),
                    active: false,
                },
            ]),
            power_values: Mutex::new(HashMap::new()),
            bcd: Mutex::new(HashMap::new()),
            nics: Mutex::new(Vec::new()),
            nic_props: Mutex::new(HashMap::new()),
            dns_static: Mutex::new(HashMap::new()),
            mem_compression: AtomicBool::new(true),
            nv_drs: Mutex::new(HashMap::new()),
            has_nvidia: AtomicBool::new(has_nvidia),
            has_amd: AtomicBool::new(has_amd),
            amd_chill_supported: AtomicBool::new(has_amd),
            amd_chill_enabled: AtomicBool::new(true),
            elevated: AtomicBool::new(true),
            actions: Mutex::new(Vec::new()),
            pings: Mutex::new(HashMap::new()),
            gateway_info: Mutex::new(GatewayInfo {
                ip: Some("192.168.1.1".into()),
                is_wifi: false,
                wifi_signal_pct: None,
                interface_alias: Some("Ethernet".into()),
            }),
            mtu_ok: AtomicBool::new(true),
            network_fix_runs: Mutex::new(Vec::new()),
            processes: Mutex::new(Vec::new()),
            detailed_processes: Mutex::new(Vec::new()),
            scheduled_tasks: Mutex::new(Vec::new()),
            services: Mutex::new(Vec::new()),
            wmi_subscriptions: Mutex::new(Vec::new()),
            high_priority_pids: Mutex::new(BTreeSet::new()),
            fail_priority_pids: Mutex::new(BTreeSet::new()),
            suspended_pids: Mutex::new(BTreeSet::new()),
            timer_resolution: Mutex::new(None),
            avail_memory_mb: AtomicU64::new(8192),
            restore_points: Mutex::new(Vec::new()),
            fail_restore_point: AtomicBool::new(false),
            fail_next_set: AtomicBool::new(false),
            hardware,
            next_scheme_id: Mutex::new(1),
        }
    }

    pub fn with_value(self, key: RegKey, value: RegValue) -> Self {
        self.regs.lock().expect("mock lock poisoned").insert(key, value);
        self
    }

    pub fn value(&self, key: &RegKey) -> Option<RegValue> {
        self.regs.lock().expect("mock lock poisoned").get(key).cloned()
    }

    pub fn regs_snapshot(&self) -> HashMap<RegKey, RegValue> {
        self.regs.lock().expect("mock lock poisoned").clone()
    }

    pub fn with_power_value(
        self,
        scheme: &str,
        sub: &str,
        setting: &str,
        ac: u32,
        dc: u32,
    ) -> Self {
        self.power_values.lock().unwrap().insert(
            (scheme.to_lowercase(), sub.to_lowercase(), setting.to_lowercase()),
            (ac, dc),
        );
        self
    }

    pub fn with_bcd(self, name: &str, val: &str) -> Self {
        self.bcd.lock().unwrap().insert(name.to_lowercase(), val.into());
        self
    }

    pub fn with_nic(self, nic: NicAdapter) -> Self {
        self.nics.lock().unwrap().push(nic);
        self
    }

    pub fn with_nic_prop(self, adapter: &str, keyword: &str, value: &str, max: Option<&str>) -> Self {
        self.nic_props.lock().unwrap().insert(
            (adapter.to_string(), keyword.to_string()),
            NicProp {
                value: value.to_string(),
                max: max.map(str::to_string),
            },
        );
        self
    }

    pub fn with_dns(self, guid: &str, servers: Vec<String>) -> Self {
        self.dns_static.lock().unwrap().insert(guid.to_string(), servers);
        self
    }

    pub fn with_ping(self, ip: Ipv4Addr, ms: Option<u32>) -> Self {
        self.pings.lock().unwrap().insert(ip, ms);
        self
    }

    pub fn with_gateway(self, info: GatewayInfo) -> Self {
        *self.gateway_info.lock().unwrap() = info;
        self
    }

    pub fn with_mtu_ok(self, ok: bool) -> Self {
        self.mtu_ok.store(ok, Ordering::SeqCst);
        self
    }

    pub fn with_detailed_proc(self, proc: DetailedProcInfo) -> Self {
        self.processes.lock().unwrap().push(ProcInfo {
            pid: proc.pid,
            name: proc.name.clone(),
        });
        self.detailed_processes.lock().unwrap().push(proc);
        self
    }

    pub fn with_scheduled_task(self, task: ScheduledTaskInfo) -> Self {
        self.scheduled_tasks.lock().unwrap().push(task);
        self
    }

    pub fn with_service(self, svc: ServiceInfo) -> Self {
        self.regs.lock().unwrap().insert(
            RegKey {
                hive: Hive::Hklm,
                path: format!(r"SYSTEM\CurrentControlSet\Services\{}", svc.name),
                name: "Start".into(),
            },
            RegValue::Dword(svc.start_type),
        );
        self.services.lock().unwrap().push(svc);
        self
    }

    pub fn with_wmi_subscription(self, sub: WmiSubscriptionInfo) -> Self {
        self.wmi_subscriptions.lock().unwrap().push(sub);
        self
    }
}

impl OsContext for MockOsContext {
    fn reg_get(&self, key: &RegKey) -> Result<Option<RegValue>> {
        Ok(self.regs.lock().expect("mock lock poisoned").get(key).cloned())
    }

    fn reg_set(&self, key: &RegKey, value: &RegValue) -> Result<()> {
        if self.fail_next_set.swap(false, Ordering::SeqCst) {
            return Err(CoreError::Command("mock reg_set failure".into()));
        }
        self.regs
            .lock()
            .expect("mock lock poisoned")
            .insert(key.clone(), value.clone());
        Ok(())
    }

    fn reg_delete(&self, key: &RegKey) -> Result<()> {
        self.regs.lock().expect("mock lock poisoned").remove(key);
        Ok(())
    }

    fn reg_subkeys(&self, hive: Hive, path: &str) -> Result<Vec<String>> {
        let prefix = if path.is_empty() {
            String::new()
        } else {
            format!("{}\\", path.trim_end_matches('\\')).to_lowercase()
        };
        let regs = self.regs.lock().expect("mock lock poisoned");
        let mut out = BTreeSet::new();
        for k in regs.keys() {
            if k.hive != hive {
                continue;
            }
            let kp = k.path.to_lowercase();
            if let Some(rest) = kp.strip_prefix(&prefix) {
                if let Some(first) = rest.split('\\').next() {
                    if !first.is_empty() {
                        // Recover original casing from k.path
                        let orig_rest = &k.path[prefix.len()..];
                        let orig_first = orig_rest.split('\\').next().unwrap_or(first);
                        out.insert(orig_first.to_string());
                    }
                }
            }
        }
        Ok(out.into_iter().collect())
    }

    fn reg_values(&self, hive: Hive, path: &str) -> Result<Vec<(String, RegValue)>> {
        let target = path.trim_end_matches('\\').to_lowercase();
        let regs = self.regs.lock().expect("mock lock poisoned");
        let mut out: Vec<(String, RegValue)> = regs
            .iter()
            .filter(|(k, _)| k.hive == hive && k.path.trim_end_matches('\\').to_lowercase() == target)
            .map(|(k, v)| (k.name.clone(), v.clone()))
            .collect();
        out.sort_by(|a, b| a.0.cmp(&b.0));
        Ok(out)
    }

    fn power_schemes(&self) -> Result<Vec<PowerScheme>> {
        Ok(self.power_schemes.lock().unwrap().clone())
    }

    fn power_active(&self) -> Result<String> {
        let schemes = self.power_schemes.lock().unwrap();
        schemes
            .iter()
            .find(|s| s.active)
            .map(|s| s.guid.clone())
            .ok_or_else(|| CoreError::NotFound("no active power scheme".into()))
    }

    fn power_set_active(&self, guid: &str) -> Result<()> {
        let mut schemes = self.power_schemes.lock().unwrap();
        if !schemes.iter().any(|s| s.guid.eq_ignore_ascii_case(guid)) {
            return Err(CoreError::NotFound(format!("power scheme {guid}")));
        }
        for s in schemes.iter_mut() {
            s.active = s.guid.eq_ignore_ascii_case(guid);
        }
        Ok(())
    }

    fn power_duplicate(&self, source: &str, name: &str) -> Result<String> {
        let mut schemes = self.power_schemes.lock().unwrap();
        if !schemes.iter().any(|s| s.guid.eq_ignore_ascii_case(source)) {
            return Err(CoreError::NotFound(format!("source scheme {source}")));
        }
        let mut id = self.next_scheme_id.lock().unwrap();
        let guid = format!("aaaaaaaa-0000-0000-0000-{:012x}", *id);
        *id += 1;

        let src_lower = source.to_lowercase();
        let mut pvals = self.power_values.lock().unwrap();
        let copied: Vec<_> = pvals
            .iter()
            .filter(|((sc, _, _), _)| sc == &src_lower)
            .map(|((_, sub, set), v)| ((guid.clone(), sub.clone(), set.clone()), *v))
            .collect();
        for (k, v) in copied {
            pvals.insert(k, v);
        }

        schemes.push(PowerScheme {
            guid: guid.clone(),
            name: name.to_string(),
            active: false,
        });
        Ok(guid)
    }

    fn power_get(&self, scheme: &str, sub: &str, setting: &str) -> Result<(u32, u32)> {
        let pvals = self.power_values.lock().unwrap();
        Ok(pvals
            .get(&(
                scheme.to_lowercase(),
                sub.to_lowercase(),
                setting.to_lowercase(),
            ))
            .copied()
            .unwrap_or((0, 0)))
    }

    fn power_set(&self, scheme: &str, sub: &str, setting: &str, ac: u32, dc: u32) -> Result<()> {
        self.power_values.lock().unwrap().insert(
            (
                scheme.to_lowercase(),
                sub.to_lowercase(),
                setting.to_lowercase(),
            ),
            (ac, dc),
        );
        Ok(())
    }

    fn bcd_get(&self, name: &str) -> Result<Option<String>> {
        Ok(self.bcd.lock().unwrap().get(&name.to_lowercase()).cloned())
    }

    fn bcd_set(&self, name: &str, value: Option<&str>) -> Result<()> {
        let mut bcd = self.bcd.lock().unwrap();
        match value {
            Some(v) => {
                bcd.insert(name.to_lowercase(), v.to_string());
            }
            None => {
                bcd.remove(&name.to_lowercase());
            }
        }
        Ok(())
    }

    fn nic_adapters(&self) -> Result<Vec<NicAdapter>> {
        Ok(self.nics.lock().unwrap().clone())
    }

    fn nic_get(&self, adapter: &str, keyword: &str) -> Result<Option<NicProp>> {
        Ok(self
            .nic_props
            .lock()
            .unwrap()
            .get(&(adapter.to_string(), keyword.to_string()))
            .cloned())
    }

    fn nic_props(&self, adapter: &str) -> Result<HashMap<String, NicProp>> {
        Ok(self
            .nic_props
            .lock()
            .unwrap()
            .iter()
            .filter(|((a, _), _)| a == adapter)
            .map(|((_, kw), prop)| (kw.clone(), prop.clone()))
            .collect())
    }

    fn nic_set(&self, adapter: &str, keyword: &str, value: &str) -> Result<()> {
        let mut props = self.nic_props.lock().unwrap();
        let entry = props
            .get_mut(&(adapter.to_string(), keyword.to_string()))
            .ok_or_else(|| CoreError::NotFound(format!("nic prop {adapter}:{keyword}")))?;
        entry.value = value.to_string();
        Ok(())
    }

    fn dns_get_static(&self, nic: &NicAdapter) -> Result<Vec<String>> {
        Ok(self
            .dns_static
            .lock()
            .unwrap()
            .get(&nic.guid)
            .cloned()
            .unwrap_or_default())
    }

    fn dns_set(&self, nic: &NicAdapter, servers: &[String]) -> Result<()> {
        let mut dns = self.dns_static.lock().unwrap();
        if servers.is_empty() {
            dns.remove(&nic.guid);
        } else {
            dns.insert(nic.guid.clone(), servers.to_vec());
        }
        Ok(())
    }

    fn mem_compression_get(&self) -> Result<bool> {
        Ok(self.mem_compression.load(Ordering::SeqCst))
    }

    fn mem_compression_set(&self, on: bool) -> Result<()> {
        self.mem_compression.store(on, Ordering::SeqCst);
        Ok(())
    }

    fn nv_drs_get(&self, setting_id: u32) -> Result<Option<u32>> {
        if !self.has_nvidia.load(Ordering::SeqCst) {
            return Err(CoreError::NotFound("no NVIDIA GPU".into()));
        }
        Ok(self.nv_drs.lock().unwrap().get(&setting_id).copied())
    }

    fn nv_drs_set(&self, setting_id: u32, value: Option<u32>) -> Result<()> {
        if !self.has_nvidia.load(Ordering::SeqCst) {
            return Err(CoreError::NotFound("no NVIDIA GPU".into()));
        }
        let mut drs = self.nv_drs.lock().unwrap();
        match value {
            Some(v) => {
                drs.insert(setting_id, v);
            }
            None => {
                drs.remove(&setting_id);
            }
        }
        Ok(())
    }

    fn amd_chill_get(&self) -> Result<Option<bool>> {
        if !self.has_amd.load(Ordering::SeqCst) {
            return Err(CoreError::NotFound("no AMD GPU".into()));
        }
        if !self.amd_chill_supported.load(Ordering::SeqCst) {
            return Ok(None);
        }
        Ok(Some(self.amd_chill_enabled.load(Ordering::SeqCst)))
    }

    fn amd_chill_set(&self, on: bool) -> Result<()> {
        if !self.has_amd.load(Ordering::SeqCst) || !self.amd_chill_supported.load(Ordering::SeqCst) {
            return Err(CoreError::NotFound("no AMD Chill support".into()));
        }
        self.amd_chill_enabled.store(on, Ordering::SeqCst);
        Ok(())
    }

    fn is_elevated(&self) -> bool {
        self.elevated.load(Ordering::SeqCst)
    }

    fn run_action(&self, action: Action) -> Result<String> {
        self.actions.lock().unwrap().push(action);
        Ok(format!("mock action {action:?} ok"))
    }

    fn ping_ms(&self, ip: Ipv4Addr, _timeout_ms: u32) -> Option<u32> {
        self.pings
            .lock()
            .unwrap()
            .get(&ip)
            .copied()
            .unwrap_or(Some(12))
    }

    fn default_gateway(&self) -> Result<GatewayInfo> {
        Ok(self.gateway_info.lock().unwrap().clone())
    }

    fn check_mtu_ok(&self, _ip: Ipv4Addr, _payload_bytes: u16) -> Result<bool> {
        Ok(self.mtu_ok.load(Ordering::SeqCst))
    }

    fn run_network_fix(&self, reset_stack: bool) -> Result<Vec<String>> {
        self.network_fix_runs.lock().unwrap().push(reset_stack);
        let mut steps = vec!["flushdns".into(), "arp_clear".into()];
        if reset_stack {
            steps.push("winsock_reset".into());
            steps.push("tcpip_reset".into());
        }
        Ok(steps)
    }

    fn list_processes(&self) -> Result<Vec<ProcInfo>> {
        Ok(self.processes.lock().unwrap().clone())
    }

    fn list_detailed_processes(&self) -> Result<Vec<DetailedProcInfo>> {
        let detailed = self.detailed_processes.lock().unwrap();
        if !detailed.is_empty() {
            return Ok(detailed.clone());
        }
        Ok(self
            .processes
            .lock()
            .unwrap()
            .iter()
            .map(|p| DetailedProcInfo {
                pid: p.pid,
                parent_pid: 0,
                name: p.name.clone(),
                exe_path: None,
                session_id: 1,
                has_visible_window: false,
                memory_mb: 0,
                cpu_time_ms: 0,
                cpu_pct: 0.0,
                gpu_pct: 0.0,
                net_kbps: 0.0,
                signature: SignatureStatus::Unknown,
                publisher: None,
            })
            .collect())
    }

    fn list_scheduled_tasks(&self) -> Result<Vec<ScheduledTaskInfo>> {
        Ok(self.scheduled_tasks.lock().unwrap().clone())
    }

    fn set_scheduled_task_enabled(&self, path: &str, name: &str, enabled: bool) -> Result<()> {
        let mut tasks = self.scheduled_tasks.lock().unwrap();
        let found = tasks
            .iter_mut()
            .find(|t| t.path.eq_ignore_ascii_case(path) && t.name.eq_ignore_ascii_case(name))
            .ok_or_else(|| CoreError::NotFound(format!("scheduled task {path}{name}")))?;
        found.enabled = enabled;
        Ok(())
    }

    fn list_non_ms_services(&self) -> Result<Vec<ServiceInfo>> {
        let regs = self.regs.lock().unwrap();
        let svcs = self.services.lock().unwrap();
        Ok(svcs
            .iter()
            .filter(|s| !s.is_microsoft)
            .map(|s| {
                let mut cloned = s.clone();
                let k = RegKey {
                    hive: Hive::Hklm,
                    path: format!(r"SYSTEM\CurrentControlSet\Services\{}", s.name),
                    name: "Start".into(),
                };
                if let Some(RegValue::Dword(v)) = regs.get(&k) {
                    cloned.start_type = *v;
                }
                cloned
            })
            .collect())
    }

    fn list_wmi_subscriptions(&self) -> Result<Vec<WmiSubscriptionInfo>> {
        Ok(self.wmi_subscriptions.lock().unwrap().clone())
    }

    fn set_priority_high(&self, pid: u32) -> Result<()> {
        if self.fail_priority_pids.lock().unwrap().contains(&pid) {
            return Err(CoreError::Command("access denied by anti-cheat".into()));
        }
        self.high_priority_pids.lock().unwrap().insert(pid);
        Ok(())
    }

    fn suspend_process(&self, pid: u32) -> Result<()> {
        self.suspended_pids.lock().unwrap().insert(pid);
        Ok(())
    }

    fn resume_process(&self, pid: u32) -> Result<()> {
        self.suspended_pids.lock().unwrap().remove(&pid);
        Ok(())
    }

    fn set_timer_resolution(&self, resolution_100ns: Option<u32>) -> Result<()> {
        *self.timer_resolution.lock().unwrap() = resolution_100ns;
        Ok(())
    }

    fn memory_available_mb(&self) -> u64 {
        self.avail_memory_mb.load(Ordering::SeqCst)
    }

    fn create_restore_point(&self, description: &str) -> Result<()> {
        if self.fail_restore_point.load(Ordering::SeqCst) {
            return Err(CoreError::Command("mock restore point failure".into()));
        }
        self.restore_points
            .lock()
            .expect("mock lock poisoned")
            .push(description.to_string());
        Ok(())
    }

    fn query_hardware(&self) -> Result<RawHardware> {
        Ok(self.hardware.clone())
    }
}
