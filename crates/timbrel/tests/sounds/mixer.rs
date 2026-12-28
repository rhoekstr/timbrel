//! What the mixer promises: every sound has a place, all share one echo, and the whole mix
//! never gets too loud.

use std::time::Instant;

use timbrel::{BLOCK_FRAMES, Command, Engine, USUAL_LAYERS};

use crate::common::{Sound, begin as start, sound};

use crate::{SECOND, brightness, listen, loudness, peak, steps};

/// The limiter holds the mix to 0.891. This leaves room for rounding.
const CEILING: f32 = 0.892;
const TONE: Sound = ("tone", &[("hertz", 440.0)]);

fn set(setting: &'static str, value: f32) -> Command<'static> {
    Command::Set { layer: 0, setting, value }
}

fn engine_with(commands: &[Command<'static>]) -> Engine {
    let mut engine = Engine::new(7);
    tell(&mut engine, commands);
    engine
}

fn tell(engine: &mut Engine, commands: &[Command<'static>]) {
    for &command in commands {
        engine.schedule(0, command).unwrap();
    }
}

/// Listens for a second while `change` lands inside the first block. Had it landed on the
/// first frame, a jump there would have had nothing before it to stand out from. And a tone
/// of 440 Hz crosses zero on every whole second, but is at its peak 27 frames later.
fn listen_through(engine: &mut Engine, change: Command) -> Vec<[f32; 2]> {
    engine.schedule(engine.position() + 27, change).unwrap();
    listen(engine, 1)
}

/// What is heard once every fade is over.
fn settled(commands: &[Command<'static>]) -> Vec<[f32; 2]> {
    let mut engine = engine_with(commands);
    listen(&mut engine, 2);
    listen(&mut engine, 4)
}

#[test]
fn a_sound_moves_from_side_to_side_and_keeps_its_loudness() {
    let at = |pan| settled(&[start(0, sound("noise", &[]), 0.3), set("pan", pan)]);
    let middle = loudness(&at(0.0));
    for pan in [-1.0, -0.5, 0.5, 1.0] {
        let heard = at(pan);
        assert!((loudness(&heard) - middle).abs() < 0.2, "{pan}");
        let [left, right] = [0, 1]
            .map(|ear| loudness(&heard.iter().map(|frame| [frame[ear]; 2]).collect::<Vec<_>>()));
        assert_eq!(left > right, pan < 0.0, "{pan}");
    }
    assert!(at(-1.0).iter().all(|frame| frame[1].abs() < 1e-6));
    assert!(at(1.0).iter().all(|frame| frame[0].abs() < 1e-6));
}

#[test]
fn a_far_sound_is_softer_and_duller() {
    let at = |distance| settled(&[start(0, sound("noise", &[]), 0.3), set("distance", distance)]);
    let [near, middle, far] = [0.0, 0.5, 1.0].map(at);
    assert!(loudness(&near) > loudness(&middle) + 6.0 && loudness(&middle) > loudness(&far) + 6.0);
    assert!(brightness(&near) > brightness(&middle) + 3.0);
    assert!(brightness(&middle) > brightness(&far) + 3.0);
}

#[test]
fn a_far_sound_echoes_by_itself_and_a_near_one_does_not() {
    let after_stop = |distance| {
        let mut engine =
            engine_with(&[start(0, sound("noise", &[]), 0.3), set("distance", distance)]);
        listen(&mut engine, 3);
        tell(&mut engine, &[Command::Stop { layer: 0 }]);
        listen(&mut engine, 2);
        peak(&listen(&mut engine, 1))
    };
    assert_eq!(after_stop(0.0), 0.0);
    assert!(after_stop(1.0) > 0.0);
}

#[test]
fn an_echo_outlasts_its_sound_and_then_ends() {
    let after_stop = |space| {
        let mut engine = engine_with(&[
            start(0, sound("noise", &[]), 0.3),
            set("echo", 1.0),
            Command::SetSpace { space },
        ]);
        listen(&mut engine, 3);
        tell(&mut engine, &[Command::Stop { layer: 0 }]);
        let heard = listen(&mut engine, 20);
        assert_eq!(peak(&heard[18 * SECOND..]), 0.0, "it never ends");
        loudness(&heard[2 * SECOND..3 * SECOND])
    };
    let [room, clearing, valley] = [0.0, 0.5, 1.0].map(after_stop);
    assert!(room + 20.0 < clearing && clearing + 10.0 < valley);
}

#[test]
fn an_echo_is_about_as_loud_in_every_space() {
    let share_of_echo = |space| {
        // Both have the same noise in them, so the difference is the echo.
        let dry = settled(&[start(0, sound("noise", &[]), 0.2)]);
        let wet = settled(&[
            start(0, sound("noise", &[]), 0.2),
            set("echo", 1.0),
            Command::SetSpace { space },
        ]);
        let echo: Vec<_> = wet.iter().zip(&dry).map(|(w, d)| [w[0] - d[0], w[1] - d[1]]).collect();
        loudness(&echo) - loudness(&dry)
    };
    for space in [0.0, 0.25, 0.5, 0.75, 1.0] {
        let share = share_of_echo(space);
        assert!((-7.0..-4.0).contains(&share), "{share} dB at {space}");
    }
}

#[test]
fn everything_at_full_stays_under_the_ceiling() {
    let sounds = [
        sound("rain", &[("intensity", 1.0), ("distance", 0.0)]),
        sound("noise", &[]),
        TONE,
        sound("crickets", &[("count", 24.0), ("temperature", 35.0)]),
        sound("brown_noise", &[("brightness", 0.0), ("swell", 0.0)]),
    ];
    let mut engine = engine_with(&[Command::SetSpace { space: 1.0 }]);
    for layer in 0..USUAL_LAYERS {
        tell(
            &mut engine,
            &[
                start(layer, sounds[layer % sounds.len()], 1.0),
                Command::Set { layer, setting: "echo", value: 1.0 },
            ],
        );
    }
    let heard = listen(&mut engine, 20);
    assert!(peak(&heard) < CEILING);
    // Turned down, not cut off: with flat tops, many samples would be at the very top.
    let steady = &heard[10 * SECOND..];
    let top = 0.99 * peak(steady);
    let at_the_top = steady.as_flattened().iter().filter(|sample| sample.abs() > top).count();
    assert!(at_the_top < steady.len() / 1_000, "{at_the_top}");
    assert_eq!(engine.broken_layers(), 0);
}

#[test]
fn the_limiter_lets_go_again() {
    let quiet = start(0, sound("noise", &[]), 0.2);
    let mut engine = engine_with(&[quiet, start(1, TONE, 1.0), start(2, TONE, 1.0)]);
    assert!(peak(&listen(&mut engine, 4)) < CEILING);
    tell(&mut engine, &[Command::Stop { layer: 1 }, Command::Stop { layer: 2 }]);
    listen(&mut engine, 6);
    let expected = loudness(&settled(&[quiet]));
    assert!((loudness(&listen(&mut engine, 2)) - expected).abs() < 0.1);
}

#[test]
fn volume_turns_down_everything_even_the_echo() {
    let mut engine =
        engine_with(&[start(0, sound("noise", &[]), 0.2), set("echo", 1.0), set("pan", 0.3)]);
    listen(&mut engine, 3);
    let before = loudness(&listen(&mut engine, 2));
    tell(&mut engine, &[Command::SetVolume { volume: 0.5 }]);
    listen(&mut engine, 1);
    assert!((before - 6.0 - loudness(&listen(&mut engine, 2))).abs() < 0.3);
    tell(&mut engine, &[Command::SetVolume { volume: 0.0 }]);
    listen(&mut engine, 1);
    assert_eq!(peak(&listen(&mut engine, 1)), 0.0);
}

#[test]
fn no_control_clicks() {
    let mut engine = engine_with(&[start(0, TONE, 0.4)]);
    let usual = peak(&steps(&listen(&mut engine, 3), 1));
    let changes = [
        set("echo", 1.0),
        set("pan", -1.0),
        set("pan", 1.0),
        set("distance", 1.0),
        Command::SetSpace { space: 1.0 },
        Command::SetSpace { space: 0.0 },
        set("distance", 0.0),
        set("pan", 0.0),
        set("echo", 0.0),
        Command::SetVolume { volume: 0.1 },
        Command::SetVolume { volume: 1.0 },
    ];
    for change in changes {
        let step = peak(&steps(&listen_through(&mut engine, change), 1));
        // Panned to one side, that ear hears both sides of the tone, and the echo adds to it.
        assert!(step < usual * 3.0, "{change:?} takes a step of {step}, not {usual}");
    }
}

/// The sharpest bend in the sound. A jump of any size is a bend that sharp, and in a deep
/// tone, which hardly bends at all, even a small one shows.
fn sharpest_bend(heard: &[[f32; 2]]) -> f32 {
    let bends = heard
        .windows(3)
        .flat_map(|three| [0, 1].map(|ear| three[2][ear] - 2.0 * three[1][ear] + three[0][ear]));
    bends.fold(0.0, |most, bend| most.max(bend.abs()))
}

#[test]
fn no_control_makes_a_small_jump_either() {
    let deep = start(0, sound("tone", &[("hertz", 61.0)]), 0.3);
    let changes = [
        set("pan", -1.0),
        set("pan", 1.0),
        set("pan", 0.0),
        set("echo", 1.0),
        set("distance", 1.0),
        set("distance", 0.0),
        Command::SetVolume { volume: 0.0 },
        Command::SetVolume { volume: 1.0 },
    ];
    let mut engine = engine_with(&[deep]);
    listen(&mut engine, 2);
    // The tone is at another point of its wave each time round.
    for _ in 0..4 {
        for change in changes {
            let bend = sharpest_bend(&listen_through(&mut engine, change));
            assert!(bend < 0.000_3, "{change:?} bends the sound by {bend}");
        }
        tell(&mut engine, &[set("echo", 0.0)]);
        listen(&mut engine, 1);
    }
}

#[test]
fn a_sound_started_again_stays_in_its_place() {
    let noise = start(0, sound("noise", &[]), 0.3);
    let mut engine = engine_with(&[noise, set("pan", -1.0)]);
    listen(&mut engine, 2);
    tell(&mut engine, &[noise]);
    assert!(listen(&mut engine, 1).iter().all(|frame| frame[1].abs() < 1e-6));
}

#[test]
fn a_sound_too_soft_to_echo_takes_no_longer() {
    // The fastest of many blocks, so that whatever else the computer does stays out of it.
    let fastest = |level| {
        let mut engine = engine_with(&[start(0, sound("noise", &[]), level), set("echo", 1.0)]);
        listen(&mut engine, 2);
        let blocks = (0..500).map(|_| {
            let began = Instant::now();
            engine.render(&mut [0.0; BLOCK_FRAMES], &mut [0.0; BLOCK_FRAMES]);
            began.elapsed()
        });
        blocks.min().unwrap()
    };
    let (usual, soft) = (fastest(0.3), fastest(1e-9));
    assert!(soft < usual * 5, "{soft:?} for a block, not {usual:?}");
}
