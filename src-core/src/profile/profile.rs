use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::features::mapping::KeyMapping;
use crate::features::lighting::LightingEffect;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub device_pid: u16,
    pub lighting: LightingEffect,
    pub brightness: u8,
    #[serde(default)]
    pub dpi_x: Option<u16>,
    #[serde(default)]
    pub dpi_y: Option<u16>,
    #[serde(default)]
    pub poll_rate: Option<u8>,
    #[serde(default)]
    pub key_mappings: Vec<KeyMapping>,
    pub created_at: String,
    pub updated_at: String,
}

impl Profile {
    pub fn new(name: impl Into<String>, device_pid: u16) -> Self {
        let now = now_timestamp();
        Self {
            id: generate_id(),
            name: name.into(),
            device_pid,
            lighting: LightingEffect::Spectrum,
            brightness: 255,
            dpi_x: None,
            dpi_y: None,
            poll_rate: None,
            key_mappings: Vec::new(),
            created_at: now.clone(),
            updated_at: now,
        }
    }

    pub fn touch(&mut self) {
        self.updated_at = now_timestamp();
    }
}

fn now_timestamp() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
        .to_string()
}

fn generate_id() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("profile-{nanos:x}")
}
