use serde::{Deserialize, Serialize};

use crate::database::DeviceType;
use crate::error::RazerError;
use crate::hid::device::{RazerDevice, DEFAULT_MAX_RETRIES};
use crate::protocol::command::{BACKLIGHT_LED, LOGO_LED, NOSTORE, SCROLL_LED, VARSTORE};
use crate::protocol::packet::RazerPacket;

/// Resolve the LED zone IDs to address for a device, from its type and the
/// `led_zones` hint of its database descriptor.
pub fn led_zones(device_type: DeviceType, zones_hint: &[String]) -> Vec<u8> {
    if device_type != DeviceType::Mouse {
        return vec![BACKLIGHT_LED];
    }
    if zones_hint.is_empty() {
        return vec![LOGO_LED, SCROLL_LED];
    }
    let mut out = Vec::with_capacity(zones_hint.len());
    for zone in zones_hint {
        match zone.to_lowercase().as_str() {
            "logo" => out.push(LOGO_LED),
            "scroll" => out.push(SCROLL_LED),
            _ => {}
        }
    }
    if out.is_empty() {
        out.push(LOGO_LED);
    }
    out
}

/// LED zones for an opened device.
pub fn led_zones_for_device(device: &RazerDevice) -> Vec<u8> {
    led_zones(device.device_type, &device.descriptor().led_zones)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ColorMode {
    Single = 1,
    Dual = 2,
    Random = 3,
}

impl ColorMode {
    fn as_u8(self) -> u8 {
        self as u8
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WaveDirection {
    LeftToRight = 1,
    RightToLeft = 2,
}

impl WaveDirection {
    fn as_u8(self) -> u8 {
        self as u8
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LightingEffect {
    Static {
        r: u8,
        g: u8,
        b: u8,
    },
    Breathing {
        mode: ColorMode,
        r1: u8,
        g1: u8,
        b1: u8,
        r2: u8,
        g2: u8,
        b2: u8,
    },
    Spectrum,
    Wave {
        direction: WaveDirection,
        speed: u8,
    },
    Reactive {
        speed: u8,
        r: u8,
        g: u8,
        b: u8,
    },
    Starlight {
        mode: ColorMode,
        speed: u8,
        r1: u8,
        g1: u8,
        b1: u8,
        r2: u8,
        g2: u8,
        b2: u8,
    },
    None,
}

impl LightingEffect {
    pub fn to_packet(&self, store: u8, led: u8) -> RazerPacket {
        match *self {
            LightingEffect::Static { r, g, b } => {
                RazerPacket::ext_effect_static(store, led, r, g, b)
            }
            LightingEffect::Breathing {
                mode,
                r1,
                g1,
                b1,
                r2,
                g2,
                b2,
            } => {
                RazerPacket::ext_effect_breathing(store, led, mode.as_u8(), r1, g1, b1, r2, g2, b2)
            }
            LightingEffect::Spectrum => RazerPacket::ext_effect_spectrum(store, led),
            LightingEffect::Wave { direction, speed } => {
                RazerPacket::ext_effect_wave(store, led, direction.as_u8(), speed)
            }
            LightingEffect::Reactive { speed, r, g, b } => {
                RazerPacket::ext_effect_reactive(store, led, speed, r, g, b)
            }
            LightingEffect::Starlight {
                mode,
                speed,
                r1,
                g1,
                b1,
                r2,
                g2,
                b2,
            } => RazerPacket::ext_effect_starlight(
                store,
                led,
                speed,
                mode.as_u8(),
                r1,
                g1,
                b1,
                r2,
                g2,
                b2,
            ),
            LightingEffect::None => RazerPacket::ext_effect_none(store, led),
        }
    }
}

pub struct LightingEngine;

impl LightingEngine {
    pub fn apply_effect(
        device: &RazerDevice,
        effect: &LightingEffect,
        led: u8,
    ) -> Result<(), RazerError> {
        let packet = effect.to_packet(VARSTORE, led);
        device.send_packet_retry(&packet, DEFAULT_MAX_RETRIES)?;
        Ok(())
    }

    pub fn preview_effect(
        device: &RazerDevice,
        effect: &LightingEffect,
        led: u8,
    ) -> Result<(), RazerError> {
        let packet = effect.to_packet(NOSTORE, led);
        device.send_packet_retry(&packet, DEFAULT_MAX_RETRIES)?;
        Ok(())
    }

    pub fn apply_effect_all_zones(
        device: &RazerDevice,
        effect: &LightingEffect,
        zones: &[u8],
    ) -> Result<(), RazerError> {
        for &led in zones {
            Self::apply_effect(device, effect, led)?;
        }
        Ok(())
    }

    pub fn set_brightness(device: &RazerDevice, led: u8, level: u8) -> Result<(), RazerError> {
        let packet = RazerPacket::ext_set_brightness(VARSTORE, led, level);
        device.send_packet_retry(&packet, DEFAULT_MAX_RETRIES)?;
        Ok(())
    }

    pub fn preview_brightness(device: &RazerDevice, led: u8, level: u8) -> Result<(), RazerError> {
        let packet = RazerPacket::ext_set_brightness(NOSTORE, led, level);
        device.send_packet_retry(&packet, DEFAULT_MAX_RETRIES)?;
        Ok(())
    }

    pub fn get_brightness(device: &RazerDevice, led: u8) -> Result<u8, RazerError> {
        let packet = RazerPacket::ext_get_brightness(VARSTORE, led);
        let response = device.send_packet_retry(&packet, DEFAULT_MAX_RETRIES)?;
        Ok(response.brightness())
    }
}

#[cfg(test)]
mod tests {
    use super::{led_zones, LightingEffect};
    use crate::database::DeviceType;
    use crate::protocol::command::{BACKLIGHT_LED, LOGO_LED, NOSTORE, VARSTORE};

    /// Byte offset of `arguments[0]` (the storage flag) in a serialized packet.
    const ARG0: usize = 8;

    #[test]
    fn preview_effect_uses_nostore() {
        let effect = LightingEffect::Static {
            r: 10,
            g: 20,
            b: 30,
        };
        let persistent = effect.to_packet(VARSTORE, BACKLIGHT_LED).serialize();
        let preview = effect.to_packet(NOSTORE, BACKLIGHT_LED).serialize();
        assert_eq!(persistent[ARG0], VARSTORE);
        assert_eq!(preview[ARG0], NOSTORE);
    }

    #[test]
    fn keyboard_zones_use_backlight_led() {
        assert_eq!(led_zones(DeviceType::Keyboard, &[]), vec![BACKLIGHT_LED]);
    }

    #[test]
    fn mouse_zones_follow_descriptor_hint() {
        assert_eq!(
            led_zones(DeviceType::Mouse, &["logo".to_string()]),
            vec![LOGO_LED]
        );
    }
}
