use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::State;

use razer_kit_core::database::{DeviceDatabase, DeviceType};
use razer_kit_core::error::RazerError;
use razer_kit_core::features::lighting::{ColorMode, LightingEffect, LightingEngine, WaveDirection};
use razer_kit_core::hid::{DeviceManager, RazerDevice};
use razer_kit_core::protocol::command::{BACKLIGHT_LED, LOGO_LED, SCROLL_LED};

fn profiles_dir() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("razer-kit").join("profiles"))
}

fn active_profile_file() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("razer-kit").join("active_profile"))
}

fn persist_profile(dto: &ProfileDto) -> Result<(), String> {
    let dir = profiles_dir().ok_or_else(|| "cannot resolve config directory".to_string())?;
    fs::create_dir_all(&dir).map_err(|e| format!("mkdir profiles: {e}"))?;
    let path = dir.join(format!("{}.json", dto.id));
    let json = serde_json::to_string_pretty(dto).map_err(|e| format!("serialize profile: {e}"))?;
    fs::write(&path, json).map_err(|e| format!("write profile: {e}"))
}

fn remove_profile_file(id: &str) {
    if let Some(dir) = profiles_dir() {
        let _ = fs::remove_file(dir.join(format!("{id}.json")));
    }
}

fn load_profiles_from_disk() -> Vec<ProfileDto> {
    let dir = match profiles_dir() {
        Some(d) => d,
        None => return Vec::new(),
    };
    if !dir.exists() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let entries = match fs::read_dir(&dir) {
        Ok(e) => e,
        Err(e) => {
            log::warn!("profiles: read_dir failed: {e}");
            return Vec::new();
        }
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        match fs::read(&path).map(|b| serde_json::from_slice::<ProfileDto>(&b)) {
            Ok(Ok(p)) => out.push(p),
            Ok(Err(e)) => log::warn!("profiles: skipping {}: parse error: {e}", path.display()),
            Err(e) => log::warn!("profiles: skipping {}: read error: {e}", path.display()),
        }
    }
    out
}

fn persist_active_id(id: &str) {
    let Some(file) = active_profile_file() else {
        return;
    };
    if let Some(parent) = file.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Err(e) = fs::write(&file, id) {
        log::warn!("profiles: failed to write active_profile: {e}");
    }
}

fn clear_active_id() {
    if let Some(file) = active_profile_file() {
        let _ = fs::remove_file(file);
    }
}

fn load_active_id_from_disk() -> Option<String> {
    let file = active_profile_file()?;
    fs::read_to_string(&file)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

pub struct AppState {
    pub device_manager: DeviceManager,
    pub database: DeviceDatabase,
    pub open_devices: Mutex<HashMap<u16, RazerDevice>>,
    pub profiles: Mutex<Vec<ProfileDto>>,
    pub active_profile: Mutex<Option<String>>,
}

impl AppState {
    pub fn new() -> Result<Self, RazerError> {
        let db = DeviceDatabase::load();
        let device_manager = DeviceManager::with_database(db.clone())?;
        let profiles = load_profiles_from_disk();
        let active_profile = load_active_id_from_disk();
        log::info!(
            "startup: loaded {} profile(s), active = {:?}",
            profiles.len(),
            active_profile
        );
        Ok(Self {
            device_manager,
            database: db,
            open_devices: Mutex::new(HashMap::new()),
            profiles: Mutex::new(profiles),
            active_profile: Mutex::new(active_profile),
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceInfoDto {
    pub product_id: u16,
    pub name: String,
    pub device_type: String,
    pub led_zones: Vec<String>,
    pub firmware: Option<String>,
    pub serial: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProfileDto {
    pub id: String,
    pub name: String,
    pub device_pid: u16,
    #[serde(default)]
    pub effect: Option<String>,
    #[serde(default)]
    pub r: u8,
    #[serde(default)]
    pub g: u8,
    #[serde(default)]
    pub b: u8,
    #[serde(default)]
    pub r2: u8,
    #[serde(default)]
    pub g2: u8,
    #[serde(default)]
    pub b2: u8,
    #[serde(default = "default_speed")]
    pub speed: u8,
    #[serde(default = "default_direction")]
    pub direction: u8,
    #[serde(default = "default_color_mode")]
    pub color_mode: u8,
    #[serde(default)]
    pub brightness: u8,
}

fn default_speed() -> u8 {
    1
}
fn default_direction() -> u8 {
    1
}
fn default_color_mode() -> u8 {
    1
}

fn to_string_err<T>(r: Result<T, RazerError>) -> Result<T, String> {
    r.map_err(|e| e.to_string())
}

fn device_type_str(t: DeviceType) -> &'static str {
    match t {
        DeviceType::Keyboard => "keyboard",
        DeviceType::Mouse => "mouse",
    }
}

/// Run a closure with the `RazerDevice` for `pid`, opening & caching it
/// on first use. The closure is called under the open-devices lock, so
/// every command is serialized against the device given the protocol's
/// request/response nature.
fn with_device<F, R>(state: &AppState, pid: u16, f: F) -> Result<R, RazerError>
where
    F: FnOnce(&RazerDevice) -> Result<R, RazerError>,
{
    use std::collections::hash_map::Entry;
    let mut guard = state.open_devices.lock().unwrap();
    if let Entry::Vacant(e) = guard.entry(pid) {
        let device = state.device_manager.open_by_pid(pid)?;
        e.insert(device);
    }
    let device = guard.get(&pid).expect("just inserted");
    let result = f(device);
    if let Err(RazerError::HidError(_)) | Err(RazerError::DeviceNotFound) = &result {
        // The handle is probably stale (unplug) — drop it so the next call reopens.
        guard.remove(&pid);
    }
    result
}

fn led_zones_for(state: &AppState, pid: u16) -> Vec<u8> {
    let desc = state.database.lookup(pid);
    let (is_mouse, zones_hint): (bool, Vec<String>) = match desc {
        Some(d) => (d.device_type == DeviceType::Mouse, d.led_zones.clone()),
        None => (false, Vec::new()),
    };
    if !is_mouse {
        return vec![BACKLIGHT_LED];
    }
    if zones_hint.is_empty() {
        return vec![LOGO_LED, SCROLL_LED];
    }
    let mut out = Vec::with_capacity(zones_hint.len());
    for zone in zones_hint {
        match zone.to_lowercase().as_str() {
            "logo" => out.push(LOGO_LED),
            "scroll" => out.push(SCROLL_LED),
            _ => {}
        }
    }
    if out.is_empty() {
        out.push(LOGO_LED);
    }
    out
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn apply_effect_internal(
    state: &AppState,
    pid: u16,
    effect: &str,
    r: u8,
    g: u8,
    b: u8,
    r2: u8,
    g2: u8,
    b2: u8,
    speed: u8,
    direction: u8,
    color_mode: u8,
) -> Result<(), RazerError> {
    let mode = match color_mode {
        2 => ColorMode::Dual,
        3 => ColorMode::Random,
        _ => ColorMode::Single,
    };
    let wave_dir = match direction {
        2 => WaveDirection::RightToLeft,
        _ => WaveDirection::LeftToRight,
    };
    let effect = match effect {
        "static" => LightingEffect::Static { r, g, b },
        "breathing" => LightingEffect::Breathing {
            mode,
            r1: r,
            g1: g,
            b1: b,
            r2,
            g2,
            b2,
        },
        "spectrum" => LightingEffect::Spectrum,
        "wave" => LightingEffect::Wave {
            direction: wave_dir,
            speed: speed.max(1),
        },
        "reactive" => LightingEffect::Reactive {
            speed: speed.max(1),
            r,
            g,
            b,
        },
        "starlight" => LightingEffect::Starlight {
            mode,
            speed: speed.max(1),
            r1: r,
            g1: g,
            b1: b,
            r2,
            g2,
            b2,
        },
        "none" | "off" => LightingEffect::None,
        other => return Err(RazerError::ProfileError(format!("unknown effect: {other}"))),
    };

    let zones = led_zones_for(state, pid);
    with_device(state, pid, |device| {
        LightingEngine::apply_effect_all_zones(device, &effect, &zones)
    })
}

pub fn auto_restore_profile(state: &AppState) {
    let active_id = state.active_profile.lock().unwrap().clone();
    let Some(id) = active_id else {
        log::info!("auto-restore: no active profile saved");
        return;
    };
    let profile = state
        .profiles
        .lock()
        .unwrap()
        .iter()
        .find(|p| p.id == id)
        .cloned();
    let Some(profile) = profile else {
        log::warn!("auto-restore: active profile '{id}' not found in list");
        return;
    };
    let connected = match state.device_manager.scan() {
        Ok(list) => list,
        Err(e) => {
            log::warn!("auto-restore: device scan failed: {e}");
            return;
        }
    };
    if !connected.iter().any(|d| d.product_id == profile.device_pid) {
        log::info!(
            "auto-restore: device 0x{:04X} not connected, skipping",
            profile.device_pid
        );
        return;
    }
    if let Some(effect) = profile.effect.as_deref() {
        if let Err(e) = apply_effect_internal(
            state,
            profile.device_pid,
            effect,
            profile.r,
            profile.g,
            profile.b,
            profile.r2,
            profile.g2,
            profile.b2,
            profile.speed.max(1),
            profile.direction,
            profile.color_mode,
        ) {
            log::warn!("auto-restore: apply effect failed: {e}");
        }
    }
    if profile.brightness > 0 {
        let zones = led_zones_for(state, profile.device_pid);
        if let Err(e) = with_device(state, profile.device_pid, |device| {
            for &led in &zones {
                LightingEngine::set_brightness(device, led, profile.brightness)?;
            }
            Ok(())
        }) {
            log::warn!("auto-restore: set brightness failed: {e}");
        }
    }
    log::info!("auto-restore: applied profile '{}' ({})", profile.name, id);
}

#[tauri::command]
pub fn get_connected_devices(state: State<'_, AppState>) -> Result<Vec<DeviceInfoDto>, String> {
    let list = to_string_err(state.device_manager.scan())?;
    let opened = state.open_devices.lock().unwrap();
    let out = list
        .into_iter()
        .map(|d| {
            let led_zones = state
                .database
                .lookup(d.product_id)
                .map(|desc| desc.led_zones.clone())
                .unwrap_or_default();
            let (firmware, serial) = opened
                .get(&d.product_id)
                .map(|dev| {
                    (
                        Some(format!("{}.{}", dev.firmware.0, dev.firmware.1)),
                        Some(dev.serial.clone()),
                    )
                })
                .unwrap_or((None, None));
            DeviceInfoDto {
                product_id: d.product_id,
                name: d.name,
                device_type: device_type_str(d.device_type).to_string(),
                led_zones,
                firmware,
                serial,
            }
        })
        .collect();
    Ok(out)
}

#[tauri::command]
pub fn get_device_info(state: State<'_, AppState>, pid: u16) -> Result<DeviceInfoDto, String> {
    let desc = state
        .database
        .lookup(pid)
        .ok_or_else(|| "unsupported device".to_string())?;
    let opened = state.open_devices.lock().unwrap();
    let (firmware, serial) = opened
        .get(&pid)
        .map(|dev| {
            (
                Some(format!("{}.{}", dev.firmware.0, dev.firmware.1)),
                Some(dev.serial.clone()),
            )
        })
        .unwrap_or((None, None));
    Ok(DeviceInfoDto {
        product_id: pid,
        name: desc.name.clone(),
        device_type: device_type_str(desc.device_type).to_string(),
        led_zones: desc.led_zones.clone(),
        firmware,
        serial,
    })
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub fn set_lighting_effect(
    state: State<'_, AppState>,
    pid: u16,
    effect: String,
    r: u8,
    g: u8,
    b: u8,
    r2: u8,
    g2: u8,
    b2: u8,
    speed: u8,
    direction: u8,
    color_mode: u8,
) -> Result<(), String> {
    to_string_err(apply_effect_internal(
        &state, pid, &effect, r, g, b, r2, g2, b2, speed, direction, color_mode,
    ))
}

#[tauri::command]
pub fn set_brightness(state: State<'_, AppState>, pid: u16, level: u8) -> Result<(), String> {
    let zones = led_zones_for(&state, pid);
    to_string_err(with_device(&state, pid, |device| {
        for &led in &zones {
            LightingEngine::set_brightness(device, led, level)?;
        }
        Ok(())
    }))
}

#[tauri::command]
pub fn get_brightness(state: State<'_, AppState>, pid: u16) -> Result<u8, String> {
    let zones = led_zones_for(&state, pid);
    let led = zones.first().copied().unwrap_or(BACKLIGHT_LED);
    to_string_err(with_device(&state, pid, |device| {
        LightingEngine::get_brightness(device, led)
    }))
}

#[tauri::command]
pub fn get_profiles(state: State<'_, AppState>) -> Vec<ProfileDto> {
    state.profiles.lock().unwrap().clone()
}

#[tauri::command]
pub fn save_profile(state: State<'_, AppState>, profile: ProfileDto) -> Result<(), String> {
    persist_profile(&profile)?;
    let mut list = state.profiles.lock().unwrap();
    if let Some(existing) = list.iter_mut().find(|p| p.id == profile.id) {
        *existing = profile;
    } else {
        list.push(profile);
    }
    Ok(())
}

#[tauri::command]
pub fn apply_profile(state: State<'_, AppState>, profile_id: String) -> Result<(), String> {
    let profile = {
        let list = state.profiles.lock().unwrap();
        list.iter()
            .find(|p| p.id == profile_id)
            .cloned()
            .ok_or_else(|| format!("profile not found: {profile_id}"))?
    };
    if let Some(effect) = profile.effect.as_deref() {
        to_string_err(apply_effect_internal(
            &state,
            profile.device_pid,
            effect,
            profile.r,
            profile.g,
            profile.b,
            profile.r2,
            profile.g2,
            profile.b2,
            profile.speed.max(1),
            profile.direction,
            profile.color_mode,
        ))?;
    }
    if profile.brightness > 0 {
        let zones = led_zones_for(&state, profile.device_pid);
        to_string_err(with_device(&state, profile.device_pid, |device| {
            for &led in &zones {
                LightingEngine::set_brightness(device, led, profile.brightness)?;
            }
            Ok(())
        }))?;
    }
    persist_active_id(&profile_id);
    *state.active_profile.lock().unwrap() = Some(profile_id);
    Ok(())
}

#[tauri::command]
pub fn delete_profile(state: State<'_, AppState>, profile_id: String) -> Result<(), String> {
    remove_profile_file(&profile_id);
    let mut list = state.profiles.lock().unwrap();
    list.retain(|p| p.id != profile_id);
    let mut active = state.active_profile.lock().unwrap();
    if active.as_deref() == Some(profile_id.as_str()) {
        *active = None;
        clear_active_id();
    }
    Ok(())
}
