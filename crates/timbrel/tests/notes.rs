//! What a host sends to an instrument, and what comes back.

use timbrel::{BLOCK_FRAMES, Command, Engine, MAX_PENDING_COMMANDS, SAMPLE_RATE};

const ORGAN: &str = include_str!("../../../docs/sounds/small_organ.json");
const THUMB_PIANO: &str = include_str!("../../../docs/sounds/thumb_piano.json");

/// An engine that knows both instruments, and plays one of them.
fn playing(sound: &str) -> Engine {
    let mut engine = Engine::new(7);
    for file in [ORGAN, THUMB_PIANO] {
        engine.add_sound(file.as_bytes()).unwrap();
    }
    engine.schedule(0, start(sound)).unwrap();
    engine
}

fn start(sound: &str) -> Command<'_> {
    Command::Start { layer: 0, sound, settings: &[], level: 1.0 }
}

fn note(hertz: f32, force: f32, seconds: f32) -> Command<'static> {
    Command::PlayNote { layer: 0, hertz, force, seconds }
}

/// What the left ear hears in the next blocks.
fn listen(engine: &mut Engine, blocks: usize) -> Vec<f32> {
    let mut heard = Vec::new();
    for _ in 0..blocks {
        let [mut left, mut right] = [[0.0; BLOCK_FRAMES]; 2];
        engine.render(&mut left, &mut right);
        heard.extend(left);
    }
    assert_eq!(engine.broken_layers(), 0);
    heard
}

fn loudest(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0, |most, sample| most.max(sample.abs()))
}

#[test]
fn an_instrument_waits_in_silence_and_plays_on_the_very_sample() {
    for sound in ["small_organ", "thumb_piano"] {
        let mut engine = playing(sound);
        engine.schedule(30_001, note(440.0, 0.8, 1.0)).unwrap();
        let heard = listen(&mut engine, 300);
        assert!(heard[..30_001].iter().all(|sample| *sample == 0.0), "{sound}");
        // The first few are close to 0, because nothing begins with a click.
        assert!(loudest(&heard[30_001..30_081]) > 0.0, "{sound}");
        assert!(loudest(&heard[30_001..]) > 0.05, "{sound}");
    }
}

#[test]
fn a_note_has_its_pitch_force_and_length() {
    let heard = |hertz, force, seconds| {
        let mut engine = playing("small_organ");
        engine.schedule(0, note(hertz, force, seconds)).unwrap();
        listen(&mut engine, 750)
    };
    let plain = heard(200.0, 0.4, 1.0);
    // The waves of a lower pitch are longer.
    let rises = |heard: &[f32]| {
        heard[4_800..43_200].windows(2).filter(|pair| pair[0] <= 0.0 && pair[1] > 0.0).count()
    };
    assert!((159..=161).contains(&rises(&plain)), "{}", rises(&plain));
    assert!((319..=321).contains(&rises(&heard(400.0, 0.4, 1.0))));
    let ratio = loudest(&heard(200.0, 0.8, 1.0)) / loudest(&plain);
    assert!((ratio - 2.0).abs() < 0.01, "{ratio}");
    let end = |heard: &[f32]| heard.iter().rposition(|sample| *sample != 0.0).unwrap();
    let longer = end(&heard(200.0, 0.4, 1.5)) - end(&plain);
    assert!(longer.abs_diff(SAMPLE_RATE as usize / 2) < 200, "{longer}");
}

#[test]
fn a_note_that_comes_with_the_start_is_not_faded_in() {
    let attack = |at: u64| {
        let mut engine = playing("thumb_piano");
        engine.schedule(at, note(440.0, 0.8, 0.0)).unwrap();
        let heard = listen(&mut engine, 100);
        loudest(&heard[at as usize..][..2_400])
    };
    assert!(attack(0) > 0.95 * attack(6_400), "{} {}", attack(0), attack(6_400));
}

#[test]
fn an_instrument_that_is_started_again_is_there_at_once() {
    let mut engine = playing("thumb_piano");
    engine.schedule(0, Command::Stop { layer: 0 }).unwrap();
    // Almost gone.
    listen(&mut engine, 560);
    engine.schedule(0, start("thumb_piano")).unwrap();
    engine.schedule(0, note(440.0, 0.8, 0.0)).unwrap();
    assert!(loudest(&listen(&mut engine, 20)) > 0.05);
}

/// A note can be given long before its time or right then, and other commands can fall in between.
#[test]
fn how_a_note_is_sent_changes_no_sample() {
    for sound in ["small_organ", "thumb_piano"] {
        let notes =
            (0..12).map(|index| (index * 1_280, note(220.0 + 55.0 * index as f32, 0.5, 0.2)));
        let mut early = playing(sound);
        for (at, note) in notes.clone() {
            early.schedule(at, note).unwrap();
        }
        let early = listen(&mut early, 200);
        let mut late = playing(sound);
        let mut heard = Vec::new();
        for block in 0..200_u64 {
            let now = block * BLOCK_FRAMES as u64;
            for (_, note) in notes.clone().filter(|(at, _)| *at == now) {
                late.schedule(0, note).unwrap();
            }
            for after in [5, 63, 64, 90] {
                late.schedule(now + after, Command::SetKey { key: 0.0 }).unwrap();
            }
            heard.extend(listen(&mut late, 1));
        }
        assert!(early == heard, "{sound}");
    }
}

#[test]
fn numbers_out_of_range_are_refused() {
    let mut engine = playing("small_organ");
    let mut refusal = |note| engine.schedule(0, note).unwrap_err().to_string();
    for hertz in [7.9, 20_001.0, -440.0, f32::NAN, f32::INFINITY] {
        assert_eq!(refusal(note(hertz, 0.5, 1.0)), "hertz must be from 8 to 20000");
    }
    for wrong in [-0.1, 601.0, f32::NAN] {
        assert_eq!(refusal(note(440.0, wrong, 1.0)), "force must be from 0 to 1");
        assert_eq!(refusal(note(440.0, 0.5, wrong)), "seconds must be from 0 to 600");
    }
    let far = Command::PlayNote { layer: 32, hertz: 440.0, force: 0.5, seconds: 1.0 };
    assert_eq!(refusal(far), "layer must be from 0 to 31");
    assert!(listen(&mut engine, 10).iter().all(|sample| *sample == 0.0));
}

#[test]
fn a_sound_that_plays_by_itself_takes_no_notes() {
    let mut engine = playing("rain");
    let error = engine.schedule(0, note(440.0, 0.5, 1.0)).unwrap_err();
    assert_eq!(error.to_string(), "rain takes no notes");
    // On a silent layer there is nothing to play it, but the numbers still have to be right.
    let on_1 = |hertz| Command::PlayNote { layer: 1, hertz, force: 0.5, seconds: 1.0 };
    assert_eq!(engine.schedule(0, on_1(440.0)), Ok(()));
    assert!(engine.schedule(0, on_1(0.0)).is_err());
}

#[test]
fn a_note_for_a_sound_that_is_gone_is_dropped() {
    let mut engine = playing("small_organ");
    engine.schedule(200_000, note(440.0, 0.5, 1.0)).unwrap();
    engine.schedule(0, Command::Stop { layer: 0 }).unwrap();
    listen(&mut engine, 700);
    engine.schedule(0, start("thumb_piano")).unwrap();
    assert!(listen(&mut engine, 1_000).iter().all(|sample| *sample == 0.0));
}

#[test]
fn as_many_notes_as_can_wait_may_come_at_once() {
    for sound in ["small_organ", "thumb_piano"] {
        let mut engine = playing(sound);
        for index in 0..MAX_PENDING_COMMANDS {
            engine.schedule(1 + index as u64 / 8, note(110.0 + index as f32, 1.0, 1.0)).unwrap();
        }
        let heard = listen(&mut engine, 400);
        assert!((0.1..=1.0).contains(&loudest(&heard)), "{sound}");
    }
}

#[test]
fn mistakes_in_what_a_file_says_about_notes_are_named() {
    let error = |from: &str, to: &str| {
        assert!(ORGAN.contains(from), "{from}");
        Engine::new(0).add_sound(ORGAN.replacen(from, to, 1).as_bytes()).unwrap_err().to_string()
    };
    for (from, to, expected) in [
        ("\"seconds\"]", "\"seconds\", \"more\"]", "line 6: there are too many names for a note"),
        ("\"force\", ", "\"hertz\", ", "line 6: hertz is here twice"),
        ("\"force\", ", "\"key\", ", "line 6: key already means something"),
        ("\"force\", ", "", "line 7: nothing here is called \"force\""),
        ("\"do\"", "\"play\"", "line 7: nothing here is called \"play\""),
        ("\"note\"", "\"loop\": true, \"note\"", "line 5: loop does not go with note"),
        // Only the list itself knows them.
        ("out = pair(0, 0)", "out = pair(hertz, 0)", "line 9: nothing here is called \"hertz\""),
    ] {
        assert_eq!(error(from, to), expected, "{to}");
    }
    let mut engine = playing("small_organ");
    let round = Command::Set { layer: 0, setting: "loop", value: 5.0 };
    assert_eq!(engine.schedule(0, round).unwrap_err().to_string(), "small_organ has no loop");
}

/// Every other list can use the same names for something else.
#[test]
fn only_the_list_for_notes_knows_their_names() {
    let file =
        ORGAN.replacen("out = pair(0, 0)", "hertz = sine(phase(0.01))\", \"out = pair(0, 0)", 1);
    Engine::new(0).add_sound(file.as_bytes()).unwrap();
}

/// Each note cuts the time that is worked out in one go, and that makes every signal dearer.
#[test]
fn a_sound_that_notes_would_make_too_slow_is_refused() {
    let with = |lines: usize| {
        let play = "\"out = 0.001\"".to_owned() + &", \"out += 0.001\"".repeat(lines);
        let voices = format!("{{ \"v\": {{ \"room\": 64, \"play\": [{play}] }} }}");
        let play = "[\"out = pair(0, 0)\", \"out += v\"]";
        let file = format!(
            "{{ \"format\": \"timbrel-sound/0.1\", \"name\": \"slow\",\n\
             \"start\": [\"start all v\"], \"struck\": [\"x = 1\"],\n\
             \"note\": {{ \"do\": [\"again after 1\"] }},\n\
             \"play\": {play}, \"voices\": {voices} }}"
        );
        Engine::new(0).add_sound(file.as_bytes())
    };
    assert_eq!(with(4), Ok(()));
    let error = with(60).unwrap_err().to_string();
    assert_eq!(error, "line 1: there are too many steps to finish in time");
}

/// As many as can wait might come between two updates.
#[test]
fn a_list_for_notes_that_would_take_too_long_is_refused() {
    let with = |times: usize| {
        let steps = format!(
            "\"do\": [{{ \"repeat\": 8, \"as\": \"n\", \"do\": [\n\
             {{ \"repeat\": {times}, \"as\": \"m\", \"do\": [\"x = n * m + hertz\"] }}] }}, "
        );
        Engine::new(0).add_sound(ORGAN.replacen("\"do\": [", &steps, 1).as_bytes())
    };
    assert_eq!(with(4), Ok(()));
    let error = with(64).unwrap_err().to_string();
    assert_eq!(error, "line 1: there are too many steps to finish in time");
}
