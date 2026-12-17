use std::path::PathBuf;
use std::sync::Mutex;

use razer_kit_core::features::lighting::{ColorMode, KeyColor, LightingEffect};
use razer_kit_core::features::mapping::{KeyAction, KeyCode, KeyMapping, Layer};
use razer_kit_core::profile::manager::ProfileManager;
use razer_kit_core::profile::profile::{DeviceProfile, Profile};
use razer_kit_core::profile::{storage, transfer};

static ENV_LOCK: Mutex<()> = Mutex::new(());

struct TempHome {
    _guard: std::sync::MutexGuard<'static, ()>,
    dir: PathBuf,
    prev_xdg: Option<String>,
    prev_home: Option<String>,
}

impl TempHome {
    fn new(tag: &str) -> Self {
        let guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("razer-kit-test-{tag}-{nanos}"));
        std::fs::create_dir_all(&dir).unwrap();

        let prev_xdg = std::env::var("XDG_CONFIG_HOME").ok();
        let prev_home = std::env::var("HOME").ok();

        std::env::set_var("XDG_CONFIG_HOME", &dir);
        std::env::set_var("HOME", &dir);

        Self {
            _guard: guard,
            dir,
            prev_xdg,
            prev_home,
        }
    }
}

impl Drop for TempHome {
    fn drop(&mut self) {
        match &self.prev_xdg {
            Some(v) => std::env::set_var("XDG_CONFIG_HOME", v),
            None => std::env::remove_var("XDG_CONFIG_HOME"),
        }
        match &self.prev_home {
            Some(v) => std::env::set_var("HOME", v),
            None => std::env::remove_var("HOME"),
        }
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn sample_device_profile(pid: u16) -> DeviceProfile {
    DeviceProfile {
        pid,
        lighting: LightingEffect::Breathing {
            mode: ColorMode::Dual,
            speed: 3,
            r1: 0x00,
            g1: 0xFF,
            b1: 0x00,
            r2: 0xFF,
            g2: 0x00,
            b2: 0x00,
        },
        brightness: 200,
        dpi_x: Some(16000),
        dpi_y: Some(16000),
        poll_rate: Some(0x01),
        key_mappings: vec![KeyMapping {
            source: KeyCode("CapsLock".into()),
            action: KeyAction::Keystroke(KeyCode("Escape".into())),
            layer: Layer::Hypershift,
        }],
        macros: Vec::new(),
        hypershift_key: Some(KeyCode("Function".into())),
        custom_keys: Vec::new(),
    }
}

fn sample_profile_two_devices() -> Profile {
    let mut p = Profile::new("Gaming");
    p.devices.insert(0x0257, sample_device_profile(0x0257));
    p.devices.insert(0x00C0, sample_device_profile(0x00C0));
    p
}

#[test]
fn new_profile_has_uuid_id_and_timestamps() {
    let p = Profile::new("test");
    // Uuid is non-nil
    assert_ne!(p.id, uuid::Uuid::nil());
    assert!(!p.created_at.is_empty());
    assert_eq!(p.created_at, p.updated_at);
    assert!(p.devices.is_empty());
}

#[test]
fn touch_updates_updated_at() {
    let mut p = Profile::new("t");
    p.updated_at = "0".to_string();
    p.touch();
    let secs: u64 = p.updated_at.parse().expect("unix-seconds timestamp");
    assert!(
        secs > 0,
        "touch must refresh updated_at, got {}",
        p.updated_at
    );
}

#[test]
fn new_with_device_produces_one_entry() {
    let p = ProfileManager::new_with_device("Solo", 0x0257);
    assert_eq!(p.devices.len(), 1);
    let dp = p.devices.get(&0x0257).expect("entry for pid 0x0257");
    assert_eq!(dp.pid, 0x0257);
    assert_eq!(dp.brightness, 255);
}

#[test]
fn default_for_has_spectrum_and_full_brightness() {
    let dp = DeviceProfile::default_for(0x00C0);
    assert_eq!(dp.pid, 0x00C0);
    assert!(matches!(dp.lighting, LightingEffect::Spectrum { .. }));
    assert_eq!(dp.brightness, 255);
    assert!(dp.dpi_x.is_none());
    assert!(dp.key_mappings.is_empty());
    assert!(dp.hypershift_key.is_none());
}

#[test]
fn device_profile_without_hypershift_fields_loads() {
    let json = r#"{
        "pid": 599,
        "lighting": { "type": "spectrum" },
        "brightness": 255,
        "key_mappings": [
            { "source": "CapsLock", "action": { "keystroke": "Escape" } }
        ]
    }"#;
    let dp: DeviceProfile = serde_json::from_str(json).unwrap();
    assert!(dp.hypershift_key.is_none());
    assert!(dp.custom_keys.is_empty());
    assert_eq!(dp.key_mappings[0].layer, Layer::Standard);
}

#[test]
fn hypershift_key_and_layer_survive_roundtrip() {
    let dp = sample_device_profile(0x0257);
    let back: DeviceProfile = serde_json::from_str(&serde_json::to_string(&dp).unwrap()).unwrap();
    assert_eq!(back.hypershift_key, Some(KeyCode("Function".into())));
    assert_eq!(back.key_mappings[0].layer, Layer::Hypershift);
}

#[test]
fn previewed_mappings_only_replace_those_of_their_device() {
    let mut profile = Profile::new("preview");
    for pid in [1, 2] {
        profile.devices.insert(pid, sample_device_profile(pid));
    }
    let other = profile.devices[&2].key_mappings.clone();
    profile.set_remap(1, Vec::new(), Vec::new(), None);
    assert!(profile.devices[&1].key_mappings.is_empty());
    assert_eq!(profile.devices[&2].key_mappings, other);
    assert_eq!(
        profile.devices[&1].brightness,
        sample_device_profile(1).brightness
    );
}

#[test]
fn painted_keys_survive_other_effects_and_the_disk() {
    let keys = vec![KeyColor {
        row: 1,
        col: 2,
        r: 3,
        g: 4,
        b: 5,
    }];
    let mut dp = DeviceProfile::default_for(0x0257);
    dp.set_lighting(LightingEffect::Custom { keys: keys.clone() });
    assert!(dp.custom_keys.is_empty());
    dp.set_lighting(LightingEffect::None);
    dp.set_lighting(LightingEffect::Static { r: 1, g: 1, b: 1 });
    let back: DeviceProfile = serde_json::from_str(&serde_json::to_string(&dp).unwrap()).unwrap();
    assert_eq!(back.lighting, LightingEffect::Static { r: 1, g: 1, b: 1 });
    assert_eq!(back.custom_keys, keys);
}

#[test]
fn profile_json_roundtrip_two_devices() {
    let original = sample_profile_two_devices();
    let json = serde_json::to_string_pretty(&original).unwrap();
    let restored: Profile = serde_json::from_str(&json).unwrap();

    assert_eq!(restored.id, original.id);
    assert_eq!(restored.name, original.name);
    assert_eq!(restored.devices.len(), 2);

    let dp_kbd = restored.devices.get(&0x0257).unwrap();
    assert_eq!(dp_kbd.brightness, 200);
    assert_eq!(dp_kbd.dpi_x, Some(16000));

    let dp_mouse = restored.devices.get(&0x00C0).unwrap();
    assert_eq!(dp_mouse.poll_rate, Some(0x01));
    assert_eq!(dp_mouse.key_mappings.len(), 1);
}

#[test]
fn save_and_load_round_trip() {
    let _home = TempHome::new("roundtrip");
    let profile = sample_profile_two_devices();
    storage::save_profile(&profile).unwrap();
    let loaded = storage::load_profile(profile.id).unwrap();
    assert_eq!(loaded.id, profile.id);
    assert_eq!(loaded.name, profile.name);
    assert_eq!(loaded.devices.len(), 2);
}

#[test]
fn load_all_returns_every_saved_profile() {
    let _home = TempHome::new("loadall");
    let a = Profile::new("Alpha");
    let b = Profile::new("Beta");
    storage::save_profile(&a).unwrap();
    storage::save_profile(&b).unwrap();
    let mut all = storage::load_all_profiles().unwrap();
    all.sort_by(|x, y| x.name.cmp(&y.name));
    assert_eq!(all.len(), 2);
    assert_eq!(all[0].name, "Alpha");
    assert_eq!(all[1].name, "Beta");
}

#[test]
fn delete_is_idempotent() {
    let _home = TempHome::new("delete");
    let p = sample_profile_two_devices();
    storage::save_profile(&p).unwrap();
    storage::delete_profile(p.id).unwrap();
    // second delete must not error
    storage::delete_profile(p.id).unwrap();
    assert!(storage::load_profile(p.id).is_err());
}

#[test]
fn apply_profile_skips_unresolved_pids() {
    let profile = sample_profile_two_devices();
    // resolver always returns None → no device matched
    let applied = ProfileManager::apply_profile(&profile, |_pid| {
        None::<&razer_kit_core::hid::device::RazerDevice>
    })
    .unwrap();
    assert!(applied.is_empty());
}

#[test]
fn export_then_import_with_free_id_keeps_the_id() {
    let home = TempHome::new("import-free");
    let p = sample_profile_two_devices();
    let file = home.dir.join("out.json");
    transfer::export_profile_to(&p, &file).unwrap();

    let imported = transfer::import_profile_from(&file, &[]).unwrap();
    assert_eq!(imported.id, p.id);
    assert_eq!(imported.name, p.name);
    assert_eq!(imported.devices.len(), 2);
    assert_eq!(storage::load_profile(p.id).unwrap().name, p.name);
}

#[test]
fn import_with_used_id_gets_a_new_id_and_is_saved() {
    let home = TempHome::new("import-used");
    let p = sample_profile_two_devices();
    let file = home.dir.join("out.json");
    transfer::export_profile_to(&p, &file).unwrap();

    let imported = transfer::import_profile_from(&file, &[p.id]).unwrap();
    assert_ne!(imported.id, p.id);
    assert_eq!(imported.name, p.name);
    assert!(storage::load_profile(imported.id).is_ok());
    assert!(storage::load_profile(p.id).is_err());
}

#[test]
fn import_invalid_json_is_a_clear_error() {
    let home = TempHome::new("import-invalid");
    let file = home.dir.join("bad.json");
    std::fs::write(&file, "{ not json").unwrap();
    let err = transfer::import_profile_from(&file, &[]).unwrap_err();
    assert!(
        err.to_string().contains("not a valid profile file"),
        "got: {err}"
    );
    assert!(storage::load_all_profiles().unwrap().is_empty());
}

#[test]
fn a_removed_device_leaves_every_profile_and_nothing_else_does() {
    let _home = TempHome::new("remove-device");
    let mut both = Profile::new("Both");
    let mut other = Profile::new("Other");
    both.devices.insert(1, sample_device_profile(1));
    both.devices.insert(2, sample_device_profile(2));
    other.devices.insert(2, sample_device_profile(2));
    let mut profiles = [both, other];
    for profile in &profiles {
        storage::save_profile(profile).unwrap();
    }

    storage::remove_device(&mut profiles, 2).unwrap();

    for (profile, left) in profiles.iter().zip([vec![1], vec![]]) {
        let stored = storage::load_profile(profile.id).unwrap();
        assert_eq!(profile.devices.keys().copied().collect::<Vec<_>>(), left);
        assert_eq!(stored.devices.keys().copied().collect::<Vec<_>>(), left);
    }
}

#[test]
fn export_all_to_zip_has_one_unique_file_per_profile() {
    let home = TempHome::new("zip");
    let mut a = Profile::new("Gaming");
    let b = Profile::new("Gaming");
    let c = Profile::new("a/b:c");
    a.devices.insert(0x0257, sample_device_profile(0x0257));
    let file = home.dir.join("all.zip");
    transfer::export_all_to_zip(&[a.clone(), b, c], &file).unwrap();

    let mut archive = zip::ZipArchive::new(std::fs::File::open(&file).unwrap()).unwrap();
    let mut names: Vec<String> = (0..archive.len())
        .map(|i| archive.by_index(i).unwrap().name().unwrap().to_string())
        .collect();
    names.sort();
    assert_eq!(names, vec!["Gaming (2).json", "Gaming.json", "a_b_c.json"]);

    let mut json = String::new();
    std::io::Read::read_to_string(&mut archive.by_name("Gaming.json").unwrap(), &mut json).unwrap();
    let back: Profile = serde_json::from_str(&json).unwrap();
    assert_eq!(back.id, a.id);
}
