//! Rain in three depths: a far wash of drops too many to count, a patter of drops
//! that blur together in the middle, and close ones heard one by one.
//!
//! Up to medium rain, the wash and the close drops are enough. If harder rain only added
//! more of both, it would turn into static. So the wash grows duller, as if farther off,
//! the patter fills the middle, and the close drops land harder as well as more often.

use crate::SAMPLE_RATE;
use crate::drift::Drift;
use crate::filter::{Resonator, Smoother};
use crate::glide::Glide;
use crate::layer::SETTING_FRAMES;
use crate::math::{QUARTER_TURN, cosine, exp2, sine};
use crate::random::Random;

/// How many frames pass between updates of the slow parts.
const UPDATE_FRAMES: u32 = 64;
const UPDATES_PER_SECOND: u32 = SAMPLE_RATE / UPDATE_FRAMES;

/// How long a setting takes to reach a new value.
const SETTING_UPDATES: u32 = SETTING_FRAMES / UPDATE_FRAMES;

/// Drops that can sound at once. A downpour averages about 11, and reached 37 in 60 hours.
const MAX_DROPS: usize = 48;

pub(crate) struct Rain {
    intensity: Glide,
    distance: Glide,
    /// Changes over a minute or so.
    shower: Drift,
    /// Changes over a quarter of an hour or so.
    weather: Drift,
    frames_to_update: u32,

    wash: [Wash; 2],
    wash_gain: f32,
    wash_noise: Random,

    /// One for each ear.
    patter: [Patter; 2],
    patter_gain: f32,

    /// The first `drop_count` are sounding.
    drops: [Raindrop; MAX_DROPS],
    drop_count: usize,
    drop_gain: f32,
    /// The chance that a drop lands on any one frame.
    drop_chance: f32,
    drop_timing: Random,
    /// Every drop gets a generator of its own from this one.
    drop_seeds: Random,
}

impl Rain {
    pub(crate) fn new(intensity: f32, distance: f32, mut random: Random) -> Self {
        let updates_per_minute = UPDATES_PER_SECOND as f32 * 60.0;
        Self {
            intensity: Glide::at(intensity),
            distance: Glide::at(distance),
            shower: Drift::new(random.split(), updates_per_minute),
            weather: Drift::new(random.split(), updates_per_minute * 15.0),
            frames_to_update: 0,
            wash: [const { Wash::new() }; 2],
            wash_gain: 0.0,
            wash_noise: random.split(),
            drops: [const { Raindrop::silent() }; MAX_DROPS],
            drop_count: 0,
            drop_gain: 0.0,
            drop_chance: 0.0,
            drop_timing: random.split(),
            drop_seeds: random.split(),
            // Split last, so that the wash and the drops keep the random numbers they had.
            patter: [Patter::new(random.split()), Patter::new(random.split())],
            patter_gain: 0.0,
        }
    }

    pub(crate) fn set_intensity(&mut self, intensity: f32) {
        self.intensity.go_to(intensity, SETTING_UPDATES);
    }

    pub(crate) fn set_distance(&mut self, distance: f32) {
        self.distance.go_to(distance, SETTING_UPDATES);
    }

    /// The next left and right sample.
    pub(crate) fn next(&mut self) -> (f32, f32) {
        if self.frames_to_update == 0 {
            self.frames_to_update = UPDATE_FRAMES;
            self.update();
        }
        self.frames_to_update -= 1;

        if self.drop_timing.between(0.0, 1.0) < self.drop_chance {
            self.land_a_drop();
        }

        let noise = self.wash_noise.next_pair();
        let mut left = self.wash[0].next(noise.0) * self.wash_gain;
        let mut right = self.wash[1].next(noise.1) * self.wash_gain;
        if self.patter_gain > 0.0 {
            left += self.patter[0].next() * self.patter_gain;
            right += self.patter[1].next() * self.patter_gain;
        }
        let mut index = 0;
        while index < self.drop_count {
            let drop = &mut self.drops[index];
            let sample = drop.next();
            left += sample * drop.left;
            right += sample * drop.right;
            if drop.frames_left == 0 {
                self.drop_count -= 1;
                self.drops.swap(index, self.drop_count);
            } else {
                index += 1;
            }
        }
        (left, right)
    }

    /// Works out everything that follows from the settings and the slow changes.
    fn update(&mut self) {
        let wander = 0.08 * self.shower.next() + 0.08 * self.weather.next();
        let intensity = (self.intensity.next() + wander).clamp(0.0, 1.0);
        let distance = self.distance.next();
        let nearness = 1.0 - distance;
        // From 0 in medium rain to 1 in a downpour, starting gently.
        let excess = (2.0 * intensity - 1.0).max(0.0);
        let heaviness = excess * excess;

        // Every number here and in the layers below was tuned by measuring, and people
        // judge it by ear. Adding 1 inside `exp2` doubles the result, or adds 6 dB.
        // From 25 drops a second in a drizzle to 650 in a downpour:
        let drops_per_second = 25.0 * exp2(6.0 * intensity - 1.3 * heaviness);
        self.drop_chance = drops_per_second / SAMPLE_RATE as f32;
        // Together these three keep a full downpour under the ceiling, but only just. In
        // 240 hours of sound, three moments went past it, each for a sample or two.
        // The limiter that comes with the mixer will catch those.
        self.drop_gain = 0.28 * nearness * nearness * (1.0 + 0.4 * heaviness);
        self.patter_gain = 0.2 * nearness * heaviness;
        self.wash_gain = 0.44 * exp2(3.6 * intensity - 3.6 - 0.8 * distance - 0.2 * heaviness);
        // The harder it rains, the farther off the wash seems.
        let dullness = distance + 0.6 * nearness * heaviness;
        for wash in &mut self.wash {
            wash.set_color(intensity, dullness);
        }
    }

    fn land_a_drop(&mut self) {
        let random = self.drop_seeds.split();
        // Rain far away has no gain left for single drops, and when too many are
        // sounding, one more would not be heard.
        if self.drop_gain > 0.0 && self.drop_count < MAX_DROPS {
            self.drops[self.drop_count] = Raindrop::new(random, self.drop_gain);
            self.drop_count += 1;
        }
    }
}

/// One ear's share of all the drops that are too far to pick out.
struct Wash {
    rumble: Smoother,
    body: Smoother,
    hiss: Smoother,
}

impl Wash {
    const fn new() -> Self {
        Self { rumble: Smoother::new(), body: Smoother::new(), hiss: Smoother::new() }
    }

    fn set_color(&mut self, intensity: f32, dullness: f32) {
        // Heavier rain sounds deeper. Air and leaves dull rain that is far away.
        self.rumble.set_cutoff(400.0 - 250.0 * intensity);
        self.body.set_cutoff(1_200.0 * exp2(-dullness));
        self.hiss.set_cutoff(8_000.0 * exp2(-3.0 * dullness));
    }

    fn next(&mut self, noise: f32) -> f32 {
        let hiss = self.hiss.next(noise);
        let sum = 0.35 * hiss + self.body.next(hiss);
        // Taking the lows away leaves the rest.
        sum - self.rumble.next(sum)
    }
}

/// One ear's share of the drops in the middle: tiny bursts of noise at random moments,
/// most of them faint. As uneven as real drops, and far cheaper than making each one.
struct Patter {
    random: Random,
    burst: f32,
    hiss: Smoother,
    rumble: Smoother,
}

impl Patter {
    fn new(random: Random) -> Self {
        let [mut hiss, mut rumble] = [Smoother::new(), Smoother::new()];
        hiss.set_cutoff(6_000.0);
        rumble.set_cutoff(1_200.0);
        Self { random, burst: 0.0, hiss, rumble }
    }

    fn next(&mut self) -> f32 {
        /// The chance of a burst on any one frame, for 500 a second.
        const CHANCE: f32 = 500.0 / SAMPLE_RATE as f32;

        let (noise, luck) = self.random.next_pair();
        // A burst is gone in a few thousandths of a second.
        self.burst *= 0.985;
        let luck = luck.abs();
        if luck < CHANCE {
            // Evenly spread from 0 up to 1. A few land close, and most farther off.
            let away = luck / CHANCE;
            self.burst += 0.1 / (0.1 + away);
        }
        let hiss = self.hiss.next(noise * self.burst);
        hiss - self.rumble.next(hiss)
    }
}

/// One drop landing: a tap that rings briefly, and a tiny splash.
struct Raindrop {
    frames_left: u32,
    left: f32,
    right: f32,
    surface: Resonator,
    splash: f32,
    splash_fade: f32,
    splash_noise: Random,
}

impl Raindrop {
    const fn silent() -> Self {
        Self {
            frames_left: 0,
            left: 0.0,
            right: 0.0,
            surface: Resonator::silent(),
            splash: 0.0,
            splash_fade: 0.0,
            splash_noise: Random::new(0),
        }
    }

    fn new(mut random: Random, gain: f32) -> Self {
        // Rain falls evenly on the ground, so few drops are close and most are far.
        // The larger of two even numbers is spread just like distance in a circle.
        let away = random.between(0.0, 1.0).max(random.between(0.0, 1.0));
        let loudness = gain * (0.2 / away.max(0.2));
        // A turn from full left to full right keeps the loudness the same.
        let direction = (random.between(0.0, 1.0) * QUARTER_TURN as f32) as u32;

        let hertz = 600.0 * exp2(random.between(0.0, 3.5));
        // Most drops only tick. A few ring for several cycles, like a bubble in a puddle.
        let luck = random.between(0.0, 1.0);
        let ring_seconds = 0.4 * exp2(4.0 * luck * luck * luck) / hertz;
        let splash_seconds = 0.001 * exp2(random.between(0.0, 3.0));
        let splash = random.between(0.0, 2.2);

        let mut surface = Resonator::new(hertz, ring_seconds);
        surface.strike();
        Self {
            // After four fades about a fiftieth is left, well under the wash.
            frames_left: (4.0 * (ring_seconds + splash_seconds) * SAMPLE_RATE as f32) as u32,
            left: loudness * cosine(direction),
            right: loudness * sine(direction),
            surface,
            splash,
            splash_fade: exp2(-core::f32::consts::LOG2_E / (splash_seconds * SAMPLE_RATE as f32)),
            splash_noise: random,
        }
    }

    fn next(&mut self) -> f32 {
        self.frames_left -= 1;
        self.splash *= self.splash_fade;
        self.surface.next(self.splash * self.splash_noise.next_pair().0)
    }
}

#[cfg(test)]
mod tests {
    use super::{MAX_DROPS, Rain};
    use crate::random::Random;

    #[test]
    fn one_drop_too_many_is_left_out() {
        let mut rain = Rain::new(1.0, 0.0, Random::new(7));
        rain.update();
        for _ in 0..=MAX_DROPS {
            rain.land_a_drop();
        }
        assert_eq!(rain.drop_count, MAX_DROPS);
    }

    #[test]
    fn a_downpour_has_room_for_every_drop() {
        let mut rain = Rain::new(1.0, 0.0, Random::new(7));
        for _ in 0..480_000 {
            rain.next();
            assert!(rain.drop_count < MAX_DROPS);
        }
    }

    #[test]
    fn rain_far_away_has_no_single_drops() {
        let mut rain = Rain::new(1.0, 1.0, Random::new(7));
        for _ in 0..48_000 {
            rain.next();
            assert_eq!(rain.drop_count, 0);
        }
    }

    #[test]
    fn only_hard_rain_close_by_has_a_patter() {
        for (intensity, distance, expected) in
            [(0.0, 0.0, false), (0.4, 0.0, false), (1.0, 0.0, true), (1.0, 1.0, false)]
        {
            let mut rain = Rain::new(intensity, distance, Random::new(7));
            rain.update();
            assert_eq!(rain.patter_gain > 0.0, expected, "{intensity} {distance}");
        }
    }

    #[test]
    fn the_patter_is_separate_bursts_and_each_ear_has_its_own() {
        let [mut left, mut right] = Rain::new(1.0, 0.0, Random::new(7)).patter;
        let heard = [(); 48_000].map(|()| (left.next(), right.next()));
        assert!(heard.iter().any(|(left, right)| left != right));
        let power = heard.iter().map(|(left, _)| left * left).sum::<f32>() / 48_000.0;
        let peak = heard.iter().fold(0.0_f32, |peak, (left, _)| peak.max(left.abs()));
        // Steady noise gives about 9, and that is static.
        assert!(peak * peak > 40.0 * power);
    }
}
