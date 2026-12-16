//! Breathing and Spectrum rendered by the app: the firmware has no known speed
//! setting for them, so their colour is computed here and streamed as frames.

use crate::features::frame::{KeyboardFrame, RgbColor};
use crate::features::lighting::{ColorMode, LightingEffect};

/// Seconds of one breath, from speed 1 (fast) to 4 (slow).
const BREATH_SECONDS: [f64; 4] = [2.0, 3.5, 6.0, 10.0];

/// Seconds of one turn of the colour wheel, from speed 1 (fast) to 4 (slow).
const SPECTRUM_SECONDS: [f64; 4] = [4.0, 8.0, 14.0, 24.0];

/// Hue step between two random breaths: the golden ratio keeps them distinct.
const RANDOM_HUE_STEP: f64 = 0.618_033_988_749_895;

fn at_speed<T: Copy>(table: &[T; 4], speed: u8) -> T {
    table[usize::from(speed.clamp(1, 4)) - 1]
}

/// Seconds of one cycle of `effect`, or `None` when the firmware animates it.
fn cycle_seconds(effect: &LightingEffect) -> Option<f64> {
    match effect {
        LightingEffect::Breathing { speed, .. } => Some(at_speed(&BREATH_SECONDS, *speed)),
        LightingEffect::Spectrum { speed } => Some(at_speed(&SPECTRUM_SECONDS, *speed)),
        _ => None,
    }
}

/// Fully saturated colour at `turn` of the colour wheel (0.0 and 1.0 are red).
fn hue(turn: f64) -> RgbColor {
    let channel = |offset: f64| {
        let k = (offset + turn * 6.0).rem_euclid(6.0);
        (255.0 * (1.0 - k.min(4.0 - k).clamp(0.0, 1.0))).round() as u8
    };
    RgbColor::new(channel(5.0), channel(3.0), channel(1.0))
}

fn dim(color: RgbColor, level: f64) -> RgbColor {
    let scale = |c: u8| (f64::from(c) * level).round() as u8;
    RgbColor::new(scale(color.r), scale(color.g), scale(color.b))
}

/// An effect rendered by the app, and how many cycles it has played.
#[derive(Debug, Clone)]
pub struct Animation {
    effect: LightingEffect,
    cycles: f64,
}

impl Animation {
    /// `None` when the firmware animates `effect` on its own.
    pub fn new(effect: &LightingEffect) -> Option<Self> {
        cycle_seconds(effect).map(|_| Self {
            effect: effect.clone(),
            cycles: 0.0,
        })
    }

    pub fn effect(&self) -> &LightingEffect {
        &self.effect
    }

    /// Switch to the animation `next`, without a jump when only the settings
    /// of the same effect changed.
    pub fn replace_with(&mut self, next: Animation) {
        if std::mem::discriminant(&self.effect) == std::mem::discriminant(&next.effect) {
            self.effect = next.effect;
        } else {
            *self = next;
        }
    }

    pub fn advance(&mut self, seconds: f64) {
        if let Some(cycle) = cycle_seconds(&self.effect) {
            self.cycles += seconds / cycle;
        }
    }

    /// Colour of the whole keyboard right now.
    pub fn color(&self) -> RgbColor {
        let position = self.cycles.fract();
        let LightingEffect::Breathing {
            mode,
            r1,
            g1,
            b1,
            r2,
            g2,
            b2,
            ..
        } = self.effect
        else {
            return hue(position);
        };
        let breath = self.cycles.floor();
        let color = match mode {
            ColorMode::Random => hue((breath * RANDOM_HUE_STEP).fract()),
            ColorMode::Dual if breath % 2.0 == 1.0 => RgbColor::new(r2, g2, b2),
            _ => RgbColor::new(r1, g1, b1),
        };
        dim(
            color,
            (1.0 - (position * std::f64::consts::TAU).cos()) / 2.0,
        )
    }

    pub fn frame(&self) -> KeyboardFrame {
        let mut frame = KeyboardFrame::new();
        frame.set_all(self.color());
        frame
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIRST: RgbColor = RgbColor::new(200, 100, 0);
    const SECOND: RgbColor = RgbColor::new(0, 100, 200);

    fn breathing(mode: ColorMode, speed: u8) -> LightingEffect {
        LightingEffect::Breathing {
            mode,
            speed,
            r1: FIRST.r,
            g1: FIRST.g,
            b1: FIRST.b,
            r2: SECOND.r,
            g2: SECOND.g,
            b2: SECOND.b,
        }
    }

    fn color_after(effect: &LightingEffect, cycles: f64) -> RgbColor {
        let mut animation = Animation::new(effect).unwrap();
        animation.advance(cycles * cycle_seconds(effect).unwrap());
        animation.color()
    }

    #[test]
    fn only_breathing_and_spectrum_are_rendered_by_the_app() {
        assert!(Animation::new(&breathing(ColorMode::Single, 2)).is_some());
        assert!(Animation::new(&LightingEffect::Spectrum { speed: 2 }).is_some());
        assert!(Animation::new(&LightingEffect::None).is_none());
        assert!(Animation::new(&LightingEffect::Custom { keys: vec![] }).is_none());
    }

    #[test]
    fn a_higher_speed_value_is_slower_and_out_of_range_is_clamped() {
        for effect in [
            |speed| breathing(ColorMode::Single, speed),
            |speed| LightingEffect::Spectrum { speed },
        ] {
            let seconds = |speed| cycle_seconds(&effect(speed)).unwrap();
            assert!((1..4).all(|speed| seconds(speed) < seconds(speed + 1)));
            assert_eq!(seconds(0), seconds(1));
            assert_eq!(seconds(255), seconds(4));
        }
    }

    #[test]
    fn a_breath_starts_dark_and_peaks_halfway() {
        let effect = breathing(ColorMode::Single, 1);
        assert_eq!(color_after(&effect, 0.0), RgbColor::BLACK);
        assert_eq!(color_after(&effect, 0.5), FIRST);
        assert_eq!(color_after(&effect, 1.5), FIRST);
    }

    #[test]
    fn dual_breathing_alternates_its_colours() {
        let effect = breathing(ColorMode::Dual, 1);
        assert_eq!(color_after(&effect, 0.5), FIRST);
        assert_eq!(color_after(&effect, 1.5), SECOND);
        assert_eq!(color_after(&effect, 2.5), FIRST);
    }

    #[test]
    fn random_breathing_changes_colour_at_each_breath() {
        let effect = breathing(ColorMode::Random, 1);
        assert_ne!(color_after(&effect, 0.5), color_after(&effect, 1.5));
    }

    #[test]
    fn spectrum_goes_through_the_colour_wheel() {
        let effect = LightingEffect::Spectrum { speed: 3 };
        assert_eq!(color_after(&effect, 0.0), RgbColor::new(255, 0, 0));
        assert_eq!(color_after(&effect, 1.0 / 3.0), RgbColor::new(0, 255, 0));
        assert_eq!(color_after(&effect, 2.0 / 3.0), RgbColor::new(0, 0, 255));
    }

    #[test]
    fn changing_the_speed_keeps_the_position() {
        let mut animation = Animation::new(&LightingEffect::Spectrum { speed: 1 }).unwrap();
        animation.advance(1.3);
        let before = animation.color();
        animation.replace_with(Animation::new(&LightingEffect::Spectrum { speed: 4 }).unwrap());
        assert_eq!(animation.color(), before);
        assert_eq!(animation.effect(), &LightingEffect::Spectrum { speed: 4 });
        animation.replace_with(Animation::new(&breathing(ColorMode::Single, 1)).unwrap());
        assert_eq!(animation.color(), RgbColor::BLACK);
    }
}
