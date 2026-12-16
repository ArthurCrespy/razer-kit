use crate::database::DeviceType;
use crate::error::RazerError;
use crate::features::lighting::{led_zones_for_device, LightingEngine};
use crate::hid::device::{RazerDevice, DEFAULT_MAX_RETRIES};
use crate::protocol::packet::RazerPacket;

use super::profile::{DeviceProfile, Profile};

pub struct ProfileManager;

/// The `DeviceProfile` to apply to a device that just connected: only when
/// `apply_on_connect` is on and the active profile contains that pid.
pub fn profile_to_apply_on_connect(
    apply_on_connect: bool,
    active: Option<&Profile>,
    pid: u16,
) -> Option<&DeviceProfile> {
    if !apply_on_connect {
        return None;
    }
    active?.devices.get(&pid)
}

impl ProfileManager {
    /// Create a new profile seeded with one device's defaults.
    pub fn new_with_device(name: impl Into<String>, pid: u16) -> Profile {
        let mut p = Profile::new(name);
        p.devices.insert(pid, DeviceProfile::default_for(pid));
        p
    }

    /// Apply a single `DeviceProfile` to a `RazerDevice` (VARSTORE, persistent).
    pub fn apply_device_profile(
        device: &RazerDevice,
        dp: &DeviceProfile,
    ) -> Result<(), RazerError> {
        for led in led_zones_for_device(device) {
            LightingEngine::apply_effect(device, &dp.lighting, led)?;
            LightingEngine::set_brightness(device, led, dp.brightness)?;
        }

        if device.device_type == DeviceType::Mouse {
            if let (Some(x), Some(y)) = (dp.dpi_x, dp.dpi_y) {
                device.send_packet_retry(&RazerPacket::set_dpi_xy(x, y), DEFAULT_MAX_RETRIES)?;
            }
        }

        if let Some(rate) = dp.poll_rate {
            device.send_packet_retry(&RazerPacket::set_poll_rate(rate), DEFAULT_MAX_RETRIES)?;
        }

        Ok(())
    }

    /// Apply every device in the profile that has a matching `RazerDevice` in `devices`.
    /// Silently skips PIDs that aren't currently connected. A failure on one
    /// device is logged and does not prevent the remaining devices from being
    /// applied; an error is returned only when no device could be applied.
    /// Returns the list of PIDs that were successfully applied.
    pub fn apply_profile<'a, F>(profile: &Profile, mut resolve: F) -> Result<Vec<u16>, RazerError>
    where
        F: FnMut(u16) -> Option<&'a RazerDevice>,
    {
        let mut applied = Vec::new();
        let mut first_err = None;
        for (pid, dp) in &profile.devices {
            if let Some(dev) = resolve(*pid) {
                match Self::apply_device_profile(dev, dp) {
                    Ok(()) => applied.push(*pid),
                    Err(e) => {
                        log::warn!("apply_profile: device 0x{pid:04X} failed: {e}");
                        first_err.get_or_insert(e);
                    }
                }
            }
        }
        match first_err {
            Some(e) if applied.is_empty() => Err(e),
            _ => Ok(applied),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile_with(pid: u16) -> Profile {
        ProfileManager::new_with_device("test", pid)
    }

    #[test]
    fn applies_when_enabled_and_pid_in_active_profile() {
        let profile = profile_with(0x0257);
        let dp = profile_to_apply_on_connect(true, Some(&profile), 0x0257).unwrap();
        assert_eq!(dp.pid, 0x0257);
    }

    #[test]
    fn skips_when_disabled() {
        let profile = profile_with(0x0257);
        assert!(profile_to_apply_on_connect(false, Some(&profile), 0x0257).is_none());
    }

    #[test]
    fn skips_when_pid_not_in_profile() {
        let profile = profile_with(0x0257);
        assert!(profile_to_apply_on_connect(true, Some(&profile), 0x00C0).is_none());
    }

    #[test]
    fn skips_without_active_profile() {
        assert!(profile_to_apply_on_connect(true, None, 0x0257).is_none());
    }
}
