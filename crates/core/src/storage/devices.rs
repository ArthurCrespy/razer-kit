use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::error::RazerError;
use crate::features::lighting::LightingEffect;

use super::devices_path;

/// Physical key arrangement of a keyboard. It decides which LEDs the custom effect can reach
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyboardLayout {
    #[default]
    Ansi,
    Iso,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceState {
    pub pid: u16,
    pub name: String,
    #[serde(default)]
    pub firmware: Option<String>,
    #[serde(default)]
    pub serial: Option<String>,
    #[serde(default)]
    pub last_lighting: Option<LightingEffect>,
    #[serde(default)]
    pub last_brightness: Option<u8>,
    #[serde(default)]
    pub last_dpi: Option<(u16, u16)>,
    #[serde(default)]
    pub last_poll_rate: Option<u8>,
    #[serde(default)]
    pub keyboard_layout: KeyboardLayout,
    pub connected: bool,
    pub last_seen: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DeviceStore {
    #[serde(flatten)]
    pub devices: HashMap<String, DeviceState>,
}

impl DeviceStore {
    pub fn load() -> Result<Self, RazerError> {
        let path = devices_path()?;
        if !path.exists() {
            return Ok(Self::default());
        }
        let s =
            std::fs::read_to_string(&path).map_err(|e| RazerError::ProfileError(e.to_string()))?;
        serde_json::from_str(&s).map_err(|e| RazerError::ProfileError(e.to_string()))
    }

    pub fn save(&self) -> Result<(), RazerError> {
        let path = devices_path()?;
        let s = serde_json::to_string_pretty(self)
            .map_err(|e| RazerError::ProfileError(e.to_string()))?;
        std::fs::write(&path, s).map_err(|e| RazerError::ProfileError(e.to_string()))
    }

    pub fn get(&self, pid: u16) -> Option<&DeviceState> {
        self.devices.get(&format_pid(pid))
    }

    pub fn upsert(&mut self, state: DeviceState) {
        self.devices.insert(format_pid(state.pid), state);
    }

    /// Returns false when the device has never been seen before
    pub fn remove(&mut self, pid: u16) -> bool {
        self.devices.remove(&format_pid(pid)).is_some()
    }

    pub fn set_connected(&mut self, pid: u16, connected: bool, now_iso: String) {
        if let Some(s) = self.devices.get_mut(&format_pid(pid)) {
            s.connected = connected;
            s.last_seen = now_iso;
        }
    }

    /// Returns false when the device has never been seen before
    pub fn set_keyboard_layout(&mut self, pid: u16, layout: KeyboardLayout) -> bool {
        let Some(s) = self.devices.get_mut(&format_pid(pid)) else {
            return false;
        };
        s.keyboard_layout = layout;
        true
    }
}

fn format_pid(pid: u16) -> String {
    format!("0x{pid:04X}")
}
