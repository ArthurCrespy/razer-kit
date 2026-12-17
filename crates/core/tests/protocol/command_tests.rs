use razer_kit_core::protocol::command::{BACKLIGHT_LED, LOGO_LED, NOSTORE, SCROLL_LED, VARSTORE};
use razer_kit_core::protocol::packet::RazerPacket;

fn crc_valid(buf: &[u8; 90]) -> bool {
    let computed = buf[2..88].iter().fold(0u8, |acc, &b| acc ^ b);
    computed == buf[88]
}

#[test]
fn test_ext_effect_static_green() {
    let pkt = RazerPacket::ext_effect_static(VARSTORE, BACKLIGHT_LED, 0, 0xFF, 0);
    let buf = pkt.serialize();
    assert_eq!(buf[5], 0x09, "data_size");
    assert_eq!(buf[6], 0x0F, "command_class");
    assert_eq!(buf[7], 0x02, "command_id");
    assert_eq!(buf[8], 0x01, "args[0] store=VARSTORE");
    assert_eq!(buf[9], 0x05, "args[1] led=BACKLIGHT_LED");
    assert_eq!(buf[10], 0x01, "args[2] effect type static");
    assert_eq!(buf[13], 0x01, "args[5] colour count");
    assert_eq!(buf[14], 0x00, "args[6] r=0");
    assert_eq!(buf[15], 0xFF, "args[7] g=0xFF");
    assert_eq!(buf[16], 0x00, "args[8] b=0");
    assert!(crc_valid(&buf), "CRC must be valid");
}

#[test]
fn test_ext_effect_static_crc_nostore() {
    let pkt = RazerPacket::ext_effect_static(NOSTORE, SCROLL_LED, 0xFF, 0, 0);
    let buf = pkt.serialize();
    assert_eq!(buf[6], 0x0F);
    assert_eq!(buf[7], 0x02);
    assert_eq!(buf[8], NOSTORE);
    assert_eq!(buf[9], SCROLL_LED);
    assert_eq!(buf[14], 0xFF);
    assert!(crc_valid(&buf));
}

#[test]
fn test_ext_effect_breathing_single() {
    let pkt =
        RazerPacket::ext_effect_breathing(VARSTORE, BACKLIGHT_LED, 1, 0xAA, 0xBB, 0xCC, 0, 0, 0);
    let buf = pkt.serialize();
    assert_eq!(buf[5], 0x09, "data_size for single breathing");
    assert_eq!(buf[6], 0x0F);
    assert_eq!(buf[7], 0x02);
    assert_eq!(buf[10], 0x02, "args[2] effect type=breathing");
    assert_eq!(buf[11], 0x01, "args[3] colour count");
    assert_eq!(buf[13], 0x01, "args[5] colour count");
    assert_eq!(buf[14], 0xAA, "args[6] r1");
    assert_eq!(buf[15], 0xBB, "args[7] g1");
    assert_eq!(buf[16], 0xCC, "args[8] b1");
    assert_eq!(buf[17], 0x00, "args[9] r2 must be 0");
    assert_eq!(buf[18], 0x00, "args[10] g2 must be 0");
    assert_eq!(buf[19], 0x00, "args[11] b2 must be 0");
    assert!(crc_valid(&buf));
}

#[test]
fn test_ext_effect_breathing_dual() {
    let pkt = RazerPacket::ext_effect_breathing(
        VARSTORE,
        BACKLIGHT_LED,
        2,
        0x11,
        0x22,
        0x33,
        0x44,
        0x55,
        0x66,
    );
    let buf = pkt.serialize();
    assert_eq!(buf[5], 0x0C, "data_size for dual breathing");
    assert_eq!(buf[11], 0x02, "args[3] colour count");
    assert_eq!(buf[13], 0x02, "args[5] colour count");
    assert_eq!(buf[14], 0x11, "r1");
    assert_eq!(buf[15], 0x22, "g1");
    assert_eq!(buf[16], 0x33, "b1");
    assert_eq!(buf[17], 0x44, "r2");
    assert_eq!(buf[18], 0x55, "g2");
    assert_eq!(buf[19], 0x66, "b2");
    assert!(crc_valid(&buf));
}

#[test]
fn test_ext_effect_breathing_random() {
    let pkt = RazerPacket::ext_effect_breathing(
        VARSTORE,
        BACKLIGHT_LED,
        3,
        0xFF,
        0xFF,
        0xFF,
        0xFF,
        0xFF,
        0xFF,
    );
    let buf = pkt.serialize();
    assert_eq!(buf[5], 0x06, "data_size for random breathing");
    assert_eq!(buf[14], 0x00, "r1 must be 0 for random");
    assert_eq!(buf[17], 0x00, "r2 must be 0 for random");
    assert!(crc_valid(&buf));
}

#[test]
fn test_ext_effect_spectrum() {
    let pkt = RazerPacket::ext_effect_spectrum(VARSTORE, BACKLIGHT_LED);
    let buf = pkt.serialize();
    assert_eq!(buf[5], 0x06, "data_size");
    assert_eq!(buf[6], 0x0F);
    assert_eq!(buf[7], 0x02);
    assert_eq!(buf[10], 0x03, "args[2] effect type=spectrum");
    assert!(crc_valid(&buf));
}

#[test]
fn test_ext_effect_wave() {
    let pkt = RazerPacket::ext_effect_wave(VARSTORE, BACKLIGHT_LED, 1, 0x50);
    let buf = pkt.serialize();
    assert_eq!(buf[5], 0x06, "data_size");
    assert_eq!(buf[6], 0x0F);
    assert_eq!(buf[7], 0x02);
    assert_eq!(buf[10], 0x04, "args[2] effect type=wave");
    assert_eq!(buf[11], 1, "args[3] direction=1");
    assert_eq!(buf[12], 0x50, "args[4] speed");
    assert!(crc_valid(&buf));
}

#[test]
fn test_ext_effect_reactive() {
    let pkt = RazerPacket::ext_effect_reactive(VARSTORE, BACKLIGHT_LED, 2, 0xDE, 0xAD, 0xBE);
    let buf = pkt.serialize();
    assert_eq!(buf[5], 0x09, "data_size");
    assert_eq!(buf[6], 0x0F);
    assert_eq!(buf[7], 0x02);
    assert_eq!(buf[10], 0x05, "args[2] effect type=reactive");
    assert_eq!(buf[11], 0, "args[3] unused");
    assert_eq!(buf[12], 2, "args[4] speed");
    assert_eq!(buf[13], 0x01, "args[5] colour count");
    assert_eq!(buf[14], 0xDE, "args[6] r");
    assert_eq!(buf[15], 0xAD, "args[7] g");
    assert_eq!(buf[16], 0xBE, "args[8] b");
    assert!(crc_valid(&buf));
}

#[test]
fn test_ext_effect_starlight_single() {
    let pkt =
        RazerPacket::ext_effect_starlight(VARSTORE, BACKLIGHT_LED, 3, 1, 0xAA, 0xBB, 0xCC, 0, 0, 0);
    let buf = pkt.serialize();
    assert_eq!(buf[5], 0x09, "data_size for single starlight");
    assert_eq!(buf[10], 0x07, "args[2] effect type=starlight");
    assert_eq!(buf[12], 3, "args[4] speed");
    assert_eq!(buf[13], 0x01, "args[5] colour count");
    assert_eq!(buf[14], 0xAA, "args[6] r1");
    assert_eq!(buf[15], 0xBB, "args[7] g1");
    assert_eq!(buf[16], 0xCC, "args[8] b1");
    assert_eq!(buf[17], 0x00, "r2 must be 0 for single");
    assert!(crc_valid(&buf));
}

#[test]
fn test_ext_effect_starlight_dual() {
    let pkt = RazerPacket::ext_effect_starlight(
        VARSTORE,
        BACKLIGHT_LED,
        1,
        2,
        0x11,
        0x22,
        0x33,
        0x44,
        0x55,
        0x66,
    );
    let buf = pkt.serialize();
    assert_eq!(buf[5], 0x0C, "data_size for dual starlight");
    assert_eq!(buf[12], 1, "args[4] speed");
    assert_eq!(buf[13], 0x02, "args[5] colour count");
    assert_eq!(buf[14], 0x11, "r1");
    assert_eq!(buf[17], 0x44, "r2");
    assert_eq!(buf[18], 0x55, "g2");
    assert_eq!(buf[19], 0x66, "b2");
    assert!(crc_valid(&buf));
}

#[test]
fn test_ext_effect_starlight_random() {
    let pkt = RazerPacket::ext_effect_starlight(VARSTORE, BACKLIGHT_LED, 2, 3, 0, 0, 0, 0, 0, 0);
    let buf = pkt.serialize();
    assert_eq!(buf[5], 0x06, "data_size for random starlight");
    assert_eq!(buf[13], 0x00, "no r1 for random");
    assert!(crc_valid(&buf));
}

#[test]
fn test_ext_effect_none() {
    let pkt = RazerPacket::ext_effect_none(VARSTORE, BACKLIGHT_LED);
    let buf = pkt.serialize();
    assert_eq!(buf[5], 0x06, "data_size");
    assert_eq!(buf[6], 0x0F);
    assert_eq!(buf[7], 0x02);
    assert_eq!(buf[10], 0x00, "args[2] effect type=none");
    assert!(crc_valid(&buf));
}

#[test]
fn test_ext_set_brightness() {
    for &level in &[0u8, 128, 255] {
        let pkt = RazerPacket::ext_set_brightness(VARSTORE, BACKLIGHT_LED, level);
        let buf = pkt.serialize();
        assert_eq!(buf[5], 0x03, "data_size level={level}");
        assert_eq!(buf[6], 0x0F, "class level={level}");
        assert_eq!(buf[7], 0x04, "id level={level}");
        assert_eq!(buf[8], VARSTORE, "args[0] store level={level}");
        assert_eq!(buf[9], BACKLIGHT_LED, "args[1] led level={level}");
        assert_eq!(buf[10], level, "args[2] brightness level");
        assert!(crc_valid(&buf), "CRC level={level}");
    }
}

#[test]
fn test_ext_get_brightness() {
    let pkt = RazerPacket::ext_get_brightness(VARSTORE, BACKLIGHT_LED);
    let buf = pkt.serialize();
    assert_eq!(buf[5], 0x03, "data_size");
    assert_eq!(buf[6], 0x0F);
    assert_eq!(buf[7], 0x84);
    assert_eq!(buf[8], VARSTORE);
    assert_eq!(buf[9], BACKLIGHT_LED);
    assert!(crc_valid(&buf));
}

#[test]
fn test_ext_custom_frame_row() {
    let rgb_data: Vec<u8> = (0..12).collect();
    let pkt = RazerPacket::ext_custom_frame_row(2, 0, 3, &rgb_data);
    let buf = pkt.serialize();
    assert_eq!(buf[5], 17, "data_size");
    assert_eq!(buf[6], 0x0F);
    assert_eq!(buf[7], 0x03);
    assert_eq!(buf[8], 0, "args[0] left at 0");
    assert_eq!(buf[9], 0, "args[1] left at 0");
    assert_eq!(buf[10], 2, "args[2] row");
    assert_eq!(buf[11], 0, "args[3] start_col");
    assert_eq!(buf[12], 3, "args[4] end_col");
    for i in 0..12 {
        assert_eq!(buf[13 + i], i as u8, "rgb_data[{i}]");
    }
    assert!(crc_valid(&buf));
}

#[test]
fn test_ext_custom_frame_apply() {
    let pkt = RazerPacket::ext_custom_frame_apply();
    let buf = pkt.serialize();
    assert_eq!(buf[5], 0x0C, "data_size");
    assert_eq!(buf[6], 0x0F);
    assert_eq!(buf[7], 0x02);
    assert_eq!(buf[8], 0, "args[0]");
    assert_eq!(buf[9], 0, "args[1]");
    assert_eq!(buf[10], 0x08, "args[2] effect type=custom frame");
    assert!(crc_valid(&buf));
}

#[test]
fn test_get_firmware_version() {
    let pkt = RazerPacket::get_firmware_version();
    let buf = pkt.serialize();
    assert_eq!(buf[5], 0x02);
    assert_eq!(buf[6], 0x00);
    assert_eq!(buf[7], 0x81);
    assert!(crc_valid(&buf));
}

#[test]
fn test_get_serial_number() {
    let pkt = RazerPacket::get_serial_number();
    let buf = pkt.serialize();
    assert_eq!(buf[5], 0x16);
    assert_eq!(buf[6], 0x00);
    assert_eq!(buf[7], 0x82);
    assert!(crc_valid(&buf));
}

#[test]
fn test_get_device_mode() {
    let pkt = RazerPacket::get_device_mode();
    let buf = pkt.serialize();
    assert_eq!(buf[5], 0x02);
    assert_eq!(buf[6], 0x00);
    assert_eq!(buf[7], 0x84);
    assert!(crc_valid(&buf));
}

#[test]
fn test_set_device_mode() {
    let pkt = RazerPacket::set_device_mode(0x03, 0x00);
    let buf = pkt.serialize();
    assert_eq!(buf[5], 0x02);
    assert_eq!(buf[6], 0x00);
    assert_eq!(buf[7], 0x04);
    assert_eq!(buf[8], 0x03, "args[0] mode");
    assert_eq!(buf[9], 0x00, "args[1] param");
    assert!(crc_valid(&buf));
}

#[test]
fn test_set_poll_rate() {
    let pkt = RazerPacket::set_poll_rate(0x01);
    let buf = pkt.serialize();
    assert_eq!(buf[5], 0x01);
    assert_eq!(buf[6], 0x00);
    assert_eq!(buf[7], 0x05);
    assert_eq!(buf[8], 0x01, "args[0] rate");
    assert!(crc_valid(&buf));
}

#[test]
fn test_get_poll_rate() {
    let pkt = RazerPacket::get_poll_rate();
    let buf = pkt.serialize();
    assert_eq!(buf[5], 0x01);
    assert_eq!(buf[6], 0x00);
    assert_eq!(buf[7], 0x85);
    assert!(crc_valid(&buf));
}

#[test]
fn test_set_dpi_xy_encoding() {
    let pkt = RazerPacket::set_dpi_xy(16000, 16000);
    let buf = pkt.serialize();
    assert_eq!(buf[6], 0x04, "command_class");
    assert_eq!(buf[7], 0x05, "command_id");
    assert_eq!(buf[5], 0x07, "data_size");
    assert_eq!(buf[8], 0x00, "args[0]");
    assert_eq!(buf[9], 0x3E, "dpi_x high byte");
    assert_eq!(buf[10], 0x80, "dpi_x low byte");
    assert_eq!(buf[11], 0x3E, "dpi_y high byte");
    assert_eq!(buf[12], 0x80, "dpi_y low byte");
    assert!(crc_valid(&buf));
}

#[test]
fn test_set_dpi_xy_low_value() {
    let pkt = RazerPacket::set_dpi_xy(800, 1600);
    let buf = pkt.serialize();
    assert_eq!(buf[9], 0x03, "dpi_x hi");
    assert_eq!(buf[10], 0x20, "dpi_x lo");
    assert_eq!(buf[11], 0x06, "dpi_y hi");
    assert_eq!(buf[12], 0x40, "dpi_y lo");
    assert!(crc_valid(&buf));
}

#[test]
fn test_get_dpi_xy() {
    let pkt = RazerPacket::get_dpi_xy();
    let buf = pkt.serialize();
    assert_eq!(buf[5], 0x07);
    assert_eq!(buf[6], 0x04);
    assert_eq!(buf[7], 0x85);
    assert_eq!(buf[8], 0x00, "args[0]");
    assert!(crc_valid(&buf));
}

#[test]
fn test_set_dpi_stages() {
    let stages = [(800u16, 800u16), (1600, 1600), (3200, 3200)];
    let pkt = RazerPacket::set_dpi_stages(1, &stages);
    let buf = pkt.serialize();
    assert_eq!(buf[5], 0x26, "data_size");
    assert_eq!(buf[6], 0x04);
    assert_eq!(buf[7], 0x06);
    assert_eq!(buf[8], 0x00, "args[0]");
    assert_eq!(buf[9], 2, "args[1] active_stage+1 (1-indexed) = 2");
    assert_eq!(buf[10], 3, "args[2] stage count");

    assert_eq!(buf[11], 0, "stage 1 number, 0-indexed");
    let dpi1 = u16::from_be_bytes([buf[12], buf[13]]);
    assert_eq!(dpi1, 800, "stage 1 dpi_x");
    let dpi1y = u16::from_be_bytes([buf[14], buf[15]]);
    assert_eq!(dpi1y, 800, "stage 1 dpi_y");

    assert_eq!(buf[18], 1, "stage 2 number, 0-indexed");
    let dpi2 = u16::from_be_bytes([buf[19], buf[20]]);
    assert_eq!(dpi2, 1600, "stage 2 dpi_x");

    assert_eq!(buf[25], 2, "stage 3 number, 0-indexed");
    let dpi3 = u16::from_be_bytes([buf[26], buf[27]]);
    assert_eq!(dpi3, 3200, "stage 3 dpi_x");

    assert!(crc_valid(&buf));
}

#[test]
fn test_get_battery_level() {
    let pkt = RazerPacket::get_battery_level();
    let buf = pkt.serialize();
    assert_eq!(buf[5], 0x02);
    assert_eq!(buf[6], 0x07);
    assert_eq!(buf[7], 0x80);
    assert_eq!(buf[8], 0x00, "args[0]");
    assert!(crc_valid(&buf));
}

#[test]
fn test_get_charging_status() {
    let pkt = RazerPacket::get_charging_status();
    let buf = pkt.serialize();
    assert_eq!(buf[5], 0x02);
    assert_eq!(buf[6], 0x07);
    assert_eq!(buf[7], 0x84);
    assert_eq!(buf[8], 0x00, "args[0]");
    assert!(crc_valid(&buf));
}

#[test]
fn test_set_scroll_mode() {
    let pkt = RazerPacket::set_scroll_mode(0x01);
    let buf = pkt.serialize();
    assert_eq!(buf[5], 0x02);
    assert_eq!(buf[6], 0x02);
    assert_eq!(buf[7], 0x14);
    assert_eq!(buf[8], 0x00, "args[0]");
    assert_eq!(buf[9], 0x01, "args[1] mode");
    assert!(crc_valid(&buf));
}

#[test]
fn test_set_scroll_acceleration() {
    let pkt = RazerPacket::set_scroll_acceleration(0x01);
    let buf = pkt.serialize();
    assert_eq!(buf[5], 0x02);
    assert_eq!(buf[6], 0x02);
    assert_eq!(buf[7], 0x16);
    assert_eq!(buf[8], 0x00, "args[0]");
    assert_eq!(buf[9], 0x01, "args[1] enabled");
    assert!(crc_valid(&buf));
}

#[test]
fn test_set_scroll_smart_reel() {
    let pkt = RazerPacket::set_scroll_smart_reel(0x01);
    let buf = pkt.serialize();
    assert_eq!(buf[5], 0x02);
    assert_eq!(buf[6], 0x02);
    assert_eq!(buf[7], 0x17);
    assert_eq!(buf[8], 0x00, "args[0]");
    assert_eq!(buf[9], 0x01, "args[1] enabled");
    assert!(crc_valid(&buf));
}

#[test]
fn test_constants() {
    assert_eq!(VARSTORE, 0x01);
    assert_eq!(NOSTORE, 0x00);
    assert_eq!(BACKLIGHT_LED, 0x05);
    assert_eq!(SCROLL_LED, 0x01);
    assert_eq!(LOGO_LED, 0x04);
}
