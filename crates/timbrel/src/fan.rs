//! A fan: rushing air, chopped by the blades, over the hum of the blades and the motor.
//!
//! Everything follows the speed that the blades really turn at. They are heavy, so they take
//! a few seconds to reach a new speed, and they never hold one exactly.

use crate::SAMPLE_RATE;
use crate::drift::Drift;
use crate::filter::Band;
use crate::glide::Glide;
use crate::layer::{UPDATE_FRAMES, UPDATES_PER_SECOND, is_update_due};
use crate::math::{TURN, exp2, sine};
use crate::random::Random;

const BLADES: u32 = 5;

pub(crate) struct Fan {
    /// What it is set to.
    pub(crate) speed: Glide,
    /// What the blades have reached.
    turning: f32,
    wander: Drift,

    /// How far round the blades are. The full range of `u32` is one turn.
    turn: u32,
    turn_step: u32,
    /// The motor hums at twice the 60 Hz of the power, whatever the speed.
    motor: u32,
    hum_gain: Glide,

    noise: Random,
    /// One for each ear.
    ears: [Ear; 2],
    air_gain: Glide,
    frames_to_update: u32,
}

/// What one ear hears of the air.
struct Ear {
    rush: Band<2>,
    hiss: Band<2>,
}

impl Fan {
    pub(crate) fn new(speed: f32, mut random: Random) -> Self {
        Self {
            speed: Glide::at(speed),
            // It is already running when it fades in.
            turning: speed,
            wander: Drift::new(random.split(), 2.5),
            turn: 0,
            turn_step: 0,
            motor: 0,
            hum_gain: Glide::at(0.0),
            noise: random.split(),
            ears: [const { Ear { rush: Band::new(), hiss: Band::new() } }; 2],
            air_gain: Glide::at(0.0),
            frames_to_update: 0,
        }
    }

    /// The next left and right sample.
    pub(crate) fn next(&mut self) -> (f32, f32) {
        /// 120 Hz.
        const MOTOR_STEP: u32 = (120.0 * TURN / SAMPLE_RATE as f32) as u32;

        if is_update_due(&mut self.frames_to_update) {
            self.update();
        }

        self.turn = self.turn.wrapping_add(self.turn_step);
        self.motor = self.motor.wrapping_add(MOTOR_STEP);
        let blades = self.turn.wrapping_mul(BLADES);
        // Each blade that goes by pushes some air. One is a little bent, so each turn has a
        // slower throb in it too.
        let pass = sine(blades);
        let throb = sine(self.turn);
        let hum = pass
            + 0.45 * sine(blades.wrapping_mul(2))
            + 0.2 * sine(blades.wrapping_mul(3))
            + 0.25 * throb * pass
            + 0.3 * sine(self.motor)
            + 0.12 * sine(self.motor.wrapping_mul(2));
        let hum = hum * self.hum_gain.next();

        let noise = self.noise.next_pair();
        let gain = self.air_gain.next();
        // It is one thing in one place, so both ears hear mostly the same.
        let (shared, own) = (noise.0, 0.45 * noise.1);
        // The blades pass one side and then the other, so the chop is opposite in each ear.
        let chop = 0.13 * pass + 0.06 * throb;
        let left = self.ears[0].next(shared + own) * gain * (1.0 + chop);
        let right = self.ears[1].next(shared - own) * gain * (1.0 - chop);
        (left + hum, right + hum)
    }

    fn update(&mut self) {
        // Heavy blades. About two thirds of a change is over in a second.
        self.turning += (self.speed.next() - self.turning) * (1.0 / UPDATES_PER_SECOND as f32);
        let speed = self.turning + 0.012 * self.wander.next();
        // From 9 turns a second to 20, so 45 to 100 blades a second.
        let turns_per_second = 9.0 + 11.0 * speed;
        self.turn_step = (turns_per_second * (TURN / SAMPLE_RATE as f32)) as u32;
        self.hum_gain.go_to(0.032 * exp2(1.1 * speed - 1.1), UPDATE_FRAMES);
        self.air_gain.go_to(0.9 * exp2(1.7 * speed - 1.7), UPDATE_FRAMES);
        for ear in &mut self.ears {
            // Faster air is brighter.
            ear.rush.set(90.0, 380.0 + 420.0 * speed);
            // Kept low: a real fan has little above 3,000 Hz, and more sounds like static.
            ear.hiss.set(500.0, 1_400.0 + 1_200.0 * speed);
        }
    }
}

impl Ear {
    fn next(&mut self, noise: f32) -> f32 {
        self.rush.next(noise) + 0.24 * self.hiss.next(noise)
    }
}
