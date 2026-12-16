#![allow(clippy::too_many_arguments)]

use super::packet::RazerPacket;

pub const VARSTORE: u8 = 0x01;
pub const NOSTORE: u8 = 0x00;
pub const BACKLIGHT_LED: u8 = 0x05;
pub const SCROLL_LED: u8 = 0x04;
pub const LOGO_LED: u8 = 0x04;
pub const SIDE_LED: u8 = 0x08;

impl RazerPacket {
    /// Apply a static single-colour lighting effect
    /// - `store`: VARSTORE or NOSTORE
    /// - `led`: LED zone (e.g. BACKLIGHT_LED)
    /// - `r`, `g`, `b`: RGB colour components
    pub fn ext_effect_static(store: u8, led: u8, r: u8, g: u8, b: u8) -> RazerPacket {
        let mut pkt = RazerPacket::new(0x0F, 0x02, 0x09);
        pkt.arguments[0] = store;
        pkt.arguments[1] = led;
        pkt.arguments[2] = 0x01;
        pkt.arguments[5] = 0x01;
        pkt.arguments[6] = r;
        pkt.arguments[7] = g;
        pkt.arguments[8] = b;
        pkt
    }

    /// Apply a breathing lighting effect
    /// - `store`: VARSTORE or NOSTORE
    /// - `led`: LED zone
    /// - `breath_type`: 1 = single colour, 2 = dual colour, 3 = random
    /// - `r1`, `g1`, `b1`: first colour (used for types 1 and 2)
    /// - `r2`, `g2`, `b2`: second colour (used for type 2 only)
    pub fn ext_effect_breathing(
        store: u8,
        led: u8,
        breath_type: u8,
        r1: u8,
        g1: u8,
        b1: u8,
        r2: u8,
        g2: u8,
        b2: u8,
    ) -> RazerPacket {
        let data_size = match breath_type {
            1 => 0x09,
            2 => 0x0C,
            _ => 0x06,
        };
        let mut pkt = RazerPacket::new(0x0F, 0x02, data_size);
        pkt.arguments[0] = store;
        pkt.arguments[1] = led;
        pkt.arguments[2] = 0x02;
        if breath_type == 1 {
            pkt.arguments[3] = 0x01;
            pkt.arguments[5] = 0x01;
            pkt.arguments[6] = r1;
            pkt.arguments[7] = g1;
            pkt.arguments[8] = b1;
        } else if breath_type == 2 {
            pkt.arguments[3] = 0x02;
            pkt.arguments[5] = 0x02;
            pkt.arguments[6] = r1;
            pkt.arguments[7] = g1;
            pkt.arguments[8] = b1;
            pkt.arguments[9] = r2;
            pkt.arguments[10] = g2;
            pkt.arguments[11] = b2;
        }
        pkt
    }

    /// Apply a spectrum-cycling lighting effect
    /// - `store`: VARSTORE or NOSTORE
    /// - `led`: LED zone
    pub fn ext_effect_spectrum(store: u8, led: u8) -> RazerPacket {
        let mut pkt = RazerPacket::new(0x0F, 0x02, 0x06);
        pkt.arguments[0] = store;
        pkt.arguments[1] = led;
        pkt.arguments[2] = 0x03;
        pkt
    }

    /// Apply a wave lighting effect
    /// - `store`: VARSTORE or NOSTORE
    /// - `led`: LED zone
    /// - `direction`: 1 = left-to-right, 2 = right-to-left
    /// - `_speed`: unused (OpenRazer hardcodes 0x28); kept for API compat
    pub fn ext_effect_wave(store: u8, led: u8, direction: u8, _speed: u8) -> RazerPacket {
        let mut pkt = RazerPacket::new(0x0F, 0x02, 0x06);
        pkt.arguments[0] = store;
        pkt.arguments[1] = led;
        pkt.arguments[2] = 0x04;
        pkt.arguments[3] = direction;
        pkt.arguments[4] = 0x28;
        pkt
    }

    /// Apply a reactive (keypress-triggered) lighting effect
    /// - `store`: VARSTORE or NOSTORE
    /// - `led`: LED zone
    /// - `speed`: fade speed (1 = fast, 4 = slow)
    /// - `r`, `g`, `b`: RGB colour for the reactive flash
    pub fn ext_effect_reactive(store: u8, led: u8, speed: u8, r: u8, g: u8, b: u8) -> RazerPacket {
        let mut pkt = RazerPacket::new(0x0F, 0x02, 0x09);
        pkt.arguments[0] = store;
        pkt.arguments[1] = led;
        pkt.arguments[2] = 0x05;
        pkt.arguments[4] = speed;
        pkt.arguments[5] = 0x01;
        pkt.arguments[6] = r;
        pkt.arguments[7] = g;
        pkt.arguments[8] = b;
        pkt
    }

    /// Apply a starlight lighting effect
    /// - `store`: VARSTORE or NOSTORE
    /// - `led`: LED zone
    /// - `speed`: effect speed
    /// - `starlight_type`: 1 = single colour, 2 = dual colour, 3 = random
    /// - `r1`, `g1`, `b1`: first colour (used for types 1 and 2)
    /// - `r2`, `g2`, `b2`: second colour (used for type 2 only)
    pub fn ext_effect_starlight(
        store: u8,
        led: u8,
        speed: u8,
        starlight_type: u8,
        r1: u8,
        g1: u8,
        b1: u8,
        r2: u8,
        g2: u8,
        b2: u8,
    ) -> RazerPacket {
        let data_size = match starlight_type {
            1 => 0x09,
            2 => 0x0C,
            _ => 0x06, // 3 = random, or unknown
        };
        let mut pkt = RazerPacket::new(0x0F, 0x02, data_size);
        pkt.arguments[0] = store;
        pkt.arguments[1] = led;
        pkt.arguments[2] = 0x07;
        pkt.arguments[4] = speed;
        if starlight_type == 1 {
            pkt.arguments[5] = 0x01;
            pkt.arguments[6] = r1;
            pkt.arguments[7] = g1;
            pkt.arguments[8] = b1;
        } else if starlight_type == 2 {
            pkt.arguments[5] = 0x02;
            pkt.arguments[6] = r1;
            pkt.arguments[7] = g1;
            pkt.arguments[8] = b1;
            pkt.arguments[9] = r2;
            pkt.arguments[10] = g2;
            pkt.arguments[11] = b2;
        }
        pkt
    }

    /// Disable lighting
    /// - `store`: VARSTORE or NOSTORE
    /// - `led`: LED zone
    pub fn ext_effect_none(store: u8, led: u8) -> RazerPacket {
        let mut pkt = RazerPacket::new(0x0F, 0x02, 0x06);
        pkt.arguments[0] = store;
        pkt.arguments[1] = led;
        pkt.arguments[2] = 0x00;
        pkt
    }

    /// Set the brightness of an LED zone
    /// - `store`: VARSTORE or NOSTORE
    /// - `led`: LED zone
    /// - `level`: brightness level (0–255)
    pub fn ext_set_brightness(store: u8, led: u8, level: u8) -> RazerPacket {
        let mut pkt = RazerPacket::new(0x0F, 0x04, 0x03);
        pkt.arguments[0] = store;
        pkt.arguments[1] = led;
        pkt.arguments[2] = level;
        pkt
    }

    /// Query the current brightness of an LED zone
    /// - `store`: VARSTORE or NOSTORE
    /// - `led`: LED zone
    pub fn ext_get_brightness(store: u8, led: u8) -> RazerPacket {
        let mut pkt = RazerPacket::new(0x0F, 0x84, 0x03);
        pkt.arguments[0] = store;
        pkt.arguments[1] = led;
        pkt
    }

    /// Send one row of per-key RGB data for a custom frame
    /// - `row`: keyboard row index
    /// - `start_col`: first column index
    /// - `end_col`: last column index
    /// - `rgb_data`: packed RGB bytes for each key in the range
    pub fn ext_custom_frame_row(
        row: u8,
        start_col: u8,
        end_col: u8,
        rgb_data: &[u8],
    ) -> RazerPacket {
        let num_keys = (end_col as usize).saturating_sub(start_col as usize) + 1;
        let data_size = 5 + (num_keys as u8 * 3);
        let mut pkt = RazerPacket::new(0x0F, 0x03, data_size);
        pkt.arguments[0] = NOSTORE;
        pkt.arguments[1] = BACKLIGHT_LED;
        pkt.arguments[2] = row;
        pkt.arguments[3] = start_col;
        pkt.arguments[4] = end_col;
        let len = rgb_data.len().min(75);
        pkt.arguments[5..5 + len].copy_from_slice(&rgb_data[..len]);
        pkt
    }

    /// Apply the custom frame
    /// - `store`: VARSTORE or NOSTORE
    /// - `led`: LED zone
    pub fn ext_custom_frame_apply(store: u8, led: u8) -> RazerPacket {
        let mut pkt = RazerPacket::new(0x0F, 0x02, 0x05);
        pkt.arguments[0] = store;
        pkt.arguments[1] = led;
        pkt.arguments[2] = 0x05;
        pkt
    }
}

impl RazerPacket {

    pub fn get_firmware_version() -> RazerPacket {
        RazerPacket::new(0x00, 0x81, 0x02)
    }

    pub fn get_serial_number() -> RazerPacket {
        RazerPacket::new(0x00, 0x82, 0x16)
    }

    pub fn get_device_mode() -> RazerPacket {
        RazerPacket::new(0x00, 0x84, 0x02)
    }

    pub fn set_device_mode(mode: u8, param: u8) -> RazerPacket {
        let mut pkt = RazerPacket::new(0x00, 0x04, 0x02);
        pkt.arguments[0] = mode;
        pkt.arguments[1] = param;
        pkt
    }

    pub fn set_poll_rate(rate: u8) -> RazerPacket {
        let mut pkt = RazerPacket::new(0x00, 0x05, 0x01);
        pkt.arguments[0] = rate;
        pkt
    }

    pub fn get_poll_rate() -> RazerPacket {
        RazerPacket::new(0x00, 0x85, 0x01)
    }

    pub fn set_dpi_xy(dpi_x: u16, dpi_y: u16) -> RazerPacket {
        let mut pkt = RazerPacket::new(0x04, 0x05, 0x07);
        pkt.arguments[0] = 0x00;
        pkt.arguments[1] = (dpi_x >> 8) as u8;
        pkt.arguments[2] = (dpi_x & 0xFF) as u8;
        pkt.arguments[3] = (dpi_y >> 8) as u8;
        pkt.arguments[4] = (dpi_y & 0xFF) as u8;
        pkt
    }

    pub fn get_dpi_xy() -> RazerPacket {
        let mut pkt = RazerPacket::new(0x04, 0x85, 0x07);
        pkt.arguments[0] = 0x00;
        pkt
    }

    pub fn set_dpi_stages(active_stage: u8, stages: &[(u16, u16)]) -> RazerPacket {
        let count = stages.len().min(5);
        let data_size = 2 + (count as u8 * 7);
        let mut pkt = RazerPacket::new(0x04, 0x06, data_size);
        pkt.arguments[0] = 0x00;
        pkt.arguments[1] = active_stage + 1; // 1-indexed
        for (i, &(dpi_x, dpi_y)) in stages.iter().enumerate().take(count) {
            let offset = 2 + i * 7;
            pkt.arguments[offset] = (i + 1) as u8;
            pkt.arguments[offset + 1] = (dpi_x >> 8) as u8;
            pkt.arguments[offset + 2] = (dpi_x & 0xFF) as u8;
            pkt.arguments[offset + 3] = (dpi_y >> 8) as u8;
            pkt.arguments[offset + 4] = (dpi_y & 0xFF) as u8;
            // offset+5 and offset+6 remain zero
        }
        pkt
    }

    pub fn get_battery_level() -> RazerPacket {
        let mut pkt = RazerPacket::new(0x07, 0x80, 0x02);
        pkt.arguments[0] = 0x00;
        pkt
    }

    pub fn get_charging_status() -> RazerPacket {
        let mut pkt = RazerPacket::new(0x07, 0x84, 0x02);
        pkt.arguments[0] = 0x00;
        pkt
    }

    pub fn set_scroll_mode(mode: u8) -> RazerPacket {
        let mut pkt = RazerPacket::new(0x02, 0x14, 0x02);
        pkt.arguments[0] = 0x00;
        pkt.arguments[1] = mode;
        pkt
    }

    pub fn set_scroll_acceleration(enabled: u8) -> RazerPacket {
        let mut pkt = RazerPacket::new(0x02, 0x16, 0x02);
        pkt.arguments[0] = 0x00;
        pkt.arguments[1] = enabled;
        pkt
    }

    pub fn set_scroll_smart_reel(enabled: u8) -> RazerPacket {
        let mut pkt = RazerPacket::new(0x02, 0x18, 0x02);
        pkt.arguments[0] = 0x00;
        pkt.arguments[1] = enabled;
        pkt
    }
}
