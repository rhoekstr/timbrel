//! Engines with less room than usual, next to a usual one.

use timbrel::{BLOCK_FRAMES, BUILT_IN_SOUNDS, Command, CommandError, Engine};

const fn start(layer: usize, sound: &str) -> Command<'_> {
    Command::Start { layer, sound, settings: &[], level: 0.5 }
}

fn render<const LAYERS: usize, const SOUNDS: usize>(
    engine: &mut Engine<LAYERS, SOUNDS>,
) -> [[f32; BLOCK_FRAMES]; 2] {
    let [mut left, mut right] = [[0.0; BLOCK_FRAMES]; 2];
    engine.render(&mut left, &mut right);
    [left, right]
}

/// One layer and room for two sounds are enough for all of them in turn, each read when it starts
/// and forgotten when another needs its place.
#[test]
fn a_tiny_engine_plays_every_sound_as_a_usual_one_does() {
    let mut tiny = Engine::<1, 2>::with_seed(7);
    let mut usual = Engine::new(7);
    for (name, _) in BUILT_IN_SOUNDS.iter().chain(BUILT_IN_SOUNDS) {
        tiny.schedule(0, start(0, name)).unwrap();
        usual.schedule(0, start(0, name)).unwrap();
        // An instrument is silent without one, and the other sounds refuse it.
        let note = Command::PlayNote { layer: 0, hertz: 220.0, force: 0.7, seconds: 1.0 };
        assert_eq!(tiny.schedule(0, note), usual.schedule(0, note));
        let mut is_silent = true;
        for block in 0..1_200 {
            if block == 600 {
                tiny.schedule(0, Command::Stop { layer: 0 }).unwrap();
                usual.schedule(0, Command::Stop { layer: 0 }).unwrap();
            }
            let heard = render(&mut tiny);
            assert!(heard == render(&mut usual), "{name}, block {block}");
            is_silent &= heard.as_flattened().iter().all(|sample| *sample == 0.0);
        }
        assert!(!is_silent, "{name}");
    }
    assert_eq!((tiny.refused_starts(), tiny.broken_layers()), (0, 0));
}

#[test]
fn a_small_engine_refuses_what_it_has_no_room_for() {
    let mut engine = Engine::<2, 2>::with_seed(7);
    let refusal = engine.schedule(0, start(2, "rain")).unwrap_err();
    assert_eq!(refusal, CommandError::NoSuchLayer { highest: 1 });
    assert_eq!(refusal.to_string(), "layer must be from 0 to 1");

    // Room for two usual sounds, and strings take most of it.
    engine.schedule(0, start(0, "strings")).unwrap();
    assert_eq!(engine.schedule(0, start(1, "surf")), Err(CommandError::NoRoom));
    engine.schedule(0, start(1, "tone")).unwrap();
    render(&mut engine);
    assert_eq!(engine.refused_starts(), 0);
}

#[test]
fn a_scene_has_to_fit_a_small_engine() {
    let rain = r#"{ "sound": "rain", "intensity": 0.4, "distance": 0, "level": 1 }"#;
    let scene = |sounds: &str| {
        format!(r#"{{ "format": "timbrel-scene/0.1", "seed": 7, "sounds": [{sounds}] }}"#)
    };
    let refusal = |engine: &mut Engine<2, 2>, sounds: &str| {
        engine.open_scene(scene(sounds).as_bytes()).unwrap_err().to_string()
    };
    let mut engine = Engine::with_seed(7);
    engine.open_scene(scene(&format!("{rain}, {rain}")).as_bytes()).unwrap();
    assert_eq!(
        refusal(&mut engine, &format!("{rain}, {rain}, {rain}")),
        "line 1: a scene has at most 2 sounds"
    );
    assert_eq!(
        refusal(&mut engine, &rain.replace("\"level\"", "\"layer\": 2, \"level\"")),
        "line 1: layer must be a whole number from 0 to 1"
    );

    // What plays stays until it is sure that the file is right.
    let mut engine = Engine::with_seed(7);
    engine.schedule(0, start(0, "strings")).unwrap();
    engine.schedule(0, start(1, "tone")).unwrap();
    assert_eq!(refusal(&mut engine, rain), "line 1: there is not enough room for this sound");
}

/// A few hundred steps at random: whatever a small engine takes, a usual one plays the same way,
/// and what it refuses changes nothing. So nothing that plays or waits is moved or forgotten.
#[test]
fn a_crowded_engine_never_disturbs_what_plays() {
    const OWN: [&str; 4] = ["out = 0", "out = 0.3 * noise()", "out = tone(100)", "out = oops(1)"];
    for seed in 0..8 {
        let mut random = seed * 7_919 + 1;
        let mut pick = |count: usize| {
            random ^= random << 13;
            random ^= random >> 7;
            random ^= random << 17;
            (random >> 11) as usize % count
        };
        let mut small = Engine::<3, 4>::with_seed(seed);
        let mut usual = Engine::<3, 32>::with_seed(seed);
        let (mut taken, mut refused) = (0, 0);
        for step in 0..300 {
            let layer = pick(3);
            let at = small.position() + [0, 0, pick(3_000) as u64][pick(3)];
            let name = match pick(BUILT_IN_SOUNDS.len() + 3) {
                own @ 0..3 => ["a", "b", "rain"][own],
                built_in => BUILT_IN_SOUNDS[built_in - 3].0,
            };
            let command = match pick(8) {
                0 => {
                    let (name, play) = (["a", "b", "rain"][pick(3)], OWN[pick(4)]);
                    let file = format!(
                        r#"{{ "format": "timbrel-sound/0.1", "name": "{name}", "play": ["{play}"] }}"#
                    );
                    if small.add_sound(file.as_bytes()).is_ok() {
                        usual.add_sound(file.as_bytes()).unwrap();
                    }
                    continue;
                }
                1..5 => start(layer, name),
                5 => Command::Set { layer, setting: "loop", value: 1.0 },
                _ => Command::Stop { layer },
            };
            if small.schedule(at, command).is_ok() {
                usual.schedule(at, command).unwrap();
                taken += 1;
            } else {
                refused += 1;
            }
            for _ in 0..pick(if step % 40 == 0 { 700 } else { 12 }) {
                assert!(render(&mut small) == render(&mut usual), "seed {seed}, step {step}");
            }
            assert_eq!(small.refused_starts(), usual.refused_starts());
            assert_eq!((small.broken_layers(), usual.broken_layers()), (0, 0));
        }
        assert!(taken > 50 && refused > 5, "{taken} taken and {refused} refused");
    }
}

/// As docs/SOUNDS.md says.
#[test]
fn an_engine_keeps_19_sounds_as_long_as_the_strings() {
    let (_, strings) = BUILT_IN_SOUNDS.iter().find(|(name, _)| *name == "strings").unwrap();
    let mut engine = Engine::new(7);
    let mut named = |index: usize| {
        let file = strings.replace("\"name\": \"strings\"", &format!("\"name\": \"s{index}\""));
        engine.add_sound(file.as_bytes())
    };
    (0..19).for_each(|index| named(index).unwrap());
    let refusal = named(19).unwrap_err().to_string();
    assert!(refusal.ends_with(": there is not enough room for this sound"), "{refusal}");
}
