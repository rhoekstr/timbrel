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
