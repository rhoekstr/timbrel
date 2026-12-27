//! Surf: separate waves that roll in, break along the shore and drain away as foam, over the
//! roar of all the others farther out.
//!
//! Each wave is an event with its own size and timing. Bigger ones come in sets of two or
//! three, as they do in the sea.

use crate::drift::Drift;
use crate::filter::Band;
use crate::glide::Glide;
use crate::layer::{UPDATE_FRAMES, UPDATES_PER_SECOND, is_update_due};
use crate::math::{ease, exp2};
use crate::random::{Random, brought_together, grains};

/// Waves that can sound at once, from the one rolling in to the last of the foam.
const MAX_WAVES: usize = 4;

/// How long after a wave breaks its foam has faded out, for the biggest waves.
const FOAM_SECONDS: f32 = 20.0;

pub(crate) struct Surf {
    random: Random,
    pub(crate) size: Glide,
    waves: [Option<Wave>; MAX_WAVES],
    updates_to_wave: u32,
    heights: Heights,
    swell: Drift,
    sea_noise: Random,
    /// The sea farther out, one for each ear.
    sea: [Band<2>; 2],
    sea_gain: Glide,
    frames_to_update: u32,
}

impl Surf {
    pub(crate) fn new(size: f32, mut random: Random) -> Self {
        Self {
            size: Glide::at(size),
            waves: [const { None }; MAX_WAVES],
            updates_to_wave: 0,
            heights: Heights { waves_to_set: 3, waves_into_set: 0 },
            swell: Drift::new(random.split(), 9.0),
            sea_noise: random.split(),
            sea: [const { Band::new() }; 2],
            // The layer fades in, so nobody hears where this starts.
            sea_gain: Glide::at(0.0),
            random,
            frames_to_update: 0,
        }
    }

    /// The next left and right sample.
    pub(crate) fn next(&mut self) -> (f32, f32) {
        if is_update_due(&mut self.frames_to_update) {
            self.update();
        }

        let noise = brought_together(self.sea_noise.next_pair());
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
            band.set(45.0, 1_300.0 + 250.0 * swell);
        }
        self.sea_gain.go_to(0.27 * gain_for(size) * (1.0 + 0.25 * swell), UPDATE_FRAMES);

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
            let height = self.heights.next(&mut self.random);
            *slot = Some(Wave::new(size, height, &mut self.random));
            let seconds = self.random.between(8.0, 14.0) * slowness_for(size);
            self.updates_to_wave = (seconds * UPDATES_PER_SECOND as f32) as u32;
        }
    }
}

/// Decides how high each wave is. Four to eight usual ones come between two sets, so big
/// surf has a set about every 90 seconds, and small surf every 50.
struct Heights {
    /// Usual waves left before the next set.
    waves_to_set: u32,
    /// Waves of this set that have come so far.
    waves_into_set: u32,
}

impl Heights {
    /// The next height, beside that of the biggest wave.
    fn next(&mut self, random: &mut Random) -> f32 {
        if self.waves_to_set > 0 {
            self.waves_to_set -= 1;
            return random.between(0.35, 0.7);
        }
        self.waves_into_set += 1;
        // Half of all sets end after the second wave, and the rest after the third.
        let waves_in_set = if random.between(0.0, 1.0) < 0.5 { 2 } else { 3 };
        if self.waves_into_set >= waves_in_set {
            self.waves_into_set = 0;
            self.waves_to_set = random.between(4.0, 9.0) as u32;
        }
        random.between(0.85, 1.0)
    }
}

/// How long everything about a wave takes, beside the biggest. Small ones are quicker.
fn slowness_for(size: f32) -> f32 {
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
    /// Seconds since the start, for the biggest waves. It runs faster for small ones.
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
        // Some fall all at once, with a thump, and others spill and hiss on for longer.
        let kind = random.between(0.0, 1.0);
        Self {
            noise: random.split(),
            break_seconds: random.between(2.6, 3.8),
            clock: 0.0,
            clock_step: 1.0 / (slowness_for(size) * UPDATES_PER_SECOND as f32),
            height,
            size,
            ears: [
                WaveEar::new(run, 1.0 - side, kind, random),
                WaveEar::new(-run, 1.0 + side, kind, random),
            ],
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
        let deep = brought_together(noise);
        (self.ears[0].next(deep.0, noise.0), self.ears[1].next(deep.1, noise.1))
    }
}

/// What one ear hears of a wave.
struct WaveEar {
    /// Seconds it breaks later than at the middle of the shore.
    delay: f32,
    closeness: f32,
    /// How hard it falls, where 1 is usual.
    plunge: f32,
    /// How long its white water and foam last, where 1 is usual.
    linger: f32,
    /// White water churns, and is never even.
    churn: Drift,
    /// The deep sound of the water rolling in and falling.
    rumble: Band<2>,
    rumble_gain: Glide,
    /// The crash, and the hiss of white water after it.
    crash: Band<2>,
    crash_gain: Glide,
    /// Bubbles bursting in the foam.
    foam: Band<2>,
    foam_gain: Glide,
}

impl WaveEar {
    fn new(delay: f32, closeness: f32, kind: f32, random: &mut Random) -> Self {
        Self {
            delay,
            closeness,
            plunge: 1.3 - 0.6 * kind,
            linger: 0.7 + 0.6 * kind,
            churn: Drift::new(random.split(), 0.16),
            rumble: Band::between(35.0, 130.0),
            rumble_gain: Glide::at(0.0),
            crash: Band::new(),
            crash_gain: Glide::at(0.0),
            foam: Band::between(1_800.0, 5_000.0),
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
        self.rumble_gain
            .go_to(4.2 * rumble * self.plunge * strength * (0.3 + 0.7 * size), UPDATE_FRAMES);

        // The crash dies away fast, and the white water after it slowly.
        let crash = falling * (0.6 * exp2(-later / 0.9) + 0.4 * exp2(-later / (2.4 * self.linger)));
        // Bright as it falls, and duller as it runs up the sand.
        let highest = (1_000.0 + 2_600.0 * falling * exp2(-later / 2.0)) * exp2(0.3 - 0.3 * size);
        self.crash.set(180.0, highest);
        self.crash_gain.go_to(1.3 * crash * churn * self.plunge * strength, UPDATE_FRAMES);

        let foam = spreading * exp2(-later / (2.5 * self.linger));
        self.foam_gain.go_to(1.8 * foam * strength * (0.4 + 0.6 * size), UPDATE_FRAMES);
    }

    fn next(&mut self, deep: f32, noise: f32) -> f32 {
        // Bubbles burst one at a time.
        self.rumble.next(deep) * self.rumble_gain.next()
            + self.crash.next(noise) * self.crash_gain.next()
            + self.foam.next(grains(noise)) * self.foam_gain.next()
    }
}

#[cfg(test)]
mod tests {
    use super::{Heights, MAX_WAVES, Surf};
    use crate::layer::UPDATES_PER_SECOND;
    use crate::random::Random;

    #[test]
    fn big_waves_come_in_sets_of_two_or_three() {
        let mut random = Random::new(7);
        let mut heights = Heights { waves_to_set: 3, waves_into_set: 0 };
        let mut sets = [0; 4];
        for _ in 0..1_000 {
            let mut usual = 1;
            while heights.next(&mut random) < 0.8 {
                usual += 1;
            }
            let mut big = 1;
            while heights.next(&mut random) > 0.8 {
                big += 1;
            }
            // Each loop also takes the first wave of the next row.
            assert!((4..=8).contains(&usual), "{usual}");
            sets[big] += 1;
        }
        assert_eq!(sets[..2], [0, 0]);
        assert!(sets[2] > 400 && sets[3] > 400);
    }

    #[test]
    fn a_wave_with_no_room_waits_until_one_is_over() {
        let mut surf = Surf::new(1.0, Random::new(7));
        for _ in 0..=MAX_WAVES {
            surf.updates_to_wave = 0;
            surf.update();
        }
        assert!(surf.waves.iter().all(Option::is_some));
        // The longest wave there is lasts 23.8 seconds, so by now all of these are new.
        for _ in 0..25 * UPDATES_PER_SECOND {
            surf.update();
        }
        assert!(surf.waves.iter().flatten().count() > 0);
        assert!(surf.waves.iter().flatten().all(|wave| wave.clock < 24.0));
    }
}
