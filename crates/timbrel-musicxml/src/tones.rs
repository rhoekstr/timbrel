//! Pitches, as sheet music and as songs write them.

const LETTERS: [(char, i32); 7] =
    [('C', 0), ('D', 2), ('E', 4), ('F', 5), ('G', 7), ('A', 9), ('B', 11)];

/// The A that orchestras tune to, in hertz and in half steps above C0.
const TUNING: (f64, f64) = (440.0, 57.0);

/// A letter, how many half steps it is raised or lowered by, and an octave.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Tone {
    letter: usize,
    pub(crate) alter: f64,
    pub(crate) octave: i32,
}

impl Tone {
    pub(crate) fn new(letter: &str, alter: f64, octave: i32) -> Option<Self> {
        let letter = LETTERS.iter().position(|(name, _)| letter == name.to_string())?;
        (alter.abs() <= 12.0 && (-12..=12).contains(&octave)).then_some(Self {
            letter,
            alter,
            octave,
        })
    }

    pub(crate) fn letter(self) -> char {
        LETTERS[self.letter].0
    }

    /// In half steps above C0.
    fn height(self) -> f64 {
        f64::from(LETTERS[self.letter].1 + 12 * self.octave) + self.alter
    }

    /// Which drum of the kit plays it. The first and the last play all that is beyond them.
    pub(crate) fn drum(self) -> usize {
        ((self.height() - 48.0) / 2.0).floor().clamp(0.0, 6.0) as usize
    }

    /// The nearest letter below, raised by the rest.
    fn at_height(height: f64) -> Self {
        let whole = (height + 0.5).floor() as i32;
        let letter = LETTERS.iter().rposition(|(_, steps)| *steps <= whole.rem_euclid(12));
        let mut tone =
            Self { letter: letter.unwrap_or(0), alter: 0.0, octave: whole.div_euclid(12) };
        tone.alter = height - tone.height();
        tone
    }

    /// Reads one pitch of a song, which is a name or a number of hertz.
    pub(crate) fn of_song(pitch: &str) -> Option<Self> {
        if let Ok(hertz) = pitch.parse::<f64>() {
            return Some(Self::at_height(TUNING.1 + 12.0 * (hertz / TUNING.0).log2()));
        }
        let (letter, rest) = pitch.split_at_checked(1)?;
        let octave = rest.trim_start_matches(['#', 'b']);
        let marks = &rest[..rest.len() - octave.len()];
        let alter = marks.matches('#').count() as f64 - marks.matches('b').count() as f64;
        Self::new(letter, alter, octave.parse().ok()?)
    }

    /// Moves it for an instrument that sounds higher or lower than it is written.
    pub(crate) fn transposed(self, letters: i32, half_steps: f64) -> Self {
        if letters == 0 && half_steps == 0.0 {
            return self;
        }
        let to = self.letter as i32 + letters;
        let mut tone = Self {
            letter: to.rem_euclid(7) as usize,
            alter: 0.0,
            octave: self.octave + to.div_euclid(7),
        };
        let height = self.height() + half_steps;
        tone.alter = height - tone.height();
        if tone.alter.abs() <= 2.0 { tone } else { Self::at_height(height) }
    }

    /// As a song writes it.
    pub(crate) fn to_song(self) -> String {
        let marks = match self.alter {
            0.0 => "",
            1.0 => "#",
            2.0 => "##",
            -1.0 => "b",
            -2.0 => "bb",
            // Between the keys of a piano, or an odd spelling.
            _ => {
                let hertz = TUNING.0 * ((self.height() - TUNING.1) / 12.0).exp2();
                let hertz = format!("{hertz:.2}");
                return hertz.trim_end_matches('0').trim_end_matches('.').to_owned();
            }
        };
        format!("{}{marks}{}", self.letter(), self.octave)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pitch_comes_back_as_it_was() {
        for pitch in ["C4", "F#3", "Bb5", "Cb4", "B#2", "D##6", "Ebb1", "432.5", "27.5", "19999"] {
            let back = Tone::of_song(pitch).unwrap().to_song();
            // A number that is a key of a piano gets its name.
            assert_eq!(back, if pitch == "27.5" { "A0" } else { pitch });
        }
        assert_eq!(Tone::of_song("H4"), None);
    }

    #[test]
    fn a_clarinet_sounds_a_whole_step_lower() {
        let sounds = |written| Tone::of_song(written).unwrap().transposed(-1, -2.0).to_song();
        assert_eq!(["D4", "C4", "F#4", "Bb3"].map(sounds), ["C4", "Bb3", "E4", "Ab3"]);
    }
}
