//! What the engine promises to anyone using it.

use timbrel::{
    BLOCK_FRAMES, Command, CommandError, Engine, MAX_LAYERS, MAX_PENDING_COMMANDS, SAMPLE_RATE,
    Setting, Sound,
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

/// The loudest left sample from one moment to another, in tenths of a second.
fn peak(heard: &[(f32, f32)], from: usize, to: usize) -> f32 {
    let tenth = SECOND / 10;
    heard[from * tenth..to * tenth].iter().map(|frame| frame.0.abs()).fold(0.0, f32::max)
}

fn assert_near(value: f32, expected: f32) {
    assert!((value - expected).abs() < 0.001, "{value} is not close to {expected}");
}

fn biggest_step(heard: &[(f32, f32)]) -> f32 {
    heard.windows(2).map(|pair| (pair[1].0 - pair[0].0).abs()).fold(0.0, f32::max)
}

fn cycles(heard: &[(f32, f32)]) -> usize {
    heard.windows(2).filter(|pair| pair[0].0 < 0.0 && pair[1].0 >= 0.0).count()
}

#[test]
fn a_tone_has_the_pitch_it_was_asked_for() {
    let heard = listen(&mut engine_with(&[(0, start(0, TONE, 1.0))]), SECOND * 12);
    let rises = cycles(&heard[SECOND * 2..]);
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
    // A stop that came before its start would leave the noise playing.
    engine.schedule(5, start(0, Sound::Noise, 0.5)).unwrap();
    engine.schedule(0, Command::Stop { layer: 0 }).unwrap();
    engine.schedule(5, start(1, Sound::Noise, 0.5)).unwrap();
    let heard = listen(&mut engine, SECOND * 2);
    assert_ne!(heard[0].0, 0.0);
    engine.schedule(0, Command::Stop { layer: 1 }).unwrap();
    assert_eq!(listen(&mut engine, SECOND * 2).last(), Some(&(0.0, 0.0)));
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
    let before = listen(&mut engine, 1_000);
    assert_eq!(engine.refused_starts(), 1);
    assert!(before.iter().all(|(left, right)| left == right), "the tone carries on");
    let heard = listen(&mut engine, SECOND * 6);
    assert_eq!(engine.refused_starts(), 1);
    assert_ne!(heard.last().unwrap().0, heard.last().unwrap().1, "noise differs left and right");
}

#[test]
fn bad_commands_are_refused_with_a_reason() {
    let mut engine = Engine::new(7);
    let mut refusal = |command| engine.schedule(0, command).unwrap_err();
    assert_eq!(refusal(Command::Stop { layer: MAX_LAYERS }), CommandError::NoSuchLayer);
    let set = Command::Set { layer: MAX_LAYERS, setting: Setting::Hertz, value: 220.0 };
    assert_eq!(refusal(set), CommandError::NoSuchLayer);
    for level in [-0.1, 1.1, f32::NAN, f32::INFINITY] {
        assert_eq!(refusal(start(0, TONE, level)), CommandError::LevelOutOfRange);
        assert_eq!(refusal(Command::SetLevel { layer: 0, level }), CommandError::LevelOutOfRange);
        assert_eq!(refusal(Command::SetVolume { volume: level }), CommandError::VolumeOutOfRange);
        assert_eq!(refusal(Command::SetSpace { space: level }), CommandError::SpaceOutOfRange);
    }
    for value in [-0.1, 1.1, f32::NAN] {
        for (intensity, distance) in [(value, 0.5), (0.5, value)] {
            let command = start(0, Sound::Rain { intensity, distance }, 0.5);
            assert!(matches!(refusal(command), CommandError::SettingOutOfRange(_)));
        }
    }
    // Below -1 or above 20,000 is out of range for every setting there is.
    for setting in Setting::ALL {
        for value in [-1.1, 20_001.0, f32::NAN] {
            let command = Command::Set { layer: 0, setting, value };
            assert_eq!(refusal(command), CommandError::SettingOutOfRange(setting));
        }
    }
    for hertz in [19.9, -220.0, 20_001.0, f32::NAN, f32::INFINITY] {
        assert_eq!(
            refusal(start(0, Sound::Tone { hertz }, 0.5)),
            CommandError::SettingOutOfRange(Setting::Hertz)
        );
    }
}

#[test]
fn each_setting_is_held_to_its_range() {
    let strings = |[tune, tempo, melody, touch, timing]: [f32; 5]| Sound::Strings {
        tune,
        tempo,
        melody,
        touch,
        timing,
    };
    let mut engine = Engine::new(7);
    for (setting, lowest, highest) in [
        (Setting::Count, 1.0, 24.0),
        (Setting::Temperature, 10.0, 35.0),
        (Setting::Brightness, 0.0, 1.0),
        (Setting::Swell, 0.0, 1.0),
        (Setting::Pan, -1.0, 1.0),
        (Setting::Echo, 0.0, 1.0),
        (Setting::Tune, 0.0, 3.0),
        (Setting::Tempo, 40.0, 200.0),
        (Setting::Loop, 0.0, 600.0),
    ] {
        let refused = Err(CommandError::SettingOutOfRange(setting));
        let mut set = |value| engine.schedule(0, Command::Set { layer: 0, setting, value });
        assert_eq!([lowest, highest].map(&mut set), [Ok(()); 2]);
        assert_eq!([lowest - 0.1, highest + 0.1].map(&mut set), [refused; 2]);
    }
    let refusal = |command| Engine::new(7).schedule(0, command);
    for wrong in [-0.1, 11.1, f32::NAN] {
        let (key, scale) = (wrong, wrong);
        assert_eq!(refusal(Command::SetKey { key }), Err(CommandError::KeyOutOfRange));
        assert_eq!(refusal(Command::SetScale { scale }), Err(CommandError::ScaleOutOfRange));
    }
    assert_eq!([0.0, 11.0].map(|key| refusal(Command::SetKey { key })), [Ok(()); 2]);
    assert_eq!([0.0, 3.0].map(|scale| refusal(Command::SetScale { scale })), [Ok(()); 2]);
    for (setting, sound) in [
        (Setting::Count, Sound::Crickets { count: 0.9, temperature: 20.0 }),
        (Setting::Temperature, Sound::Crickets { count: 12.0, temperature: 35.1 }),
        (Setting::Brightness, Sound::BrownNoise { brightness: 1.1, swell: 0.5 }),
        (Setting::Swell, Sound::BrownNoise { brightness: 0.5, swell: 1.1 }),
        (Setting::Strength, Sound::Wind { strength: 1.1, gustiness: 0.5 }),
        (Setting::Gustiness, Sound::Wind { strength: 0.5, gustiness: 1.1 }),
        (Setting::Size, Sound::Surf { size: 1.1 }),
        (Setting::Flow, Sound::Stream { flow: 1.1 }),
        (Setting::Size, Sound::Fire { size: 1.1, crackle: 0.5 }),
        (Setting::Crackle, Sound::Fire { size: 0.5, crackle: 1.1 }),
        (Setting::Speed, Sound::Fan { speed: 1.1 }),
        (Setting::Warmth, Sound::Drone { warmth: 1.1, movement: 0.5 }),
        (Setting::Movement, Sound::Drone { warmth: 0.5, movement: 1.1 }),
        (Setting::Pace, Sound::Chimes { pace: 1.1, size: 0.5 }),
        (Setting::Size, Sound::Chimes { pace: 0.5, size: 1.1 }),
        (Setting::Tune, strings([3.1, 90.0, 0.5, 0.5, 0.5])),
        (Setting::Tempo, strings([0.0, 39.0, 0.5, 0.5, 0.5])),
        (Setting::Melody, strings([0.0, 90.0, 1.1, 0.5, 0.5])),
        (Setting::Touch, strings([0.0, 90.0, 0.5, 1.1, 0.5])),
        (Setting::Timing, strings([0.0, 90.0, 0.5, 0.5, 1.1])),
    ] {
        let refused = Err(CommandError::SettingOutOfRange(setting));
        assert_eq!(engine.schedule(0, start(0, sound, 0.5)), refused);
    }
}

#[test]
fn the_whole_range_of_pitch_is_allowed() {
    for hertz in [20.0, 20_000.0] {
        assert_eq!(Engine::new(7).schedule(0, start(0, Sound::Tone { hertz }, 0.5)), Ok(()));
    }
}

#[test]
fn a_command_for_now_waits_its_turn_behind_one_already_due() {
    let block = BLOCK_FRAMES as u64;
    let mut engine = engine_with(&[(block, start(0, Sound::Noise, 0.5))]);
    listen(&mut engine, BLOCK_FRAMES);
    engine.schedule(0, Command::Stop { layer: 0 }).unwrap();
    assert_eq!(listen(&mut engine, SECOND * 2).last(), Some(&(0.0, 0.0)));
}

#[test]
fn a_full_queue_can_still_stop_a_sound() {
    let mut engine = engine_with(&[(0, start(0, Sound::Noise, 1.0))]);
    let later = Command::SetLevel { layer: 0, level: 1.0 };
    for _ in 0..MAX_PENDING_COMMANDS {
        engine.schedule(u64::MAX, later).unwrap();
    }
    assert_eq!(engine.schedule(u64::MAX, later), Err(CommandError::TooManyPending));
    engine.schedule(0, Command::Stop { layer: 0 }).unwrap();
    assert_eq!(listen(&mut engine, SECOND * 2).last(), Some(&(0.0, 0.0)));
}

#[test]
fn the_queue_frees_up_as_commands_apply() {
    let mut engine = Engine::new(7);
    for at in 1..=MAX_PENDING_COMMANDS as u64 {
        engine.schedule(at, Command::Stop { layer: 0 }).unwrap();
    }
    listen(&mut engine, BLOCK_FRAMES);
    assert_eq!(engine.schedule(u64::MAX, Command::Stop { layer: 0 }), Ok(()));
}

#[test]
fn a_level_change_reaches_its_level_in_50_ms() {
    let louder = Command::SetLevel { layer: 0, level: 0.8 };
    let heard = listen(&mut engine_with(&[(0, start(0, TONE, 0.2)), (96_000, louder)]), SECOND * 3);
    assert_near(peak(&heard, 15, 20), 0.2);
    assert!(peak(&heard, 20, 21) > 0.79);
    assert_near(peak(&heard, 21, 30), 0.8);
}

#[test]
fn a_level_change_does_not_hurry_the_fade_in() {
    let change = Command::SetLevel { layer: 0, level: 0.8 };
    let heard = listen(&mut engine_with(&[(0, start(0, TONE, 0.8)), (1, change)]), SECOND * 2);
    assert!(peak(&heard, 0, 1) < 0.07);
    assert_near(peak(&heard, 15, 20), 0.8);
}

#[test]
fn a_stopping_layer_cannot_be_held_up() {
    let mut engine = engine_with(&[
        (0, start(0, TONE, 1.0)),
        (96_000, Command::Stop { layer: 0 }),
        (120_000, Command::SetLevel { layer: 0, level: 1.0 }),
        (140_000, Command::Stop { layer: 0 }),
        // Nothing is playing by now, and neither of these should mind.
        (170_000, Command::SetLevel { layer: 0, level: 1.0 }),
        (170_001, Command::Stop { layer: 0 }),
    ]);
    let heard = listen(&mut engine, SECOND * 4);
    assert_eq!(peak(&heard, 35, 40), 0.0);
}

#[test]
fn a_stopping_sound_picks_up_at_its_new_level() {
    let mut engine = engine_with(&[
        (0, start(0, TONE, 1.0)),
        (96_000, Command::Stop { layer: 0 }),
        (120_000, start(0, TONE, 0.4)),
    ]);
    assert_near(peak(&listen(&mut engine, SECOND * 5), 41, 50), 0.4);
}

#[test]
fn noises_on_two_layers_are_unrelated() {
    let first = listen(&mut engine_with(&[(0, start(0, Sound::Noise, 1.0))]), SECOND);
    let second = listen(&mut engine_with(&[(0, start(1, Sound::Noise, 1.0))]), SECOND);
    assert_ne!(first, second);
}

#[test]
fn a_new_pitch_slides_without_a_click_and_lands_exactly() {
    let hertz = |value| Command::Set { layer: 0, setting: Setting::Hertz, value };
    for change in [hertz(440.0), start(0, Sound::Tone { hertz: 440.0 }, 1.0)] {
        let mut engine = engine_with(&[(0, start(0, TONE, 1.0)), (SECOND as u64 * 2, change)]);
        let heard = listen(&mut engine, SECOND * 13);
        assert!(biggest_step(&heard) <= 440.0 * std::f32::consts::TAU / SAMPLE_RATE as f32 + 1e-4);
        let rises = cycles(&heard[SECOND * 3..]);
        assert!((4_399..=4_401).contains(&rises), "{rises} cycles in ten seconds");
        assert_eq!(engine.refused_starts(), 0);
    }
}

#[test]
fn settings_a_sound_does_not_have_change_nothing() {
    let noise = (0, start(0, Sound::Noise, 1.0));
    let odd = Command::Set { layer: 0, setting: Setting::Intensity, value: 1.0 };
    let nobody = Command::Set { layer: 5, setting: Setting::Hertz, value: 100.0 };
    let heard = listen(&mut engine_with(&[noise, (500, odd), (600, nobody)]), SECOND);
    assert_eq!(heard, listen(&mut engine_with(&[noise]), SECOND));
}

#[test]
fn a_command_elsewhere_does_not_disturb_rain() {
    let rain = (0, start(0, Sound::Rain { intensity: 0.5, distance: 0.0 }, 1.0));
    let alone = listen(&mut engine_with(&[rain]), SECOND);
    let split = listen(&mut engine_with(&[rain, (777, Command::Stop { layer: 4 })]), SECOND);
    assert_eq!(alone, split);
}

#[test]
fn a_dial_turned_back_mid_slide_never_reaches_the_first_pitch() {
    let hertz = |value| Command::Set { layer: 0, setting: Setting::Hertz, value };
    let mut engine =
        engine_with(&[(0, start(0, TONE, 1.0)), (96_000, hertz(20_000.0)), (96_010, hertz(220.0))]);
    assert!(biggest_step(&listen(&mut engine, SECOND * 3)) < 0.05);
}
