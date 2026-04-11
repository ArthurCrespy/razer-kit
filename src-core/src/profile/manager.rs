use crate::database::DeviceType;
use crate::error::RazerError;
use crate::features::lighting::{LightingEffect, LightingEngine};
use crate::hid::device::{RazerDevice, DEFAULT_MAX_RETRIES};
use crate::protocol::command::{BACKLIGHT_LED, LOGO_LED, SCROLL_LED};
use crate::protocol::packet::RazerPacket;

use super::profile::Profile;
use super::storage;

pub struct ProfileManager;

impl ProfileManager {
    pub fn create_default_profile(pid: u16) -> Profile {
        let mut profile = Profile::new("Default", pid);
        profile.lighting = LightingEffect::Spectrum;
        profile.brightness = 255;
        profile
    }

    pub fn apply_profile(device: &RazerDevice, profile: &Profile) -> Result<(), RazerError> {
        let zones = zones_for(device.device_type);
        LightingEngine::apply_effect_all_zones(device, &profile.lighting, zones)?;
        for &led in zones {
            LightingEngine::set_brightness(device, led, profile.brightness)?;
        }

        if device.device_type == DeviceType::Mouse {
            if let (Some(x), Some(y)) = (profile.dpi_x, profile.dpi_y) {
                device.send_packet_retry(&RazerPacket::set_dpi_xy(x, y), DEFAULT_MAX_RETRIES)?;
            }
        }

        if let Some(rate) = profile.poll_rate {
            device.send_packet_retry(&RazerPacket::set_poll_rate(rate), DEFAULT_MAX_RETRIES)?;
        }

        Ok(())
    }

    pub fn activate(device: &RazerDevice, profile: &Profile) -> Result<(), RazerError> {
        Self::apply_profile(device, profile)?;
        storage::save_active_profile_id(&profile.id)?;
        Ok(())
    }

    /// Returns `Ok(None)` when there is no active profile on disk, when the
    /// file no longer exists, or it targets a different device PID
    pub fn auto_restore(device: &RazerDevice) -> Result<Option<Profile>, RazerError> {
        let Some(id) = storage::load_active_profile_id()? else {
            return Ok(None);
        };
        let profile = match storage::load_profile(&id) {
            Ok(p) => p,
            Err(RazerError::ProfileError(_)) => return Ok(None),
            Err(e) => return Err(e),
        };
        if profile.device_pid != device.product_id {
            return Ok(None);
        }
        Self::apply_profile(device, &profile)?;
        Ok(Some(profile))
    }
}

fn zones_for(device_type: DeviceType) -> &'static [u8] {
    match device_type {
        DeviceType::Keyboard => &[BACKLIGHT_LED],
        DeviceType::Mouse => &[LOGO_LED, SCROLL_LED],
    }
}
