//! Filters that shape a sound's color.

use core::array::from_fn;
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

    pub(crate) fn set_cutoff(&mut self, hertz: f32) {
        self.amount = smoothing(hertz);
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

/// How far a gentle low-pass moves toward its input on each frame. At 0 hertz or less it stays
/// where it is.
pub(crate) fn smoothing(hertz: f32) -> f32 {
    if hertz > 0.0 {
        // `exp2` needs e^(-2 pi hertz / rate) as a power of two.
        1.0 - exp2(-(TAU * LOG2_E) * playable(hertz) / SAMPLE_RATE as f32)
    } else {
        0.0
    }
}

/// Brings a pitch into the range that 48,000 samples a second can hold.
pub(crate) fn playable(hertz: f32) -> f32 {
    hertz.clamp(1.0, 0.49 * SAMPLE_RATE as f32)
}

/// The push of a finger or a clapper that makes something ring. It swells and fades, because a
/// sudden one would click.
pub(crate) struct Touch {
    pub(crate) age: u32,
    frames: u32,
}

impl Touch {
    /// A shorter one sounds harder and brighter.
    pub(crate) fn lasting(seconds: f32) -> Self {
        Self { age: 0, frames: (seconds.min(600.0) * SAMPLE_RATE as f32) as u32 }
    }

    /// The next bit of the push. All of them add up to about 1.
    pub(crate) fn next(&mut self) -> f32 {
        if self.age >= self.frames {
            return 0.0;
        }
        self.age += 1;
        let along = self.age as f32 / (self.frames + 1) as f32;
        6.0 * along * (1.0 - along) / self.frames as f32
    }
}

/// Four resonators that are pushed at the same moment and heard as one sound. Side by side they
/// take little longer than one, so a sound can have well over a hundred.
pub(crate) struct Quad {
    a1: [f32; 4],
    a2: [f32; 4],
    tangent: [f32; 4],
    first: [f32; 4],
    second: [f32; 4],
    /// How hard a push hits each.
    pub(crate) force: [f32; 4],
}

impl Quad {
    /// How many words it takes to keep one.
    pub(crate) const WORDS: usize = 24;

    pub(crate) const fn silent() -> Self {
        let none = [0.0; 4];
        Self { a1: none, a2: none, tangent: none, first: none, second: none, force: none }
    }

    pub(crate) fn read(words: &[u32]) -> Self {
        let four = |at: usize| from_fn(|index| f32::from_bits(words[4 * at + index]));
        Self {
            a1: four(0),
            a2: four(1),
            tangent: four(2),
            first: four(3),
            second: four(4),
            force: four(5),
        }
    }

    pub(crate) fn write(&self, words: &mut [u32]) {
        let Self { a1, a2, tangent, first, second, force } = self;
        let numbers = [a1, a2, tangent, first, second, force];
        for (word, number) in words.iter_mut().zip(numbers.into_iter().flatten()) {
            *word = number.to_bits();
        }
    }

    /// Moves one of the four to a new pitch and ring, while it carries on ringing.
    pub(crate) fn set(&mut self, index: usize, hertz: f32, ring_seconds: f32) {
        let Ring { a1: [a1], a2: [a2], tangent: [tangent], .. } =
            Ring::new([hertz], [ring_seconds]);
        (self.a1[index], self.a2[index], self.tangent[index]) = (a1, a2, tangent);
    }

    /// Silences all four.
    pub(crate) fn still(&mut self) {
        [self.first, self.second] = [[0.0; 4]; 2];
    }

    /// Ends rings far too soft to hear, as in [`Smoother::settle`].
    pub(crate) fn settle(&mut self) {
        for (first, second) in self.first.iter_mut().zip(&mut self.second) {
            if first.abs() + second.abs() < 1e-20 {
                [*first, *second] = [0.0; 2];
            }
        }
    }

    /// The next sample of them all, after a push.
    pub(crate) fn next_of_all(quads: &mut [Self], push: f32) -> f32 {
        // Two orders to add in, and the last bits of a sum depend on it.
        if quads.len() > 2 {
            return Self::next_by_lane(quads, push).iter().sum();
        }
        quads.iter_mut().flat_map(|quad| quad.next(push)).fold(0.0, |sum, ring| sum + ring)
    }

    /// Pushes every one, and adds up the next samples of the first of each four, the second,
    /// the third and the fourth.
    // Kept whole, four are worked out at a time, which halves the work. WebAssembly gains nothing.
    #[cfg_attr(not(target_arch = "wasm32"), inline(never))]
    pub(crate) fn next_by_lane(quads: &mut [Self], push: f32) -> [f32; 4] {
        let mut sums = [0.0; 4];
        for quad in quads {
            for (sum, ring) in sums.iter_mut().zip(quad.next(push)) {
                *sum += ring;
            }
        }
        sums
    }

    /// Pushes all four and returns the next sample of each. The math is that of
    /// [`Ring::next`], without an input.
    pub(crate) fn next(&mut self, push: f32) -> [f32; 4] {
        from_fn(|index| {
            let first = self.first[index] + push * self.force[index];
            let second = self.second[index];
            let band = self.a1[index] * first - self.a2[index] * second;
            let low = second + self.tangent[index] * band;
            self.first[index] = 2.0 * band - first;
            self.second[index] = 2.0 * low - second;
            band
        })
    }
}

/// Band-passes that ring at their pitch when struck, like a tapped glass, side by side. What they
/// ring with is kept elsewhere.
///
/// This is Andrew Simper's state-variable filter, which stays stable at any setting.
pub(crate) struct Ring<const LANES: usize> {
    a1: [f32; LANES],
    a2: [f32; LANES],
    tangent: [f32; LANES],
    damping: [f32; LANES],
}

impl<const LANES: usize> Ring<LANES> {
    /// They fade to about a third (1/e) every `ring_seconds`.
    pub(crate) fn new(hertz: [f32; LANES], ring_seconds: [f32; LANES]) -> Self {
        let hertz = hertz.map(playable);
        let tangent = hertz.map(|hertz| {
            // The tangent of pi * hertz / rate, so half a turn for each cycle.
            let phase = (hertz / SAMPLE_RATE as f32 * 2_147_483_648.0) as u32;
            sine(phase) / cosine(phase)
        });
        // Above 2 it no longer rings, it only thuds. No ring goes on forever.
        let damping = from_fn(|lane| {
            (1.0 / (PI * hertz[lane] * ring_seconds[lane].clamp(1e-6, 600.0))).min(2.0)
        });
        let a1 = from_fn(|lane| 1.0 / (1.0 + tangent[lane] * (tangent[lane] + damping[lane])));
        let a2 = from_fn(|lane| tangent[lane] * a1[lane]);
        Self { a1, a2, tangent, damping }
    }

    /// Passes what is near its pitch at full strength, and less of the rest.
    #[inline(always)]
    pub(crate) fn next(
        &self,
        input: [f32; LANES],
        first: &mut [f32; LANES],
        second: &mut [f32; LANES],
    ) -> [f32; LANES] {
        let mut result = [0.0; LANES];
        for lane in 0..LANES {
            let band = self.a1[lane] * first[lane]
                + self.a2[lane] * (self.damping[lane] * input[lane] - second[lane]);
            // The low-pass output is the second state moved on by the band.
            let low = second[lane] + self.tangent[lane] * band;
            first[lane] = 2.0 * band - first[lane];
            second[lane] = 2.0 * low - second[lane];
            result[lane] = band;
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use core::slice;

    use super::{Quad, Ring, Touch};

    #[test]
    fn four_side_by_side_ring_like_four_alone() {
        let pitches =
            [(110.0, 2.0, 1.0), (443.0, 0.7, 0.5), (3_000.0, 0.1, 0.2), (14_000.0, 0.01, 0.0)];
        let mut quad = Quad::silent();
        for (index, (hertz, seconds, force)) in pitches.into_iter().enumerate() {
            quad.set(index, hertz, seconds);
            quad.force[index] = force;
        }
        let rings = pitches.map(|(hertz, seconds, _)| Ring::new([hertz], [seconds]));
        let mut memories = [[[0.0; 1]; 2]; 4];
        let mut finger = Touch::lasting(0.001);
        for _ in 0..4_800 {
            let push = finger.next();
            let sums = Quad::next_by_lane(slice::from_mut(&mut quad), push);
            for (index, ring) in rings.iter().enumerate() {
                let [first, second] = &mut memories[index];
                first[0] += push * pitches[index].2;
                assert_eq!(ring.next([0.0], first, second), [sums[index]]);
            }
        }
    }
}
