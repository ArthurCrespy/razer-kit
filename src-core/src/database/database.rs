use std::collections::HashMap;
use std::sync::Arc;

use serde::Deserialize;

use crate::error::RazerError;

use super::descriptor::DeviceDescriptor;

const DEVICES_JSON: &str = include_str!("devices.json");

pub const RAZER_VENDOR_ID: u16 = 0x1532;

#[derive(Debug, Deserialize)]
struct DevicesFile {
    devices: Vec<DeviceDescriptor>,
}

/// In-memory database of every device known about indexed by PID
/// Descriptors are shared via `Arc` so callers can keep cheap handles next to open HID device
#[derive(Debug, Clone)]
pub struct DeviceDatabase {
    by_pid: HashMap<u16, Arc<DeviceDescriptor>>,
}

impl DeviceDatabase {
    pub fn load() -> Self {
        Self::from_json(DEVICES_JSON).expect("bundled devices.json is valid")
    }

    pub fn from_json(json: &str) -> Result<Self, RazerError> {
        let file: DevicesFile = serde_json::from_str(json)
            .map_err(|e| RazerError::ProfileError(format!("devices.json parse error: {e}")))?;
        let mut by_pid: HashMap<u16, Arc<DeviceDescriptor>> = HashMap::new();
        for descriptor in file.devices {
            let arc = Arc::new(descriptor);
            for pid in &arc.pids {
                by_pid.insert(pid.pid, Arc::clone(&arc));
            }
        }
        Ok(Self { by_pid })
    }

    pub fn lookup(&self, pid: u16) -> Option<&DeviceDescriptor> {
        self.by_pid.get(&pid).map(|a| a.as_ref())
    }

    pub fn lookup_arc(&self, pid: u16) -> Option<Arc<DeviceDescriptor>> {
        self.by_pid.get(&pid).cloned()
    }

    pub fn supported_pids(&self) -> Vec<u16> {
        let mut pids: Vec<u16> = self.by_pid.keys().copied().collect();
        pids.sort_unstable();
        pids
    }

    pub fn is_supported(&self, pid: u16) -> bool {
        self.by_pid.contains_key(&pid)
    }
}

impl Default for DeviceDatabase {
    fn default() -> Self {
        Self::load()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::descriptor::DeviceType;

    #[test]
    fn loads_bundled_json() {
        let db = DeviceDatabase::load();
        assert!(db.supported_pids().len() >= 11);
    }

    #[test]
    fn huntsman_mini_us_jp_resolve() {
        let db = DeviceDatabase::load();
        let us = db.lookup(0x0257).expect("US PID present");
        let jp = db.lookup(0x0269).expect("JP PID present");
        assert_eq!(us.name, "Razer Huntsman Mini");
        assert_eq!(jp.name, "Razer Huntsman Mini");
        assert_eq!(us.device_type, DeviceType::Keyboard);
    }

    #[test]
    fn viper_v3_pro_wireless_delay() {
        let db = DeviceDatabase::load();
        let wired = db.lookup(0x00C0).unwrap();
        let wireless = db.lookup(0x00C1).unwrap();
        assert_eq!(wired.wait_us_for(0x00C0), (600, 800));
        assert_eq!(wireless.wait_us_for(0x00C1), (900, 1000));
    }

    #[test]
    fn blackwidow_v4_pro_requires_driver_mode() {
        let db = DeviceDatabase::load();
        let d = db.lookup(0x028D).unwrap();
        assert!(d.has_quirk("RequiresDriverMode"));
    }

    #[test]
    fn unknown_pid_returns_none() {
        let db = DeviceDatabase::load();
        assert!(db.lookup(0xDEAD).is_none());
    }
}
