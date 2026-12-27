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

/// Nothing that is struck or plucked rings above this. Many adults cannot hear it, and the very
/// highest would be more than 48,000 samples a second can hold.
pub(crate) const HIGHEST_HERTZ: f32 = 14_000.0;

/// The push of a finger or a clapper that makes something ring. It swells and fades, because a
/// sudden one would click. The default one has already ended.
#[derive(Default)]
pub(crate) struct Touch {
    age: u32,
    frames: u32,
}

impl Touch {
    /// A shorter one sounds harder and brighter.
    pub(crate) fn lasting(seconds: f32) -> Self {
        Self { age: 0, frames: (seconds * SAMPLE_RATE as f32) as u32 }
    }

    /// The next bit of the push. All of them add up to about 1.
    pub(crate) fn next(&mut self) -> f32 {
        if self.age == self.frames {
            return 0.0;
        }
        self.age += 1;
        let along = self.age as f32 / (self.frames + 1) as f32;
        6.0 * along * (1.0 - along) / self.frames as f32
    }
}

/// Four resonators that are pushed at the same moment and heard as one sound. Side by side they
/// take little longer than one, so a sound can have well over a hundred.
#[derive(Default)]
pub(crate) struct Quad {
    a1: [f32; 4],
    a2: [f32; 4],
    tangent: [f32; 4],
    first: [f32; 4],
    second: [f32; 4],
    /// How hard a push hits each.
    force: [f32; 4],
}

impl Quad {
    /// Replaces one of the four, as in [`Resonator::new`], and what it was ringing with.
    pub(crate) fn tune(&mut self, index: usize, hertz: f32, ring_seconds: f32, force: f32) {
        let Resonator { a1, a2, tangent, .. } = Resonator::new(hertz, ring_seconds);
        (self.a1[index], self.a2[index], self.tangent[index]) = (a1, a2, tangent);
        (self.first[index], self.second[index]) = (0.0, 0.0);
        self.force[index] = force;
    }

    /// Ends rings far too soft to hear, as in [`Smoother::settle`].
    pub(crate) fn settle(&mut self) {
        for (first, second) in self.first.iter_mut().zip(&mut self.second) {
            if first.abs() + second.abs() < 1e-20 {
                [*first, *second] = [0.0; 2];
            }
        }
    }

    /// Pushes every one, and adds up the next samples of the first of each four, the second,
    /// the third and the fourth.
    // Kept whole, four are worked out at a time, which halves the work. WebAssembly gains nothing.
    #[cfg_attr(not(target_arch = "wasm32"), inline(never))]
    pub(crate) fn next_of_all(quads: &mut [Self], push: f32) -> [f32; 4] {
        let mut sums = [0.0; 4];
        for quad in quads {
            quad.next(push, &mut sums);
        }
        sums
    }

    /// Pushes all four and adds each one's next sample to its own `sum`. The math is that of
    /// [`Resonator::next`].
    fn next(&mut self, push: f32, sum: &mut [f32; 4]) {
        for (index, sum) in sum.iter_mut().enumerate() {
            let first = self.first[index] + push * self.force[index];
            let second = self.second[index];
            let band = self.a1[index] * first - self.a2[index] * second;
            let low = second + self.tangent[index] * band;
            self.first[index] = 2.0 * band - first;
            self.second[index] = 2.0 * low - second;
            *sum += band;
        }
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

#[cfg(test)]
mod tests {
    use core::slice;

    use super::{Quad, Resonator, Touch};

    #[test]
    fn four_side_by_side_ring_like_four_alone() {
        let pitches =
            [(110.0, 2.0, 1.0), (443.0, 0.7, 0.5), (3_000.0, 0.1, 0.2), (14_000.0, 0.01, 0.0)];
        let mut quad = Quad::default();
        let mut alone = pitches.map(|(hertz, seconds, _)| Resonator::new(hertz, seconds));
        for (index, (hertz, seconds, force)) in pitches.into_iter().enumerate() {
            quad.tune(index, hertz, seconds, force);
        }
        let mut finger = Touch::lasting(0.001);
        for _ in 0..4_800 {
            let push = finger.next();
            let sums = Quad::next_of_all(slice::from_mut(&mut quad), push);
            for ((resonator, (.., force)), sum) in alone.iter_mut().zip(pitches).zip(sums) {
                resonator.push(push * force);
                assert_eq!(resonator.next(0.0), sum);
            }
        }
    }
}
