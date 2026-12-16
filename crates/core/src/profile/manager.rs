use crate::database::DeviceType;
use crate::error::RazerError;
use crate::features::lighting::{led_zones_for_device, LightingEngine};
use crate::hid::device::{RazerDevice, DEFAULT_MAX_RETRIES};
use crate::protocol::packet::RazerPacket;

use super::profile::{DeviceProfile, Profile};

pub struct ProfileManager;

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
