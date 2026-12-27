//! Filters that shape a sound's color.

use core::f32::consts::{LOG2_E, PI, TAU};

use crate::SAMPLE_RATE;
use crate::math::{cosine, exp2, sine};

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
        // `exp2` needs e^(-2 pi hertz / rate) as a power of two.
        self.amount = 1.0 - exp2(-(TAU * LOG2_E) * hertz / SAMPLE_RATE as f32);
    }

    /// Ends a tail far too soft to hear, before its numbers get so small that some
    /// processors slow down.
    pub(crate) fn settle(&mut self) {
        if self.value.abs() < 1e-20 {
            self.value = 0.0;
        }
    }

    pub(crate) fn next(&mut self, input: f32) -> f32 {
        self.value += self.amount * (input - self.value);
        self.value
    }
}

/// Keeps what lies between two pitches, and softens the rest.
///
/// It falls by 6 decibels an octave below, and by 6 for each of its `STEPS` above. Outdoor
/// sounds lose their highs quickly, and noise that keeps them sounds like static, so most
/// need two.
pub(crate) struct Band<const STEPS: usize> {
    high: [Smoother; STEPS],
    low: Smoother,
}

impl<const STEPS: usize> Band<STEPS> {
    pub(crate) const fn new() -> Self {
        Self { high: [const { Smoother::new() }; STEPS], low: Smoother::new() }
    }

    pub(crate) fn between(lowest_hertz: f32, highest_hertz: f32) -> Self {
        let mut band = Self::new();
        band.set(lowest_hertz, highest_hertz);
        band
    }

    pub(crate) fn set(&mut self, lowest_hertz: f32, highest_hertz: f32) {
        self.low.set_cutoff(lowest_hertz);
        for smoother in &mut self.high {
            smoother.set_cutoff(highest_hertz);
        }
    }

    pub(crate) fn next(&mut self, input: f32) -> f32 {
        let kept = self.high.iter_mut().fold(input, |kept, smoother| smoother.next(kept));
        kept - self.low.next(kept)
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

    /// A resonator that fades to about a third (1/e) every `ring_seconds`.
    ///
    /// `hertz` is above 0 and below half the sample rate.
    pub(crate) fn new(hertz: f32, ring_seconds: f32) -> Self {
        let mut resonator = Self::silent();
        resonator.tune(hertz, ring_seconds);
        resonator
    }

    /// Moves it to a new pitch and ring, as in `new`, while it carries on ringing.
    pub(crate) fn tune(&mut self, hertz: f32, ring_seconds: f32) {
        // The tangent of pi * hertz / rate, so half a turn for each cycle.
        let phase = (hertz / SAMPLE_RATE as f32 * 2_147_483_648.0) as u32;
        self.tangent = sine(phase) / cosine(phase);
        // Above 2 it no longer rings, it only thuds.
        self.damping = (1.0 / (PI * hertz * ring_seconds)).min(2.0);
        self.a1 = 1.0 / (1.0 + self.tangent * (self.tangent + self.damping));
        self.a2 = self.tangent * self.a1;
    }

    /// Strikes it. Most peak near 1, and the highest and shortest near 0.6.
    pub(crate) fn strike(&mut self) {
        self.first = 1.0;
    }

    /// Ends a ring far too soft to hear, as in [`Smoother::settle`].
    pub(crate) fn settle(&mut self) {
        if self.first.abs() + self.second.abs() < 1e-20 {
            [self.first, self.second] = [0.0; 2];
        }
    }

    /// Pushes it, on top of whatever it is ringing with.
    pub(crate) fn push(&mut self, force: f32) {
        self.first += force;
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
