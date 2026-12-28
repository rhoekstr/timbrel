//! Knows when each beat of a song comes.

use timbrel::SAMPLE_RATE;

use crate::expression::{Phrases, slowed};
use crate::song::Song;

/// The time of each beat, as the tempo says and as the player bends it.
pub(crate) struct Clock {
    /// The frame at which the song starts.
    pub start: u64,
    /// For each tempo: the beat and the second from which it holds, and the length of a beat.
    tempos: Vec<(f64, f64, f64)>,
    /// How much expression there is, from 0 for none.
    expression: f64,
    /// Those of the first part, which the others follow.
    phrases: Phrases,
    /// The beat of the last note, if the song slows down before it.
    slows_to: Option<f64>,
}

impl Clock {
    pub fn new(song: &Song, start: u64, expression: f64) -> Self {
        let mut tempos = vec![(0.0, 0.0, 60.0 / song.tempo)];
        for change in &song.tempo_changes {
            let (beat, seconds, length) = tempos[tempos.len() - 1];
            tempos.push((change.at, seconds + (change.at - beat) * length, 60.0 / change.tempo));
        }
        let notes = song.parts.iter().flat_map(|part| part.timed());
        let last_note = notes
            .filter(|(.., note)| !note.is_rest())
            .fold(0.0, |last, (start, ..)| start.max(last));
        // If the song says itself how it ends, that is how.
        let is_written = song.tempo_changes.iter().any(|change| change.at > last_note - 8.0);
        let slows_to = (last_note >= 8.0 && !is_written).then_some(last_note);
        Self { start, tempos, expression, phrases: Phrases::of(&song.parts[0]), slows_to }
    }

    /// How long into the song a beat comes.
    pub fn seconds_at(&self, beat: f64) -> f64 {
        let mut played = beat + self.expression * self.phrases.lag(beat);
        if let Some(last_note) = self.slows_to {
            played += self.expression * slowed(beat, last_note);
        }
        let later = self.tempos.partition_point(|&(from, ..)| from <= played);
        // The first is from beat 0 on, and no beat comes before that.
        let (from, seconds, length) = self.tempos[later - 1];
        seconds + (played - from) * length
    }

    /// The frame that comes so many seconds into the song.
    pub fn frame_at(&self, seconds: f64) -> u64 {
        self.start + frames(seconds)
    }
}

pub(crate) fn frames(seconds: f64) -> u64 {
    (seconds * f64::from(SAMPLE_RATE)).round() as u64
}
