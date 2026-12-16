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

/// Layer a mapping belongs to: `Hypershift` mappings only apply while the
/// device's hypershift key is held.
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

/// Outcome of looking an event up in a [`LayeredMap`].
#[derive(Debug, PartialEq, Eq)]
pub enum LayerLookup<'a, A> {
    /// The event is the hypershift key itself: drop it.
    Swallow,
    /// Run this action for the key.
    Action(&'a A),
    /// No mapping applies: let the event through.
    PassThrough,
}

/// Standard and hypershift mapping tables plus the held state of the
/// hypershift key. Pure data: the grab callback feeds it events.
pub struct LayeredMap<K, A> {
    standard: std::collections::HashMap<K, A>,
    hypershift: std::collections::HashMap<K, A>,
    hypershift_keys: std::collections::HashSet<K>,
    held: std::sync::atomic::AtomicBool,
}

impl<K: std::hash::Hash + Eq, A> LayeredMap<K, A> {
    pub fn new(
        standard: std::collections::HashMap<K, A>,
        hypershift: std::collections::HashMap<K, A>,
        hypershift_keys: std::collections::HashSet<K>,
    ) -> Self {
        Self {
            standard,
            hypershift,
            hypershift_keys,
            held: std::sync::atomic::AtomicBool::new(false),
        }
    }

    pub fn len(&self) -> usize {
        self.standard.len() + self.hypershift.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Resolve a key event. A hypershift key is always swallowed (press,
    /// auto-repeat and release) and updates the held state; other presses look
    /// in the hypershift table first while it is held, then in the standard one.
    pub fn resolve(&self, key: &K, pressed: bool) -> LayerLookup<'_, A> {
        use std::sync::atomic::Ordering;

        if self.hypershift_keys.contains(key) {
            self.held.store(pressed, Ordering::SeqCst);
            return LayerLookup::Swallow;
        }
        if !pressed {
            return LayerLookup::PassThrough;
        }
        if self.held.load(Ordering::SeqCst) {
            if let Some(action) = self.hypershift.get(key) {
                return LayerLookup::Action(action);
            }
        }
        match self.standard.get(key) {
            Some(action) => LayerLookup::Action(action),
            None => LayerLookup::PassThrough,
        }
    }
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

// TODO: macOS swaps key codes 10 and 50 on some ISO keyboards, so this key may
// be reported as BackQuote there; untested on hardware.
#[cfg(target_os = "macos")]
const INTL_BACKSLASH: rdev::Key = rdev::Key::Unknown(10);
#[cfg(target_os = "linux")]
const INTL_BACKSLASH: rdev::Key = rdev::Key::IntlBackslash;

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

/// Command that launches `path`. A macOS `.app` bundle is a directory, so it
/// is opened through `open`; anything else is executed as is.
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

/// Returns `true` when the original key event must be swallowed once the
/// action has run: every mapped action replaces the source key.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn suppresses_source(action: &KeyAction) -> bool {
    match action {
        KeyAction::Disable
        | KeyAction::Keystroke(_)
        | KeyAction::Shortcut(_)
        | KeyAction::LaunchApp(_)
        | KeyAction::RunMacro(_) => true,
    }
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn execute_action(action: &KeyAction) {
    use std::process::Stdio;

    match action {
        KeyAction::Disable => {}
        KeyAction::Keystroke(code) => match parse_keycode(&code.0) {
            Some(key) => simulate_key(key),
            None => log::warn!(
                "KeyRemapper: unknown target keycode {:?}, dropping action",
                code.0
            ),
        },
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
        }
        KeyAction::LaunchApp(path) => {
            log::info!("KeyRemapper: launching {:?}", path);
            match launch_command(path, cfg!(target_os = "macos"))
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
            {
                Ok(_) => {}
                Err(e) => log::error!("KeyRemapper: failed to launch {:?}: {}", path, e),
            }
        }
        // RunMacro needs the macro list and is dispatched by `on_grab_event`.
        KeyAction::RunMacro(_) => {}
    }
}

/// Mapping table consulted by the shared grab callback.
#[cfg(any(target_os = "macos", target_os = "linux"))]
struct RemapTable {
    generation: u64,
    keys: LayeredMap<rdev::Key, KeyAction>,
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
    let (key, pressed) = match event.event_type {
        rdev::EventType::KeyPress(key) => (key, true),
        rdev::EventType::KeyRelease(key) => (key, false),
        _ => return Some(event),
    };
    let Some(table) = lock_table().clone() else {
        return Some(event);
    };
    let action = match table.keys.resolve(&key, pressed) {
        LayerLookup::Swallow => return None,
        LayerLookup::PassThrough => return Some(event),
        LayerLookup::Action(action) => action,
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

    execute_action(action);
    if suppresses_source(action) {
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
        hypershift_keys: Vec<KeyCode>,
    ) -> Result<Self, RazerError> {
        let mut standard = std::collections::HashMap::new();
        let mut hypershift = std::collections::HashMap::new();
        for mapping in &mappings {
            match parse_keycode(&mapping.source.0) {
                Some(key) => {
                    let layer = match mapping.layer {
                        Layer::Standard => &mut standard,
                        Layer::Hypershift => &mut hypershift,
                    };
                    layer.insert(key, mapping.action.clone());
                }
                None => {
                    log::warn!(
                        "KeyRemapper: unknown source keycode {:?}, mapping ignored",
                        mapping.source.0
                    );
                }
            }
        }

        // TODO: the Fn key of some keyboards (Huntsman Mini included) may be
        // handled by the firmware and never reach the OS, so the hypershift
        // layer would never activate; untested on hardware.
        let mut hypershift_set = std::collections::HashSet::new();
        for code in &hypershift_keys {
            match parse_keycode(&code.0) {
                Some(key) => {
                    hypershift_set.insert(key);
                }
                None => log::warn!(
                    "KeyRemapper: unknown hypershift keycode {:?}, ignored",
                    code.0
                ),
            }
        }

        let keys = LayeredMap::new(standard, hypershift, hypershift_set);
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

    fn layered() -> LayeredMap<u8, &'static str> {
        const FN: u8 = 0;
        const A: u8 = 1;
        const B: u8 = 2;
        LayeredMap::new(
            [(A, "std_a"), (B, "std_b")].into_iter().collect(),
            [(A, "hyper_a")].into_iter().collect(),
            [FN].into_iter().collect(),
        )
    }

    #[test]
    fn layers_standard_only_when_not_held() {
        let map = layered();
        assert_eq!(map.resolve(&1, true), LayerLookup::Action(&"std_a"));
        assert_eq!(map.resolve(&9, true), LayerLookup::PassThrough);
    }

    #[test]
    fn layers_hypershift_first_while_held() {
        let map = layered();
        assert_eq!(map.resolve(&0, true), LayerLookup::Swallow);
        assert_eq!(map.resolve(&1, true), LayerLookup::Action(&"hyper_a"));
    }

    #[test]
    fn layers_fall_back_to_standard_while_held() {
        let map = layered();
        map.resolve(&0, true);
        assert_eq!(map.resolve(&2, true), LayerLookup::Action(&"std_b"));
    }

    #[test]
    fn layers_release_clears_held_and_is_swallowed() {
        let map = layered();
        map.resolve(&0, true);
        assert_eq!(map.resolve(&0, true), LayerLookup::Swallow, "auto-repeat");
        assert_eq!(map.resolve(&0, false), LayerLookup::Swallow);
        assert_eq!(map.resolve(&1, true), LayerLookup::Action(&"std_a"));
    }

    #[test]
    fn layers_key_release_passes_through() {
        let map = layered();
        assert_eq!(map.resolve(&1, false), LayerLookup::PassThrough);
    }

    #[test]
    fn layers_new_table_starts_released() {
        let held = layered();
        held.resolve(&0, true);
        let fresh = layered();
        assert_eq!(fresh.resolve(&1, true), LayerLookup::Action(&"std_a"));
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
    fn punctuation_keys_convert_both_ways() {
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
    fn every_action_suppresses_the_source_key() {
        let id = Uuid::parse_str("550e8400-e29b-41d4-a716-446655440000").unwrap();
        let actions = [
            KeyAction::Disable,
            KeyAction::Keystroke(KeyCode("F5".to_string())),
            KeyAction::Shortcut(vec![KeyCode("KeyC".to_string())]),
            KeyAction::LaunchApp("/usr/bin/true".to_string()),
            KeyAction::RunMacro(id),
        ];
        for action in &actions {
            assert!(suppresses_source(action), "{action:?} must swallow the key");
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
