//! Waterfalls, a tin roof, geysers, mud, drips and leaves.

use crate::common::{Sound, sound};

use crate::{SECOND, brightness, loudness, raw_peak, spread, start};

/// Each with the settings that are the loudest.
const LOUDEST: [Sound; 6] = [
    ("waterfall", &[("size", 1.0)]),
    ("tin_roof", &[("intensity", 1.0), ("ringing", 1.0)]),
    ("geyser", &[("power", 1.0)]),
    ("mud_pots", &[("pace", 1.0), ("thickness", 0.0)]),
    ("drips", &[("pace", 1.0), ("cave", 1.0)]),
    ("leaves", &[("breeze", 1.0), ("dryness", 0.0)]),
];

/// The sound with each end of one setting.
fn ends(name: &'static str, setting: &'static str) -> [Vec<[f32; 2]>; 2] {
    [0.0, 1.0].map(|value| start(sound(name, &[(setting, value)]), 60).1)
}

#[test]
fn none_is_ever_too_loud() {
    for sound in LOUDEST {
        let peak = raw_peak(sound, 600);
        assert!((0.15..1.6).contains(&peak), "{sound:?} {peak}");
    }
}

#[test]
fn more_of_it_is_louder() {
    for (name, setting) in [
        ("waterfall", "size"),
        ("tin_roof", "intensity"),
        ("geyser", "power"),
        ("mud_pots", "pace"),
        ("drips", "pace"),
        ("leaves", "breeze"),
    ] {
        let [less, more] = ends(name, setting).map(|heard| loudness(&heard));
        assert!(less + 3.0 < more, "{name} {less} {more}");
    }
}

#[test]
fn a_great_waterfall_and_thick_mud_are_deeper() {
    for (name, setting) in [("waterfall", "size"), ("mud_pots", "thickness")] {
        let [small, great] = ends(name, setting).map(|heard| brightness(&heard));
        assert!(great + 1.0 < small, "{name} {small} {great}");
    }
}

/// Long rings fill the room that there is for drops, so this is the hardest case.
#[test]
fn more_rain_is_louder_on_a_roof_that_rings() {
    let [less, more] = [0.45, 1.0].map(|intensity| {
        let settings = &[("intensity", intensity), ("ringing", 1.0)];
        loudness(&start(sound("tin_roof", settings), 60).1)
    });
    assert!(less + 2.0 < more, "{less} {more}");
}

#[test]
fn single_drops_ring_on() {
    let [dull, ringing] = [0.0, 1.0].map(|ringing| {
        let settings = &[("intensity", 0.0), ("ringing", ringing)];
        loudness(&start(sound("tin_roof", settings), 60).1)
    });
    assert!(dull + 5.0 < ringing, "{dull} {ringing}");
}

#[test]
fn green_leaves_hiss_higher_than_dry_ones() {
    let [green, dry] = ends("leaves", "dryness").map(|heard| brightness(&heard));
    assert!(dry + 3.0 < green, "{green} {dry}");
}

/// A great hall goes on sounding between two drops.
#[test]
fn a_cave_answers() {
    let [corner, hall] = ends("drips", "cave").map(|heard| {
        spread(&heard.chunks(SECOND / 50).map(loudness).map(|it| it.max(-90.0)).collect::<Vec<_>>())
    });
    assert!(hall + 3.0 < corner, "{corner} {hall}");
}
