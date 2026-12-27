//! A field of crickets at night. Each one has its own pitch, rhythm and place, and behind
//! them is the shimmer of those too far off to pick out.
//!
//! A chirp is a short row of pulses, one for each time the wings close. Every pulse starts
//! and ends in silence, so a cricket takes up a new setting at its next pulse and never clicks.

use crate::SAMPLE_RATE;
use crate::drift::Drift;
use crate::filter::Resonator;
use crate::glide::Glide;
use crate::layer::SETTING_FRAMES;
use crate::math::{QUARTER_TURN, cosine, exp2, sine};
use crate::random::Random;

/// The most crickets there can be. `Setting::Count` has the same limit.
pub(crate) const MAX_CRICKETS: usize = 24;

/// How many frames pass between updates of the shimmer.
const UPDATE_FRAMES: u32 = 64;

pub(crate) struct Crickets {
    /// Whole crickets, and a last one that is part of the way in.
    count: f32,
    /// In degrees Celsius.
    temperature: f32,
    crickets: [Cricket; MAX_CRICKETS],

    /// One for each ear.
    shimmer: [Resonator; 2],
    shimmer_noise: Random,
    /// How loud the shimmer is for this many crickets.
    shimmer_level: Glide,
    shimmer_gain: Glide,
    /// Changes over a second or so, as distant crickets fall in and out of step.
    swell: Drift,
    frames_to_update: u32,
}

impl Crickets {
    pub(crate) fn new(count: f32, temperature: f32, mut random: Random) -> Self {
        let mut index = 0.0;
        let crickets = [(); MAX_CRICKETS].map(|()| {
            index += 1.0;
            Cricket::new(index - 1.0, temperature, random.split())
        });
        Self {
            count,
            temperature,
            crickets,
            shimmer: [4_100.0, 4_300.0].map(|hertz| Resonator::new(hertz, 0.0006)),
            shimmer_noise: random.split(),
            shimmer_level: Glide::at(shimmer_for(count)),
            shimmer_gain: Glide::at(shimmer_for(count)),
            swell: Drift::new(random.split(), 0.6 * SAMPLE_RATE as f32 / UPDATE_FRAMES as f32),
            frames_to_update: 0,
        }
    }

    pub(crate) fn set_count(&mut self, count: f32) {
        self.count = count;
        self.shimmer_level.go_to(shimmer_for(count), SETTING_FRAMES / UPDATE_FRAMES);
    }

    pub(crate) fn set_temperature(&mut self, temperature: f32) {
        self.temperature = temperature;
    }

    /// The next left and right sample.
    pub(crate) fn next(&mut self) -> (f32, f32) {
        if self.frames_to_update == 0 {
            self.frames_to_update = UPDATE_FRAMES;
            let gain = self.shimmer_level.next() * (1.0 + 0.3 * self.swell.next());
            self.shimmer_gain.go_to(gain, UPDATE_FRAMES);
        }
        self.frames_to_update -= 1;

        let noise = self.shimmer_noise.next_pair();
        let gain = self.shimmer_gain.next();
        let mut left = self.shimmer[0].next(noise.0) * gain;
        let mut right = self.shimmer[1].next(noise.1) * gain;

        let mut present = self.count;
        for cricket in &mut self.crickets {
            let sample = cricket.next(present.clamp(0.0, 1.0), self.temperature);
            left += sample * cricket.left;
            right += sample * cricket.right;
            present -= 1.0;
        }
        (left, right)
    }
}

/// How loud the far crickets are together. More near ones means more far ones.
fn shimmer_for(count: f32) -> f32 {
    0.004 * count.min(8.0) + 0.001 * count
}

/// Dolbear's law, measured on the snowy tree cricket: how many seconds from one chirp to the
/// next. About 1.5 at 10 degrees, half a second at 20, and a third at 30.
fn seconds_per_chirp(temperature: f32) -> f32 {
    60.0 / (40.0 + 7.0 * (temperature - 10.0))
}

struct Cricket {
    random: Random,
    left: f32,
    right: f32,
    /// Its pitch at 20 degrees.
    hertz: f32,
    /// How slow it is beside the average. The slowest is about a fifth slower than the quickest.
    pace: f32,
    pulses_per_chirp: u32,

    /// Frames left in this pulse. At 0 the cricket is between pulses.
    pulse_frames_left: u32,
    /// Frames of silence before the next pulse.
    wait: u32,
    pulses_left: u32,
    /// Chirps left before it takes a rest.
    chirps_left: u32,

    phase: u32,
    phase_step: u32,
    loudness: f32,
    /// How far through the pulse, from 0 to 1.
    progress: f32,
    progress_step: f32,
}

impl Cricket {
    /// The first cricket is the closest, and each one after it is farther away.
    fn new(index: f32, temperature: f32, mut random: Random) -> Self {
        let loudness = 0.2 * random.between(0.7, 1.0) / (1.0 + 0.35 * index);
        // A turn from full left to full right keeps the loudness the same.
        let direction = (random.between(0.05, 0.95) * QUARTER_TURN as f32) as u32;
        let pulses_per_chirp = random.between(3.0, 8.0) as u32;
        // The more pulses in its chirp, the lower it sings: field crickets above, tree
        // crickets below.
        let hertz = (5_100.0 - 280.0 * pulses_per_chirp as f32) * random.between(0.93, 1.07);
        Self {
            left: loudness * cosine(direction),
            right: loudness * sine(direction),
            hertz,
            pace: random.between(0.9, 1.1),
            pulses_per_chirp,
            pulse_frames_left: 0,
            // They do not all begin at once.
            wait: frames(seconds_per_chirp(temperature) * random.between(0.0, 2.0)),
            pulses_left: pulses_per_chirp,
            chirps_left: random.between(5.0, 60.0) as u32,
            phase: 0,
            phase_step: 0,
            loudness: 0.0,
            progress: 0.0,
            progress_step: 0.0,
            random,
        }
    }

    /// `presence` is 0 for a cricket that is not there, and 1 for one that is.
    fn next(&mut self, presence: f32, temperature: f32) -> f32 {
        if self.pulse_frames_left == 0 {
            if self.wait > 0 {
                self.wait -= 1;
                return 0.0;
            }
            self.begin_pulse(presence, temperature);
        }
        self.pulse_frames_left -= 1;
        self.progress += self.progress_step;
        self.phase = self.phase.wrapping_add(self.phase_step);
        // Swells as the wings close, and stops short: 0 at both ends and 1 two thirds along.
        let swell = 6.75 * self.progress * self.progress * (1.0 - self.progress).max(0.0);
        self.loudness * swell * sine(self.phase)
    }

    fn begin_pulse(&mut self, presence: f32, temperature: f32) {
        let chirp_seconds = seconds_per_chirp(temperature) * self.pace;
        // Long chirps fill more of the time than short ones.
        let pulses = self.pulses_per_chirp as f32;
        let pulse_seconds = chirp_seconds * (0.1 + 0.04 * pulses) / pulses;
        let sounding = frames(0.6 * pulse_seconds);

        self.pulse_frames_left = sounding;
        self.progress = 0.0;
        self.progress_step = 1.0 / sounding as f32;
        self.phase = 0;
        // Warm crickets sing a little higher. No two pulses are quite alike.
        let warmth = exp2(0.015 * (temperature - 20.0));
        let hertz = self.hertz * warmth * self.random.between(0.996, 1.004);
        self.phase_step = (hertz / SAMPLE_RATE as f32 * 4_294_967_296.0) as u32;
        // The first pulse of a chirp is softer.
        let first = if self.pulses_left == self.pulses_per_chirp { 0.6 } else { 1.0 };
        self.loudness = presence * first * self.random.between(0.85, 1.0);

        self.pulses_left -= 1;
        self.wait = if self.pulses_left > 0 {
            frames(0.4 * pulse_seconds)
        } else {
            self.pulses_left = self.pulses_per_chirp;
            let silence = chirp_seconds - pulses * pulse_seconds;
            frames(silence * self.random.between(0.9, 1.1) + self.rest())
        };
    }

    /// How many extra seconds of silence follow this chirp. Usually none.
    fn rest(&mut self) -> f32 {
        if self.chirps_left > 0 {
            self.chirps_left -= 1;
            return 0.0;
        }
        self.chirps_left = self.random.between(20.0, 120.0) as u32;
        self.random.between(1.0, 9.0)
    }
}

fn frames(seconds: f32) -> u32 {
    (seconds * SAMPLE_RATE as f32) as u32
}
