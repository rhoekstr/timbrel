//! What the mixer promises: every sound has a place, all share one echo, and the whole mix
//! never gets too loud.

use timbrel::{BLOCK_FRAMES, Command, Engine, MAX_LAYERS, SAMPLE_RATE, Setting, Sound};

const SECOND: usize = SAMPLE_RATE as usize;
const CEILING: f32 = 0.892;
const TONE: Sound = Sound::Tone { hertz: 440.0 };

fn start(layer: usize, sound: Sound, level: f32) -> Command {
    Command::Start { layer, sound, level }
}

fn set(setting: Setting, value: f32) -> Command {
    Command::Set { layer: 0, setting, value }
}

fn engine_with(commands: &[Command]) -> Engine {
    let mut engine = Engine::new(7);
    tell(&mut engine, commands);
    engine
}

fn tell(engine: &mut Engine, commands: &[Command]) {
    for &command in commands {
        engine.schedule(0, command).unwrap();
    }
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

/// What is heard once every fade is over.
fn settled(commands: &[Command]) -> Vec<[f32; 2]> {
    let mut engine = engine_with(commands);
    listen(&mut engine, 2);
    listen(&mut engine, 4)
}

/// Loudness in decibels of one ear, or of whatever else is in `samples`.
fn loudness(samples: impl Iterator<Item = f32>) -> f32 {
    let (sum, count) =
        samples.fold((0.0, 0), |(sum, count), sample| (sum + f64::from(sample).powi(2), count + 1));
    10.0 * (sum / f64::from(count)).log10() as f32
}

fn ears(heard: &[[f32; 2]]) -> [f32; 2] {
    [0, 1].map(|ear| loudness(heard.iter().map(|frame| frame[ear])))
}

fn both(heard: &[[f32; 2]]) -> f32 {
    loudness(heard.iter().flatten().copied())
}

fn peak(heard: &[[f32; 2]]) -> f32 {
    heard.iter().flatten().fold(0.0, |peak, sample| peak.max(sample.abs()))
}

fn biggest_step(heard: &[[f32; 2]]) -> f32 {
    let steps = heard.windows(2).flat_map(|pair| [0, 1].map(|ear| pair[1][ear] - pair[0][ear]));
    steps.fold(0.0, |most, step| most.max(step.abs()))
}

#[test]
fn a_sound_moves_from_side_to_side_and_keeps_its_loudness() {
    let at = |pan| settled(&[start(0, Sound::Noise, 0.3), set(Setting::Pan, pan)]);
    let middle = both(&at(0.0));
    for pan in [-1.0, -0.5, 0.5, 1.0] {
        let heard = at(pan);
        assert!((both(&heard) - middle).abs() < 0.2, "{pan}");
        let [left, right] = ears(&heard);
        assert_eq!(left > right, pan < 0.0, "{pan}");
    }
    assert!(at(-1.0).iter().all(|frame| frame[1].abs() < 1e-6));
    assert!(at(1.0).iter().all(|frame| frame[0].abs() < 1e-6));
}

#[test]
fn a_far_sound_is_softer_and_duller() {
    let at = |distance| settled(&[start(0, Sound::Noise, 0.3), set(Setting::Distance, distance)]);
    let brightness = |heard: &[[f32; 2]]| {
        let steps = heard.windows(2).map(|pair| pair[1][0] - pair[0][0]);
        loudness(steps) - both(heard)
    };
    let [near, middle, far] = [0.0, 0.5, 1.0].map(at);
    assert!(both(&near) > both(&middle) + 6.0 && both(&middle) > both(&far) + 6.0);
    assert!(brightness(&near) > brightness(&middle) + 3.0);
    assert!(brightness(&middle) > brightness(&far) + 3.0);
}

#[test]
fn an_echo_outlasts_its_sound_and_then_ends() {
    let after_stop = |space| {
        let mut engine = engine_with(&[
            start(0, Sound::Noise, 0.3),
            set(Setting::Echo, 1.0),
            Command::SetSpace { space },
        ]);
        listen(&mut engine, 3);
        tell(&mut engine, &[Command::Stop { layer: 0 }]);
        let heard = listen(&mut engine, 20);
        assert_eq!(peak(&heard[18 * SECOND..]), 0.0, "it never ends");
        both(&heard[2 * SECOND..3 * SECOND])
    };
    let [room, clearing, valley] = [0.0, 0.5, 1.0].map(after_stop);
    assert!(room + 20.0 < clearing && clearing + 10.0 < valley);
}

#[test]
fn an_echo_is_about_as_loud_in_every_space() {
    let echo = |space| {
        // Both have the same noise in them, so what is left is the echo.
        let dry = settled(&[start(0, Sound::Noise, 0.2)]);
        let wet = settled(&[
            start(0, Sound::Noise, 0.2),
            set(Setting::Echo, 1.0),
            Command::SetSpace { space },
        ]);
        let left: Vec<_> = wet.iter().zip(&dry).map(|(w, d)| [w[0] - d[0], w[1] - d[1]]).collect();
        both(&left) - both(&dry)
    };
    for space in [0.0, 0.25, 0.5, 0.75, 1.0] {
        let share = echo(space);
        assert!((-9.0..0.0).contains(&share), "{share} dB at {space}");
    }
}

#[test]
fn a_mix_under_the_ceiling_is_untouched() {
    let [quiet, louder] = [0.1, 0.2].map(|level| settled(&[start(0, Sound::Noise, level)]));
    for (quiet, louder) in quiet.iter().zip(&louder) {
        assert!((quiet[0] * 2.0 - louder[0]).abs() < 1e-6);
    }
}

#[test]
fn everything_at_full_stays_under_the_ceiling() {
    let sounds = [
        Sound::Rain { intensity: 1.0, distance: 0.0 },
        Sound::Noise,
        TONE,
        Sound::Crickets { count: 24.0, temperature: 35.0 },
        Sound::BrownNoise { brightness: 0.0, swell: 0.0 },
    ];
    let mut engine = engine_with(&[Command::SetSpace { space: 1.0 }]);
    for layer in 0..MAX_LAYERS {
        tell(
            &mut engine,
            &[
                start(layer, sounds[layer % sounds.len()], 1.0),
                Command::Set { layer, setting: Setting::Echo, value: 1.0 },
            ],
        );
    }
    let heard = listen(&mut engine, 20);
    assert!(peak(&heard) < CEILING);
    // Turned down, not cut off: flat tops would bring the loudness up near the ceiling.
    assert!(both(&heard[10 * SECOND..]) < -8.0);
    assert_eq!(engine.broken_layers(), 0);
}

#[test]
fn the_limiter_lets_go_again() {
    let quiet = start(0, Sound::Noise, 0.2);
    let mut engine = engine_with(&[quiet, start(1, TONE, 1.0), start(2, TONE, 1.0)]);
    assert!(peak(&listen(&mut engine, 4)) < CEILING);
    tell(&mut engine, &[Command::Stop { layer: 1 }, Command::Stop { layer: 2 }]);
    listen(&mut engine, 6);
    let expected = both(&settled(&[quiet]));
    assert!((both(&listen(&mut engine, 2)) - expected).abs() < 0.1);
}

#[test]
fn volume_turns_down_everything_even_the_echo() {
    let mut engine = engine_with(&[
        start(0, Sound::Noise, 0.2),
        set(Setting::Echo, 1.0),
        set(Setting::Pan, 0.3),
    ]);
    listen(&mut engine, 3);
    let before = both(&listen(&mut engine, 2));
    tell(&mut engine, &[Command::SetVolume { volume: 0.5 }]);
    listen(&mut engine, 1);
    assert!((before - 6.0 - both(&listen(&mut engine, 2))).abs() < 0.3);
    tell(&mut engine, &[Command::SetVolume { volume: 0.0 }]);
    listen(&mut engine, 1);
    assert_eq!(peak(&listen(&mut engine, 1)), 0.0);
}

#[test]
fn no_control_clicks() {
    let mut engine = engine_with(&[start(0, TONE, 0.4)]);
    let usual = biggest_step(&listen(&mut engine, 3));
    let changes = [
        set(Setting::Echo, 1.0),
        set(Setting::Pan, -1.0),
        set(Setting::Pan, 1.0),
        set(Setting::Distance, 1.0),
        Command::SetSpace { space: 1.0 },
        Command::SetSpace { space: 0.0 },
        set(Setting::Distance, 0.0),
        set(Setting::Pan, 0.0),
        set(Setting::Echo, 0.0),
        Command::SetVolume { volume: 0.1 },
        Command::SetVolume { volume: 1.0 },
    ];
    for change in changes {
        tell(&mut engine, &[change]);
        let step = biggest_step(&listen(&mut engine, 1));
        // Panned to one side, that ear hears both sides of the tone, and the echo adds to it.
        assert!(step < usual * 3.0, "{change:?} takes a step of {step}, not {usual}");
    }
}

#[test]
fn bad_numbers_are_refused_with_a_reason() {
    let refused = |command| Engine::new(7).schedule(0, command).unwrap_err().to_string();
    for wrong in [-0.1, 1.1, f32::NAN, f32::INFINITY] {
        assert_eq!(refused(Command::SetVolume { volume: wrong }), "volume must be from 0 to 1");
        assert_eq!(refused(Command::SetSpace { space: wrong }), "space must be from 0 to 1");
        assert_eq!(refused(set(Setting::Echo, wrong)), "echo must be from 0 to 1");
    }
    assert_eq!(refused(set(Setting::Pan, -1.1)), "pan must be from -1 to 1");
}
