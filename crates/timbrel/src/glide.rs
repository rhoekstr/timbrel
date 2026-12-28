//! Values that move smoothly instead of jumping.

/// A value that travels to its target in a straight line, one step per call to `next`.
pub(crate) struct Glide {
    value: f32,
    target: f32,
    /// How far the value moves each step.
    step: f32,
    steps_left: u32,
}

impl Glide {
    pub(crate) const fn at(value: f32) -> Self {
        Self { value, target: value, step: 0.0, steps_left: 0 }
    }

    /// How many words it takes to keep one.
    pub(crate) const WORDS: usize = 4;

    pub(crate) fn read(words: &[u32]) -> Self {
        let [value, target, step] = [words[0], words[1], words[2]].map(f32::from_bits);
        Self { value, target, step, steps_left: words[3] }
    }

    pub(crate) fn write(&self, words: &mut [u32]) {
        let Self { value, target, step, steps_left } = self;
        let [value, target, step] = [value, target, step].map(|number| number.to_bits());
        words[..Self::WORDS].copy_from_slice(&[value, target, step, *steps_left]);
    }

    /// Heads for `target` from wherever the value is now. `steps` is at least 1.
    pub(crate) fn go_to(&mut self, target: f32, steps: u32) {
        self.target = target;
        self.step = (target - self.value) / steps as f32;
        self.steps_left = steps;
    }

    pub(crate) fn steps_left(&self) -> u32 {
        self.steps_left
    }

    /// Whether the value is, and stays, exactly `value`.
    pub(crate) fn is_resting_at(&self, value: f32) -> bool {
        self.steps_left == 0 && self.value == value
    }

    /// Multiplies each frame by the next value.
    pub(crate) fn apply_to(&mut self, frames: &mut [[f32; 2]]) {
        for frame in frames {
            let gain = self.next();
            *frame = frame.map(|sample| sample * gain);
        }
    }

    /// Replaces each of `values` with the next one.
    pub(crate) fn fill<'a>(&mut self, values: impl ExactSizeIterator<Item = &'a mut f32>) {
        let Self { target, step, .. } = *self;
        let mut steps_left = self.steps_left;
        let count = values.len() as u32;
        if steps_left >= count {
            for value in values {
                steps_left -= 1;
                // As in `next`.
                *value = target - step * steps_left as f32;
            }
            self.steps_left = steps_left;
            self.value = if count > 0 { target - step * steps_left as f32 } else { self.value };
        } else {
            values.for_each(|value| *value = self.next());
        }
    }

    pub(crate) fn next(&mut self) -> f32 {
        if self.steps_left > 0 {
            self.steps_left -= 1;
            // Measured back from the target. Adding up the steps instead would add up
            // their rounding errors too, and end a long fade with a small jump.
            self.value = self.target - self.step * self.steps_left as f32;
        }
        self.value
    }
}

#[cfg(test)]
mod tests {
    use super::Glide;

    #[test]
    fn a_long_glide_moves_evenly_and_lands_exactly() {
        let mut glide = Glide::at(1.0);
        glide.go_to(0.3, 72_000);
        let mut before = 1.0;
        while glide.steps_left() > 0 {
            let value = glide.next();
            assert!((before - value - 0.7 / 72_000.0).abs() < 2e-7);
            before = value;
        }
        assert_eq!(glide.next(), 0.3);
    }
}
