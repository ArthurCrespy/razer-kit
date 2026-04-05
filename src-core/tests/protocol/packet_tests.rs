use razer_kit_core::protocol::packet::RazerPacket;

#[test]
fn test_packet_new() {
    let p = RazerPacket::new(0x0F, 0x02, 0x08);
    assert_eq!(p.status, 0x00);
    assert_eq!(p.transaction_id, 0x1F);
    assert_eq!(p.remaining_packets, 0);
    assert_eq!(p.protocol_type, 0x00);
    assert_eq!(p.data_size, 0x08);
    assert_eq!(p.command_class, 0x0F);
    assert_eq!(p.command_id, 0x02);
    assert_eq!(p.arguments, [0u8; 80]);
}

#[test]
fn test_packet_serialize_size() {
    let p = RazerPacket::new(0x0F, 0x02, 0x08);
    let buf = p.serialize();
    assert_eq!(buf[1], 0x1F, "transaction_id at offset 1");
    assert_eq!(buf[5], 0x08, "data_size at offset 5");
    assert_eq!(buf[6], 0x0F, "command_class at offset 6");
    assert_eq!(buf[7], 0x02, "command_id at offset 7");
}

#[test]
fn test_packet_crc_computation() {
    let mut p = RazerPacket::new(0x0F, 0x02, 0x08);
    p.arguments[0] = 0x01;
    p.arguments[1] = 0x01;
    p.arguments[2] = 0x01;
    p.arguments[5] = 0x00;
    p.arguments[6] = 0xFF;
    p.arguments[7] = 0x00;

    let buf = p.serialize();

    let expected_crc: u8 = buf[2..88].iter().fold(0u8, |acc, &b| acc ^ b);
    assert_eq!(
        buf[88], expected_crc,
        "CRC byte at offset 88 must match XOR of bytes 2..88"
    );
}

#[test]
fn test_packet_crc_verification() {
    let mut p = RazerPacket::new(0x0F, 0x02, 0x08);
    p.arguments[0] = 0x01;
    p.arguments[1] = 0x01;
    p.arguments[2] = 0x01;
    p.arguments[5] = 0x00;
    p.arguments[6] = 0xFF;
    p.arguments[7] = 0x00;

    let buf = p.serialize();
    let p2 = RazerPacket::from_bytes(&buf);
    assert!(
        p2.verify_crc(),
        "verify_crc must return true for a correctly serialized packet"
    );
}

#[test]
fn test_packet_roundtrip() {
    let mut p = RazerPacket::new(0x0F, 0x02, 0x08);
    p.arguments[0] = 0x01;
    p.arguments[3] = 0xAB;
    p.arguments[79] = 0xCD;

    let buf1 = p.serialize();
    let p2 = RazerPacket::from_bytes(&buf1);
    let buf2 = p2.serialize();

    assert_eq!(
        buf1, buf2,
        "re-serializing a round-tripped packet must produce the same bytes"
    );
}

#[test]
fn test_packet_zero_args() {
    let p = RazerPacket::new(0x00, 0x81, 0x02);
    let buf = p.serialize();
    let p2 = RazerPacket::from_bytes(&buf);
    assert!(p2.verify_crc(), "zero-argument packet CRC must verify");
}

#[test]
fn test_packet_full_args() {
    let mut p = RazerPacket::new(0x0F, 0x02, 0x50);
    for (i, byte) in p.arguments.iter_mut().enumerate() {
        *byte = i as u8;
    }
    let buf = p.serialize();
    let p2 = RazerPacket::from_bytes(&buf);
    assert!(p2.verify_crc(), "full-arguments packet CRC must verify");
}
