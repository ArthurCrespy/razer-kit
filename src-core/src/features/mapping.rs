use crate::error::RazerError;
use serde::{Deserialize, Serialize};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::thread::{self, JoinHandle};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyCode(pub String);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyAction {
    Keystroke(KeyCode),
    Shortcut(Vec<KeyCode>),
    Disable,
    LaunchApp(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyMapping {
    pub source: KeyCode,
    pub action: KeyAction,
}

/// Returns `true` when macOS Accessibility permission has been granted
/// Returns `true` on non-macOS platforms
pub fn accessibility_granted() -> bool {
    #[cfg(target_os = "macos")]
    {
        // AXIsProcessTrusted lives in the ApplicationServices umbrella framework
        // Minimal FFI is declared to avoid pulling in extra crates
        #[link(name = "ApplicationServices", kind = "framework")]
        extern "C" {
            fn AXIsProcessTrusted() -> bool;
        }
        // SAFETY: pure C query with no side effects and no pointer arguments
        unsafe { AXIsProcessTrusted() }
    }
    #[cfg(not(target_os = "macos"))]
    {
        true
    }
}

/// Shows the macOS "grant Accessibility access" system prompt
/// Logs a warning if CoreFoundation allocation unexpectedly fails
/// No-op on non-macOS platforms
pub fn accessibility_prompt() {
    #[cfg(target_os = "macos")]
    {
        // kAXTrustedCheckOptionPrompt is a CFStringRef export
        // rebuild its string value manually to avoid importing the symbol
        use std::os::raw::c_void;

        #[link(name = "ApplicationServices", kind = "framework")]
        extern "C" {
            fn AXIsProcessTrustedWithOptions(options: *const c_void) -> bool;

            fn CFDictionaryCreate(
                allocator: *const c_void,
                keys: *const *const c_void,
                values: *const *const c_void,
                num_values: isize,
                key_callbacks: *const c_void,
                value_callbacks: *const c_void,
            ) -> *const c_void;
            fn CFRelease(cf: *const c_void);

            fn CFStringCreateWithCString(
                alloc: *const c_void,
                c_str: *const i8,
                encoding: u32,
            ) -> *const c_void;

            static kCFBooleanTrue: *const c_void;

        }

        const CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;

        // SAFETY: all CF calls are null-checked before use
        // Every CF object created is released via CFRelease
        // No Rust references alias the raw pointers
        unsafe {
            let key_str = c"AXTrustedCheckOptionPrompt";

            let cf_key = CFStringCreateWithCString(
                std::ptr::null(),
                key_str.as_ptr(),
                CF_STRING_ENCODING_UTF8,
            );
            if cf_key.is_null() {
                log::warn!(
                    "accessibility_prompt: CFStringCreateWithCString returned NULL, \
                     cannot display prompt. Grant Accessibility permission manually in \
                     System Settings → Privacy & Security → Accessibility."
                );
                return;
            }

            let keys: [*const c_void; 1] = [cf_key];
            let values: [*const c_void; 1] = [kCFBooleanTrue];

            let dict = CFDictionaryCreate(
                std::ptr::null(),
                keys.as_ptr(),
                values.as_ptr(),
                1,
                std::ptr::null(),
                std::ptr::null(),
            );

            if dict.is_null() {
                CFRelease(cf_key);
                log::warn!("accessibility_prompt: CFDictionaryCreate returned NULL.");
                return;
            }

            AXIsProcessTrustedWithOptions(dict);
            CFRelease(dict);
            CFRelease(cf_key);
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        // No-op
    }
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
pub fn parse_keycode(name: &str) -> Option<rdev::Key> {
    use rdev::Key;
    match name {
        "KeyA" => Some(Key::KeyA),
        "KeyB" => Some(Key::KeyB),
        "KeyC" => Some(Key::KeyC),
        "KeyD" => Some(Key::KeyD),
        "KeyE" => Some(Key::KeyE),
        "KeyF" => Some(Key::KeyF),
        "KeyG" => Some(Key::KeyG),
        "KeyH" => Some(Key::KeyH),
        "KeyI" => Some(Key::KeyI),
        "KeyJ" => Some(Key::KeyJ),
        "KeyK" => Some(Key::KeyK),
        "KeyL" => Some(Key::KeyL),
        "KeyM" => Some(Key::KeyM),
        "KeyN" => Some(Key::KeyN),
        "KeyO" => Some(Key::KeyO),
        "KeyP" => Some(Key::KeyP),
        "KeyQ" => Some(Key::KeyQ),
        "KeyR" => Some(Key::KeyR),
        "KeyS" => Some(Key::KeyS),
        "KeyT" => Some(Key::KeyT),
        "KeyU" => Some(Key::KeyU),
        "KeyV" => Some(Key::KeyV),
        "KeyW" => Some(Key::KeyW),
        "KeyX" => Some(Key::KeyX),
        "KeyY" => Some(Key::KeyY),
        "KeyZ" => Some(Key::KeyZ),

        "Num0" => Some(Key::Num0),
        "Num1" => Some(Key::Num1),
        "Num2" => Some(Key::Num2),
        "Num3" => Some(Key::Num3),
        "Num4" => Some(Key::Num4),
        "Num5" => Some(Key::Num5),
        "Num6" => Some(Key::Num6),
        "Num7" => Some(Key::Num7),
        "Num8" => Some(Key::Num8),
        "Num9" => Some(Key::Num9),

        "F1" => Some(Key::F1),
        "F2" => Some(Key::F2),
        "F3" => Some(Key::F3),
        "F4" => Some(Key::F4),
        "F5" => Some(Key::F5),
        "F6" => Some(Key::F6),
        "F7" => Some(Key::F7),
        "F8" => Some(Key::F8),
        "F9" => Some(Key::F9),
        "F10" => Some(Key::F10),
        "F11" => Some(Key::F11),
        "F12" => Some(Key::F12),

        "Space" => Some(Key::Space),
        "Return" | "Enter" => Some(Key::Return),
        "Tab" => Some(Key::Tab),
        "Escape" => Some(Key::Escape),
        "BackSpace" | "Backspace" => Some(Key::Backspace),
        "Delete" => Some(Key::Delete),
        "Insert" => Some(Key::Insert),
        "Home" => Some(Key::Home),
        "End" => Some(Key::End),
        "PageUp" => Some(Key::PageUp),
        "PageDown" => Some(Key::PageDown),
        "CapsLock" => Some(Key::CapsLock),
        "PrintScreen" => Some(Key::PrintScreen),
        "ScrollLock" => Some(Key::ScrollLock),
        "Pause" => Some(Key::Pause),
        "NumLock" => Some(Key::NumLock),

        "UpArrow" => Some(Key::UpArrow),
        "DownArrow" => Some(Key::DownArrow),
        "LeftArrow" => Some(Key::LeftArrow),
        "RightArrow" => Some(Key::RightArrow),

        "ShiftLeft" => Some(Key::ShiftLeft),
        "ShiftRight" => Some(Key::ShiftRight),
        "ControlLeft" => Some(Key::ControlLeft),
        "ControlRight" => Some(Key::ControlRight),
        "Alt" => Some(Key::Alt),
        "AltGr" => Some(Key::AltGr),
        "MetaLeft" => Some(Key::MetaLeft),
        "MetaRight" => Some(Key::MetaRight),

        "KpReturn" => Some(Key::KpReturn),
        "KpMinus" => Some(Key::KpMinus),
        "KpPlus" => Some(Key::KpPlus),
        "KpMultiply" => Some(Key::KpMultiply),
        "KpDivide" => Some(Key::KpDivide),
        "Kp0" => Some(Key::Kp0),
        "Kp1" => Some(Key::Kp1),
        "Kp2" => Some(Key::Kp2),
        "Kp3" => Some(Key::Kp3),
        "Kp4" => Some(Key::Kp4),
        "Kp5" => Some(Key::Kp5),
        "Kp6" => Some(Key::Kp6),
        "Kp7" => Some(Key::Kp7),
        "Kp8" => Some(Key::Kp8),
        "Kp9" => Some(Key::Kp9),
        "KpDelete" => Some(Key::KpDelete),

        _ => None,
    }
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn simulate_key(key: rdev::Key) {
    use rdev::{simulate, EventType};
    use std::time::Duration;

    if let Err(e) = simulate(&EventType::KeyPress(key)) {
        log::error!("simulate KeyPress({key:?}): {e:?}");
    }
    // Small delay to ensure the OS processes events in order
    thread::sleep(Duration::from_micros(20));
    if let Err(e) = simulate(&EventType::KeyRelease(key)) {
        log::error!("simulate KeyRelease({key:?}): {e:?}");
    }
}

/// Returns `true` when the original event should be suppressed (swallowed)
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn execute_action(action: &KeyAction) -> bool {
    use std::process::{Command, Stdio};

    match action {
        KeyAction::Disable => {
            true
        }
        KeyAction::Keystroke(code) => {
            match parse_keycode(&code.0) {
                Some(key) => simulate_key(key),
                None => log::warn!(
                    "KeyRemapper: unknown target keycode {:?}, dropping action",
                    code.0
                ),
            }
            true
        }
        KeyAction::Shortcut(codes) => {
            let keys: Vec<rdev::Key> = codes
                .iter()
                .filter_map(|c| {
                    let k = parse_keycode(&c.0);
                    if k.is_none() {
                        log::warn!("KeyRemapper: unknown shortcut keycode {:?}, skipping", c.0);
                    }
                    k
                })
                .collect();

            use rdev::{simulate, EventType};
            use std::time::Duration;

            for &k in &keys {
                if let Err(e) = simulate(&EventType::KeyPress(k)) {
                    log::error!("simulate KeyPress({k:?}): {e:?}");
                }
                thread::sleep(Duration::from_micros(20));
            }
            for &k in keys.iter().rev() {
                if let Err(e) = simulate(&EventType::KeyRelease(k)) {
                    log::error!("simulate KeyRelease({k:?}): {e:?}");
                }
                thread::sleep(Duration::from_micros(20));
            }
            true
        }
        KeyAction::LaunchApp(path) => {
            log::info!("KeyRemapper: launching {:?}", path);
            match Command::new(path)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
            {
                Ok(_) => {}
                Err(e) => log::error!("KeyRemapper: failed to launch {:?}: {}", path, e),
            }
            false
        }
    }
}

/// Runtime key remapper that intercepts keyboard events via `rdev::grab`
/// [`KeyRemapper::start`] spawns a dedicated OS thread
/// `rdev::grab` is a blocking call with no built-in cancellation mechanism
/// [`KeyRemapper::stop`] sets an `AtomicBool` flag and attempts to join the thread
/// It can only check the flag between events so it will exit on the next keyboard
/// event after `stop()` is called (or when the OS terminates the process)
