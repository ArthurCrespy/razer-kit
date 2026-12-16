use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

/// Maximum number of entries kept per channel; the oldest one is dropped first.
pub const HID_LOG_CAPACITY: usize = 1000;

/// Every packet is logged, in one of two lists so that the continuous traffic
/// does not push the commands out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Channel {
    /// Packets sent for one action: effects, brightness, device information.
    Commands,
    /// Packets sent all the time: animation frames and brightness reads.
    Stream,
}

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
    commands: Mutex<VecDeque<HidLogEntry>>,
    stream: Mutex<VecDeque<HidLogEntry>>,
}

impl HidLog {
    pub const fn new() -> Self {
        Self {
            enabled: AtomicBool::new(false),
            commands: Mutex::new(VecDeque::new()),
            stream: Mutex::new(VecDeque::new()),
        }
    }

    pub fn set_enabled(&self, enabled: bool) {
        self.enabled.store(enabled, Ordering::SeqCst);
        if !enabled {
            self.lock(Channel::Commands).clear();
            self.lock(Channel::Stream).clear();
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::SeqCst)
    }

    /// Record a packet; does nothing while the log is disabled.
    pub fn record(&self, channel: Channel, direction: Direction, pid: u16, bytes: &[u8]) {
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
        let mut entries = self.lock(channel);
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

    /// Entries of a channel, oldest first.
    pub fn entries(&self, channel: Channel) -> Vec<HidLogEntry> {
        self.lock(channel).iter().cloned().collect()
    }

    fn lock(&self, channel: Channel) -> std::sync::MutexGuard<'_, VecDeque<HidLogEntry>> {
        let entries = match channel {
            Channel::Commands => &self.commands,
            Channel::Stream => &self.stream,
        };
        entries.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl Default for HidLog {
    fn default() -> Self {
        Self::new()
    }
}

/// Log fed by every packet a [`RazerDevice`](super::RazerDevice) exchanges.
pub static HID_LOG: HidLog = HidLog::new();

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_by_default_and_records_nothing() {
        let log = HidLog::new();
        assert!(!log.is_enabled());
        log.record(Channel::Commands, Direction::Tx, 0x0257, &[1, 2, 3]);
        assert!(log.entries(Channel::Commands).is_empty());
    }

    #[test]
    fn records_when_enabled_oldest_first() {
        let log = HidLog::new();
        log.set_enabled(true);
        log.record(Channel::Commands, Direction::Tx, 0x0257, &[0x0F, 0xA0]);
        log.record(Channel::Commands, Direction::Rx, 0x0257, &[0x02]);
        let entries = log.entries(Channel::Commands);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].direction, Direction::Tx);
        assert_eq!(entries[0].hex, "0F A0");
        assert_eq!(entries[0].pid, 0x0257);
        assert_eq!(entries[1].direction, Direction::Rx);
        assert!(entries[0].at <= entries[1].at);
    }

    #[test]
    fn keeps_only_the_last_entries() {
        let log = HidLog::new();
        log.set_enabled(true);
        for i in 0..HID_LOG_CAPACITY + 5 {
            log.record(Channel::Commands, Direction::Tx, 1, &[(i % 256) as u8]);
        }
        let entries = log.entries(Channel::Commands);
        assert_eq!(entries.len(), HID_LOG_CAPACITY);
        assert_eq!(entries[0].hex, "05", "5 oldest entries were dropped");
    }

    #[test]
    fn the_stream_does_not_push_the_commands_out() {
        let log = HidLog::new();
        log.set_enabled(true);
        log.record(Channel::Commands, Direction::Tx, 1, &[0xAA]);
        for _ in 0..HID_LOG_CAPACITY + 5 {
            log.record(Channel::Stream, Direction::Tx, 1, &[0xBB]);
        }
        assert_eq!(log.entries(Channel::Commands).len(), 1);
        assert_eq!(log.entries(Channel::Stream).len(), HID_LOG_CAPACITY);
        log.set_enabled(false);
        assert!(log.entries(Channel::Stream).is_empty());
    }

    #[test]
    fn disabling_clears_and_stops_recording() {
        let log = HidLog::new();
        log.set_enabled(true);
        log.record(Channel::Commands, Direction::Tx, 1, &[1]);
        log.set_enabled(false);
        assert!(log.entries(Channel::Commands).is_empty());
        log.record(Channel::Commands, Direction::Tx, 1, &[1]);
        assert!(log.entries(Channel::Commands).is_empty());
        log.set_enabled(true);
        assert!(log.entries(Channel::Commands).is_empty());
    }

    #[test]
    fn serializes_direction_in_snake_case() {
        let json = serde_json::to_string(&Direction::Rx).unwrap();
        assert_eq!(json, r#""rx""#);
    }
}
