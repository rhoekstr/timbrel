//! The key and the scale that the drone, the chimes and the strings share, so that no two of them
//! clash.

use crate::math::exp2;

/// The notes of each scale, in half steps above its first. A half step is the distance from
/// one piano key to the very next. All have five notes, which leaves out most of the clashes.
/// Only hirajoshi keeps notes half a step apart, and they give it its bite.
const SCALES: [[f32; 5]; 4] = [
    // Five notes of major, five of minor, and hirajoshi from Japan.
    [0.0, 2.0, 4.0, 7.0, 9.0],
    [0.0, 3.0, 5.0, 7.0, 10.0],
    [0.0, 2.0, 3.0, 7.0, 8.0],
    // Slendro from Java, which falls between our half steps: the average of the gamelans that
    // Surjodiningrat and others measured. Rounded, it has the same notes as a major scale.
    [0.0, 2.31, 4.74, 7.17, 9.55],
];

pub(crate) const LAST_SCALE: f32 = (SCALES.len() - 1) as f32;

/// How many notes a scale has before it starts again an octave higher.
pub(crate) const SCALE_NOTES: usize = SCALES[0].len();

const OCTAVE: f32 = 12.0;

#[derive(Clone, Copy)]
pub(crate) struct Harmony {
    /// In half steps above C, from 0 to 11.
    pub(crate) key: f32,
    /// Which of [`SCALES`]. Anything between two is rounded.
    pub(crate) scale: f32,
}

impl Harmony {
    /// How far a note of the scale is above the key, in half steps. Note 0 is the key itself,
    /// and note 5 is an octave above it.
    pub(crate) fn half_steps(self, note: usize) -> f32 {
        let scale = SCALES[(self.scale + 0.5) as usize];
        scale[note % SCALE_NOTES] + OCTAVE * (note / SCALE_NOTES) as f32
    }

    /// The pitch of a note of the scale, for a sound whose note 0 is at `hertz` in the key of
    /// C. The keys above F# are the ones below C, so that no key is far from any other.
    pub(crate) fn hertz(self, hertz: f32, note: usize) -> f32 {
        let key = if self.key > 6.0 { self.key - OCTAVE } else { self.key };
        hertz * exp2((key + self.half_steps(note)) * (1.0 / OCTAVE))
    }

    /// Whether a note belongs to the chord that is built on `root`: the root itself, a third
    /// above it, or a fifth.
    pub(crate) fn is_in_chord(self, note: usize, root: usize) -> bool {
        /// Slendro has no exact thirds, and this counts its nearest.
        const NEAR: f32 = 0.8;
        // Raised by octaves, so that the note is never below the root.
        let above =
            self.half_steps(note + SCALE_NOTES * (root / SCALE_NOTES + 1)) - self.half_steps(root);
        let within_octave = above - OCTAVE * ((above / OCTAVE) as u32) as f32;
        [0.0, 3.0, 4.0, 7.0, OCTAVE].iter().any(|step| (within_octave - step).abs() < NEAR)
    }

    /// A note near this one from the chord that is built on `root`: `pick` is 0 for the nearest,
    /// 1 for the next, and so on. It is the note itself if there are not that many.
    pub(crate) fn neighbor(self, note: usize, root: usize, pick: f32) -> usize {
        /// How far away, in notes of the scale, a new one can be.
        const REACH: usize = 4;
        // Nearest first.
        let nearby = (1..=REACH).flat_map(|away| [note.checked_sub(away), Some(note + away)]);
        let mut fitting = nearby.flatten().filter(|&other| self.is_in_chord(other, root));
        fitting.nth(pick as usize).unwrap_or(note)
    }
}

#[cfg(test)]
mod tests {
    use super::Harmony;

    #[test]
    fn a_major_chord_is_its_root_third_and_fifth() {
        let major = Harmony { key: 0.0, scale: 0.0 };
        let chord =
            |root| -> [bool; 10] { core::array::from_fn(|note| major.is_in_chord(note, root)) };
        // C, E and G, of C, D, E, G and A.
        assert_eq!(chord(0), [true, false, true, true, false, true, false, true, true, false]);
        // A minor: A, C and E.
        assert_eq!(chord(4), [true, false, true, false, true, true, false, true, false, true]);
    }
}
