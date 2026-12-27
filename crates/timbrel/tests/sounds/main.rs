//! What each sound and the mixer promise. Whether it sounds real is for people to judge.

mod brown_noise;
mod crickets;
mod fire;
mod mixer;
mod rain;
mod stream;
mod surf;
mod wind;

use timbrel::{BLOCK_FRAMES, Command, Engine, SAMPLE_RATE, Sound};

const SECOND: usize = SAMPLE_RATE as usize;

/// A sound at full level, without its fade-in.
fn start(sound: Sound, seconds: usize) -> (Engine, Vec<[f32; 2]>) {
    let mut engine = Engine::new(7);
    engine.schedule(0, Command::Start { layer: 0, sound, level: 1.0 }).unwrap();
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

fn loudness(heard: &[[f32; 2]]) -> f32 {
    let power: f64 = heard.iter().flatten().map(|&sample| f64::from(sample).powi(2)).sum();
    10.0 * (power / (heard.len() * 2) as f64).log10() as f32
}

fn peak(heard: &[[f32; 2]]) -> f32 {
    heard.iter().flatten().fold(0.0, |peak, sample| peak.max(sample.abs()))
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
