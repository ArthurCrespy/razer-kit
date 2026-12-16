//! Tells the brightness changes made with the keys of a device from the ones
//! this app sends.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard};

/// The last brightness read from each device. Only used while `open_devices` is
/// locked, so that a read never mixes with a write.
#[derive(Default)]
pub struct BrightnessWatch(Mutex<HashMap<u16, u8>>);

impl BrightnessWatch {
    /// Record a read; returns the level when the device changed it by itself.
    pub fn observe(&self, pid: u16, level: u8) -> Option<u8> {
        let previous = self.lock().insert(pid, level)?;
        (previous != level).then_some(level)
    }

    /// The app writes a level, or the device left: the next read is a new start.
    pub fn forget(&self, pid: u16) {
        self.lock().remove(&pid);
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<u16, u8>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_changes_made_on_the_device_are_told() {
        let watch = BrightnessWatch::default();
        assert_eq!(watch.observe(1, 100), None);
        assert_eq!(watch.observe(1, 100), None);
        assert_eq!(watch.observe(1, 128), Some(128));
        assert_eq!(watch.observe(1, 128), None);
        assert_eq!(watch.observe(2, 50), None);
        watch.forget(1);
        assert_eq!(watch.observe(1, 200), None);
        assert_eq!(watch.observe(1, 224), Some(224));
    }
}
