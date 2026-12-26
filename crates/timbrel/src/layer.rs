//! One playing sound and its volume.

use crate::SAMPLE_RATE;
use crate::command::Sound;
use crate::glide::Glide;
use crate::math::sine;
use crate::random::Random;

/// How long a layer takes to fade in or out.
const FADE_FRAMES: u32 = SAMPLE_RATE * 3 / 2;

/// How long a change of level takes.
const LEVEL_FRAMES: u32 = SAMPLE_RATE / 20;

enum Voice {
    Tone { phase: u32, step: u32 },
    Noise(Random),
}

impl Voice {
    fn new(sound: Sound, random: Random) -> Self {
        match sound {
            Sound::Tone { hertz } => {
                let turns_per_frame = f64::from(hertz) / f64::from(SAMPLE_RATE);
                Self::Tone { phase: 0, step: (turns_per_frame * 4_294_967_296.0 + 0.5) as u32 }
            }
            Sound::Noise => Self::Noise(random),
        }
    }
}

pub(crate) struct Layer {
    sound: Sound,
    voice: Voice,
    gain: Glide,
    stopping: bool,
}

impl Layer {
    pub(crate) fn start(sound: Sound, level: f32, random: Random) -> Self {
        let mut gain = Glide::at(0.0);
        gain.go_to(level, FADE_FRAMES);
        Self { sound, voice: Voice::new(sound, random), gain, stopping: false }
    }

    pub(crate) fn is_playing(&self, sound: Sound) -> bool {
        self.sound == sound
    }

    pub(crate) fn resume(&mut self, level: f32) {
        self.stopping = false;
        self.gain.go_to(level, FADE_FRAMES);
    }

    pub(crate) fn set_level(&mut self, level: f32) {
        if !self.stopping {
            // A layer that is still fading in keeps its slow fade.
            self.gain.go_to(level, LEVEL_FRAMES.max(self.gain.frames_left()));
        }
    }

    pub(crate) fn stop(&mut self) {
        if !self.stopping {
            self.stopping = true;
            self.gain.go_to(0.0, FADE_FRAMES);
        }
    }

    pub(crate) fn has_ended(&self) -> bool {
        self.stopping && self.gain.frames_left() == 0
    }

    /// Adds this layer to what is already in `left` and `right`.
    pub(crate) fn mix_into(&mut self, left: &mut [f32], right: &mut [f32]) {
        let frames = left.iter_mut().zip(right);
        match &mut self.voice {
            Voice::Tone { phase, step } => {
                for (left, right) in frames {
                    let sample = sine(*phase) * self.gain.next();
                    *phase = phase.wrapping_add(*step);
                    *left += sample;
                    *right += sample;
                }
            }
            Voice::Noise(random) => {
                for (left, right) in frames {
                    let (a, b) = random.next_pair();
                    let gain = self.gain.next();
                    *left += a * gain;
                    *right += b * gain;
                }
            }
        }
    }
}
