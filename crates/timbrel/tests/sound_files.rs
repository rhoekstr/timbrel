//! What a sound file can say, and what happens to a wrong one.

use timbrel::{BLOCK_FRAMES, BUILT_IN_SOUNDS, Command, CommandError, Engine, USUAL_SOUNDS};

const HUM: &str = r#"{
  "format": "timbrel-sound/0.1",
  "name": "hum",
  "settings": { "hertz": { "from": 40, "to": 400, "usual": 110 } },
  "play": [
    "turning = phase(hertz / samples)",
    "out = 0.3 * sine(turning)"
  ]
}"#;

fn start<'a>(layer: usize, sound: &'a str) -> Command<'a> {
    Command::Start { layer, sound, settings: &[], level: 1.0 }
}

/// Every sample of the next blocks.
fn listen(engine: &mut Engine, blocks: usize) -> Vec<f32> {
    let mut heard = Vec::new();
    for _ in 0..blocks {
        let (mut left, mut right) = ([0.0; BLOCK_FRAMES], [0.0; BLOCK_FRAMES]);
        engine.render(&mut left, &mut right);
        heard.extend(left.into_iter().chain(right));
    }
    heard
}

/// A sound with these members after its name.
fn sound(members: &str) -> String {
    format!("{{ \"format\": \"timbrel-sound/0.1\", \"name\": \"test\",\n{members} }}")
}

/// A sound with these formulas in its update, and a tone to hear.
fn updating(lines: &str) -> String {
    sound(&format!("\"update\": [{lines}],\n\"play\": [\"out = sine(phase(0.01))\"]"))
}

fn error(file: impl AsRef<[u8]>) -> String {
    Engine::new(0).add_sound(file.as_ref()).unwrap_err().to_string()
}

#[test]
fn a_copy_of_each_built_in_sound_is_the_same_to_the_last_bit() {
    for (name, file) in BUILT_IN_SOUNDS {
        let named = format!("\"name\": \"{name}\"");
        assert!(file.contains(&named), "{name} is called something else in its file");
        let mut engine = Engine::new(7);
        engine.add_sound(file.replace(&named, "\"name\": \"copy\"").as_bytes()).unwrap();
        engine.schedule(0, start(0, "copy")).unwrap();
        // For an instrument. The others refuse it.
        let note = Command::PlayNote { layer: 0, hertz: 220.0, force: 0.7, seconds: 1.0 };
        let is_taken = engine.schedule(300, note).is_ok();
        let copy = listen(&mut engine, 600);
        let mut engine = Engine::new(7);
        engine.schedule(0, start(0, name)).unwrap();
        assert_eq!(engine.schedule(300, note).is_ok(), is_taken);
        assert!(copy == listen(&mut engine, 600), "{name}");
        assert!(copy.iter().any(|sample| *sample != 0.0), "{name} is silent");
    }
}

#[test]
fn every_built_in_sound_says_what_it_and_its_settings_are() {
    for (name, file) in BUILT_IN_SOUNDS {
        let settings = file.matches("\"usual\":").count();
        assert_eq!(file.matches("\"about\"").count(), 1 + settings, "{name}");
    }
}

/// Many programs that write JSON turn some signs into escapes.
#[test]
fn escapes_in_a_formula_mean_what_they_stand_for() {
    let mut heard = Vec::new();
    for escapes in [false, true] {
        let mut file = HUM.replace("0.3 *", "if(hertz < 200, 0.3, 0.1) + 0 *");
        if escapes {
            file =
                file.replace(" < ", " \\u003C\\t").replace(" + ", "\\u002b").replace(" / ", "\\/");
            assert_eq!(file.matches('\\').count(), 4);
        }
        let mut engine = Engine::new(7);
        engine.add_sound(file.as_bytes()).unwrap();
        engine.schedule(0, start(0, "hum")).unwrap();
        heard.push(listen(&mut engine, 100));
    }
    assert!(heard[0] == heard[1]);
    // An escape may come last, or stand for something that no formula has.
    for wrong in ["0.3 \\\\", "\\u00e9 *", "\\\"0.3 *", "\\u0061 *"] {
        assert!(error(HUM.replace("0.3 *", wrong)).starts_with("line 7: "), "{wrong}");
    }
}

#[test]
fn a_new_file_replaces_a_sound_but_not_while_it_plays() {
    let mut engine = Engine::new(7);
    engine.schedule(0, start(0, "noise")).unwrap();
    let mut alone = Engine::new(7);
    alone.schedule(0, start(0, "noise")).unwrap();

    engine.add_sound(HUM.replace("\"hum\"", "\"noise\"").as_bytes()).unwrap();
    // The old noise carries on, and has no pitch.
    assert!(listen(&mut engine, 200) == listen(&mut alone, 200));
    let set = Command::Set { layer: 0, setting: "hertz", value: 220.0 };
    assert!(engine.schedule(0, set).is_err());
    // The new one is another sound, so it cannot take over the layer.
    engine.schedule(0, start(0, "noise")).unwrap();
    assert_eq!(engine.refused_starts(), 1);
    engine.schedule(0, start(1, "noise")).unwrap();
    let set = Command::Set { layer: 1, setting: "hertz", value: 220.0 };
    assert_eq!(engine.schedule(0, set), Ok(()));
}

#[test]
fn a_wrong_file_changes_nothing() {
    let mut engine = Engine::new(7);
    engine.add_sound(HUM.as_bytes()).unwrap();
    engine.add_sound(HUM.replace("sine(", "sin(").as_bytes()).unwrap_err();
    engine.schedule(0, start(0, "hum")).unwrap();
    assert!(listen(&mut engine, 50).iter().any(|sample| *sample != 0.0));
}

#[test]
fn an_engine_keeps_what_was_added_and_makes_room_for_the_rest() {
    let named = |index: usize| HUM.replace("\"hum\"", &format!("\"hum_{index}\""));
    let mut engine = Engine::new(7);
    // Read already, but only a copy of what can be read again.
    engine.schedule(0, start(0, "strings")).unwrap();
    engine.schedule(0, start(1, "rain")).unwrap();
    engine.schedule(0, Command::Stop { layer: 1 }).unwrap();
    listen(&mut engine, 600);
    for index in 0..USUAL_SOUNDS - 1 {
        engine.add_sound(named(index).as_bytes()).unwrap();
    }
    // The strings still play, and all others came to stay.
    assert_eq!(
        engine.add_sound(HUM.as_bytes()).unwrap_err().to_string(),
        "line 1: there is not enough room for this sound"
    );
    assert_eq!(engine.schedule(0, start(1, "rain")), Err(CommandError::NoRoom));
    for index in 0..USUAL_SOUNDS - 1 {
        engine.schedule(0, start(1, &format!("hum_{index}"))).unwrap();
        engine.schedule(0, Command::Stop { layer: 1 }).unwrap();
        listen(&mut engine, 600);
    }
    assert_eq!((engine.refused_starts(), engine.broken_layers()), (0, 0));
}

/// And one of yours with them, as on the console.
#[test]
fn every_built_in_sound_fits_at_once() {
    let mut engine = Engine::new(7);
    engine.add_sound(HUM.as_bytes()).unwrap();
    for (layer, name) in BUILT_IN_SOUNDS.iter().map(|(name, _)| *name).chain(["hum"]).enumerate() {
        engine.schedule(0, start(layer, name)).unwrap();
    }
    listen(&mut engine, 50);
    assert_eq!((engine.refused_starts(), engine.broken_layers()), (0, 0));
}

/// It divides by 0, which nothing in the file gives away.
#[test]
fn a_sound_that_goes_wrong_is_silenced_alone() {
    let wrong = HUM.replace("0.3 *", "0.3 / (hertz - 110) *");
    let mut engine = Engine::new(7);
    engine.add_sound(wrong.as_bytes()).unwrap();
    engine.schedule(0, start(0, "noise")).unwrap();
    engine.schedule(0, start(1, "hum")).unwrap();
    let mut alone = Engine::new(7);
    alone.schedule(0, start(0, "noise")).unwrap();
    assert!(listen(&mut engine, 200) == listen(&mut alone, 200));
    assert_eq!(engine.broken_layers(), 1);
}

#[test]
fn a_sound_that_would_take_too_long_is_refused() {
    let too_long = "line 1: there are too many steps to finish in time";
    let mut lines = "\"x += 1\"".to_string();
    for name in ["a", "b", "c", "d"] {
        lines = format!("{{ \"repeat\": 64, \"as\": \"{name}\", \"do\": [{lines}] }}");
    }
    let start = sound(&format!(
        "\"start\": [\"x = 0\", {lines}],\n\"play\": [\"out = sine(phase(0.01))\"]"
    ));
    assert_eq!(error(start), too_long);
    assert_eq!(error(updating(&format!("\"x = 0\", {lines}"))), too_long);

    // Every voice can have its chance in the same run.
    let voices = |room| {
        sound(&format!(
            "\"start\": [\"start all bug from stream()\", \"luck = stream()\", \"chance = 1\"],\n\
             \"play\": [\"out = pair(0, 0)\", \"out += bug\"],\n\
             \"voices\": {{ \"bug\": {{ \"room\": {room}, \"start\": [\"x = 0\"], \"play\": [\"out = 0\"],\n\
             \"often\": {{ \"chance\": \"chance\", \"stream\": \"luck\", \"do\": [\n\
             {{ \"repeat\": 60, \"as\": \"a\", \"do\": [\n\
             {{ \"repeat\": 60, \"as\": \"b\", \"do\": [\"x += 1\"] }}] }}] }} }} }}"
        ))
    };
    assert_eq!(error(voices(64)), too_long);
    Engine::new(0).add_sound(voices(1).as_bytes()).unwrap();
}

/// A sound that plays `formula` in both ears, two seconds in.
fn heard_later(formula: &str) -> [f32; 2] {
    let mut engine = Engine::new(7);
    engine.add_sound(sound(&format!("\"play\": [\"out = {formula}\"]")).as_bytes()).unwrap();
    engine.schedule(0, start(0, "test")).unwrap();
    let block = listen(&mut engine, 750).split_off(749 * 2 * BLOCK_FRAMES);
    [block[0], block[BLOCK_FRAMES]]
}

#[test]
fn a_leak_starts_from_its_third_number_in_both_ears() {
    let [left, right] = heard_later("leak(pair(0, 0), 1, 0.5)");
    assert!(left > 0.1 && left == right, "{left} {right}");
}

#[test]
fn a_setting_can_be_the_pitch_of_a_filter() {
    let heard = |play: &str| {
        let file = sound(&format!(
            "\"settings\": {{ \"cut\": {{ \"from\": 100, \"to\": 9000, \"usual\": 900 }} }},\n\
             \"update\": [\"now = cut\"], \"play\": [\"{play}\"]"
        ));
        let mut engine = Engine::new(7);
        engine.add_sound(file.as_bytes()).unwrap();
        engine.schedule(0, start(0, "test")).unwrap();
        let change = Command::Set { layer: 0, setting: "cut", value: 4_000.0 };
        engine.schedule(1_000, change).unwrap();
        listen(&mut engine, 200)
    };
    for play in ["smooth(noise(main), cut)", "band(noise(main), cut / 2, cut)", "tone(2 * cut)"] {
        assert!(
            heard(&format!("out = {play}"))
                == heard(&format!("out = {}", play.replace("cut", "now")))
        );
    }
}

#[test]
fn a_number_can_be_called_stream() {
    let file = updating("\"stream = 2\", \"x = stream * 2\", \"x = 2 * stream\"");
    Engine::new(0).add_sound(file.as_bytes()).unwrap();
}

#[test]
fn each_mistake_is_named_with_its_line() {
    let hum = |from: &str, to: &str| {
        assert!(HUM.contains(from), "{from}");
        HUM.replacen(from, to, 1)
    };
    for (file, expected) in [
        (
            hum("sound/0.1", "sound/0.2"),
            "line 2: format is \"timbrel-sound/0.2\", and only \"timbrel-sound/0.1\" can be read",
        ),
        (
            hum("\"hum\"", "\"Hum\""),
            "line 3: Hum is not a name. One has up to 20 small letters, digits and underscores",
        ),
        (hum("\"name\": \"hum\",", ""), "line 1: name is missing"),
        (
            hum("\"from\": 40", "\"from\": 0.5"),
            "line 4: from must be a whole number, up to a million",
        ),
        (hum("\"from\": 40", "\"from\": 500"), "line 4: expected \"to\" to be more than \"from\""),
        (
            hum("\"usual\": 110", "\"usual\": 10"),
            "line 4: usual must be between \"from\" and \"to\"",
        ),
        (hum("\"hertz\": {", "\"pan\": {"), "line 4: pan already means something"),
        (hum("\"hertz\": {", "\"do\": {"), "line 4: do already means something"),
        (hum("\"hertz\": {", "\"lambda\": {"), "line 4: lambda already means something"),
        (hum("sine(", "sin("), "line 7: nothing here is called \"sin\""),
        (hum("turning)", "turnin)"), "line 7: nothing here is called \"turnin\""),
        (hum("turning)", "turning"), "line 7: expected )"),
        (hum("sine(turning)", "turning"), "line 7: expected sine(...) or turn(...) around a phase"),
        (hum("out =", "loud ="), "line 5: out is missing"),
        (hum("\"play\"", "\"plays\""), "line 5: nothing here is called \"plays\""),
        (hum("0.3 *", "0.3 **"), "line 7: expected a number, a name or a bracket"),
        (hum("0.3 *", "0.3 * 1e99 *"), "line 7: expected nothing more"),
        (
            hum("phase(hertz / samples)", "phase()"),
            "line 6: expected a number, a name or a bracket",
        ),
        (updating("\"samples = 1\""), "line 2: samples already means something"),
        (updating("\"again after 1\""), "line 2: struck is missing"),
        (updating("\"x = y + 1\""), "line 2: nothing here is called \"y\""),
        (
            updating("{ \"when\": \"1 <\", \"do\": [] }"),
            "line 2: expected a number, a name or a bracket",
        ),
        (
            updating("{ \"repeat\": 65, \"as\": \"n\", \"do\": [] }"),
            "line 2: repeat must be a whole number from 1 to 64",
        ),
        (updating("\"x = nois(1)\""), "line 2: nothing here is called \"nois\""),
        (updating("\"start drop\""), "line 2: nothing here is called \"drop\""),
        (updating("\"x = noise()\""), "line 2: noise only goes in play"),
        (updating("7"), "line 2: a formula must be in braces, like { this }"),
    ] {
        assert_eq!(error(&file), expected, "{file}");
    }
}

/// Cuts and changes the files of real sounds in many ways, and plays whatever can still be read.
/// Set `TRIES` to try more of each.
#[test]
fn no_change_to_a_file_makes_it_panic() {
    const PIECES: [&str; 22] = [
        "",
        "0",
        "-1",
        "1e30",
        "64",
        "\"",
        "[",
        "}",
        "(",
        ")",
        ",",
        " + ",
        " / ",
        "out",
        "index",
        "noise()",
        "stream()",
        "start all ",
        "again after 1",
        "life = 0",
        "pair(1, 2)",
        "true",
    ];
    let tries = std::env::var("TRIES").map_or(100, |tries| tries.parse().unwrap());
    let is_word = |letter: u8| letter.is_ascii_alphanumeric() || letter == b'_' || letter == b'.';
    // Every run tries the same ones.
    let mut random = 1_u32;
    let mut below = |limit: usize| {
        random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (random >> 8) as usize % limit
    };
    let mut played = 0;
    let instruments = [
        ("small_organ", include_str!("../../../docs/sounds/small_organ.json")),
        ("thumb_piano", include_str!("../../../docs/sounds/thumb_piano.json")),
    ];
    for (name, file) in BUILT_IN_SOUNDS.iter().chain(&instruments) {
        // Where words, numbers and signs begin.
        let letters = file.as_bytes();
        let edges: Vec<_> = (1..file.len())
            .filter(|&at| !is_word(letters[at]) || !is_word(letters[at - 1]))
            .collect();
        for _ in 0..tries {
            let from = below(edges.len() - 1);
            let to = (from + below(3)).min(edges.len() - 1);
            // Something else from the same file fits more often than a piece from the list.
            let other = below(edges.len() - 1);
            let piece = match below(3) {
                0 => PIECES[below(PIECES.len())],
                _ => &file[edges[other]..edges[other + 1]],
            };
            let changed = format!("{}{piece}{}", &file[..edges[from]], &file[edges[to]..]);
            let mut engine = Engine::new(7);
            if engine.add_sound(changed.as_bytes()).is_ok()
                && engine.schedule(0, start(0, name)).is_ok()
            {
                for at in 0..8 {
                    let note =
                        Command::PlayNote { layer: 0, hertz: 440.0, force: 1.0, seconds: 0.01 };
                    // Most sounds take none.
                    let _ = engine.schedule(at * 77, note);
                }
                let heard = listen(&mut engine, 40);
                assert!(heard.iter().all(|sample| sample.abs() <= 1.0), "{changed}");
                played += 1;
            }
        }
    }
    assert!(played > tries, "only {played} could be played");
}

#[test]
fn a_drift_moves_smoothly_and_stays_centered() {
    let file = sound(
        "\"start\": [\"mind = stream()\"], \"update\": [\"where = drift(0.5, mind)\"],\n\
         \"play\": [\"out = where\"]",
    );
    let mut engine = Engine::new(7);
    engine.add_sound(file.as_bytes()).unwrap();
    engine.schedule(0, start(0, "test")).unwrap();
    // The first two seconds are the fade at the start.
    listen(&mut engine, 750);
    let heard = listen(&mut engine, 375 * 600);
    let mean = heard.iter().sum::<f32>() / heard.len() as f32;
    let widest = heard.iter().fold(0.0, |most: f32, sample| most.max(sample.abs()));
    assert!(mean.abs() < 0.05 && widest > 0.5 && widest <= 1.0, "{mean} {widest}");
    let step = heard.windows(2).map(|pair| (pair[1] - pair[0]).abs()).fold(0.0, f32::max);
    assert!(step < 0.05, "{step}");
}

#[test]
fn a_voice_that_finds_no_room_is_left_out() {
    let heard = |starts: usize| {
        let lines = vec!["\"start beep\""; starts].join(", ");
        let file = sound(&format!(
            "\"start\": [{lines}], \"play\": [\"out = pair(0, 0)\", \"out += beep\"],\n\
             \"voices\": {{ \"beep\": {{ \"room\": 3, \"play\": [\"out = 0.1\"] }} }}"
        ));
        let mut engine = Engine::new(7);
        engine.add_sound(file.as_bytes()).unwrap();
        engine.schedule(0, start(0, "test")).unwrap();
        listen(&mut engine, 750).last().copied().unwrap()
    };
    assert!((heard(2) * 1.5 - heard(3)).abs() < 1e-6);
    assert_eq!(heard(3), heard(5));
}

/// Every sample of a sound, cut into other runs by commands that change nothing, or not.
fn heard_in_runs(file: &str, is_cut: bool) -> Vec<f32> {
    let mut engine = Engine::new(7);
    engine.add_sound(file.as_bytes()).unwrap();
    engine.schedule(0, start(0, "test")).unwrap();
    let mut heard = Vec::new();
    for block in 0..400 {
        for at in [5, 17, 40, 63, 64, 90, 127] {
            if is_cut {
                let key = Command::SetKey { key: 0.0 };
                engine.schedule(block * BLOCK_FRAMES as u64 + at, key).unwrap();
            }
        }
        heard.extend(listen(&mut engine, 1));
    }
    assert!(heard.iter().all(|sample| sample.is_finite()));
    assert!(heard.iter().any(|sample| *sample != 0.0), "silent");
    assert_eq!(engine.broken_layers(), 0);
    heard
}

/// A sound with a kind of voice called `v`, which has these members.
fn with_voice(sound_members: &str, voice_members: &str) -> String {
    sound(&format!(
        "{sound_members},\n\"play\": [\"out = pair(0, 0)\", \"out += v\"],\n\
         \"voices\": {{ \"v\": {{ {voice_members} }} }}"
    ))
}

#[test]
fn how_the_time_is_cut_up_changes_no_sample() {
    let tap = "\"play\": [\"out = 0.1 * leak(0, fading(0.002), 1)\"]";
    let chance = |steps: &str| {
        format!(
            "\"start\": [\"chance = 0.01\"], \"often\": {{ \"chance\": \"chance\", \"do\": [{steps}] }}"
        )
    };
    let files = [
        // A voice that is started by chance, and strikes itself.
        with_voice(
            &chance("\"start v from stream()\""),
            &format!(
                "\"room\": 4, \"start\": [\"again after 10\", \"life = 900\"],\n\
                 \"struck\": [\"x = 1\", \"life = 300\", \"again after 200\"], {tap}"
            ),
        ),
        // One whose life ends in the middle of a run, and has chances until then.
        with_voice(
            "\"start\": [\"start all v\", \"chance = 1\", \"luck = stream()\", \"n = 0\"],\n\
             \"update\": [\"start v\"]",
            &format!(
                "\"room\": 8, \"start\": [\"life = 77\", \"loud = 0.01\"],\n\
                 \"often\": {{ \"chance\": \"chance\", \"stream\": \"luck\", \"do\": [\"loud += 0.01\"] }},\n{}",
                tap.replace("0.1", "loud")
            ),
        ),
        // Many strikes at once, and rings.
        with_voice(
            "\"start\": [\"start all v\", \"again after 0\"],\n\"struck\": [\n\
             { \"repeat\": 4, \"as\": \"n\", \"do\": [\"strike v[n] after 13 * n\"] }, \"again after 1000\"]",
            "\"room\": 4, \"rings\": 2, \"struck\": [\"set_ring(0, 400 + 90 * index, 0.1, 0.2)\"],\n\
             \"play\": [\"out = rings(touch(0.002)) * if(due > 0, 0.5, 1)\"]",
        ),
    ];
    for file in files {
        assert!(heard_in_runs(&file, false) == heard_in_runs(&file, true), "{file}");
    }
}

/// Each would strike the other again in the same moment, for ever.
#[test]
fn voices_that_strike_each_other_still_let_time_pass() {
    let file = with_voice(
        "\"start\": [\"start v\"]",
        "\"start\": [\"again after 0\"], \"struck\": [\"start v[0]\"],\n\
         \"play\": [\"out = 0.1 * leak(0, 0.99, 1)\"]",
    );
    assert!(heard_in_runs(&file, false) == heard_in_runs(&file, true));
}

#[test]
fn a_signal_can_have_two_names() {
    let heard = |play: &str| {
        let file = sound(&format!("\"start\": [\"air = stream()\"], \"play\": [{play}]"));
        heard_in_runs(&file, false)
    };
    let expected = heard("\"wave = smooth(noise(air), 500)\", \"out = 1.5 * wave\"");
    let named = heard(
        "\"wave = smooth(noise(air), 500)\", \"copy = wave\", \"out = copy\", \"out += 0.5 * wave\"",
    );
    let off = expected.iter().zip(&named).map(|(one, other)| (one - other).abs());
    assert!(off.fold(0.0, f32::max) < 1e-6);
}

#[test]
fn a_tone_of_no_number_silences_the_layer() {
    let file = sound("\"update\": [\"bad = 1 % 0\"], \"play\": [\"out = tone(bad)\"]");
    let mut engine = Engine::new(7);
    engine.add_sound(file.as_bytes()).unwrap();
    engine.schedule(0, start(0, "test")).unwrap();
    assert!(listen(&mut engine, 10).iter().all(|sample| *sample == 0.0));
    assert_eq!(engine.broken_layers(), 1);
}

#[test]
fn a_file_that_would_need_too_much_is_refused() {
    // What the sound remembers would fit, but not together with the numbers of the file.
    let rows: Vec<String> = (0..21).map(|row| format!("\"r{row}\": 64")).collect();
    let table: Vec<String> = (0..64).map(|number| number.to_string()).collect();
    let too_big = sound(&format!(
        "\"rows\": {{ {} }},\n\"tables\": {{ \"t\": [{}] }}, \"play\": [\"out = 0.1 * r20[63] + t[1]\"]",
        rows.join(", "),
        table.join(", ")
    ));
    assert_eq!(error(too_big), "line 1: there are too many numbers to remember");
    let sum = sound(&format!("\"play\": [\"out = 0{}\"]", " - 0".repeat(5_000)));
    assert_eq!(error(sum), "line 2: there are too many numbers");
}

#[test]
fn a_sound_can_only_have_so_many_formulas_and_numbers() {
    let refusal = |count: usize, formula: &dyn Fn(usize) -> String| {
        let play: Vec<_> = (0..count).map(|index| format!("\"{}\"", formula(index))).collect();
        let file = format!(
            r#"{{ "format": "timbrel-sound/0.1", "name": "long", "play": ["out = 0", {}] }}"#,
            play.join(", ")
        );
        let added = Engine::new(7).add_sound(file.as_bytes());
        added.err().map(|error| error.to_string())
    };
    let same = |_| "out += 0.1".to_string();
    let different = |index| format!("out += 0.{:03}", index + 1);
    assert_eq!(refusal(100, &same), None);
    assert_eq!(refusal(500, &same).unwrap(), "line 1: there are too many formulas");
    assert_eq!(refusal(100, &different), None);
    assert_eq!(refusal(240, &different).unwrap(), "line 1: there are too many different numbers");
}
