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
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    use crate::features::mapping::parse_keycode;
    use crate::features::mapping::KeyCode;

    const FIXTURE: &str = r#"{
        "devices": [
            {
                "name": "Test Keyboard",
                "pids": [
                    { "pid": "0x0001", "variant": "US" },
                    { "pid": "0x0002", "variant": "JP" }
                ],
                "type": "keyboard",
                "connection": "wired",
                "transaction_id": "0x1F",
                "api": "extended",
                "firmware_keys": ["Function"],
                "wait_us": [100, 200],
                "quirks": ["RequiresDriverMode"]
            },
            {
                "name": "Test Mouse",
                "pids": [
                    { "pid": "0x0003", "variant": "Wired" },
                    { "pid": "0x0004", "variant": "Wireless" }
                ],
                "type": "mouse",
                "connection": "dual",
                "transaction_id": "0x1F",
                "api": "extended",
                "wait_us": { "wired": [300, 400], "wireless": [500, 600] }
            }
        ]
    }"#;

    fn fixture() -> DeviceDatabase {
        DeviceDatabase::from_json(FIXTURE).unwrap()
    }

    #[test]
    fn every_pid_of_a_device_resolves_to_it() {
        let db = fixture();
        assert_eq!(db.supported_pids(), [1, 2, 3, 4]);
        assert_eq!(db.lookup(1).unwrap().name, "Test Keyboard");
        assert_eq!(db.lookup(2).unwrap().name, "Test Keyboard");
        assert_eq!(db.lookup(1).unwrap().device_type, DeviceType::Keyboard);
        assert_eq!(db.lookup(3).unwrap().device_type, DeviceType::Mouse);
    }

    #[test]
    fn delay_depends_on_the_connection_of_the_pid() {
        let db = fixture();
        let delay = |pid| db.lookup(pid).unwrap().wait_us_for(pid);
        assert_eq!(delay(1), (100, 200));
        assert_eq!(delay(3), (300, 400));
        assert_eq!(delay(4), (500, 600));
    }

    #[test]
    fn quirks_are_read_and_default_to_none() {
        let db = fixture();
        assert!(db.lookup(1).unwrap().has_quirk("RequiresDriverMode"));
        assert!(!db.lookup(3).unwrap().has_quirk("RequiresDriverMode"));
    }

    #[test]
    fn firmware_keys_are_read_and_default_to_none() {
        let db = fixture();
        let keys = |pid| &db.lookup(pid).unwrap().firmware_keys;
        assert_eq!(*keys(1), [KeyCode("Function".to_string())]);
        assert!(keys(3).is_empty());
    }

    #[cfg(any(target_os = "macos", target_os = "linux"))]
    #[test]
    fn bundled_firmware_keys_are_known_key_codes() {
        let db = DeviceDatabase::load();
        for pid in db.supported_pids() {
            let device = db.lookup(pid).unwrap();
            for key in &device.firmware_keys {
                assert!(parse_keycode(&key.0).is_some(), "{}: {key:?}", device.name);
            }
        }
    }

    #[test]
    fn unknown_pid_is_not_supported() {
        let db = fixture();
        assert!(db.lookup(0xDEAD).is_none());
        assert!(!db.is_supported(0xDEAD));
    }

    #[test]
    fn invalid_json_is_an_error() {
        assert!(DeviceDatabase::from_json(r#"{"devices":[{"name":"No PID"}]}"#).is_err());
    }

    #[test]
    fn bundled_devices_never_share_a_pid() {
        let file: DevicesFile = serde_json::from_str(DEVICES_JSON).unwrap();
        let declared: usize = file.devices.iter().map(|d| d.pids.len()).sum();
        assert!(declared > 0);
        assert_eq!(DeviceDatabase::load().supported_pids().len(), declared);
    }

    #[test]
    fn bundled_devices_have_ordered_delays() {
        let db = DeviceDatabase::load();
        for pid in db.supported_pids() {
            let device = db.lookup(pid).unwrap();
            let (min, max) = device.wait_us_for(pid);
            assert!(min <= max, "{} 0x{pid:04X}: {min} > {max}", device.name);
        }
    }
}
