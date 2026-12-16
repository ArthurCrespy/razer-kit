use serde::{Deserialize, Serialize};

use crate::database::DeviceType;
use crate::error::RazerError;
use crate::features::frame::{KeyboardFrame, RgbColor, FRAME_COLS, FRAME_ROWS};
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

/// Speeds go from 1 (fast) to 4 (slow).
pub const DEFAULT_SPEED: u8 = 2;

fn default_speed() -> u8 {
    DEFAULT_SPEED
}

/// Wave packet speed byte (lower is faster) for `speed`; the default speed maps
/// to 0x28, the value OpenRazer uses.
fn wave_speed_byte(speed: u8) -> u8 {
    match speed {
        0 | 1 => 0x10,
        2 => 0x28,
        3 => 0x50,
        _ => 0xA0,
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
        #[serde(default = "default_speed")]
        speed: u8,
        r1: u8,
        g1: u8,
        b1: u8,
        r2: u8,
        g2: u8,
        b2: u8,
    },
    Spectrum {
        #[serde(default = "default_speed")]
        speed: u8,
    },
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
    /// Per-key colours in LED matrix coordinates; keys not listed are off.
    Custom {
        keys: Vec<KeyColor>,
    },
    None,
}

/// One key of a [`LightingEffect::Custom`] frame, in LED matrix coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyColor {
    pub row: u8,
    pub col: u8,
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

/// Build the frame of a custom effect for a `rows` x `cols` matrix; keys
/// outside the matrix are ignored.
pub fn custom_frame(keys: &[KeyColor], rows: u8, cols: u8) -> KeyboardFrame {
    let mut frame = KeyboardFrame::new();
    for key in keys.iter().filter(|k| k.row < rows && k.col < cols) {
        frame.set_key(key.row, key.col, RgbColor::new(key.r, key.g, key.b));
    }
    frame
}

/// The effect stored on the device for a custom one, whose frame only lives in
/// its RAM: the most used colour, or off when every key is.
pub fn stored_custom(keys: &[KeyColor]) -> LightingEffect {
    let mut counts: Vec<((u8, u8, u8), usize)> = Vec::new();
    for color in keys.iter().map(|k| (k.r, k.g, k.b)) {
        match counts.iter_mut().find(|(c, _)| *c == color) {
            Some((_, count)) => *count += 1,
            None => counts.push((color, 1)),
        }
    }
    counts
        .into_iter()
        .filter(|(color, _)| *color != (0, 0, 0))
        .reduce(|best, next| if next.1 > best.1 { next } else { best })
        .map_or(LightingEffect::None, |((r, g, b), _)| {
            LightingEffect::Static { r, g, b }
        })
}

/// Send a custom effect to `device`, limited to the device matrix.
fn send_custom(device: &RazerDevice, keys: &[KeyColor]) -> Result<(), RazerError> {
    let (rows, cols) = match device.descriptor().matrix {
        Some(m) => (m.rows, m.cols),
        None => (FRAME_ROWS as u8, FRAME_COLS as u8),
    };
    custom_frame(keys, rows, cols).send(device)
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
                ..
            } => {
                RazerPacket::ext_effect_breathing(store, led, mode.as_u8(), r1, g1, b1, r2, g2, b2)
            }
            LightingEffect::Spectrum { .. } => RazerPacket::ext_effect_spectrum(store, led),
            LightingEffect::Wave { direction, speed } => {
                let speed = wave_speed_byte(speed);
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
            LightingEffect::Custom { .. } => RazerPacket::ext_custom_frame_apply(),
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
        if let LightingEffect::Custom { keys } = effect {
            let stored = stored_custom(keys).to_packet(VARSTORE, led);
            device.send_packet_retry(&stored, DEFAULT_MAX_RETRIES)?;
            return send_custom(device, keys);
        }
        let packet = effect.to_packet(VARSTORE, led);
        device.send_packet_retry(&packet, DEFAULT_MAX_RETRIES)?;
        Ok(())
    }

    pub fn preview_effect(
        device: &RazerDevice,
        effect: &LightingEffect,
        led: u8,
    ) -> Result<(), RazerError> {
        if let LightingEffect::Custom { keys } = effect {
            return send_custom(device, keys);
        }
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

    /// Polled: no retry, the next read makes up for a failed one.
    pub fn get_brightness(device: &RazerDevice, led: u8) -> Result<u8, RazerError> {
        let packet = RazerPacket::ext_get_brightness(VARSTORE, led);
        let response = device.stream_packet(&packet)?;
        Ok(response.brightness())
    }
}

#[cfg(test)]
mod tests {
    use super::{custom_frame, led_zones, stored_custom, KeyColor, LightingEffect};
    use crate::database::DeviceType;
    use crate::features::frame::RgbColor;
    use crate::protocol::command::{BACKLIGHT_LED, LOGO_LED, NOSTORE, VARSTORE};

    fn key(row: u8, col: u8) -> KeyColor {
        KeyColor {
            row,
            col,
            r: 255,
            g: 0,
            b: 0,
        }
    }

    #[test]
    fn custom_serde_shape() {
        let json = r#"{"type":"custom","keys":[{"row":0,"col":1,"r":255,"g":0,"b":0}]}"#;
        let effect: LightingEffect = serde_json::from_str(json).unwrap();
        assert_eq!(
            effect,
            LightingEffect::Custom {
                keys: vec![key(0, 1)]
            }
        );
        let back: serde_json::Value = serde_json::to_value(&effect).unwrap();
        assert_eq!(
            back,
            serde_json::from_str::<serde_json::Value>(json).unwrap()
        );
    }

    #[test]
    fn custom_to_packet_is_the_apply_packet() {
        let effect = LightingEffect::Custom { keys: vec![] };
        assert_eq!(
            effect.to_packet(VARSTORE, BACKLIGHT_LED).serialize(),
            crate::protocol::packet::RazerPacket::ext_custom_frame_apply().serialize()
        );
    }

    #[test]
    fn a_custom_effect_is_stored_as_its_most_used_color() {
        let painted = |col, (r, g, b)| KeyColor {
            row: 0,
            col,
            r,
            g,
            b,
        };
        let (blue, black) = ((0, 0, 255), (0, 0, 0));
        let keys = [
            key(0, 0),
            painted(1, blue),
            painted(2, blue),
            painted(3, black),
            painted(4, black),
            painted(5, black),
        ];
        assert_eq!(
            stored_custom(&keys),
            LightingEffect::Static { r: 0, g: 0, b: 255 }
        );
        assert_eq!(stored_custom(&keys[3..]), LightingEffect::None);
        assert_eq!(stored_custom(&[]), LightingEffect::None);
    }

    #[test]
    fn custom_frame_ignores_out_of_matrix_keys() {
        let frame = custom_frame(&[key(0, 0), key(4, 14), key(5, 0), key(0, 15)], 5, 15);
        let red = RgbColor::new(255, 0, 0);
        assert_eq!(frame.get_key(0, 0), Some(red));
        assert_eq!(frame.get_key(4, 14), Some(red));
        assert_eq!(frame.get_key(5, 0), Some(RgbColor::BLACK));
        assert_eq!(frame.get_key(0, 15), Some(RgbColor::BLACK));
    }

    #[test]
    fn custom_frame_leaves_unlisted_keys_off() {
        let frame = custom_frame(&[key(1, 1)], 5, 15);
        assert_eq!(frame.get_key(1, 2), Some(RgbColor::BLACK));
    }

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
