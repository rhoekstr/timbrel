//! A wood fire: the flutter of the flames, a hiss from the wood, crackles in clusters, and
//! now and then a pop.
//!
//! Crackles come in clusters because one split in the wood starts others. Between clusters
//! there are only a few, and that unevenness is most of what makes it a fire.

use crate::SAMPLE_RATE;
use crate::drift::Drift;
use crate::filter::{Band, Smoother};
use crate::glide::Glide;
use crate::layer::{SETTING_UPDATES, UPDATE_FRAMES, UPDATES_PER_SECOND};
use crate::math::exp2;
use crate::pool::Pool;
use crate::random::Random;
use crate::tap::{Tap, TapShape};

/// Crackles that can sound at once. Each is over in a few thousandths of a second.
const MAX_CRACKLES: usize = 24;

pub(crate) struct Fire {
    size: Glide,
    crackle: Glide,
    random: Random,

    crackles: Pool<Tap, MAX_CRACKLES>,
    /// How far the wood is into a cluster: 1 as one starts, fading to 0.
    unrest: f32,
    /// The chance of a crackle on any one frame.
    crackle_chance: f32,
    updates_to_cluster: u32,
    updates_to_pop: u32,

    noise: Random,
    /// One for each ear.
    ears: [Ear; 2],
    frames_to_update: u32,
}

impl Fire {
    pub(crate) fn new(size: f32, crackle: f32, mut random: Random) -> Self {
        Self {
            size: Glide::at(size),
            crackle: Glide::at(crackle),
            crackles: Pool::new(),
            unrest: 0.0,
            crackle_chance: 0.0,
            updates_to_cluster: 0,
            updates_to_pop: 3 * UPDATES_PER_SECOND,
            noise: random.split(),
            ears: [Ear::new(&mut random), Ear::new(&mut random)],
            random,
            frames_to_update: 0,
        }
    }

    pub(crate) fn set_size(&mut self, size: f32) {
        self.size.go_to(size, SETTING_UPDATES);
    }

    pub(crate) fn set_crackle(&mut self, crackle: f32) {
        self.crackle.go_to(crackle, SETTING_UPDATES);
    }

    /// The next left and right sample.
    pub(crate) fn next(&mut self) -> (f32, f32) {
        if self.frames_to_update == 0 {
            self.frames_to_update = UPDATE_FRAMES;
            self.update();
        }
        self.frames_to_update -= 1;

        if self.random.between(0.0, 1.0) < self.crackle_chance && self.crackles.has_room() {
            self.crackles.add(crackle(self.random.split()));
        }
        let noise = self.noise.next_pair();
        let (mut left, mut right) = (self.ears[0].next(noise.0), self.ears[1].next(noise.1));
        self.crackles.add_to(&mut left, &mut right);
        (left, right)
    }

    fn update(&mut self) {
        let (size, crackle) = (self.size.next(), self.crackle.next());
        for ear in &mut self.ears {
            ear.update(size);
        }

        // A cluster is mostly over in a third of a second.
        self.unrest *= 1.0 - 1.0 / (0.18 * UPDATES_PER_SECOND as f32);
        self.updates_to_cluster = self.updates_to_cluster.saturating_sub(1);
        if self.updates_to_cluster == 0 {
            // From one every 2 seconds or so to three a second.
            let seconds = self.random.between(0.2, 1.8) * 1.8 * exp2(-2.5 * crackle);
            self.updates_to_cluster = (seconds * UPDATES_PER_SECOND as f32) as u32;
            // Most clusters are small.
            let size = self.random.between(0.2, 1.0);
            self.unrest = self.unrest.max(size * size);
        }
        self.updates_to_pop = self.updates_to_pop.saturating_sub(1);
        // With no crackle at all, the wood is dry and never pops.
        if self.updates_to_pop == 0 && crackle > 0.0 {
            let seconds = self.random.between(0.3, 1.7) * 14.0 * exp2(-1.8 * crackle);
            self.updates_to_pop = (seconds * UPDATES_PER_SECOND as f32) as u32;
            if self.crackles.has_room() {
                self.crackles.add(pop(self.random.split()));
            }
            self.unrest = 1.0;
        }
        let per_second = crackle * (12.0 + 25.0 * crackle + 260.0 * self.unrest * self.unrest);
        self.crackle_chance = per_second / SAMPLE_RATE as f32;
    }
}

/// A splinter of wood snapping. A few are loud, and most are faint.
fn crackle(mut random: Random) -> Tap {
    let loudness = 0.45 * 0.08 / random.between(0.08, 1.0);
    let shape = TapShape {
        hertz: 1_300.0 * exp2(random.between(0.0, 2.9)),
        ring_seconds: 0.0002 * exp2(random.between(0.0, 2.0)),
        splash: random.between(2.0, 6.0),
        splash_seconds: 0.0004 * exp2(random.between(0.0, 3.0)),
    };
    Tap::new(&shape, loudness, random.between(0.2, 0.8), random)
}

/// A pocket of steam bursting: deeper, and longer.
fn pop(mut random: Random) -> Tap {
    let loudness = random.between(0.2, 0.42);
    let shape = TapShape {
        hertz: 380.0 * exp2(random.between(0.0, 1.4)),
        ring_seconds: random.between(0.001, 0.0025),
        splash: random.between(2.0, 4.0),
        splash_seconds: random.between(0.004, 0.012),
    };
    Tap::new(&shape, loudness, random.between(0.3, 0.7), random)
}

/// What one ear hears of the flames and the hissing wood.
struct Ear {
    /// Flames lick many times a second, and the whole fire breathes over a few.
    lick: Drift,
    breath: Drift,
    /// Two in a row, so that it falls by 12 decibels an octave.
    flames: [Smoother; 2],
    /// Speakers cannot play what is lower than this.
    rumble: Smoother,
    flames_gain: Glide,
    hiss: Band,
    hiss_drift: Drift,
    hiss_gain: Glide,
}

impl Ear {
    fn new(random: &mut Random) -> Self {
        let mut drift = |seconds| Drift::new(random.split(), seconds * UPDATES_PER_SECOND as f32);
        let mut rumble = Smoother::new();
        rumble.set_cutoff(40.0);
        let mut hiss = Band::new();
        hiss.set(1_800.0, 6_500.0);
        Self {
            lick: drift(0.07),
            breath: drift(1.7),
            flames: [const { Smoother::new() }; 2],
            rumble,
            // The layer fades in, so nobody hears where these start.
            flames_gain: Glide::at(0.0),
            hiss,
            hiss_drift: drift(0.8),
            hiss_gain: Glide::at(0.0),
        }
    }

    fn update(&mut self, size: f32) {
        let heat = 1.0 + 0.45 * self.lick.next() + 0.35 * self.breath.next();
        for smoother in &mut self.flames {
            smoother.set_cutoff((130.0 + 170.0 * size) * (0.6 + 0.4 * heat));
        }
        self.flames_gain.go_to(0.5 * exp2(-1.9 * (1.0 - size)) * heat, UPDATE_FRAMES);
        let hiss = 1.0 + 0.7 * self.hiss_drift.next();
        self.hiss_gain.go_to(0.05 * exp2(-1.4 * (1.0 - size)) * hiss * heat, UPDATE_FRAMES);
    }

    fn next(&mut self, noise: f32) -> f32 {
        let [first, second] = &mut self.flames;
        let flames = second.next(first.next(noise));
        let flames = flames - self.rumble.next(flames);
        flames * self.flames_gain.next() + self.hiss.next(noise) * self.hiss_gain.next()
    }
}
