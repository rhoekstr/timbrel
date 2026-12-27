//! Brown noise: the deep, steady roar of a waterfall behind a hill.

use crate::filter::Smoother;
use crate::glide::Glide;
use crate::layer::SETTING_FRAMES;
use crate::math::exp2;
use crate::random::Random;

/// How many frames pass between updates of the color.
const UPDATE_FRAMES: u32 = 64;

/// Speakers cannot play what is lower than this, but it would use up their strength.
const LOWEST_HERTZ: f32 = 20.0;

pub(crate) struct BrownNoise {
    random: Random,
    brightness: Glide,
    frames_to_update: u32,
    /// Moves toward its new value over each update, so that a change never crackles.
    gain: Glide,
    /// One for each ear.
    ears: [Ear; 2],
}

impl BrownNoise {
    pub(crate) fn new(brightness: f32, random: Random) -> Self {
        Self {
            random,
            brightness: Glide::at(brightness),
            frames_to_update: 0,
            gain: Glide::at(gain_for(brightness)),
            ears: [Ear::new(), Ear::new()],
        }
    }

    pub(crate) fn set_brightness(&mut self, brightness: f32) {
        self.brightness.go_to(brightness, SETTING_FRAMES / UPDATE_FRAMES);
    }

    /// The next left and right sample.
    pub(crate) fn next(&mut self) -> (f32, f32) {
        if self.frames_to_update == 0 {
            self.frames_to_update = UPDATE_FRAMES;
            let brightness = self.brightness.next();
            self.gain.go_to(gain_for(brightness), UPDATE_FRAMES);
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
