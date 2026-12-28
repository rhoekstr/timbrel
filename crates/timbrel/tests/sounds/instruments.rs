use timbrel::{Command, Engine};

use crate::common::{begin, sound};

use crate::{SECOND, listen, loudness, peak, strength_at};

const LAST_KEY: f32 = 523.25;

/// Those that play a pitch.
const PITCHED: [&str; 11] = [
    "piano",
    "electric_piano",
    "organ",
    "guitar",
    "bass",
    "violin",
    "flute",
    "clarinet",
    "bell",
    "marimba",
    "pad",
];

/// What an instrument does with these notes, all at once and each for half a second. It is a
/// tenth as loud as usual, so that the limiter has nothing to hide.
fn play(name: &'static str, notes: &[f32], force: f32, seconds: usize) -> Vec<[f32; 2]> {
    let mut engine = Box::new(Engine::new(7));
    engine.schedule(0, Command::SetVolume { volume: 0.1 }).unwrap();
    engine.schedule(0, begin(0, sound(name, &[]), 1.0)).unwrap();
    // The volume takes a moment to get there.
    listen(&mut engine, 1);
    let now = engine.position();
    for &hertz in notes {
        engine.schedule(now, Command::PlayNote { layer: 0, hertz, force, seconds: 0.5 }).unwrap();
    }
    listen(&mut engine, seconds)
}

#[test]
fn a_note_is_in_tune() {
    for name in PITCHED {
        for hertz in [130.81, 261.63, LAST_KEY] {
            let heard = play(name, &[hertz], 0.7, 1);
            // A semitone to either side
            let [below, there, above] = [0.944, 1.0, 1.059]
                .map(|ratio| strength_at(f64::from(hertz) * ratio, &heard[..SECOND / 2], 0));
            assert!(there > 2.0 * below.max(above), "{name} {hertz}: {below} {there} {above}");
        }
    }
}

/// Not on an organ, whose pipes hardly know how a key was hit.
#[test]
fn a_harder_note_is_louder() {
    for name in PITCHED.into_iter().chain(["drums"]).filter(|name| *name != "organ") {
        let [soft, hard] = [0.2, 1.0].map(|force| loudness(&play(name, &[261.63], force, 1)));
        assert!(soft + 6.0 < hard, "{name} {soft} {hard}");
    }
}

/// A chord of four, as hard as it can be, is loud and still leaves the limiter alone.
#[test]
fn a_loud_chord_fits() {
    for name in PITCHED.into_iter().chain(["drums"]) {
        let peak = 10.0 * peak(&play(name, &[261.63, 329.63, 392.0, LAST_KEY], 1.0, 2));
        assert!((0.25..1.1).contains(&peak), "{name} {peak}");
    }
}

#[test]
fn every_note_ends() {
    for name in PITCHED.into_iter().chain(["drums"]) {
        let heard = play(name, &[130.81, LAST_KEY], 1.0, 30);
        assert!(heard[29 * SECOND..].iter().flatten().all(|&sample| sample == 0.0), "{name}");
    }
}

/// An octave above the last key of a real piano. Only a guitar and a bass are too dull for it.
#[test]
fn a_very_high_note_sounds() {
    for name in PITCHED.into_iter().filter(|name| !["guitar", "bass"].contains(name)) {
        for force in [0.3, 1.0] {
            let peak = peak(&play(name, &[8_000.0], force, 1));
            assert!(peak > 0.0001, "{name} {force}: {peak}");
        }
    }
}

/// Once all its strings or bars ring, the next note takes one of them. That must not click.
#[test]
fn a_voice_is_taken_gently() {
    for name in ["piano", "electric_piano", "guitar", "bass", "bell", "marimba"] {
        let mut engine = Box::new(Engine::new(7));
        engine.schedule(0, Command::SetVolume { volume: 0.1 }).unwrap();
        engine.schedule(0, begin(0, sound(name, &[]), 1.0)).unwrap();
        listen(&mut engine, 1);
        let now = engine.position();
        let mut note = |at, hertz, force| {
            engine
                .schedule(at, Command::PlayNote { layer: 0, hertz, force, seconds: 9.0 })
                .unwrap();
        };
        for index in 0..10_u8 {
            note(now + 960 * u64::from(index), 110.0 * (1.0 + 0.19 * f32::from(index)), 1.0);
        }
        // One without force, so that all there is to hear is how the old one goes
        let taken = SECOND / 2;
        note(now + taken as u64, 880.0, 0.0);
        let heard = listen(&mut engine, 1);
        let sharpest = |part: &[[f32; 2]]| {
            let corner = |x: &[[f32; 2]]| (x[2][0] - 2.0 * x[1][0] + x[0][0]).abs();
            part.windows(3).map(corner).fold(0.0, f32::max)
        };
        let [ringing, going] =
            [taken - 2_400..taken, taken..taken + 480].map(|part| sharpest(&heard[part]));
        assert!(going < 2.5 * ringing, "{name}: {ringing} {going}");
    }
}

/// Each pair of keys is a drum of its own.
#[test]
fn the_drums_differ() {
    let drums = [261.63, 293.66, 329.63, 369.99, 415.3, 466.16, LAST_KEY]
        .map(|hertz| loudness(&play("drums", &[hertz], 0.7, 1)));
    for (index, drum) in drums.iter().enumerate() {
        assert!(drum.is_finite(), "{index} is silent");
        assert!(!drums[..index].contains(drum), "{index} is there twice");
    }
}
