//! Something small being struck.

use core::f32::consts::LOG2_E;

use crate::SAMPLE_RATE;
use crate::filter::Resonator;
use crate::math::{QUARTER_TURN, cosine, exp2, sine};
use crate::pool::ShortSound;
use crate::random::Random;

/// What a tap is like.
pub(crate) struct TapShape {
    pub(crate) hertz: f32,
    /// It fades to about a third (1/e) in this time.
    pub(crate) ring_seconds: f32,
    /// How much noise is in it. The ring has a strength of 1.
    pub(crate) splash: f32,
    /// The noise fades to about a third in this time.
    pub(crate) splash_seconds: f32,
}

/// A tap that rings briefly, and a tiny splash of noise with it.
pub(crate) struct Tap {
    frames_left: u32,
    left: f32,
    right: f32,
    surface: Resonator,
    splash: f32,
    splash_fade: f32,
    splash_noise: Random,
}

impl Tap {
    /// `direction` runs from 0, all on the left, to 1, all on the right.
    pub(crate) fn new(shape: &TapShape, loudness: f32, direction: f32, noise: Random) -> Self {
        let TapShape { hertz, ring_seconds, splash, splash_seconds } = *shape;
        // A turn from full left to full right keeps the loudness the same.
        let direction = (direction * QUARTER_TURN as f32) as u32;
        let mut surface = Resonator::new(hertz, ring_seconds);
        surface.strike();
        Self {
            // After four fades about a fiftieth is left, well under everything else.
            frames_left: (4.0 * (ring_seconds + splash_seconds) * SAMPLE_RATE as f32) as u32,
            left: loudness * cosine(direction),
            right: loudness * sine(direction),
            surface,
            splash,
            splash_fade: exp2(-LOG2_E / (splash_seconds * SAMPLE_RATE as f32)),
            splash_noise: noise,
        }
    }
}

impl ShortSound for Tap {
    fn next(&mut self) -> (f32, f32) {
        self.frames_left -= 1;
        self.splash *= self.splash_fade;
        let sample = self.surface.next(self.splash * self.splash_noise.next_pair().0);
        (sample * self.left, sample * self.right)
    }

    fn is_over(&self) -> bool {
        self.frames_left == 0
    }
}
