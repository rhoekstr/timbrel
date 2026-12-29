//! What the engine promises to anyone using it.

use timbrel::{
    BLOCK_FRAMES, Command, CommandError, Engine, MAX_PENDING_COMMANDS, SAMPLE_RATE, USUAL_LAYERS,
};

mod common;

use common::{Sound, begin as start, sound};

const TONE: Sound = ("tone", &[("hertz", 220.0)]);
const SECOND: usize = SAMPLE_RATE as usize;

fn engine_with(commands: &[(u64, Command<'static>)]) -> Engine {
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
        let heard = listen(&mut engine_with(&[(at, start(0, sound("noise", &[]), 1.0))]), 2_000);
        let first = heard.iter().position(|&(left, _)| left != 0.0).unwrap();
        assert_eq!(first as u64, at);
    }
}

#[test]
fn late_commands_apply_at_the_next_block_in_order() {
    let mut engine = Engine::new(7);
    listen(&mut engine, SECOND);
    // A stop that came before its start would leave the noise playing.
    engine.schedule(5, start(0, sound("noise", &[]), 0.5)).unwrap();
    engine.schedule(0, Command::Stop { layer: 0 }).unwrap();
    engine.schedule(5, start(1, sound("noise", &[]), 0.5)).unwrap();
    let heard = listen(&mut engine, SECOND * 2);
    assert_ne!(heard[0].0, 0.0);
    engine.schedule(0, Command::Stop { layer: 1 }).unwrap();
    assert_eq!(listen(&mut engine, SECOND * 2).last(), Some(&(0.0, 0.0)));
}

#[test]
fn adding_a_layer_does_not_change_the_others() {
    let alone = listen(&mut engine_with(&[(0, start(3, sound("noise", &[]), 0.25))]), SECOND);
    let tone = listen(&mut engine_with(&[(0, start(1, TONE, 0.25))]), SECOND);
    let both = listen(
        &mut engine_with(&[(0, start(1, TONE, 0.25)), (0, start(3, sound("noise", &[]), 0.25))]),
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
        engine.schedule(0, start(0, sound("noise", &[]), 1.0)).unwrap();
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
        (10, start(0, sound("noise", &[]), 1.0)),
        (20, Command::Stop { layer: 0 }),
        (200_000, start(0, sound("noise", &[]), 1.0)),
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
    let no_such_layer = CommandError::NoSuchLayer { highest: USUAL_LAYERS - 1 };
    assert_eq!(refusal(Command::Stop { layer: USUAL_LAYERS }), no_such_layer);
    let set = Command::Set { layer: USUAL_LAYERS, setting: "hertz", value: 220.0 };
    assert_eq!(refusal(set), no_such_layer);
    for level in [-0.1, 1.1, f32::NAN, f32::INFINITY] {
        assert_eq!(refusal(start(0, TONE, level)), CommandError::LevelOutOfRange);
        assert_eq!(refusal(Command::SetLevel { layer: 0, level }), CommandError::LevelOutOfRange);
        assert_eq!(refusal(Command::SetVolume { volume: level }), CommandError::VolumeOutOfRange);
        assert_eq!(refusal(Command::SetSpace { space: level }), CommandError::SpaceOutOfRange);
    }
}

/// Every setting of every sound that comes with Timbrel.
#[test]
fn each_setting_is_held_to_its_range() {
    let mut engine = Engine::new(7);
    let mut check = |sound, setting: &'static str, lowest: f32, highest: f32| {
        let is_refused = |result| {
            matches!(
                result,
                Err(CommandError::SettingOutOfRange { setting: found, lowest: from, highest: to })
                    if found.as_str() == setting && (from, to) == (lowest, highest)
            )
        };
        for (value, is_right) in [
            (lowest, true),
            (highest, true),
            (lowest - 0.1, false),
            (highest + 0.1, false),
            (f32::NAN, false),
        ] {
            let commands = [
                Command::Start { layer: 0, sound, settings: &[(setting, value)], level: 0.5 },
                Command::Set { layer: 0, setting, value },
            ];
            for command in commands {
                let result = engine.schedule(0, command);
                assert!(if is_right { result.is_ok() } else { is_refused(result) }, "{command:?}");
            }
        }
        // Free the layer for the next sound.
        engine.schedule(0, Command::Stop { layer: 0 }).unwrap();
        listen(&mut engine, SECOND * 2);
    };
    for (sound, setting, lowest, highest) in [
        ("tone", "hertz", 20.0, 20_000.0),
        ("rain", "intensity", 0.0, 1.0),
        ("rain", "distance", 0.0, 1.0),
        ("crickets", "count", 1.0, 24.0),
        ("crickets", "temperature", 10.0, 35.0),
        ("brown_noise", "brightness", 0.0, 1.0),
        ("brown_noise", "swell", 0.0, 1.0),
        ("wind", "strength", 0.0, 1.0),
        ("wind", "gustiness", 0.0, 1.0),
        ("surf", "size", 0.0, 1.0),
        ("stream", "flow", 0.0, 1.0),
        ("fire", "size", 0.0, 1.0),
        ("fire", "crackle", 0.0, 1.0),
        ("fan", "speed", 0.0, 1.0),
        ("drone", "warmth", 0.0, 1.0),
        ("drone", "movement", 0.0, 1.0),
        ("chimes", "pace", 0.0, 1.0),
        ("chimes", "size", 0.0, 1.0),
        ("strings", "tune", 0.0, 3.0),
        ("strings", "tempo", 40.0, 200.0),
        ("strings", "melody", 0.0, 1.0),
        ("strings", "touch", 0.0, 1.0),
        ("strings", "timing", 0.0, 1.0),
    ] {
        check(sound, setting, lowest, highest);
    }
    for (setting, lowest, highest) in [("pan", -1.0, 1.0), ("echo", 0.0, 1.0), ("loop", 0.0, 600.0)]
    {
        let mut engine = engine_with(&[(0, start(0, sound("noise", &[]), 0.5))]);
        let mut set = |value| engine.schedule(0, Command::Set { layer: 0, setting, value });
        assert_eq!([lowest, highest].map(&mut set), [Ok(()); 2]);
        assert!([lowest - 0.1, highest + 0.1].map(&mut set).iter().all(Result::is_err));
        // It is held to its range even while nothing plays.
        let mut silent = Engine::new(7);
        assert!(
            silent.schedule(0, Command::Set { layer: 0, setting, value: highest + 1.0 }).is_err()
        );
    }
    let refusal = |command| Engine::new(7).schedule(0, command);
    for wrong in [-0.1, 11.1, f32::NAN] {
        let (key, scale) = (wrong, wrong);
        assert_eq!(refusal(Command::SetKey { key }), Err(CommandError::KeyOutOfRange));
        assert_eq!(refusal(Command::SetScale { scale }), Err(CommandError::ScaleOutOfRange));
    }
    assert_eq!([0.0, 11.0].map(|key| refusal(Command::SetKey { key })), [Ok(()); 2]);
    assert_eq!([0.0, 3.0].map(|scale| refusal(Command::SetScale { scale })), [Ok(()); 2]);
}

#[test]
fn a_command_for_now_waits_its_turn_behind_one_already_due() {
    let block = BLOCK_FRAMES as u64;
    let mut engine = engine_with(&[(block, start(0, sound("noise", &[]), 0.5))]);
    listen(&mut engine, BLOCK_FRAMES);
    engine.schedule(0, Command::Stop { layer: 0 }).unwrap();
    assert_eq!(listen(&mut engine, SECOND * 2).last(), Some(&(0.0, 0.0)));
}

#[test]
fn a_full_queue_can_still_stop_a_sound() {
    let mut engine = engine_with(&[(0, start(0, sound("noise", &[]), 1.0))]);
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
fn fades_take_as_long_as_the_host_says() {
    let fade = |seconds| Command::SetFade { seconds };
    let mut engine = engine_with(&[
        (0, fade(0.1)),
        (0, start(0, TONE, 0.8)),
        // This one is for the next, so the fade that is under way keeps its time.
        (0, fade(1.0)),
        (48_000, Command::Stop { layer: 0 }),
        (48_001, fade(0.1)),
        (120_000, start(0, TONE, 0.8)),
    ]);
    let heard = listen(&mut engine, SECOND * 3);
    assert_near(peak(&heard, 1, 10), 0.8);
    assert!(peak(&heard, 14, 16) > 0.3 && peak(&heard, 19, 20) < 0.09);
    assert_eq!(peak(&heard, 21, 25), 0.0);
    assert_near(peak(&heard, 26, 30), 0.8);
    assert!(biggest_step(&heard) < 0.06, "{}", biggest_step(&heard));
    for wrong in [-0.1, 61.0, f32::NAN] {
        assert!(engine.schedule(0, fade(wrong)).is_err());
    }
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
    let first = listen(&mut engine_with(&[(0, start(0, sound("noise", &[]), 1.0))]), SECOND);
    let second = listen(&mut engine_with(&[(0, start(1, sound("noise", &[]), 1.0))]), SECOND);
    assert_ne!(first, second);
}

#[test]
fn a_new_pitch_slides_without_a_click_and_lands_exactly() {
    let hertz = |value| Command::Set { layer: 0, setting: "hertz", value };
    for change in [hertz(440.0), start(0, sound("tone", &[("hertz", 440.0)]), 1.0)] {
        let mut engine = engine_with(&[(0, start(0, TONE, 1.0)), (SECOND as u64 * 2, change)]);
        let heard = listen(&mut engine, SECOND * 13);
        assert!(biggest_step(&heard) <= 440.0 * std::f32::consts::TAU / SAMPLE_RATE as f32 + 1e-4);
        let rises = cycles(&heard[SECOND * 3..]);
        assert!((4_399..=4_401).contains(&rises), "{rises} cycles in ten seconds");
        assert_eq!(engine.refused_starts(), 0);
    }
}

#[test]
fn names_that_mean_nothing_are_refused() {
    let mut engine = engine_with(&[(0, start(0, TONE, 1.0))]);
    let mut refusal = |command| engine.schedule(0, command).unwrap_err().to_string();
    let set = |layer, setting| Command::Set { layer, setting, value: 1.0 };
    assert_eq!(refusal(set(0, "intensity")), "tone has no intensity");
    // It repeats already, and two rounds that are out of step could cancel each other.
    assert_eq!(refusal(set(0, "loop")), "tone has no loop");
    assert_eq!(refusal(start(1, ("kazoo", &[]), 1.0)), "there is no sound called \"kazoo\"");
    assert_eq!(
        refusal(start(1, ("noise", &[("pan", 3.0)]), 1.0)),
        "start takes no pan: start the sound, then set its pan"
    );
    assert_eq!(refusal(start(1, ("tone", &[("loop", 601.0)]), 1.0)), "tone has no loop");
    let long = Command::Set { layer: 0, setting: "loop", value: 601.0 };
    assert_eq!(refusal(long), "tone has no loop");
    let long = "a name that goes on for much longer than any sound has";
    assert_eq!(refusal(start(1, (long, &[]), 1.0)).len(), 26 + 32 + 1);
}

#[test]
fn a_setting_for_a_silent_layer_changes_nothing() {
    let noise = (0, start(0, sound("noise", &[]), 1.0));
    let nobody = Command::Set { layer: 5, setting: "hertz", value: 100.0 };
    let heard = listen(&mut engine_with(&[noise, (600, nobody)]), SECOND);
    assert_eq!(heard, listen(&mut engine_with(&[noise]), SECOND));
}

#[test]
fn a_setting_can_be_sent_ahead_for_a_sound_that_has_yet_to_start() {
    let set = Command::Set { layer: 0, setting: "hertz", value: 440.0 };
    let mut engine = engine_with(&[(500, start(0, TONE, 1.0)), (600, set)]);
    let rises = cycles(&listen(&mut engine, SECOND * 3)[SECOND * 2..]);
    assert!((439..=441).contains(&rises), "{rises} cycles in a second");
}

#[test]
fn a_setting_left_out_has_its_usual_value_or_stays() {
    let rain = |settings| start(0, ("rain", settings), 1.0);
    let usual = rain(&[("intensity", 0.45), ("distance", 0.1)]);
    let heard = |command| listen(&mut engine_with(&[(0, command)]), SECOND);
    assert_eq!(heard(rain(&[])), heard(usual));
    let again = |settings| {
        let first = (0, rain(&[("intensity", 0.9)]));
        listen(&mut engine_with(&[first, (1_000, rain(settings))]), SECOND)
    };
    assert_eq!(again(&[]), again(&[("intensity", 0.9)]));
}

#[test]
fn a_command_elsewhere_does_not_disturb_rain() {
    let rain = (0, start(0, sound("rain", &[("intensity", 0.5), ("distance", 0.0)]), 1.0));
    let alone = listen(&mut engine_with(&[rain]), SECOND);
    let split = listen(&mut engine_with(&[rain, (777, Command::Stop { layer: 4 })]), SECOND);
    assert_eq!(alone, split);
}

#[test]
fn a_dial_turned_back_mid_slide_never_reaches_the_first_pitch() {
    let hertz = |value| Command::Set { layer: 0, setting: "hertz", value };
    let mut engine =
        engine_with(&[(0, start(0, TONE, 1.0)), (96_000, hertz(20_000.0)), (96_010, hertz(220.0))]);
    assert!(biggest_step(&listen(&mut engine, SECOND * 3)) < 0.05);
}

#[test]
fn an_engine_that_starts_over_is_as_good_as_new() {
    let rain = start(1, sound("rain", &[("intensity", 0.7), ("distance", 0.4)]), 0.8);
    let strings = start(0, sound("strings", &[("melody", 0.5), ("tempo", 200.0)]), 0.8);
    let echo = Command::Set { layer: 0, setting: "echo", value: 0.8 };
    let play = |engine: &mut Engine| {
        for command in [strings, rain, echo] {
            engine.schedule(0, command).unwrap();
        }
        listen(engine, SECOND * 3)
    };
    let mut used = engine_with(&[
        (0, start(0, sound("drone", &[]), 1.0)),
        (0, Command::SetKey { key: 7.0 }),
        (0, Command::SetScale { scale: 1.0 }),
        (0, Command::SetSpace { space: 1.0 }),
        (100, Command::SetVolume { volume: 0.2 }),
        (SECOND as u64 * 9, Command::Stop { layer: 0 }),
        // Refused as it falls due, because the drone is still there.
        (200, strings),
    ]);
    play(&mut used);
    assert!(used.refused_starts() > 0);
    used.start_over(9);
    assert_eq!((used.position(), used.refused_starts(), used.broken_layers()), (0, 0, 0));
    assert_eq!(play(&mut used), play(&mut Engine::new(9)));
}
