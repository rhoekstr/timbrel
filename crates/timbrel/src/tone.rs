//! A steady sine tone.

use crate::SAMPLE_RATE;
use crate::layer::SETTING_FRAMES;
use crate::math::sine;

pub(crate) struct Tone {
    phase: u32,
    /// How far the phase moves each frame once any slide is over.
    step: i64,
    /// How much the step changes each frame during a slide. Whole numbers keep a
    /// steady pitch exact, which a `Glide` would not.
    slide: i64,
    slide_frames_left: u32,
}

impl Tone {
    pub(crate) fn new(hertz: f32) -> Self {
        Self { phase: 0, step: step_for(hertz), slide: 0, slide_frames_left: 0 }
    }

    pub(crate) fn set_hertz(&mut self, hertz: f32) {
        let now = self.current_step();
        self.step = step_for(hertz);
        self.slide = (self.step - now) / i64::from(SETTING_FRAMES);
        self.slide_frames_left = SETTING_FRAMES;
    }

    pub(crate) fn next(&mut self) -> f32 {
        let sample = sine(self.phase);
        self.slide_frames_left = self.slide_frames_left.saturating_sub(1);
        self.phase = self.phase.wrapping_add(self.current_step() as u32);
        sample
    }

    fn current_step(&self) -> i64 {
        self.step - self.slide * i64::from(self.slide_frames_left)
    }
}

/// The full range of `u32` is one turn, so this is turns per frame in those units.
fn step_for(hertz: f32) -> i64 {
    (f64::from(hertz) / f64::from(SAMPLE_RATE) * 4_294_967_296.0 + 0.5) as i64
}
