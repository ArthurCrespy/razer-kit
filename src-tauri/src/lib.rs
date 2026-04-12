pub mod commands;
pub mod tray;

pub use razer_kit_core as core;

use std::time::Duration;

use serde::Serialize;
use tauri::{Emitter, Manager};

use commands::AppState;
use razer_kit_core::hid::DeviceEvent;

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
        .manage(state)
        .setup(|app| {
            tray::create_tray(app)?;
            let state = app.state::<AppState>();
            commands::auto_restore_profile(&state);
            spawn_hotplug(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_connected_devices,
            commands::get_device_info,
            commands::set_lighting_effect,
            commands::set_brightness,
            commands::get_brightness,
            commands::get_profiles,
            commands::save_profile,
            commands::apply_profile,
            commands::delete_profile,
        ])
        .run(tauri::generate_context!())
        .expect("error while running razer-kit");
}

/// Start the background hotplug poller. `DeviceManager::start_polling`
/// spawns its own thread, events are re-broadcast to the webview on the
/// `device-event` channel so the frontend can update its device list
/// without polling itself
fn spawn_hotplug(handle: &tauri::AppHandle) {
    let app_for_emit = handle.clone();
    let state = handle.state::<AppState>();
    let guard = state
        .device_manager
        .start_polling(Duration::from_secs(3), move |event| {
            let payload = match event {
                DeviceEvent::Connected(info) => DeviceEventPayload::Connected {
                    product_id: info.product_id,
                    name: info.name,
                    device_type: match info.device_type {
                        razer_kit_core::database::DeviceType::Keyboard => "keyboard".into(),
                        razer_kit_core::database::DeviceType::Mouse => "mouse".into(),
                    },
                },
                DeviceEvent::Disconnected(pid) => {
                    DeviceEventPayload::Disconnected { product_id: pid }
                }
            };
            if let Err(e) = app_for_emit.emit("device-event", payload) {
                log::warn!("failed to emit device-event: {e}");
            }
        });
    // Keep the poller running for the lifetime of the app
    std::mem::forget(guard);
}
