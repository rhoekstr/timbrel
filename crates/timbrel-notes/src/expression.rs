//! What a player does that no one writes down: leaning into a phrase, slowing at the end, and
//! never being quite on the beat.
//!
//! What is written comes first. Apart from the slowing at the end, a whole phrase keeps the length
//! and the average loudness of the song file.

use crate::song::Part;

/// In beats. A pause sooner than this does not end a phrase.
const SHORTEST_PHRASE: f64 = 4.0;

/// How many beats before the last note a song starts to slow down.
const SLOWING: f64 = 4.0;

/// How many wanderings add up. The slowest is new every 32 notes.
const WANDERINGS: u32 = 6;

/// Notes closer than this, in beats, belong together. Thirds of a beat do not add up exactly.
const TOGETHER: f64 = 1e-6;

/// Where the phrases of a part begin, and where the last one ends.
pub(crate) struct Phrases(Vec<f64>);

impl Phrases {
    /// Those that are marked, in beats. If none is, a phrase ends after a rest, or after a note
    /// that is long for its place.
    pub fn of(part: &Part) -> Self {
        let is_marked = part.notes.iter().any(|note| note.phrase);
        let mut bounds = vec![0.0];
        let (mut last, mut before) = (0.0, 0.0);
        let mut part_end = 0.0_f64;
        for (start, end, note) in part.timed() {
            let is_long = note.beats >= 2.0 && note.beats >= 2.0 * before;
            let bound = if is_marked {
                (note.phrase && start > last).then_some(start)
            } else {
                ((note.is_rest() || is_long) && end >= last + SHORTEST_PHRASE).then_some(end)
            };
            if let Some(bound) = bound {
                bounds.push(bound);
                last = bound;
            }
            before = note.beats;
            part_end = part_end.max(end);
        }
        if part_end > last {
            bounds.push(part_end);
        }
        Self(bounds)
    }

    /// The same ones, counted in something else.
    pub fn map(self, count: impl Fn(f64) -> f64) -> Self {
        Self(self.0.into_iter().map(count).collect())
    }

    /// How late a moment comes, or early if it is less than 0. A phrase starts slowly, moves on in
    /// the middle, and slows down again: 6% at its ends, and 3% the other way between them. It
    /// ends on time.
    pub fn lag(&self, moment: f64) -> f64 {
        self.place(moment)
            .map_or(0.0, |(_, place, length)| 0.015 * length * (place * place * place - place))
    }

    /// How much harder each note is played than its mark says, given where they start. The middle
    /// of a phrase is louder than its ends, and the average of its notes is 0.
    pub fn leans(&self, starts: &[f64]) -> Vec<f64> {
        let leans: Vec<_> = starts
            .iter()
            .map(|&start| match self.place(start) {
                Some((phrase, place, _)) => (phrase, -0.12 * place * place),
                None => (self.0.len(), 0.0),
            })
            .collect();
        let mut sums = vec![(0.0, 0.0); self.0.len() + 1];
        for &(phrase, lean) in &leans {
            sums[phrase] = (sums[phrase].0 + lean, sums[phrase].1 + 1.0);
        }
        leans.into_iter().map(|(phrase, lean)| lean - sums[phrase].0 / sums[phrase].1).collect()
    }

    /// Which phrase a moment is in, counted from 1, where in it, from -1 to 1, and how long that
    /// phrase is.
    fn place(&self, moment: f64) -> Option<(usize, f64, f64)> {
        let next = self.0.partition_point(|&bound| bound <= moment);
        let (&from, &to) = (self.0.get(next.checked_sub(1)?)?, self.0.get(next)?);
        Some((next, 2.0 * (moment - from) / (to - from) - 1.0, to - from))
    }
}

/// How far a player strays from what is written. Slow wanderings and quick ones add up, so a late
/// note is mostly followed by late ones. Notes that start together stray together.
pub(crate) struct Wandering {
    /// The beats at which something starts.
    starts: Vec<f64>,
}

impl Wandering {
    pub fn of(part: &Part) -> Self {
        let mut starts: Vec<_> = part.timed().map(|(start, ..)| start).collect();
        starts.sort_by(f64::total_cmp);
        starts.dedup_by(|next, last| *next - *last < TOGETHER);
        Self { starts }
    }

    /// How far, from -1 to 1, at the first start from this beat on. So a note that ends where the
    /// next one starts strays with it. `stream` tells apart everything that wanders.
    pub fn at(&self, stream: u64, beat: f64) -> f64 {
        wander(stream, self.starts.partition_point(|&start| start < beat - TOGETHER) as u64)
    }
}

/// How many beats late a beat comes because the song slows down towards its last note, which takes
/// half as long again.
pub(crate) fn slowed(beat: f64, last_note: f64) -> f64 {
    let place = (beat - (last_note - SLOWING)) / SLOWING;
    let most = 0.5;
    if place <= 0.0 {
        0.0
    } else if place < 1.0 {
        most * SLOWING * place * place * place / 3.0
    } else {
        most * SLOWING * (place - 1.0 + 1.0 / 3.0)
    }
}

/// The sum of all wanderings at the start with this number, from -1 to 1.
fn wander(stream: u64, note: u64) -> f64 {
    let one = |slowness: u32| {
        let seed = stream << 40 ^ u64::from(slowness) << 32 ^ note >> slowness;
        // An `f64` holds 53 bits exactly.
        (mix(seed) >> 11) as f64 / (1_u64 << 52) as f64 - 1.0
    };
    (0..WANDERINGS).map(one).sum::<f64>() / f64::from(WANDERINGS)
}

/// Turns numbers that are close together into ones that have nothing in common: SplitMix64, by
/// Guy Steele, Doug Lea and Christine Flood.
fn mix(seed: u64) -> u64 {
    let mut bits = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    bits = (bits ^ bits >> 30).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    bits = (bits ^ bits >> 27).wrapping_mul(0x94D0_49BB_1331_11EB);
    bits ^ bits >> 31
}

#[cfg(test)]
mod tests {
    use super::*;

    fn phrases(notes: &str) -> Vec<f64> {
        let part = format!(r#"{{ "sound": "piano", "notes": [{notes}] }}"#);
        Phrases::of(&serde_json::from_str(&part).unwrap()).0
    }

    #[test]
    fn phrases_are_found_or_marked() {
        let four = r#"{ "pitch": "C4" }, "#.repeat(4);
        let long = r#"{ "pitch": "C4", "beats": 2 }"#;
        assert_eq!(phrases(&format!("{four}{long}, {four}{long}")), [0.0, 6.0, 12.0]);
        assert_eq!(phrases(&format!("{four}{{}}, {four}{long}")), [0.0, 5.0, 11.0]);
        assert_eq!(phrases(&format!("{long}, {four}{long}")), [0.0, 8.0], "too soon for one");
        let marked = r#"{ "pitch": "C4", "phrase": true }"#;
        assert_eq!(phrases(&format!("{marked}, {long}, {marked}, {four}{long}")), [0.0, 3.0, 10.0]);
        assert_eq!(phrases(""), [0.0]);
    }

    #[test]
    fn a_phrase_keeps_its_length_and_its_loudness() {
        let phrases = Phrases(vec![0.0, 8.0, 20.0]);
        for bound in [0.0, 8.0, 20.0, 30.0] {
            assert_eq!(phrases.lag(bound), 0.0);
        }
        assert!(phrases.lag(2.0) > 0.04 && phrases.lag(6.0) < -0.04);
        for starts in [&[0.0, 1.0, 2.0, 3.0, 6.0, 9.0][..], &[4.0], &[0.0, 30.0]] {
            let leans = phrases.leans(starts);
            let first = starts.iter().zip(&leans).filter(|(start, _)| **start < 8.0);
            assert!(first.map(|(_, lean)| lean).sum::<f64>().abs() < 1e-12, "{leans:?}");
        }
        let leans = phrases.leans(&[0.0, 4.0, 7.0]);
        assert!(leans[1] > leans[2] && leans[2] > leans[0], "{leans:?}");
    }

    #[test]
    fn time_never_runs_backwards() {
        let phrases = Phrases(vec![0.0, 8.0, 100.0]);
        let played = |step: i32| {
            let beat = f64::from(step) / 100.0;
            beat + 2.0 * (phrases.lag(beat) + slowed(beat, 96.0))
        };
        assert!((0..10_000).all(|step| played(step + 1) > played(step)));
    }

    #[test]
    fn notes_that_meet_stray_together() {
        let part = r#"{ "sound": "piano", "notes": [
            { "beats": 0.67 }, { "beats": 0.33 }, {}, { "at": 0, "beats": 0.99999999 }, {}] }"#;
        let wandering = Wandering::of(&serde_json::from_str(part).unwrap());
        assert_eq!(wandering.starts.len(), 3, "{:?}", wandering.starts);
        assert_eq!(wandering.at(0, 1.0), wandering.at(0, 0.99999999));
        assert_ne!(wandering.at(0, 0.0), wandering.at(0, 0.67));
    }

    #[test]
    fn it_wanders_slowly_and_not_far() {
        let strayed: Vec<_> = (0..10_000).map(|note| wander(3, note)).collect();
        let mean = |values: &mut dyn Iterator<Item = f64>| values.sum::<f64>() / 10_000.0;
        let spread = mean(&mut strayed.iter().map(|value| value * value));
        let step = mean(&mut strayed.windows(2).map(|pair| (pair[1] - pair[0]).powi(2)));
        assert!((0.15..0.3).contains(&spread.sqrt()), "{spread}");
        // It would be twice as much if each note had nothing to do with the one before.
        assert!(step < 0.8 * spread, "{step} {spread}");
        assert!(mean(&mut strayed.iter().copied()).abs() < 0.03);
    }
}
