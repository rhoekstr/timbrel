//! One playing sound and its volume.

use crate::SAMPLE_RATE;
use crate::brown_noise::BrownNoise;
use crate::command::{Setting, Sound};
use crate::crickets::Crickets;
use crate::glide::Glide;
use crate::rain::Rain;
use crate::random::Random;
use crate::tone::Tone;

/// How long a layer takes to fade in or out.
const FADE_FRAMES: u32 = SAMPLE_RATE * 3 / 2;

/// How long a change of any other setting takes.
pub(crate) const SETTING_FRAMES: u32 = SAMPLE_RATE / 4;

/// How long a change of level takes.
const LEVEL_FRAMES: u32 = SAMPLE_RATE / 20;

/// How many frames pass between updates of the slow parts of a sound.
pub(crate) const UPDATE_FRAMES: u32 = 64;
pub(crate) const UPDATES_PER_SECOND: u32 = SAMPLE_RATE / UPDATE_FRAMES;

/// How long a change of a setting takes, for one that moves once an update.
pub(crate) const SETTING_UPDATES: u32 = SETTING_FRAMES / UPDATE_FRAMES;

#[expect(clippy::large_enum_variant, reason = "all memory is claimed at the start")]
enum Voice {
    Tone(Tone),
    Noise(Random),
    Rain(Rain),
    Crickets(Crickets),
    BrownNoise(BrownNoise),
}

impl Voice {
    fn new(sound: Sound, random: Random) -> Self {
        match sound {
            Sound::Tone { hertz } => Self::Tone(Tone::new(hertz)),
            Sound::Noise => Self::Noise(random),
            Sound::Rain { intensity, distance } => {
                Self::Rain(Rain::new(intensity, distance, random))
            }
            Sound::Crickets { count, temperature } => {
                Self::Crickets(Crickets::new(count, temperature, random))
            }
            Sound::BrownNoise { brightness, swell } => {
                Self::BrownNoise(BrownNoise::new(brightness, swell, random))
            }
        }
    }
}

pub(crate) struct Layer {
    voice: Voice,
    gain: Glide,
    stopping: bool,
}

impl Layer {
    pub(crate) fn start(sound: Sound, level: f32, random: Random) -> Self {
        let mut gain = Glide::at(0.0);
        gain.go_to(level, FADE_FRAMES);
        Self { voice: Voice::new(sound, random), gain, stopping: false }
    }

    /// Carries on and moves to the settings in `sound`, or returns false if a
    /// different sound is playing.
    pub(crate) fn resume(&mut self, sound: Sound, level: f32) -> bool {
        match (&mut self.voice, sound) {
            (Voice::Tone(tone), Sound::Tone { hertz }) => tone.set_hertz(hertz),
            (Voice::Noise(_), Sound::Noise) => {}
            (Voice::Rain(rain), Sound::Rain { intensity, distance }) => {
                rain.set_intensity(intensity);
                rain.set_distance(distance);
            }
            (Voice::Crickets(crickets), Sound::Crickets { count, temperature }) => {
                crickets.set_count(count);
                crickets.set_temperature(temperature);
            }
            (Voice::BrownNoise(noise), Sound::BrownNoise { brightness, swell }) => {
                noise.set_brightness(brightness);
                noise.set_swell(swell);
            }
            _ => return false,
        }
        self.stopping = false;
        self.gain.go_to(level, FADE_FRAMES);
        true
    }

    pub(crate) fn set(&mut self, setting: Setting, value: f32) {
        match (&mut self.voice, setting) {
            (Voice::Tone(tone), Setting::Hertz) => tone.set_hertz(value),
            (Voice::Rain(rain), Setting::Intensity) => rain.set_intensity(value),
            (Voice::Rain(rain), Setting::Distance) => rain.set_distance(value),
            (Voice::Crickets(crickets), Setting::Count) => crickets.set_count(value),
            (Voice::Crickets(crickets), Setting::Temperature) => crickets.set_temperature(value),
            (Voice::BrownNoise(noise), Setting::Brightness) => noise.set_brightness(value),
            (Voice::BrownNoise(noise), Setting::Swell) => noise.set_swell(value),
            // The sound that is playing has no such setting.
            _ => {}
        }
    }

    pub(crate) fn set_level(&mut self, level: f32) {
        if !self.stopping {
            // A layer that is still fading in keeps its slow fade.
            self.gain.go_to(level, LEVEL_FRAMES.max(self.gain.steps_left()));
        }
    }

    pub(crate) fn stop(&mut self) {
        if !self.stopping {
            self.stopping = true;
            self.gain.go_to(0.0, FADE_FRAMES);
        }
    }

    pub(crate) fn has_ended(&self) -> bool {
        self.stopping && self.gain.steps_left() == 0
    }

    /// Adds this layer to what is already in `left` and `right`.
    pub(crate) fn mix_into(&mut self, left: &mut [f32], right: &mut [f32]) {
        let gain = &mut self.gain;
        match &mut self.voice {
            Voice::Tone(tone) => add(left, right, gain, || {
                let sample = tone.next();
                (sample, sample)
            }),
            Voice::Noise(random) => add(left, right, gain, || random.next_pair()),
            Voice::Rain(rain) => add(left, right, gain, || rain.next()),
            Voice::Crickets(crickets) => add(left, right, gain, || crickets.next()),
            Voice::BrownNoise(noise) => add(left, right, gain, || noise.next()),
        }
    }
}

fn add(
    left: &mut [f32],
    right: &mut [f32],
    gain: &mut Glide,
    mut next: impl FnMut() -> (f32, f32),
) {
    for (left, right) in left.iter_mut().zip(right) {
        let (a, b) = next();
        let gain = gain.next();
        *left += a * gain;
        *right += b * gain;
    }
}
