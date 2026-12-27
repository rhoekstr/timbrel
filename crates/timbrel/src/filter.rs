//! Filters that shape a sound's color.

use crate::SAMPLE_RATE;
use crate::math::{exp2, sine};

/// A gentle low-pass: keeps what is below its cutoff and softens what is above.
pub(crate) struct Smoother {
    amount: f32,
    value: f32,
}

impl Smoother {
    pub(crate) const fn new() -> Self {
        Self { amount: 0.0, value: 0.0 }
    }

    /// `hertz` is above 0 and below half the sample rate.
    pub(crate) fn set_cutoff(&mut self, hertz: f32) {
        /// 2 pi divided by the natural logarithm of 2.
        const OCTAVES_PER_TURN: f32 = 9.064_72;
        self.amount = 1.0 - exp2(-OCTAVES_PER_TURN * hertz / SAMPLE_RATE as f32);
    }

    pub(crate) fn next(&mut self, input: f32) -> f32 {
        self.value += self.amount * (input - self.value);
        self.value
    }
}

/// A band-pass that rings at its pitch when struck, like a tapped glass.
///
/// This is Andrew Simper's state-variable filter, which stays stable at any setting.
pub(crate) struct Resonator {
    a1: f32,
    a2: f32,
    tangent: f32,
    damping: f32,
    first: f32,
    second: f32,
}

impl Resonator {
    pub(crate) const fn silent() -> Self {
        Self { a1: 0.0, a2: 0.0, tangent: 0.0, damping: 0.0, first: 0.0, second: 0.0 }
    }

    /// A resonator that fades by 1/e every `ring_seconds`.
    ///
    /// `hertz` is above 0 and below half the sample rate.
    pub(crate) fn new(hertz: f32, ring_seconds: f32) -> Self {
        const PI: f32 = core::f32::consts::PI;
        let phase = (hertz / SAMPLE_RATE as f32 * 2_147_483_648.0) as u32;
        let tangent = sine(phase) / sine(phase + (1 << 30));
        // Above 2 it no longer rings, it only thuds.
        let damping = (1.0 / (PI * hertz * ring_seconds)).min(2.0);
        let a1 = 1.0 / (1.0 + tangent * (tangent + damping));
        Self { a1, a2: tangent * a1, tangent, damping, first: 0.0, second: 0.0 }
    }

    /// Strikes it, so that it rings with a height near 1 whatever its pitch.
    pub(crate) fn strike(&mut self) {
        self.first = 1.0;
    }

    /// Passes what is near its pitch at full strength, and less of the rest.
    pub(crate) fn next(&mut self, input: f32) -> f32 {
        let band = self.a1 * self.first + self.a2 * (self.damping * input - self.second);
        // The low-pass output is the second state moved on by the band.
        let low = self.second + self.tangent * band;
        self.first = 2.0 * band - self.first;
        self.second = 2.0 * low - self.second;
        band
    }
}
