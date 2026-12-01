use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use crate::hardware::RawHardware;
use crate::os::{OsContext, RegKey, RegValue};
use crate::{CoreError, Result};

pub struct MockOsContext {
    regs: Mutex<HashMap<RegKey, RegValue>>,
    pub restore_points: Mutex<Vec<String>>,
    pub fail_restore_point: AtomicBool,
    pub fail_next_set: AtomicBool,
    hardware: RawHardware,
}

impl MockOsContext {
    pub fn new(hardware: RawHardware) -> Self {
        Self {
            regs: Mutex::new(HashMap::new()),
            restore_points: Mutex::new(Vec::new()),
            fail_restore_point: AtomicBool::new(false),
            fail_next_set: AtomicBool::new(false),
            hardware,
        }
    }

    pub fn with_value(self, key: RegKey, value: RegValue) -> Self {
        self.regs.lock().expect("mock lock poisoned").insert(key, value);
        self
    }

    pub fn value(&self, key: &RegKey) -> Option<RegValue> {
        self.regs.lock().expect("mock lock poisoned").get(key).cloned()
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
