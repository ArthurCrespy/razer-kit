use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::features::mapping::KeyCode;

// ── Data model ────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum MacroEvent {
    KeyDown { key: KeyCode },
    KeyUp { key: KeyCode },
    Delay { ms: u32 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Macro {
    pub id: Uuid,
    pub name: String,
    #[serde(default)]
    pub events: Vec<MacroEvent>,
}

impl Macro {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: name.into(),
            events: Vec::new(),
        }
    }
}

// ── Recorder ─────────────────────────────────────────────────────────────────

#[cfg(any(target_os = "macos", target_os = "linux"))]
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
#[cfg(any(target_os = "macos", target_os = "linux"))]
use std::sync::{Arc, Mutex, MutexGuard};
#[cfg(any(target_os = "macos", target_os = "linux"))]
use std::thread;
#[cfg(any(target_os = "macos", target_os = "linux"))]
use std::time::Instant;

#[cfg(any(target_os = "macos", target_os = "linux"))]
use crate::error::RazerError;
#[cfg(any(target_os = "macos", target_os = "linux"))]
use crate::features::mapping::rdev_key_to_keycode;

/// Events captured by one recording session.
#[cfg(any(target_os = "macos", target_os = "linux"))]
#[derive(Default)]
struct Recording {
    last_key_event: Option<Instant>,
    events: Vec<MacroEvent>,
}

/// The session currently receiving events, if any.
///
/// `rdev::listen` stores its callback in a process-wide global and can never be
/// cancelled, so a single listen thread is shared by every session (spawning one
/// per session would leak a thread + event tap each time and make the old taps
/// feed the new callback, duplicating every recorded event).
#[cfg(any(target_os = "macos", target_os = "linux"))]
static ACTIVE_RECORDING: Mutex<Option<Arc<Mutex<Recording>>>> = Mutex::new(None);
#[cfg(any(target_os = "macos", target_os = "linux"))]
static LISTENER_RUNNING: AtomicBool = AtomicBool::new(false);

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    // Never panic inside the OS event callback because of a poisoned lock.
    m.lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn ensure_listener() -> Result<(), RazerError> {
    if LISTENER_RUNNING.swap(true, Ordering::SeqCst) {
        return Ok(());
    }
    thread::Builder::new()
        .name("macro-recorder".to_string())
        .spawn(|| {
            // rdev::listen only returns on failure (e.g. missing permission);
            // clear the flag so the next recording attempt retries.
            if let Err(e) = rdev::listen(on_listen_event) {
                log::error!("macro recorder: rdev::listen failed: {e:?}");
            }
            LISTENER_RUNNING.store(false, Ordering::SeqCst);
        })
        .map(|_| ())
        .map_err(|e| {
            LISTENER_RUNNING.store(false, Ordering::SeqCst);
            RazerError::ProfileError(format!("spawn recorder: {e}"))
        })
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn on_listen_event(ev: rdev::Event) {
    // Only key events are recorded; mouse moves/clicks must not create delays.
    let event = match ev.event_type {
        rdev::EventType::KeyPress(k) => {
            rdev_key_to_keycode(k).map(|key| MacroEvent::KeyDown { key })
        }
        rdev::EventType::KeyRelease(k) => {
            rdev_key_to_keycode(k).map(|key| MacroEvent::KeyUp { key })
        }
        _ => None,
    };
    let Some(event) = event else { return };
    let Some(session) = lock(&ACTIVE_RECORDING).clone() else {
        return;
    };

    let mut rec = lock(&session);
    let now = Instant::now();
    if let Some(prev) = rec.last_key_event {
        let gap = now.duration_since(prev).as_millis().min(u32::MAX as u128) as u32;
        if gap > 0 {
            rec.events.push(MacroEvent::Delay { ms: gap });
        }
    }
    rec.last_key_event = Some(now);
    rec.events.push(event);
}

/// Records keyboard events via `rdev::listen`.
///
/// Call [`MacroRecorder::start`] to begin recording, then [`MacroRecorder::stop`]
/// to finish and retrieve the captured [`Macro`].
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub struct MacroRecorder {
    session: Arc<Mutex<Recording>>,
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
impl MacroRecorder {
    /// Start recording. Starts the shared listen thread on first use and
    /// returns immediately.
    pub fn start() -> Result<Self, RazerError> {
        let session = Arc::new(Mutex::new(Recording::default()));
        *lock(&ACTIVE_RECORDING) = Some(Arc::clone(&session));
        if let Err(e) = ensure_listener() {
            lock(&ACTIVE_RECORDING).take();
            return Err(e);
        }
        Ok(Self { session })
    }

    /// Stop recording and return the captured macro.
    ///
    /// The returned macro has an empty name — the caller should set `name` before
    /// persisting it.
    pub fn stop(self) -> Macro {
        self.detach();
        let events = std::mem::take(&mut lock(&self.session).events);
        Macro {
            id: Uuid::new_v4(),
            name: String::new(),
            events,
        }
    }

    /// Returns `true` while the recorder is still capturing events.
    pub fn is_recording(&self) -> bool {
        lock(&ACTIVE_RECORDING)
            .as_ref()
            .is_some_and(|s| Arc::ptr_eq(s, &self.session))
    }

    fn detach(&self) {
        let mut active = lock(&ACTIVE_RECORDING);
        if active
            .as_ref()
            .is_some_and(|s| Arc::ptr_eq(s, &self.session))
        {
            *active = None;
        }
    }
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
impl Drop for MacroRecorder {
    fn drop(&mut self) {
        self.detach();
    }
}

/// Number of macros currently being played back. While non-zero the key
/// remapper lets events through untouched so a macro's simulated keystrokes
/// cannot re-trigger mappings (or the macro itself).
#[cfg(any(target_os = "macos", target_os = "linux"))]
static PLAYING: AtomicUsize = AtomicUsize::new(0);

/// Returns `true` while at least one macro is being played back.
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub fn is_playing() -> bool {
    PLAYING.load(Ordering::SeqCst) > 0
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
struct PlayingGuard;

#[cfg(any(target_os = "macos", target_os = "linux"))]
impl PlayingGuard {
    fn new() -> Self {
        PLAYING.fetch_add(1, Ordering::SeqCst);
        PlayingGuard
    }
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
impl Drop for PlayingGuard {
    fn drop(&mut self) {
        PLAYING.fetch_sub(1, Ordering::SeqCst);
    }
}

// ── Player ────────────────────────────────────────────────────────────────────

/// Plays back a [`Macro`] by simulating keyboard events.
pub struct MacroPlayer;

impl MacroPlayer {
    /// Play a macro by simulating keyboard events synchronously.
    ///
    /// This function blocks until all events have been dispatched.
    /// Call it from a dedicated thread to avoid blocking the main thread.
    pub fn play(m: &Macro) -> Result<(), crate::error::RazerError> {
        #[cfg(any(target_os = "macos", target_os = "linux"))]
        {
            use std::thread;
            use std::time::Duration;

            use crate::features::mapping::keycode_to_rdev_key;

            let _playing = PlayingGuard::new();
            for ev in &m.events {
                match ev {
                    MacroEvent::Delay { ms } => {
                        thread::sleep(Duration::from_millis(*ms as u64));
                    }
                    MacroEvent::KeyDown { key } => {
                        if let Some(rk) = keycode_to_rdev_key(key.clone()) {
                            let _ = rdev::simulate(&rdev::EventType::KeyPress(rk));
                        }
                    }
                    MacroEvent::KeyUp { key } => {
                        if let Some(rk) = keycode_to_rdev_key(key.clone()) {
                            let _ = rdev::simulate(&rdev::EventType::KeyRelease(rk));
                        }
                    }
                }
            }
        }
        #[cfg(not(any(target_os = "macos", target_os = "linux")))]
        let _ = m;
        Ok(())
    }
}

// ── Tests ─────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod macros_tests {
    use super::*;

    #[test]
    fn macro_empty_events_default() {
        let m = Macro::new("x");
        assert_eq!(m.name, "x");
        assert!(m.events.is_empty());
        // id must be non-nil
        assert_ne!(m.id, Uuid::nil());
    }

    #[test]
    fn macro_serde_roundtrip() {
        let mut m = Macro::new("test-macro");
        m.events = vec![
            MacroEvent::KeyDown {
                key: KeyCode("KeyA".to_string()),
            },
            MacroEvent::Delay { ms: 100 },
            MacroEvent::KeyUp {
                key: KeyCode("KeyA".to_string()),
            },
        ];

        let json = serde_json::to_string(&m).unwrap();
        let restored: Macro = serde_json::from_str(&json).unwrap();

        assert_eq!(restored.id, m.id);
        assert_eq!(restored.name, m.name);
        assert_eq!(restored.events.len(), 3);
        assert_eq!(restored.events[0], m.events[0]);
        assert_eq!(restored.events[1], m.events[1]);
        assert_eq!(restored.events[2], m.events[2]);
    }

    #[test]
    fn macro_event_serde_tag() {
        // Verify the serde tag shape is correct for each variant.
        let ev_down = MacroEvent::KeyDown {
            key: KeyCode("Space".to_string()),
        };
        let json = serde_json::to_string(&ev_down).unwrap();
        assert!(json.contains("\"type\":\"key_down\""), "got: {json}");

        let ev_up = MacroEvent::KeyUp {
            key: KeyCode("Space".to_string()),
        };
        let json = serde_json::to_string(&ev_up).unwrap();
        assert!(json.contains("\"type\":\"key_up\""), "got: {json}");

        let ev_delay = MacroEvent::Delay { ms: 42 };
        let json = serde_json::to_string(&ev_delay).unwrap();
        assert!(json.contains("\"type\":\"delay\""), "got: {json}");
        assert!(json.contains("\"ms\":42"), "got: {json}");
    }
}
