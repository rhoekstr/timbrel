//! Wind: a roar that follows the speed of the air, the rustle of leaves, and a few places
//! where it howls.
//!
//! Everything follows one speed, because that is what the ear follows. Faster air is louder
//! and brighter, moves more leaves, and howls higher. Gusts arrive quickly and die away slowly.

use crate::drift::Drift;
use crate::filter::{Band, Resonator};
use crate::glide::Glide;
use crate::layer::{UPDATE_FRAMES, UPDATES_PER_SECOND, is_update_due};
use crate::math::exp2;
use crate::random::{Random, brought_together, grains};

pub(crate) struct Wind {
    random: Random,
    pub(crate) strength: Glide,
    pub(crate) gustiness: Glide,
    gusts: Gusts,
    howls: [Howl; 3],
    /// One for each ear.
    ears: [Ear; 2],
    frames_to_update: u32,
}

impl Wind {
    pub(crate) fn new(strength: f32, gustiness: f32, mut random: Random) -> Self {
        Self {
            strength: Glide::at(strength),
            gustiness: Glide::at(gustiness),
            gusts: Gusts::new(&mut random),
            // The usual pitch of each, and how much of it goes to the left and the right.
            howls: [(310.0, 0.9, 0.35), (450.0, 0.3, 0.9), (690.0, 0.7, 0.6)]
                .map(|(hertz, left, right)| Howl::new(hertz, [left, right], &mut random)),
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

        let noise = self.random.next_pair();
        let deep = brought_together(noise);
        let mut left = self.ears[0].next(deep.0, noise.0);
        let mut right = self.ears[1].next(deep.1, noise.1);
        for howl in &mut self.howls {
            let sample = howl.next(noise.0 + noise.1);
            left += sample * howl.ears[0];
            right += sample * howl.ears[1];
        }
        (left, right)
    }

    fn update(&mut self) {
        let (strength, gustiness) = (self.strength.next(), self.gustiness.next());
        // Never quite still, or the lowest strength would be silence.
        let speed = (0.2 + 0.7 * strength) * self.gusts.next(gustiness);
        for howl in &mut self.howls {
            howl.update(speed);
        }
        for ear in &mut self.ears {
            ear.update(speed);
        }
    }
}

/// How the speed of the air changes, beside its usual speed.
struct Gusts {
    random: Random,
    /// Over half a minute or so.
    weather: Drift,
    /// Over two seconds or so.
    eddies: Drift,
    updates_to_gust: u32,
    /// Where the gust is heading. It fades by itself.
    push: f32,
    /// The gust itself, and what it was a moment ago. Two steps make it swell, not switch on.
    gust: [f32; 2],
}

impl Gusts {
    fn new(random: &mut Random) -> Self {
        Self {
            weather: Drift::new(random.split(), 25.0),
            eddies: Drift::new(random.split(), 2.0),
            random: random.split(),
            updates_to_gust: UPDATES_PER_SECOND,
            push: 0.0,
            gust: [0.0; 2],
        }
    }

    /// The next speed. The usual one is 1.
    fn next(&mut self, gustiness: f32) -> f32 {
        if self.updates_to_gust == 0 {
            let seconds = self.random.between(2.5, 9.0);
            self.updates_to_gust = (seconds * UPDATES_PER_SECOND as f32) as u32;
            // Most gusts are small. The square makes strong ones rare.
            let size = self.random.between(0.35, 1.0);
            self.push = self.push.max(1.15 * size * size);
        }
        self.updates_to_gust -= 1;
        // A gust peaks after two seconds, and three later half of it is left.
        self.push -= self.push * (1.0 / (3.5 * UPDATES_PER_SECOND as f32));
        let pace = 1.0 / (0.55 * UPDATES_PER_SECOND as f32);
        self.gust[1] += (self.push - self.gust[1]) * pace;
        self.gust[0] += (self.gust[1] - self.gust[0]) * pace;

        let (weather, eddies) = (self.weather.next(), self.eddies.next());
        // Between gusts it is calmer than usual, so that gustier wind is not just stronger.
        let gusty = 0.8 * self.gust[0] - 0.27 + 0.1 * eddies;
        (1.0 + 0.1 * weather + 0.03 * eddies + gustiness * gusty).max(0.1)
    }
}

/// What one ear hears of the roar and the leaves.
struct Ear {
    /// The air does not reach both ears in the same way.
    flutter: Drift,
    roar: Band<2>,
    roar_gain: Glide,
    rustle: Band<2>,
    rustle_gain: Glide,
}

impl Ear {
    fn new(random: &mut Random) -> Self {
        Self {
            flutter: Drift::new(random.split(), 0.35),
            roar: Band::new(),
            // The layer fades in, so nobody hears where these start.
            roar_gain: Glide::at(0.0),
            rustle: Band::between(450.0, 3_500.0),
            rustle_gain: Glide::at(0.0),
        }
    }

    fn update(&mut self, speed: f32) {
        let speed = speed + 0.05 * self.flutter.next();
        // From about 150 Hz in a breeze to 500 in a gale, and past 1,000 in its rarest gusts.
        // Few speakers can play what is lower than 35 Hz, and wind has a lot of it.
        self.roar.set(35.0, 110.0 * exp2(2.4 * speed.min(1.6)));
        // A wider roar has more in it, so it needs less gain.
        self.roar_gain.go_to(2.1 * loudness(speed, 4.2) * exp2(-1.2 * speed), UPDATE_FRAMES);
        self.rustle_gain.go_to(loudness(speed, 5.2), UPDATE_FRAMES);
    }

    fn next(&mut self, deep: f32, noise: f32) -> f32 {
        let roar = self.roar.next(deep);
        // Leaves touch one at a time.
        let rustle = self.rustle.next(grains(noise));
        roar * self.roar_gain.next() + rustle * self.rustle_gain.next()
    }
}

/// A gap or an edge that sings when the wind is fast enough.
struct Howl {
    usual_hertz: f32,
    /// How much of it each ear hears.
    ears: [f32; 2],
    /// Its own eddies, so that no two howl together.
    eddies: Drift,
    filter: Resonator,
    gain: Glide,
}

impl Howl {
    fn new(usual_hertz: f32, ears: [f32; 2], random: &mut Random) -> Self {
        Self {
            usual_hertz,
            ears,
            eddies: Drift::new(random.split(), 1.8),
            filter: Resonator::silent(),
            gain: Glide::at(0.0),
        }
    }

    fn update(&mut self, speed: f32) {
        let speed = (speed + 0.28 * self.eddies.next()).max(0.0);
        // The pitch of an edge in the wind goes up with the speed of the air.
        // The ring makes each one about 45 Hz wide.
        self.filter.tune(self.usual_hertz * (0.45 + 0.7 * speed.min(1.6)), 0.007);
        self.gain.go_to(0.42 * loudness(speed, 8.0), UPDATE_FRAMES);
    }

    fn next(&mut self, noise: f32) -> f32 {
        self.filter.next(noise) * self.gain.next()
    }
}

/// How loud something is at this speed. It is 1 at a speed of 1, and halves `doublings` times
/// on the way down to still air. A gust never makes it more than four times as loud.
fn loudness(speed: f32, doublings: f32) -> f32 {
    let over = (doublings * (speed - 1.0)).max(-20.0);
    // Bends over above 1, so that rare, strong gusts stay in hand.
    exp2(if over <= 0.0 { over } else { over / (1.0 + 0.5 * over) })
}
