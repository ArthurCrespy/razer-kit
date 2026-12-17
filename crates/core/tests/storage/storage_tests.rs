use std::path::PathBuf;
use std::sync::Mutex;

use razer_kit_core::features::lighting::{ColorMode, LightingEffect, WaveDirection};
use razer_kit_core::storage::devices::{DeviceState, DeviceStore, KeyboardLayout};
use razer_kit_core::storage::settings::Settings;

// A single mutex guards HOME mutation so tests run sequentially
static ENV_LOCK: Mutex<()> = Mutex::new(());

struct TempHome {
    _guard: std::sync::MutexGuard<'static, ()>,
    dir: PathBuf,
    prev_home: Option<String>,
}

impl TempHome {
    fn new(tag: &str) -> Self {
        let guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("razer-kit-storage-test-{tag}-{nanos}"));
        std::fs::create_dir_all(&dir).unwrap();

        let prev_home = std::env::var("HOME").ok();
        std::env::set_var("HOME", &dir);

        Self {
            _guard: guard,
            dir,
            prev_home,
        }
    }
}

impl Drop for TempHome {
    fn drop(&mut self) {
        match &self.prev_home {
            Some(v) => std::env::set_var("HOME", v),
            None => std::env::remove_var("HOME"),
        }
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn settings_default_when_file_absent() {
    let _home = TempHome::new("settings-default");
    let s = Settings::load().expect("load should succeed");
    assert!(s.active_profile_id.is_none());
    assert!(!s.dont_ask_save_new_device);
}

#[test]
fn settings_round_trip_without_profile_id() {
    let _home = TempHome::new("settings-no-id");
    let original = Settings {
        active_profile_id: None,
        dont_ask_save_new_device: true,
        ..Settings::default()
    };
    original.save().expect("save should succeed");
    let loaded = Settings::load().expect("load should succeed");
    assert_eq!(loaded.active_profile_id, original.active_profile_id);
    assert_eq!(
        loaded.dont_ask_save_new_device,
        original.dont_ask_save_new_device
    );
}

#[test]
fn settings_round_trip_with_profile_id() {
    let _home = TempHome::new("settings-with-id");
    let id = uuid::Uuid::new_v4();
    let original = Settings {
        active_profile_id: Some(id),
        dont_ask_save_new_device: false,
        ..Settings::default()
    };
    original.save().expect("save should succeed");
    let loaded = Settings::load().expect("load should succeed");
    assert_eq!(loaded.active_profile_id, Some(id));
    assert!(!loaded.dont_ask_save_new_device);
}

#[test]
fn settings_save_overwrites_previous() {
    let _home = TempHome::new("settings-overwrite");
    let id1 = uuid::Uuid::new_v4();
    Settings {
        active_profile_id: Some(id1),
        dont_ask_save_new_device: false,
        ..Settings::default()
    }
    .save()
    .unwrap();

    let id2 = uuid::Uuid::new_v4();
    Settings {
        active_profile_id: Some(id2),
        dont_ask_save_new_device: true,
        ..Settings::default()
    }
    .save()
    .unwrap();

    let loaded = Settings::load().unwrap();
    assert_eq!(loaded.active_profile_id, Some(id2));
    assert!(loaded.dont_ask_save_new_device);
}

#[test]
fn settings_load_old_file_with_only_active_profile_id() {
    let _home = TempHome::new("settings-old-file");
    let id = uuid::Uuid::new_v4();
    let path = razer_kit_core::storage::settings_path().unwrap();
    std::fs::write(&path, format!(r#"{{"active_profile_id":"{id}"}}"#)).unwrap();
    let loaded = Settings::load().expect("old file must load");
    assert_eq!(
        loaded,
        Settings {
            active_profile_id: Some(id),
            ..Settings::default()
        }
    );
}

#[test]
fn settings_patch_and_reset_persist() {
    let _home = TempHome::new("settings-patch");
    let id = uuid::Uuid::new_v4();
    let mut s = Settings {
        active_profile_id: Some(id),
        ..Settings::default()
    };
    s.apply_patch(&razer_kit_core::storage::settings::SettingsPatch {
        hid_log: Some(true),
        ..Default::default()
    });
    s.save().unwrap();
    assert!(Settings::load().unwrap().hid_log);

    s.reset_preferences();
    s.save().unwrap();
    let loaded = Settings::load().unwrap();
    assert!(!loaded.hid_log);
    assert_eq!(loaded.active_profile_id, Some(id));
}

fn full_device_state() -> DeviceState {
    DeviceState {
        pid: 0x0257,
        name: "Razer Huntsman Mini".into(),
        firmware: Some("1.0.3".into()),
        serial: Some("XX1234567890".into()),
        last_lighting: Some(LightingEffect::Wave {
            direction: WaveDirection::LeftToRight,
            speed: 3,
        }),
        last_brightness: Some(200),
        last_dpi: Some((16_000, 16_000)),
        last_poll_rate: Some(1),
        keyboard_layout: KeyboardLayout::Iso,
        connected: true,
        last_seen: "2026-04-13T00:00:00Z".into(),
    }
}

fn minimal_device_state() -> DeviceState {
    DeviceState {
        pid: 0x00C0,
        name: "Razer Viper V3 Pro".into(),
        firmware: None,
        serial: None,
        last_lighting: None,
        last_brightness: None,
        last_dpi: None,
        last_poll_rate: None,
        keyboard_layout: KeyboardLayout::Ansi,
        connected: false,
        last_seen: "2026-04-13T01:00:00Z".into(),
    }
}

#[test]
fn device_store_default_when_file_absent() {
    let _home = TempHome::new("devices-default");
    let store = DeviceStore::load().expect("load should succeed");
    assert!(store.devices.is_empty());
}

#[test]
fn device_store_round_trip_two_devices() {
    let _home = TempHome::new("devices-round-trip");

    let full = full_device_state();
    let minimal = minimal_device_state();

    let mut store = DeviceStore::default();
    store.upsert(full.clone());
    store.upsert(minimal.clone());
    store.save().expect("save should succeed");

    let loaded = DeviceStore::load().expect("load should succeed");
    assert_eq!(loaded.devices.len(), 2);

    // Full device
    let f = loaded.get(0x0257).expect("full device should be present");
    assert_eq!(f.pid, full.pid);
    assert_eq!(f.name, full.name);
    assert_eq!(f.firmware, full.firmware);
    assert_eq!(f.serial, full.serial);
    assert_eq!(f.last_brightness, full.last_brightness);
    assert_eq!(f.last_dpi, full.last_dpi);
    assert_eq!(f.last_poll_rate, full.last_poll_rate);
    assert_eq!(f.keyboard_layout, KeyboardLayout::Iso);
    assert_eq!(f.connected, full.connected);
    assert_eq!(f.last_seen, full.last_seen);
    // Verify lighting effect variant survives round-trip
    assert!(matches!(
        f.last_lighting,
        Some(LightingEffect::Wave {
            direction: WaveDirection::LeftToRight,
            speed: 3
        })
    ));

    // Minimal device
    let m = loaded
        .get(0x00C0)
        .expect("minimal device should be present");
    assert_eq!(m.pid, minimal.pid);
    assert!(m.firmware.is_none());
    assert!(m.serial.is_none());
    assert!(m.last_lighting.is_none());
    assert!(m.last_dpi.is_none());
    assert!(!m.connected);
}

#[test]
fn device_store_upsert_replaces_existing() {
    let _home = TempHome::new("devices-upsert");

    let mut store = DeviceStore::default();
    store.upsert(full_device_state());
    store.save().unwrap();

    let mut store2 = DeviceStore::load().unwrap();
    let mut updated = full_device_state();
    updated.firmware = Some("2.0.0".into());
    updated.connected = false;
    store2.upsert(updated);
    store2.save().unwrap();

    let final_store = DeviceStore::load().unwrap();
    let d = final_store.get(0x0257).unwrap();
    assert_eq!(d.firmware.as_deref(), Some("2.0.0"));
    assert!(!d.connected);
    assert_eq!(final_store.devices.len(), 1);
}

#[test]
fn device_store_set_connected_updates_fields() {
    let _home = TempHome::new("devices-set-connected");

    let mut store = DeviceStore::default();
    store.upsert(full_device_state());

    store.set_connected(0x0257, false, "2026-04-13T12:00:00Z".into());

    let d = store.get(0x0257).unwrap();
    assert!(!d.connected);
    assert_eq!(d.last_seen, "2026-04-13T12:00:00Z");
}

#[test]
fn device_store_set_connected_noop_for_unknown_pid() {
    let _home = TempHome::new("devices-noop");
    let mut store = DeviceStore::default();
    // Should not panic on an unknown PID
    store.set_connected(0xDEAD, true, "2026-04-13T00:00:00Z".into());
    assert!(store.devices.is_empty());
}

#[test]
fn device_store_remove_forgets_one_device() {
    let _home = TempHome::new("devices-remove");
    let mut store = DeviceStore::default();
    store.upsert(full_device_state());
    store.upsert(minimal_device_state());

    assert!(store.remove(0x0257));
    assert!(!store.remove(0x0257));
    store.save().unwrap();

    let loaded = DeviceStore::load().unwrap();
    assert!(loaded.get(0x0257).is_none());
    assert!(loaded.get(0x00C0).is_some());
}

#[test]
fn device_store_keyboard_layout_is_per_device() {
    let _home = TempHome::new("devices-layout");
    let mut store = DeviceStore::default();
    let mut first = full_device_state();
    first.keyboard_layout = KeyboardLayout::Ansi;
    store.upsert(first);
    store.upsert(minimal_device_state());

    assert!(store.set_keyboard_layout(0x0257, KeyboardLayout::Iso));
    store.save().unwrap();

    let loaded = DeviceStore::load().unwrap();
    let changed = loaded.get(0x0257).unwrap();
    assert_eq!(changed.keyboard_layout, KeyboardLayout::Iso);
    assert_eq!(changed.last_seen, "2026-04-13T00:00:00Z");
    assert_eq!(
        loaded.get(0x00C0).unwrap().keyboard_layout,
        KeyboardLayout::Ansi
    );
}

#[test]
fn device_store_keyboard_layout_rejects_unknown_pid() {
    let mut store = DeviceStore::default();
    assert!(!store.set_keyboard_layout(0xDEAD, KeyboardLayout::Iso));
    assert!(store.devices.is_empty());
}

#[test]
fn device_store_old_file_without_layout_loads_as_ansi() {
    let store: DeviceStore = serde_json::from_str(
        r#"{"0x0257":{"pid":599,"name":"Razer Huntsman Mini","connected":false,"last_seen":"1"}}"#,
    )
    .unwrap();
    assert_eq!(
        store.get(0x0257).unwrap().keyboard_layout,
        KeyboardLayout::Ansi
    );
}

#[test]
fn device_store_lighting_effects_round_trip() {
    let _home = TempHome::new("devices-effects");

    let effects: &[LightingEffect] = &[
        LightingEffect::Static { r: 0, g: 255, b: 0 },
        LightingEffect::Spectrum { speed: 3 },
        LightingEffect::Breathing {
            mode: ColorMode::Dual,
            speed: 1,
            r1: 255,
            g1: 0,
            b1: 0,
            r2: 0,
            g2: 0,
            b2: 255,
        },
        LightingEffect::None,
    ];

    for (i, effect) in effects.iter().enumerate() {
        let pid = 0x0100u16 + i as u16;
        let state = DeviceState {
            pid,
            name: format!("Device {i}"),
            firmware: None,
            serial: None,
            last_lighting: Some(effect.clone()),
            last_brightness: None,
            last_dpi: None,
            last_poll_rate: None,
            keyboard_layout: KeyboardLayout::default(),
            connected: false,
            last_seen: "2026-04-13T00:00:00Z".into(),
        };
        let mut store = DeviceStore::default();
        store.upsert(state);
        store.save().unwrap();
        let loaded = DeviceStore::load().unwrap();
        let d = loaded.get(pid).unwrap();
        assert_eq!(d.last_lighting.as_ref(), Some(effect));
    }
}
