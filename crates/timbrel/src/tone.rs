//! A steady sine tone.

use crate::SAMPLE_RATE;
use crate::layer::SETTING_FRAMES;
use crate::math::sine;

pub(crate) struct Tone {
    hertz: f32,
    phase: u32,
    /// How far the phase moves each frame once any slide is over.
    step: i64,
    /// How much the step changes each frame during a slide. Whole numbers keep a
    /// steady pitch exact, which a `Glide` would not.
    slide: i64,
    slide_frames_left: u32,
}

impl Tone {
    /// How many words it takes to keep one.
    pub(crate) const WORDS: usize = 7;

    pub(crate) fn read(words: &[u32]) -> Self {
        let long = |at: usize| (u64::from(words[at]) | u64::from(words[at + 1]) << 32) as i64;
        Self {
            hertz: f32::from_bits(words[0]),
            phase: words[1],
            slide_frames_left: words[2],
            step: long(3),
            slide: long(5),
        }
    }

    pub(crate) fn write(&self, words: &mut [u32]) {
        words[0] = self.hertz.to_bits();
        (words[1], words[2]) = (self.phase, self.slide_frames_left);
        for (words, long) in
            words[3..].as_chunks_mut::<2>().0.iter_mut().zip([self.step, self.slide])
        {
            words.copy_from_slice(&[long as u32, (long >> 32) as u32]);
        }
    }

    /// Slides to a new pitch. One that has just been made, and has none yet, starts there.
    pub(crate) fn head_for(&mut self, hertz: f32) {
        if hertz == self.hertz {
            return;
        }
        let now = self.current_step();
        self.step = step_for(hertz);
        if self.hertz != 0.0 {
            self.slide = (self.step - now) / i64::from(SETTING_FRAMES);
            self.slide_frames_left = SETTING_FRAMES;
        }
        self.hertz = hertz;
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
