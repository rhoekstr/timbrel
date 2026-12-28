use timbrel::{Command, Engine};

use crate::common::{Sound, begin, sound};

use crate::{SECOND, brightness, listen, loudness, peak, start, steps, strength_at};

fn strings(melody: f32, touch: f32, timing: f32) -> Sound {
    sound(
        "strings",
        &[
            ("tune", 3.0),
            ("tempo", 120.0),
            ("melody", melody),
            ("touch", touch),
            ("timing", timing),
        ],
    )
}

fn play(sound: Sound) -> Engine {
    let mut engine = Engine::new(7);
    engine.schedule(0, begin(0, sound, 0.5)).unwrap();
    engine
}

#[test]
fn with_nothing_left_to_chance_every_round_is_the_same_to_the_last_bit() {
    // In most of these a round is not a whole number of blocks, or even of frames.
    for (tune, tempo) in [(0.0, 173.0), (1.0, 40.0), (2.0, 97.0), (3.0, 200.0)] {
        let sound = sound(
            "strings",
            &[("tune", tune), ("tempo", tempo), ("melody", 0.0), ("touch", 0.0), ("timing", 0.0)],
        );
        let mut engine = play(sound);
        listen(&mut engine, 2);
        let round = (16.0 * 30.0 * SECOND as f32 / tempo).round() as usize;
        let heard = listen(&mut engine, 60 * round / SECOND + 1);
        for (index, later) in heard.chunks_exact(round).enumerate().skip(2) {
            assert!(later == &heard[round..2 * round], "tune {tune}, round {index}");
        }
        assert!(loudness(&heard[..round]) > -40.0);
    }
}

#[test]
fn each_control_changes_the_next_rounds() {
    let round = 4 * SECOND;
    for (control, sound) in
        [strings(1.0, 0.0, 0.0), strings(0.0, 1.0, 0.0), strings(0.0, 0.0, 1.0)].iter().enumerate()
    {
        let mut engine = play(*sound);
        listen(&mut engine, 1);
        let heard = listen(&mut engine, 12);
        assert!(heard[round..2 * round] != heard[2 * round..], "control {control}");
    }
}

/// In any key and scale, with every note free to change.
#[test]
fn every_note_belongs_to_the_scale() {
    // C, D, E, G and A, and what lies between them. In E flat minor they are five others.
    for (key, scale, first, inside) in
        [(0.0, 0.0, 261.626, [0, 2, 4, 7, 9]), (3.0, 1.0, 311.127, [0, 3, 5, 7, 10])]
    {
        let mut engine = play(strings(1.0, 0.0, 0.0));
        engine.schedule(0, Command::SetKey { key }).unwrap();
        engine.schedule(0, Command::SetScale { scale }).unwrap();
        let heard = listen(&mut engine, 40);
        let strength = |half_steps: i32| {
            strength_at(first * 2_f64.powf(f64::from(half_steps) / 12.0), &heard, 0)
        };
        let (mut weakest_inside, mut strongest_outside) = (f64::MAX, 0.0_f64);
        for half_step in 0..12 {
            if inside.contains(&half_step) {
                weakest_inside = weakest_inside.min(strength(half_step));
            } else {
                strongest_outside = strongest_outside.max(strength(half_step));
            }
        }
        assert!(
            weakest_inside > 3.0 * strongest_outside,
            "key {key}: {weakest_inside} {strongest_outside}"
        );
    }
}

#[test]
fn every_fourth_round_is_the_tune_as_written() {
    let round = 4 * SECOND;
    let [written, changed] = [0.0, 1.0].map(|melody| {
        let mut engine = play(strings(melody, 0.0, 0.0));
        listen(&mut engine, 1);
        listen(&mut engine, 40)
    });
    let is_same = |index: usize| {
        // By the last two notes, no string still rings with the round before.
        let span = index * round + round * 7 / 8..(index + 1) * round;
        written[span.clone()] == changed[span]
    };
    assert!([4, 8].into_iter().all(is_same));
    assert!([1, 2, 3, 5, 6, 7].into_iter().all(|index| !is_same(index)));
}

#[test]
fn no_change_clicks() {
    // A lively player, whose plucks are the sharpest.
    let usual = peak(&steps(&steps(&start(strings(0.0, 0.5, 0.0), 16).1, 1), 1));
    let (mut engine, _) = start(strings(0.0, 0.0, 0.0), 1);
    let set = |setting, value| Command::Set { layer: 0, setting, value };
    for change in [
        set("tune", 1.0),
        set("tempo", 200.0),
        set("timing", 1.0),
        set("melody", 1.0),
        set("touch", 0.5),
        Command::SetKey { key: 7.0 },
        Command::SetScale { scale: 3.0 },
        set("tempo", 40.0),
        set("tune", 2.0),
    ] {
        engine.schedule(0, change).unwrap();
        let heard = listen(&mut engine, 6);
        assert!(peak(&heard) < 0.9);
        assert!(peak(&steps(&steps(&heard, 1), 1)) < 1.5 * usual, "{change:?}");
    }
}

#[test]
fn a_string_is_bright_when_plucked_and_mellows_as_it_rings() {
    // The slow tune, whose first note rings alone for half a second.
    let sound = sound(
        "strings",
        &[("tune", 2.0), ("tempo", 40.0), ("melody", 0.0), ("touch", 0.0), ("timing", 0.0)],
    );
    let mut engine = play(sound);
    listen(&mut engine, 1);
    let heard = listen(&mut engine, 2);
    let [early, late] =
        [0.05, 1.5].map(|at: f32| &heard[(at * SECOND as f32) as usize..][..SECOND / 10]);
    assert!(brightness(late) + 3.0 < brightness(early));
    assert!(loudness(late) + 6.0 < loudness(early));
    assert!(peak(&heard) > 0.05);
}
