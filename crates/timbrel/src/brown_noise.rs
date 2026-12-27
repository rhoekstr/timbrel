//! Brown noise: the deep roar of a waterfall behind a hill, or of waves if it swells.

use crate::SAMPLE_RATE;
use crate::filter::Smoother;
use crate::glide::Glide;
use crate::layer::SETTING_FRAMES;
use crate::math::exp2;
use crate::random::Random;

/// How many frames pass between updates of the color.
const UPDATE_FRAMES: u32 = 64;

/// How long a setting takes to reach a new value.
const SETTING_UPDATES: u32 = SETTING_FRAMES / UPDATE_FRAMES;

/// Speakers cannot play what is lower than this, but it would use up their strength.
const LOWEST_HERTZ: f32 = 20.0;

pub(crate) struct BrownNoise {
    random: Random,
    brightness: Glide,
    swell: Glide,
    waves: Waves,
    frames_to_update: u32,
    /// Moves toward its new value over each update, so that a change never crackles.
    gain: Glide,
    /// One for each ear.
    ears: [Ear; 2],
}

impl BrownNoise {
    pub(crate) fn new(brightness: f32, swell: f32, mut random: Random) -> Self {
        Self {
            waves: Waves::new(random.split()),
            random,
            brightness: Glide::at(brightness),
            swell: Glide::at(swell),
            frames_to_update: 0,
            // A layer fades in, so nobody hears where this starts.
            gain: Glide::at(0.0),
            ears: [Ear::new(), Ear::new()],
        }
    }

    pub(crate) fn set_brightness(&mut self, brightness: f32) {
        self.brightness.go_to(brightness, SETTING_UPDATES);
    }

    pub(crate) fn set_swell(&mut self, swell: f32) {
        self.swell.go_to(swell, SETTING_UPDATES);
    }

    /// The next left and right sample.
    pub(crate) fn next(&mut self) -> (f32, f32) {
        if self.frames_to_update == 0 {
            self.frames_to_update = UPDATE_FRAMES;
            // About 0 at the height of a wave, and up to 1 between two of them.
            let trough = self.swell.next() * (1.0 - self.waves.next());
            // Between waves it is quieter, and duller too.
            let brightness = self.brightness.next() - 0.35 * trough;
            self.gain.go_to(gain_for(brightness) * exp2(-3.0 * trough), UPDATE_FRAMES);
            for ear in &mut self.ears {
                ear.roar.set_cutoff(corner_for(brightness));
            }
        }
        self.frames_to_update -= 1;

        let (left, right) = self.random.next_pair();
        let gain = self.gain.next();
        (self.ears[0].next(left) * gain, self.ears[1].next(right) * gain)
    }
}

/// The height of the sea: each wave rises quickly and draws back slowly, and no two have the
/// same height or length.
struct Waves {
    random: Random,
    /// How far through this wave, from 0 to 1.
    progress: f32,
    progress_step: f32,
    height: f32,
}

impl Waves {
    fn new(random: Random) -> Self {
        Self { random, progress: 1.0, progress_step: 0.0, height: 0.0 }
    }

    /// The next height, from 0 to about 1.
    fn next(&mut self) -> f32 {
        /// The part of a wave's time that it spends rising.
        const RISE: f32 = 0.38;

        if self.progress >= 1.0 {
            let seconds = self.random.between(7.0, 13.0);
            self.progress = 0.0;
            self.progress_step = UPDATE_FRAMES as f32 / (seconds * SAMPLE_RATE as f32);
            self.height = self.random.between(0.75, 1.1);
        }
        self.progress += self.progress_step;
        let along = if self.progress < RISE {
            self.progress / RISE
        } else {
            ((1.0 - self.progress) / (1.0 - RISE)).max(0.0)
        };
        // Starts, crests and ends gently.
        self.height * along * along * (3.0 - 2.0 * along)
    }
}

struct Ear {
    roar: Smoother,
    rumble: Smoother,
}

impl Ear {
    fn new() -> Self {
        let mut rumble = Smoother::new();
        rumble.set_cutoff(LOWEST_HERTZ);
        Self { roar: Smoother::new(), rumble }
    }

    fn next(&mut self, noise: f32) -> f32 {
        let roar = self.roar.next(noise);
        roar - self.rumble.next(roar)
    }
}

/// Above this pitch the noise falls by half for every octave, which is what makes it brown.
/// Below it, all pitches are equally strong. From 30 Hz, all brown, to 960.
fn corner_for(brightness: f32) -> f32 {
    30.0 * exp2(5.0 * brightness)
}

/// A higher corner lets more through, so it needs less gain to sound as loud.
fn gain_for(brightness: f32) -> f32 {
    5.6 * exp2(-3.4 * brightness)
}
