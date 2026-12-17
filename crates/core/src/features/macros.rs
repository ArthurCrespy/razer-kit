use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::features::mapping::KeyCode;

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

#[cfg(any(target_os = "macos", target_os = "linux"))]
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(any(target_os = "macos", target_os = "linux"))]
use std::sync::{Arc, Mutex, MutexGuard};
#[cfg(any(target_os = "macos", target_os = "linux"))]
use std::thread;
#[cfg(any(target_os = "macos", target_os = "linux"))]
use std::time::Instant;

#[cfg(any(target_os = "macos", target_os = "linux"))]
use crate::error::RazerError;
#[cfg(any(target_os = "macos", target_os = "linux"))]
use crate::features::key_tap;

/// Events captured by one recording session
#[cfg(any(target_os = "macos", target_os = "linux"))]
#[derive(Default)]
struct Recording {
    last_key_event: Option<Instant>,
    events: Vec<MacroEvent>,
}

/// `key_tap::listen` can never be cancelled, so a single listen thread is shared by every session
#[cfg(any(target_os = "macos", target_os = "linux"))]
static ACTIVE_RECORDING: Mutex<Option<Arc<Mutex<Recording>>>> = Mutex::new(None);
#[cfg(any(target_os = "macos", target_os = "linux"))]
static LISTENER_RUNNING: AtomicBool = AtomicBool::new(false);

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    // Never panic inside the OS event callback because of a poisoned lock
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
            // Only returns on failure (e.g. missing permission): clear the flag so the next recording attempt retries
            if let Err(e) = key_tap::listen(on_key) {
                log::error!("macro recorder: {e}");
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
fn on_key(key: KeyCode, pressed: bool) {
    let event = if pressed {
        MacroEvent::KeyDown { key }
    } else {
        MacroEvent::KeyUp { key }
    };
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

#[cfg(any(target_os = "macos", target_os = "linux"))]
pub struct MacroRecorder {
    session: Arc<Mutex<Recording>>,
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
impl MacroRecorder {
    /// Starts the shared listen thread on first use and returns immediately
    pub fn start() -> Result<Self, RazerError> {
        let session = Arc::new(Mutex::new(Recording::default()));
        *lock(&ACTIVE_RECORDING) = Some(Arc::clone(&session));
        if let Err(e) = ensure_listener() {
            lock(&ACTIVE_RECORDING).take();
            return Err(e);
        }
        Ok(Self { session })
    }

    pub fn stop(self) -> Macro {
        self.detach();
        let events = std::mem::take(&mut lock(&self.session).events);
        Macro {
            id: Uuid::new_v4(),
            name: String::new(),
            events,
        }
    }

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

pub struct MacroPlayer;

impl MacroPlayer {
    /// This function blocks until all events have been dispatched.
    /// Call it from a dedicated thread to avoid blocking the main thread.
    pub fn play(m: &Macro) -> Result<(), crate::error::RazerError> {
        #[cfg(any(target_os = "macos", target_os = "linux"))]
        {
            use std::thread;
            use std::time::Duration;

            use crate::features::key_tap::post;

            for ev in &m.events {
                let sent = match ev {
                    MacroEvent::Delay { ms } => {
                        thread::sleep(Duration::from_millis(*ms as u64));
                        Ok(())
                    }
                    MacroEvent::KeyDown { key } => post(key, true),
                    MacroEvent::KeyUp { key } => post(key, false),
                };
                if let Err(e) = sent {
                    log::warn!("macro {:?}: {e}", m.name);
                }
            }
        }
        #[cfg(not(any(target_os = "macos", target_os = "linux")))]
        let _ = m;
        Ok(())
    }
}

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

    #[cfg(any(target_os = "macos", target_os = "linux"))]
    #[test]
    fn keys_are_recorded_until_the_session_stops() {
        let key = KeyCode("KeyA".to_string());
        let session = Arc::new(Mutex::new(Recording::default()));
        *lock(&ACTIVE_RECORDING) = Some(Arc::clone(&session));
        let recorder = MacroRecorder { session };

        on_key(key.clone(), true);
        thread::sleep(std::time::Duration::from_millis(5));
        on_key(key.clone(), false);
        let events = recorder.stop().events;
        on_key(key.clone(), true);

        assert_eq!(events.len(), 3);
        assert_eq!(events[0], MacroEvent::KeyDown { key: key.clone() });
        assert!(matches!(events[1], MacroEvent::Delay { ms } if ms >= 5));
        assert_eq!(events[2], MacroEvent::KeyUp { key });
        assert!(lock(&ACTIVE_RECORDING).is_none());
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
