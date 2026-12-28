//! What the pitches in a song are called.

/// The lowest and the highest pitch that the engine takes, in hertz.
const RANGE: std::ops::RangeInclusive<f32> = 8.0..=20_000.0;

/// The octave from the C under the A that orchestras tune to, in half steps. Written out, because
/// `powf` differs between platforms.
const OCTAVE: [f64; 12] = [
    261.625_565_300_598_6,
    277.182_630_976_872_1,
    293.664_767_917_407_6,
    311.126_983_722_080_9,
    329.627_556_912_869_9,
    349.228_231_433_003_9,
    369.994_422_711_634_4,
    391.995_435_981_749_3,
    415.304_697_579_945_1,
    440.0,
    466.163_761_518_089_9,
    493.883_301_256_124_1,
];

/// The octave that [`OCTAVE`] is.
const MIDDLE: i32 = 4;

/// The hertz of one pitch: a letter, any sharps or flats and an octave, as in `C4`, `F#3` or
/// `Bb5`, or a number of hertz, as in `432.5`.
pub(crate) fn hertz(text: &str) -> Result<f32, String> {
    let hertz = named(text).or_else(|| text.parse().ok()).ok_or_else(|| {
        format!("{text:?} is not a pitch. Write C4, F#3 or Bb5, or a number of hertz")
    })?;
    if RANGE.contains(&hertz) {
        Ok(hertz)
    } else {
        Err(format!("{text:?} is out of range. A pitch goes from 8 to 20,000 hertz"))
    }
}

/// Whether a song can have this pitch, such as `C4`, `F#3`, `Bb5` or `432.5`.
pub fn is_pitch(text: &str) -> bool {
    hertz(text).is_ok()
}

fn named(text: &str) -> Option<f32> {
    let letter = text.chars().next()?;
    let half_steps = match letter {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let octave = text[1..].trim_start_matches(['#', 'b']);
    let marks = &text[1..text.len() - octave.len()];
    let (sharps, flats) = (marks.matches('#').count(), marks.matches('b').count());
    if sharps > 2 || flats > 2 || sharps.min(flats) > 0 {
        return None;
    }
    let octave = octave.parse::<i8>().ok()?;
    let half_steps = half_steps + sharps as i32 - flats as i32;
    // Cb4 is the B of the octave below.
    let octave = i32::from(octave) + half_steps.div_euclid(12) - MIDDLE;
    // A whole power of two is exact everywhere.
    let doubled = 2.0_f64.powi(octave.abs());
    let ratio = if octave < 0 { 1.0 / doubled } else { doubled };
    Some((OCTAVE[half_steps.rem_euclid(12) as usize] * ratio) as f32)
}

#[cfg(test)]
mod tests {
    use super::hertz;

    #[test]
    fn names_are_in_tune() {
        for (name, expected) in
            [("A4", 440.0), ("A3", 220.0), ("C4", 261.625_58), ("C8", 4_186.009_3), ("A0", 27.5)]
        {
            assert_eq!(hertz(name), Ok(expected), "{name}");
        }
    }

    #[test]
    fn one_pitch_can_have_two_names() {
        for (one, other) in [("C#4", "Db4"), ("B3", "Cb4"), ("C5", "B#4"), ("D4", "C##4")] {
            assert_eq!(hertz(one), hertz(other), "{one} {other}");
        }
    }

    #[test]
    fn hertz_are_taken_as_they_are() {
        assert_eq!(hertz("432.5"), Ok(432.5));
    }

    #[test]
    fn anything_else_is_refused() {
        for text in ["", "H4", "C", "4", "c4", "C#b4", "C###4", "C99", "é4", "Cé", "NaN", "inf"] {
            assert!(hertz(text).is_err(), "{text}");
        }
    }
}
