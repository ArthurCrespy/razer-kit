use crate::error::RazerError;
use serde::{Deserialize, Serialize};
#[cfg(any(target_os = "macos", target_os = "linux"))]
use std::sync::{
    atomic::{AtomicBool, AtomicU64, Ordering},
    Arc, Mutex, MutexGuard,
};
use std::thread;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyCode(pub String);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyAction {
    Keystroke(KeyCode),
    Shortcut(Vec<KeyCode>),
    Disable,
    LaunchApp(String),
    /// Trigger a macro by UUID.  The macro is looked up in the active
    /// `DeviceProfile::macros` list at dispatch time.
    RunMacro(Uuid),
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

/// Convert a [`KeyCode`] string wrapper into its `rdev::Key` equivalent.
///
/// This is a thin wrapper around [`parse_keycode`].
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub fn keycode_to_rdev_key(kc: KeyCode) -> Option<rdev::Key> {
    parse_keycode(&kc.0)
}

/// Convert an `rdev::Key` into a [`KeyCode`] string wrapper.
///
/// Returns `None` for keys that have no named representation in this codebase.
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub fn rdev_key_to_keycode(key: rdev::Key) -> Option<KeyCode> {
    use rdev::Key;
    let name = match key {
        Key::KeyA => "KeyA",
        Key::KeyB => "KeyB",
        Key::KeyC => "KeyC",
        Key::KeyD => "KeyD",
        Key::KeyE => "KeyE",
        Key::KeyF => "KeyF",
        Key::KeyG => "KeyG",
        Key::KeyH => "KeyH",
        Key::KeyI => "KeyI",
        Key::KeyJ => "KeyJ",
        Key::KeyK => "KeyK",
        Key::KeyL => "KeyL",
        Key::KeyM => "KeyM",
        Key::KeyN => "KeyN",
        Key::KeyO => "KeyO",
        Key::KeyP => "KeyP",
        Key::KeyQ => "KeyQ",
        Key::KeyR => "KeyR",
        Key::KeyS => "KeyS",
        Key::KeyT => "KeyT",
        Key::KeyU => "KeyU",
        Key::KeyV => "KeyV",
        Key::KeyW => "KeyW",
        Key::KeyX => "KeyX",
        Key::KeyY => "KeyY",
        Key::KeyZ => "KeyZ",

        Key::Num0 => "Num0",
        Key::Num1 => "Num1",
        Key::Num2 => "Num2",
        Key::Num3 => "Num3",
        Key::Num4 => "Num4",
        Key::Num5 => "Num5",
        Key::Num6 => "Num6",
        Key::Num7 => "Num7",
        Key::Num8 => "Num8",
        Key::Num9 => "Num9",

        Key::F1 => "F1",
        Key::F2 => "F2",
        Key::F3 => "F3",
        Key::F4 => "F4",
        Key::F5 => "F5",
        Key::F6 => "F6",
        Key::F7 => "F7",
        Key::F8 => "F8",
        Key::F9 => "F9",
        Key::F10 => "F10",
        Key::F11 => "F11",
        Key::F12 => "F12",

        Key::Space => "Space",
        Key::Return => "Return",
        Key::Tab => "Tab",
        Key::Escape => "Escape",
        Key::Backspace => "BackSpace",
        Key::Delete => "Delete",
        Key::Insert => "Insert",
        Key::Home => "Home",
        Key::End => "End",
        Key::PageUp => "PageUp",
        Key::PageDown => "PageDown",
        Key::CapsLock => "CapsLock",
        Key::PrintScreen => "PrintScreen",
        Key::ScrollLock => "ScrollLock",
        Key::Pause => "Pause",
        Key::NumLock => "NumLock",

        Key::UpArrow => "UpArrow",
        Key::DownArrow => "DownArrow",
        Key::LeftArrow => "LeftArrow",
        Key::RightArrow => "RightArrow",

        Key::ShiftLeft => "ShiftLeft",
        Key::ShiftRight => "ShiftRight",
        Key::ControlLeft => "ControlLeft",
        Key::ControlRight => "ControlRight",
        Key::Alt => "Alt",
        Key::AltGr => "AltGr",
        Key::MetaLeft => "MetaLeft",
        Key::MetaRight => "MetaRight",

        Key::KpReturn => "KpReturn",
        Key::KpMinus => "KpMinus",
        Key::KpPlus => "KpPlus",
        Key::KpMultiply => "KpMultiply",
        Key::KpDivide => "KpDivide",
        Key::Kp0 => "Kp0",
        Key::Kp1 => "Kp1",
        Key::Kp2 => "Kp2",
        Key::Kp3 => "Kp3",
        Key::Kp4 => "Kp4",
        Key::Kp5 => "Kp5",
        Key::Kp6 => "Kp6",
        Key::Kp7 => "Kp7",
        Key::Kp8 => "Kp8",
        Key::Kp9 => "Kp9",
        Key::KpDelete => "KpDelete",

        _ => return None,
    };
    Some(KeyCode(name.to_string()))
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
        KeyAction::Disable => true,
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
        // RunMacro needs the macro list and is dispatched by `on_grab_event`.
        KeyAction::RunMacro(_) => false,
    }
}

/// Mapping table consulted by the shared grab callback.
#[cfg(any(target_os = "macos", target_os = "linux"))]
struct RemapTable {
    generation: u64,
    keys: std::collections::HashMap<rdev::Key, KeyAction>,
    macros: Arc<Vec<crate::features::macros::Macro>>,
}

/// Table currently in effect; `None` lets every event through.
///
/// `rdev::grab` keeps its callback in a process-wide global and cannot be
/// cancelled, so the grab thread is started at most once per process and
/// remapper restarts only swap this table. Starting a second grab would replace
/// the global callback under the running thread (macOS) or fail to re-grab the
/// already-grabbed evdev devices (Linux).
#[cfg(any(target_os = "macos", target_os = "linux"))]
static ACTIVE_TABLE: Mutex<Option<Arc<RemapTable>>> = Mutex::new(None);
#[cfg(any(target_os = "macos", target_os = "linux"))]
static GRAB_RUNNING: AtomicBool = AtomicBool::new(false);
#[cfg(any(target_os = "macos", target_os = "linux"))]
static NEXT_GENERATION: AtomicU64 = AtomicU64::new(1);

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn lock_table() -> MutexGuard<'static, Option<Arc<RemapTable>>> {
    // Never panic inside the OS event callback because of a poisoned lock.
    ACTIVE_TABLE.lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn on_grab_event(event: rdev::Event) -> Option<rdev::Event> {
    // Keystrokes simulated by a playing macro pass through untouched so a
    // macro cannot re-trigger mappings, or itself.
    if crate::features::macros::is_playing() {
        return Some(event);
    }
    let rdev::EventType::KeyPress(key) = event.event_type else {
        return Some(event);
    };
    let Some(table) = lock_table().clone() else {
        return Some(event);
    };
    let Some(action) = table.keys.get(&key) else {
        return Some(event);
    };

    // Handle RunMacro inline — spawn a thread so the grab callback is never
    // blocked.
    if let KeyAction::RunMacro(macro_id) = action {
        let id = *macro_id;
        let macros = Arc::clone(&table.macros);
        thread::spawn(move || {
            if let Some(m) = macros.iter().find(|m| m.id == id) {
                if let Err(e) = crate::features::macros::MacroPlayer::play(m) {
                    log::error!("KeyRemapper: macro playback error: {e}");
                }
            } else {
                log::warn!("KeyRemapper: macro {id} not found in profile");
            }
        });
        return None; // swallow the source key
    }

    if execute_action(action) {
        None
    } else {
        Some(event)
    }
}

/// Start the shared grab thread if it is not running yet.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn ensure_grab_thread() -> Result<(), RazerError> {
    use std::time::Duration;

    if GRAB_RUNNING.swap(true, Ordering::SeqCst) {
        return Ok(());
    }

    let (tx, rx) = std::sync::mpsc::sync_channel::<String>(1);
    thread::Builder::new()
        .name("razer-kit-keyremap".to_string())
        .spawn(move || {
            log::info!("KeyRemapper: grab thread started");
            let result = rdev::grab(on_grab_event);
            GRAB_RUNNING.store(false, Ordering::SeqCst);
            match result {
                Ok(()) => log::info!("KeyRemapper: grab thread finished"),
                Err(e) => {
                    let msg = format!("{e:?}");
                    log::error!("KeyRemapper: grab error: {msg}");
                    let _ = tx.try_send(msg);
                }
            }
        })
        .map_err(|e| {
            GRAB_RUNNING.store(false, Ordering::SeqCst);
            RazerError::RemapError(format!("thread spawn failed: {e}"))
        })?;

    // Wait up to 200ms for the grab thread to report an early init failure.
    // If grab() fails later the error is only logged.
    if let Ok(msg) = rx.recv_timeout(Duration::from_millis(200)) {
        return Err(RazerError::RemapError(msg));
    }
    Ok(())
}

/// Runtime key remapper that intercepts keyboard events via `rdev::grab`.
///
/// All remappers share one grab thread. [`KeyRemapper::start`] installs a new
/// mapping table (replacing the previous one); dropping the remapper, or calling
/// [`KeyRemapper::stop`], removes its table if it is still the active one, after
/// which events pass through unchanged.
pub struct KeyRemapper {
    #[cfg_attr(not(any(target_os = "macos", target_os = "linux")), allow(dead_code))]
    generation: u64,
}

impl KeyRemapper {
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    pub fn start(
        mappings: Vec<KeyMapping>,
        macros: Vec<crate::features::macros::Macro>,
    ) -> Result<Self, RazerError> {
        let mut keys = std::collections::HashMap::new();
        for mapping in &mappings {
            match parse_keycode(&mapping.source.0) {
                Some(key) => {
                    keys.insert(key, mapping.action.clone());
                }
                None => {
                    log::warn!(
                        "KeyRemapper: unknown source keycode {:?}, mapping ignored",
                        mapping.source.0
                    );
                }
            }
        }

        let active_mapping_count = keys.len();
        let generation = NEXT_GENERATION.fetch_add(1, Ordering::SeqCst);
        *lock_table() = Some(Arc::new(RemapTable {
            generation,
            keys,
            macros: Arc::new(macros),
        }));
        let remapper = Self { generation };

        // On failure `remapper` is dropped, which removes its table again.
        ensure_grab_thread()?;

        log::info!(
            "KeyRemapper: started with {} active mappings",
            active_mapping_count
        );
        Ok(remapper)
    }

    /// Deactivate this remapper's mappings. Equivalent to dropping it.
    pub fn stop(self) {}
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
impl Drop for KeyRemapper {
    fn drop(&mut self) {
        let mut table = lock_table();
        if table
            .as_ref()
            .is_some_and(|t| t.generation == self.generation)
        {
            *table = None;
            log::info!("KeyRemapper: mappings deactivated");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keycode_roundtrip_serde() {
        let mapping = KeyMapping {
            source: KeyCode("KeyA".to_string()),
            action: KeyAction::Keystroke(KeyCode("KeyB".to_string())),
        };
        let json = serde_json::to_string(&mapping).unwrap();
        let back: KeyMapping = serde_json::from_str(&json).unwrap();
        assert_eq!(mapping, back);
    }

    #[test]
    fn key_action_variants_serde() {
        let test_uuid = Uuid::parse_str("550e8400-e29b-41d4-a716-446655440000").unwrap();
        let actions = vec![
            KeyAction::Disable,
            KeyAction::Keystroke(KeyCode("F5".to_string())),
            KeyAction::Shortcut(vec![
                KeyCode("ControlLeft".to_string()),
                KeyCode("KeyC".to_string()),
            ]),
            KeyAction::LaunchApp("/usr/bin/open".to_string()),
            KeyAction::RunMacro(test_uuid),
        ];
        for action in &actions {
            let json = serde_json::to_string(action).unwrap();
            let back: KeyAction = serde_json::from_str(&json).unwrap();
            assert_eq!(action, &back);
        }
    }

    #[test]
    fn run_macro_serde_shape() {
        let id = Uuid::parse_str("550e8400-e29b-41d4-a716-446655440000").unwrap();
        let action = KeyAction::RunMacro(id);
        let json = serde_json::to_string(&action).unwrap();
        // Should serialise as {"run_macro": "<uuid>"}
        assert!(
            json.contains("run_macro"),
            "expected run_macro in JSON, got: {json}"
        );
        let back: KeyAction = serde_json::from_str(&json).unwrap();
        assert_eq!(action, back);
    }

    #[cfg(any(target_os = "macos", target_os = "linux"))]
    #[test]
    fn parse_keycode_known_keys() {
        assert!(parse_keycode("KeyA").is_some());
        assert!(parse_keycode("ShiftLeft").is_some());
        assert!(parse_keycode("F12").is_some());
        assert!(parse_keycode("Space").is_some());
        assert!(parse_keycode("Num0").is_some());
        assert!(parse_keycode("UpArrow").is_some());
    }

    #[cfg(any(target_os = "macos", target_os = "linux"))]
    #[test]
    fn parse_keycode_unknown_returns_none() {
        assert!(parse_keycode("NotAKey").is_none());
        assert!(parse_keycode("").is_none());
        assert!(parse_keycode("F99").is_none());
    }
}
