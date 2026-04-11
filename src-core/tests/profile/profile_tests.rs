use std::path::PathBuf;
use std::sync::Mutex;

use razer_kit_core::features::mapping::{KeyAction, KeyCode, KeyMapping};
use razer_kit_core::features::lighting::{ColorMode, LightingEffect};
use razer_kit_core::profile::profile::Profile;
use razer_kit_core::profile::storage;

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

fn sample_profile() -> Profile {
    let mut p = Profile::new("Gaming", 0x0257);
    p.lighting = LightingEffect::Breathing {
        mode: ColorMode::Dual,
        r1: 0x00,
        g1: 0xFF,
        b1: 0x00,
        r2: 0xFF,
        g2: 0x00,
        b2: 0x00,
    };
    p.brightness = 200;
    p.dpi_x = Some(16000);
    p.dpi_y = Some(16000);
    p.poll_rate = Some(0x01);
    p.key_mappings.push(KeyMapping {
        source: KeyCode("CapsLock".into()),
        action: KeyAction::Keystroke(KeyCode("Escape".into())),
    });
    p
}

#[test]
fn new_profile_has_nonempty_id_and_timestamps() {
    let p = Profile::new("x", 0x1234);
    assert!(!p.id.is_empty());
    assert!(!p.created_at.is_empty());
    assert_eq!(p.created_at, p.updated_at);
}

#[test]
fn save_and_load_round_trip() {
    let _home = TempHome::new("roundtrip");
    let profile = sample_profile();
    storage::save_profile(&profile).unwrap();
    let loaded = storage::load_profile(&profile.id).unwrap();
    assert_eq!(profile, loaded);
}

#[test]
fn load_all_returns_every_saved_profile() {
    let _home = TempHome::new("loadall");
    let a = Profile::new("A", 0x0001);
    let mut b = Profile::new("B", 0x0002);
    b.id = format!("{}-b", a.id);
    storage::save_profile(&a).unwrap();
    storage::save_profile(&b).unwrap();
    let mut all = storage::load_all_profiles().unwrap();
    all.sort_by(|x, y| x.name.cmp(&y.name));
    assert_eq!(all.len(), 2);
    assert_eq!(all[0].name, "A");
    assert_eq!(all[1].name, "B");
}

#[test]
fn delete_is_idempotent() {
    let _home = TempHome::new("delete");
    let p = sample_profile();
    storage::save_profile(&p).unwrap();
    storage::delete_profile(&p.id).unwrap();
    storage::delete_profile(&p.id).unwrap();
    assert!(storage::load_profile(&p.id).is_err());
}

#[test]
fn active_profile_id_round_trip() {
    let _home = TempHome::new("active");
    assert_eq!(storage::load_active_profile_id().unwrap(), None);
    storage::save_active_profile_id("profile-abc").unwrap();
    assert_eq!(
        storage::load_active_profile_id().unwrap(),
        Some("profile-abc".into())
    );
    storage::clear_active_profile_id().unwrap();
    assert_eq!(storage::load_active_profile_id().unwrap(), None);
}

#[test]
fn invalid_id_is_rejected() {
    let _home = TempHome::new("invalidid");
    assert!(storage::load_profile("").is_err());
    assert!(storage::load_profile("../escape").is_err());
}
