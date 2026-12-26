//! What the engine promises to anyone using it.

use timbrel::{
    BLOCK_FRAMES, Command, CommandError, Engine, MAX_LAYERS, MAX_PENDING_COMMANDS, SAMPLE_RATE,
    Sound,
};

const TONE: Sound = Sound::Tone { hertz: 220.0 };
const SECOND: usize = SAMPLE_RATE as usize;

fn start(layer: usize, sound: Sound, level: f32) -> Command {
    Command::Start { layer, sound, level }
}

fn engine_with(commands: &[(u64, Command)]) -> Engine {
    let mut engine = Engine::new(7);
    for &(at, command) in commands {
        engine.schedule(at, command).unwrap();
    }
    engine
}

/// Renders at least `frames` frames, rounded up to whole blocks.
fn listen(engine: &mut Engine, frames: usize) -> Vec<(f32, f32)> {
    let (mut left, mut right) = ([0.0; BLOCK_FRAMES], [0.0; BLOCK_FRAMES]);
    let mut heard = Vec::new();
    while heard.len() < frames {
        engine.render(&mut left, &mut right);
        heard.extend(left.into_iter().zip(right));
    }
    heard
}

fn biggest_step(heard: &[(f32, f32)]) -> f32 {
    heard.windows(2).map(|pair| (pair[1].0 - pair[0].0).abs()).fold(0.0, f32::max)
}

#[test]
fn an_engine_with_nothing_to_play_is_silent() {
    assert!(listen(&mut Engine::new(7), SECOND).iter().all(|&frame| frame == (0.0, 0.0)));
}

#[test]
fn a_tone_has_the_pitch_it_was_asked_for() {
    let heard = listen(&mut engine_with(&[(0, start(0, TONE, 1.0))]), SECOND * 12);
    let rises = heard[SECOND * 2..SECOND * 12]
        .windows(2)
        .filter(|pair| pair[0].0 < 0.0 && pair[1].0 >= 0.0)
        .count();
    assert!((2_199..=2_201).contains(&rises), "{rises} cycles in ten seconds");
}

#[test]
fn commands_land_on_their_exact_frame() {
    for at in [0, 1, 127, 128, 1_000] {
        let heard = listen(&mut engine_with(&[(at, start(0, Sound::Noise, 1.0))]), 2_000);
        let first = heard.iter().position(|&(left, _)| left != 0.0).unwrap();
        assert_eq!(first as u64, at);
    }
}

#[test]
fn late_commands_apply_at_the_next_block_in_order() {
    let mut engine = Engine::new(7);
    listen(&mut engine, SECOND);
    let now = engine.position();
    engine.schedule(5, start(0, TONE, 0.5)).unwrap();
    engine.schedule(0, Command::Stop { layer: 0 }).unwrap();
    assert!(listen(&mut engine, SECOND).iter().all(|&frame| frame == (0.0, 0.0)));
    assert!(engine.position() > now);
}

#[test]
fn adding_a_layer_does_not_change_the_others() {
    let alone = listen(&mut engine_with(&[(0, start(3, Sound::Noise, 0.25))]), SECOND);
    let tone = listen(&mut engine_with(&[(0, start(1, TONE, 0.25))]), SECOND);
    let both = listen(
        &mut engine_with(&[(0, start(1, TONE, 0.25)), (0, start(3, Sound::Noise, 0.25))]),
        SECOND,
    );
    for ((alone, tone), both) in alone.iter().zip(&tone).zip(&both) {
        assert_eq!(tone.0 + alone.0, both.0);
    }
}

#[test]
fn a_seed_decides_the_noise() {
    let noise = |seed| {
        let mut engine = Engine::new(seed);
        engine.schedule(0, start(0, Sound::Noise, 1.0)).unwrap();
        listen(&mut engine, SECOND)
    };
    assert_eq!(noise(1), noise(1));
    assert_ne!(noise(1), noise(2));
}

#[test]
fn starting_stopping_and_changing_never_click() {
    let mut engine = engine_with(&[
        (0, start(0, TONE, 1.0)),
        (100_000, Command::SetLevel { layer: 0, level: 0.2 }),
        (100_700, Command::SetLevel { layer: 0, level: 0.9 }),
        (150_000, Command::Stop { layer: 0 }),
        (170_001, start(0, TONE, 0.6)),
        (300_000, Command::Stop { layer: 0 }),
    ]);
    let heard = listen(&mut engine, SECOND * 9);
    // The steepest slope of a full-level 220 Hz tone, plus one frame of a quick glide.
    let steepest = 220.0 * std::f32::consts::TAU / SAMPLE_RATE as f32 + 1.0 / 2_400.0;
    assert!(biggest_step(&heard) <= steepest);
    assert_eq!(heard.last(), Some(&(0.0, 0.0)));
}

#[test]
fn a_layer_busy_with_another_sound_refuses_until_it_has_faded() {
    let mut engine = engine_with(&[
        (0, start(0, TONE, 1.0)),
        (10, start(0, Sound::Noise, 1.0)),
        (20, Command::Stop { layer: 0 }),
        (200_000, start(0, Sound::Noise, 1.0)),
    ]);
    listen(&mut engine, 1_000);
    assert_eq!(engine.refused_starts(), 1);
    let heard = listen(&mut engine, SECOND * 6);
    assert_eq!(engine.refused_starts(), 1);
    assert_ne!(heard.last().unwrap().0, heard.last().unwrap().1, "noise differs left and right");
}

#[test]
fn everything_at_full_stays_in_range() {
    let mut engine = Engine::new(7);
    for layer in 0..MAX_LAYERS {
        engine.schedule(0, start(layer, Sound::Noise, 1.0)).unwrap();
    }
    let heard = listen(&mut engine, SECOND * 4);
    assert!(heard.iter().all(|(left, right)| left.abs() <= 1.0 && right.abs() <= 1.0));
}

#[test]
fn bad_commands_are_refused_with_a_reason() {
    let mut engine = Engine::new(7);
    let mut refusal = |command| engine.schedule(0, command).unwrap_err();
    assert_eq!(refusal(Command::Stop { layer: MAX_LAYERS }), CommandError::NoSuchLayer);
    for level in [-0.1, 1.1, f32::NAN, f32::INFINITY] {
        assert_eq!(refusal(start(0, TONE, level)), CommandError::LevelOutOfRange);
        assert_eq!(refusal(Command::SetLevel { layer: 0, level }), CommandError::LevelOutOfRange);
    }
    for hertz in [0.0, -220.0, 20_001.0, f32::NAN, f32::INFINITY] {
        assert_eq!(refusal(start(0, Sound::Tone { hertz }, 0.5)), CommandError::PitchOutOfRange);
    }
}

#[test]
fn a_full_queue_refuses_and_then_recovers() {
    let mut engine = Engine::new(7);
    let stop = Command::Stop { layer: 0 };
    for _ in 0..MAX_PENDING_COMMANDS {
        engine.schedule(0, stop).unwrap();
    }
    assert_eq!(engine.schedule(0, stop), Err(CommandError::TooManyPending));
    listen(&mut engine, 1);
    assert_eq!(engine.schedule(u64::MAX, stop), Ok(()));
    listen(&mut engine, SECOND);
}
