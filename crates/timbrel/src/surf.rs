//! Surf: separate waves that roll in, break along the shore and drain away as foam, over the
//! roar of all the others farther out.
//!
//! Each wave is an event with its own size and timing. Bigger ones come in sets of two or
//! three, as they do in the sea.

use crate::drift::Drift;
use crate::filter::Band;
use crate::glide::Glide;
use crate::layer::{SETTING_UPDATES, UPDATE_FRAMES, UPDATES_PER_SECOND};
use crate::math::exp2;
use crate::random::Random;

/// Waves that can sound at once, from the one rolling in to the last of the foam.
const MAX_WAVES: usize = 4;

/// How long after a wave breaks its foam is too faint to hear, for the biggest waves.
const FOAM_SECONDS: f32 = 15.0;

pub(crate) struct Surf {
    random: Random,
    size: Glide,
    waves: [Option<Wave>; MAX_WAVES],
    updates_to_wave: u32,
    /// Waves until the next set, or while one comes in, waves left in it as a minus.
    waves_to_set: i32,
    swell: Drift,
    sea_noise: Random,
    /// The sea farther out, one for each ear.
    sea: [Band; 2],
    sea_gain: Glide,
    frames_to_update: u32,
}

impl Surf {
    pub(crate) fn new(size: f32, mut random: Random) -> Self {
        Self {
            size: Glide::at(size),
            waves: [const { None }; MAX_WAVES],
            updates_to_wave: 0,
            waves_to_set: 3,
            swell: Drift::new(random.split(), 9.0 * UPDATES_PER_SECOND as f32),
            sea_noise: random.split(),
            sea: [const { Band::new() }; 2],
            // The layer fades in, so nobody hears where this starts.
            sea_gain: Glide::at(0.0),
            random,
            frames_to_update: 0,
        }
    }

    pub(crate) fn set_size(&mut self, size: f32) {
        self.size.go_to(size, SETTING_UPDATES);
    }

    /// The next left and right sample.
    pub(crate) fn next(&mut self) -> (f32, f32) {
        if self.frames_to_update == 0 {
            self.frames_to_update = UPDATE_FRAMES;
            self.update();
        }
        self.frames_to_update -= 1;

        let noise = self.sea_noise.next_pair();
        let gain = self.sea_gain.next();
        let mut left = self.sea[0].next(noise.0) * gain;
        let mut right = self.sea[1].next(noise.1) * gain;
        for wave in self.waves.iter_mut().flatten() {
            let sample = wave.next();
            left += sample.0;
            right += sample.1;
        }
        (left, right)
    }

    fn update(&mut self) {
        let size = self.size.next();
        let swell = self.swell.next();
        for band in &mut self.sea {
            band.set(45.0, 260.0 + 60.0 * swell);
        }
        self.sea_gain.go_to(0.42 * gain_for(size) * (1.0 + 0.25 * swell), UPDATE_FRAMES);

        for slot in &mut self.waves {
            if let Some(wave) = slot {
                wave.update();
                if wave.is_over() {
                    *slot = None;
                }
            }
        }
        self.updates_to_wave = self.updates_to_wave.saturating_sub(1);
        if self.updates_to_wave == 0
            && let Some(slot) = self.waves.iter_mut().find(|slot| slot.is_none())
        {
            let height = next_height(&mut self.waves_to_set, &mut self.random);
            *slot = Some(Wave::new(size, height, &mut self.random));
            let seconds = self.random.between(8.0, 14.0) * pace_for(size);
            self.updates_to_wave = (seconds * UPDATES_PER_SECOND as f32) as u32;
        }
    }
}

/// How high the next wave is beside the biggest. Sets come after every four to eight waves.
fn next_height(waves_to_set: &mut i32, random: &mut Random) -> f32 {
    *waves_to_set -= 1;
    if *waves_to_set >= 0 {
        return random.between(0.35, 0.7);
    }
    let waves_in_set = if random.between(0.0, 1.0) < 0.5 { -2 } else { -3 };
    if *waves_to_set <= waves_in_set {
        *waves_to_set = random.between(4.0, 9.0) as i32;
    }
    random.between(0.85, 1.0)
}

/// Everything about a small wave is quicker. The biggest have a pace of 1.
fn pace_for(size: f32) -> f32 {
    0.55 + 0.45 * size
}

fn gain_for(size: f32) -> f32 {
    exp2(2.2 * (size - 1.0))
}

/// One wave, from the first rumble until the foam has drained away.
struct Wave {
    noise: Random,
    /// Seconds from the start until it breaks, at the middle of the shore.
    break_seconds: f32,
    /// Seconds since the start, at the pace of the biggest waves.
    clock: f32,
    clock_step: f32,
    height: f32,
    size: f32,
    ears: [WaveEar; 2],
}

impl Wave {
    fn new(size: f32, height: f32, random: &mut Random) -> Self {
        // It breaks along the shore from one side to the other.
        let run = random.between(-0.7, 0.7);
        // And a little closer to one ear.
        let side = random.between(-0.25, 0.25);
        Self {
            noise: random.split(),
            break_seconds: random.between(2.6, 3.8),
            clock: 0.0,
            clock_step: 1.0 / (pace_for(size) * UPDATES_PER_SECOND as f32),
            height,
            size,
            ears: [WaveEar::new(run, 1.0 - side, random), WaveEar::new(-run, 1.0 + side, random)],
        }
    }

    fn is_over(&self) -> bool {
        self.clock > self.break_seconds + FOAM_SECONDS
    }

    fn update(&mut self) {
        self.clock += self.clock_step;
        let strength = self.height * gain_for(self.size);
        for ear in &mut self.ears {
            // Below 0 it is still rolling in.
            let since_break = self.clock - self.break_seconds - ear.delay;
            ear.update(since_break, self.break_seconds, strength, self.size);
        }
    }

    fn next(&mut self) -> (f32, f32) {
        let noise = self.noise.next_pair();
        (self.ears[0].next(noise.0), self.ears[1].next(noise.1))
    }
}

/// What one ear hears of a wave.
struct WaveEar {
    /// Seconds it breaks later than at the middle of the shore.
    delay: f32,
    closeness: f32,
    /// White water churns, and is never even.
    churn: Drift,
    /// The deep sound of the water rolling in and falling.
    rumble: Band,
    rumble_gain: Glide,
    /// The crash, and the hiss of white water after it.
    crash: Band,
    crash_gain: Glide,
    /// Bubbles bursting in the foam.
    foam: Band,
    foam_gain: Glide,
}

impl WaveEar {
    fn new(delay: f32, closeness: f32, random: &mut Random) -> Self {
        let [mut rumble, mut foam] = [const { Band::new() }; 2];
        rumble.set(35.0, 130.0);
        foam.set(2_600.0, 9_000.0);
        Self {
            delay,
            closeness,
            churn: Drift::new(random.split(), 0.16 * UPDATES_PER_SECOND as f32),
            rumble,
            rumble_gain: Glide::at(0.0),
            crash: Band::new(),
            crash_gain: Glide::at(0.0),
            foam,
            foam_gain: Glide::at(0.0),
        }
    }

    fn update(&mut self, since_break: f32, break_seconds: f32, strength: f32, size: f32) {
        let strength = strength * self.closeness;
        // The lip falls within a second. The foam takes two to spread.
        let falling = ease(since_break + 0.5);
        let spreading = ease(since_break / 2.0);
        let churn = 1.0 + 0.3 * self.churn.next();
        let later = since_break.max(0.0);

        let rolling_in = (1.0 + since_break / break_seconds).clamp(0.0, 1.0);
        let rumble = rolling_in * rolling_in * rolling_in * exp2(-later / 1.4);
        self.rumble_gain.go_to(4.2 * rumble * strength * (0.3 + 0.7 * size), UPDATE_FRAMES);

        // The crash dies away fast, and the white water after it slowly.
        let crash = falling * (0.6 * exp2(-later / 0.9) + 0.4 * exp2(-later / 2.4));
        // Bright as it falls, and duller as it runs up the sand.
        let highest = (1_100.0 + 3_400.0 * falling * exp2(-later / 2.0)) * exp2(0.3 - 0.3 * size);
        self.crash.set(180.0, highest);
        self.crash_gain.go_to(0.85 * crash * churn * strength, UPDATE_FRAMES);

        let foam = spreading * exp2(-later / 2.5);
        self.foam_gain.go_to(0.5 * foam * strength * (0.4 + 0.6 * size), UPDATE_FRAMES);
    }

    fn next(&mut self, noise: f32) -> f32 {
        // Bubbles burst one at a time. The cube turns smooth noise into something more grainy.
        self.rumble.next(noise) * self.rumble_gain.next()
            + self.crash.next(noise) * self.crash_gain.next()
            + self.foam.next(noise * noise * noise) * self.foam_gain.next()
    }
}

/// From 0 to 1 as `along` goes from 0 to 1, starting and ending gently.
fn ease(along: f32) -> f32 {
    let along = along.clamp(0.0, 1.0);
    along * along * (3.0 - 2.0 * along)
}
