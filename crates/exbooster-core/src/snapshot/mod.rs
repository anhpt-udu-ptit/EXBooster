use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::fsutil::write_atomic;
use crate::os::{NicAdapter, OsContext, RegKey, RegValue};
use crate::{CoreError, Result};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Change {
    Registry {
        key: RegKey,
        original: Option<RegValue>,
    },
    PowerActive {
        original: String,
    },
    PowerValue {
        scheme: String,
        sub: String,
        setting: String,
        original_ac: u32,
        original_dc: u32,
    },
    Bcd {
        name: String,
        original: Option<String>,
    },
    Nic {
        adapter: String,
        keyword: String,
        original: String,
    },
    Dns {
        adapter: NicAdapter,
        original: Vec<String>,
    },
    MemCompression {
        original: bool,
    },
    NvDrs {
        setting_id: u32,
        original: Option<u32>,
    },
    AmdChill {
        original: bool,
    },
    ScheduledTask {
        path: String,
        name: String,
        original_enabled: bool,
    },
}

impl Change {
    fn same_target(&self, other: &Self) -> bool {
        match (self, other) {
            (Change::Registry { key: a, .. }, Change::Registry { key: b, .. }) => a == b,
            (Change::PowerActive { .. }, Change::PowerActive { .. }) => true,
            (
                Change::PowerValue {
                    scheme: s1,
                    sub: u1,
                    setting: t1,
                    ..
                },
                Change::PowerValue {
                    scheme: s2,
                    sub: u2,
                    setting: t2,
                    ..
                },
            ) => {
                s1.eq_ignore_ascii_case(s2)
                    && u1.eq_ignore_ascii_case(u2)
                    && t1.eq_ignore_ascii_case(t2)
            }
            (Change::Bcd { name: a, .. }, Change::Bcd { name: b, .. }) => {
                a.eq_ignore_ascii_case(b)
            }
            (
                Change::Nic {
                    adapter: a1,
                    keyword: k1,
                    ..
                },
                Change::Nic {
                    adapter: a2,
                    keyword: k2,
                    ..
                },
            ) => a1 == a2 && k1 == k2,
            (Change::Dns { adapter: a1, .. }, Change::Dns { adapter: a2, .. }) => {
                a1.guid == a2.guid
            }
            (Change::MemCompression { .. }, Change::MemCompression { .. }) => true,
            (Change::NvDrs { setting_id: a, .. }, Change::NvDrs { setting_id: b, .. }) => a == b,
            (Change::AmdChill { .. }, Change::AmdChill { .. }) => true,
            (
                Change::ScheduledTask {
                    path: p1,
                    name: n1,
                    ..
                },
                Change::ScheduledTask {
                    path: p2,
                    name: n2,
                    ..
                },
            ) => p1.eq_ignore_ascii_case(p2) && n1.eq_ignore_ascii_case(n2),
            _ => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotEntry {
    pub tweak_id: String,
    pub change: Change,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub id: String,
    pub label: String,
    pub created_at_unix: u64,
    pub restore_point_created: bool,
    pub entries: Vec<SnapshotEntry>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreReport {
    pub restored: usize,
    pub failed: Vec<String>,
}

pub fn default_dir() -> PathBuf {
    std::env::var_os("ProgramData")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"))
        .join("EXBooster")
        .join("snapshots")
}

pub struct SnapshotStore {
    dir: PathBuf,
}

fn is_valid_session_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

impl SnapshotStore {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn session_path(&self, id: &str) -> Result<PathBuf> {
        if !is_valid_session_id(id) {
            return Err(CoreError::NotFound(format!("session {id}")));
        }
        Ok(self.dir.join(format!("{id}.json")))
    }

    fn persist(&self, session: &Session) -> Result<()> {
        let target = self.session_path(&session.id)?;
        let bytes = serde_json::to_vec_pretty(session)?;
        write_atomic(&target, &bytes)
    }

    fn remove_session_file(&self, id: &str) -> Result<()> {
        match fs::remove_file(self.session_path(id)?) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(CoreError::Io(e)),
        }
    }

    pub fn discard_if_empty(&self, session: &Session) -> Result<()> {
        if session.entries.is_empty() {
            self.remove_session_file(&session.id)?;
        }
        Ok(())
    }

    fn revert_change(os: &dyn OsContext, change: &Change) -> Result<()> {
        match change {
            Change::Registry { key, original } => match original {
                Some(val) => os.reg_set(key, val),
                None => os.reg_delete(key),
            },
            Change::PowerActive { original } => os.power_set_active(original),
            Change::PowerValue {
                scheme,
                sub,
                setting,
                original_ac,
                original_dc,
            } => os.power_set(scheme, sub, setting, *original_ac, *original_dc),
            Change::Bcd { name, original } => os.bcd_set(name, original.as_deref()),
            Change::Nic {
                adapter,
                keyword,
                original,
            } => os.nic_set(adapter, keyword, original),
            Change::Dns { adapter, original } => os.dns_set(adapter, original),
            Change::MemCompression { original } => os.mem_compression_set(*original),
            Change::NvDrs {
                setting_id,
                original,
            } => os.nv_drs_set(*setting_id, *original),
            Change::AmdChill { original } => os.amd_chill_set(*original),
            Change::ScheduledTask {
                path,
                name,
                original_enabled,
            } => os.set_scheduled_task_enabled(path, name, *original_enabled),
        }
    }

    fn record_and_apply(
        &self,
        session: &mut Session,
        tweak_id: &str,
        probe: Change,
        capture: impl FnOnce() -> Result<Change>,
        apply: impl FnOnce() -> Result<()>,
    ) -> Result<()> {
        let already = session.entries.iter().any(|e| e.change.same_target(&probe));
        if !already {
            let change = capture()?;
            session.entries.push(SnapshotEntry {
                tweak_id: tweak_id.to_string(),
                change,
            });
            // Persist before mutating the OS so crashes never lose the baseline.
            self.persist(session)?;
        }
        apply()
    }

    pub fn begin(&self, os: &dyn OsContext, label: &str) -> Result<Session> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        let mut id_num = now.as_millis() as u64;
        while self
            .session_path(&id_num.to_string())
            .map(|p| p.exists())
            .unwrap_or(false)
        {
            id_num += 1;
        }

        let restore_point_created = os.create_restore_point(label).is_ok();
        let session = Session {
            id: id_num.to_string(),
            label: label.to_string(),
            created_at_unix: now.as_secs(),
            restore_point_created,
            entries: Vec::new(),
        };
        self.persist(&session)?;
        Ok(session)
    }

    pub fn record_and_set(
        &self,
        os: &dyn OsContext,
        session: &mut Session,
        tweak_id: &str,
        key: &RegKey,
        value: &RegValue,
    ) -> Result<()> {
        let probe = Change::Registry {
            key: key.clone(),
            original: None,
        };
        self.record_and_apply(
            session,
            tweak_id,
            probe,
            || {
                let original = os.reg_get(key)?;
                Ok(Change::Registry {
                    key: key.clone(),
                    original,
                })
            },
            || os.reg_set(key, value),
        )
    }

    pub fn record_and_delete(
        &self,
        os: &dyn OsContext,
        session: &mut Session,
        tweak_id: &str,
        key: &RegKey,
    ) -> Result<()> {
        let probe = Change::Registry {
            key: key.clone(),
            original: None,
        };
        self.record_and_apply(
            session,
            tweak_id,
            probe,
            || {
                let original = os.reg_get(key)?;
                Ok(Change::Registry {
                    key: key.clone(),
                    original,
                })
            },
            || os.reg_delete(key),
        )
    }

    pub fn record_power_active(
        &self,
        os: &dyn OsContext,
        session: &mut Session,
        tweak_id: &str,
        guid: &str,
    ) -> Result<()> {
        let probe = Change::PowerActive {
            original: String::new(),
        };
        self.record_and_apply(
            session,
            tweak_id,
            probe,
            || {
                Ok(Change::PowerActive {
                    original: os.power_active()?,
                })
            },
            || os.power_set_active(guid),
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn record_power_value(
        &self,
        os: &dyn OsContext,
        session: &mut Session,
        tweak_id: &str,
        scheme: &str,
        sub: &str,
        setting: &str,
        ac: u32,
        dc: u32,
    ) -> Result<()> {
        let probe = Change::PowerValue {
            scheme: scheme.to_string(),
            sub: sub.to_string(),
            setting: setting.to_string(),
            original_ac: 0,
            original_dc: 0,
        };
        self.record_and_apply(
            session,
            tweak_id,
            probe,
            || {
                let (original_ac, original_dc) = os.power_get(scheme, sub, setting)?;
                Ok(Change::PowerValue {
                    scheme: scheme.to_string(),
                    sub: sub.to_string(),
                    setting: setting.to_string(),
                    original_ac,
                    original_dc,
                })
            },
            || os.power_set(scheme, sub, setting, ac, dc),
        )
    }

    pub fn record_bcd(
        &self,
        os: &dyn OsContext,
        session: &mut Session,
        tweak_id: &str,
        name: &str,
        value: Option<&str>,
    ) -> Result<()> {
        let probe = Change::Bcd {
            name: name.to_string(),
            original: None,
        };
        self.record_and_apply(
            session,
            tweak_id,
            probe,
            || {
                Ok(Change::Bcd {
                    name: name.to_string(),
                    original: os.bcd_get(name)?,
                })
            },
            || os.bcd_set(name, value),
        )
    }

    pub fn record_nic(
        &self,
        os: &dyn OsContext,
        session: &mut Session,
        tweak_id: &str,
        adapter: &str,
        keyword: &str,
        value: &str,
    ) -> Result<()> {
        let probe = Change::Nic {
            adapter: adapter.to_string(),
            keyword: keyword.to_string(),
            original: String::new(),
        };
        self.record_and_apply(
            session,
            tweak_id,
            probe,
            || {
                let cur = os.nic_get(adapter, keyword)?.ok_or_else(|| {
                    CoreError::NotFound(format!("NIC property {adapter}:{keyword}"))
                })?;
                Ok(Change::Nic {
                    adapter: adapter.to_string(),
                    keyword: keyword.to_string(),
                    original: cur.value,
                })
            },
            || os.nic_set(adapter, keyword, value),
        )
    }

    pub fn record_dns(
        &self,
        os: &dyn OsContext,
        session: &mut Session,
        tweak_id: &str,
        nic: &NicAdapter,
        servers: &[String],
    ) -> Result<()> {
        let probe = Change::Dns {
            adapter: nic.clone(),
            original: Vec::new(),
        };
        self.record_and_apply(
            session,
            tweak_id,
            probe,
            || {
                Ok(Change::Dns {
                    adapter: nic.clone(),
                    original: os.dns_get_static(nic)?,
                })
            },
            || os.dns_set(nic, servers),
        )
    }

    pub fn record_mem_compression(
        &self,
        os: &dyn OsContext,
        session: &mut Session,
        tweak_id: &str,
        on: bool,
    ) -> Result<()> {
        let probe = Change::MemCompression { original: true };
        self.record_and_apply(
            session,
            tweak_id,
            probe,
            || {
                Ok(Change::MemCompression {
                    original: os.mem_compression_get()?,
                })
            },
            || os.mem_compression_set(on),
        )
    }

    pub fn record_nv_drs(
        &self,
        os: &dyn OsContext,
        session: &mut Session,
        tweak_id: &str,
        setting_id: u32,
        value: Option<u32>,
    ) -> Result<()> {
        let probe = Change::NvDrs {
            setting_id,
            original: None,
        };
        self.record_and_apply(
            session,
            tweak_id,
            probe,
            || {
                Ok(Change::NvDrs {
                    setting_id,
                    original: os.nv_drs_get(setting_id)?,
                })
            },
            || os.nv_drs_set(setting_id, value),
        )
    }

    pub fn record_amd_chill(
        &self,
        os: &dyn OsContext,
        session: &mut Session,
        tweak_id: &str,
        on: bool,
    ) -> Result<()> {
        let probe = Change::AmdChill { original: false };
        self.record_and_apply(
            session,
            tweak_id,
            probe,
            || {
                let cur = os
                    .amd_chill_get()?
                    .ok_or_else(|| CoreError::NotFound("AMD Chill unsupported".into()))?;
                Ok(Change::AmdChill { original: cur })
            },
            || os.amd_chill_set(on),
        )
    }

    pub fn record_scheduled_task(
        &self,
        os: &dyn OsContext,
        session: &mut Session,
        tweak_id: &str,
        path: &str,
        name: &str,
        enabled: bool,
    ) -> Result<()> {
        let probe = Change::ScheduledTask {
            path: path.to_string(),
            name: name.to_string(),
            original_enabled: !enabled,
        };
        self.record_and_apply(
            session,
            tweak_id,
            probe,
            || {
                let tasks = os.list_scheduled_tasks()?;
                let cur = tasks
                    .iter()
                    .find(|t| t.path.eq_ignore_ascii_case(path) && t.name.eq_ignore_ascii_case(name))
                    .ok_or_else(|| CoreError::NotFound(format!("scheduled task {path}{name}")))?;
                Ok(Change::ScheduledTask {
                    path: cur.path.clone(),
                    name: cur.name.clone(),
                    original_enabled: cur.enabled,
                })
            },
            || os.set_scheduled_task_enabled(path, name, enabled),
        )
    }

    pub fn list(&self) -> Result<Vec<Session>> {
        if !self.dir.exists() {
            return Ok(Vec::new());
        }
        let mut sessions = Vec::new();
        for entry in fs::read_dir(&self.dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            let bytes = match fs::read(&path) {
                Ok(b) => b,
                Err(e) => {
                    eprintln!("exbooster: skipping unreadable snapshot {}: {e}", path.display());
                    continue;
                }
            };
            let session: Session = match serde_json::from_slice(&bytes) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("exbooster: skipping corrupted snapshot {}: {e}", path.display());
                    continue;
                }
            };
            sessions.push(session);
        }
        sessions.sort_by(|a, b| {
            b.created_at_unix
                .cmp(&a.created_at_unix)
                .then_with(|| {
                    let a_id = a.id.parse::<u64>().unwrap_or(0);
                    let b_id = b.id.parse::<u64>().unwrap_or(0);
                    b_id.cmp(&a_id)
                })
                .then_with(|| b.id.cmp(&a.id))
        });
        Ok(sessions)
    }

    pub fn restore_session(&self, os: &dyn OsContext, id: &str) -> Result<RestoreReport> {
        let path = self.session_path(id)?;
        let bytes = match fs::read(&path) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Err(CoreError::NotFound(format!("session {id}")));
            }
            Err(e) => return Err(CoreError::Io(e)),
        };
        let mut session: Session = serde_json::from_slice(&bytes)?;

        let mut report = RestoreReport::default();
        let mut failed_entries = Vec::new();

        for entry in session.entries.iter().rev() {
            match Self::revert_change(os, &entry.change) {
                Ok(()) => report.restored += 1,
                Err(e) => {
                    report.failed.push(format!("{}: {e}", entry.tweak_id));
                    failed_entries.push(entry.clone());
                }
            }
        }

        if failed_entries.is_empty() {
            self.remove_session_file(id)?;
        } else {
            failed_entries.reverse();
            session.entries = failed_entries;
            self.persist(&session)?;
        }

        Ok(report)
    }

    pub fn restore_tweak(&self, os: &dyn OsContext, tweak_id: &str) -> Result<RestoreReport> {
        let mut report = RestoreReport::default();
        for mut session in self.list()? {
            if !session.entries.iter().any(|e| e.tweak_id == tweak_id) {
                continue;
            }

            let mut keep_flags = vec![true; session.entries.len()];
            for (idx, entry) in session.entries.iter().enumerate().rev() {
                if entry.tweak_id != tweak_id {
                    continue;
                }
                match Self::revert_change(os, &entry.change) {
                    Ok(()) => {
                        report.restored += 1;
                        keep_flags[idx] = false;
                    }
                    Err(e) => {
                        report.failed.push(format!("{}: {e}", entry.tweak_id));
                    }
                }
            }

            let remaining: Vec<SnapshotEntry> = session
                .entries
                .into_iter()
                .zip(keep_flags)
                .filter_map(|(entry, keep)| if keep { Some(entry) } else { None })
                .collect();

            if remaining.is_empty() {
                self.remove_session_file(&session.id)?;
            } else {
                session.entries = remaining;
                self.persist(&session)?;
            }
        }
        Ok(report)
    }

    pub fn restore_all(&self, os: &dyn OsContext) -> Result<RestoreReport> {
        let mut total = RestoreReport::default();
        for session in self.list()? {
            let r = self.restore_session(os, &session.id)?;
            total.restored += r.restored;
            total.failed.extend(r.failed);
        }
        Ok(total)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;
    use crate::hardware::{RawGpu, RawHardware};
    use crate::os::mock::MockOsContext;
    use crate::os::Hive;

    static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let n = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "exb-test-{}-{}-{}",
                std::process::id(),
                name,
                n
            ));
            let _ = fs::remove_dir_all(&dir);
            Self(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn key(name: &str) -> RegKey {
        RegKey {
            hive: Hive::Hkcu,
            path: r"Software\EXBooster\Mock".into(),
            name: name.into(),
        }
    }

    #[test]
    fn apply_then_restore_session_restores_original_and_removes_file() {
        let tmp = TempDir::new("restore-session");
        let k = key("Priority");
        let os = MockOsContext::new(RawHardware::default()).with_value(k.clone(), RegValue::Dword(2));
        let store = SnapshotStore::new(tmp.0.clone());

        let mut session = store.begin(&os, "Smart Boost").unwrap();
        assert!(session.restore_point_created);
        store
            .record_and_set(&os, &mut session, "cpu_priority", &k, &RegValue::Dword(6))
            .unwrap();
        assert_eq!(os.value(&k), Some(RegValue::Dword(6)));

        let report = store.restore_session(&os, &session.id).unwrap();
        assert_eq!(report.restored, 1);
        assert!(report.failed.is_empty());
        assert_eq!(os.value(&k), Some(RegValue::Dword(2)));
        assert!(store.list().unwrap().is_empty());
    }

    #[test]
    fn missing_original_value_is_deleted_on_restore() {
        let tmp = TempDir::new("missing-original");
        let k = key("NewFlag");
        let os = MockOsContext::new(RawHardware::default());
        let store = SnapshotStore::new(tmp.0.clone());

        let mut session = store.begin(&os, "Session").unwrap();
        store
            .record_and_set(&os, &mut session, "t1", &k, &RegValue::Dword(1))
            .unwrap();
        assert_eq!(os.value(&k), Some(RegValue::Dword(1)));

        store.restore_session(&os, &session.id).unwrap();
        assert_eq!(os.value(&k), None);
    }

    #[test]
    fn writing_same_key_twice_in_session_keeps_first_original() {
        let tmp = TempDir::new("same-key-twice");
        let k = key("Latency");
        let os =
            MockOsContext::new(RawHardware::default()).with_value(k.clone(), RegValue::Dword(10));
        let store = SnapshotStore::new(tmp.0.clone());

        let mut session = store.begin(&os, "Session").unwrap();
        store
            .record_and_set(&os, &mut session, "t1", &k, &RegValue::Dword(20))
            .unwrap();
        store
            .record_and_set(&os, &mut session, "t1", &k, &RegValue::Dword(30))
            .unwrap();
        assert_eq!(session.entries.len(), 1);

        store.restore_session(&os, &session.id).unwrap();
        assert_eq!(os.value(&k), Some(RegValue::Dword(10)));
    }

    #[test]
    fn two_sessions_modifying_same_key_restore_all_returns_to_baseline() {
        let tmp = TempDir::new("two-sessions");
        let k = key("Mode");
        let os =
            MockOsContext::new(RawHardware::default()).with_value(k.clone(), RegValue::Dword(1));
        let store = SnapshotStore::new(tmp.0.clone());

        let mut s1 = store.begin(&os, "S1").unwrap();
        store
            .record_and_set(&os, &mut s1, "t1", &k, &RegValue::Dword(2))
            .unwrap();

        let mut s2 = store.begin(&os, "S2").unwrap();
        store
            .record_and_set(&os, &mut s2, "t2", &k, &RegValue::Dword(3))
            .unwrap();

        let report = store.restore_all(&os).unwrap();
        assert_eq!(report.restored, 2);
        assert!(report.failed.is_empty());
        assert_eq!(os.value(&k), Some(RegValue::Dword(1)));
        assert!(store.list().unwrap().is_empty());
    }

    #[test]
    fn restore_tweak_only_reverts_target_tweak() {
        let tmp = TempDir::new("restore-tweak");
        let ka = key("KeyA");
        let kb = key("KeyB");
        let os = MockOsContext::new(RawHardware::default())
            .with_value(ka.clone(), RegValue::Dword(1))
            .with_value(kb.clone(), RegValue::Sz("orig".into()));
        let store = SnapshotStore::new(tmp.0.clone());

        let mut session = store.begin(&os, "Mixed").unwrap();
        store
            .record_and_set(&os, &mut session, "tweak_a", &ka, &RegValue::Dword(9))
            .unwrap();
        store
            .record_and_set(&os, &mut session, "tweak_b", &kb, &RegValue::Sz("new".into()))
            .unwrap();

        let report = store.restore_tweak(&os, "tweak_a").unwrap();
        assert_eq!(report.restored, 1);
        assert_eq!(os.value(&ka), Some(RegValue::Dword(1)));
        assert_eq!(os.value(&kb), Some(RegValue::Sz("new".into())));

        let remaining = store.list().unwrap();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].entries.len(), 1);
        assert_eq!(remaining[0].entries[0].tweak_id, "tweak_b");
    }

    #[test]
    fn fail_next_set_still_persists_entry_and_allows_restore() {
        let tmp = TempDir::new("fail-next-set");
        let k = key("Guarded");
        let os =
            MockOsContext::new(RawHardware::default()).with_value(k.clone(), RegValue::Dword(42));
        let store1 = SnapshotStore::new(tmp.0.clone());

        let mut session = store1.begin(&os, "FailTest").unwrap();
        os.fail_next_set.store(true, Ordering::SeqCst);
        let err = store1
            .record_and_set(&os, &mut session, "t1", &k, &RegValue::Dword(99))
            .unwrap_err();
        assert!(matches!(err, CoreError::Command(_)));

        let store2 = SnapshotStore::new(tmp.0.clone());
        let listed = store2.list().unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].entries.len(), 1);

        let report = store2.restore_session(&os, &listed[0].id).unwrap();
        assert_eq!(report.restored, 1);
        assert_eq!(os.value(&k), Some(RegValue::Dword(42)));
    }

    #[test]
    fn restore_point_failure_does_not_block_session() {
        let tmp = TempDir::new("rp-failure");
        let os = MockOsContext::new(RawHardware::default());
        let store = SnapshotStore::new(tmp.0.clone());

        let ok_session = store.begin(&os, "First").unwrap();
        assert!(ok_session.restore_point_created);
        assert_eq!(os.restore_points.lock().unwrap().len(), 1);

        os.fail_restore_point.store(true, Ordering::SeqCst);
        let fallback_session = store.begin(&os, "Second").unwrap();
        assert!(!fallback_session.restore_point_created);
        assert_eq!(os.restore_points.lock().unwrap().len(), 1);
    }

    #[test]
    fn list_on_missing_dir_returns_empty() {
        let tmp = TempDir::new("missing-dir");
        let store = SnapshotStore::new(tmp.0.clone());
        assert!(store.list().unwrap().is_empty());
    }

    #[test]
    fn milestone1_json_still_deserializes_and_restores() {
        let tmp = TempDir::new("m1-compat");
        fs::create_dir_all(&tmp.0).unwrap();
        let m1_json = r#"{
          "id": "1700000000000",
          "label": "M1",
          "createdAtUnix": 1700000000,
          "restorePointCreated": true,
          "entries": [
            {
              "tweakId": "legacy",
              "change": {
                "kind": "registry",
                "key": { "hive": "Hkcu", "path": "Software\\EXBooster\\Mock", "name": "Old" },
                "original": { "type": "Dword", "data": 7 }
              }
            }
          ]
        }"#;
        fs::write(tmp.0.join("1700000000000.json"), m1_json).unwrap();

        let os = MockOsContext::new(RawHardware::default());
        let store = SnapshotStore::new(tmp.0.clone());
        let report = store.restore_session(&os, "1700000000000").unwrap();
        assert_eq!(report.restored, 1);
        assert_eq!(
            os.value(&RegKey {
                hive: Hive::Hkcu,
                path: r"Software\EXBooster\Mock".into(),
                name: "Old".into(),
            }),
            Some(RegValue::Dword(7))
        );
    }

    #[test]
    fn all_change_variants_roundtrip() {
        let tmp = TempDir::new("all-variants");
        let nic = NicAdapter {
            name: "Ethernet".into(),
            if_index: 5,
            guid: "{11111111-2222-3333-4444-555555555555}".into(),
            up: true,
        };
        let hw = RawHardware {
            gpus: vec![
                RawGpu {
                    name: Some("NVIDIA GeForce RTX 4070".into()),
                    adapter_compatibility: None,
                },
                RawGpu {
                    name: Some("AMD Radeon RX 7800 XT".into()),
                    adapter_compatibility: None,
                },
            ],
            ..Default::default()
        };
        let os = MockOsContext::new(hw)
            .with_power_value(
                "381b4222-f694-41f0-9685-ff5bb260df2e",
                "sub",
                "set",
                50,
                50,
            )
            .with_bcd("disabledynamictick", "no")
            .with_nic(nic.clone())
            .with_nic_prop("Ethernet", "*EEE", "1", None)
            .with_dns(&nic.guid, vec!["9.9.9.9".into()])
            .with_scheduled_task(crate::os::ScheduledTaskInfo {
                path: r"\Vendor\".into(),
                name: "Updater".into(),
                command: r"C:\Vendor\upd.exe".into(),
                enabled: true,
                author: Some("Vendor".into()),
            });
        let store = SnapshotStore::new(tmp.0.clone());

        let mut session = store.begin(&os, "AllVariants").unwrap();
        store
            .record_power_active(
                &os,
                &mut session,
                "t1",
                "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c",
            )
            .unwrap();
        store
            .record_power_value(
                &os,
                &mut session,
                "t2",
                "381b4222-f694-41f0-9685-ff5bb260df2e",
                "sub",
                "set",
                100,
                100,
            )
            .unwrap();
        store
            .record_bcd(&os, &mut session, "t3", "disabledynamictick", Some("yes"))
            .unwrap();
        store
            .record_nic(&os, &mut session, "t4", "Ethernet", "*EEE", "0")
            .unwrap();
        store
            .record_dns(&os, &mut session, "t5", &nic, &["1.1.1.1".into()])
            .unwrap();
        store
            .record_mem_compression(&os, &mut session, "t6", false)
            .unwrap();
        store
            .record_nv_drs(&os, &mut session, "t7", 0x1057EB71, Some(1))
            .unwrap();
        store
            .record_amd_chill(&os, &mut session, "t8", false)
            .unwrap();
        store
            .record_scheduled_task(&os, &mut session, "t9", r"\Vendor\", "Updater", false)
            .unwrap();

        let report = store.restore_session(&os, &session.id).unwrap();
        assert_eq!(report.restored, 9);
        assert!(report.failed.is_empty());
        assert_eq!(
            os.power_active().unwrap(),
            "381b4222-f694-41f0-9685-ff5bb260df2e"
        );
        assert_eq!(
            os.power_get("381b4222-f694-41f0-9685-ff5bb260df2e", "sub", "set")
                .unwrap(),
            (50, 50)
        );
        assert_eq!(
            os.bcd_get("disabledynamictick").unwrap(),
            Some("no".into())
        );
        assert_eq!(os.nic_get("Ethernet", "*EEE").unwrap().unwrap().value, "1");
        assert_eq!(os.dns_get_static(&nic).unwrap(), vec!["9.9.9.9"]);
        assert!(os.mem_compression_get().unwrap());
        assert_eq!(os.nv_drs_get(0x1057EB71).unwrap(), None);
        assert_eq!(os.amd_chill_get().unwrap(), Some(true));
        assert!(os.list_scheduled_tasks().unwrap()[0].enabled);
    }

    #[test]
    fn restore_session_rejects_path_traversal_id() {
        let tmp = TempDir::new("traversal");
        let outside = tmp.0.with_file_name("outside.json");
        fs::write(&outside, b"{}").unwrap();
        let os = MockOsContext::new(RawHardware::default());
        let store = SnapshotStore::new(tmp.0.clone());

        assert!(matches!(
            store.restore_session(&os, "../outside"),
            Err(CoreError::NotFound(_))
        ));
        assert!(matches!(
            store.restore_session(&os, r"..\outside"),
            Err(CoreError::NotFound(_))
        ));
        assert!(matches!(
            store.restore_session(&os, ""),
            Err(CoreError::NotFound(_))
        ));
        assert!(outside.exists());
        let _ = fs::remove_file(&outside);
    }

    #[test]
    fn list_skips_corrupted_json_and_keeps_valid_sessions() {
        let tmp = TempDir::new("corrupt-list");
        let os = MockOsContext::new(RawHardware::default());
        let store = SnapshotStore::new(tmp.0.clone());
        let key = RegKey {
            hive: Hive::Hkcu,
            path: r"Software\EXBooster\Test".into(),
            name: "V".into(),
        };
        let mut s1 = store.begin(&os, "Valid").unwrap();
        store
            .record_and_set(&os, &mut s1, "t1", &key, &RegValue::Dword(5))
            .unwrap();
        fs::write(tmp.0.join("9999999999999.json"), b"{corrupted").unwrap();

        let listed = store.list().unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].id, s1.id);

        let rep = store.restore_all(&os).unwrap();
        assert_eq!(rep.restored, 1);
        assert_eq!(os.value(&key), None);
    }
}
