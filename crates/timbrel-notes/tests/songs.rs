//! Plays songs on a real engine.

use timbrel::{BLOCK_FRAMES, Command, Engine, MAX_PENDING_COMMANDS, SAMPLE_RATE};
use timbrel_notes::{Player, Song};

const ROUND: &str = include_str!("../songs/frere_jacques.json");

/// A song of one part on a clarinet, which is silent soon after each note. A beat is a second.
fn song(notes: &str) -> Song {
    let text = format!(
        r#"{{ "format": "timbrel-song/0.1", "tempo": 60,
            "parts": [{{ "sound": "clarinet", "notes": [{notes}] }}] }}"#
    );
    text.parse().unwrap()
}

/// Everything that is heard of a song, on the left.
fn listen(song: &Song, expression: f64) -> Vec<f32> {
    let mut engine = Box::new(const { Engine::new(7) });
    let mut player = Player::start(song, 0, expression, &mut engine).unwrap();
    let mut heard = Vec::new();
    let (mut left, mut right) = ([0.0; BLOCK_FRAMES], [0.0; BLOCK_FRAMES]);
    while engine.position() < player.end() {
        player.send(&mut engine);
        engine.render(&mut left, &mut right);
        heard.extend(left);
    }
    assert!(player.is_done());
    heard
}

/// The loudest sample from one moment to another, in seconds.
fn peak(heard: &[f32], from: f64, to: f64) -> f32 {
    let [from, to] = [from, to].map(|seconds| (seconds * f64::from(SAMPLE_RATE)) as usize);
    heard[from..to].iter().fold(0.0, |peak, sample| peak.max(sample.abs()))
}

#[test]
fn notes_and_rests_come_in_time() {
    let heard = listen(
        &song(
            r#"{ "pitch": "A4" }, { "beats": 2 }, { "pitch": "C5" }, { "pitch": "A3", "at": 6 }"#,
        ),
        0.0,
    );
    for (from, to, sounds) in [
        (0.1, 0.8, true),
        (1.8, 2.99, false),
        (3.1, 3.8, true),
        (5.0, 5.99, false),
        (6.1, 6.8, true),
    ] {
        assert_eq!(peak(&heard, from, to) > 0.01, sounds, "{from} to {to}");
    }
}

#[test]
fn a_slur_leaves_no_gap() {
    let [apart, tied] = [false, true].map(|slur| {
        let first = format!(r#"{{ "pitch": "A4", "slur": {slur} }}, {{ "pitch": "A4" }}"#);
        peak(&listen(&song(&first), 0.0), 0.985, 0.999)
    });
    assert!(tied > 1.5 * apart, "{tied} {apart}");
}

#[test]
fn loudness_lasts_until_it_changes() {
    let heard = listen(
        &song(
            r#"{ "pitch": "A4", "loudness": "pp" }, { "pitch": "A4" }, { "pitch": "A4", "loudness": "ff" }"#,
        ),
        0.0,
    );
    let [first, second, third] = [0.3, 1.3, 2.3].map(|from| peak(&heard, from, from + 0.5));
    assert!((first / second - 1.0).abs() < 0.2, "{first} {second}");
    assert!(third > 2.0 * second, "{second} {third}");
}

#[test]
fn a_new_tempo_moves_what_comes_after() {
    let mut song = song(r#"{ "pitch": "A4" }, { "beats": 3 }, { "pitch": "A4" }"#);
    let end = Player::new(&song, 0, 0.0, 0).unwrap().end();
    // Four beats, and the last three of them twice as fast
    song.tempo_changes = vec![timbrel_notes::TempoChange { at: 2.0, tempo: 120.0 }];
    assert_eq!(Player::new(&song, 0, 0.0, 0).unwrap().end(), end - 3 * u64::from(SAMPLE_RATE) / 2);
}

/// More than the engine takes at once
#[test]
fn a_crowd_of_notes_all_get_through() {
    let notes = vec![r#"{ "pitch": "A4", "at": 1.001, "beats": 0.1 }"#; 300].join(",");
    let heard = listen(&song(&notes), 0.0);
    assert!(peak(&heard, 1.0, 1.2) > 0.1);
}

#[test]
fn a_song_can_end_early() {
    let mut engine = Box::new(const { Engine::new(7) });
    let mut player = Player::start(&ROUND.parse().unwrap(), 0, 0.0, &mut engine).unwrap();
    let (mut left, mut right) = ([0.0; BLOCK_FRAMES], [0.0; BLOCK_FRAMES]);
    for block in 0..3_000 {
        if block == 1_000 {
            assert!(!player.is_done());
            player.stop(&mut engine);
            assert!(player.is_done());
        }
        player.send(&mut engine);
        engine.render(&mut left, &mut right);
    }
    assert!(left.iter().all(|sample| sample.abs() < 0.001), "{left:?}");
}

/// The loudest sample of one second.
fn peak_of_a_second(engine: &mut Engine) -> f32 {
    let (mut left, mut right) = ([0.0; BLOCK_FRAMES], [0.0; BLOCK_FRAMES]);
    let blocks = 0..SAMPLE_RATE as usize / BLOCK_FRAMES;
    blocks.fold(0.0, |peak, _| {
        engine.render(&mut left, &mut right);
        left.iter().fold(peak, |peak, sample| peak.max(sample.abs()))
    })
}

#[test]
fn a_song_that_cannot_be_played_changes_nothing() {
    let mut engine = Box::new(const { Engine::new(7) });
    let rain = Command::Start { layer: 1, sound: "rain", settings: &[], level: 0.5 };
    engine.schedule(0, rain).unwrap();
    peak_of_a_second(&mut engine);
    let good = song(r#"{ "pitch": "A4" }"#);
    let changed = |change: fn(&mut Song)| {
        let mut song = good.clone();
        change(&mut song);
        song
    };
    for (song, layer, expected) in [
        (good.clone(), 1, "part 1: layer 1 is busy"),
        (good.clone(), 64, "part 1: layer must be from 0 to 63"),
        (good.clone(), usize::MAX, "there is no layer"),
        (changed(|song| song.parts.push(song.parts[0].clone())), 0, "part 2: layer 1 is busy"),
        (changed(|song| song.parts[0].sound = "kazoo".into()), 0, "part 1: "),
        (changed(|song| song.parts[0].sound = "rain".into()), 0, "part 1: rain takes no notes"),
        (changed(|song| song.parts[0].level = 2.0), 0, "part 1: level"),
        (
            changed(|song| {
                song.parts[0].settings.insert("pan".into(), 5.0);
            }),
            0,
            "part 1: pan must be from -1 to 1",
        ),
        (changed(|song| song.tempo = 0.0), 0, "tempo"),
        (changed(|song| song.parts.clear()), 0, "no parts"),
    ] {
        let error = Player::start(&song, layer, 0.0, &mut engine).unwrap_err().to_string();
        assert!(error.contains(expected), "{error}");
    }
    // The layers are still free, and it needs no room for commands that wait.
    for _ in 0..MAX_PENDING_COMMANDS {
        engine.schedule(1_000_000, Command::SetLevel { layer: 1, level: 0.5 }).unwrap();
    }
    let mut player = Player::start(&good, 2, 0.0, &mut engine).unwrap();
    player.send(&mut engine);
    player.stop(&mut engine);
    assert!(peak_of_a_second(&mut engine) > 0.01, "the rain goes on");
    assert_eq!(engine.refused_starts(), 0);
}

#[test]
fn a_second_song_waits_for_a_free_layer() {
    let mut engine = Box::new(const { Engine::new(7) });
    let song = song(r#"{ "pitch": "A4", "beats": 5 }"#);
    let mut player = Player::start(&song, 0, 0.0, &mut engine).unwrap();
    peak_of_a_second(&mut engine);
    assert!(Player::start(&song, 0, 0.0, &mut engine).is_err());
    player.stop(&mut engine);
    peak_of_a_second(&mut engine);
    assert!(Player::start(&song, 0, 0.0, &mut engine).is_err(), "it still fades out");
    peak_of_a_second(&mut engine);
    assert!(Player::start(&song, 0, 0.0, &mut engine).is_ok());
}

#[test]
fn a_wrong_file_says_where() {
    let part = |notes: &str| {
        format!(
            r#"{{ "format": "timbrel-song/0.1", "tempo": 60,
"parts": [{{ "sound": "piano", "notes": [{notes}] }}] }}"#
        )
    };
    for (text, expected) in [
        (part(r#"{ "pitch": "C4" }, { "pitch": "H4" }"#), "note 2 of part 1"),
        (part(r#"{ "pitsch": "C4" }"#), "line 2"),
        (part(r#"{ "beats": 0 }"#), "note 1 of part 1"),
        (part(r#"{ "beats": 1e300 }"#), "note 1 of part 1"),
        (part(r#"{ "at": -1 }"#), "note 1 of part 1"),
        (part(r#"{ "loudness": "loud" }"#), "line 2"),
        (part("").replace("0.1", "0.2"), "timbrel-song/0.2"),
        (part("").replace("60", "0"), "tempo"),
        (
            part("").replace("60", r#"60, "tempo_changes": [{ "at": 4, "tempo": 5 }]"#),
            "tempo change 1",
        ),
        (
            part("").replace("60", r#"60, "tempo_changes": [{ "at": 1e9, "tempo": 60 }]"#),
            "from 0 to",
        ),
        (part(&format!(r#"{{ "pitch": "{}" }}"#, "C4 ".repeat(100_001))), "100,000 notes"),
        (" ".repeat(17 << 20), "16 megabytes"),
        (String::from("["), "line 1"),
    ] {
        let error = text.parse::<Song>().unwrap_err().to_string();
        assert!(error.contains(expected), "{text}: {error}");
    }
}

#[test]
fn the_round_plays_to_its_end() {
    let heard = listen(&ROUND.parse().unwrap(), 1.0);
    let loudest = heard.iter().fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
    assert!((0.1..0.9).contains(&loudest), "{loudest}");
}

/// The frame and the force of each note.
fn notes(song: &Song, expression: f64) -> Vec<(u64, f32)> {
    let player = Player::new(song, 0, expression, 0).unwrap();
    let notes = player.commands().filter_map(|(at, command)| match command {
        Command::PlayNote { force, .. } => Some((at, force)),
        _ => None,
    });
    notes.collect()
}

#[test]
fn expression_can_be_off_or_up() {
    let mut song = song(&vec![r#"{ "pitch": "A4" }"#; 16].join(","));
    let flat = notes(&song, 0.0);
    let on_the_beat = (0..16).map(|beat| (beat * u64::from(SAMPLE_RATE), 0.62));
    assert!(flat.iter().copied().eq(on_the_beat), "{flat:?}");
    let farthest = |expression| {
        let played = notes(&song, expression);
        played.iter().zip(&flat).map(|(ours, flat)| ours.0.abs_diff(flat.0)).max().unwrap()
    };
    assert!(farthest(1.0) > 10_000, "the last note comes late");
    assert!(farthest(2.0) > farthest(1.0) * 3 / 2);
    for wrong in [-0.1, 2.1, f64::NAN] {
        let error = Player::new(&song, 0, wrong, 0).unwrap_err().to_string();
        assert!(error.contains("from 0 to 2"), "{error}");
    }

    // An ending that is written is played as it is.
    song.tempo_changes = vec![timbrel_notes::TempoChange { at: 12.0, tempo: 60.0 }];
    let (last, _) = notes(&song, 1.0)[15];
    assert!(last.abs_diff(flat[15].0) < 5_000, "{last}");
}

#[test]
fn it_slows_into_the_last_chord_and_a_tempo_changes_on_its_beat() {
    let mut song: Song = include_str!("../songs/the_saints.json").parse().unwrap();
    let start = |song: &Song, expression, beat: f64| {
        let flat = notes(song, 0.0);
        let at = (beat * 60.0 / song.tempo * f64::from(SAMPLE_RATE)) as u64;
        let index = flat.iter().position(|note| note.0.abs_diff(at) < 9).unwrap();
        notes(song, expression)[index].0.abs_diff(flat[index].0)
    };
    // The chord on beat 60 comes two thirds of a beat late, and the one before it on time.
    let beat = 60.0 / song.tempo * f64::from(SAMPLE_RATE);
    assert!((0.4..0.9).contains(&(start(&song, 1.0, 60.0) as f64 / beat)));
    assert!(start(&song, 1.0, 56.0) < 3_000);

    // One long phrase, and a tempo that halves in the middle of it.
    song.parts.truncate(1);
    song.parts[0].notes = vec![song.parts[0].notes[1].clone(); 200];
    song.parts[0].notes.iter_mut().for_each(|note| note.beats = 1.0);
    song.tempo = 120.0;
    song.tempo_changes = vec![timbrel_notes::TempoChange { at: 40.0, tempo: 60.0 }];
    let played = notes(&song, 1.0);
    let length = |beat: usize| (played[beat + 1].0 - played[beat].0) as f64 / 48_000.0;
    assert!((0.45..0.55).contains(&length(39)) && (0.9..1.1).contains(&length(40)));
}
