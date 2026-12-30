//! Leaves each sound that plays by itself on for a night, and checks that the last hour is as
//! good as the first. The test tone and the plain noise are left out. Loops play a thousand rounds.
//!
//! This takes minutes, so it runs every night and not on every push. To run it yourself:
//! `cargo test --package timbrel --test eight_hours -- --ignored`

use std::collections::HashSet;
use std::hash::{DefaultHasher, Hash, Hasher};

use timbrel::{BLOCK_FRAMES, Command, Engine, SAMPLE_RATE};

mod common;

use common::{Sound, begin, sound};

const HOURS: usize = 8;
const SECONDS: usize = HOURS * 3_600;
const BLOCKS_PER_SECOND: usize = SAMPLE_RATE as usize / BLOCK_FRAMES;

/// What one ear keeps of a night: enough to tell whether anything went wrong in it.
#[derive(Default)]
struct Ear {
    /// The average power in each second.
    power: Vec<f64>,
    /// The sharpest bend in each hour. A click is a sharp bend.
    sharpest: [f32; HOURS],
    peak: f32,
    blocks_heard: HashSet<u64>,
    /// The last two samples.
    before: [f32; 2],
}

impl Ear {
    /// Takes in one block, and returns its power.
    fn hear(&mut self, block: &[f32; BLOCK_FRAMES], hour: usize) -> f64 {
        let mut power = 0.0;
        let mut hasher = DefaultHasher::new();
        for &sample in block {
            assert!(sample.is_finite());
            sample.to_bits().hash(&mut hasher);
            self.peak = self.peak.max(sample.abs());
            let bend = (sample - 2.0 * self.before[1] + self.before[0]).abs();
            self.sharpest[hour] = self.sharpest[hour].max(bend);
            self.before = [self.before[1], sample];
            power += f64::from(sample).powi(2);
        }
        // Silence between chimes or calls may repeat.
        let is_silent = block.iter().all(|sample| sample.abs() <= 1e-5);
        assert!(is_silent || self.blocks_heard.insert(hasher.finish()), "hour {hour} repeats");
        power
    }
}

fn listen_all_night(sound: Sound) -> [Ear; 2] {
    let mut engine = Engine::new(7);
    engine.schedule(0, begin(0, sound, 0.5)).unwrap();
    let mut blocks = [[0.0_f32; BLOCK_FRAMES]; 2];
    let mut ears = [Ear::default(), Ear::default()];

    for second in 0..SECONDS {
        let mut power = [0.0; 2];
        for _ in 0..BLOCKS_PER_SECOND {
            let [left, right] = &mut blocks;
            engine.render(left, right);
            for ((ear, block), power) in ears.iter_mut().zip(&blocks).zip(&mut power) {
                *power += ear.hear(block, second / 3_600);
            }
        }
        for (ear, power) in ears.iter_mut().zip(power) {
            ear.power.push(power / f64::from(SAMPLE_RATE));
        }
    }
    assert_eq!(engine.broken_layers(), 0);
    ears
}

fn decibels(power: &[f64]) -> f64 {
    10.0 * (power.iter().sum::<f64>() / power.len() as f64).log10()
}

/// How much a night looks like itself, moved by `seconds`: 1 if it is the
/// same, and near 0 if it has nothing to do with it.
fn likeness(changes: &[f64], seconds: usize) -> f64 {
    let average = changes.iter().sum::<f64>() / changes.len() as f64;
    let spread: f64 = changes.iter().map(|one| (one - average).powi(2)).sum();
    let pairs = changes.iter().zip(&changes[seconds..]);
    pairs.map(|(one, other)| (one - average) * (other - average)).sum::<f64>() / spread
}

/// `wander` is how many decibels one hour may differ from the whole night.
fn check(sound: Sound, wander: f64) {
    for ear in listen_all_night(sound) {
        check_loudness(&ear, wander);
        check_for_repeats(&ear);
    }
}

fn check_loudness(night: &Ear, wander: f64) {
    let steady = &night.power[2..];
    let usual = decibels(steady);
    for hour in steady.chunks(3_600) {
        let hour = decibels(hour);
        assert!((hour - usual).abs() < wander, "{hour} decibels, and {usual} usually");
    }

    // Against the smoothest hour, so that a click in the first hour shows too.
    let [smoothest, sharpest] =
        [f32::min, f32::max].map(|pick| night.sharpest.into_iter().reduce(pick).unwrap());
    assert!(sharpest < 2.0 * smoothest, "a click? {:?}", night.sharpest);
    assert!(night.peak < 0.89, "{}", night.peak);
}

fn check_for_repeats(night: &Ear) {
    let loudness: Vec<_> = night.power[2..].iter().map(|power| (power + 1e-9).log10()).collect();
    // From each second to the next, because slow weather is like itself for many minutes.
    let changes: Vec<_> = loudness.windows(2).map(|pair| pair[1] - pair[0]).collect();
    let (alike, seconds) = (120..SECONDS / 2)
        .map(|seconds| (likeness(&changes, seconds), seconds))
        .max_by(|one, other| one.0.total_cmp(&other.0))
        .unwrap();
    assert!(alike < 0.2, "it repeats after {seconds} seconds: {alike}");
}

macro_rules! nights {
    ($($name:ident: $sound:expr, $wander:expr;)*) => {
        $(
            #[test]
            #[ignore = "takes minutes"]
            fn $name() {
                check($sound, $wander);
            }
        )*
    };
}

nights! {
    rain: sound("rain", &[("intensity", 0.5), ("distance", 0.1)]), 1.5;
    crickets: sound("crickets", &[("count", 12.0), ("temperature", 22.0)]), 0.5;
    brown_noise: sound("brown_noise", &[("brightness", 0.3), ("swell", 1.0)]), 0.5;
    wind: sound("wind", &[("strength", 0.5), ("gustiness", 0.5)]), 1.0;
    surf: sound("surf", &[("size", 0.6)]), 1.0;
    stream: sound("stream", &[("flow", 0.5)]), 0.5;
    fire: sound("fire", &[("size", 0.5), ("crackle", 0.5)]), 1.0;
    fan: sound("fan", &[("speed", 0.5)]), 0.5;
    drone: sound("drone", &[("warmth", 0.4), ("movement", 0.5)]), 1.0;
    chimes: sound("chimes", &[("pace", 0.5), ("size", 0.2)]), 2.0;
    thunder: sound("thunder", &[("pace", 0.4), ("nearness", 0.4)]), 3.0;
    birds: sound("birds", &[("count", 5.0), ("pace", 0.5)]), 1.0;
    frogs: sound("frogs", &[("count", 7.0), ("size", 0.35)]), 1.5;
    owls: sound("owls", &[("kind", 0.0), ("pace", 0.4)]), 1.0;
    loons: sound("loons", &[("pace", 0.4), ("laughter", 0.3)]), 2.0;
    cicadas: sound("cicadas", &[("count", 5.0), ("heat", 0.6)]), 1.0;
    waterfall: sound("waterfall", &[("size", 0.5)]), 0.5;
    tin_roof: sound("tin_roof", &[("intensity", 0.45), ("ringing", 0.4)]), 0.5;
    geyser: sound("geyser", &[("power", 0.5)]), 1.0;
    mud_pots: sound("mud_pots", &[("pace", 0.45), ("thickness", 0.5)]), 1.5;
    drips: sound("drips", &[("pace", 0.4), ("cave", 0.5)]), 1.5;
    leaves: sound("leaves", &[("breeze", 0.45), ("dryness", 0.35)]), 1.5;
    wolves: sound("wolves", &[("count", 3.0), ("pace", 0.4)]), 2.0;
    geese: sound("geese", &[("count", 5.0), ("excitement", 0.4)]), 1.5;
    ravens: sound("ravens", &[("pace", 0.4), ("hoarseness", 0.5)]), 2.0;
    bees: sound("bees", &[("count", 7.0), ("temper", 0.25)]), 1.0;
}

/// They play the same tune all night, so only their loudness is checked, and that no block is
/// ever the very same.
#[test]
#[ignore = "takes minutes"]
fn strings() {
    let sound = sound(
        "strings",
        &[("tune", 0.0), ("tempo", 90.0), ("melody", 0.5), ("touch", 0.5), ("timing", 0.5)],
    );
    for ear in listen_all_night(sound) {
        check_loudness(&ear, 0.5);
    }
}

/// Once it is under way, every round is the same to the last bit.
fn check_a_thousand_rounds(sound: Sound, loop_seconds: f32, blocks_a_round: usize) {
    let mut engine = Engine::new(7);
    engine.schedule(0, begin(0, sound, 0.3)).unwrap();
    let repeat = Command::Set { layer: 0, setting: "loop", value: loop_seconds };
    engine.schedule(0, repeat).unwrap();
    let mut round = || {
        let mut hasher = DefaultHasher::new();
        let [mut left, mut right] = [[0.0_f32; BLOCK_FRAMES]; 2];
        for _ in 0..blocks_a_round {
            engine.render(&mut left, &mut right);
            left.iter().chain(&right).for_each(|sample| sample.to_bits().hash(&mut hasher));
        }
        hasher.finish()
    };
    let first = round();
    // By the third, a tune has the end of a whole round before it.
    round();
    let third = round();
    assert_ne!(first, third, "the first one fades in");
    assert!((4..=1_000).all(|_| round() == third));
}

#[test]
#[ignore = "takes minutes"]
fn a_thousand_rounds_of_a_loop() {
    check_a_thousand_rounds(
        sound("fire", &[("size", 0.5), ("crackle", 0.5)]),
        8.0,
        8 * BLOCKS_PER_SECOND,
    );
}

#[test]
#[ignore = "takes minutes"]
fn a_thousand_rounds_of_a_tune() {
    // Eight beats at 120 beats a minute take four seconds.
    let sound = sound(
        "strings",
        &[("tune", 3.0), ("tempo", 120.0), ("melody", 0.0), ("touch", 0.0), ("timing", 0.0)],
    );
    check_a_thousand_rounds(sound, 0.0, 4 * BLOCKS_PER_SECOND);
}
