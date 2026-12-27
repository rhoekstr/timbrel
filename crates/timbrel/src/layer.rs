//! One playing sound, its level and its place.

use crate::SAMPLE_RATE;
use crate::brown_noise::BrownNoise;
use crate::command::{Setting, Sound};
use crate::crickets::Crickets;
use crate::fire::Fire;
use crate::glide::Glide;
use crate::place::Place;
use crate::rain::Rain;
use crate::random::Random;
use crate::stream::Stream;
use crate::surf::Surf;
use crate::tone::Tone;
use crate::wind::Wind;

/// How long a layer takes to fade in or out.
const FADE_FRAMES: u32 = SAMPLE_RATE * 3 / 2;

/// How long a change of any other setting takes.
pub(crate) const SETTING_FRAMES: u32 = SAMPLE_RATE / 4;

/// How long a change of level, or of the volume of the whole mix, takes.
pub(crate) const LEVEL_FRAMES: u32 = SAMPLE_RATE / 20;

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
    Wind(Wind),
    Surf(Surf),
    Stream(Stream),
    Fire(Fire),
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
            Sound::Wind { strength, gustiness } => {
                Self::Wind(Wind::new(strength, gustiness, random))
            }
            Sound::Surf { size } => Self::Surf(Surf::new(size, random)),
            Sound::Stream { flow } => Self::Stream(Stream::new(flow, random)),
            Sound::Fire { size, crackle } => Self::Fire(Fire::new(size, crackle, random)),
        }
    }
}

pub(crate) struct Layer {
    voice: Voice,
    gain: Glide,
    place: Place,
    stopping: bool,
}

impl Layer {
    pub(crate) fn start(sound: Sound, level: f32, random: Random) -> Self {
        let mut gain = Glide::at(0.0);
        gain.go_to(level, FADE_FRAMES);
        Self { voice: Voice::new(sound, random), gain, place: Place::new(), stopping: false }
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
            (Voice::Wind(wind), Sound::Wind { strength, gustiness }) => {
                wind.set_strength(strength);
                wind.set_gustiness(gustiness);
            }
            (Voice::Surf(surf), Sound::Surf { size }) => surf.set_size(size),
            (Voice::Stream(stream), Sound::Stream { flow }) => stream.set_flow(flow),
            (Voice::Fire(fire), Sound::Fire { size, crackle }) => {
                fire.set_size(size);
                fire.set_crackle(crackle);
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
            (Voice::Wind(wind), Setting::Strength) => wind.set_strength(value),
            (Voice::Wind(wind), Setting::Gustiness) => wind.set_gustiness(value),
            (Voice::Surf(surf), Setting::Size) => surf.set_size(value),
            (Voice::Stream(stream), Setting::Flow) => stream.set_flow(value),
            (Voice::Fire(fire), Setting::Size) => fire.set_size(value),
            (Voice::Fire(fire), Setting::Crackle) => fire.set_crackle(value),
            (_, Setting::Distance) => self.place.set_distance(value),
            (_, Setting::Pan) => self.place.set_pan(value),
            (_, Setting::Echo) => self.place.set_echo(value),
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

    /// Makes everything after this not a number, which no setting can do.
    #[cfg(test)]
    pub(crate) fn break_it(&mut self) {
        self.gain = Glide::at(f32::NAN);
    }

    pub(crate) fn has_ended(&self) -> bool {
        self.stopping && self.gain.steps_left() == 0
    }

    /// Adds this layer's next frames to `mix`, and its share of the echo to `echo`. Works
    /// them out in `frames`, which is as long and may hold anything.
    ///
    /// Returns false, and adds nothing, if any of it is not a number. One bad sample would
    /// otherwise circle in the echo forever. No setting is known to cause this.
    #[must_use]
    pub(crate) fn mix_into(
        &mut self,
        mix: &mut [[f32; 2]],
        echo: &mut [[f32; 2]],
        frames: &mut [[f32; 2]],
    ) -> bool {
        let gain = &mut self.gain;
        match &mut self.voice {
            Voice::Tone(tone) => fill(frames, gain, || {
                let sample = tone.next();
                (sample, sample)
            }),
            Voice::Noise(random) => fill(frames, gain, || random.next_pair()),
            Voice::Rain(rain) => fill(frames, gain, || rain.next()),
            Voice::Crickets(crickets) => fill(frames, gain, || crickets.next()),
            Voice::BrownNoise(noise) => fill(frames, gain, || noise.next()),
            Voice::Wind(wind) => fill(frames, gain, || wind.next()),
            Voice::Surf(surf) => fill(frames, gain, || surf.next()),
            Voice::Stream(stream) => fill(frames, gain, || stream.next()),
            Voice::Fire(fire) => fill(frames, gain, || fire.next()),
        }
        // Infinity and NaN each turn a sum into something that is not finite.
        if !frames.iter().flatten().sum::<f32>().is_finite() {
            return false;
        }

        if self.place.is_neutral() {
            for (mix, frame) in mix.iter_mut().zip(frames) {
                add(mix, *frame);
            }
        } else {
            for ((mix, echo), frame) in mix.iter_mut().zip(echo).zip(frames) {
                let (direct, sent) = self.place.next(*frame);
                add(mix, direct);
                add(echo, sent);
            }
        }
        true
    }
}

fn fill(frames: &mut [[f32; 2]], gain: &mut Glide, mut next: impl FnMut() -> (f32, f32)) {
    for frame in frames {
        let (left, right) = next();
        let gain = gain.next();
        *frame = [left * gain, right * gain];
    }
}

/// Adds one frame to another.
pub(crate) fn add(sum: &mut [f32; 2], [left, right]: [f32; 2]) {
    sum[0] += left;
    sum[1] += right;
}
