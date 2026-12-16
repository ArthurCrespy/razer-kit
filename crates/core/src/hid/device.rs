use std::sync::Arc;
use std::thread;
use std::time::Duration;

use hidapi::HidDevice;

use crate::database::{DeviceDatabase, DeviceDescriptor, DeviceType};
use crate::error::RazerError;
use crate::hid::packet_log::{Direction, HID_LOG};
use crate::protocol::packet::RazerPacket;
use crate::protocol::response::{RazerResponse, RazerStatus};

pub const DEFAULT_MAX_RETRIES: u8 = 3;

const REPORT_ID: u8 = 0x00;

/// hidapi feature reports prepend a 1-byte report ID to the payload
/// Razer packets are indeed 90 bytes, so the full buffer sent is 91
const REPORT_LEN: usize = 91;

pub struct RazerDevice {
    hid: HidDevice,
    pub product_id: u16,
    pub serial: String,
    pub name: String,
    pub device_type: DeviceType,
    pub firmware: (u8, u8),
    pub wait_us: (u64, u64),
    descriptor: Arc<DeviceDescriptor>,
}

impl RazerDevice {
    pub fn initialize(hid: HidDevice, pid: u16, db: &DeviceDatabase) -> Result<Self, RazerError> {
        let descriptor = db.lookup_arc(pid).ok_or(RazerError::DeviceNotFound)?;
        let wait_us = descriptor.wait_us_for(pid);

        let mut device = Self {
            hid,
            product_id: pid,
            serial: String::new(),
            name: descriptor.name.clone(),
            device_type: descriptor.device_type,
            firmware: (0, 0),
            wait_us,
            descriptor: Arc::clone(&descriptor),
        };

        let fw =
            device.send_packet_retry(&RazerPacket::get_firmware_version(), DEFAULT_MAX_RETRIES)?;
        device.firmware = fw.firmware_version();
        log::info!(
            "{}: firmware v{}.{}",
            device.name,
            device.firmware.0,
            device.firmware.1
        );

        let serial =
            device.send_packet_retry(&RazerPacket::get_serial_number(), DEFAULT_MAX_RETRIES)?;
        device.serial = serial.serial_number();
        log::info!("{}: serial {}", device.name, device.serial);

        if descriptor.has_quirk("RequiresDriverMode") {
            let mode = RazerPacket::set_device_mode(0x03, 0x00);
            device.send_packet_retry(&mode, DEFAULT_MAX_RETRIES)?;
            log::info!("{}: driver mode engaged", device.name);
        }

        Ok(device)
    }

    pub fn descriptor(&self) -> &DeviceDescriptor {
        &self.descriptor
    }

    /// Send a single packet and block until the device returns its response
    /// This performs the full protocol roundtrip:
    /// - `send_feature_report`
    /// - sleep for `wait_us.0`
    /// - `get_feature_report`
    /// - verify response CRC and status
    pub fn send_packet(&self, packet: &RazerPacket) -> Result<RazerResponse, RazerError> {
        self.exchange(packet, true)
    }

    /// [`Self::send_packet`] kept out of the HID log, which an animation would flood
    pub fn send_packet_unlogged(&self, packet: &RazerPacket) -> Result<RazerResponse, RazerError> {
        self.exchange(packet, false)
    }

    fn exchange(&self, packet: &RazerPacket, logged: bool) -> Result<RazerResponse, RazerError> {
        let payload = packet.serialize();
        let mut send_buf = [0u8; REPORT_LEN];
        send_buf[0] = REPORT_ID;
        send_buf[1..].copy_from_slice(&payload);

        if logged {
            HID_LOG.record(Direction::Tx, self.product_id, &payload);
        }
        self.hid
            .send_feature_report(&send_buf)
            .map_err(|e| RazerError::HidError(format!("send_feature_report: {e}")))?;

        thread::sleep(Duration::from_micros(self.wait_us.0));

        let mut recv_buf = [0u8; REPORT_LEN];
        recv_buf[0] = REPORT_ID;
        self.hid
            .get_feature_report(&mut recv_buf)
            .map_err(|e| RazerError::HidError(format!("get_feature_report: {e}")))?;

        let mut raw = [0u8; 90];
        raw.copy_from_slice(&recv_buf[1..REPORT_LEN]);
        if logged {
            HID_LOG.record(Direction::Rx, self.product_id, &raw);
        }
        let response_packet = RazerPacket::from_bytes(&raw);

        if !response_packet.verify_crc() {
            return Err(RazerError::CrcMismatch);
        }

        let response = RazerResponse::from_packet(response_packet);
        match response.status {
            RazerStatus::Ok | RazerStatus::New => Ok(response),
            RazerStatus::Busy => Err(RazerError::DeviceBusy),
            RazerStatus::Fail => Err(RazerError::CommandFailed),
            RazerStatus::Timeout => Err(RazerError::CommandTimeout),
            RazerStatus::Unsupported => Err(RazerError::UnsupportedCommand),
            RazerStatus::Unknown(_) => Err(RazerError::InvalidResponse),
        }
    }

    pub fn send_packet_retry(
        &self,
        packet: &RazerPacket,
        max_retries: u8,
    ) -> Result<RazerResponse, RazerError> {
        let mut attempt: u8 = 0;
        let mut delay_ms: u64 = 100;
        loop {
            match self.send_packet(packet) {
                Ok(r) => return Ok(r),
                Err(RazerError::DeviceBusy) if attempt < max_retries => {
                    thread::sleep(Duration::from_millis(delay_ms));
                    attempt += 1;
                    delay_ms = delay_ms.saturating_mul(2);
                }
                Err(e) => return Err(e),
            }
        }
    }
}

impl std::fmt::Debug for RazerDevice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RazerDevice")
            .field("product_id", &format_args!("0x{:04X}", self.product_id))
            .field("name", &self.name)
            .field("serial", &self.serial)
            .field("device_type", &self.device_type)
            .field("firmware", &self.firmware)
            .field("wait_us", &self.wait_us)
            .finish()
    }
}
