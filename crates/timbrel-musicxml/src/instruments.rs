//! Which instrument plays a part, and what it is in the numbers of MIDI.

/// Each instrument that comes with Timbrel, with the MIDI program that is closest, from 1.
const PROGRAMS: [(&str, usize); 11] = [
    ("piano", 1),
    ("electric_piano", 5),
    ("bell", 15),
    ("marimba", 13),
    ("organ", 20),
    ("guitar", 25),
    ("bass", 33),
    ("violin", 41),
    ("clarinet", 72),
    ("flute", 74),
    ("pad", 90),
];

pub(crate) const DRUMS: &str = "drums";

/// Words in the names of instruments, and what plays them. The first that fits counts.
const WORDS: [(&str, &str); 49] = [
    ("electric piano", "electric_piano"),
    ("rhodes", "electric_piano"),
    ("bass clarinet", "clarinet"),
    ("bass drum", DRUMS),
    ("double bass", "bass"),
    ("drum", DRUMS),
    ("percussion", DRUMS),
    ("cymbal", DRUMS),
    ("organ", "organ"),
    ("accordion", "organ"),
    ("harmonica", "organ"),
    ("bassoon", "clarinet"),
    ("bass", "bass"),
    ("guitar", "guitar"),
    ("ukulele", "guitar"),
    ("banjo", "guitar"),
    ("mandolin", "guitar"),
    ("harp", "guitar"),
    ("lute", "guitar"),
    ("violin", "violin"),
    ("viola", "violin"),
    ("cello", "violin"),
    ("fiddle", "violin"),
    ("string", "violin"),
    ("piccolo", "flute"),
    ("flute", "flute"),
    ("recorder", "flute"),
    ("whistle", "flute"),
    ("clarinet", "clarinet"),
    ("oboe", "clarinet"),
    ("sax", "clarinet"),
    ("horn", "clarinet"),
    ("trumpet", "clarinet"),
    ("cornet", "clarinet"),
    ("trombone", "clarinet"),
    ("tuba", "clarinet"),
    // No sound can sing yet.
    ("voice", "clarinet"),
    ("vocal", "clarinet"),
    ("soprano", "clarinet"),
    ("alto", "clarinet"),
    ("tenor", "clarinet"),
    ("baritone", "clarinet"),
    ("choir", "clarinet"),
    ("marimba", "marimba"),
    ("xylophone", "marimba"),
    ("vibraphone", "marimba"),
    ("bell", "bell"),
    ("glockenspiel", "bell"),
    ("pad", "pad"),
];

/// The MIDI program for a sound. One that did not come with Timbrel has none.
pub(crate) fn program_of(sound: &str) -> Option<usize> {
    PROGRAMS.iter().find(|(name, _)| *name == sound).map(|(_, program)| *program)
}

/// The sound with this very name, written as sheet music would or as a song would.
pub(crate) fn named(name: &str) -> Option<&'static str> {
    let name = name.trim().to_lowercase().replace(' ', "_");
    PROGRAMS.iter().map(|(sound, _)| *sound).chain([DRUMS]).find(|sound| *sound == name)
}

/// What can play an instrument with this name, or with this MIDI program.
pub(crate) fn closest(name: &str, program: Option<usize>) -> Option<&'static str> {
    let name = name.to_lowercase();
    let by_name = WORDS.iter().find(|(word, _)| name.contains(word)).map(|(_, sound)| *sound);
    by_name.or_else(|| program.map(family))
}

/// The closest to each program of General MIDI.
fn family(program: usize) -> &'static str {
    match program {
        5..=6 => "electric_piano",
        9..=11 | 15 | 113 => "bell",
        12..=14 | 48 | 115 => "marimba",
        17..=24 | 81..=88 | 110 => "organ",
        16 | 25..=32 | 47 | 105..=109 => "guitar",
        33..=40 => "bass",
        41..=46 | 49..=50 | 111 => "violin",
        57..=72 | 112 => "clarinet",
        73..=80 => "flute",
        51..=56 | 89..=104 => "pad",
        114 | 116..=120 => DRUMS,
        _ => "piano",
    }
}

/// A drum of ours, as sheet music has it.
pub(crate) struct Drum {
    pub(crate) name: &'static str,
    /// Its number in General MIDI.
    pub(crate) number: usize,
    /// The line or space that it is written on.
    pub(crate) place: (char, i32),
}

/// Our drums, each two keys higher than the one before, from C4 on.
pub(crate) const KIT: [Drum; 7] = [
    Drum { name: "Kick", number: 36, place: ('F', 4) },
    Drum { name: "Snare", number: 38, place: ('C', 5) },
    Drum { name: "Closed hat", number: 42, place: ('G', 5) },
    Drum { name: "Open hat", number: 46, place: ('G', 5) },
    Drum { name: "Low tom", number: 45, place: ('A', 4) },
    Drum { name: "High tom", number: 50, place: ('E', 5) },
    Drum { name: "Cymbal", number: 49, place: ('A', 5) },
];

/// The key of our drums for each one of General MIDI, from its key 35 on.
const DRUM_KEYS: [&str; 25] = [
    "C4", "C4", "D4", "D4", "D4", "D4", "G#4", "E4", "G#4", "E4", "G#4", "F#4", "A#4", "A#4", "C5",
    "A#4", "C5", "C5", "C5", "E4", "C5", "E4", "C5", "D4", "C5",
];

/// The key for a drum of General MIDI, by its number, and whether there is one like it.
pub(crate) fn drum_key(number: usize) -> (&'static str, bool) {
    let key = number.checked_sub(35).and_then(|index| DRUM_KEYS.get(index));
    key.map_or(("D4", false), |key| (key, true))
}
