//! Knows when each beat of a song comes.

use timbrel::SAMPLE_RATE;

use crate::expression::{Phrases, slowed};
use crate::song::Song;

/// In beats. A song slows down only if it has this many before its last note, all in one tempo.
const ROOM_TO_SLOW: f64 = 8.0;

/// The time of each beat, as the tempo says and as the player bends it.
pub(crate) struct Clock {
    /// The frame at which the song starts.
    pub start: u64,
    tempos: Tempos,
    /// How much expression there is, from 0 for none.
    expression: f64,
    /// The phrases of the first part, which the others follow. They are counted in seconds, so
    /// that a tempo changes on its beat wherever the phrase has got to.
    phrases: Phrases,
    /// The beat of the last note, if the song slows down before it.
    slows_to: Option<f64>,
}

impl Clock {
    pub fn new(song: &Song, start: u64, expression: f64) -> Self {
        let tempos = Tempos::of(song);
        let phrases = Phrases::of(&song.parts[0]).map(|beat| tempos.seconds_at(beat));
        let last_note = last_note(song);
        // If the song says itself how it ends, that is how.
        let is_written =
            song.tempo_changes.iter().any(|change| change.at > last_note - ROOM_TO_SLOW);
        let slows_to = (last_note >= ROOM_TO_SLOW && !is_written).then_some(last_note);
        Self { start, tempos, expression, phrases, slows_to }
    }

    /// How long into the song a beat comes.
    pub fn seconds_at(&self, beat: f64) -> f64 {
        let written = self.tempos.seconds_at(beat);
        let slowed = self.slows_to.map_or(0.0, |last_note| {
            slowed(beat, last_note) * self.tempos.beat_length_at(last_note)
        });
        written + self.expression * (self.phrases.lag(written) + slowed)
    }

    /// The frame that comes so many seconds into the song.
    pub fn frame_at(&self, seconds: f64) -> u64 {
        self.start + frames(seconds)
    }
}

/// The beat of the last note, in the first of the parts that play until the end. Another may
/// still tick on below it.
fn last_note(song: &Song) -> f64 {
    let last_notes = song.parts.iter().filter_map(|part| {
        let notes = part.timed().filter(|(.., note)| !note.is_rest());
        notes.map(|(start, end, _)| (end, start)).max_by(|a, b| a.0.total_cmp(&b.0))
    });
    // Thirds of a beat do not add up exactly.
    let nearly = 0.05;
    last_notes.fold((0.0, 0.0), |last, next| if next.0 > last.0 + nearly { next } else { last }).1
}

/// The tempo as it is written. For each one: the beat and the second from which it holds, and the
/// length of a beat.
struct Tempos(Vec<(f64, f64, f64)>);

impl Tempos {
    fn of(song: &Song) -> Self {
        let mut tempos = vec![(0.0, 0.0, 60.0 / song.tempo)];
        for change in &song.tempo_changes {
            let (beat, seconds, length) = tempos[tempos.len() - 1];
            tempos.push((change.at, seconds + (change.at - beat) * length, 60.0 / change.tempo));
        }
        Self(tempos)
    }

    fn seconds_at(&self, beat: f64) -> f64 {
        let (from, seconds, length) = self.at(beat);
        seconds + (beat - from) * length
    }

    fn beat_length_at(&self, beat: f64) -> f64 {
        self.at(beat).2
    }

    fn at(&self, beat: f64) -> (f64, f64, f64) {
        // The first is from beat 0 on, and no beat comes before that.
        self.0[self.0.partition_point(|&(from, ..)| from <= beat) - 1]
    }
}

pub(crate) fn frames(seconds: f64) -> u64 {
    (seconds * f64::from(SAMPLE_RATE)).round() as u64
}
