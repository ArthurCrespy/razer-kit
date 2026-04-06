use super::packet::RazerPacket;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RazerStatus {
    New,         // 0x00
    Busy,        // 0x01
    Ok,          // 0x02
    Fail,        // 0x03
    Timeout,     // 0x04
    Unsupported, // 0x05
    Unknown(u8),
}

impl From<u8> for RazerStatus {
    fn from(b: u8) -> Self {
        match b {
            0x00 => Self::New,
            0x01 => Self::Busy,
            0x02 => Self::Ok,
            0x03 => Self::Fail,
            0x04 => Self::Timeout,
            0x05 => Self::Unsupported,
            other => Self::Unknown(other),
        }
    }
}

#[derive(Debug, Clone)]
pub struct RazerResponse {
    pub status: RazerStatus,
    pub packet: RazerPacket,
}

impl RazerResponse {
    pub fn from_packet(packet: RazerPacket) -> Self {
        Self {
            status: RazerStatus::from(packet.status),
            packet,
        }
    }

    pub fn firmware_version(&self) -> (u8, u8) {
        (self.packet.arguments[0], self.packet.arguments[1])
    }

    pub fn serial_number(&self) -> String {
        let raw = &self.packet.arguments[0..22];
        let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
        String::from_utf8_lossy(&raw[..end]).trim().to_string()
    }

    pub fn dpi(&self) -> (u16, u16) {
        let a = &self.packet.arguments;
        let x = (u16::from(a[1]) << 8) | u16::from(a[2]);
        let y = (u16::from(a[3]) << 8) | u16::from(a[4]);
        (x, y)
    }

    pub fn battery_level(&self) -> u8 {
        self.packet.arguments[1]
    }

    pub fn brightness(&self) -> u8 {
        self.packet.arguments[2]
    }
}
