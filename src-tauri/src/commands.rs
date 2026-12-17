use std::collections::HashMap;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, State};
use uuid::Uuid;

use razer_kit_core::database::{Connection, DeviceDatabase, DeviceType};
use razer_kit_core::error::RazerError;
use razer_kit_core::features::lighting::{led_zones, LightingEffect, LightingEngine};
use razer_kit_core::features::macros::Macro;
use razer_kit_core::features::mapping::{KeyCode, KeyMapping};
use razer_kit_core::hid::packet_log::{Channel, HidLogEntry, HID_LOG};
use razer_kit_core::hid::{DeviceManager, RazerDevice};
use razer_kit_core::links::Link;
use razer_kit_core::profile::storage::remove_device;
use razer_kit_core::profile::transfer::{
    export_all_to_zip, export_profile_to, import_profile_from,
};
use razer_kit_core::profile::{
    delete_profile as core_delete_profile, load_all_profiles, profile_to_apply_on_connect,
    save_profile as core_save_profile, DeviceProfile, Profile, ProfileManager,
};
use razer_kit_core::protocol::command::BACKLIGHT_LED;
use razer_kit_core::storage::devices::{DeviceState, DeviceStore, KeyboardLayout};
use razer_kit_core::storage::settings::{Settings, SettingsPatch, Theme};
use razer_kit_core::storage::{config_dir, profiles_dir};
use razer_kit_core::udev::{udev_install_command, udev_rules_installed};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

use crate::animator::Animator;
use crate::brightness::BrightnessWatch;
use crate::release::Previews;
use crate::util::now_iso;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceInfoDto {
    pub product_id: u16,
    pub name: String,
    pub device_type: String,
    pub led_zones: Vec<String>,
    pub firmware: Option<String>,
    pub serial: Option<String>,
    pub battery: Option<u8>,
    pub charging: Option<bool>,
    pub connected: bool,
    pub last_seen: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct BatteryDto {
    pub level: u8,
    pub charging: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProfileDto {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub updated_at: String,
    #[serde(default)]
    pub devices: HashMap<u16, DeviceProfile>,
}

impl From<Profile> for ProfileDto {
    fn from(p: Profile) -> Self {
        Self {
            id: p.id.to_string(),
            name: p.name,
            created_at: p.created_at,
            updated_at: p.updated_at,
            devices: p.devices,
        }
    }
}

impl TryFrom<ProfileDto> for Profile {
    type Error = String;

    fn try_from(dto: ProfileDto) -> Result<Self, String> {
        // Reject rather than mint a fresh id, which would write a duplicate profile file on every save
        let id = Uuid::parse_str(&dto.id).map_err(|_| format!("invalid profile id: {}", dto.id))?;

        Ok(Profile {
            id,
            name: dto.name,
            created_at: dto.created_at,
            updated_at: dto.updated_at,
            devices: dto.devices,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SettingsDto {
    pub active_profile_id: Option<String>,
    pub dont_ask_save_new_device: bool,
    pub theme: Theme,
    pub show_in_menu_bar: bool,
    pub start_minimized: bool,
    pub apply_on_connect: bool,
    pub hid_log: bool,
}

impl From<&Settings> for SettingsDto {
    fn from(s: &Settings) -> Self {
        Self {
            active_profile_id: s.active_profile_id.map(|u| u.to_string()),
            dont_ask_save_new_device: s.dont_ask_save_new_device,
            theme: s.theme,
            show_in_menu_bar: s.show_in_menu_bar,
            start_minimized: s.start_minimized,
            apply_on_connect: s.apply_on_connect,
            hid_log: s.hid_log,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceStateDto {
    pub pid: u16,
    pub name: String,
    pub device_type: Option<String>,
    pub firmware: Option<String>,
    pub serial: Option<String>,
    pub last_lighting: Option<LightingEffect>,
    pub last_brightness: Option<u8>,
    pub last_dpi: Option<(u16, u16)>,
    pub last_poll_rate: Option<u8>,
    pub keyboard_layout: KeyboardLayout,
    pub firmware_keys: Vec<KeyCode>,
    pub connected: bool,
    pub last_seen: String,
}

impl DeviceStateDto {
    pub fn new(s: &DeviceState, database: &DeviceDatabase) -> Self {
        let descriptor = database.lookup(s.pid);
        Self {
            pid: s.pid,
            name: s.name.clone(),
            device_type: descriptor.map(|d| device_type_str(d.device_type).to_string()),
            firmware: s.firmware.clone(),
            serial: s.serial.clone(),
            last_lighting: s.last_lighting.clone(),
            last_brightness: s.last_brightness,
            last_dpi: s.last_dpi,
            last_poll_rate: s.last_poll_rate,
            keyboard_layout: s.keyboard_layout,
            firmware_keys: descriptor
                .map(|d| d.firmware_keys.clone())
                .unwrap_or_default(),
            connected: s.connected,
            last_seen: s.last_seen.clone(),
        }
    }
}

pub struct AppState {
    pub device_manager: DeviceManager,
    pub database: DeviceDatabase,
    pub open_devices: Mutex<HashMap<u16, RazerDevice>>,
    pub profiles: Mutex<Vec<Profile>>,
    pub settings: Mutex<Settings>,
    pub device_states: Mutex<DeviceStore>,
    pub animator: Animator,
    pub previews: Previews,
    pub brightness_watch: BrightnessWatch,
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    pub macro_recorder: Mutex<Option<razer_kit_core::features::macros::MacroRecorder>>,
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    pub key_remapper: Mutex<Option<razer_kit_core::features::mapping::KeyRemapper>>,
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    pub remap_failure: Mutex<Option<(Profile, String)>>,
}

impl AppState {
    pub fn new() -> Result<Self, RazerError> {
        let db = DeviceDatabase::load();
        let device_manager = DeviceManager::with_database(db.clone())?;

        let profiles = load_all_profiles().unwrap_or_else(|e| {
            log::warn!("load_all_profiles failed: {e}");
            Vec::new()
        });

        let settings = Settings::load().unwrap_or_else(|e| {
            log::warn!("Settings::load failed: {e}");
            Settings::default()
        });

        let device_states = DeviceStore::load().unwrap_or_else(|e| {
            log::warn!("DeviceStore::load failed: {e}");
            DeviceStore::default()
        });

        HID_LOG.set_enabled(settings.hid_log);

        log::info!(
            "startup: {} profile(s), active_profile_id = {:?}",
            profiles.len(),
            settings.active_profile_id,
        );

        Ok(Self {
            device_manager,
            database: db,
            open_devices: Mutex::new(HashMap::new()),
            profiles: Mutex::new(profiles),
            settings: Mutex::new(settings),
            device_states: Mutex::new(device_states),
            animator: Animator::default(),
            previews: Previews::default(),
            brightness_watch: BrightnessWatch::default(),
            #[cfg(any(target_os = "macos", target_os = "linux"))]
            macro_recorder: Mutex::new(None),
            #[cfg(any(target_os = "macos", target_os = "linux"))]
            key_remapper: Mutex::new(None),
            #[cfg(any(target_os = "macos", target_os = "linux"))]
            remap_failure: Mutex::new(None),
        })
    }
}

fn to_string_err<T>(r: Result<T, RazerError>) -> Result<T, String> {
    r.map_err(|e| e.to_string())
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
pub(crate) fn stop_remapper(state: &AppState) {
    *state.remap_failure.lock().unwrap() = None;
    if let Ok(mut slot) = state.key_remapper.lock() {
        drop(slot.take());
    }
}

/// Swaps the bindings of the key tap. A failure is kept with its profile, for `get_remap_error` to report and retry
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub(crate) fn restart_remapper(state: &AppState, profile: &Profile) {
    stop_remapper(state);

    let mut mappings = Vec::new();
    let mut macros = Vec::new();
    let mut hypershift_keys = Vec::new();
    for dp in profile.devices.values() {
        mappings.extend(dp.key_mappings.clone());
        macros.extend(dp.macros.clone());
        hypershift_keys.extend(dp.hypershift_key.clone());
    }

    if mappings.is_empty() {
        log::info!("restart_remapper: no mappings in profile — remapper not started");
        return;
    }

    match razer_kit_core::features::mapping::KeyRemapper::start(mappings, macros, hypershift_keys) {
        Ok(remapper) => {
            if let Ok(mut slot) = state.key_remapper.lock() {
                *slot = Some(remapper);
            }
            log::info!("restart_remapper: started for profile '{}'", profile.id);
        }
        Err(e) => {
            log::warn!("restart_remapper: KeyRemapper::start failed: {e}");
            *state.remap_failure.lock().unwrap() = Some((profile.clone(), e.to_string()));
        }
    }
}

/// Why the mappings are not running, after another try: the user may have granted the access in the meantime
#[cfg(any(target_os = "macos", target_os = "linux"))]
#[tauri::command(async)]
pub fn get_remap_error(state: State<'_, AppState>) -> Option<String> {
    let failed = state.remap_failure.lock().unwrap().clone();
    if let Some((profile, _)) = failed {
        if razer_kit_core::features::mapping::accessibility_granted() {
            restart_remapper(&state, &profile);
        }
    }
    let failure = state.remap_failure.lock().unwrap();
    failure.as_ref().map(|(_, error)| error.clone())
}

/// Run the unsaved mappings of a device in place of those of the active profile, which is left as it is
#[cfg(any(target_os = "macos", target_os = "linux"))]
#[tauri::command(async)]
pub fn preview_remap(
    state: State<'_, AppState>,
    pid: u16,
    key_mappings: Vec<KeyMapping>,
    macros: Vec<Macro>,
    hypershift_key: Option<KeyCode>,
) -> Result<(), String> {
    let active_id = state.settings.lock().unwrap().active_profile_id;
    let mut profile = state
        .profiles
        .lock()
        .unwrap()
        .iter()
        .find(|p| Some(p.id) == active_id)
        .cloned()
        .ok_or("no active profile")?;
    profile.set_remap(pid, key_mappings, macros, hypershift_key);
    restart_remapper(&state, &profile);
    Ok(())
}

/// Always returns `true` on Linux
#[tauri::command]
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub fn check_accessibility_permission() -> bool {
    razer_kit_core::features::mapping::accessibility_granted()
}

#[tauri::command]
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
pub fn check_accessibility_permission() -> bool {
    true
}

/// No-op on platforms other than macOS
#[tauri::command]
pub fn open_accessibility_settings() -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility")
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn device_name_for(state: &AppState, pid: u16) -> String {
    state
        .database
        .lookup(pid)
        .map(|d| d.name.clone())
        .unwrap_or_else(|| format!("Unknown 0x{pid:04X}"))
}

pub(crate) fn emit_device_state_changed(app: &AppHandle, state: &AppState, pid: u16) {
    let store = state.device_states.lock().unwrap();
    if let Some(ds) = store.get(pid) {
        let dto = DeviceStateDto::new(ds, &state.database);
        drop(store);
        if let Err(e) = app.emit("device-state-changed", dto) {
            log::warn!("emit device-state-changed failed: {e}");
        }
    }
}

/// Creates the persisted `DeviceState` of `pid` if needed
fn update_device_state(
    state: &AppState,
    pid: u16,
    f: impl FnOnce(&mut DeviceState),
) -> Result<(), String> {
    let name = device_name_for(state, pid);
    let mut store = state.device_states.lock().map_err(|e| e.to_string())?;
    let key = format!("0x{pid:04X}");
    let entry = store.devices.entry(key).or_insert_with(|| DeviceState {
        pid,
        name,
        firmware: None,
        serial: None,
        last_lighting: None,
        last_brightness: None,
        last_dpi: None,
        last_poll_rate: None,
        keyboard_layout: KeyboardLayout::default(),
        connected: true,
        last_seen: now_iso(),
    });
    f(entry);
    entry.last_seen = now_iso();
    store.save().map_err(|e| e.to_string())
}

/// Enrolls `pid` in the active profile if needed
fn update_active_profile_device(
    state: &AppState,
    pid: u16,
    f: impl FnOnce(&mut DeviceProfile),
) -> Result<(), String> {
    let active_id = state
        .settings
        .lock()
        .map_err(|e| e.to_string())?
        .active_profile_id;
    let Some(id) = active_id else {
        return Ok(());
    };
    let mut profiles = state.profiles.lock().map_err(|e| e.to_string())?;
    if let Some(profile) = profiles.iter_mut().find(|p| p.id == id) {
        f(profile
            .devices
            .entry(pid)
            .or_insert_with(|| DeviceProfile::default_for(pid)));
        profile.touch();
        core_save_profile(profile).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub(crate) fn record_lighting(
    state: &AppState,
    pid: u16,
    lighting: LightingEffect,
) -> Result<(), String> {
    let stored = update_device_state(state, pid, |ds| ds.last_lighting = Some(lighting.clone()));
    let profiled = update_active_profile_device(state, pid, |dp| dp.set_lighting(lighting));
    stored.and(profiled)
}

fn record_brightness(state: &AppState, pid: u16, level: u8) -> Result<(), String> {
    let stored = update_device_state(state, pid, |ds| ds.last_brightness = Some(level));
    let profiled = update_active_profile_device(state, pid, |dp| dp.brightness = level);
    stored.and(profiled)
}

fn device_type_str(t: DeviceType) -> &'static str {
    match t {
        DeviceType::Keyboard => "keyboard",
        DeviceType::Mouse => "mouse",
    }
}

/// Run a closure with the `RazerDevice` for `pid`, opening and caching it on first use
/// The closure runs under the open-devices lock, serializing all commands to a given device
pub(crate) fn with_device<F, R>(state: &AppState, pid: u16, f: F) -> Result<R, RazerError>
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
        // Handle is probably stale (unplug): drop it so the next call reopens
        guard.remove(&pid);
    }
    result
}

fn led_zones_for(state: &AppState, pid: u16) -> Vec<u8> {
    match state.database.lookup(pid) {
        Some(d) => led_zones(d.device_type, &d.led_zones),
        None => led_zones(DeviceType::Keyboard, &[]),
    }
}

/// Open (and cache) every connected device of `profile`, then apply it. Returns the PIDs that were applied
fn apply_profile_to_devices(state: &AppState, profile: &Profile) -> Result<Vec<u16>, RazerError> {
    use std::collections::hash_map::Entry;

    let mut open = state.open_devices.lock().unwrap();
    for &pid in profile.devices.keys() {
        if let Entry::Vacant(e) = open.entry(pid) {
            if let Ok(dev) = state.device_manager.open_by_pid(pid) {
                e.insert(dev);
            }
        }
    }
    let applied = ProfileManager::apply_profile(profile, |pid| open.get(&pid))?;
    for pid in &applied {
        if let (Some(device), Some(dp)) = (open.get(pid), profile.devices.get(pid)) {
            state.animator.show(device, &dp.lighting);
            state.previews.forget(*pid);
            state.brightness_watch.forget(*pid);
        }
    }
    Ok(applied)
}

/// Show `lighting` on `pid`; a non-persistent effect is a preview (NOSTORE)
/// The firmware version of an effect the app renders is only sent to be stored, for when the app is not running
pub(crate) fn apply_lighting(
    state: &AppState,
    pid: u16,
    lighting: &LightingEffect,
    persistent: bool,
) -> Result<(), RazerError> {
    if !persistent {
        state.previews.mark(pid);
    }
    let zones = led_zones_for(state, pid);
    with_device(state, pid, |device| {
        if persistent || !Animator::renders(device, lighting) {
            send_to_zones(device, &zones, lighting, persistent)?;
        }
        state.animator.show(device, lighting);
        Ok(())
    })
}

/// Send the firmware version of `lighting` to every LED zone of `pid`
pub(crate) fn send_effect(
    state: &AppState,
    pid: u16,
    lighting: &LightingEffect,
    persistent: bool,
) -> Result<(), RazerError> {
    let zones = led_zones_for(state, pid);
    with_device(state, pid, |device| {
        send_to_zones(device, &zones, lighting, persistent)
    })
}

pub(crate) fn send_brightness(
    state: &AppState,
    pid: u16,
    level: u8,
    persistent: bool,
) -> Result<(), RazerError> {
    let zones = led_zones_for(state, pid);
    with_device(state, pid, |device| {
        state.brightness_watch.forget(pid);
        for &led in &zones {
            if persistent {
                LightingEngine::set_brightness(device, led, level)?;
            } else {
                LightingEngine::preview_brightness(device, led, level)?;
            }
        }
        Ok(())
    })
}

fn send_to_zones(
    device: &RazerDevice,
    zones: &[u8],
    lighting: &LightingEffect,
    persistent: bool,
) -> Result<(), RazerError> {
    for &led in zones {
        if persistent {
            LightingEngine::apply_effect(device, lighting, led)?;
        } else {
            LightingEngine::preview_effect(device, lighting, led)?;
        }
    }
    Ok(())
}

pub fn auto_restore_profile(state: &AppState) {
    let active_id = state.settings.lock().unwrap().active_profile_id;
    let Some(uuid) = active_id else {
        log::info!("auto-restore: no active profile saved");
        return;
    };

    let profile = state
        .profiles
        .lock()
        .unwrap()
        .iter()
        .find(|p| p.id == uuid)
        .cloned();

    let Some(profile) = profile else {
        log::warn!("auto-restore: active profile '{}' not found in list", uuid);
        return;
    };

    match apply_profile_to_devices(state, &profile) {
        Ok(pids) if pids.is_empty() => {
            log::info!(
                "auto-restore: no connected devices matched profile '{}'",
                uuid
            );
        }
        Ok(pids) => {
            log::info!(
                "auto-restore: applied profile '{}' to pids {:?}",
                uuid,
                pids
            );
        }
        Err(e) => {
            log::warn!("auto-restore: apply_profile failed: {e}");
        }
    }

    #[cfg(any(target_os = "macos", target_os = "linux"))]
    restart_remapper(state, &profile);
}

/// Each lock is taken and released on its own; only `open_devices` is held during HID I/O
pub(crate) fn apply_on_connect(state: &AppState, pid: u16) {
    let (enabled, active_id) = {
        let settings = state.settings.lock().unwrap();
        (settings.apply_on_connect, settings.active_profile_id)
    };
    let active = active_id.and_then(|id| {
        state
            .profiles
            .lock()
            .unwrap()
            .iter()
            .find(|p| p.id == id)
            .cloned()
    });
    let Some(dp) = profile_to_apply_on_connect(enabled, active.as_ref(), pid) else {
        return;
    };

    let open = state.open_devices.lock().unwrap();
    let Some(device) = open.get(&pid) else {
        return;
    };
    state.brightness_watch.forget(pid);
    match ProfileManager::apply_device_profile(device, dp) {
        Ok(()) => {
            state.animator.show(device, &dp.lighting);
            log::info!("apply-on-connect: applied active profile to 0x{pid:04X}");
        }
        Err(e) => log::warn!("apply-on-connect: 0x{pid:04X} failed: {e}"),
    }
}

fn is_wireless_mouse(desc: &razer_kit_core::database::DeviceDescriptor) -> bool {
    desc.device_type == DeviceType::Mouse
        && matches!(desc.connection, Connection::Wireless | Connection::Dual)
}

fn try_read_battery(state: &AppState, pid: u16) -> (Option<u8>, Option<bool>) {
    // TODO: poll battery on a 60s timer (background polling out of scope for this phase)
    let level = with_device(state, pid, |device| {
        use razer_kit_core::protocol::packet::RazerPacket;
        device.send_packet_retry(&RazerPacket::get_battery_level(), 2)
    })
    .ok()
    .map(|r| r.battery_level());

    let charging = with_device(state, pid, |device| {
        use razer_kit_core::protocol::packet::RazerPacket;
        device.send_packet_retry(&RazerPacket::get_charging_status(), 2)
    })
    .ok()
    .map(|r| r.battery_level() != 0);

    (level, charging)
}

#[tauri::command]
pub fn get_connected_devices(state: State<'_, AppState>) -> Result<Vec<DeviceInfoDto>, String> {
    let list = to_string_err(state.device_manager.scan())?;

    // Collect everything that requires locks upfront, then release before any HID I/O
    struct DeviceBase {
        product_id: u16,
        name: String,
        device_type: DeviceType,
        led_zones: Vec<String>,
        firmware: Option<String>,
        serial: Option<String>,
        ds_last_seen: String,
        needs_battery: bool,
    }

    let bases: Vec<DeviceBase> = {
        let opened = state.open_devices.lock().unwrap();
        let ds_store = state.device_states.lock().unwrap();
        list.into_iter()
            .map(|d| {
                let desc = state.database.lookup(d.product_id);
                let led_zones = desc.map(|d| d.led_zones.clone()).unwrap_or_default();
                let (firmware, serial) = opened
                    .get(&d.product_id)
                    .map(|dev| {
                        (
                            Some(format!("{}.{}", dev.firmware.0, dev.firmware.1)),
                            Some(dev.serial.clone()),
                        )
                    })
                    .unwrap_or((None, None));
                let ds_last_seen = ds_store
                    .get(d.product_id)
                    .map(|ds| ds.last_seen.clone())
                    .unwrap_or_else(now_iso);
                let needs_battery = desc.map(is_wireless_mouse).unwrap_or(false);
                DeviceBase {
                    product_id: d.product_id,
                    name: d.name,
                    device_type: d.device_type,
                    led_zones,
                    firmware,
                    serial,
                    ds_last_seen,
                    needs_battery,
                }
            })
            .collect()
    };

    let out = bases
        .into_iter()
        .map(|b| {
            let (battery, charging) = if b.needs_battery {
                try_read_battery(&state, b.product_id)
            } else {
                (None, None)
            };
            DeviceInfoDto {
                product_id: b.product_id,
                name: b.name,
                device_type: device_type_str(b.device_type).to_string(),
                led_zones: b.led_zones,
                firmware: b.firmware,
                serial: b.serial,
                battery,
                charging,
                // Present in the scan, so connected by definition (the store's flag can lag behind until the hotplug
                // poller catches up)
                connected: true,
                last_seen: b.ds_last_seen,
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
    drop(opened);
    let (ds_connected, ds_last_seen) = state
        .device_states
        .lock()
        .unwrap()
        .get(pid)
        .map(|ds| (ds.connected, ds.last_seen.clone()))
        .unwrap_or((true, now_iso()));
    let (battery, charging) = if is_wireless_mouse(desc) {
        try_read_battery(&state, pid)
    } else {
        (None, None)
    };
    Ok(DeviceInfoDto {
        product_id: pid,
        name: desc.name.clone(),
        device_type: device_type_str(desc.device_type).to_string(),
        led_zones: desc.led_zones.clone(),
        firmware,
        serial,
        battery,
        charging,
        connected: ds_connected,
        last_seen: ds_last_seen,
    })
}

#[tauri::command]
pub fn get_battery(state: State<'_, AppState>, pid: u16) -> Result<BatteryDto, String> {
    let desc = state
        .database
        .lookup(pid)
        .ok_or_else(|| format!("unsupported device 0x{pid:04X}"))?;
    if !is_wireless_mouse(desc) {
        return Err(format!("device 0x{pid:04X} does not support battery"));
    }

    use razer_kit_core::protocol::packet::RazerPacket;

    let level = to_string_err(with_device(&state, pid, |device| {
        device.send_packet_retry(&RazerPacket::get_battery_level(), 2)
    }))?
    .battery_level();

    let charging = to_string_err(with_device(&state, pid, |device| {
        device.send_packet_retry(&RazerPacket::get_charging_status(), 2)
    }))?
    .battery_level()
        != 0;

    Ok(BatteryDto { level, charging })
}

#[tauri::command]
pub fn set_lighting(
    app: AppHandle,
    state: State<'_, AppState>,
    pid: u16,
    lighting: LightingEffect,
    persistent: Option<bool>,
) -> Result<(), String> {
    let persistent = persistent.unwrap_or(true);
    to_string_err(apply_lighting(&state, pid, &lighting, persistent))?;
    // Previews (NOSTORE) are transient: don't record them, write to disk, or notify the UI (which would re-render
    // mid-drag) on every preview tick
    if persistent {
        record_lighting(&state, pid, lighting)?;
        emit_device_state_changed(&app, &state, pid);
    }
    Ok(())
}

#[tauri::command]
pub fn set_brightness(
    app: AppHandle,
    state: State<'_, AppState>,
    pid: u16,
    level: u8,
    persistent: Option<bool>,
) -> Result<(), String> {
    let persistent = persistent.unwrap_or(true);
    if !persistent {
        state.previews.mark(pid);
    }
    to_string_err(send_brightness(&state, pid, level, persistent))?;
    if persistent {
        record_brightness(&state, pid, level)?;
        emit_device_state_changed(&app, &state, pid);
    }
    Ok(())
}

/// The brightness of `pid` when its own keys changed it since the last call
/// Async: polled, so it must not hold up the main thread
#[tauri::command(async)]
pub fn read_brightness_change(state: State<'_, AppState>, pid: u16) -> Result<Option<u8>, String> {
    let zones = led_zones_for(&state, pid);
    let led = zones.first().copied().unwrap_or(BACKLIGHT_LED);
    to_string_err(with_device(&state, pid, |device| {
        let level = LightingEngine::get_brightness(device, led)?;
        Ok(state.brightness_watch.observe(pid, level))
    }))
}

#[tauri::command]
pub fn get_profiles(state: State<'_, AppState>) -> Vec<ProfileDto> {
    state
        .profiles
        .lock()
        .unwrap()
        .iter()
        .cloned()
        .map(ProfileDto::from)
        .collect()
}

#[tauri::command]
pub fn save_profile(
    app: AppHandle,
    state: State<'_, AppState>,
    profile: ProfileDto,
) -> Result<(), String> {
    let core_profile = Profile::try_from(profile)?;
    to_string_err(core_save_profile(&core_profile))?;
    {
        let mut list = state.profiles.lock().unwrap();
        if let Some(existing) = list.iter_mut().find(|p| p.id == core_profile.id) {
            *existing = core_profile.clone();
        } else {
            list.push(core_profile.clone());
        }
    }

    // Edited mappings/macros of the active profile take effect immediately
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    {
        let is_active = state.settings.lock().unwrap().active_profile_id == Some(core_profile.id);
        if is_active {
            restart_remapper(&state, &core_profile);
        }
    }
    crate::tray::refresh(&app);
    Ok(())
}

/// Shared by the `apply_profile` command and the tray
pub(crate) fn apply_profile_by_id(
    app: &AppHandle,
    state: &AppState,
    profile_id: &str,
) -> Result<(), String> {
    let uuid =
        Uuid::parse_str(profile_id).map_err(|_| format!("invalid profile id: {profile_id}"))?;

    let profile = {
        let list = state.profiles.lock().unwrap();
        list.iter()
            .find(|p| p.id == uuid)
            .cloned()
            .ok_or_else(|| format!("profile not found: {profile_id}"))?
    };

    let applied = to_string_err(apply_profile_to_devices(state, &profile))?;

    for pid in applied {
        if let Some(dp) = profile.devices.get(&pid) {
            if let Err(e) = update_device_state(state, pid, |ds| {
                ds.last_lighting = Some(dp.lighting.clone());
                ds.last_brightness = Some(dp.brightness);
            }) {
                log::warn!("apply_profile: recording state of 0x{pid:04X} failed: {e}");
            }
            emit_device_state_changed(app, state, pid);
        }
    }

    {
        let mut settings = state.settings.lock().unwrap();
        settings.active_profile_id = Some(uuid);
        to_string_err(settings.save())?;
    }

    #[cfg(any(target_os = "macos", target_os = "linux"))]
    restart_remapper(state, &profile);

    if let Err(e) = app.emit(
        "profile-applied",
        serde_json::json!({ "profile_id": uuid.to_string() }),
    ) {
        log::warn!("emit profile-applied failed: {e}");
    }
    crate::tray::refresh(app);
    Ok(())
}

#[tauri::command]
pub fn apply_profile(
    app: AppHandle,
    state: State<'_, AppState>,
    profile_id: String,
) -> Result<(), String> {
    apply_profile_by_id(&app, &state, &profile_id)
}

#[tauri::command]
pub fn delete_profile(
    app: AppHandle,
    state: State<'_, AppState>,
    profile_id: String,
) -> Result<(), String> {
    let uuid =
        Uuid::parse_str(&profile_id).map_err(|_| format!("invalid profile id: {profile_id}"))?;

    to_string_err(core_delete_profile(uuid))?;

    state.profiles.lock().unwrap().retain(|p| p.id != uuid);

    let was_active = {
        let mut settings = state.settings.lock().unwrap();
        let was_active = settings.active_profile_id == Some(uuid);
        if was_active {
            settings.active_profile_id = None;
            to_string_err(settings.save())?;
        }
        was_active
    };

    #[cfg(any(target_os = "macos", target_os = "linux"))]
    if was_active {
        stop_remapper(&state);
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    let _ = was_active;

    crate::tray::refresh(&app);
    Ok(())
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> SettingsDto {
    SettingsDto::from(&*state.settings.lock().unwrap())
}

#[tauri::command]
pub fn update_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    patch: SettingsPatch,
) -> Result<SettingsDto, String> {
    let dto = {
        let mut guard = state.settings.lock().unwrap();
        guard.apply_patch(&patch);
        to_string_err(guard.save())?;
        HID_LOG.set_enabled(guard.hid_log);
        SettingsDto::from(&*guard)
    };
    crate::tray::set_visible(&app, dto.show_in_menu_bar);
    Ok(dto)
}

#[tauri::command]
pub fn get_hid_log(channel: Channel) -> Vec<HidLogEntry> {
    HID_LOG.entries(channel)
}

#[derive(Debug, Clone, Serialize)]
pub struct AppInfoDto {
    pub version: String,
    pub license: String,
    pub os: String,
    pub udev_installed: Option<bool>,
    pub udev_command: Option<String>,
}

#[tauri::command]
pub fn get_app_info() -> AppInfoDto {
    let os = if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(target_os = "linux") {
        "linux"
    } else {
        "other"
    };
    let on_linux = cfg!(target_os = "linux");
    AppInfoDto {
        version: env!("CARGO_PKG_VERSION").to_string(),
        license: env!("CARGO_PKG_LICENSE").to_string(),
        os: os.to_string(),
        udev_installed: on_linux.then(udev_rules_installed),
        udev_command: on_linux.then(udev_install_command),
    }
}

fn find_profile(state: &AppState, profile_id: &str) -> Result<Profile, String> {
    let uuid =
        Uuid::parse_str(profile_id).map_err(|_| format!("invalid profile id: {profile_id}"))?;
    state
        .profiles
        .lock()
        .unwrap()
        .iter()
        .find(|p| p.id == uuid)
        .cloned()
        .ok_or_else(|| format!("profile not found: {profile_id}"))
}

fn file_name_for(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if matches!(c, '/' | '\\' | ':') {
                '_'
            } else {
                c
            }
        })
        .collect();
    format!("{cleaned}.json")
}

/// Returns `false` when the dialog is cancelled
#[tauri::command]
pub async fn export_profile(
    app: AppHandle,
    state: State<'_, AppState>,
    profile_id: String,
) -> Result<bool, String> {
    let profile = find_profile(&state, &profile_id)?;
    let Some(path) = app
        .dialog()
        .file()
        .add_filter("Profile", &["json"])
        .set_file_name(file_name_for(&profile.name))
        .blocking_save_file()
    else {
        return Ok(false);
    };
    let path = path.into_path().map_err(|e| e.to_string())?;
    to_string_err(export_profile_to(&profile, &path))?;
    Ok(true)
}

/// Returns `false` when the dialog is cancelled
#[tauri::command]
pub async fn export_all_profiles(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    let profiles = state.profiles.lock().unwrap().clone();
    let Some(path) = app
        .dialog()
        .file()
        .add_filter("Zip archive", &["zip"])
        .set_file_name("razer-kit-profiles.zip")
        .blocking_save_file()
    else {
        return Ok(false);
    };
    let path = path.into_path().map_err(|e| e.to_string())?;
    to_string_err(export_all_to_zip(&profiles, &path))?;
    Ok(true)
}

/// Returns `None` when the dialog is cancelled
#[tauri::command]
pub async fn import_profile(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<ProfileDto>, String> {
    let Some(path) = app
        .dialog()
        .file()
        .add_filter("Profile", &["json"])
        .blocking_pick_file()
    else {
        return Ok(None);
    };
    let path = path.into_path().map_err(|e| e.to_string())?;
    let existing: Vec<Uuid> = state
        .profiles
        .lock()
        .unwrap()
        .iter()
        .map(|p| p.id)
        .collect();
    let profile = to_string_err(import_profile_from(&path, &existing))?;
    state.profiles.lock().unwrap().push(profile.clone());
    crate::tray::refresh(&app);
    Ok(Some(ProfileDto::from(profile)))
}

#[tauri::command]
pub fn reveal_config_dir(app: AppHandle) -> Result<(), String> {
    let dir = to_string_err(config_dir())?;
    app.opener()
        .open_path(dir.to_string_lossy(), None::<&str>)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn reveal_profile(
    app: AppHandle,
    state: State<'_, AppState>,
    profile_id: String,
) -> Result<(), String> {
    let profile = find_profile(&state, &profile_id)?;
    let path = to_string_err(profiles_dir())?.join(format!("{}.json", profile.id));
    app.opener()
        .reveal_item_in_dir(path)
        .map_err(|e| e.to_string())
}

/// Returns `None` when the dialog is cancelled
#[tauri::command]
pub async fn pick_application(app: AppHandle) -> Result<Option<String>, String> {
    let mut dialog = app.dialog().file();
    if cfg!(target_os = "macos") {
        dialog = dialog
            .set_directory("/Applications")
            .add_filter("Application", &["app"]);
    }
    let Some(path) = dialog.blocking_pick_file() else {
        return Ok(None);
    };
    let path = path.into_path().map_err(|e| e.to_string())?;
    Ok(Some(path.to_string_lossy().into_owned()))
}

#[tauri::command]
pub fn open_link(app: AppHandle, link: Link) -> Result<(), String> {
    app.opener()
        .open_url(link.url(), None::<&str>)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn reset_settings(app: AppHandle, state: State<'_, AppState>) -> Result<SettingsDto, String> {
    let dto = {
        let mut guard = state.settings.lock().unwrap();
        guard.reset_preferences();
        to_string_err(guard.save())?;
        HID_LOG.set_enabled(guard.hid_log);
        SettingsDto::from(&*guard)
    };
    crate::tray::set_visible(&app, dto.show_in_menu_bar);
    app.autolaunch().disable().map_err(|e| e.to_string())?;
    Ok(dto)
}

#[tauri::command]
pub fn get_launch_at_login(app: AppHandle) -> Result<bool, String> {
    app.autolaunch().is_enabled().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn set_launch_at_login(app: AppHandle, enabled: bool) -> Result<(), String> {
    let launcher = app.autolaunch();
    if enabled {
        launcher.enable()
    } else {
        launcher.disable()
    }
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_device_state(state: State<'_, AppState>, pid: u16) -> Option<DeviceStateDto> {
    let store = state.device_states.lock().unwrap();
    store
        .get(pid)
        .map(|ds| DeviceStateDto::new(ds, &state.database))
}

#[tauri::command]
pub fn get_all_device_states(state: State<'_, AppState>) -> Vec<DeviceStateDto> {
    let store = state.device_states.lock().unwrap();
    store
        .devices
        .values()
        .map(|ds| DeviceStateDto::new(ds, &state.database))
        .collect()
}

/// Deletes the state of a device and what every profile holds for it
/// Refused for a connected device, which would be stored again by its next change without its keyboard layout
#[tauri::command(async)]
pub fn delete_device(app: AppHandle, state: State<'_, AppState>, pid: u16) -> Result<(), String> {
    let devices = state.device_manager.scan().map_err(|e| e.to_string())?;
    if devices.iter().any(|d| d.product_id == pid) {
        return Err("Unplug the device before deleting it".to_string());
    }
    let active_id = state
        .settings
        .lock()
        .map_err(|e| e.to_string())?
        .active_profile_id;
    let active = {
        let mut profiles = state.profiles.lock().map_err(|e| e.to_string())?;
        let enrolled = |p: &Profile| Some(p.id) == active_id && p.devices.contains_key(&pid);
        let active = profiles.iter().position(enrolled);
        remove_device(&mut profiles, pid).map_err(|e| e.to_string())?;
        active.map(|index| profiles[index].clone())
    };

    // Its mappings ran for every keyboard
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    if let Some(profile) = &active {
        restart_remapper(&state, profile);
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    let _ = active;
    crate::tray::refresh(&app);

    let mut store = state.device_states.lock().map_err(|e| e.to_string())?;
    if !store.remove(pid) {
        return Err(format!("Unknown device 0x{pid:04X}"));
    }
    store.save().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn set_keyboard_layout(
    app: AppHandle,
    state: State<'_, AppState>,
    pid: u16,
    layout: KeyboardLayout,
) -> Result<(), String> {
    {
        let mut store = state.device_states.lock().map_err(|e| e.to_string())?;
        if !store.set_keyboard_layout(pid, layout) {
            return Err(format!("Unknown device 0x{pid:04X}"));
        }
        store.save().map_err(|e| e.to_string())?;
    }
    emit_device_state_changed(&app, &state, pid);
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[tauri::command]
pub fn start_macro_recording(
    app: AppHandle,
    state: State<'_, AppState>,
    reduced_motion: bool,
) -> Result<(), String> {
    let started = {
        let mut slot = state.macro_recorder.lock().map_err(|e| e.to_string())?;
        // A session left running (e.g. the editor was closed mid-recording) is discarded instead of blocking every
        // future recording
        drop(slot.take());
        razer_kit_core::features::macros::MacroRecorder::start().map(|rec| *slot = Some(rec))
    };
    crate::tray::refresh(&app);
    if started.is_ok() && !reduced_motion {
        crate::tray::blink_while_recording(&app);
    }
    started.map_err(|e| e.to_string())
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[tauri::command]
pub fn stop_macro_recording(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<razer_kit_core::features::macros::Macro, String> {
    let rec = state
        .macro_recorder
        .lock()
        .map_err(|e| e.to_string())?
        .take()
        .ok_or_else(|| "not recording".to_string())?;
    let recorded = rec.stop();
    crate::tray::refresh(&app);
    Ok(recorded)
}

#[tauri::command]
pub fn play_macro(macro_def: razer_kit_core::features::macros::Macro) -> Result<(), String> {
    std::thread::spawn(move || {
        if let Err(e) = razer_kit_core::features::macros::MacroPlayer::play(&macro_def) {
            log::error!("play_macro: {e}");
        }
    });
    Ok(())
}
