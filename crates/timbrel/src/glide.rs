//! Values that move smoothly instead of jumping.

/// A value that travels to its target in a straight line, one step per frame.
pub(crate) struct Glide {
    value: f32,
    target: f32,
    step: f32,
    frames_left: u32,
}

impl Glide {
    pub(crate) const fn at(value: f32) -> Self {
        Self { value, target: value, step: 0.0, frames_left: 0 }
    }

    /// Heads for `target` from wherever the value is now. `frames` is at least 1.
    pub(crate) fn go_to(&mut self, target: f32, frames: u32) {
        self.target = target;
        self.step = (target - self.value) / frames as f32;
        self.frames_left = frames;
    }

    pub(crate) fn has_arrived(&self) -> bool {
        self.frames_left == 0
    }

    pub(crate) fn next(&mut self) -> f32 {
        match self.frames_left {
            0 => {}
            // Land on the target itself, so rounding along the way leaves no trace.
            1 => {
                self.value = self.target;
                self.frames_left = 0;
            }
            _ => {
                self.value += self.step;
                self.frames_left -= 1;
            }
        }
        self.value
    }
}

#[cfg(test)]
mod tests {
    use super::Glide;

    #[test]
    fn lands_exactly_on_the_target_and_stays() {
        let mut glide = Glide::at(0.0);
        glide.go_to(0.7, 1_000);
        for _ in 0..999 {
            glide.next();
        }
        assert!(!glide.has_arrived());
        assert_eq!(glide.next(), 0.7);
        assert!(glide.has_arrived());
        assert_eq!(glide.next(), 0.7);
    }

    #[test]
    fn turns_around_without_a_jump() {
        let mut glide = Glide::at(0.0);
        glide.go_to(1.0, 100);
        let before = (0..50).map(|_| glide.next()).last().unwrap();
        glide.go_to(0.0, 100);
        assert!((glide.next() - before).abs() < 0.011);
    }
}
