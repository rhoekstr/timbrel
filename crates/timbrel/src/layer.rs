//! One playing sound, its level and its place.

use core::mem::{Discriminant, discriminant};

use crate::SAMPLE_RATE;
use crate::brown_noise::BrownNoise;
use crate::chimes::Chimes;
use crate::command::{Setting, Sound};
use crate::crickets::Crickets;
use crate::drone::Drone;
use crate::fan::Fan;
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

/// Counts one frame down, and says whether this is one on which the slow parts move.
pub(crate) fn is_update_due(frames_to_update: &mut u32) -> bool {
    let is_due = *frames_to_update == 0;
    if is_due {
        *frames_to_update = UPDATE_FRAMES;
    }
    *frames_to_update -= 1;
    is_due
}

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
    Fan(Fan),
    Drone(Drone),
    Chimes(Chimes),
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
            Sound::Fan { speed } => Self::Fan(Fan::new(speed, random)),
            Sound::Drone { key, warmth, movement } => {
                Self::Drone(Drone::new(key, warmth, movement, random))
            }
            Sound::Chimes { pace, size, scale } => {
                Self::Chimes(Chimes::new(pace, size, scale, random))
            }
        }
    }
}

pub(crate) struct Layer {
    /// Which kind of sound `voice` plays.
    kind: Discriminant<Sound>,
    voice: Voice,
    gain: Glide,
    place: Place,
    stopping: bool,
}

impl Layer {
    pub(crate) fn start(sound: Sound, level: f32, random: Random) -> Self {
        let mut gain = Glide::at(0.0);
        gain.go_to(level, FADE_FRAMES);
        Self {
            kind: discriminant(&sound),
            voice: Voice::new(sound, random),
            gain,
            place: Place::new(),
            stopping: false,
        }
    }

    /// Carries on and moves to the settings in `sound`, or returns false if a
    /// different sound is playing.
    pub(crate) fn resume(&mut self, sound: Sound, level: f32) -> bool {
        if discriminant(&sound) != self.kind {
            return false;
        }
        for (setting, value) in sound.settings() {
            self.set(setting, value);
        }
        self.stopping = false;
        self.gain.go_to(level, FADE_FRAMES);
        true
    }

    pub(crate) fn set(&mut self, setting: Setting, value: f32) {
        let glide = match (&mut self.voice, setting) {
            (Voice::Tone(tone), Setting::Hertz) => return tone.set_hertz(value),
            (Voice::Crickets(crickets), Setting::Count) => return crickets.set_count(value),
            (Voice::Crickets(crickets), Setting::Temperature) => {
                return crickets.set_temperature(value);
            }
            (Voice::Chimes(chimes), Setting::Pace) => return chimes.set_pace(value),
            (Voice::Chimes(chimes), Setting::Size) => return chimes.set_size(value),
            (Voice::Chimes(chimes), Setting::Scale) => return chimes.set_scale(value),
            (Voice::Rain(rain), Setting::Intensity) => &mut rain.intensity,
            (Voice::Rain(rain), Setting::Distance) => &mut rain.distance,
            (Voice::BrownNoise(noise), Setting::Brightness) => &mut noise.brightness,
            (Voice::BrownNoise(noise), Setting::Swell) => &mut noise.swell,
            (Voice::Wind(wind), Setting::Strength) => &mut wind.strength,
            (Voice::Wind(wind), Setting::Gustiness) => &mut wind.gustiness,
            (Voice::Surf(surf), Setting::Size) => &mut surf.size,
            (Voice::Stream(stream), Setting::Flow) => &mut stream.flow,
            (Voice::Fire(fire), Setting::Size) => &mut fire.size,
            (Voice::Fire(fire), Setting::Crackle) => &mut fire.crackle,
            (Voice::Fan(fan), Setting::Speed) => &mut fan.speed,
            (Voice::Drone(drone), Setting::Key) => &mut drone.key,
            (Voice::Drone(drone), Setting::Warmth) => &mut drone.warmth,
            (Voice::Drone(drone), Setting::Movement) => &mut drone.movement,
            (_, Setting::Distance) => &mut self.place.distance,
            (_, Setting::Pan) => &mut self.place.pan,
            (_, Setting::Echo) => &mut self.place.echo,
            // The sound that is playing has no such setting.
            _ => return,
        };
        glide.go_to(value, SETTING_UPDATES);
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
            Voice::Fan(fan) => fill(frames, gain, || fan.next()),
            Voice::Drone(drone) => fill(frames, gain, || drone.next()),
            Voice::Chimes(chimes) => fill(frames, gain, || chimes.next()),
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
