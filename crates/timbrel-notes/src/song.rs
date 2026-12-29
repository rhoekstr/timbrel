//! What a song file holds.

use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::pitch::hertz;

/// What a song file calls its format. A later version will have another name.
pub const FORMAT: &str = "timbrel-song/0.1";

/// The last beat on which anything in a song can end.
pub const LONGEST_IN_BEATS: f64 = 100_000.0;

/// How many notes a song can have, which is far more than any symphony has. Every pitch of a chord
/// counts.
pub const MOST_NOTES: usize = 100_000;

/// How long a song file can be, in bytes. This leaves room for a song with that many notes.
pub const LONGEST_FILE: usize = 16 << 20;

/// Beats in a minute.
const TEMPOS: std::ops::RangeInclusive<f64> = 10.0..=1_000.0;

/// A piece of music, as a song file describes it. `text.parse()` reads one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Song {
    /// Which version of the format this is: `timbrel-song/0.1`.
    pub format: String,
    /// What the piece is called.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title: String,
    /// Beats in a minute, from 10 to 1,000.
    pub tempo: f64,
    /// Where the tempo changes, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tempo_changes: Vec<TempoChange>,
    /// Those that play together. Each gets a layer of the engine.
    pub parts: Vec<Part>,
}

/// From one beat on, another tempo.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TempoChange {
    /// How many beats into the song.
    pub at: f64,
    /// Beats in a minute, from 10 to 1,000.
    pub tempo: f64,
}

/// What one instrument plays.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Part {
    /// The name of a sound that takes notes, such as `piano`.
    pub sound: String,
    /// Any settings of that sound, and `pan`, `distance` and `echo`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub settings: BTreeMap<String, f32>,
    /// How loud it is, from 0 to 1.
    #[serde(default = "usual_level")]
    pub level: f32,
    /// One after the other.
    pub notes: Vec<Note>,
}

/// A note, a chord or a rest.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Note {
    /// Such as `C4`, `F#3` or `Bb5`, or a number of hertz. A chord has several, with spaces
    /// between them. A rest has none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub pitch: String,
    /// How long it is. The engine holds no note for longer than ten minutes.
    #[serde(default = "one_beat", skip_serializing_if = "is_one")]
    pub beats: f64,
    /// How many beats into the song it starts. Without this, it follows the note before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<f64>,
    /// How loud this note and those after it are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loudness: Option<Loudness>,
    /// Whether it is held for all of its beats, or three quarters if it is staccato as well.
    #[serde(default, skip_serializing_if = "is_false")]
    pub slur: bool,
    /// Whether it is short, and held for only half of its time.
    #[serde(default, skip_serializing_if = "is_false")]
    pub staccato: bool,
    /// Whether it is held for all of its time, without being tied to the next.
    #[serde(default, skip_serializing_if = "is_false")]
    pub tenuto: bool,
    /// Whether it is played harder than those around it.
    #[serde(default, skip_serializing_if = "is_false")]
    pub accent: bool,
    /// Whether a new phrase starts with it. If no note of a part says so, the player finds the
    /// phrases by itself.
    #[serde(default, skip_serializing_if = "is_false")]
    pub phrase: bool,
    /// What is sung to it. No sound can sing yet.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub word: String,
}

/// How loud to play, as sheet music writes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Loudness {
    /// As soft as can be.
    Ppp,
    /// Very soft.
    Pp,
    /// Soft.
    P,
    /// Rather soft.
    Mp,
    /// Rather loud. Every part starts with this.
    Mf,
    /// Loud.
    F,
    /// Very loud.
    Ff,
    /// As loud as can be.
    Fff,
}

impl Loudness {
    /// How hard a note is played, from 0 to 1.
    pub(crate) fn force(self) -> f32 {
        match self {
            Self::Ppp => 0.15,
            Self::Pp => 0.25,
            Self::P => 0.38,
            Self::Mp => 0.5,
            Self::Mf => 0.62,
            Self::F => 0.75,
            Self::Ff => 0.88,
            Self::Fff => 1.0,
        }
    }
}

impl Part {
    /// Each note with the beats at which it starts and ends.
    pub fn timed(&self) -> impl Iterator<Item = (f64, f64, &Note)> {
        self.notes.iter().scan(0.0, |end, note| {
            let start = note.at.unwrap_or(*end);
            *end = start + note.beats;
            Some((start, *end, note))
        })
    }
}

impl Note {
    /// A rest of one beat.
    pub fn rest() -> Self {
        Self {
            pitch: String::new(),
            beats: one_beat(),
            at: None,
            loudness: None,
            slur: false,
            staccato: false,
            tenuto: false,
            accent: false,
            phrase: false,
            word: String::new(),
        }
    }

    /// How much of its time it is held.
    pub(crate) fn held(&self) -> f64 {
        match self {
            // With a slur too, it is a little longer, but still apart from the next.
            Self { staccato: true, slur, tenuto, .. } => {
                if *slur || *tenuto {
                    0.75
                } else {
                    0.5
                }
            }
            Self { slur: true, .. } | Self { tenuto: true, .. } => 1.0,
            _ => 0.9,
        }
    }

    /// Whether it has no pitch.
    pub fn is_rest(&self) -> bool {
        self.pitch.trim().is_empty()
    }

    /// The pitches of a chord, one of a single note, and none of a rest.
    pub(crate) fn hertz(&self) -> impl Iterator<Item = Result<f32, String>> {
        self.pitch.split_whitespace().map(hertz)
    }
}

#[expect(clippy::trivially_copy_pass_by_ref, reason = "serde passes a reference")]
fn is_false(mark: &bool) -> bool {
    !mark
}

fn is_one(beats: &f64) -> bool {
    *beats == 1.0
}

fn usual_level() -> f32 {
    0.8
}

fn one_beat() -> f64 {
    1.0
}

/// Why a file is not a song, or why a song cannot be played.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SongError(pub(crate) String);

impl fmt::Display for SongError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for SongError {}

/// Writes the file, with each note on a line of its own, as a person would.
impl fmt::Display for Song {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { format, title, tempo, tempo_changes, parts } = self;
        writeln!(f, "{{\n  \"format\": {},", json(format)?)?;
        if !title.is_empty() {
            writeln!(f, "  \"title\": {},", json(title)?)?;
        }
        writeln!(f, "  \"tempo\": {},", json(tempo)?)?;
        if !tempo_changes.is_empty() {
            writeln!(f, "  \"tempo_changes\": [")?;
            write_lines(f, "    ", tempo_changes)?;
            writeln!(f, "  ],")?;
        }
        writeln!(f, "  \"parts\": [")?;
        for (index, Part { sound, settings, level, notes }) in parts.iter().enumerate() {
            writeln!(f, "    {{\n      \"sound\": {},", json(sound)?)?;
            if !settings.is_empty() {
                writeln!(f, "      \"settings\": {},", json(settings)?)?;
            }
            writeln!(f, "      \"level\": {},\n      \"notes\": [", json(level)?)?;
            write_lines(f, "        ", notes)?;
            let comma = if index + 1 < parts.len() { "," } else { "" };
            writeln!(f, "      ]\n    }}{comma}")?;
        }
        write!(f, "  ]\n}}")
    }
}

fn write_lines(f: &mut fmt::Formatter<'_>, indent: &str, values: &[impl Serialize]) -> fmt::Result {
    for (index, value) in values.iter().enumerate() {
        let comma = if index + 1 < values.len() { "," } else { "" };
        writeln!(f, "{indent}{}{comma}", json(value)?)?;
    }
    Ok(())
}

fn json(value: &impl Serialize) -> Result<String, fmt::Error> {
    serde_json::to_string(value).map_err(|_| fmt::Error)
}

impl FromStr for Song {
    type Err = SongError;

    fn from_str(text: &str) -> Result<Self, SongError> {
        if text.len() > LONGEST_FILE {
            return Err(SongError("a song file can have at most 16 megabytes".into()));
        }
        let song: Self =
            serde_json::from_str(text).map_err(|error| SongError(error.to_string()))?;
        song.check()?;
        Ok(song)
    }
}

impl Song {
    /// What the shape of the file cannot say.
    ///
    /// # Errors
    ///
    /// If a player would refuse it, whatever engine it is for.
    pub fn check(&self) -> Result<(), SongError> {
        self.find_fault().map_err(SongError)
    }

    fn find_fault(&self) -> Result<(), String> {
        if self.format != FORMAT {
            return Err(format!("the format is {:?}, and not {FORMAT:?}", self.format));
        }
        if self.parts.is_empty() {
            return Err("there are no parts to play".into());
        }
        check_tempo(self.tempo)?;
        let mut last = 0.0;
        for (index, change) in self.tempo_changes.iter().enumerate() {
            let in_change = |fault| format!("tempo change {}: {fault}", index + 1);
            check_tempo(change.tempo).map_err(in_change)?;
            if !(0.0..=LONGEST_IN_BEATS).contains(&change.at) {
                return Err(in_change(format!("beat {} is not from 0 to 100,000", change.at)));
            }
            if change.at < last {
                return Err(in_change(format!("beat {} is out of order", change.at)));
            }
            last = change.at;
        }
        let notes = self.parts.iter().flat_map(|part| &part.notes);
        if notes.map(|note| note.pitch.split_whitespace().count()).sum::<usize>() > MOST_NOTES {
            return Err("a song can have at most 100,000 notes".into());
        }
        for (number, part) in self.parts.iter().enumerate() {
            for (index, (start, end, note)) in part.timed().enumerate() {
                let is_in_time = start >= 0.0 && note.beats > 0.0 && end <= LONGEST_IN_BEATS;
                let fault = if is_in_time {
                    note.hertz().find_map(Result::err)
                } else {
                    Some(format!(
                        "a length of {} from beat {start} does not fit. A song goes from beat 0 to 100,000",
                        note.beats
                    ))
                };
                if let Some(fault) = fault {
                    return Err(format!("note {} of part {}: {fault}", index + 1, number + 1));
                }
            }
        }
        Ok(())
    }
}

fn check_tempo(tempo: f64) -> Result<(), String> {
    if TEMPOS.contains(&tempo) {
        Ok(())
    } else {
        Err(format!("a tempo of {tempo} is out of range. It goes from 10 to 1,000"))
    }
}
