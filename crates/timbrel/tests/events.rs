//! When things happen in the built-in sounds. Each file is changed to make one click for every
//! event instead of its sound, so that the clicks can be timed.

use timbrel::{BLOCK_FRAMES, BUILT_IN_SOUNDS, Command, Engine};

const SAMPLES: f64 = 48_000.0;

/// The sample number and the height of each click. `play` is the line of the voice to change, and
/// `click` says how high it is.
fn clicks(
    name: &str,
    play: &str,
    click: &str,
    settings: &[(&str, f32)],
    seconds: usize,
) -> Vec<(usize, f32)> {
    let (_, file) = BUILT_IN_SOUNDS.into_iter().find(|(known, _)| *known == name).unwrap();
    assert_eq!(file.matches(play).count(), 1, "{name} has changed");
    let click = format!("\"out = pair(if(line(1, -1) == 1, {click}, 0), 0)\"");
    let mut engine = Engine::new(7);
    // What the sound itself plays makes way for the clicks.
    let file = file.replace(play, &click).replace("\"out += ", "\"out = pair(0, 0)\", \"out += ");
    engine.add_sound(file.as_bytes()).unwrap();
    engine.schedule(0, Command::Start { layer: 0, sound: name, settings, level: 1.0 }).unwrap();
    let mut found = Vec::new();
    for block in 0..seconds * 375 {
        let (mut left, mut right) = ([0.0; BLOCK_FRAMES], [0.0; BLOCK_FRAMES]);
        engine.render(&mut left, &mut right);
        let heard = left.into_iter().enumerate().filter(|(_, sample)| *sample > 0.0);
        found.extend(heard.map(|(frame, sample)| (block * BLOCK_FRAMES + frame, sample)));
    }
    found
}

/// When each note of the melody is plucked, in seconds.
fn notes(timing: f32, seconds: usize) -> Vec<f64> {
    let settings = [("tempo", 120.0), ("melody", 0.0), ("touch", 0.0), ("timing", timing)];
    let play = "\"out = rings(touch(touch_seconds)) * fade * ears\"";
    // The strings after the eighth are the bass.
    let click = "if(index < 8, 0.1, 0)";
    let notes = clicks("strings", play, click, &settings, seconds);
    notes.into_iter().map(|(frame, _)| frame as f64 / SAMPLES).collect()
}

#[test]
fn notes_stray_a_little_from_the_beat_and_a_late_one_is_followed_by_late_ones() {
    let (exact, loose) = (notes(0.0, 600), notes(1.0, 600));
    let late: Vec<f64> = loose.iter().zip(&exact).map(|(loose, exact)| loose - exact).collect();
    assert!(late.len() > 1_500, "{} notes", late.len());
    let furthest = late.iter().fold(0.0, |most: f64, late| most.max(late.abs()));
    assert!((0.015..=0.03).contains(&furthest), "{furthest}");
    let near = late.iter().filter(|late| late.abs() <= 0.01).count();
    assert!(near * 10 > late.len() * 6, "{near} of {}", late.len());

    let mean = late.iter().sum::<f64>() / late.len() as f64;
    let spread: f64 = late.iter().map(|late| (late - mean).powi(2)).sum();
    let together: f64 = late.windows(2).map(|pair| (pair[0] - mean) * (pair[1] - mean)).sum();
    let likeness = together / spread;
    assert!((0.5..0.85).contains(&likeness), "{likeness}");
}

#[test]
fn the_beat_keeps_time_for_an_hour() {
    let notes = notes(0.0, 3_600);
    // A tune at 120 beats a minute lasts 4 seconds, and has a note on its first step.
    let first = notes[0];
    for round in 1..899 {
        let expected = first + 4.0 * f64::from(round);
        let nearest = notes.iter().map(|note| (note - expected).abs()).fold(1.0, f64::min);
        assert!(nearest < 1.0 / SAMPLES, "round {round} is {nearest} seconds off");
    }
}

#[test]
fn big_waves_come_in_sets_of_two_or_three() {
    let play = "\"out = breaking + band(grains(air), 1800, 5000) * glide(foam_gain)\"";
    let waves = clicks("surf", play, "0.1 * height", &[("size", 1.0)], 3_600);
    let far = |pair: &[(usize, f32)]| (pair[1].0 - pair[0].0) as f64 / SAMPLES;
    assert!(waves.windows(2).all(|pair| (7.9..14.1).contains(&far(pair))), "a wave is missing");
    // The first few are quieter, because the sound itself fades in.
    let highest = waves.iter().fold(0.0, |most: f32, wave| most.max(wave.1));
    let heights = waves[1..].iter().map(|wave| wave.1 / highest);
    let (mut set, mut sets) = (0, [0; 5]);
    for height in heights {
        if height > 0.8 {
            set += 1;
        } else if set > 0 {
            sets[set] += 1;
            set = 0;
        }
    }
    assert!(sets[2] > 10 && sets[3] > 10, "{sets:?}");
    assert_eq!([sets[1], sets[4]], [0, 0], "{sets:?}");
}

#[test]
fn a_downpour_has_a_drop_as_often_as_its_file_says() {
    let play =
        "\"out = ring(leak(0, fade, splash) * left(noise()), hertz, ring_seconds, 1) * ears\"";
    let settings = [("intensity", 1.0), ("distance", 0.0)];
    let drops = clicks("rain", play, "0.0001", &settings, 60);
    let each_second = drops.len() as f64 / 60.0;
    assert!((450.0..750.0).contains(&each_second), "{each_second} drops a second");
}
