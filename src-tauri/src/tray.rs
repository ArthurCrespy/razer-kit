use tauri::menu::{
    CheckMenuItemBuilder, MenuBuilder, MenuItem, MenuItemBuilder, PredefinedMenuItem, Submenu,
    SubmenuBuilder,
};
use tauri::tray::TrayIconBuilder;
use tauri::{App, AppHandle, Emitter, Manager, Wry};
use uuid::Uuid;

use razer_kit_core::features::lighting::{ColorMode, LightingEffect, WaveDirection};

use crate::commands::{self, AppState};

const TRAY_ID: &str = "razer-kit-tray";

const ID_STATUS: &str = "status";
const ID_QUIT: &str = "quit";
const ID_OPEN: &str = "open_settings";
const ID_PROFILES_EMPTY: &str = "profiles_placeholder";
const ID_PROFILE_PREFIX: &str = "profile:";

const ID_EFFECT_STATIC: &str = "effect_static";
const ID_EFFECT_WAVE: &str = "effect_wave";
const ID_EFFECT_SPECTRUM: &str = "effect_spectrum";
const ID_EFFECT_BREATHING: &str = "effect_breathing";
const ID_EFFECT_OFF: &str = "effect_off";

/// Menu items kept in managed state: on Linux a tray menu cannot be replaced
/// once set, so its items are changed in place.
pub struct TrayHandles {
    status: MenuItem<Wry>,
    profiles: Submenu<Wry>,
}

/// One row of the Profiles submenu.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ProfileEntry {
    id: String,
    label: String,
    checked: bool,
    enabled: bool,
}

/// Rows of the Profiles submenu: profiles by name with the active one checked,
/// or a disabled placeholder when there are none.
fn profile_entries(profiles: &[(Uuid, String)], active: Option<Uuid>) -> Vec<ProfileEntry> {
    if profiles.is_empty() {
        return vec![ProfileEntry {
            id: ID_PROFILES_EMPTY.to_string(),
            label: "(no profiles yet)".to_string(),
            checked: false,
            enabled: false,
        }];
    }
    let mut sorted: Vec<&(Uuid, String)> = profiles.iter().collect();
    sorted.sort_by_key(|(_, name)| name.to_lowercase());
    sorted
        .into_iter()
        .map(|(id, name)| ProfileEntry {
            id: format!("{ID_PROFILE_PREFIX}{id}"),
            label: name.clone(),
            checked: Some(*id) == active,
            enabled: true,
        })
        .collect()
}

fn status_label(devices: &[String]) -> String {
    match devices {
        [] => "No Razer device detected".to_string(),
        [one] => format!("● {one}"),
        many => format!("● {} devices connected", many.len()),
    }
}

pub fn create_tray(app: &mut App) -> tauri::Result<()> {
    let handle = app.handle().clone();
    build_tray(&handle)
}

fn build_tray(app: &AppHandle<Wry>) -> tauri::Result<()> {
    let status = MenuItemBuilder::with_id(ID_STATUS, current_status_label(app))
        .enabled(false)
        .build(app)?;

    let effect_static = MenuItemBuilder::with_id(ID_EFFECT_STATIC, "Static (green)").build(app)?;
    let effect_wave = MenuItemBuilder::with_id(ID_EFFECT_WAVE, "Wave").build(app)?;
    let effect_spectrum = MenuItemBuilder::with_id(ID_EFFECT_SPECTRUM, "Spectrum").build(app)?;
    let effect_breathing = MenuItemBuilder::with_id(ID_EFFECT_BREATHING, "Breathing").build(app)?;
    let effect_off = MenuItemBuilder::with_id(ID_EFFECT_OFF, "Off").build(app)?;

    let effects = SubmenuBuilder::new(app, "Quick effects")
        .item(&effect_static)
        .item(&effect_wave)
        .item(&effect_spectrum)
        .item(&effect_breathing)
        .separator()
        .item(&effect_off)
        .build()?;

    let profiles = SubmenuBuilder::new(app, "Profiles").build()?;

    let open_settings = MenuItemBuilder::with_id(ID_OPEN, "Open razer-kit").build(app)?;
    let quit = MenuItemBuilder::with_id(ID_QUIT, "Quit razer-kit").build(app)?;

    let menu = MenuBuilder::new(app)
        .item(&status)
        .item(&PredefinedMenuItem::separator(app)?)
        .item(&effects)
        .item(&profiles)
        .item(&PredefinedMenuItem::separator(app)?)
        .item(&open_settings)
        .item(&quit)
        .build()?;

    let tray = TrayIconBuilder::with_id(TRAY_ID)
        .icon(
            app.default_window_icon()
                .cloned()
                .unwrap_or_else(|| tauri::image::Image::new_owned(vec![0u8; 4], 1, 1)),
        )
        .menu(&menu)
        .on_menu_event(|app, event| handle_menu_event(app, event.id().as_ref()))
        .build(app)?;

    let show = app
        .state::<AppState>()
        .settings
        .lock()
        .unwrap()
        .show_in_menu_bar;
    tray.set_visible(show)?;

    app.manage(TrayHandles { status, profiles });
    refresh(app);
    Ok(())
}

/// Show or hide the tray icon.
pub fn set_visible(app: &AppHandle<Wry>, visible: bool) {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        if let Err(e) = tray.set_visible(visible) {
            log::warn!("tray: set_visible({visible}) failed: {e}");
        }
    }
}

/// Bring the status label and the Profiles list up to date. Reads the app
/// state first and only then touches the menu, so no `AppState` mutex is held
/// while calling menu APIs.
pub fn refresh(app: &AppHandle<Wry>) {
    let Some(handles) = app.try_state::<TrayHandles>() else {
        return;
    };
    let state = app.state::<AppState>();

    let profiles: Vec<(Uuid, String)> = state
        .profiles
        .lock()
        .unwrap()
        .iter()
        .map(|p| (p.id, p.name.clone()))
        .collect();
    let active = state.settings.lock().unwrap().active_profile_id;
    let label = current_status_label(app);

    if let Err(e) = handles.status.set_text(label) {
        log::warn!("tray: updating the status label failed: {e}");
    }
    if let Err(e) = rebuild_profiles(app, &handles.profiles, &profile_entries(&profiles, active)) {
        log::warn!("tray: updating the profile list failed: {e}");
    }
}

fn rebuild_profiles(
    app: &AppHandle<Wry>,
    submenu: &Submenu<Wry>,
    entries: &[ProfileEntry],
) -> tauri::Result<()> {
    for item in submenu.items()? {
        submenu.remove(&item)?;
    }
    for entry in entries {
        if entry.enabled {
            let item = CheckMenuItemBuilder::with_id(&entry.id, &entry.label)
                .checked(entry.checked)
                .build(app)?;
            submenu.append(&item)?;
        } else {
            let item = MenuItemBuilder::with_id(&entry.id, &entry.label)
                .enabled(false)
                .build(app)?;
            submenu.append(&item)?;
        }
    }
    Ok(())
}

/// Show and focus the main window.
pub fn show_main_window(app: &AppHandle<Wry>) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
    }
}

fn handle_menu_event(app: &AppHandle<Wry>, id: &str) {
    match id {
        ID_QUIT => {
            app.exit(0);
        }
        ID_OPEN => show_main_window(app),
        ID_EFFECT_STATIC => apply_quick_effect(app, QuickEffect::Static),
        ID_EFFECT_WAVE => apply_quick_effect(app, QuickEffect::Wave),
        ID_EFFECT_SPECTRUM => apply_quick_effect(app, QuickEffect::Spectrum),
        ID_EFFECT_BREATHING => apply_quick_effect(app, QuickEffect::Breathing),
        ID_EFFECT_OFF => apply_quick_effect(app, QuickEffect::Off),
        other => {
            if let Some(profile_id) = other.strip_prefix(ID_PROFILE_PREFIX) {
                apply_profile_from_tray(app, profile_id.to_string());
            }
        }
    }
}

/// Applying a profile talks to the devices, so it runs off the main thread.
fn apply_profile_from_tray(app: &AppHandle<Wry>, profile_id: String) {
    let app = app.clone();
    std::thread::spawn(move || {
        let state = app.state::<AppState>();
        if let Err(e) = commands::apply_profile_by_id(&app, &state, &profile_id) {
            log::warn!("tray: applying profile {profile_id} failed: {e}");
            refresh(&app);
        }
    });
}

#[derive(Clone, Copy)]
enum QuickEffect {
    Static,
    Wave,
    Spectrum,
    Breathing,
    Off,
}

fn apply_quick_effect(app: &AppHandle<Wry>, effect: QuickEffect) {
    let state = app.state::<AppState>();
    let pids: Vec<u16> = match state.device_manager.scan() {
        Ok(list) => list.into_iter().map(|d| d.product_id).collect(),
        Err(e) => {
            log::warn!("tray quick effect: scan failed: {e}");
            return;
        }
    };
    let effect_name = match effect {
        QuickEffect::Static => "static",
        QuickEffect::Wave => "wave",
        QuickEffect::Spectrum => "spectrum",
        QuickEffect::Breathing => "breathing",
        QuickEffect::Off => "none",
    };
    let lighting = match effect {
        QuickEffect::Static => LightingEffect::Static {
            r: 0,
            g: 0xFF,
            b: 0,
        },
        QuickEffect::Wave => LightingEffect::Wave {
            direction: WaveDirection::LeftToRight,
            speed: 2,
        },
        QuickEffect::Spectrum => LightingEffect::Spectrum,
        QuickEffect::Breathing => LightingEffect::Breathing {
            mode: ColorMode::Single,
            r1: 0,
            g1: 0xFF,
            b1: 0,
            r2: 0,
            g2: 0,
            b2: 0,
        },
        QuickEffect::Off => LightingEffect::None,
    };
    for pid in pids {
        match commands::apply_lighting(&state, pid, &lighting, true) {
            Ok(()) => {
                if let Err(e) = commands::record_lighting(&state, pid, lighting.clone()) {
                    log::warn!("tray: recording lighting state failed: {e}");
                }
            }
            Err(e) => {
                log::warn!("tray quick effect on 0x{pid:04X} failed: {e}");
            }
        }
    }
    // Notify the webview so the lighting panel reflects the tray change.
    if let Err(e) = app.emit(
        "lighting-changed",
        serde_json::json!({ "effect": effect_name, "source": "tray" }),
    ) {
        log::warn!("tray: failed to emit lighting-changed: {e}");
    }
}

fn current_status_label(app: &AppHandle<Wry>) -> String {
    let state = app.state::<AppState>();
    match state.device_manager.scan() {
        Ok(list) => status_label(&list.into_iter().map(|d| d.name).collect::<Vec<_>>()),
        Err(_) => "HID unavailable".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    #[test]
    fn empty_list_shows_a_disabled_placeholder() {
        let entries = profile_entries(&[], None);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].label, "(no profiles yet)");
        assert!(!entries[0].enabled);
        assert!(!entries[0].checked);
    }

    #[test]
    fn active_profile_is_checked_and_list_is_sorted_by_name() {
        let profiles = vec![(id(1), "work".to_string()), (id(2), "Gaming".to_string())];
        let entries = profile_entries(&profiles, Some(id(1)));
        assert_eq!(entries[0].label, "Gaming");
        assert!(!entries[0].checked);
        assert_eq!(entries[1].label, "work");
        assert!(entries[1].checked);
        assert_eq!(entries[1].id, format!("profile:{}", id(1)));
        assert!(entries.iter().all(|e| e.enabled));
    }

    #[test]
    fn no_active_profile_checks_nothing() {
        let profiles = vec![(id(1), "a".to_string())];
        assert!(profile_entries(&profiles, None).iter().all(|e| !e.checked));
    }

    #[test]
    fn status_label_by_device_count() {
        assert_eq!(status_label(&[]), "No Razer device detected");
        assert_eq!(
            status_label(&["Razer Huntsman Mini".to_string()]),
            "● Razer Huntsman Mini"
        );
        assert_eq!(
            status_label(&["a".to_string(), "b".to_string()]),
            "● 2 devices connected"
        );
    }
}
