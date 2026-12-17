use std::thread;
use std::time::Duration;

use rdev::{Event, EventType};

use crate::features::key_engine::Step;
use crate::features::mapping::{
    lock_engine, parse_keycode, rdev_key_to_keycode, run_action, KeyCode,
};

/// Blocks as long as the keys are intercepted
/// The keys sent by `post` go through XTest, which the evdev devices grabbed here never see
pub(crate) fn run() -> Result<(), String> {
    rdev::grab(on_event).map_err(|e| format!("{e:?}"))
}

/// Blocks as long as the keys are reported to `on_key`, which cannot change them
pub(crate) fn listen(on_key: fn(KeyCode, bool)) -> Result<(), String> {
    rdev::listen(move |event| {
        let (key, pressed) = match event.event_type {
            EventType::KeyPress(key) => (key, true),
            EventType::KeyRelease(key) => (key, false),
            _ => return,
        };
        if let Some(key) = rdev_key_to_keycode(key) {
            on_key(key, pressed);
        }
    })
    .map_err(|e| format!("{e:?}"))
}

pub(crate) fn post(key: &KeyCode, pressed: bool) -> Result<(), String> {
    let target = parse_keycode(&key.0).ok_or_else(|| format!("unknown key {:?}", key.0))?;
    let event = if pressed {
        EventType::KeyPress(target)
    } else {
        EventType::KeyRelease(target)
    };
    rdev::simulate(&event).map_err(|e| format!("{e:?}"))?;
    // Let the X server handle the events in order
    thread::sleep(Duration::from_micros(20));
    Ok(())
}

fn on_event(event: Event) -> Option<Event> {
    let (key, pressed) = match event.event_type {
        EventType::KeyPress(key) => (key, true),
        EventType::KeyRelease(key) => (key, false),
        _ => return Some(event),
    };
    let Some(key) = rdev_key_to_keycode(key) else {
        return Some(event);
    };
    let step = lock_engine().on_key(&key, pressed);
    let send = |key: &KeyCode, pressed| {
        if let Err(e) = post(key, pressed) {
            log::error!("KeyRemapper: {e}");
        }
    };
    match step {
        Step::Pass => return Some(event),
        // The X server repeats the held target by itself
        Step::Swallow | Step::Repeat(_) => {}
        Step::Press(keys) => keys.iter().for_each(|k| send(k, true)),
        Step::Release(keys) => keys.iter().rev().for_each(|k| send(k, false)),
        Step::Run(action) => run_action(action),
    }
    None
}
