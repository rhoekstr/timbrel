//! Which instrument plays a part, and what it is in the numbers of MIDI.

/// Each instrument that comes with Timbrel, with the MIDI program that is closest, from 1.
const PROGRAMS: [(&str, usize); 20] = [
    ("piano", 1),
    ("electric_piano", 5),
    ("bell", 15),
    ("marimba", 13),
    ("organ", 20),
    ("guitar", 25),
    ("bass", 34),
    ("double_bass", 33),
    ("violin", 41),
    ("cello", 43),
    ("timpani", 48),
    ("trumpet", 57),
    ("trombone", 58),
    ("tuba", 59),
    ("french_horn", 61),
    ("saxophone", 67),
    ("oboe", 69),
    ("clarinet", 72),
    ("flute", 74),
    ("pad", 90),
];

/// Words in the names of instruments, and what plays them. The first that fits counts.
const WORDS: [(&str, &str); 65] = [
    ("electric piano", "electric_piano"),
    ("rhodes", "electric_piano"),
    ("clarinet", "clarinet"),
    ("bassoon", "clarinet"),
    ("english horn", "oboe"),
    ("oboe", "oboe"),
    ("basset", "clarinet"),
    ("saxhorn", "trombone"),
    ("sax", "saxophone"),
    ("flugelhorn", "trumpet"),
    ("trumpet", "trumpet"),
    ("cornet", "trumpet"),
    ("trombone", "trombone"),
    ("euphonium", "trombone"),
    ("tuba", "tuba"),
    ("sousaphone", "tuba"),
    ("horn", "french_horn"),
    ("timpani", "timpani"),
    ("kettledrum", "timpani"),
    ("kettle drum", "timpani"),
    ("marching drum", "marching_drums"),
    ("drumline", "marching_drums"),
    ("bass drum", "drums"),
    ("double bass", "double_bass"),
    ("contrabass", "double_bass"),
    ("kontrabass", "double_bass"),
    ("contrabbasso", "double_bass"),
    ("contrebasse", "double_bass"),
    ("string bass", "double_bass"),
    ("upright bass", "double_bass"),
    ("drum", "drums"),
    ("percussion", "drums"),
    ("cymbal", "drums"),
    ("organ", "organ"),
    ("accordion", "organ"),
    ("harmonica", "organ"),
    ("bass", "bass"),
    ("guitar", "guitar"),
    ("ukulele", "guitar"),
    ("banjo", "guitar"),
    ("mandolin", "guitar"),
    ("harp", "guitar"),
    ("flute", "flute"),
    ("lute", "guitar"),
    ("violin", "violin"),
    ("viola", "violin"),
    ("cello", "cello"),
    ("fiddle", "violin"),
    ("string", "violin"),
    ("piccolo", "flute"),
    ("recorder", "flute"),
    ("whistle", "flute"),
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
    PROGRAMS
        .iter()
        .map(|(sound, _)| *sound)
        .chain(KITS.map(|kit| kit.sound))
        .find(|sound| *sound == name)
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
        12..=14 | 115 => "marimba",
        17..=24 | 81..=88 | 110 => "organ",
        16 | 25..=32 | 47 | 105..=109 => "guitar",
        33 | 44 => "double_bass",
        34..=40 => "bass",
        43 => "cello",
        41..=42 | 45..=46 | 49..=50 | 111 => "violin",
        48 => "timpani",
        57 | 60 | 62..=64 => "trumpet",
        58 => "trombone",
        59 => "tuba",
        61 => "french_horn",
        65..=68 => "saxophone",
        69..=70 | 112 => "oboe",
        71..=72 => "clarinet",
        73..=80 => "flute",
        51..=56 | 89..=104 => "pad",
        114 | 116..=120 => DRUMS.sound,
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

/// A sound whose keys are drums.
pub(crate) struct Kit {
    pub(crate) sound: &'static str,
    /// Each is two keys higher than the one before, from C4 on.
    pub(crate) drums: [Drum; 7],
    /// The key for each drum of General MIDI, from its number 35 on.
    keys: [&'static str; 25],
}

const KITS: [&Kit; 2] = [&DRUMS, &MARCHING_DRUMS];

const DRUMS: Kit = Kit {
    sound: "drums",
    drums: [
        Drum { name: "Kick", number: 36, place: ('F', 4) },
        Drum { name: "Snare", number: 38, place: ('C', 5) },
        Drum { name: "Closed hat", number: 42, place: ('G', 5) },
        Drum { name: "Open hat", number: 46, place: ('G', 5) },
        Drum { name: "Low tom", number: 45, place: ('A', 4) },
        Drum { name: "High tom", number: 50, place: ('E', 5) },
        Drum { name: "Cymbal", number: 49, place: ('A', 5) },
    ],
    keys: [
        "C4", "C4", "D4", "D4", "D4", "D4", "G#4", "E4", "G#4", "E4", "G#4", "F#4", "A#4", "A#4",
        "C5", "A#4", "C5", "C5", "C5", "E4", "C5", "E4", "C5", "D4", "C5",
    ],
};

const MARCHING_DRUMS: Kit = Kit {
    sound: "marching_drums",
    drums: [
        Drum { name: "Bass drum", number: 36, place: ('F', 4) },
        Drum { name: "Snare", number: 38, place: ('C', 5) },
        Drum { name: "Snare with the rim", number: 37, place: ('C', 5) },
        Drum { name: "Low tenor", number: 45, place: ('A', 4) },
        Drum { name: "High tenor", number: 50, place: ('E', 5) },
        // The shortest cymbal that General MIDI has, a splash.
        Drum { name: "Choked cymbals", number: 55, place: ('A', 5) },
        Drum { name: "Cymbals", number: 49, place: ('A', 5) },
    ],
    keys: [
        "C4", "C4", "E4", "D4", "E4", "D4", "F#4", "A#4", "F#4", "A#4", "F#4", "C5", "G#4", "G#4",
        "C5", "G#4", "C5", "C5", "C5", "A#4", "A#4", "E4", "C5", "D4", "C5",
    ],
};

impl Kit {
    /// The key for a drum of General MIDI, by its number, and whether there is one like it.
    pub(crate) fn key_of(&self, number: usize) -> (&'static str, bool) {
        let key = number.checked_sub(35).and_then(|index| self.keys.get(index));
        key.map_or(("D4", false), |key| (key, true))
    }
}

/// The kit that this sound is, if its keys are drums.
pub(crate) fn kit_of(sound: &str) -> Option<&'static Kit> {
    KITS.into_iter().find(|kit| kit.sound == sound)
}

/// The kit for a part whose notes have no pitch.
pub(crate) fn kit_for(part_name: &str) -> &'static Kit {
    let name = part_name.to_lowercase();
    let is_marching = ["marching", "drumline", "drum line"].iter().any(|word| name.contains(word));
    if is_marching { &MARCHING_DRUMS } else { &DRUMS }
}
