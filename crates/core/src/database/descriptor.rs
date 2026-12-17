use serde::Deserialize;

use crate::features::mapping::KeyCode;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DeviceType {
    Keyboard,
    Mouse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Connection {
    Wired,
    Wireless,
    Dual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProtocolApi {
    Standard,
    Extended,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PidEntry {
    #[serde(deserialize_with = "de_hex_u16")]
    pub pid: u16,
    #[serde(default)]
    pub variant: String,
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Matrix {
    pub rows: u8,
    pub cols: u8,
}

/// Two forms appear in `devices.json`:
/// `[600, 800]` for single-connection devices
/// `{ "wired": [600, 800], "wireless": [900, 1000] }` for dual
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum WaitUs {
    Single([u64; 2]),
    Dual { wired: [u64; 2], wireless: [u64; 2] },
}

impl WaitUs {
    /// Resolve the `(min_us, max_us)` pair for the given connection
    /// For single-connection entries, the same tuple is returned regardless
    pub fn resolve(&self, connection: Connection) -> (u64, u64) {
        match (self, connection) {
            (WaitUs::Single([a, b]), _) => (*a, *b),
            (WaitUs::Dual { wired, .. }, Connection::Wired) => (wired[0], wired[1]),
            (WaitUs::Dual { wireless, .. }, Connection::Wireless) => (wireless[0], wireless[1]),
            (WaitUs::Dual { wired, .. }, Connection::Dual) => (wired[0], wired[1]),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct DeviceDescriptor {
    pub name: String,
    pub pids: Vec<PidEntry>,
    #[serde(rename = "type")]
    pub device_type: DeviceType,
    pub connection: Connection,
    #[serde(deserialize_with = "de_hex_u8")]
    pub transaction_id: u8,
    pub api: ProtocolApi,
    #[serde(default)]
    pub matrix: Option<Matrix>,
    #[serde(default)]
    pub layout: Option<String>,
    #[serde(default)]
    pub led_zones: Vec<String>,
    #[serde(default)]
    pub features: serde_json::Value,
    /// Keys the firmware handles alone: the system never sees them, so they can be neither remapped nor held
    #[serde(default)]
    pub firmware_keys: Vec<KeyCode>,
    pub wait_us: WaitUs,
    #[serde(default)]
    pub quirks: Vec<String>,
}

impl DeviceDescriptor {
    /// Resolve the timing window, picking the wired/wireless variant based on the specific PID
    pub fn wait_us_for(&self, pid: u16) -> (u64, u64) {
        let connection = self
            .pids
            .iter()
            .find(|p| p.pid == pid)
            .map(|p| match p.variant.as_str() {
                "Wireless" | "Receiver" => Connection::Wireless,
                "Wired" => Connection::Wired,
                _ => self.connection,
            })
            .unwrap_or(self.connection);
        self.wait_us.resolve(connection)
    }

    pub fn has_quirk(&self, name: &str) -> bool {
        self.quirks.iter().any(|q| q == name)
    }
}

fn de_hex_u16<'de, D: serde::Deserializer<'de>>(d: D) -> Result<u16, D::Error> {
    let s = String::deserialize(d)?;
    let s = s.trim_start_matches("0x").trim_start_matches("0X");
    u16::from_str_radix(s, 16).map_err(serde::de::Error::custom)
}

fn de_hex_u8<'de, D: serde::Deserializer<'de>>(d: D) -> Result<u8, D::Error> {
    let s = String::deserialize(d)?;
    let s = s.trim_start_matches("0x").trim_start_matches("0X");
    u8::from_str_radix(s, 16).map_err(serde::de::Error::custom)
}
