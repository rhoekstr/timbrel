use crate::common::{Sound, sound};

use crate::{SECOND, loudness, raw_peak, start};

/// Each with the settings that are the loudest.
const LOUDEST: [Sound; 5] = [
    ("birds", &[("count", 12.0), ("pace", 1.0)]),
    ("frogs", &[("count", 16.0), ("size", 1.0)]),
    ("owls", &[("pace", 1.0), ("kind", 1.0)]),
    ("loons", &[("pace", 1.0), ("laughter", 0.0)]),
    ("cicadas", &[("count", 12.0), ("heat", 1.0)]),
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
    for (name, most, other) in
        [("birds", 12.0, "pace"), ("frogs", 16.0, "size"), ("cicadas", 12.0, "heat")]
    {
        let [few, many] = [1.0, most]
            .map(|count| loudness(&start(sound(name, &[("count", count), (other, 0.5)]), 60).1));
        assert!(few + 1.0 < many, "{name} {few} {many}");
    }
}

/// They leave silence between their calls.
#[test]
fn a_higher_pace_means_more_calls() {
    for name in ["birds", "owls", "loons"] {
        let [slow, quick] = [0.0, 1.0].map(|pace| {
            let (_, heard) = start(sound(name, &[("pace", pace)]), 120);
            heard.chunks(SECOND / 10).filter(|part| loudness(part) > -50.0).count()
        });
        assert!(2 * slow < quick, "{name} {slow} {quick}");
    }
}
