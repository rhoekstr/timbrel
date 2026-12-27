//! Plucked strings that play a short tune over and over, exactly or a little differently each
//! time.
//!
//! A tune is 16 steps on a steady beat. Everything about a note comes from the seed and from
//! which step it is, never from what came before. So with nothing left to chance, each time
//! round has the same samples as the last, bit for bit.

use crate::SAMPLE_RATE;
use crate::filter::{HIGHEST_HERTZ, Quad, Touch};
use crate::harmony::{Harmony, MIDDLE_C_HERTZ};
use crate::layer::is_update_due;
use crate::math::{QUARTER_TURN, ease, exp2, share_between_ears, sine};
use crate::random::Random;

/// How many steps a tune has. Two make a beat.
const STEPS: usize = 16;
const STEPS_PER_CHORD: usize = 4;

/// A step with no note.
const REST: usize = usize::MAX;

struct Tune {
    /// Notes of the scale, counted from the key: 5 is an octave above it.
    melody: [usize; STEPS],
    /// The note that each chord is built on.
    roots: [usize; STEPS / STEPS_PER_CHORD],
}

const TUNES: [Tune; 4] = [
    // A slow one for a porch.
    Tune {
        melody: [2, REST, 3, 5, 4, REST, 3, 2, 3, REST, 1, 3, 2, 1, 0, REST],
        roots: [0, 4, 3, 0],
    },
    // One that rolls like water under a boat.
    Tune { melody: [0, 2, 3, 5, 7, 5, 3, 2, 4, 5, 7, 5, 3, 6, 3, 1], roots: [0, 0, 4, 3] },
    // A few notes, far apart.
    Tune {
        melody: [5, REST, REST, 7, 6, REST, 5, REST, 3, REST, REST, 4, 5, REST, REST, REST],
        roots: [0, 3, 4, 0],
    },
    // A quick one to walk to.
    Tune { melody: [5, 5, 3, 4, 5, REST, 7, 6, 5, 4, 3, 1, 2, 3, 0, REST], roots: [0, 0, 3, 0] },
];

pub(crate) const LAST_TUNE: f32 = (TUNES.len() - 1) as f32;

/// How far a note can land from its beat, in frames: 30 milliseconds. People hear more than
/// that as a mistake.
const FARTHEST: f32 = 0.03 * SAMPLE_RATE as f32;

/// Every note waits this long after its beat, so that one can be early. A string that still
/// rings fades out in the meantime, in 10 milliseconds at least.
const WAIT: f32 = FARTHEST + 0.01 * SAMPLE_RATE as f32;

/// How many layers of chance the timing has. Each one changes half as often as the one before.
const TIMING_LAYERS: usize = 6;

/// How many strings take turns at the melody, and how many at the bass. Both go evenly into a
/// tune, so each note finds the same string every time round.
const MELODY_STRINGS: usize = 8;
const BASS_STRINGS: usize = 2;

pub(crate) struct Strings {
    // Each note takes these up as it is plucked.
    pub(crate) tune: f32,
    /// In beats a minute.
    pub(crate) tempo: f32,
    pub(crate) melody: f32,
    pub(crate) touch: f32,
    pub(crate) timing: f32,
    pub(crate) harmony: Harmony,

    seed: u64,
    /// The next step, counted from the start of the sound.
    step: u64,
    frames_to_step: u32,
    strings: [PluckedString; MELODY_STRINGS + BASS_STRINGS],
}

/// What a random number is for. Each use gets numbers of its own.
#[derive(Clone, Copy)]
enum Chance {
    Swap,
    Pick,
    Force,
    Color,
    /// And the numbers after it, one for each of [`TIMING_LAYERS`].
    Timing,
}

impl Strings {
    pub(crate) fn new(
        [tune, tempo, melody, touch, timing]: [f32; 5],
        harmony: Harmony,
        random: &Random,
    ) -> Self {
        Self {
            tune,
            tempo,
            melody,
            touch,
            timing,
            harmony,
            seed: random.seed(),
            step: 0,
            // The layer is most of the way through its fade-in by then.
            frames_to_step: SAMPLE_RATE,
            strings: Default::default(),
        }
    }

    /// The next left and right sample.
    pub(crate) fn next(&mut self) -> (f32, f32) {
        if self.frames_to_step == 0 {
            self.play_step();
        }
        self.frames_to_step -= 1;

        let (mut left, mut right) = (0.0, 0.0);
        for string in &mut self.strings {
            let sample = string.next();
            left += sample * string.left;
            right += sample * string.right;
        }
        (left, right)
    }

    fn play_step(&mut self) {
        let step = (self.step % STEPS as u64) as usize;
        let tune = &TUNES[(self.tune + 0.5) as usize];
        let chord = step / STEPS_PER_CHORD;
        let root = tune.roots[chord];

        let wait = (WAIT + self.timing * self.lateness()) as u32;
        // The beat is a little stronger than what comes between, as people play it.
        let (accent, _) = emphasis(step);
        let force = accent * exp2(0.9 * self.touch * self.chance(Chance::Force));
        let color = self.touch * self.chance(Chance::Color);

        if tune.melody[step] != REST {
            let note = self.vary(tune.melody[step], root, step);
            let hertz = self.harmony.hertz(MIDDLE_C_HERTZ, note);
            // Low notes to the left and high ones to the right, as at a piano.
            let place = 0.35 + 0.03 * note as f32;
            self.strings[step % MELODY_STRINGS]
                .pluck_in(wait, Pluck { hertz, force, color, place });
        }
        if step.is_multiple_of(STEPS_PER_CHORD) {
            let hertz = self.harmony.hertz(0.5 * MIDDLE_C_HERTZ, root);
            let bass = &mut self.strings[MELODY_STRINGS + chord % BASS_STRINGS];
            bass.pluck_in(wait, Pluck { hertz, force: 0.9 * force, color, place: 0.4 });
        }

        self.frames_to_step = self.step_frames(step);
        self.step += 1;
    }

    /// How long a step is. The whole tune is a whole number of frames, so that each time round
    /// is as long as the last, and a night of them is within a second of a metronome.
    fn step_frames(&self, step: usize) -> u32 {
        let tune_frames = (STEPS as f32 * 30.0 * SAMPLE_RATE as f32 / self.tempo + 0.5) as u32;
        // Counted from the start of the tune, so that the rounding does not add up.
        let starts_at = |step| step as u32 * tune_frames / STEPS as u32;
        starts_at(step + 1) - starts_at(step)
    }

    /// From -1 to 1, and always the same for this step and this use.
    fn chance(&self, chance: Chance) -> f32 {
        Random::for_part(self.seed, [self.step, chance as u64]).next_pair().0
    }

    /// How late this step is with the timing all the way up, in frames, or how early if it is
    /// below 0.
    ///
    /// People who drift late stay late for a while. So part of this is new at every step, part
    /// at every second one, part at every fourth, and so on. The beat itself never moves.
    fn lateness(&self) -> f32 {
        let sum: f32 = (0..TIMING_LAYERS as u64)
            .map(|layer| {
                let part = [self.step >> layer, Chance::Timing as u64 + layer];
                Random::for_part(self.seed, part).next_pair().0
            })
            .sum();
        sum * (FARTHEST / TIMING_LAYERS as f32)
    }

    /// The note itself, or one near it from the same chord.
    fn vary(&self, note: usize, root: usize, step: usize) -> usize {
        /// How far away, in notes of the scale, a new one can be.
        const REACH: usize = 4;
        /// How often the tune is played as it was written, so that people remember it.
        const TIMES_ROUND: u64 = 4;
        if (self.step / STEPS as u64).is_multiple_of(TIMES_ROUND) {
            return note;
        }
        // The strong notes carry the tune, so they stay the longest.
        let (_, looseness) = emphasis(step);
        if 0.5 + 0.5 * self.chance(Chance::Swap) >= self.melody * looseness {
            return note;
        }
        // Nearest first.
        let nearby = (1..=REACH).flat_map(|away| [note.checked_sub(away), Some(note + away)]);
        let fitting = nearby.flatten().filter(|&other| self.harmony.is_in_chord(other, root));
        // Just under 3, so that it is never a fourth.
        let pick = (0.5 + 0.5 * self.chance(Chance::Pick)) * 2.99;
        fitting.take(3).nth(pick as usize).unwrap_or(note)
    }
}

/// How strong a step is, and how readily its note is swapped for another: first the beats that
/// people tap a foot to, then the beats between those, then what falls between beats.
fn emphasis(step: usize) -> (f32, f32) {
    match step % 4 {
        0 => (1.0, 0.3),
        2 => (0.8, 0.6),
        _ => (0.65, 0.9),
    }
}

/// How one note is plucked.
#[derive(Clone, Copy, Default)]
struct Pluck {
    hertz: f32,
    force: f32,
    /// From -1, soft and round, to 1, hard and bright. 0 is the usual touch.
    color: f32,
    /// From 0, on the left, to 1, on the right.
    place: f32,
}

/// How many pitches a string rings at.
const OVERTONES: usize = 12;
/// The lowest two again, a hair apart, so that the string beats slowly as it fades.
const TWINS: usize = 2;
/// The knock of the wooden body, in hertz, and how loud it is beside the string.
const BODY: [(f32, f32); 2] = [(108.0, 0.1), (212.0, 0.07)];
/// Together these fill whole groups of four.
const QUADS: usize = (OVERTONES + TWINS + BODY.len()) / 4;

#[derive(Default)]
struct PluckedString {
    left: f32,
    right: f32,
    /// What it will play when the wait is over, and how long that wait is in all.
    coming: Pluck,
    frames_to_pluck: u32,
    wait: u32,
    finger: Touch,
    /// Until it can no longer be heard.
    frames_left: u32,
    frames_to_update: u32,
    rings: [Quad; QUADS],
}

impl PluckedString {
    /// Fades out what still rings, and plucks the string again in `wait` frames.
    fn pluck_in(&mut self, wait: u32, coming: Pluck) {
        (self.coming, self.wait, self.frames_to_pluck) = (coming, wait, wait);
    }

    fn pluck(&mut self) {
        let Pluck { hertz, force, color, place } = self.coming;
        (self.left, self.right) = share_between_ears(place);
        self.finger = Touch::lasting(0.001_2 * exp2(-1.2 * color));

        // High strings are shorter, and fade sooner.
        let ring_seconds = 2.6 * exp2(-0.0022 * hertz);
        let loudness = 0.2 * force;
        // Where along the string the finger is. An overtone that rests there stays silent.
        let along = 0.21 - 0.05 * color;
        let string = (1..=OVERTONES).map(|number| {
            let number = number as f32;
            // A stiff string's overtones are a little sharp.
            let hertz = hertz * number * (1.0 + 0.000_05 * number * number);
            let turn = (2.0 * QUARTER_TURN as f32 * number * along) as u32;
            let gain = sine(turn) / number * exp2(-hertz / (3_200.0 * exp2(color)));
            let over = number - 1.0;
            (hertz, gain, ring_seconds / (1.0 + 0.3 * over + 0.05 * over * over))
        });
        let twins = string
            .clone()
            .take(TWINS)
            .map(|(hertz, gain, ring_seconds)| (hertz + 0.35, 0.3 * gain, 1.4 * ring_seconds));
        let body = BODY.iter().map(|&(hertz, gain)| (hertz, gain, 0.05));
        for (index, (hertz, gain, seconds)) in string.chain(twins).chain(body).enumerate() {
            let force = if hertz < HIGHEST_HERTZ { loudness * gain } else { 0.0 };
            self.rings[index / 4].tune(index % 4, hertz.min(HIGHEST_HERTZ), seconds, force);
        }
        // By then a five-thousandth of its longest ring is left.
        self.frames_left = (12.0 * ring_seconds * SAMPLE_RATE as f32) as u32;
        self.frames_to_update = 0;
    }

    fn next(&mut self) -> f32 {
        let mut fade = 1.0;
        if self.frames_to_pluck > 0 {
            self.frames_to_pluck -= 1;
            if self.frames_to_pluck == 0 {
                self.pluck();
            } else {
                fade = ease(self.frames_to_pluck as f32 / self.wait as f32);
            }
        }
        let push = self.finger.next();
        if self.frames_left == 0 {
            return 0.0;
        }
        self.frames_left -= 1;
        if is_update_due(&mut self.frames_to_update) {
            self.rings.iter_mut().for_each(Quad::settle);
        }
        let sums = Quad::next_of_all(&mut self.rings, push);
        sums.iter().sum::<f32>() * fade
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use std::vec::Vec;

    use super::{FARTHEST, STEPS, Strings, TUNES};
    use crate::SAMPLE_RATE;
    use crate::harmony::{Harmony, LAST_SCALE, SCALE_NOTES};
    use crate::random::Random;

    fn strings(tempo: f32, seed: u64) -> Strings {
        let harmony = Harmony { key: 0.0, scale: 0.0 };
        Strings::new([0.0, tempo, 1.0, 1.0, 1.0], harmony, &Random::new(seed))
    }

    /// How late each note of eight hours at 120 beats a minute is.
    fn lateness(seed: u64) -> Vec<f32> {
        let mut strings = strings(120.0, seed);
        let mut late = Vec::new();
        for step in 0..115_200 {
            strings.step = step;
            late.push(strings.lateness());
        }
        late
    }

    #[test]
    fn most_notes_land_within_10_milliseconds_and_none_past_30() {
        const TEN: f32 = 0.01 * SAMPLE_RATE as f32;
        for seed in 0..5 {
            let late = lateness(seed);
            assert!(late.iter().all(|late| late.abs() <= FARTHEST));
            let near = late.iter().filter(|late| late.abs() < TEN).count();
            assert!(near * 10 > late.len() * 7, "{near}");
            // The last hour is as close to its beats as the first.
            for hour in late.chunks(14_400) {
                let average = hour.iter().sum::<f32>() / hour.len() as f32;
                assert!(average.abs() < 0.1 * TEN, "{average}");
            }
        }
    }

    /// People who are late stay late for a while.
    #[test]
    fn a_late_note_is_mostly_followed_by_late_ones() {
        let late = lateness(7);
        let power: f32 = late.iter().map(|late| late * late).sum();
        let likeness = |apart: usize| {
            late.iter().zip(&late[apart..]).map(|(one, other)| one * other).sum::<f32>() / power
        };
        let [next, fourth, sixteenth, far] = [1, 4, 16, 200].map(likeness);
        assert!(0.6 < next && next < 0.75, "{next}");
        assert!(0.3 < fourth && fourth < next, "{fourth}");
        assert!(0.05 < sixteenth && sixteenth < fourth, "{sixteenth}");
        assert!(far.abs() < 0.05, "{far}");
    }

    #[test]
    fn the_beat_keeps_time_for_an_hour() {
        for tempo in [40.0, 97.3, 120.0, 173.0, 200.0] {
            let strings = strings(tempo, 7);
            let round: u32 = (0..STEPS).map(|step| strings.step_frames(step)).sum();
            let seconds_a_round = f64::from(round) / f64::from(SAMPLE_RATE);
            let off = 3_600.0 * (seconds_a_round * f64::from(tempo) / 480.0 - 1.0);
            assert!(off.abs() < 0.025, "{tempo}: {off} seconds");
        }
    }

    #[test]
    fn every_chord_of_every_tune_has_notes_to_choose_from() {
        for scale in 0..=LAST_SCALE as usize {
            let harmony = Harmony { key: 0.0, scale: scale as f32 };
            for root in TUNES.iter().flat_map(|tune| tune.roots) {
                assert!(root < SCALE_NOTES, "or the bass would not be low");
                let fitting = (0..SCALE_NOTES).filter(|&note| harmony.is_in_chord(note, root));
                assert!(fitting.count() >= 2, "scale {scale}, root {root}");
            }
        }
    }
}
