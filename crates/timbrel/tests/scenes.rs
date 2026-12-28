//! What a scene file can say, and what happens to a wrong one.

use std::fmt::Write;

use timbrel::{BLOCK_FRAMES, Command, Engine, MAX_FILE_BYTES, USUAL_LAYERS};

mod common;

use common::{begin, sound};

const NIGHT: &str = include_str!("../../../scenes/night.json");
const PORCH: &str = include_str!("../../../scenes/porch.json");
const RAIN: &str = r#""sound": "rain", "intensity": 0.4, "distance": 0, "level": 1"#;

/// A scene with this in its list of sounds.
fn scene(sounds: &str) -> String {
    format!("{{ \"format\": \"timbrel-scene/0.1\", \"seed\": 7, \"sounds\": [{sounds}] }}")
}

fn open(file: &str) -> Engine {
    let mut engine = Engine::new(0);
    engine.open_scene(file.as_bytes()).unwrap();
    engine
}

fn error(file: impl AsRef<[u8]>) -> String {
    Engine::new(0).open_scene(file.as_ref()).unwrap_err().to_string()
}

/// Every sample of the first few seconds, as bits.
fn listen(mut engine: Engine) -> Vec<u32> {
    let (mut left, mut right) = ([0.0; BLOCK_FRAMES], [0.0; BLOCK_FRAMES]);
    let mut heard = Vec::new();
    for _ in 0..1_500 {
        engine.render(&mut left, &mut right);
        heard.extend(left.iter().chain(&right).map(|sample| sample.to_bits()));
    }
    heard
}

#[test]
fn a_scene_sounds_like_the_same_commands() {
    let set = |layer, setting, value| Command::Set { layer, setting, value };
    let mut engine = Engine::new(12);
    for command in [
        Command::SetVolume { volume: 0.9 },
        Command::SetSpace { space: 0.3 },
        Command::SetKey { key: 7.0 },
        Command::SetScale { scale: 1.0 },
        begin(
            0,
            sound(
                "strings",
                &[("tune", 0.0), ("tempo", 84.0), ("melody", 0.3), ("touch", 0.5), ("timing", 0.5)],
            ),
            0.7,
        ),
        set(0, "echo", 0.2),
        begin(1, sound("chimes", &[("pace", 0.3), ("size", 0.2)]), 0.3),
        set(1, "pan", -0.6),
        set(1, "echo", 0.4),
        begin(2, sound("wind", &[("strength", 0.3), ("gustiness", 0.6)]), 0.5),
    ] {
        engine.schedule(0, command).unwrap();
    }
    let heard = listen(open(PORCH));
    assert!(heard == listen(engine));
    assert!(heard != listen(open(NIGHT)));
}

#[test]
fn the_order_in_a_file_changes_nothing() {
    let sorted = r#"{
        "sounds": [{
            "timing": 0, "tempo": 90, "touch": 0, "tune": 1, "melody": 0, "loop": 1, "level": 1,
            "layer": 3, "sound": "strings"
        }],
        "seed": 9007199254740991, "mix": { "scale": 2, "key": 5 }, "about": "",
        "app": { "off": ["rain"], "sounds": null }, "format": "timbrel-scene\/0.1"
    }"#;
    let sound = sound(
        "strings",
        &[("tune", 1.0), ("tempo", 90.0), ("melody", 0.0), ("touch", 0.0), ("timing", 0.0)],
    );
    let mut engine = Engine::new(9_007_199_254_740_991);
    for command in [
        Command::SetKey { key: 5.0 },
        Command::SetScale { scale: 2.0 },
        begin(3, sound, 1.0),
        Command::Set { layer: 3, setting: "loop", value: 1.0 },
    ] {
        engine.schedule(0, command).unwrap();
    }
    assert!(listen(open(sorted)) == listen(engine));
}

#[test]
fn a_scene_can_use_every_layer_and_every_setting() {
    let mut sounds = String::new();
    for layer in (0..USUAL_LAYERS).rev() {
        let place = r#""pan": -1, "distance": 1, "echo": 1, "loop": 600"#;
        let end = if layer == 0 { "" } else { "," };
        write!(sounds, r#"{{"sound":"surf","size":1,"level":1,"layer":{layer},{place}}}{end}"#)
            .unwrap();
    }
    let mix = r#""mix": { "volume": 1, "space": 1, "key": 11, "scale": 3 }, "sounds""#;
    let file = scene(&sounds).replace("\"sounds\"", mix);
    assert!(listen(open(&file)).iter().any(|bits| *bits != 0));
    assert!(listen(open(&scene(""))).iter().all(|bits| *bits == 0));
}

#[test]
fn each_mistake_is_named_with_its_line() {
    let rain_and = |more: &str| scene(&format!("{{ {RAIN}, {more} }}"));
    let night = |from, to| {
        assert!(NIGHT.contains(from));
        NIGHT.replacen(from, to, 1)
    };
    for (file, expected) in [
        (night("0.45,", "0.45"), "line 6: expected a comma or }"),
        (night("\"seed\": 7,", ""), "line 1: seed is missing"),
        (
            night("\"seed\": 7", "\"seed\": 7.5"),
            "line 4: seed must be a whole number from 0 to 9007199254740991",
        ),
        (
            night("\"seed\": 7", "\"seed\": 9007199254740992"),
            "line 4: seed must be a whole number from 0 to 9007199254740991",
        ),
        (night("\"seed\"", "\"sede\""), "line 4: nothing here is called \"sede\""),
        (
            night("0.1\"", "0.2\", \"new\": 1"),
            "line 2: format is \"timbrel-scene/0.2\", and only \"timbrel-scene/0.1\" can be read",
        ),
        (night("\"format\"", "\"Format\""), "line 1: format is missing"),
        (night("\"Rain on", "7, \"about\": \"Rain on"), "line 3: about is here twice"),
        (
            night("\"rain\"", "\"ra\u{202e}in\u{e9}\""),
            "line 6: there is no sound called \"ra?in?\"",
        ),
        (night("\"rain\"", "1"), "line 6: sound must be in double quotes"),
        (night("0.45", "4.5"), "line 6: intensity must be from 0 to 1"),
        (night("0.45", "1e999"), "line 6: intensity must be a number"),
        (night("0.45", "\"0.45\""), "line 6: intensity must be a number"),
        (night("\"intensity\": 0.45, ", ""), "line 6: intensity is missing"),
        (night("\"loop\": 45", "\"loop\": 601"), "line 8: loop must be from 0 to 600"),
        (
            night("\"size\": 0.6, \"level\": 0.5", "\"size\": 0.6, \"level\": 1.5"),
            "line 8: level must be from 0 to 1",
        ),
        (rain_and("\"tempo\": 900"), "line 1: rain has no tempo"),
        (rain_and("\"layer\": 16"), "line 1: layer must be a whole number from 0 to 15"),
        (rain_and("\"layer\": -1"), "line 1: layer must be a whole number from 0 to 15"),
        (rain_and("\"echo\": null"), "line 1: echo must be a number"),
        (
            scene(r#"{ "sound": "tone", "hertz": 220, "level": 1, "loop": 9 }"#),
            "line 1: tone has no loop",
        ),
        (scene(r#"{ "sound": "noise" }"#), "line 1: level is missing"),
        (scene(r#"{ "level": 1 }"#), "line 1: sound is missing"),
        (scene("7"), "line 1: a sound must be in braces, like { this }"),
        (
            scene(&format!("{{ {RAIN}, \"layer\": 1 }},\n{{ {RAIN} }}")),
            "line 2: layer 1 already has a sound",
        ),
        (
            scene(&vec![format!("{{ {RAIN} }}"); 17].join(",\n")),
            "line 17: a scene has at most 16 sounds",
        ),
        (PORCH.replace("\"key\": 7", "\"key\": 12"), "line 5: key must be from 0 to 11"),
        (PORCH.replace("\"key\"", "\"tempo\""), "line 5: nothing here is called \"tempo\""),
        ("[]".into(), "line 1: a scene must be in braces, like { this }"),
        (String::new(), "line 1: expected a value"),
        (scene("\"no\n"), "line 1: expected a closing quote"),
        (night("\"Rain on", "7, \"app\": \"Rain on"), "line 3: about must be in double quotes"),
        // One setting on each line, as the console writes them.
        (
            scene(&RAIN.replace(", ", ",\n").replace("0.4", "4"))
                .replace('[', "[{")
                .replace(']', "}]"),
            "line 2: intensity must be from 0 to 1",
        ),
        (scene("{\n\"sound\": \"noise\",\n\"level\": 2\n}"), "line 3: level must be from 0 to 1"),
    ] {
        assert_eq!(error(&file), expected, "{file}");
    }
}

#[test]
fn a_file_that_is_too_big_or_not_text_is_refused() {
    let padded = |size: usize| format!("{NIGHT}{}", " ".repeat(size - NIGHT.len()));
    open(&padded(MAX_FILE_BYTES));
    assert_eq!(error(padded(MAX_FILE_BYTES + 1)), "line 1: a file has at most 65536 bytes");
    assert_eq!(error(b"\xff\xfe{\0}\0"), "line 1: this is not a text file in UTF-8");
    assert_eq!(error(b"{\n\n\xff}"), "line 3: this is not a text file in UTF-8");
    // Some Windows programs begin a file with a mark.
    open(&format!("\u{feff}{NIGHT}"));
}

#[test]
fn a_place_written_out_as_0_is_the_same_as_none() {
    let zeros = r#", "pan": 0, "echo": -0.0, "loop": 0"#;
    let [plain, written] =
        ["", zeros].map(|place| listen(open(&scene(&format!("{{{RAIN}{place}}}")))));
    assert!(plain == written);
}

#[test]
fn a_new_scene_replaces_the_old_one_and_a_wrong_one_changes_nothing() {
    let mut engine = open(PORCH);
    // Long enough to fill the echo, which must not be heard in the next scene.
    for _ in 0..1_500 {
        engine.render(&mut [0.0; BLOCK_FRAMES], &mut [0.0; BLOCK_FRAMES]);
    }
    engine.open_scene(NIGHT.as_bytes()).unwrap();
    // The mistake is in the last sound, after two that are right.
    let wrong = PORCH.replace("\"level\": 0.5", "\"level\": 5");
    engine.open_scene(wrong.as_bytes()).unwrap_err();
    assert!(listen(engine) == listen(open(NIGHT)));
}
