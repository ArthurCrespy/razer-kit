/// 90-byte Razer USB HID packet
/// Layout:
/// - 0x00: status
/// - 0x01: transaction_id
/// - 0x02–0x03: remaining_packets (big-endian u16)
/// - 0x04: protocol_type
/// - 0x05: data_size
/// - 0x06: command_class
/// - 0x07: command_id
/// - 0x08–0x57: arguments (80 bytes)
/// - 0x58: crc (XOR of bytes 2..88)
/// - 0x59: reserved
#[derive(Clone, Debug)]
pub struct RazerPacket {
    pub status: u8,
    pub transaction_id: u8,
    pub remaining_packets: u16,
    pub protocol_type: u8,
    pub data_size: u8,
    pub command_class: u8,
    pub command_id: u8,
    pub arguments: [u8; 80],
    pub crc: u8,
    pub reserved: u8,
}

impl RazerPacket {
    pub const DEFAULT_TRANSACTION_ID: u8 = 0x1F;

    pub fn new(command_class: u8, command_id: u8, data_size: u8) -> Self {
        Self {
            status: 0x00,
            transaction_id: Self::DEFAULT_TRANSACTION_ID,
            remaining_packets: 0,
            protocol_type: 0x00,
            data_size,
            command_class,
            command_id,
            arguments: [0u8; 80],
            crc: 0x00,
            reserved: 0x00,
        }
    }

    /// CRC = XOR of bytes at indices 2..88 (inclusive of 2, exclusive of 88)
    pub fn compute_crc(packet: &[u8; 90]) -> u8 {
        packet[2..88].iter().fold(0u8, |acc, &b| acc ^ b)
    }
}
