//! One playing sound, its level and its place.

use core::mem::{discriminant, replace};

use crate::brown_noise::BrownNoise;
use crate::chimes::Chimes;
use crate::command::{Setting, Sound};
use crate::crickets::Crickets;
use crate::drone::Drone;
use crate::fan::Fan;
use crate::fire::Fire;
use crate::glide::Glide;
use crate::harmony::Harmony;
use crate::math::share_between_ears;
use crate::place::Place;
use crate::rain::Rain;
use crate::random::Random;
use crate::stream::Stream;
use crate::strings::Strings;
use crate::surf::Surf;
use crate::tone::Tone;
use crate::wind::Wind;
use crate::{BLOCK_FRAMES, SAMPLE_RATE};

/// How long a layer takes to fade in or out.
const FADE_FRAMES: u32 = SAMPLE_RATE * 3 / 2;

/// How long a change of any other setting takes.
pub(crate) const SETTING_FRAMES: u32 = SAMPLE_RATE / 4;

/// How long a change of level, or of the volume of the whole mix, takes.
pub(crate) const LEVEL_FRAMES: u32 = SAMPLE_RATE / 20;

/// In seconds.
pub(crate) const LONGEST_LOOP: f32 = 600.0;

/// How long the end of a loop takes to blend into its start, unless half the loop is shorter.
const BLEND_FRAMES: u32 = SAMPLE_RATE * 2;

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
    Strings(Strings),
}

impl Voice {
    fn new(sound: Sound, harmony: Harmony, random: Random) -> Self {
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
            Sound::Drone { warmth, movement } => {
                Self::Drone(Drone::new(harmony.key, warmth, movement, random))
            }
            Sound::Chimes { pace, size } => Self::Chimes(Chimes::new(pace, size, harmony, random)),
            Sound::Strings { tune, tempo, melody, touch, timing } => {
                let settings = [tune, tempo, melody, touch, timing];
                Self::Strings(Strings::new(settings, harmony, &random))
            }
        }
    }

    /// Moves one of its own settings. Returns false if it has no such setting.
    fn set(&mut self, setting: Setting, value: f32) -> bool {
        let glide = |to_move: &mut Glide| to_move.go_to(value, SETTING_UPDATES);
        match (self, setting) {
            (Self::Tone(tone), Setting::Hertz) => tone.set_hertz(value),
            (Self::Crickets(crickets), Setting::Count) => crickets.set_count(value),
            (Self::Crickets(crickets), Setting::Temperature) => crickets.set_temperature(value),
            (Self::Chimes(chimes), Setting::Pace) => chimes.set_pace(value),
            (Self::Chimes(chimes), Setting::Size) => chimes.size = value,
            (Self::Strings(strings), Setting::Tune) => strings.tune = value,
            (Self::Strings(strings), Setting::Tempo) => strings.tempo = value,
            (Self::Strings(strings), Setting::Melody) => strings.melody = value,
            (Self::Strings(strings), Setting::Touch) => strings.touch = value,
            (Self::Strings(strings), Setting::Timing) => strings.timing = value,
            (Self::Rain(rain), Setting::Intensity) => glide(&mut rain.intensity),
            (Self::Rain(rain), Setting::Distance) => glide(&mut rain.distance),
            (Self::BrownNoise(noise), Setting::Brightness) => glide(&mut noise.brightness),
            (Self::BrownNoise(noise), Setting::Swell) => glide(&mut noise.swell),
            (Self::Wind(wind), Setting::Strength) => glide(&mut wind.strength),
            (Self::Wind(wind), Setting::Gustiness) => glide(&mut wind.gustiness),
            (Self::Surf(surf), Setting::Size) => glide(&mut surf.size),
            (Self::Stream(stream), Setting::Flow) => glide(&mut stream.flow),
            (Self::Fire(fire), Setting::Size) => glide(&mut fire.size),
            (Self::Fire(fire), Setting::Crackle) => glide(&mut fire.crackle),
            (Self::Fan(fan), Setting::Speed) => glide(&mut fan.speed),
            (Self::Drone(drone), Setting::Warmth) => glide(&mut drone.warmth),
            (Self::Drone(drone), Setting::Movement) => glide(&mut drone.movement),
            _ => return false,
        }
        true
    }

    fn set_harmony(&mut self, harmony: Harmony) {
        match self {
            Self::Drone(drone) => drone.key = harmony.key,
            Self::Chimes(chimes) => chimes.harmony = harmony,
            Self::Strings(strings) => strings.harmony = harmony,
            _ => {}
        }
    }

    /// Replaces `frames` with the next ones.
    fn fill(&mut self, frames: &mut [[f32; 2]]) {
        match self {
            Self::Tone(tone) => fill(frames, || {
                let sample = tone.next();
                (sample, sample)
            }),
            Self::Noise(random) => fill(frames, || random.next_pair()),
            Self::Rain(rain) => fill(frames, || rain.next()),
            Self::Crickets(crickets) => fill(frames, || crickets.next()),
            Self::BrownNoise(noise) => fill(frames, || noise.next()),
            Self::Wind(wind) => fill(frames, || wind.next()),
            Self::Surf(surf) => fill(frames, || surf.next()),
            Self::Stream(stream) => fill(frames, || stream.next()),
            Self::Fire(fire) => fill(frames, || fire.next()),
            Self::Fan(fan) => fill(frames, || fan.next()),
            Self::Drone(drone) => fill(frames, || drone.next()),
            Self::Chimes(chimes) => fill(frames, || chimes.next()),
            Self::Strings(strings) => fill(frames, || strings.next()),
        }
    }
}

pub(crate) struct Layer {
    /// What `voice` plays, with its latest settings.
    sound: Sound,
    harmony: Harmony,
    voice: Voice,
    repeat: Repeat,
    gain: Glide,
    place: Place,
    stopping: bool,
}

/// How a sound loops.
///
/// Nothing is recorded. A sound grows from its seed, so starting it again from the same one
/// gives the same samples, and only the blend between two rounds needs both at once.
struct Repeat {
    /// Every round starts from a copy of this.
    random: Random,
    /// How long one round is, or 0 to never repeat.
    round_frames: u32,
    /// How long ago this round started.
    age: u32,
    /// The round before, while it fades out.
    before: Option<Voice>,
    /// How long that fade lasts.
    blend_frames: u32,
}

impl Repeat {
    /// A round that has been cut short still finishes the blend that it began with.
    fn is_round_over(&self) -> bool {
        self.round_frames > 0 && self.age >= self.round_frames && self.before.is_none()
    }

    /// How long until the blend or the round ends.
    fn frames_to_change(&self) -> u32 {
        if self.before.is_some() {
            self.blend_frames - self.age
        } else if self.round_frames > 0 {
            self.round_frames - self.age
        } else {
            u32::MAX
        }
    }
}

impl Layer {
    pub(crate) fn start(sound: Sound, level: f32, harmony: Harmony, random: Random) -> Self {
        let mut gain = Glide::at(0.0);
        gain.go_to(level, FADE_FRAMES);
        Self {
            sound,
            harmony,
            voice: Voice::new(sound, harmony, random.clone()),
            repeat: Repeat { random, round_frames: 0, age: 0, before: None, blend_frames: 0 },
            gain,
            place: Place::new(),
            stopping: false,
        }
    }

    /// Carries on and moves to the settings in `sound`, or returns false if a
    /// different sound is playing.
    pub(crate) fn resume(&mut self, sound: Sound, level: f32) -> bool {
        if discriminant(&sound) != discriminant(&self.sound) {
            return false;
        }
        for (setting, value) in sound.settings() {
            self.set(setting, value);
        }
        self.stopping = false;
        self.gain.go_to(level, FADE_FRAMES);
        true
    }

    pub(crate) fn set_harmony(&mut self, harmony: Harmony) {
        self.harmony = harmony;
        self.voice.set_harmony(harmony);
        if let Some(before) = &mut self.repeat.before {
            before.set_harmony(harmony);
        }
    }

    pub(crate) fn set(&mut self, setting: Setting, value: f32) {
        // The next round starts with this.
        self.sound.set(setting, value);
        let mut is_own = self.voice.set(setting, value);
        // A round that is fading out must not hold on to the old value.
        if let Some(before) = &mut self.repeat.before {
            is_own |= before.set(setting, value);
        }
        if is_own {
            return;
        }
        let glide = match setting {
            Setting::Distance => &mut self.place.distance,
            Setting::Pan => &mut self.place.pan,
            Setting::Echo => &mut self.place.echo,
            Setting::Loop => return self.set_loop(value),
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

    fn set_loop(&mut self, seconds: f32) {
        // It repeats already, and two rounds that are out of step could cancel each other.
        if !self.sound.can_be_placed_by(Setting::Loop) {
            return;
        }
        self.repeat.round_frames =
            if seconds < 1.0 { 0 } else { (seconds * SAMPLE_RATE as f32) as u32 };
    }

    /// Replaces `frames` with the next ones, and starts a new round whenever one is over.
    fn fill(&mut self, frames: &mut [[f32; 2]]) {
        let mut rest = frames;
        while !rest.is_empty() {
            if self.repeat.is_round_over() {
                self.start_round();
            }
            let count = rest.len().min(self.repeat.frames_to_change() as usize);
            let (now, later) = rest.split_at_mut(count);
            if self.repeat.before.is_some() {
                self.fill_blending(now);
            } else {
                self.voice.fill(now);
            }
            self.gain.apply_to(now);
            self.repeat.age = self.repeat.age.saturating_add(count as u32);
            if self.repeat.age >= self.repeat.blend_frames {
                self.repeat.before = None;
            }
            rest = later;
        }
    }

    fn start_round(&mut self) {
        let next = Voice::new(self.sound, self.harmony, self.repeat.random.clone());
        self.repeat.before = Some(replace(&mut self.voice, next));
        self.repeat.blend_frames = BLEND_FRAMES.min(self.repeat.round_frames / 2);
        self.repeat.age = 0;
    }

    /// Fades out the round before under the new one. `frames` has a block at most.
    fn fill_blending(&mut self, frames: &mut [[f32; 2]]) {
        let Repeat { age, before: Some(before), blend_frames, .. } = &mut self.repeat else {
            return;
        };
        let mut storage = [[0.0; 2]; BLOCK_FRAMES];
        let ending = &mut storage[..frames.len()];
        before.fill(ending);
        self.voice.fill(frames);
        for (at, (frame, ending)) in (*age..).zip(frames.iter_mut().zip(ending)) {
            // Two different stretches of a sound stay as loud together as one alone, unless they
            // hold the same notes. So a drone can swell a little here.
            let (fade_out, fade_in) = share_between_ears(at as f32 / *blend_frames as f32);
            for (sample, ending) in frame.iter_mut().zip(ending) {
                *sample = *sample * fade_in + *ending * fade_out;
            }
        }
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
        self.fill(frames);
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

/// Replaces each frame with the `next` one.
// Without a copy for each sound, brown noise takes half as long again.
#[inline(never)]
fn fill(frames: &mut [[f32; 2]], mut next: impl FnMut() -> (f32, f32)) {
    for frame in frames {
        *frame = next().into();
    }
}

/// Adds one frame to another.
pub(crate) fn add(sum: &mut [f32; 2], [left, right]: [f32; 2]) {
    sum[0] += left;
    sum[1] += right;
}
