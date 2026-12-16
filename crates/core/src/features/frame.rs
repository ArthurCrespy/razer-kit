use std::thread;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::error::RazerError;
use crate::hid::device::{RazerDevice, DEFAULT_MAX_RETRIES};
use crate::protocol::command::{BACKLIGHT_LED, VARSTORE};
use crate::protocol::packet::RazerPacket;

pub const FRAME_ROWS: usize = 6;
pub const FRAME_COLS: usize = 22;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RgbColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl RgbColor {
    pub const BLACK: RgbColor = RgbColor { r: 0, g: 0, b: 0 };

    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyboardFrame {
    pub rows: [[RgbColor; FRAME_COLS]; FRAME_ROWS],
}

impl Default for KeyboardFrame {
    fn default() -> Self {
        Self::new()
    }
}

impl KeyboardFrame {
    pub fn new() -> Self {
        Self {
            rows: [[RgbColor::BLACK; FRAME_COLS]; FRAME_ROWS],
        }
    }

    pub fn set_key(&mut self, row: u8, col: u8, color: RgbColor) {
        let (r, c) = (row as usize, col as usize);
        if r < FRAME_ROWS && c < FRAME_COLS {
            self.rows[r][c] = color;
        }
    }

    pub fn get_key(&self, row: u8, col: u8) -> Option<RgbColor> {
        let (r, c) = (row as usize, col as usize);
        if r < FRAME_ROWS && c < FRAME_COLS {
            Some(self.rows[r][c])
        } else {
            None
        }
    }

    pub fn set_all(&mut self, color: RgbColor) {
        for row in self.rows.iter_mut() {
            for cell in row.iter_mut() {
                *cell = color;
            }
        }
    }

    pub fn send(&self, device: &RazerDevice) -> Result<(), RazerError> {
        let mut rgb_buf = [0u8; FRAME_COLS * 3];
        for (row_idx, row) in self.rows.iter().enumerate() {
            for (col_idx, color) in row.iter().enumerate() {
                let off = col_idx * 3;
                rgb_buf[off] = color.r;
                rgb_buf[off + 1] = color.g;
                rgb_buf[off + 2] = color.b;
            }
            let packet = RazerPacket::ext_custom_frame_row(
                row_idx as u8,
                0,
                (FRAME_COLS - 1) as u8,
                &rgb_buf,
            );
            device.send_packet_retry(&packet, DEFAULT_MAX_RETRIES)?;
            thread::sleep(Duration::from_millis(1));
        }

        let apply = RazerPacket::ext_custom_frame_apply(VARSTORE, BACKLIGHT_LED);
        device.send_packet_retry(&apply, DEFAULT_MAX_RETRIES)?;
        Ok(())
    }
}
