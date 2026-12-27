//! Chimes in a breeze, or bowls when they are big: metal that rings for a long time after it
//! is struck, and can be struck again while it rings.
//!
//! Metal rings at several pitches at once, and they do not fit a scale, which is what makes
//! it sound like metal. Nothing is ever perfectly round either, so each of those pitches is
//! two that are almost the same, and beat slowly against each other.

use core::array::from_fn;

use crate::SAMPLE_RATE;
use crate::filter::Resonator;
use crate::layer::{UPDATES_PER_SECOND, is_update_due};
use crate::math::{exp2, share_between_ears};
use crate::random::Random;

/// How many chimes hang there.
const CHIMES: usize = 8;

/// The pitches that a long tube rings at, beside its lowest, and how loud each is.
const PARTIALS: [(f32, f32); 4] = [(1.0, 1.0), (2.756, 0.6), (5.404, 0.35), (8.933, 0.16)];

/// The longest wait between two gusts, beside the usual one.
const LONGEST_WAIT: f32 = 1.8;

/// Pitches above this are left out. Many adults cannot hear them, and the very highest would be
/// more than 48,000 samples a second can hold.
const HIGHEST_HERTZ: f32 = 14_000.0;

/// The notes of each scale, in half steps above the lowest chime. A half step is the distance
/// from one piano key to the very next. All have five notes, which leaves out most of the
/// clashes. Only hirajoshi keeps notes half a step apart, and they give it its bite.
const SCALES: [[f32; 5]; 4] = [
    // Five notes of major, five of minor, and hirajoshi from Japan.
    [0.0, 2.0, 4.0, 7.0, 9.0],
    [0.0, 3.0, 5.0, 7.0, 10.0],
    [0.0, 2.0, 3.0, 7.0, 8.0],
    // Slendro from Java, which falls between our half steps: the average of the gamelans that
    // Surjodiningrat and others measured. Rounded, it has the same notes as a major scale.
    [0.0, 2.31, 4.74, 7.17, 9.55],
];

pub(crate) const LAST_SCALE: f32 = (SCALES.len() - 1) as f32;

pub(crate) struct Chimes {
    pace: f32,
    size: f32,
    /// Which of [`SCALES`].
    scale: f32,
    random: Random,
    chimes: [Chime; CHIMES],
    /// The one struck last. The breeze moves on to those beside it.
    last: usize,
    updates_to_strike: u32,
    frames_to_update: u32,
}

impl Chimes {
    pub(crate) fn new(pace: f32, size: f32, scale: f32, mut random: Random) -> Self {
        Self {
            pace,
            size,
            scale,
            chimes: from_fn(|index| Chime::new(index, &mut random)),
            last: CHIMES / 2,
            // The first one comes as the layer fades in.
            updates_to_strike: UPDATES_PER_SECOND / 2,
            random,
            frames_to_update: 0,
        }
    }

    pub(crate) fn set_pace(&mut self, pace: f32) {
        self.pace = pace;
        // Not after the long wait that a slow pace may have chosen.
        self.updates_to_strike = self.updates_to_strike.min(self.longest_wait());
    }

    // What rings goes on ringing. Each chime takes up a new size or scale when it is struck next.

    pub(crate) fn set_size(&mut self, size: f32) {
        self.size = size;
    }

    pub(crate) fn set_scale(&mut self, scale: f32) {
        self.scale = scale;
    }

    /// The next left and right sample.
    pub(crate) fn next(&mut self) -> (f32, f32) {
        if is_update_due(&mut self.frames_to_update) {
            // The high pitches die long before the lowest.
            for partial in self.chimes.iter_mut().flat_map(|chime| &mut chime.partials) {
                partial.halves.iter_mut().for_each(Resonator::settle);
            }
            self.updates_to_strike = self.updates_to_strike.saturating_sub(1);
            if self.updates_to_strike == 0 {
                self.strike();
                self.updates_to_strike = self.next_wait();
            }
        }

        let (mut left, mut right) = (0.0, 0.0);
        for chime in &mut self.chimes {
            if chime.frames_left > 0 {
                let sample = chime.next();
                left += sample * chime.left;
                right += sample * chime.right;
            }
        }
        (left, right)
    }

    /// The usual wait between two gusts: from 14 seconds to under one.
    fn wait_seconds(&self) -> f32 {
        14.0 * exp2(-4.2 * self.pace)
    }

    fn longest_wait(&self) -> u32 {
        (LONGEST_WAIT * self.wait_seconds() * UPDATES_PER_SECOND as f32) as u32
    }

    /// Which chime the breeze reaches next: one, two or three along, and back at the ends.
    fn next_chime(&mut self) -> usize {
        // Just under 3, so that it is never a fourth.
        let along = 1 + (self.random.between(0.0, 1.0) * 2.99) as usize;
        if self.random.between(0.0, 1.0) < 0.5 {
            self.last.checked_sub(along).unwrap_or(along)
        } else if self.last + along < CHIMES {
            self.last + along
        } else {
            CHIMES - 1 - along
        }
    }

    fn strike(&mut self) {
        self.last = self.next_chime();
        let scale = SCALES[(self.scale + 0.5) as usize];
        let octave = self.last / scale.len();
        let half_steps = scale[self.last % scale.len()] + 12.0 * octave as f32;
        // The lowest is two octaves above middle C for chimes, and one below it for bowls.
        let hertz = 1_050.0 * exp2(half_steps * (1.0 / 12.0) - 3.0 * self.size);
        // Most strikes are gentle.
        let luck = self.random.between(0.0, 1.0);
        let force = 0.3 + 0.7 * luck * luck;
        self.chimes[self.last].strike(hertz, force, self.size, &mut self.random);
    }

    /// How many updates pass until the next strike.
    fn next_wait(&mut self) -> u32 {
        // A gust moves several small chimes, one after another. Big bowls are mostly struck singly.
        let is_same_gust = self.random.between(0.0, 1.0) < 0.68 * (1.0 - 0.9 * self.size);
        let seconds = if is_same_gust {
            self.random.between(0.05, 0.55) * (1.3 - 0.6 * self.pace)
        } else {
            self.random.between(0.2, LONGEST_WAIT) * self.wait_seconds()
        };
        (seconds * UPDATES_PER_SECOND as f32) as u32 + 1
    }
}

struct Chime {
    left: f32,
    right: f32,
    partials: [Partial; PARTIALS.len()],
    /// Until it can no longer be heard.
    frames_left: u32,
    /// How far through the touch of the clapper, in frames, and how long that lasts.
    touch: u32,
    touch_frames: u32,
}

struct Partial {
    /// Two pitches, almost the same.
    halves: [Resonator; 2],
    /// How many times a second those two beat.
    beats: f32,
    /// How hard the last strike hit each half, in all.
    force: [f32; 2],
}

impl Chime {
    fn new(index: usize, random: &mut Random) -> Self {
        // Hung in a circle, so neighbors in pitch are not neighbors in place.
        let place = 0.12 + 0.76 * ((index * 3) % CHIMES) as f32 / (CHIMES - 1) as f32;
        let (left, right) = share_between_ears(place);
        Self {
            left,
            right,
            partials: from_fn(|_| Partial {
                halves: [const { Resonator::silent() }; 2],
                beats: random.between(0.25, 1.6),
                force: [0.0; 2],
            }),
            frames_left: 0,
            touch: 0,
            touch_frames: 0,
        }
    }

    fn strike(&mut self, hertz: f32, force: f32, size: f32, random: &mut Random) {
        /// How many times each pitch swings while it fades to a third. This gives the smallest
        /// chimes a few seconds, and the biggest bowls most of a minute.
        const SWINGS: f32 = 1_000.0;
        // Many bowls ring at once, so each is softer.
        let loudness = 0.3 * force * exp2(-0.4 * size);
        for (partial, (ratio, gain)) in self.partials.iter_mut().zip(PARTIALS) {
            let hertz = hertz * ratio;
            // No two strikes land on quite the same spot, and that changes the color.
            let gain = if hertz < HIGHEST_HERTZ { gain * random.between(0.5, 1.3) } else { 0.0 };
            let hertz = hertz.min(HIGHEST_HERTZ);
            // Bowls are less round than tubes, and beat more.
            partial.force = [loudness * gain, loudness * gain * (0.25 + 0.4 * size)];
            // So higher pitches die sooner.
            let ring_seconds = SWINGS / hertz;
            let [first, second] = &mut partial.halves;
            first.tune(hertz, ring_seconds);
            second.tune(hertz + partial.beats, 0.8 * ring_seconds);
        }
        // By then a three-thousandth is left.
        self.frames_left = (8.0 * SWINGS / hertz * SAMPLE_RATE as f32) as u32;
        // A harder strike is shorter, and so brighter. Bowls are struck with something soft.
        let touch_seconds = 0.000_2 * exp2(2.6 * size + 1.0 - force);
        self.touch_frames = (touch_seconds * SAMPLE_RATE as f32) as u32;
        self.touch = 0;
    }

    fn next(&mut self) -> f32 {
        self.frames_left -= 1;
        // A smooth push instead of a jump, which would click.
        let push = if self.touch < self.touch_frames {
            self.touch += 1;
            let along = self.touch as f32 / (self.touch_frames + 1) as f32;
            6.0 * along * (1.0 - along) / self.touch_frames as f32
        } else {
            0.0
        };
        let mut sum = 0.0;
        for Partial { halves, force, .. } in &mut self.partials {
            for (half, force) in halves.iter_mut().zip(force) {
                half.push(push * *force);
                sum += half.next(0.0);
            }
        }
        sum
    }
}
