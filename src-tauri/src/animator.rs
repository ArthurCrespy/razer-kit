//! Streams the effects the firmware cannot play at a chosen speed (see
//! `razer_kit_core::features::animation`) to the devices showing them.

use std::collections::HashMap;
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager};

use razer_kit_core::features::animation::Animation;
use razer_kit_core::features::lighting::LightingEffect;
use razer_kit_core::hid::RazerDevice;

use crate::commands::{self, AppState};

const FRAME_INTERVAL: Duration = Duration::from_millis(50);

/// Pause before streaming again to a device that returned an error.
const RETRY_DELAY: Duration = Duration::from_secs(1);

/// The animation playing on each device. Locked after `open_devices` when both
/// are held, so that a frame never lands after the effect replacing it.
#[derive(Default)]
pub struct Animator {
    playing: Mutex<HashMap<u16, Animation>>,
    started: Condvar,
}

/// The animation to stream for `effect`: streaming needs an LED matrix, the
/// other devices keep the firmware effect.
fn animation_for(device: &RazerDevice, effect: &LightingEffect) -> Option<Animation> {
    device.descriptor().matrix?;
    Animation::new(effect)
}

impl Animator {
    pub fn renders(device: &RazerDevice, effect: &LightingEffect) -> bool {
        animation_for(device, effect).is_some()
    }

    /// Follow the effect `device` now shows: animate it, or stop animating.
    pub fn show(&self, device: &RazerDevice, effect: &LightingEffect) {
        self.set(device.product_id, animation_for(device, effect));
    }

    pub fn forget(&self, pid: u16) {
        self.lock().remove(&pid);
    }

    fn set(&self, pid: u16, animation: Option<Animation>) {
        let mut playing = self.lock();
        match (playing.get_mut(&pid), animation) {
            (Some(current), Some(next)) => current.replace_with(next),
            (None, Some(next)) => {
                playing.insert(pid, next);
                self.started.notify_all();
            }
            (_, None) => {
                playing.remove(&pid);
            }
        }
    }

    /// Stop every animation and return the effect each device was showing.
    fn take_all(&self) -> Vec<(u16, LightingEffect)> {
        self.lock()
            .drain()
            .map(|(pid, animation)| (pid, animation.effect().clone()))
            .collect()
    }

    /// Block until something plays, then return the devices it plays on.
    fn wait_for_pids(&self) -> Vec<u16> {
        let playing = self
            .started
            .wait_while(self.lock(), |playing| playing.is_empty())
            .unwrap_or_else(|e| e.into_inner());
        playing.keys().copied().collect()
    }

    /// Advance the animation of `pid`, or `None` when it stopped meanwhile.
    fn step(&self, pid: u16, elapsed: Duration) -> Option<Animation> {
        let mut playing = self.lock();
        let animation = playing.get_mut(&pid)?;
        animation.advance(elapsed.as_secs_f64());
        Some(animation.clone())
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<u16, Animation>> {
        self.playing.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Start the thread streaming the animations, idle while none is playing.
pub fn spawn(app: AppHandle) {
    std::thread::spawn(move || {
        let state = app.state::<AppState>();
        let mut last_frame: HashMap<u16, Instant> = HashMap::new();
        let mut retry_at: HashMap<u16, Instant> = HashMap::new();
        loop {
            let frame_start = Instant::now();
            for pid in state.animator.wait_for_pids() {
                let now = Instant::now();
                if retry_at.get(&pid).is_some_and(|at| now < *at) {
                    continue;
                }
                let elapsed = last_frame
                    .insert(pid, now)
                    .map_or(FRAME_INTERVAL, |last| now - last)
                    .min(RETRY_DELAY);
                let sent = commands::with_device(&state, pid, |device| {
                    match state.animator.step(pid, elapsed) {
                        Some(animation) => animation.frame().stream(device),
                        None => Ok(()),
                    }
                });
                match sent {
                    Ok(()) => {
                        retry_at.remove(&pid);
                    }
                    Err(e) => {
                        log::debug!("animation: frame for 0x{pid:04X} failed: {e}");
                        retry_at.insert(pid, now + RETRY_DELAY);
                    }
                }
            }
            std::thread::sleep(FRAME_INTERVAL.saturating_sub(frame_start.elapsed()));
        }
    });
}

/// Hand the animated devices back to the firmware version of their effect, so
/// that they do not stay frozen on the last frame once the app has quit.
pub fn release_devices(state: &AppState) {
    for (pid, effect) in state.animator.take_all() {
        if let Err(e) = commands::send_effect(state, pid, &effect, false) {
            log::warn!("animation: releasing 0x{pid:04X} failed: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spectrum(speed: u8) -> Option<Animation> {
        Animation::new(&LightingEffect::Spectrum { speed })
    }

    #[test]
    fn an_effect_played_by_the_firmware_stops_the_animation() {
        let animator = Animator::default();
        animator.set(1, spectrum(2));
        assert_eq!(animator.wait_for_pids(), vec![1]);
        animator.set(1, Animation::new(&LightingEffect::None));
        assert!(animator.step(1, FRAME_INTERVAL).is_none());
    }

    #[test]
    fn a_new_speed_goes_on_from_the_current_color() {
        let animator = Animator::default();
        animator.set(1, spectrum(1));
        let before = animator.step(1, Duration::from_secs(1)).unwrap().color();
        animator.set(1, spectrum(4));
        let after = animator.step(1, Duration::ZERO).unwrap();
        assert_eq!(after.color(), before);
        assert_eq!(after.effect(), &LightingEffect::Spectrum { speed: 4 });
    }

    #[test]
    fn quitting_stops_every_animation_and_returns_its_effect() {
        let animator = Animator::default();
        animator.set(1, spectrum(3));
        assert_eq!(
            animator.take_all(),
            vec![(1, LightingEffect::Spectrum { speed: 3 })]
        );
        assert!(animator.step(1, FRAME_INTERVAL).is_none());
    }
}
