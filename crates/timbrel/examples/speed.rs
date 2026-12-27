//! Times single blocks: `cargo run --release --package timbrel --example speed`.
//!
//! A block has 2,666,667 ns to finish. Each one is timed in many identical runs
//! and its fastest time kept, which removes pauses the engine did not cause.

use std::hint::black_box;
use std::time::Instant;

use timbrel::{BLOCK_FRAMES, Command, Engine, MAX_LAYERS, MAX_PENDING_COMMANDS, Sound};

const BLOCKS: usize = 5_000;
const RUNS: usize = 20;

fn measure(name: &str, sound: fn(usize) -> Sound, commands_per_block: usize) {
    let mut fastest = vec![u128::MAX; BLOCKS];
    let (mut left, mut right) = ([0.0; BLOCK_FRAMES], [0.0; BLOCK_FRAMES]);
    for _ in 0..RUNS {
        let mut engine = Engine::new(7);
        for layer in 0..MAX_LAYERS {
            engine
                .schedule(0, Command::Start { layer, sound: sound(layer), level: 0.1 })
                .expect("the start is valid");
        }
        for fastest in &mut fastest {
            for index in 0..commands_per_block {
                let at = engine.position() + 1 + index as u64;
                let change = Command::SetLevel { layer: index % MAX_LAYERS, level: 0.1 };
                engine.schedule(at, change).expect("the queue is empty before each block");
            }
            let began = Instant::now();
            engine.render(black_box(&mut left), black_box(&mut right));
            *fastest = (*fastest).min(began.elapsed().as_nanos());
        }
    }
    fastest.sort_unstable();
    let average = fastest.iter().sum::<u128>() / BLOCKS as u128;
    let (rare, slowest) = (fastest[BLOCKS * 999 / 1_000], fastest[BLOCKS - 1]);
    println!("{name}: average {average}, 99.9% under {rare}, slowest {slowest} ns");
}

fn main() {
    let tone = |layer: usize| Sound::Tone { hertz: 110.0 * (layer + 1) as f32 };
    let noise = |_: usize| Sound::Noise;
    let downpour = |_: usize| Sound::Rain { intensity: 1.0, distance: 0.0 };
    let drizzle = |_: usize| Sound::Rain { intensity: 0.0, distance: 0.0 };
    let crickets = |_: usize| Sound::Crickets { count: 24.0, temperature: 35.0 };
    let brown_noise = |_: usize| Sound::BrownNoise { brightness: 0.5, swell: 1.0 };
    measure("16 noises", noise, 0);
    measure("16 tones", tone, 0);
    measure("16 downpours", downpour, 0);
    measure("16 drizzles", drizzle, 0);
    measure("16 fields of 24 crickets", crickets, 0);
    measure("16 brown noises", brown_noise, 0);
    measure("16 noises, 64 commands", noise, MAX_PENDING_COMMANDS);
    measure("16 tones, 64 commands", tone, MAX_PENDING_COMMANDS);
    measure("16 downpours, 64 commands", downpour, MAX_PENDING_COMMANDS);
}
