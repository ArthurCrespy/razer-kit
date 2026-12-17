use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::features::lighting::{KeyColor, LightingEffect, DEFAULT_SPEED};
use crate::features::macros::Macro;
use crate::features::mapping::{KeyCode, KeyMapping};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Profile {
    pub id: Uuid,
    pub name: String,
    pub created_at: String,
    pub updated_at: String,
    #[serde(default)]
    pub devices: HashMap<u16, DeviceProfile>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceProfile {
    pub pid: u16,
    pub lighting: LightingEffect,
    #[serde(default)]
    pub custom_keys: Vec<KeyColor>,
    pub brightness: u8,
    #[serde(default)]
    pub dpi_x: Option<u16>,
    #[serde(default)]
    pub dpi_y: Option<u16>,
    #[serde(default)]
    pub poll_rate: Option<u8>,
    #[serde(default)]
    pub key_mappings: Vec<KeyMapping>,
    #[serde(default)]
    pub macros: Vec<Macro>,
    #[serde(default)]
    pub hypershift_key: Option<KeyCode>,
}

impl Profile {
    pub fn new(name: impl Into<String>) -> Self {
        let now = now_iso();
        Self {
            id: Uuid::new_v4(),
            name: name.into(),
            created_at: now.clone(),
            updated_at: now,
            devices: HashMap::new(),
        }
    }

    pub fn touch(&mut self) {
        self.updated_at = now_iso();
    }

    pub fn set_remap(
        &mut self,
        pid: u16,
        key_mappings: Vec<KeyMapping>,
        macros: Vec<Macro>,
        hypershift_key: Option<KeyCode>,
    ) {
        let device = self
            .devices
            .entry(pid)
            .or_insert_with(|| DeviceProfile::default_for(pid));
        device.key_mappings = key_mappings;
        device.macros = macros;
        device.hypershift_key = hypershift_key;
    }
}

impl DeviceProfile {
    pub fn default_for(pid: u16) -> Self {
        Self {
            pid,
            lighting: LightingEffect::Spectrum {
                speed: DEFAULT_SPEED,
            },
            custom_keys: Vec::new(),
            brightness: 255,
            dpi_x: None,
            dpi_y: None,
            poll_rate: None,
            key_mappings: Vec::new(),
            macros: Vec::new(),
            hypershift_key: None,
        }
    }

    /// Change the effect without losing the painted keys of a custom one
    pub fn set_lighting(&mut self, lighting: LightingEffect) {
        let custom = matches!(lighting, LightingEffect::Custom { .. });
        let previous = std::mem::replace(&mut self.lighting, lighting);
        if custom {
            self.custom_keys.clear();
        } else if let LightingEffect::Custom { keys } = previous {
            self.custom_keys = keys;
        }
    }
}

pub fn now_iso() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
        .to_string()
}
