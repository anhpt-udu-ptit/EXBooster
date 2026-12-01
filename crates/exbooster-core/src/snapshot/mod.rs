use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::os::{OsContext, RegKey, RegValue};
use crate::{CoreError, Result};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Change {
    Registry {
        key: RegKey,
        original: Option<RegValue>,
    },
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

impl SnapshotStore {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn session_path(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{id}.json"))
    }

    fn persist(&self, session: &Session) -> Result<()> {
        fs::create_dir_all(&self.dir)?;
        let target = self.session_path(&session.id);
        let tmp = self.dir.join(format!("{}.json.tmp", session.id));
        let bytes = serde_json::to_vec_pretty(session)?;
        {
            let mut file = File::create(&tmp)?;
            file.write_all(&bytes)?;
            file.sync_all()?;
        }
        fs::rename(&tmp, &target)?;
        Ok(())
    }

    fn remove_session_file(&self, id: &str) -> Result<()> {
        match fs::remove_file(self.session_path(id)) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(CoreError::Io(e)),
        }
    }

    fn revert_change(os: &dyn OsContext, change: &Change) -> Result<()> {
        match change {
            Change::Registry { key, original } => match original {
                Some(val) => os.reg_set(key, val),
                None => os.reg_delete(key),
            },
        }
    }

    pub fn begin(&self, os: &dyn OsContext, label: &str) -> Result<Session> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        let mut id_num = now.as_millis() as u64;
        while self.session_path(&id_num.to_string()).exists() {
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
        let already_recorded = session.entries.iter().any(|e| match &e.change {
            Change::Registry { key: k, .. } => k == key,
        });

        if !already_recorded {
            let original = os.reg_get(key)?;
            session.entries.push(SnapshotEntry {
                tweak_id: tweak_id.to_string(),
                change: Change::Registry {
                    key: key.clone(),
                    original,
                },
            });
            // Persist before mutating the OS so crashes never lose the baseline.
            self.persist(session)?;
        }

        os.reg_set(key, value)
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
            let bytes = fs::read(&path)?;
            let session: Session = serde_json::from_slice(&bytes)?;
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
        let path = self.session_path(id);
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
    use crate::hardware::RawHardware;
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
}
