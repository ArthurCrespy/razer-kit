use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;

/// Maximum number of entries kept; the oldest one is dropped first.
pub const HID_LOG_CAPACITY: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    Tx,
    Rx,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HidLogEntry {
    /// Unix time in milliseconds.
    pub at: u64,
    pub direction: Direction,
    pub pid: u16,
    /// Packet bytes as upper-case hex pairs separated by spaces.
    pub hex: String,
}

/// Bounded packet log, disabled by default. Disabling clears it.
pub struct HidLog {
    enabled: AtomicBool,
    entries: Mutex<VecDeque<HidLogEntry>>,
}

impl HidLog {
    pub const fn new() -> Self {
        Self {
            enabled: AtomicBool::new(false),
            entries: Mutex::new(VecDeque::new()),
        }
    }

    pub fn set_enabled(&self, enabled: bool) {
        self.enabled.store(enabled, Ordering::SeqCst);
        if !enabled {
            self.lock().clear();
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::SeqCst)
    }

    /// Record a packet; does nothing while the log is disabled.
    pub fn record(&self, direction: Direction, pid: u16, bytes: &[u8]) {
        if !self.is_enabled() {
            return;
        }
        let at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        let hex = bytes
            .iter()
            .map(|b| format!("{b:02X}"))
            .collect::<Vec<_>>()
            .join(" ");
        let mut entries = self.lock();
        if entries.len() == HID_LOG_CAPACITY {
            entries.pop_front();
        }
        entries.push_back(HidLogEntry {
            at,
            direction,
            pid,
            hex,
        });
    }

    /// Entries, oldest first.
    pub fn entries(&self) -> Vec<HidLogEntry> {
        self.lock().iter().cloned().collect()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, VecDeque<HidLogEntry>> {
        self.entries.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl Default for HidLog {
    fn default() -> Self {
        Self::new()
    }
}

/// Log fed by every [`RazerDevice::send_packet`](super::RazerDevice::send_packet).
pub static HID_LOG: HidLog = HidLog::new();

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_by_default_and_records_nothing() {
        let log = HidLog::new();
        assert!(!log.is_enabled());
        log.record(Direction::Tx, 0x0257, &[1, 2, 3]);
        assert!(log.entries().is_empty());
    }

    #[test]
    fn records_when_enabled_oldest_first() {
        let log = HidLog::new();
        log.set_enabled(true);
        log.record(Direction::Tx, 0x0257, &[0x0F, 0xA0]);
        log.record(Direction::Rx, 0x0257, &[0x02]);
        let entries = log.entries();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].direction, Direction::Tx);
        assert_eq!(entries[0].hex, "0F A0");
        assert_eq!(entries[0].pid, 0x0257);
        assert_eq!(entries[1].direction, Direction::Rx);
        assert!(entries[0].at <= entries[1].at);
    }

    #[test]
    fn keeps_only_the_last_200_entries() {
        let log = HidLog::new();
        log.set_enabled(true);
        for i in 0..HID_LOG_CAPACITY + 5 {
            log.record(Direction::Tx, 1, &[(i % 256) as u8]);
        }
        let entries = log.entries();
        assert_eq!(entries.len(), HID_LOG_CAPACITY);
        assert_eq!(entries[0].hex, "05", "5 oldest entries were dropped");
    }

    #[test]
    fn disabling_clears_and_stops_recording() {
        let log = HidLog::new();
        log.set_enabled(true);
        log.record(Direction::Tx, 1, &[1]);
        log.set_enabled(false);
        assert!(log.entries().is_empty());
        log.record(Direction::Tx, 1, &[1]);
        assert!(log.entries().is_empty());
        log.set_enabled(true);
        assert!(log.entries().is_empty());
    }

    #[test]
    fn serializes_direction_in_snake_case() {
        let json = serde_json::to_string(&Direction::Rx).unwrap();
        assert_eq!(json, r#""rx""#);
    }
}
