use timbrel::{Command, Engine};

use crate::common::{begin, sound};

use crate::{SECOND, brightness, listen, loudness, peak, start, steps, strength_at};

#[test]
fn the_key_sets_the_pitch() {
    // A low C, and the A above it.
    for (key, hertz, other) in [(0.0, 65.4, 110.0), (9.0, 110.0, 65.4)] {
        let mut engine = Engine::new(7);
        engine.schedule(0, Command::SetKey { key }).unwrap();
        let sound = sound("drone", &[("warmth", 0.5), ("movement", 0.0)]);
        engine.schedule(0, begin(0, sound, 1.0)).unwrap();
        listen(&mut engine, 2);
        let heard = listen(&mut engine, 1);
        for ear in [0, 1] {
            let [strength, other] = [hertz, other].map(|hertz| strength_at(hertz, &heard, ear));
            assert!(strength > 0.01 && strength > 20.0 * other, "{key} {ear}: {strength} {other}");
        }
        // The two are never quite in tune.
        assert!(heard.iter().any(|[left, right]| left != right));
    }
}

/// Sliding there would sound like a siren.
#[test]
fn a_new_key_fades_in_without_a_slide() {
    let (mut engine, before) = start(sound("drone", &[("warmth", 1.0), ("movement", 0.0)]), 1);
    engine.schedule(0, Command::SetKey { key: 11.0 }).unwrap();
    // Between a low C and the B above it, and in neither chord.
    let between = strength_at(80.0, &listen(&mut engine, 1), 0);
    assert!(between < 0.02 * strength_at(65.4, &before, 0), "{between}");
    listen(&mut engine, 5);
    let after = listen(&mut engine, 1);
    assert!(strength_at(123.5, &after, 0) > 20.0 * strength_at(65.4, &after, 0));
}

/// A phone has one speaker, and there the two tones of a note could cancel.
#[test]
fn no_note_vanishes_on_one_speaker() {
    let heard = start(sound("drone", &[("warmth", 0.5), ("movement", 0.3)]), 120).1;
    let together: Vec<_> =
        heard[5 * SECOND..].iter().map(|[left, right]| [left + right; 2]).collect();
    let root = together.chunks(SECOND).map(|second| strength_at(65.4, second, 0));
    let [weakest, strongest] = [f64::min, f64::max].map(|pick| root.clone().reduce(pick).unwrap());
    assert!(weakest > 0.1 * strongest, "{weakest} {strongest}");
}

#[test]
fn a_mellow_drone_has_fewer_highs() {
    let [bright, mellow] = [0.0, 1.0].map(|warmth| {
        brightness(&start(sound("drone", &[("warmth", warmth), ("movement", 0.5)]), 10).1)
    });
    assert!(mellow + 4.0 < bright, "{mellow} {bright}");
}

#[test]
fn movement_makes_it_swell() {
    let [still, moving] = [0.0, 1.0].map(|movement| {
        let heard = start(sound("drone", &[("warmth", 0.0), ("movement", movement)]), 120).1;
        assert!(peak(&heard) < 0.9);
        let moments: Vec<_> = heard.chunks(SECOND / 2).map(loudness).collect();
        let [low, high] =
            [f32::min, f32::max].map(|pick| moments.iter().copied().reduce(pick).unwrap());
        assert!(low > -45.0, "never silent: {low}");
        high - low
    });
    assert!(moving > still + 3.0, "{moving} {still}");
}

#[test]
fn changes_are_smooth() {
    let set = |setting, value| Command::Set { layer: 0, setting, value };
    for change in [Command::SetKey { key: 11.0 }, set("warmth", 0.0), set("movement", 1.0)] {
        let (mut engine, _) = start(sound("drone", &[("warmth", 1.0), ("movement", 0.0)]), 2);
        engine.schedule(0, change).unwrap();
        let [during, after] =
            [1, 5].map(|seconds| peak(&steps(&steps(&listen(&mut engine, seconds), 1), 1)));
        assert!(during < 1.6 * after + 1e-4, "{change:?}: {during} {after}");
    }
}
