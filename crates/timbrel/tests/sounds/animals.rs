use crate::common::{Sound, sound};

use crate::{SECOND, brightness, loudness, raw_peak, start};

/// Each with the settings that are the loudest.
const LOUDEST: [Sound; 9] = [
    ("birds", &[("count", 12.0), ("pace", 1.0)]),
    ("frogs", &[("count", 16.0), ("size", 1.0)]),
    ("owls", &[("pace", 1.0), ("kind", 1.0)]),
    ("loons", &[("pace", 1.0), ("laughter", 0.0)]),
    ("cicadas", &[("count", 12.0), ("heat", 1.0)]),
    ("wolves", &[("count", 6.0), ("pace", 1.0)]),
    ("geese", &[("count", 12.0), ("excitement", 1.0)]),
    ("ravens", &[("pace", 1.0), ("hoarseness", 0.0)]),
    ("bees", &[("count", 16.0), ("temper", 1.0)]),
];

#[test]
fn none_is_ever_too_loud() {
    for sound in LOUDEST {
        let peak = raw_peak(sound, 600);
        assert!((0.15..1.0).contains(&peak), "{sound:?} {peak}");
    }
}

#[test]
fn more_of_them_are_louder() {
    for (name, most, other) in [
        ("birds", 12.0, "pace"),
        ("frogs", 16.0, "size"),
        ("cicadas", 12.0, "heat"),
        ("wolves", 6.0, "pace"),
        ("geese", 12.0, "excitement"),
        ("bees", 16.0, "temper"),
    ] {
        let [few, many] = [1.0, most]
            .map(|count| loudness(&start(sound(name, &[("count", count), (other, 0.5)]), 60).1));
        assert!(few + 1.0 < many, "{name} {few} {many}");
    }
}

/// They leave silence between their calls.
#[test]
fn a_higher_pace_means_more_calls() {
    for (name, setting) in [
        ("birds", "pace"),
        ("owls", "pace"),
        ("loons", "pace"),
        ("ravens", "pace"),
        ("geese", "excitement"),
    ] {
        let [slow, quick] = [0.0, 1.0].map(|value| {
            let (_, heard) = start(sound(name, &[(setting, value)]), 120);
            heard.chunks(SECOND / 10).filter(|part| loudness(part) > -50.0).count()
        });
        assert!(2 * slow < quick, "{name} {slow} {quick}");
    }
}

/// One wolf alone, because a pack of them leaves little silence at any pace.
#[test]
fn a_wolf_howls_more_often_at_a_higher_pace() {
    let [slow, quick] = [0.0, 1.0].map(|pace| {
        let (_, heard) = start(sound("wolves", &[("count", 1.0), ("pace", pace)]), 300);
        heard.chunks(SECOND / 10).filter(|part| loudness(part) > -50.0).count()
    });
    assert!(3 * slow < 2 * quick, "{slow} {quick}");
}

#[test]
fn angry_bees_and_hoarse_ravens_sound_different() {
    let ends =
        |name, setting| [0.0, 1.0].map(|value| start(sound(name, &[(setting, value)]), 120).1);
    let [calm, angry] = ends("bees", "temper").map(|heard| brightness(&heard));
    assert!(calm + 2.0 < angry, "{calm} {angry}");
    let [clear, hoarse] = ends("ravens", "hoarseness").map(|heard| loudness(&heard));
    assert!(hoarse + 3.0 < clear, "{clear} {hoarse}");
}
