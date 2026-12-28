use timbrel::{Command, Engine};

use crate::common::{Sound, begin, sound};

use crate::{SECOND, listen, loudness, peak, steps, strength_at};

/// The sounds that never repeat by themselves.
const SOUNDS: [Sound; 12] = [
    ("noise", &[]),
    ("rain", &[("intensity", 0.5), ("distance", 0.5)]),
    ("crickets", &[("count", 12.0), ("temperature", 25.0)]),
    ("brown_noise", &[("brightness", 0.5), ("swell", 1.0)]),
    ("wind", &[("strength", 0.7), ("gustiness", 0.7)]),
    ("surf", &[("size", 0.5)]),
    ("stream", &[("flow", 0.5)]),
    ("fire", &[("size", 0.5), ("crackle", 0.5)]),
    ("fan", &[("speed", 0.5)]),
    ("drone", &[("warmth", 0.5), ("movement", 1.0)]),
    ("chimes", &[("pace", 1.0), ("size", 0.5)]),
    (
        "strings",
        &[("tune", 0.0), ("tempo", 90.0), ("melody", 1.0), ("touch", 1.0), ("timing", 1.0)],
    ),
];

fn set(setting: &'static str, value: f32) -> Command<'static> {
    Command::Set { layer: 0, setting, value }
}

/// Soft enough that the limiter, which remembers, never acts.
fn start_loop(sound: Sound, seconds: f32) -> Engine {
    let mut engine = Engine::new(7);
    engine.schedule(0, begin(0, sound, 0.3)).unwrap();
    engine.schedule(0, set("loop", seconds)).unwrap();
    engine
}

#[test]
fn every_round_after_the_first_is_the_same_to_the_last_bit() {
    for sound in SOUNDS {
        let mut engine = start_loop(sound, 5.0);
        let first = listen(&mut engine, 15);
        let (first, second) = (&first[5 * SECOND..10 * SECOND], &first[10 * SECOND..15 * SECOND]);
        assert!(loudness(first) > -70.0, "{sound:?} is silent");
        assert!(first == second, "{sound:?}");
        let mut later = listen(&mut engine, 15);
        assert!(later.split_off(10 * SECOND) == second, "{sound:?}");
    }
}

/// A round need not be a whole number of blocks.
#[test]
fn a_round_can_have_any_length() {
    let mut engine = start_loop(sound("rain", &[("intensity", 0.5), ("distance", 0.0)]), 1.234_5);
    let round = (1.234_5_f32 * SECOND as f32) as usize;
    let heard = listen(&mut engine, 10);
    // The sound itself has faded in by the second.
    for later in 3..7 {
        assert!(heard[2 * round..3 * round] == heard[later * round..][..round], "{later}");
    }
}

#[test]
fn nothing_clicks_or_fades_where_the_rounds_meet() {
    for sound in SOUNDS {
        let [usual, sharpest] = [0.0, 6.0].map(|seconds| {
            let heard = listen(&mut start_loop(sound, seconds), 26);
            peak(&steps(&steps(&heard[2 * SECOND..], 1), 1))
        });
        assert!(sharpest < 1.6 * usual, "{sound:?}: {sharpest} {usual}");
    }
    // One with no quiet moments of its own.
    let heard = listen(&mut start_loop(sound("noise", &[]), 6.0), 26);
    for moment in heard[2 * SECOND..].chunks(SECOND / 4) {
        assert!((loudness(moment) - loudness(&heard[2 * SECOND..])).abs() < 0.5);
    }
}

#[test]
fn a_loop_can_begin_change_and_end_while_it_plays() {
    let sound = sound("fire", &[("size", 0.5), ("crackle", 0.5)]);
    let mut engine = start_loop(sound, 0.0);
    let usual = peak(&steps(&steps(&listen(&mut engine, 20), 1), 1));
    // The third comes while two rounds are still blending.
    for (seconds, wait) in [(4.0, 9), (2.0, 7), (30.0, 1), (1.0, 3), (0.5, 5)] {
        engine.schedule(0, set("loop", seconds)).unwrap();
        let heard = listen(&mut engine, wait);
        assert!(peak(&steps(&steps(&heard, 1), 1)) < 1.6 * usual, "{seconds}");
    }
    let heard = listen(&mut engine, 12);
    assert!((2..6).all(|later| heard[..SECOND] != heard[later * SECOND..][..SECOND]), "it ended");
}

#[test]
fn a_new_setting_stays_for_every_round_that_follows() {
    let mut engine = start_loop(sound("stream", &[("flow", 0.0)]), 3.0);
    listen(&mut engine, 4);
    engine.schedule(0, set("flow", 1.0)).unwrap();
    listen(&mut engine, 5);
    let after = listen(&mut engine, 3);
    let mut soft = start_loop(sound("stream", &[("flow", 0.0)]), 3.0);
    let before = listen(&mut soft, 12).split_off(9 * SECOND);
    assert!(loudness(&before) + 6.0 < loudness(&after));
    assert!(listen(&mut engine, 3) == after);
}

#[test]
fn the_shortest_loop_is_one_second() {
    let mut engine = start_loop(sound("noise", &[]), 1.0);
    let heard = listen(&mut engine, 6);
    assert!(heard[3 * SECOND..4 * SECOND] == heard[4 * SECOND..5 * SECOND]);
}

#[test]
fn starting_a_sound_again_keeps_its_loop() {
    let sound = sound("stream", &[("flow", 0.5)]);
    let mut engine = start_loop(sound, 2.0);
    listen(&mut engine, 3);
    engine.schedule(0, begin(0, sound, 0.3)).unwrap();
    listen(&mut engine, 5);
    assert!(listen(&mut engine, 2) == listen(&mut engine, 2));
}

#[test]
fn a_new_key_lasts_into_the_rounds_that_follow() {
    let mut engine = start_loop(sound("drone", &[("warmth", 1.0), ("movement", 0.0)]), 10.0);
    listen(&mut engine, 11);
    engine.schedule(0, Command::SetKey { key: 6.0 }).unwrap();
    let low = |heard: &[[f32; 2]]| [65.4, 92.5].map(|hertz| strength_at(hertz, heard, 0));
    listen(&mut engine, 8);
    for _ in 0..3 {
        let [old, new] = low(&listen(&mut engine, 5));
        assert!(new > 10.0 * old, "{old} {new}");
    }
}

#[test]
fn a_setting_changes_at_once_even_where_two_rounds_meet() {
    let mut engine = start_loop(sound("rain", &[("intensity", 1.0), ("distance", 0.0)]), 10.0);
    // The first round has faded out halfway.
    let before = loudness(&listen(&mut engine, 11)[9 * SECOND..]);
    engine.schedule(0, set("intensity", 0.0)).unwrap();
    let after = loudness(&listen(&mut engine, 1)[SECOND * 3 / 10..SECOND / 2]);
    assert!(after + 15.0 < before, "{before} {after}");
}

#[test]
fn a_tone_has_no_loop() {
    let mut engine = Engine::new(7);
    engine.schedule(0, begin(0, sound("tone", &[]), 0.3)).unwrap();
    assert!(engine.schedule(0, set("loop", 2.0)).is_err());
}
