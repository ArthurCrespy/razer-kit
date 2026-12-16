//! Leaves the devices in their saved state when the app quits: a device keeps
//! showing the last effect it received, even an unsaved preview (NOSTORE).

use std::collections::{BTreeMap, HashSet};
use std::sync::{Mutex, MutexGuard};

use razer_kit_core::features::lighting::LightingEffect;
use razer_kit_core::profile::Profile;
use razer_kit_core::storage::devices::DeviceState;

use crate::commands::{self, AppState};

/// The devices that received a preview since their profile was last applied.
#[derive(Default)]
pub struct Previews(Mutex<HashSet<u16>>);

impl Previews {
    pub fn mark(&self, pid: u16) {
        self.lock().insert(pid);
    }

    pub fn forget(&self, pid: u16) {
        self.lock().remove(&pid);
    }

    fn take_all(&self) -> HashSet<u16> {
        std::mem::take(&mut *self.lock())
    }

    fn lock(&self) -> MutexGuard<'_, HashSet<u16>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// What to send to a device; `None` leaves that part as it is.
#[derive(Debug, Default, PartialEq)]
struct Look {
    lighting: Option<LightingEffect>,
    brightness: Option<u8>,
}

/// The saved look of `pid`: the one of the active profile, else the last one
/// stored on the device.
fn saved_look(active: Option<&Profile>, known: Option<&DeviceState>, pid: u16) -> Look {
    if let Some(dp) = active.and_then(|p| p.devices.get(&pid)) {
        return Look {
            lighting: Some(dp.lighting.clone()),
            brightness: Some(dp.brightness),
        };
    }
    known.map_or_else(Look::default, |ds| Look {
        lighting: ds.last_lighting.clone(),
        brightness: ds.last_brightness,
    })
}

/// The look to leave on each device: previewed ones go back to their saved
/// look, the other animated ones get the firmware version of their effect so
/// that they do not stay frozen on the last frame.
fn looks_to_leave(
    animated: Vec<(u16, LightingEffect)>,
    previewed: HashSet<u16>,
    saved: impl Fn(u16) -> Look,
) -> BTreeMap<u16, Look> {
    let mut looks: BTreeMap<u16, Look> = previewed.into_iter().map(|p| (p, saved(p))).collect();
    for (pid, effect) in animated {
        looks.entry(pid).or_default().lighting.get_or_insert(effect);
    }
    looks
}

pub fn release_devices(state: &AppState) {
    let animated = state.animator.take_all();
    let previewed = state.previews.take_all();
    let active_id = state.settings.lock().unwrap().active_profile_id;
    let looks = {
        let profiles = state.profiles.lock().unwrap();
        let active = profiles.iter().find(|p| Some(p.id) == active_id);
        let known = state.device_states.lock().unwrap();
        looks_to_leave(animated, previewed, |pid| {
            saved_look(active, known.get(pid), pid)
        })
    };
    for (pid, look) in looks {
        if let Some(effect) = look.lighting {
            if let Err(e) = commands::send_effect(state, pid, &effect, false) {
                log::warn!("release: lighting of 0x{pid:04X} failed: {e}");
            }
        }
        if let Some(level) = look.brightness {
            if let Err(e) = commands::send_brightness(state, pid, level, false) {
                log::warn!("release: brightness of 0x{pid:04X} failed: {e}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use razer_kit_core::profile::DeviceProfile;

    const PID: u16 = 0x0257;
    const SAVED: LightingEffect = LightingEffect::Static { r: 1, g: 2, b: 3 };
    const PREVIEW: LightingEffect = LightingEffect::Spectrum { speed: 3 };

    fn look(lighting: LightingEffect, brightness: u8) -> Look {
        Look {
            lighting: Some(lighting),
            brightness: Some(brightness),
        }
    }

    fn known() -> DeviceState {
        serde_json::from_value(serde_json::json!({
            "pid": PID, "name": "Keyboard", "connected": true, "last_seen": "0",
            "last_lighting": { "type": "none" }, "last_brightness": 40,
        }))
        .unwrap()
    }

    #[test]
    fn a_previewed_device_goes_back_to_its_saved_look() {
        let looks = looks_to_leave(vec![(PID, PREVIEW)], HashSet::from([PID]), |_| {
            look(SAVED, 200)
        });
        assert_eq!(looks, BTreeMap::from([(PID, look(SAVED, 200))]));
    }

    #[test]
    fn an_animated_device_keeps_its_effect_and_brightness() {
        let looks = looks_to_leave(vec![(PID, PREVIEW)], HashSet::new(), |_| look(SAVED, 200));
        let expected = Look {
            lighting: Some(PREVIEW),
            brightness: None,
        };
        assert_eq!(looks, BTreeMap::from([(PID, expected)]));
    }

    #[test]
    fn an_animated_preview_without_saved_look_is_not_left_frozen() {
        let looks = looks_to_leave(vec![(PID, PREVIEW)], HashSet::from([PID]), |_| {
            Look::default()
        });
        assert_eq!(looks[&PID].lighting, Some(PREVIEW));
    }

    #[test]
    fn the_active_profile_wins_over_the_last_known_state() {
        let mut profile = Profile::new("Test");
        assert_eq!(
            saved_look(Some(&profile), Some(&known()), PID),
            look(LightingEffect::None, 40)
        );
        let mut dp = DeviceProfile::default_for(PID);
        dp.lighting = SAVED;
        dp.brightness = 200;
        profile.devices.insert(PID, dp);
        assert_eq!(
            saved_look(Some(&profile), Some(&known()), PID),
            look(SAVED, 200)
        );
        assert_eq!(saved_look(None, None, PID), Look::default());
    }

    #[test]
    fn a_device_is_released_once_and_not_after_being_forgotten() {
        let previews = Previews::default();
        previews.mark(1);
        previews.mark(2);
        previews.forget(2);
        assert_eq!(previews.take_all(), HashSet::from([1]));
        assert!(previews.take_all().is_empty());
    }
}
