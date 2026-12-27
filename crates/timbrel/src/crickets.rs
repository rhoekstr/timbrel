//! A field of crickets at night. Each one has its own pitch, rhythm and place, and behind
//! them is the shimmer of those too far off to pick out.
//!
//! A chirp is a short row of pulses, one for each time the wings close. Exact repeats sound
//! like a machine, so no two chirps are alike: their length, spacing, loudness and pitch all
//! vary, and crickets skip a beat or fall silent. Air and grass blur the pulses of far ones.

use core::array::from_fn;

use crate::SAMPLE_RATE;
use crate::drift::Drift;
use crate::filter::Resonator;
use crate::glide::Glide;
use crate::layer::{SETTING_FRAMES, UPDATE_FRAMES, UPDATES_PER_SECOND};
use crate::math::{QUARTER_TURN, cosine, exp2, sine};
use crate::random::Random;

/// The most crickets there can be. `Setting::Count` has the same limit.
pub(crate) const MAX_CRICKETS: usize = 24;

/// A whole turn, in the units of a phase.
const TURN: f32 = 4_294_967_296.0;

pub(crate) struct Crickets {
    /// Whole crickets, and a last one that is part of the way in.
    count: Glide,
    /// In degrees Celsius. Each cricket takes up a new one at its next chirp.
    temperature: f32,
    crickets: [Cricket; MAX_CRICKETS],

    /// One for each ear.
    shimmer: [Resonator; 2],
    shimmer_noise: Random,
    shimmer_gain: Glide,
    /// Changes over half a second or so, as distant crickets fall in and out of step.
    shimmer_drift: Drift,
    frames_to_update: u32,
}

impl Crickets {
    pub(crate) fn new(count: f32, temperature: f32, mut random: Random) -> Self {
        Self {
            count: Glide::at(count),
            temperature,
            crickets: from_fn(|index| Cricket::new(index, temperature, random.split())),
            shimmer: [4_100.0, 4_300.0].map(|hertz| Resonator::new(hertz, 0.0006)),
            shimmer_noise: random.split(),
            shimmer_gain: Glide::at(shimmer_for(count)),
            shimmer_drift: Drift::new(random.split(), 0.6 * UPDATES_PER_SECOND as f32),
            frames_to_update: 0,
        }
    }

    pub(crate) fn set_count(&mut self, count: f32) {
        self.count.go_to(count, SETTING_FRAMES);
    }

    pub(crate) fn set_temperature(&mut self, temperature: f32) {
        self.temperature = temperature;
    }

    /// The next left and right sample.
    pub(crate) fn next(&mut self) -> (f32, f32) {
        let count = self.count.next();
        if self.frames_to_update == 0 {
            self.frames_to_update = UPDATE_FRAMES;
            let gain = shimmer_for(count) * (1.0 + 0.4 * self.shimmer_drift.next());
            self.shimmer_gain.go_to(gain, UPDATE_FRAMES);
        }
        self.frames_to_update -= 1;

        let noise = self.shimmer_noise.next_pair();
        let gain = self.shimmer_gain.next();
        let mut left = self.shimmer[0].next(noise.0) * gain;
        let mut right = self.shimmer[1].next(noise.1) * gain;

        for (index, cricket) in self.crickets.iter_mut().enumerate() {
            if let Some(sample) = cricket.next(self.temperature) {
                // 1 for a cricket that is here, 0 for one that is not, and between for the last.
                let sample = sample * (count - index as f32).clamp(0.0, 1.0);
                left += sample * cricket.left;
                right += sample * cricket.right;
            }
        }
        (left, right)
    }
}

/// How loud the far crickets are together. More near ones means more far ones.
fn shimmer_for(count: f32) -> f32 {
    0.004 * count.min(8.0) + 0.003 * count
}

/// Dolbear's law, which fits the snowy tree cricket: how many seconds from one chirp to the
/// next. About 1.5 at 10 degrees, half a second at 20, and a third at 30.
fn seconds_per_chirp(temperature: f32) -> f32 {
    60.0 / (40.0 + 7.0 * (temperature - 10.0))
}

struct Cricket {
    random: Random,
    /// How loud it is in each ear, from where it sits.
    left: f32,
    right: f32,
    /// Its pitch at 20 degrees.
    hertz: f32,
    /// How long it takes from one chirp to the next, beside the average. Above 1 is slower.
    slowness: f32,
    /// How many pulses it usually makes in a chirp. More pulses are also shorter ones.
    usual_pulses: f32,
    /// Some hold one long, soft purr of many more pulses instead of chirping.
    is_triller: bool,
    /// How sharp its pulses are: 1 up close, and less for a far cricket.
    crispness: f32,

    /// Chirps left before it takes a rest.
    chirps_left: u32,
    /// Frames of silence before the next chirp.
    wait: u32,
    /// Frames left in this chirp. At 0 the cricket is silent.
    frames_left: u32,
    /// How loud this chirp is beside its loudest.
    chirp_loudness: f32,
    /// How far through the chirp, from 0 to 1.
    progress: f32,
    progress_step: f32,
    /// Where it is in a pulse, where a whole turn is one pulse.
    pulse_phase: u32,
    pulse_step: u32,
    /// Where it is in a cycle of its pitch.
    phase: u32,
    /// Not a whole number, because the pitch bends all the time.
    phase_step: f32,
}

impl Cricket {
    /// The first cricket is the closest, and each one after it is farther away.
    fn new(index: usize, temperature: f32, mut random: Random) -> Self {
        let nearness = 1.0 / (1.0 + 0.35 * index as f32);
        let is_triller = index % 5 == 3;
        let loudness =
            0.2 * nearness * random.between(0.7, 1.0) * if is_triller { 0.5 } else { 1.0 };
        // A turn from full left to full right keeps the loudness the same.
        let direction = (random.between(0.05, 0.95) * QUARTER_TURN as f32) as u32;
        let usual_pulses = random.between(2.5, 8.0);
        // The more pulses in its chirp, the lower it sings: field crickets above, tree
        // crickets below.
        let hertz = (5_100.0 - 280.0 * usual_pulses) * random.between(0.93, 1.07);
        Self {
            left: loudness * cosine(direction),
            right: loudness * sine(direction),
            hertz,
            slowness: random.between(0.85, 1.25),
            usual_pulses,
            is_triller,
            crispness: 0.25 + 0.75 * nearness,
            chirps_left: random.between(4.0, 40.0) as u32,
            // They do not all begin at once.
            wait: frames(seconds_per_chirp(temperature) * random.between(0.0, 4.0)),
            frames_left: 0,
            chirp_loudness: 0.0,
            progress: 0.0,
            progress_step: 0.0,
            pulse_phase: 0,
            pulse_step: 0,
            phase: 0,
            phase_step: 0.0,
            random,
        }
    }

    fn next(&mut self, temperature: f32) -> Option<f32> {
        if self.frames_left == 0 {
            if self.wait > 0 {
                self.wait -= 1;
                return None;
            }
            self.begin_chirp(temperature);
        }
        self.frames_left -= 1;
        self.progress += self.progress_step;
        self.pulse_phase = self.pulse_phase.wrapping_add(self.pulse_step);

        // Each pulse swells as the wings close, and stops short: 0 at both ends of the first
        // two thirds of its time, and silent for the rest.
        let along = (self.pulse_phase as f32 * (1.5 / TURN)).min(1.0);
        let swell = 6.75 * along * along * (1.0 - along);
        // The pitch sags a little as the wings slow down, in each pulse and in the whole chirp.
        let bend = 1.0 - 0.03 * along - 0.02 * self.progress;
        self.phase = self.phase.wrapping_add((self.phase_step * bend) as u32);

        // The whole chirp starts and ends in silence. The end of a far one hangs in the air.
        let rise = (8.0 * self.progress).min(1.0);
        let fall = ((1.0 - self.progress).max(0.0) * (2.0 + 6.0 * self.crispness)).min(1.0);
        let shape = 1.0 - self.crispness + self.crispness * swell;
        Some(self.chirp_loudness * rise * fall * fall * shape * sine(self.phase))
    }

    fn begin_chirp(&mut self, temperature: f32) {
        let beat = seconds_per_chirp(temperature) * self.slowness;
        // A usual chirp fills a tenth of the beat, and a twenty-fifth more for each pulse.
        let pulse_seconds =
            beat * (0.1 / self.usual_pulses + 0.04) * self.random.between(0.92, 1.1);
        let pulses = if self.is_triller {
            self.random.between(20.0, 140.0)
        } else {
            (self.usual_pulses + self.random.between(-0.9, 1.2)).max(2.0)
        };
        // The wings always finish a pulse, so only whole ones count.
        let seconds = pulses as u32 as f32 * pulse_seconds;

        self.frames_left = frames(seconds);
        self.progress = 0.0;
        self.progress_step = 1.0 / self.frames_left as f32;
        self.pulse_phase = 0;
        self.pulse_step = (TURN / (pulse_seconds * SAMPLE_RATE as f32)) as u32;
        self.phase = 0;
        // Warm crickets sing a little higher.
        let warmth = exp2(0.015 * (temperature - 20.0));
        let hertz = self.hertz * warmth * self.random.between(0.985, 1.015);
        self.phase_step = hertz / SAMPLE_RATE as f32 * TURN;
        self.chirp_loudness = self.random.between(0.45, 1.0);

        self.wait = frames(self.silence_after(seconds, beat));
    }

    /// How many seconds of silence follow a chirp of `chirp_seconds`. Usually the next one
    /// comes on the beat, more or less.
    fn silence_after(&mut self, chirp_seconds: f32, beat: f32) -> f32 {
        let mut silence = (beat - chirp_seconds).max(0.2 * beat) * self.random.between(0.7, 1.35);
        // About one time in eight, it skips a beat.
        if self.random.between(0.0, 1.0) < 0.12 {
            silence += beat;
        }
        silence + self.rest()
    }

    /// How many more seconds of silence it takes for a rest. Usually none.
    fn rest(&mut self) -> f32 {
        if self.chirps_left > 0 {
            self.chirps_left -= 1;
            return 0.0;
        }
        self.chirps_left = self.random.between(6.0, 50.0) as u32;
        self.random.between(1.5, 12.0)
    }
}

fn frames(seconds: f32) -> u32 {
    (seconds * SAMPLE_RATE as f32) as u32
}
