#[cfg(any(target_os = "macos", target_os = "linux"))]
use crate::error::RazerError;
#[cfg(any(target_os = "macos", target_os = "linux"))]
use crate::features::key_engine::{Bindings, KeyEngine};
use serde::{Deserialize, Serialize};
#[cfg(any(target_os = "macos", target_os = "linux"))]
use std::sync::{
    atomic::{AtomicBool, AtomicU64, Ordering},
    Arc, LazyLock, Mutex, MutexGuard,
};
#[cfg(any(target_os = "macos", target_os = "linux"))]
use std::thread;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct KeyCode(pub String);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyAction {
    Keystroke(KeyCode),
    Shortcut(Vec<KeyCode>),
    Disable,
    LaunchApp(String),
    RunMacro(Uuid),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Layer {
    #[default]
    Standard,
    Hypershift,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyMapping {
    pub source: KeyCode,
    pub action: KeyAction,
    #[serde(default)]
    pub layer: Layer,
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
        Key::Function => "Function",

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

        Key::Minus => "Minus",
        Key::Equal => "Equal",
        Key::LeftBracket => "LeftBracket",
        Key::RightBracket => "RightBracket",
        Key::SemiColon => "SemiColon",
        Key::Quote => "Quote",
        Key::BackQuote => "BackQuote",
        Key::BackSlash => "BackSlash",
        Key::Comma => "Comma",
        Key::Dot => "Dot",
        Key::Slash => "Slash",
        k if k == INTL_BACKSLASH => "IntlBackslash",
        k if k == CONTEXT_MENU => "ContextMenu",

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

        #[cfg(target_os = "macos")]
        Key::Unknown(code) => {
            return crate::features::key_tap::macos::key_name(code.try_into().ok()?)
        }

        _ => return None,
    };
    Some(KeyCode(name.to_string()))
}

// TODO: macOS swaps key codes 10 and 50 on some ISO keyboards
// This key may be reported as BackQuote there; untested on hardware.
#[cfg(target_os = "macos")]
const INTL_BACKSLASH: rdev::Key = rdev::Key::Unknown(10);
#[cfg(target_os = "linux")]
const INTL_BACKSLASH: rdev::Key = rdev::Key::IntlBackslash;

#[cfg(target_os = "macos")]
const CONTEXT_MENU: rdev::Key = rdev::Key::Unknown(110);
// X11 key code: the key can be sent, but rdev does not report it when it is grabbed
#[cfg(target_os = "linux")]
const CONTEXT_MENU: rdev::Key = rdev::Key::Unknown(135);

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
        "Function" => Some(Key::Function),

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

        "Minus" => Some(Key::Minus),
        "Equal" => Some(Key::Equal),
        "LeftBracket" => Some(Key::LeftBracket),
        "RightBracket" => Some(Key::RightBracket),
        "SemiColon" => Some(Key::SemiColon),
        "Quote" => Some(Key::Quote),
        "BackQuote" => Some(Key::BackQuote),
        "BackSlash" => Some(Key::BackSlash),
        "IntlBackslash" => Some(INTL_BACKSLASH),
        "ContextMenu" => Some(CONTEXT_MENU),
        "Comma" => Some(Key::Comma),
        "Dot" => Some(Key::Dot),
        "Slash" => Some(Key::Slash),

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

/// Command that launches `path`. Opened through `open` in macOS; otherwise executed directly
pub fn launch_command(path: &str, macos: bool) -> std::process::Command {
    use std::process::Command;

    if macos && path.trim_end_matches('/').to_lowercase().ends_with(".app") {
        let mut cmd = Command::new("open");
        cmd.arg(path);
        cmd
    } else {
        Command::new(path)
    }
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[derive(Default)]
struct Active {
    generation: u64,
    macros: Arc<Vec<crate::features::macros::Macro>>,
}

/// The key tap cannot be cancelled, so its thread is started at most once per process and remapper restarts only swap
/// the bindings of the engine
#[cfg(any(target_os = "macos", target_os = "linux"))]
static ENGINE: LazyLock<Mutex<KeyEngine>> = LazyLock::new(Mutex::default);
#[cfg(any(target_os = "macos", target_os = "linux"))]
static ACTIVE: LazyLock<Mutex<Active>> = LazyLock::new(Mutex::default);
#[cfg(any(target_os = "macos", target_os = "linux"))]
static TAP_RUNNING: AtomicBool = AtomicBool::new(false);
#[cfg(any(target_os = "macos", target_os = "linux"))]
static NEXT_GENERATION: AtomicU64 = AtomicU64::new(1);

#[cfg(any(target_os = "macos", target_os = "linux"))]
pub(crate) fn lock_engine() -> MutexGuard<'static, KeyEngine> {
    // Never panic inside the OS event callback because of a poisoned lock
    ENGINE.lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn lock_active() -> MutexGuard<'static, Active> {
    ACTIVE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Returns at once: the caller is the OS event callback
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub(crate) fn run_action(action: KeyAction) {
    use std::process::Stdio;

    let macros = Arc::clone(&lock_active().macros);
    thread::spawn(move || match action {
        KeyAction::LaunchApp(path) => {
            log::info!("KeyRemapper: launching {path:?}");
            let status = launch_command(&path, cfg!(target_os = "macos"))
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
            if let Err(e) = status {
                log::error!("KeyRemapper: failed to launch {path:?}: {e}");
            }
        }
        KeyAction::RunMacro(id) => match macros.iter().find(|m| m.id == id) {
            Some(m) => {
                if let Err(e) = crate::features::macros::MacroPlayer::play(m) {
                    log::error!("KeyRemapper: macro playback error: {e}");
                }
            }
            None => log::warn!("KeyRemapper: macro {id} not found in profile"),
        },
        KeyAction::Keystroke(_) | KeyAction::Shortcut(_) | KeyAction::Disable => {}
    });
}

/// The name the key tap gives to a key, which older profiles may spell differently
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn known_key(key: &KeyCode) -> Option<KeyCode> {
    let known = parse_keycode(&key.0).and_then(rdev_key_to_keycode);
    if known.is_none() {
        log::warn!("KeyRemapper: unknown key {:?}, ignored", key.0);
    }
    known
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn build_bindings(mappings: &[KeyMapping], hypershift_keys: &[KeyCode]) -> Bindings {
    let mut bindings = Bindings {
        hypershift_keys: hypershift_keys.iter().filter_map(known_key).collect(),
        ..Bindings::default()
    };
    for mapping in mappings {
        let Some(source) = known_key(&mapping.source) else {
            continue;
        };
        let action = match &mapping.action {
            KeyAction::Keystroke(key) => known_key(key).map(KeyAction::Keystroke),
            KeyAction::Shortcut(keys) => Some(KeyAction::Shortcut(
                keys.iter().filter_map(known_key).collect(),
            )),
            action => Some(action.clone()),
        };
        let layer = match mapping.layer {
            Layer::Standard => &mut bindings.standard,
            Layer::Hypershift => &mut bindings.hypershift,
        };
        if let Some(action) = action {
            layer.insert(source, action);
        }
    }
    bindings
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn ensure_tap_thread() -> Result<(), RazerError> {
    use std::time::Duration;

    if TAP_RUNNING.swap(true, Ordering::SeqCst) {
        return Ok(());
    }

    let (tx, rx) = std::sync::mpsc::sync_channel::<String>(1);
    thread::Builder::new()
        .name("razer-kit-keyremap".to_string())
        .spawn(move || {
            log::info!("KeyRemapper: tap thread started");
            let result = crate::features::key_tap::run();
            TAP_RUNNING.store(false, Ordering::SeqCst);
            match result {
                Ok(()) => log::info!("KeyRemapper: tap thread finished"),
                Err(msg) => {
                    log::error!("KeyRemapper: tap error: {msg}");
                    let _ = tx.try_send(msg);
                }
            }
        })
        .map_err(|e| {
            TAP_RUNNING.store(false, Ordering::SeqCst);
            RazerError::RemapError(format!("thread spawn failed: {e}"))
        })?;

    // Wait up to 200ms for the thread to report an early failure. A later one is only logged
    if let Ok(msg) = rx.recv_timeout(Duration::from_millis(200)) {
        return Err(RazerError::RemapError(msg));
    }
    Ok(())
}

pub struct KeyRemapper {
    #[cfg_attr(not(any(target_os = "macos", target_os = "linux")), allow(dead_code))]
    generation: u64,
}

impl KeyRemapper {
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    pub fn start(
        mappings: Vec<KeyMapping>,
        macros: Vec<crate::features::macros::Macro>,
        hypershift_keys: Vec<KeyCode>,
    ) -> Result<Self, RazerError> {
        // TODO: the Fn key of some keyboards (Huntsman Mini included) may be handled by the
        // firmware and never reach the OS, so the hypershift layer would never activate
        let bindings = build_bindings(&mappings, &hypershift_keys);
        let count = bindings.standard.len() + bindings.hypershift.len();
        let generation = NEXT_GENERATION.fetch_add(1, Ordering::SeqCst);
        {
            let mut active = lock_active();
            active.generation = generation;
            active.macros = Arc::new(macros);
            lock_engine().set_bindings(bindings);
        }
        let remapper = Self { generation };

        // On failure `remapper` is dropped, which removes its bindings again
        ensure_tap_thread()?;

        log::info!("KeyRemapper: started with {count} active mappings");
        Ok(remapper)
    }

    /// Deactivate this remapper's mappings. Equivalent to dropping it
    pub fn stop(self) {}
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
impl Drop for KeyRemapper {
    fn drop(&mut self) {
        let active = lock_active();
        if active.generation == self.generation {
            lock_engine().set_bindings(Bindings::default());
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
            layer: Layer::Hypershift,
        };
        let json = serde_json::to_string(&mapping).unwrap();
        assert!(json.contains(r#""layer":"hypershift""#), "got: {json}");
        let back: KeyMapping = serde_json::from_str(&json).unwrap();
        assert_eq!(mapping, back);
    }

    #[test]
    fn mapping_without_layer_loads_as_standard() {
        let json = r#"{"source":"KeyA","action":"disable"}"#;
        let mapping: KeyMapping = serde_json::from_str(json).unwrap();
        assert_eq!(mapping.layer, Layer::Standard);
    }

    fn command_line(path: &str, macos: bool) -> (String, Vec<String>) {
        let cmd = launch_command(path, macos);
        (
            cmd.get_program().to_string_lossy().into_owned(),
            cmd.get_args()
                .map(|a| a.to_string_lossy().into_owned())
                .collect(),
        )
    }

    #[test]
    fn launch_app_bundle_on_macos_uses_open() {
        assert_eq!(
            command_line("/Applications/Safari.app", true),
            (
                "open".to_string(),
                vec!["/Applications/Safari.app".to_string()]
            )
        );
        assert_eq!(command_line("/Applications/Safari.app/", true).0, "open");
    }

    #[test]
    fn launch_other_paths_are_unchanged() {
        assert_eq!(
            command_line("/Applications/Safari.app", false),
            ("/Applications/Safari.app".to_string(), Vec::new())
        );
        assert_eq!(
            command_line("/usr/bin/firefox", true),
            ("/usr/bin/firefox".to_string(), Vec::new())
        );
    }

    #[cfg(any(target_os = "macos", target_os = "linux"))]
    #[test]
    fn function_key_converts_both_ways() {
        assert_eq!(parse_keycode("Function"), Some(rdev::Key::Function));
        assert_eq!(
            rdev_key_to_keycode(rdev::Key::Function),
            Some(KeyCode("Function".to_string()))
        );
    }

    #[cfg(any(target_os = "macos", target_os = "linux"))]
    #[test]
    fn punctuation_and_menu_keys_convert_both_ways() {
        for name in [
            "Minus",
            "Equal",
            "LeftBracket",
            "RightBracket",
            "SemiColon",
            "Quote",
            "BackQuote",
            "BackSlash",
            "IntlBackslash",
            "Comma",
            "Dot",
            "Slash",
            "ContextMenu",
        ] {
            let key = parse_keycode(name).unwrap_or_else(|| panic!("{name} is unknown"));
            assert_eq!(rdev_key_to_keycode(key), Some(KeyCode(name.to_string())));
        }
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

    #[cfg(any(target_os = "macos", target_os = "linux"))]
    #[test]
    fn bindings_keep_known_keys_under_one_name() {
        let map = |source: &str, target: &str, layer| KeyMapping {
            source: KeyCode(source.to_string()),
            action: KeyAction::Keystroke(KeyCode(target.to_string())),
            layer,
        };
        let key = |name: &str| KeyCode(name.to_string());
        let bindings = build_bindings(
            &[
                map("Enter", "Backspace", Layer::Standard),
                map("NotAKey", "KeyA", Layer::Standard),
                map("KeyA", "NotAKey", Layer::Standard),
                map("ControlRight", "Delete", Layer::Hypershift),
            ],
            &[key("AltGr")],
        );
        assert_eq!(bindings.standard.len(), 1);
        assert_eq!(
            bindings.standard[&key("Return")],
            KeyAction::Keystroke(key("BackSpace"))
        );
        assert_eq!(
            bindings.hypershift[&key("ControlRight")],
            KeyAction::Keystroke(key("Delete"))
        );
        assert!(bindings.hypershift_keys.contains(&key("AltGr")));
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
