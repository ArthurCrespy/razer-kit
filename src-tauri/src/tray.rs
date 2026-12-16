use tauri::menu::{MenuBuilder, MenuItemBuilder, PredefinedMenuItem, SubmenuBuilder};
use tauri::tray::TrayIconBuilder;
use tauri::{App, AppHandle, Emitter, Manager, Wry};

use crate::commands::{self, AppState};

const ID_STATUS: &str = "status";
const ID_QUIT: &str = "quit";
const ID_OPEN: &str = "open_settings";

const ID_EFFECT_STATIC: &str = "effect_static";
const ID_EFFECT_WAVE: &str = "effect_wave";
const ID_EFFECT_SPECTRUM: &str = "effect_spectrum";
const ID_EFFECT_BREATHING: &str = "effect_breathing";
const ID_EFFECT_OFF: &str = "effect_off";

pub fn create_tray(app: &mut App) -> tauri::Result<()> {
    let handle = app.handle().clone();
    build_tray(&handle)
}

fn build_tray(app: &AppHandle<Wry>) -> tauri::Result<()> {
    let status_label = current_status_label(app);

    let status = MenuItemBuilder::with_id(ID_STATUS, status_label)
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

    let profiles = SubmenuBuilder::new(app, "Profiles")
        .item(
            &MenuItemBuilder::with_id("profiles_placeholder", "(no profiles yet)")
                .enabled(false)
                .build(app)?,
        )
        .build()?;

    let open_settings = MenuItemBuilder::with_id(ID_OPEN, "Open preferences…").build(app)?;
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

    let _ = TrayIconBuilder::with_id("razer-kit-tray")
        .icon(
            app.default_window_icon()
                .cloned()
                .unwrap_or_else(|| tauri::image::Image::new_owned(vec![0u8; 4], 1, 1)),
        )
        .menu(&menu)
        .on_menu_event(|app, event| handle_menu_event(app, event.id().as_ref()))
        .build(app)?;

    Ok(())
}

fn handle_menu_event(app: &AppHandle<Wry>, id: &str) {
    match id {
        ID_QUIT => {
            app.exit(0);
        }
        ID_OPEN => {
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.show();
                let _ = win.set_focus();
                let _ = win.unminimize();
            }
        }
        ID_EFFECT_STATIC => apply_quick_effect(app, QuickEffect::Static),
        ID_EFFECT_WAVE => apply_quick_effect(app, QuickEffect::Wave),
        ID_EFFECT_SPECTRUM => apply_quick_effect(app, QuickEffect::Spectrum),
        ID_EFFECT_BREATHING => apply_quick_effect(app, QuickEffect::Breathing),
        ID_EFFECT_OFF => apply_quick_effect(app, QuickEffect::Off),
        _ => {}
    }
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
    for pid in pids {
        let result = match effect {
            QuickEffect::Static => commands::apply_effect_internal(
                &state, pid, "static", 0, 0xFF, 0, 0, 0, 0, 0, 0, 1, true,
            ),
            QuickEffect::Wave => commands::apply_effect_internal(
                &state, pid, "wave", 0, 0, 0, 0, 0, 0, 2, 1, 0, true,
            ),
            QuickEffect::Spectrum => commands::apply_effect_internal(
                &state, pid, "spectrum", 0, 0, 0, 0, 0, 0, 0, 0, 0, true,
            ),
            QuickEffect::Breathing => commands::apply_effect_internal(
                &state,
                pid,
                "breathing",
                0,
                0xFF,
                0,
                0,
                0,
                0,
                0,
                0,
                1,
                true,
            ),
            QuickEffect::Off => commands::apply_effect_internal(
                &state, pid, "none", 0, 0, 0, 0, 0, 0, 0, 0, 0, true,
            ),
        };
        match result {
            Ok(lighting) => {
                if let Err(e) = commands::record_lighting(&state, pid, lighting) {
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
        Ok(list) if list.is_empty() => "No Razer device detected".to_string(),
        Ok(list) if list.len() == 1 => format!("● {}", list[0].name),
        Ok(list) => format!("● {} devices connected", list.len()),
        Err(_) => "HID unavailable".to_string(),
    }
}
