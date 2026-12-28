//! Plays songs on a real engine.

use timbrel::{BLOCK_FRAMES, CommandError, Engine, SAMPLE_RATE};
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
fn listen(song: &Song) -> Vec<f32> {
    let mut engine = Box::new(const { Engine::new(7) });
    let mut player = Player::new(song, 0, 0);
    let mut heard = Vec::new();
    let (mut left, mut right) = ([0.0; BLOCK_FRAMES], [0.0; BLOCK_FRAMES]);
    while engine.position() < player.end() {
        player.send(&mut engine).unwrap();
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
    let heard = listen(&song(
        r#"{ "pitch": "A4" }, { "beats": 2 }, { "pitch": "C5" }, { "pitch": "A3", "at": 6 }"#,
    ));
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
        peak(&listen(&song(&first)), 0.985, 0.999)
    });
    assert!(tied > 1.5 * apart, "{tied} {apart}");
}

#[test]
fn loudness_lasts_until_it_changes() {
    let heard = listen(&song(
        r#"{ "pitch": "A4", "loudness": "pp" }, { "pitch": "A4" }, { "pitch": "A4", "loudness": "ff" }"#,
    ));
    let [first, second, third] = [0.3, 1.3, 2.3].map(|from| peak(&heard, from, from + 0.5));
    assert!((first / second - 1.0).abs() < 0.2, "{first} {second}");
    assert!(third > 2.0 * second, "{second} {third}");
}

#[test]
fn a_new_tempo_moves_what_comes_after() {
    let mut song = song(r#"{ "pitch": "A4" }, { "beats": 3 }, { "pitch": "A4" }"#);
    let end = Player::new(&song, 0, 0).end();
    // Four beats, and the last three of them twice as fast
    song.tempo_changes = vec![timbrel_notes::TempoChange { at: 2.0, tempo: 120.0 }];
    assert_eq!(Player::new(&song, 0, 0).end(), end - 3 * u64::from(SAMPLE_RATE) / 2);
}

/// More than the engine takes at once
#[test]
fn a_crowd_of_notes_all_get_through() {
    let notes = vec![r#"{ "pitch": "A4", "at": 1.001, "beats": 0.1 }"#; 300].join(",");
    let heard = listen(&song(&notes));
    assert!(peak(&heard, 1.0, 1.2) > 0.1);
}

#[test]
fn a_song_can_end_early() {
    let mut engine = Box::new(const { Engine::new(7) });
    let mut player = Player::new(&ROUND.parse().unwrap(), 0, 0);
    let (mut left, mut right) = ([0.0; BLOCK_FRAMES], [0.0; BLOCK_FRAMES]);
    for block in 0..3_000 {
        if block == 1_000 {
            assert!(!player.is_done());
            player.stop(&mut engine);
            assert!(player.is_done());
        }
        player.send(&mut engine).unwrap();
        engine.render(&mut left, &mut right);
    }
    assert!(left.iter().all(|sample| sample.abs() < 0.001), "{left:?}");
}

#[test]
fn what_the_engine_refuses_is_said_and_left_out() {
    let mut engine = Box::new(const { Engine::new(7) });
    let mut song = song(r#"{ "pitch": "A4" }"#);
    song.parts[0].sound = "kazoo".into();
    let mut player = Player::new(&song, 0, 0);
    assert!(matches!(player.send(&mut engine), Err(CommandError::NoSuchSound(_))));
    assert_eq!(player.send(&mut engine), Ok(()));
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
        (String::from("["), "line 1"),
    ] {
        let error = text.parse::<Song>().unwrap_err().to_string();
        assert!(error.contains(expected), "{text}: {error}");
    }
}

#[test]
fn the_round_plays_to_its_end() {
    let heard = listen(&ROUND.parse().unwrap());
    let loudest = heard.iter().fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
    assert!((0.1..0.9).contains(&loudest), "{loudest}");
}
