use std::thread;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::error::RazerError;
use crate::hid::device::{RazerDevice, DEFAULT_MAX_RETRIES};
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

    /// Packets that upload the first `rows` x `cols` keys (clamped to the frame
    /// size), one packet per row, followed by the apply packet.
    pub fn packets(&self, rows: u8, cols: u8) -> Vec<RazerPacket> {
        let rows = (rows as usize).min(FRAME_ROWS);
        let cols = (cols as usize).min(FRAME_COLS);
        if rows == 0 || cols == 0 {
            return Vec::new();
        }
        let mut packets = Vec::with_capacity(rows + 1);
        for (row_idx, row) in self.rows.iter().take(rows).enumerate() {
            let mut rgb_buf = Vec::with_capacity(cols * 3);
            for color in row.iter().take(cols) {
                rgb_buf.extend_from_slice(&[color.r, color.g, color.b]);
            }
            packets.push(RazerPacket::ext_custom_frame_row(
                row_idx as u8,
                0,
                (cols - 1) as u8,
                &rgb_buf,
            ));
        }
        packets.push(RazerPacket::ext_custom_frame_apply());
        packets
    }

    fn device_packets(&self, device: &RazerDevice) -> Vec<RazerPacket> {
        let (rows, cols) = match device.descriptor().matrix {
            Some(m) => (m.rows, m.cols),
            None => (FRAME_ROWS as u8, FRAME_COLS as u8),
        };
        self.packets(rows, cols)
    }

    pub fn send(&self, device: &RazerDevice) -> Result<(), RazerError> {
        for packet in self.device_packets(device) {
            device.send_packet_retry(&packet, DEFAULT_MAX_RETRIES)?;
            thread::sleep(Duration::from_millis(1));
        }
        Ok(())
    }

    /// Send one frame of an animation: no retry, the next frame replaces it,
    /// and no entry in the HID log.
    pub fn stream(&self, device: &RazerDevice) -> Result<(), RazerError> {
        for packet in self.device_packets(device) {
            device.send_packet_unlogged(&packet)?;
            thread::sleep(Duration::from_millis(1));
        }
        Ok(())
    }
}
