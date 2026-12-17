use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{AtomicPtr, Ordering};

use core_foundation::base::TCFType;
use core_foundation::runloop::{kCFRunLoopCommonModes, CFRunLoop};
use core_graphics::event::{
    CGEvent, CGEventFlags, CGEventTap, CGEventTapLocation, CGEventTapOptions, CGEventTapPlacement,
    CGEventTapProxy, CGEventType, CallbackResult, EventField,
};
use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};

use crate::features::key_engine::{KeyEngine, Step};
use crate::features::mapping::{lock_engine, run_action, KeyCode};

/// Set on the events sent by this app, which come back to its own tap
const MARK: i64 = 0x7261_7a65;

const CAPS_LOCK: &str = "CapsLock";
const ALPHA: u64 = 0x1_0000;
const SHIFT: u64 = 0x2_0000;
const CONTROL: u64 = 0x4_0000;
const OPTION: u64 = 0x8_0000;
const COMMAND: u64 = 0x10_0000;
const FUNCTION: u64 = 0x80_0000;

/// Key, its own bit in the event flags and the bit shared by both sides of the keyboard
const MODIFIERS: [(&str, u64, u64); 9] = [
    ("ControlLeft", 0x1, CONTROL),
    ("ShiftLeft", 0x2, SHIFT),
    ("ShiftRight", 0x4, SHIFT),
    ("MetaLeft", 0x8, COMMAND),
    ("MetaRight", 0x10, COMMAND),
    ("Alt", 0x20, OPTION),
    ("AltGr", 0x40, OPTION),
    ("ControlRight", 0x2000, CONTROL),
    ("Function", FUNCTION, FUNCTION),
];

#[rustfmt::skip]
const KEYS: &[(&str, u16)] = &[
    ("KeyA", 0), ("KeyS", 1), ("KeyD", 2), ("KeyF", 3), ("KeyH", 4), ("KeyG", 5), ("KeyZ", 6), ("KeyX", 7),
    ("KeyC", 8), ("KeyV", 9), ("IntlBackslash", 10), ("KeyB", 11), ("KeyQ", 12), ("KeyW", 13), ("KeyE", 14),
    ("KeyR", 15), ("KeyY", 16), ("KeyT", 17), ("Num1", 18), ("Num2", 19), ("Num3", 20), ("Num4", 21),
    ("Num6", 22), ("Num5", 23), ("Equal", 24), ("Num9", 25), ("Num7", 26), ("Minus", 27), ("Num8", 28),
    ("Num0", 29), ("RightBracket", 30), ("KeyO", 31), ("KeyU", 32), ("LeftBracket", 33), ("KeyI", 34),
    ("KeyP", 35), ("Return", 36), ("KeyL", 37), ("KeyJ", 38), ("Quote", 39), ("KeyK", 40), ("SemiColon", 41),
    ("BackSlash", 42), ("Comma", 43), ("Slash", 44), ("KeyN", 45), ("KeyM", 46), ("Dot", 47), ("Tab", 48),
    ("Space", 49), ("BackQuote", 50), ("BackSpace", 51), ("Escape", 53), ("MetaRight", 54), ("MetaLeft", 55),
    ("ShiftLeft", 56), ("CapsLock", 57), ("Alt", 58), ("ControlLeft", 59), ("ShiftRight", 60), ("AltGr", 61),
    ("ControlRight", 62), ("Function", 63), ("KpDelete", 65), ("KpMultiply", 67), ("KpPlus", 69),
    ("NumLock", 71), ("KpDivide", 75), ("KpReturn", 76), ("KpMinus", 78), ("Kp0", 82), ("Kp1", 83),
    ("Kp2", 84), ("Kp3", 85), ("Kp4", 86), ("Kp5", 87), ("Kp6", 88), ("Kp7", 89), ("Kp8", 91), ("Kp9", 92),
    ("F5", 96), ("F6", 97), ("F7", 98), ("F3", 99), ("F8", 100), ("F9", 101), ("F11", 103),
    ("PrintScreen", 105), ("ScrollLock", 107), ("F10", 109), ("ContextMenu", 110), ("F12", 111), ("Pause", 113), ("Insert", 114),
    ("Home", 115), ("PageUp", 116), ("Delete", 117), ("F4", 118), ("End", 119), ("F2", 120),
    ("PageDown", 121), ("F1", 122), ("LeftArrow", 123), ("RightArrow", 124),
    ("DownArrow", 125), ("UpArrow", 126),
];

static TAP_PORT: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static LISTEN_PORT: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGEventTapEnable(tap: *mut c_void, enable: bool);
}

pub(crate) fn key_name(code: u16) -> Option<KeyCode> {
    KEYS.iter()
        .find(|(_, c)| *c == code)
        .map(|(name, _)| KeyCode(name.to_string()))
}

fn key_code(key: &KeyCode) -> Option<u16> {
    KEYS.iter()
        .find(|(name, _)| *name == key.0)
        .map(|(_, c)| *c)
}

fn modifier(key: &KeyCode) -> Option<(u64, u64)> {
    MODIFIERS
        .iter()
        .find(|(name, _, _)| *name == key.0)
        .map(|(_, own, shared)| (*own, *shared))
}

/// Blocks as long as the keys are intercepted
pub(crate) fn run() -> Result<(), String> {
    // Clicks and scrolls are there for their modifiers
    let events = vec![
        CGEventType::KeyDown,
        CGEventType::KeyUp,
        CGEventType::FlagsChanged,
        CGEventType::LeftMouseDown,
        CGEventType::LeftMouseUp,
        CGEventType::RightMouseDown,
        CGEventType::RightMouseUp,
        CGEventType::LeftMouseDragged,
        CGEventType::RightMouseDragged,
        CGEventType::ScrollWheel,
    ];
    run_tap(CGEventTapOptions::Default, events, &TAP_PORT, on_event)
}

/// Blocks as long as the keys are reported to `on_key`, which cannot change them
/// `rdev::listen` is not an option: it names each key through HIToolbox, which aborts the app outside the main thread
pub(crate) fn listen(on_key: fn(KeyCode, bool)) -> Result<(), String> {
    let events = vec![
        CGEventType::KeyDown,
        CGEventType::KeyUp,
        CGEventType::FlagsChanged,
    ];
    run_tap(
        CGEventTapOptions::ListenOnly,
        events,
        &LISTEN_PORT,
        move |_, kind, event| {
            if is_paused(kind) {
                resume(&LISTEN_PORT);
            } else if let Some((key, pressed)) = read_key(kind, event, event.get_flags().bits()) {
                on_key(key, pressed);
            }
            CallbackResult::Keep
        },
    )
}

fn run_tap(
    options: CGEventTapOptions,
    events: Vec<CGEventType>,
    port: &AtomicPtr<c_void>,
    callback: impl Fn(CGEventTapProxy, CGEventType, &CGEvent) -> CallbackResult + Send + 'static,
) -> Result<(), String> {
    let tap = CGEventTap::new(
        CGEventTapLocation::HID,
        CGEventTapPlacement::HeadInsertEventTap,
        options,
        events,
        callback,
    )
    .map_err(|()| {
        "macOS refused the event tap, System & App Protection Override is missing".to_string()
    })?;
    let source = tap
        .mach_port()
        .create_runloop_source(0)
        .map_err(|()| "the event tap has no run loop source".to_string())?;
    port.store(
        tap.mach_port().as_concrete_TypeRef() as *mut c_void,
        Ordering::SeqCst,
    );
    // SAFETY: reads a constant exported by CoreFoundation
    CFRunLoop::get_current().add_source(&source, unsafe { kCFRunLoopCommonModes });
    tap.enable();
    CFRunLoop::run_current();
    port.store(ptr::null_mut(), Ordering::SeqCst);
    Ok(())
}

fn is_paused(kind: CGEventType) -> bool {
    matches!(
        kind,
        CGEventType::TapDisabledByTimeout | CGEventType::TapDisabledByUserInput
    )
}

fn resume(port: &AtomicPtr<c_void>) {
    log::warn!("macOS paused the event tap, resuming it");
    let port = port.load(Ordering::SeqCst);
    if !port.is_null() {
        // SAFETY: the port is owned by `run_tap`, which is blocked in the run loop calling this
        unsafe { CGEventTapEnable(port, true) };
    }
}

/// Send a key that no mapping applies to
pub(crate) fn post(key: &KeyCode, pressed: bool) -> Result<(), String> {
    new_event(key, pressed)?.post(CGEventTapLocation::HID);
    Ok(())
}

fn new_event(key: &KeyCode, pressed: bool) -> Result<CGEvent, String> {
    let code = key_code(key).ok_or_else(|| format!("unknown key {:?}", key.0))?;
    let event = CGEventSource::new(CGEventSourceStateID::HIDSystemState)
        .and_then(|source| CGEvent::new_keyboard_event(source, code, pressed))
        .map_err(|()| format!("no event for {:?}", key.0))?;
    event.set_integer_value_field(EventField::EVENT_SOURCE_USER_DATA, MARK);
    Ok(event)
}

/// Flags of an event once the swallowed modifiers are removed and the emitted ones added
fn patch_flags<'a>(
    flags: u64,
    swallowed: impl Iterator<Item = &'a KeyCode>,
    emitted: impl Iterator<Item = &'a KeyCode>,
) -> u64 {
    let mut flags = flags;
    for (own, shared) in swallowed.filter_map(modifier) {
        if flags & own == 0 {
            continue;
        }
        flags &= !own;
        let other_side = MODIFIERS
            .iter()
            .any(|(_, o, s)| *s == shared && flags & o != 0);
        if !other_side {
            flags &= !shared;
        }
    }
    for (own, shared) in emitted.filter_map(modifier) {
        flags |= own | shared;
    }
    flags
}

fn engine_flags(engine: &KeyEngine, flags: u64) -> u64 {
    let caps = KeyCode(CAPS_LOCK.to_string());
    let flags = if engine.is_bound(&caps) {
        flags & !ALPHA
    } else {
        flags
    };
    patch_flags(flags, engine.swallowed(), engine.emitted())
}

fn on_event(proxy: CGEventTapProxy, kind: CGEventType, event: &CGEvent) -> CallbackResult {
    if is_paused(kind) {
        resume(&TAP_PORT);
        return CallbackResult::Keep;
    }
    if event.get_integer_value_field(EventField::EVENT_SOURCE_USER_DATA) == MARK {
        return CallbackResult::Keep;
    }

    let flags = event.get_flags().bits();
    let mut engine = lock_engine();
    let mut steps = Vec::new();
    if let Some((key, pressed)) = read_key(kind, event, flags) {
        if matches!(kind, CGEventType::KeyDown)
            && event.get_integer_value_field(EventField::KEYBOARD_EVENT_AUTOREPEAT) == 0
        {
            engine.forget(&key);
        }
        // Caps Lock sends one event per press, when the lock toggles, and none when it is released
        if key.0 == CAPS_LOCK && !engine.is_layer_key(&key) {
            for pressed in [true, false] {
                let step = engine.on_key(&key, pressed);
                if step != Step::Pass {
                    perform(proxy, &engine, flags, &step);
                    steps.push(step);
                }
            }
        } else {
            let step = engine.on_key(&key, pressed);
            if step != Step::Pass {
                perform(proxy, &engine, flags, &step);
                steps.push(step);
            }
        }
    }
    let patched = engine_flags(&engine, flags);
    drop(engine);

    if steps.is_empty() {
        if patched != flags {
            event.set_flags(CGEventFlags::from_bits_retain(patched));
        }
        return CallbackResult::Keep;
    }
    for step in steps {
        if let Step::Run(action) = step {
            run_action(action);
        }
    }
    CallbackResult::Drop
}

fn read_key(kind: CGEventType, event: &CGEvent, flags: u64) -> Option<(KeyCode, bool)> {
    let code = event.get_integer_value_field(EventField::KEYBOARD_EVENT_KEYCODE);
    let key = || key_name(u16::try_from(code).ok()?);
    match kind {
        CGEventType::KeyDown => Some((key()?, true)),
        CGEventType::KeyUp => Some((key()?, false)),
        CGEventType::FlagsChanged => {
            let key = key()?;
            let own = modifier(&key).map_or(ALPHA, |(own, _)| own);
            Some((key, flags & own != 0))
        }
        _ => None,
    }
}

/// Send the keys of a step right after this tap, ahead of the events still waiting to go through it
fn perform(proxy: CGEventTapProxy, engine: &KeyEngine, flags: u64, step: &Step) {
    let (keys, pressed, repeat) = match step {
        Step::Press(keys) => (keys.clone(), true, false),
        Step::Repeat(key) => (vec![key.clone()], true, true),
        Step::Release(keys) => (keys.iter().rev().cloned().collect(), false, false),
        Step::Pass | Step::Swallow | Step::Run(_) => return,
    };
    for (i, key) in keys.iter().enumerate() {
        // `engine` already holds the end of the step: undo what is still to come
        let later = &keys[i + 1..];
        let base = engine_flags(engine, flags);
        let base = match (pressed, repeat) {
            (true, false) => patch_flags(base, later.iter(), std::iter::empty()),
            (false, _) => patch_flags(base, std::iter::empty(), later.iter()),
            _ => base,
        };
        let event = match new_event(key, pressed) {
            Ok(event) => event,
            Err(e) => {
                log::error!("KeyRemapper: {e}");
                continue;
            }
        };
        if modifier(key).is_some() {
            // A held modifier does not repeat
            if repeat {
                return;
            }
            event.set_type(CGEventType::FlagsChanged);
        }
        // Arrows and function keys carry flags of their own
        let own = event.get_flags()
            & (CGEventFlags::CGEventFlagNumericPad | CGEventFlags::CGEventFlagSecondaryFn);
        event.set_flags(CGEventFlags::from_bits_retain(base) | own);
        event.set_integer_value_field(EventField::KEYBOARD_EVENT_AUTOREPEAT, repeat.into());
        event.post_from_tap(proxy);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::mapping::{parse_keycode, rdev_key_to_keycode};

    fn patched(flags: u64, swallowed: &[&str], emitted: &[&str]) -> u64 {
        let keys = |names: &[&str]| -> Vec<KeyCode> {
            names.iter().map(|n| KeyCode(n.to_string())).collect()
        };
        patch_flags(flags, keys(swallowed).iter(), keys(emitted).iter())
    }

    #[test]
    fn a_swallowed_modifier_leaves_the_flags() {
        assert_eq!(patched(CONTROL | 0x2000, &["ControlRight"], &[]), 0);
        assert_eq!(patched(SHIFT | 0x2, &["KeyA"], &[]), SHIFT | 0x2);
    }

    #[test]
    fn the_other_side_of_a_swallowed_modifier_still_counts() {
        assert_eq!(
            patched(CONTROL | 0x2001, &["ControlRight"], &[]),
            CONTROL | 0x1
        );
    }

    #[test]
    fn an_emitted_modifier_joins_the_flags() {
        assert_eq!(
            patched(SHIFT | 0x2, &["KeyA"], &["ControlLeft"]),
            SHIFT | 0x2 | CONTROL | 0x1
        );
        assert_eq!(
            patched(COMMAND | 0x10, &["MetaRight"], &["Alt"]),
            OPTION | 0x20
        );
    }

    #[test]
    fn keys_are_read_from_the_code_of_the_event() {
        let key = KeyCode("KeyA".to_string());
        for (kind, pressed) in [(CGEventType::KeyDown, true), (CGEventType::KeyUp, false)] {
            let event = new_event(&key, pressed).unwrap();
            assert_eq!(read_key(kind, &event, 0), Some((key.clone(), pressed)));
        }
    }

    #[test]
    fn a_modifier_is_pressed_as_long_as_its_own_flag_is_set() {
        let key = KeyCode("ShiftLeft".to_string());
        let event = new_event(&key, true).unwrap();
        for (flags, pressed) in [(SHIFT | 0x2, true), (SHIFT | 0x4, false), (0, false)] {
            assert_eq!(
                read_key(CGEventType::FlagsChanged, &event, flags),
                Some((key.clone(), pressed))
            );
        }
    }

    #[test]
    fn every_key_is_known_by_one_code_and_one_name() {
        for (name, code) in KEYS {
            let key = KeyCode(name.to_string());
            assert_eq!(key_name(*code).as_ref(), Some(&key));
            assert_eq!(key_code(&key), Some(*code));
            assert_eq!(parse_keycode(name).and_then(rdev_key_to_keycode), Some(key));
        }
    }

    #[test]
    fn keys_rdev_cannot_name_are_still_recorded() {
        for (name, code) in KEYS {
            let key = rdev_key_to_keycode(rdev::Key::Unknown((*code).into()));
            assert_eq!(key, Some(KeyCode(name.to_string())));
        }
    }
}
