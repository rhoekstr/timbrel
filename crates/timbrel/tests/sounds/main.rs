//! What each sound and the mixer promise. Whether it sounds real is for people to judge.

mod animals;
mod brown_noise;
mod chimes;
#[path = "../common/mod.rs"]
mod common;
mod crickets;
mod drone;
mod fan;
mod fire;
mod instruments;
mod loops;
mod mixer;
mod rain;
mod stream;
mod strings;
mod surf;
mod thunder;
mod water;
mod wind;

use timbrel::{BLOCK_FRAMES, Command, Engine, SAMPLE_RATE};

use common::{Sound, begin, sound};

const SECOND: usize = SAMPLE_RATE as usize;

/// A sound at full level, without its fade-in. The engine is in a box because a test that holds
/// a few would run out of stack.
fn start(sound: Sound, seconds: usize) -> (Box<Engine>, Vec<[f32; 2]>) {
    let mut engine = Box::new(Engine::new(7));
    engine.schedule(0, begin(0, sound, 1.0)).unwrap();
    listen(&mut engine, 2);
    let heard = listen(&mut engine, seconds);
    (engine, heard)
}

fn listen(engine: &mut Engine, seconds: usize) -> Vec<[f32; 2]> {
    let (mut left, mut right) = ([0.0; BLOCK_FRAMES], [0.0; BLOCK_FRAMES]);
    let mut heard = Vec::new();
    while heard.len() < seconds * SECOND {
        engine.render(&mut left, &mut right);
        heard.extend(left.into_iter().zip(right).map(|(left, right)| [left, right]));
    }
    heard
}

/// Changes a setting and checks that the sound moves away from the same one left alone, and
/// does so gradually: hardly at all in the first hundredth of a second.
fn assert_changes_gently(sound: Sound, setting: &'static str, value: f32) {
    let [(mut changed, _), (mut same, _)] = [start(sound, 5), start(sound, 5)];
    changed.schedule(0, Command::Set { layer: 0, setting, value }).unwrap();
    let [changed, same] = [&mut changed, &mut same].map(|engine| listen(engine, 3));
    let differences: Vec<_> =
        changed.iter().zip(&same).map(|(a, b)| [a[0] - b[0], a[1] - b[1]]).collect();
    let first = loudness(&differences[..SECOND / 100]);
    let later = loudness(&differences[SECOND / 2..]);
    assert!(first + 15.0 < later, "{setting:?}: {first} and later {later}");
}

fn loudness(heard: &[[f32; 2]]) -> f32 {
    let power: f64 = heard.iter().flatten().map(|&sample| f64::from(sample).powi(2)).sum();
    10.0 * (power / (heard.len() * 2) as f64).log10() as f32
}

fn peak(heard: &[[f32; 2]]) -> f32 {
    heard.iter().flatten().fold(0.0, |peak, sample| peak.max(sample.abs()))
}

/// The highest peak a sound makes by itself. At full volume the limiter would hide it.
fn raw_peak(sound: Sound, seconds: usize) -> f32 {
    let mut engine = Engine::new(7);
    engine.schedule(0, Command::SetVolume { volume: 0.1 }).unwrap();
    engine.schedule(0, begin(0, sound, 1.0)).unwrap();
    10.0 * peak(&listen(&mut engine, seconds))
}

/// The change from each frame to the one `apart` frames later.
fn steps(heard: &[[f32; 2]], apart: usize) -> Vec<[f32; 2]> {
    let pairs = heard.iter().zip(&heard[apart..]);
    pairs.map(|(before, after)| [after[0] - before[0], after[1] - before[1]]).collect()
}

/// How loud those changes are. High sounds change the most in a short time.
fn step_loudness(heard: &[[f32; 2]], apart: usize) -> f32 {
    loudness(&steps(heard, apart))
}

/// How much of the sound is high, from the size of its steps against its own size.
fn brightness(heard: &[[f32; 2]]) -> f32 {
    step_loudness(heard, 1) - loudness(heard)
}

/// How far the loud parts stand above the quiet ones, leaving out a tenth at either end.
fn spread(loudnesses: &[f32]) -> f32 {
    let mut sorted = loudnesses.to_vec();
    sorted.sort_by(f32::total_cmp);
    sorted[sorted.len() * 9 / 10] - sorted[sorted.len() / 10]
}

/// The seconds in which it grows louder than its average.
fn rises(seconds: &[f32]) -> Vec<usize> {
    let middle = seconds.iter().sum::<f32>() / seconds.len() as f32;
    (1..seconds.len())
        .filter(|&index| seconds[index - 1] < middle && seconds[index] >= middle)
        .collect()
}

/// How much longer the longest wait between two moments is than the shortest.
fn unevenness(moments: &[usize]) -> usize {
    let waits = moments.windows(2).map(|pair| pair[1] - pair[0]);
    waits.clone().max().unwrap() - waits.min().unwrap()
}

/// How strong one pitch is in one ear.
fn strength_at(hertz: f64, heard: &[[f32; 2]], ear: usize) -> f64 {
    let turn = std::f64::consts::TAU * hertz / SECOND as f64;
    let (across, up) = heard.iter().enumerate().fold((0.0, 0.0), |(across, up), (at, frame)| {
        let (sine, cosine) = (turn * at as f64).sin_cos();
        (across + f64::from(frame[ear]) * cosine, up + f64::from(frame[ear]) * sine)
    });
    across.hypot(up) / heard.len() as f64
}

#[test]
fn every_change_is_gentle() {
    let still = sound("wind", &[("strength", 0.0), ("gustiness", 0.0)]);
    for (sound, setting) in [
        (still, "strength"),
        (still, "gustiness"),
        (sound("surf", &[("size", 0.0)]), "size"),
        (sound("stream", &[("flow", 0.0)]), "flow"),
        (sound("fire", &[("size", 0.0), ("crackle", 0.0)]), "size"),
        (sound("fan", &[("speed", 0.0)]), "speed"),
        (sound("waterfall", &[("size", 0.0)]), "size"),
        (sound("tin_roof", &[("intensity", 0.0), ("ringing", 0.0)]), "intensity"),
        (sound("geyser", &[("power", 0.0)]), "power"),
        (sound("leaves", &[("breeze", 0.0), ("dryness", 0.0)]), "breeze"),
    ] {
        assert_changes_gently(sound, setting, 1.0);
    }
}
