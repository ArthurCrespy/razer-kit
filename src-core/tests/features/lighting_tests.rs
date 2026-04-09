use razer_kit_core::features::frame::{KeyboardFrame, RgbColor, FRAME_COLS, FRAME_ROWS};
use razer_kit_core::features::lighting::{ColorMode, LightingEffect, WaveDirection};
use razer_kit_core::protocol::command::{BACKLIGHT_LED, VARSTORE};

fn crc_valid(buf: &[u8; 90]) -> bool {
    let computed = buf[2..88].iter().fold(0u8, |acc, &b| acc ^ b);
    computed == buf[88]
}

#[test]
fn effect_static_to_packet_matches_raw_command() {
    let effect = LightingEffect::Static {
        r: 0x12,
        g: 0x34,
        b: 0x56,
    };
    let from_effect = effect.to_packet(VARSTORE, BACKLIGHT_LED).serialize();
    let from_raw = razer_kit_core::protocol::packet::RazerPacket::ext_effect_static(
        VARSTORE,
        BACKLIGHT_LED,
        0x12,
        0x34,
        0x56,
    )
    .serialize();
    assert_eq!(from_effect, from_raw);
    assert!(crc_valid(&from_effect));
}

#[test]
fn effect_breathing_dual_encodes_both_colours() {
    let effect = LightingEffect::Breathing {
        mode: ColorMode::Dual,
        r1: 0xAA,
        g1: 0xBB,
        b1: 0xCC,
        r2: 0x11,
        g2: 0x22,
        b2: 0x33,
    };
    let buf = effect.to_packet(VARSTORE, BACKLIGHT_LED).serialize();
    assert_eq!(buf[5], 0x0B, "data_size for dual breathing");
    assert_eq!(buf[10], 0x02, "effect type = breathing");
    assert_eq!([buf[13], buf[14], buf[15]], [0xAA, 0xBB, 0xCC]);
    assert_eq!([buf[16], buf[17], buf[18]], [0x11, 0x22, 0x33]);
    assert!(crc_valid(&buf));
}

#[test]
fn effect_wave_encodes_direction_and_speed() {
    let effect = LightingEffect::Wave {
        direction: WaveDirection::RightToLeft,
        speed: 0x20,
    };
    let buf = effect.to_packet(VARSTORE, BACKLIGHT_LED).serialize();
    assert_eq!(buf[10], 0x03, "effect type = wave");
    assert_eq!(buf[11], 0x02, "direction = right-to-left");
    assert_eq!(buf[12], 0x20, "speed");
    assert!(crc_valid(&buf));
}

#[test]
fn effect_none_and_spectrum_have_fixed_payload() {
    let none = LightingEffect::None
        .to_packet(VARSTORE, BACKLIGHT_LED)
        .serialize();
    assert_eq!(none[10], 0x00);
    assert!(crc_valid(&none));

    let spectrum = LightingEffect::Spectrum
        .to_packet(VARSTORE, BACKLIGHT_LED)
        .serialize();
    assert_eq!(spectrum[10], 0x04);
    assert!(crc_valid(&spectrum));
}

#[test]
fn effect_roundtrips_through_serde_json() {
    let effect = LightingEffect::Starlight {
        mode: ColorMode::Dual,
        speed: 0x03,
        r1: 1,
        g1: 2,
        b1: 3,
        r2: 4,
        g2: 5,
        b2: 6,
    };
    let json = serde_json::to_string(&effect).expect("serialize");
    let back: LightingEffect = serde_json::from_str(&json).expect("deserialize");
    assert_eq!(effect, back);
}

#[test]
fn frame_new_is_all_black() {
    let frame = KeyboardFrame::new();
    for row in 0..FRAME_ROWS as u8 {
        for col in 0..FRAME_COLS as u8 {
            assert_eq!(frame.get_key(row, col), Some(RgbColor::BLACK));
        }
    }
}

#[test]
fn frame_set_key_and_set_all() {
    let mut frame = KeyboardFrame::new();
    let red = RgbColor::new(0xFF, 0, 0);
    frame.set_key(2, 5, red);
    assert_eq!(frame.get_key(2, 5), Some(red));
    assert_eq!(frame.get_key(2, 6), Some(RgbColor::BLACK));

    let blue = RgbColor::new(0, 0, 0xFF);
    frame.set_all(blue);
    assert_eq!(frame.get_key(0, 0), Some(blue));
    assert_eq!(frame.get_key(5, 21), Some(blue));
}

#[test]
fn frame_out_of_range_is_ignored() {
    let mut frame = KeyboardFrame::new();
    frame.set_key(99, 99, RgbColor::new(1, 2, 3));
    assert_eq!(frame.get_key(99, 99), None);
}
