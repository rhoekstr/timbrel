use timbrel::{Command, Engine};

use crate::common::{begin, sound};

use crate::{SECOND, brightness, listen, loudness, peak, start, steps};

/// When something is struck: the first of the moments that are much louder than the one before.
fn strikes(heard: &[[f32; 2]]) -> Vec<usize> {
    let moments: Vec<_> = heard.chunks(SECOND / 50).map(loudness).collect();
    let rises = |at: usize| moments[at] > moments[at - 1] + 1.5;
    // The rise of one strike can take two moments.
    (2..moments.len()).filter(|&at| rises(at) && !rises(at - 1) && moments[at] > -60.0).collect()
}

#[test]
fn a_faster_pace_strikes_more_often() {
    let [slow, usual, fast] = [0.0, 0.5, 1.0].map(|pace| {
        strikes(&start(sound("chimes", &[("pace", pace), ("size", 0.0)]), 120).1).len()
    });
    assert!(slow >= 4, "{slow}");
    assert!(2 * slow < usual && 3 * usual < 2 * fast, "{slow} {usual} {fast}");
}

#[test]
fn some_come_in_flurries_and_some_alone() {
    let struck = strikes(&start(sound("chimes", &[("pace", 0.6), ("size", 0.0)]), 120).1);
    let mut waits: Vec<_> = struck.windows(2).map(|pair| pair[1] - pair[0]).collect();
    waits.sort_unstable();
    let count = waits.len();
    assert!(count > 20 && waits[count * 9 / 10] > 8 * waits[count / 10], "{waits:?}");
}

#[test]
fn bowls_are_lower_and_ring_longer() {
    let [small, big] =
        [0.0, 1.0].map(|size| start(sound("chimes", &[("pace", 0.0), ("size", size)]), 60).1);
    assert!(brightness(&big) + 10.0 < brightness(&small));
    let quietest =
        |heard: &[[f32; 2]]| heard.chunks(SECOND).map(loudness).reduce(f32::min).unwrap();
    assert!(quietest(&small) + 20.0 < quietest(&big));
}

#[test]
fn each_scale_has_its_own_notes() {
    let heard = [0.0, 1.0, 2.0, 3.0].map(|scale| {
        let mut engine = Engine::new(7);
        engine.schedule(0, Command::SetScale { scale }).unwrap();
        let sound = sound("chimes", &[("pace", 1.0), ("size", 0.0)]);
        engine.schedule(0, begin(0, sound, 1.0)).unwrap();
        listen(&mut engine, 20)
    });
    for (index, one) in heard.iter().enumerate() {
        assert!(heard[..index].iter().all(|other| one != other), "{index}");
    }
}

#[test]
fn a_faster_pace_is_heard_at_once() {
    let (mut engine, _) = start(sound("chimes", &[("pace", 0.0), ("size", 0.0)]), 1);
    let windy = Command::Set { layer: 0, setting: "pace", value: 1.0 };
    engine.schedule(0, windy).unwrap();
    assert!(strikes(&listen(&mut engine, 3)).len() > 1);
}

/// A strike is quick, but it never jumps. Nor does changing the metal while it rings.
#[test]
fn nothing_clicks() {
    let (mut engine, _) = start(sound("chimes", &[("pace", 1.0), ("size", 0.0)]), 5);
    let usual = peak(&steps(&listen(&mut engine, 30), 1));
    assert!(usual < 0.35, "{usual}");
    let size = |value| Command::Set { layer: 0, setting: "size", value };
    for change in [
        size(1.0),
        Command::SetScale { scale: 3.0 },
        size(0.0),
        Command::SetKey { key: 11.0 },
        size(0.5),
        Command::SetScale { scale: 0.0 },
    ] {
        engine.schedule(0, change).unwrap();
        let heard = listen(&mut engine, 10);
        assert!(peak(&heard) < 1.0);
        assert!(peak(&steps(&heard, 1)) < 1.1 * usual);
    }
}
