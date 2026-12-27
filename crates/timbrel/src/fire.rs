//! A wood fire: the flutter of the flames, a hiss from the wood, crackles in clusters, and
//! now and then a pop.
//!
//! Crackles come in clusters because one split in the wood starts others. Between clusters
//! there are only a few, and that unevenness is most of what makes it a fire.

use crate::SAMPLE_RATE;
use crate::drift::Drift;
use crate::filter::{Band, Smoother};
use crate::glide::Glide;
use crate::layer::{UPDATE_FRAMES, UPDATES_PER_SECOND, is_update_due};
use crate::math::exp2;
use crate::pool::Pool;
use crate::random::{Random, brought_together};
use crate::tap::{Tap, TapShape};

/// Crackles and pops that can sound at once. A crackle lasts 2 to 16 thousandths of a second,
/// and a pop 20 to 58. The most in 20 minutes at full crackle was 11.
const MAX_CRACKLES: usize = 24;

pub(crate) struct Fire {
    pub(crate) size: Glide,
    pub(crate) crackle: Glide,
    random: Random,

    crackles: Pool<Tap, MAX_CRACKLES>,
    /// How far the wood is into a cluster: 1 as one starts, fading to 0.
    unrest: f32,
    /// The chance of a crackle on any one frame.
    crackle_chance: f32,
    updates_to_cluster: u32,
    updates_to_pop: u32,

    /// Flames lick many times a second, and the whole fire breathes over a few. It is one
    /// fire, so both ears hear this alike.
    lick: Drift,
    breath: Drift,
    noise: Random,
    /// One for each ear.
    ears: [Ear; 2],
    frames_to_update: u32,
}

impl Fire {
    pub(crate) fn new(size: f32, crackle: f32, mut random: Random) -> Self {
        let mut drift = |seconds| Drift::new(random.split(), seconds);
        let (lick, breath) = (drift(0.07), drift(1.7));
        Self {
            size: Glide::at(size),
            crackle: Glide::at(crackle),
            crackles: Pool::new(),
            unrest: 0.0,
            crackle_chance: 0.0,
            updates_to_cluster: 0,
            updates_to_pop: 3 * UPDATES_PER_SECOND,
            lick,
            breath,
            noise: random.split(),
            ears: [Ear::new(&mut random), Ear::new(&mut random)],
            random,
            frames_to_update: 0,
        }
    }

    /// The next left and right sample.
    pub(crate) fn next(&mut self) -> (f32, f32) {
        if is_update_due(&mut self.frames_to_update) {
            self.update();
        }

        if self.random.between(0.0, 1.0) < self.crackle_chance {
            self.crackles.add(|| snap(self.random.split()));
        }
        let noise = self.noise.next_pair();
        let deep = brought_together(noise);
        let mut left = self.ears[0].next(deep.0, noise.0);
        let mut right = self.ears[1].next(deep.1, noise.1);
        self.crackles.add_to(&mut left, &mut right);
        (left, right)
    }

    fn update(&mut self) {
        let (size, crackle) = (self.size.next(), self.crackle.next());
        let heat = 1.0 + 0.45 * self.lick.next() + 0.35 * self.breath.next();
        for ear in &mut self.ears {
            ear.update(size, heat);
        }

        // A cluster is mostly over in a third of a second.
        self.unrest *= 1.0 - 1.0 / (0.18 * UPDATES_PER_SECOND as f32);
        self.updates_to_cluster = self.updates_to_cluster.saturating_sub(1);
        if self.updates_to_cluster == 0 {
            // From one every 2 seconds or so to three a second.
            let seconds = self.random.between(0.2, 1.8) * 1.8 * exp2(-2.5 * crackle);
            self.updates_to_cluster = (seconds * UPDATES_PER_SECOND as f32) as u32;
            // Most clusters are small.
            let strength = self.random.between(0.2, 1.0);
            self.unrest = self.unrest.max(strength * strength);
        }
        // With no crackle at all, the wood is dry and never pops. The wait stops too, or a
        // pop would be due the moment the crackle comes back.
        if crackle > 0.0 {
            self.updates_to_pop = self.updates_to_pop.saturating_sub(1);
        }
        if self.updates_to_pop == 0 {
            // From one every 14 seconds or so to one every 4.
            let seconds = self.random.between(0.3, 1.7) * 14.0 * exp2(-1.8 * crackle);
            self.updates_to_pop = (seconds * UPDATES_PER_SECOND as f32) as u32;
            self.crackles.add(|| pop(self.random.split()));
            self.unrest = 1.0;
        }
        // From a few between clusters to hundreds as a big one starts.
        let per_second = crackle * (5.0 + 14.0 * crackle + 400.0 * self.unrest * self.unrest);
        self.crackle_chance = per_second / SAMPLE_RATE as f32;
    }
}

/// A splinter of wood snapping. A few are loud, and most are faint.
fn snap(mut random: Random) -> Tap {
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
    /// Two in a row, and the second far higher, so that the flames fall slowly at first.
    flames: [Smoother; 2],
    /// Few speakers can play what is lower than this.
    rumble: Smoother,
    flames_gain: Glide,
    hiss: Band<2>,
    hiss_drift: Drift,
    hiss_gain: Glide,
}

impl Ear {
    fn new(random: &mut Random) -> Self {
        let mut rumble = Smoother::new();
        rumble.set_cutoff(40.0);
        Self {
            flames: [const { Smoother::new() }; 2],
            rumble,
            // The layer fades in, so nobody hears where these start.
            flames_gain: Glide::at(0.0),
            hiss: Band::between(1_800.0, 6_500.0),
            hiss_drift: Drift::new(random.split(), 0.8),
            hiss_gain: Glide::at(0.0),
        }
    }

    fn update(&mut self, size: f32, heat: f32) {
        let [first, second] = &mut self.flames;
        let hertz = (130.0 + 170.0 * size) * (0.6 + 0.4 * heat);
        first.set_cutoff(hertz);
        second.set_cutoff(6.0 * hertz);
        self.flames_gain.go_to(0.4 * exp2(-1.9 * (1.0 - size)) * heat, UPDATE_FRAMES);
        let hiss = 1.0 + 0.7 * self.hiss_drift.next();
        self.hiss_gain.go_to(0.05 * exp2(-1.4 * (1.0 - size)) * hiss * heat, UPDATE_FRAMES);
    }

    fn next(&mut self, deep: f32, noise: f32) -> f32 {
        let [first, second] = &mut self.flames;
        let flames = second.next(first.next(deep));
        let flames = flames - self.rumble.next(flames);
        flames * self.flames_gain.next() + self.hiss.next(noise) * self.hiss_gain.next()
    }
}
