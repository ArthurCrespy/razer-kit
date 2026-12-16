pub mod animator;
pub mod brightness;
pub mod commands;
pub mod release;
pub mod tray;
pub mod util;

pub use razer_kit_core as core;

use std::time::Duration;

use serde::Serialize;
use tauri::{Emitter, Manager};

use commands::AppState;
use razer_kit_core::hid::DeviceEvent;
use razer_kit_core::storage::devices::DeviceState;

#[derive(Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum DeviceEventPayload {
    Connected {
        product_id: u16,
        name: String,
        device_type: String,
    },
    Disconnected {
        product_id: u16,
    },
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let _ = env_logger::builder()
        .filter_level(log::LevelFilter::Info)
        .format_timestamp_millis()
        .try_init();

    let state = AppState::new().expect("failed to initialise HID subsystem");

    tauri::Builder::default()
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(state)
        .setup(|app| {
            tray::create_tray(app)?;
            let state = app.state::<AppState>();
            commands::auto_restore_profile(&state);
            animator::spawn(app.handle().clone());
            spawn_hotplug(app.handle());
            let (start_minimized, show_in_menu_bar) = {
                let settings = state.settings.lock().unwrap();
                (settings.start_minimized, settings.show_in_menu_bar)
            };
            if show_window_on_start(start_minimized, show_in_menu_bar) {
                tray::show_main_window(app.handle());
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let state = window.state::<AppState>();
                let hide = state.settings.lock().unwrap().show_in_menu_bar;
                if hide {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_connected_devices,
            commands::get_device_info,
            commands::set_lighting,
            commands::set_brightness,
            commands::read_brightness_change,
            commands::get_profiles,
            commands::save_profile,
            commands::apply_profile,
            commands::delete_profile,
            commands::get_settings,
            commands::update_settings,
            commands::reset_settings,
            commands::get_hid_log,
            commands::get_app_info,
            commands::export_profile,
            commands::import_profile,
            commands::export_all_profiles,
            commands::reveal_config_dir,
            commands::reveal_profile,
            commands::pick_application,
            commands::open_link,
            commands::get_launch_at_login,
            commands::set_launch_at_login,
            commands::get_device_state,
            commands::get_all_device_states,
            commands::set_keyboard_layout,
            commands::get_battery,
            commands::play_macro,
            #[cfg(any(target_os = "macos", target_os = "linux"))]
            commands::start_macro_recording,
            #[cfg(any(target_os = "macos", target_os = "linux"))]
            commands::stop_macro_recording,
            commands::check_accessibility_permission,
            commands::open_accessibility_settings,
        ])
        .build(tauri::generate_context!())
        .expect("error while building razer-kit")
        .run(|app, event| {
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = &event {
                tray::show_main_window(app);
            }
            if let tauri::RunEvent::Exit = event {
                release::release_devices(&app.state::<AppState>());
            }
        });
}

/// The window starts hidden; it is shown unless the app was asked to start
/// minimized and the menu bar icon is there to bring it back.
fn show_window_on_start(start_minimized: bool, show_in_menu_bar: bool) -> bool {
    !(start_minimized && show_in_menu_bar)
}

/// Start the background hotplug poller. `DeviceManager::start_polling`
/// spawns its own thread, events are re-broadcast to the webview on the
/// `device-event` channel so the frontend can update its device list
/// without polling itself.
///
/// On connect the device state is upserted in the `DeviceStore` (preserving
/// existing `last_*` fields) and persisted to disk.
/// On disconnect the `connected` flag is set to false and persisted.
/// Both events also emit a `device-state-changed` event carrying the updated
/// `DeviceStateDto` so the frontend can react without polling.
fn spawn_hotplug(handle: &tauri::AppHandle) {
    let app_for_event = handle.clone();
    let app_for_state = handle.clone();
    let state = handle.state::<AppState>();
    let guard = state
        .device_manager
        .start_polling(Duration::from_secs(3), move |event| {
            // ── 1. Emit the legacy device-event (existing frontend contract) ──
            let payload = match &event {
                DeviceEvent::Connected(info) => DeviceEventPayload::Connected {
                    product_id: info.product_id,
                    name: info.name.clone(),
                    device_type: match info.device_type {
                        razer_kit_core::database::DeviceType::Keyboard => "keyboard".into(),
                        razer_kit_core::database::DeviceType::Mouse => "mouse".into(),
                    },
                },
                DeviceEvent::Disconnected(pid) => {
                    DeviceEventPayload::Disconnected { product_id: *pid }
                }
            };
            if let Err(e) = app_for_event.emit("device-event", payload) {
                log::warn!("failed to emit device-event: {e}");
            }

            // ── 2. Persist device state + emit device-state-changed ──────────
            let app_state = app_for_state.state::<AppState>();
            match event {
                DeviceEvent::Connected(info) => {
                    let pid = info.product_id;
                    // Open the device to read firmware + serial (best-effort).
                    let (fw_str, serial_str) = match app_state.device_manager.open_by_pid(pid) {
                        Ok(dev) => {
                            // Cache the open handle so subsequent commands are fast.
                            let mut open = app_state.open_devices.lock().unwrap();
                            let fw = format!("{}.{}", dev.firmware.0, dev.firmware.1);
                            let sn = dev.serial.clone();
                            open.insert(pid, dev);
                            (Some(fw), Some(sn))
                        }
                        Err(e) => {
                            log::warn!("hotplug: could not open 0x{pid:04X}: {e}");
                            (None, None)
                        }
                    };

                    {
                        let mut store = app_state.device_states.lock().unwrap();
                        // Preserve existing last_* fields if the device was already known.
                        let prev = store.get(pid).cloned();
                        let new_state = DeviceState {
                            pid,
                            name: info.name.clone(),
                            firmware: fw_str.or(prev.as_ref().and_then(|p| p.firmware.clone())),
                            serial: serial_str.or(prev.as_ref().and_then(|p| p.serial.clone())),
                            last_lighting: prev.as_ref().and_then(|p| p.last_lighting.clone()),
                            last_brightness: prev.as_ref().and_then(|p| p.last_brightness),
                            last_dpi: prev.as_ref().and_then(|p| p.last_dpi),
                            last_poll_rate: prev.as_ref().and_then(|p| p.last_poll_rate),
                            keyboard_layout: prev
                                .as_ref()
                                .map(|p| p.keyboard_layout)
                                .unwrap_or_default(),
                            connected: true,
                            last_seen: util::now_iso(),
                        };
                        store.upsert(new_state);
                        if let Err(e) = store.save() {
                            log::warn!("hotplug: DeviceStore::save failed: {e}");
                        }
                        // Emit device-state-changed.
                        if let Some(ds) = store.get(pid) {
                            let dto = commands::DeviceStateDto::from(ds);
                            drop(store);
                            if let Err(e) = app_for_state.emit("device-state-changed", dto) {
                                log::warn!("hotplug: emit device-state-changed failed: {e}");
                            }
                        }
                    }
                    commands::apply_on_connect(&app_state, pid);
                    tray::refresh(&app_for_state);
                }
                DeviceEvent::Disconnected(pid) => {
                    app_state.animator.forget(pid);
                    app_state.previews.forget(pid);
                    app_state.brightness_watch.forget(pid);
                    // Remove the cached open handle so the next open attempt reopens fresh.
                    app_state.open_devices.lock().unwrap().remove(&pid);

                    {
                        let mut store = app_state.device_states.lock().unwrap();
                        store.set_connected(pid, false, util::now_iso());
                        if let Err(e) = store.save() {
                            log::warn!("hotplug: DeviceStore::save failed: {e}");
                        }
                        if let Some(ds) = store.get(pid) {
                            let dto = commands::DeviceStateDto::from(ds);
                            drop(store);
                            if let Err(e) = app_for_state.emit("device-state-changed", dto) {
                                log::warn!("hotplug: emit device-state-changed failed: {e}");
                            }
                        }
                    }
                    tray::refresh(&app_for_state);
                }
            }
        });
    // Keep the poller running for the lifetime of the app
    std::mem::forget(guard);
}

#[cfg(test)]
mod tests {
    use super::show_window_on_start;

    #[test]
    fn window_hidden_only_when_minimized_with_a_menu_bar_icon() {
        assert!(show_window_on_start(false, true));
        assert!(show_window_on_start(false, false));
        assert!(show_window_on_start(true, false));
        assert!(!show_window_on_start(true, true));
    }
}
