//! A drone: a root, its fifths and its octaves, held for as long as you like.
//!
//! Each note is two tones that are never quite in tune, one nearer each ear, so that they beat
//! against each other slowly, even when nothing else moves. With more movement the notes also
//! swell and fade by themselves, so the chord is always the same and never quite still.

use core::array::from_fn;

use crate::SAMPLE_RATE;
use crate::drift::Drift;
use crate::glide::Glide;
use crate::harmony::MIDDLE_C_HERTZ;
use crate::layer::{UPDATE_FRAMES, UPDATES_PER_SECOND, is_update_due};
use crate::math::{TURN, ease, exp2, sine};
use crate::random::Random;

/// Each note's pitch beside the root's, and how loud it is.
const NOTES: [(f32, f32); 6] =
    [(1.0, 1.0), (1.5, 0.55), (2.0, 0.8), (3.0, 0.45), (4.0, 0.35), (6.0, 0.16)];

/// How loud the two tones of a note are. If they were equal, a note would vanish each time they
/// cancel, for anyone who hears both through one speaker.
const SHARES: [f32; 2] = [1.15, 0.7];

/// How many tones make up the color of one note: its own pitch, twice that, and so on.
const OVERTONES: usize = 5;

/// The C two octaves below middle C.
const LOWEST_HERTZ: f32 = 0.25 * MIDDLE_C_HERTZ;

pub(crate) struct Drone {
    /// In half steps above C.
    pub(crate) key: f32,
    pub(crate) warmth: Glide,
    pub(crate) movement: Glide,
    notes: [Note; NOTES.len()],
    /// The color opens and closes over half a minute or so.
    breath: Drift,
    overtones: [Glide; OVERTONES],
    /// How much of its tone each ear lends the other.
    shared: Glide,
    frames_to_update: u32,
}

struct Note {
    /// One for each ear. The full range of `u32` is one turn.
    phases: [u32; 2],
    steps: [u32; 2],
    /// How many hertz apart the two are when nothing moves. If this were the same for every
    /// note, the whole chord would pulse as one.
    spread: f32,
    /// How far each strays from there.
    detune: [Drift; 2],
    swell: Drift,
    /// The key that it sounds in, which lags behind the drone's.
    key: f32,
    /// From 0, silent while it changes key, to 1.
    presence: f32,
    /// How far that moves in one update.
    presence_step: f32,
    gain: Glide,
}

impl Drone {
    pub(crate) fn new(key: f32, warmth: f32, movement: f32, mut random: Random) -> Self {
        Self {
            key,
            warmth: Glide::at(warmth),
            movement: Glide::at(movement),
            notes: from_fn(|_| Note::new(key, &mut random)),
            breath: Drift::new(random.split(), 16.0),
            // The layer fades in, so nobody hears where these start.
            overtones: from_fn(|_| Glide::at(0.0)),
            shared: Glide::at(0.0),
            frames_to_update: 0,
        }
    }

    /// The next left and right sample.
    pub(crate) fn next(&mut self) -> (f32, f32) {
        if is_update_due(&mut self.frames_to_update) {
            self.update();
        }

        let overtones = self.overtones.each_mut().map(Glide::next);
        let mut heard = [0.0; 2];
        for (index, note) in self.notes.iter_mut().enumerate() {
            let gain = note.gain.next();
            for (ear, sample) in heard.iter_mut().enumerate() {
                // Every other note leans the other way, so the whole chord leans neither.
                let share = SHARES[(index + ear) % 2];
                *sample += gain * share * note.next(ear, &overtones);
            }
        }
        // The beats come from hearing the other ear's tone too.
        let shared = self.shared.next();
        (heard[0] + shared * heard[1], heard[1] + shared * heard[0])
    }

    fn update(&mut self) {
        let movement = self.movement.next();

        self.shared.go_to(0.2 + 0.3 * movement, UPDATE_FRAMES);
        // How loud each overtone is beside the one before. In a warm drone they die out fast.
        let breath = 0.12 * movement * self.breath.next();
        let share = 0.62 - 0.5 * self.warmth.next() + breath;
        let mut gain = 0.1;
        for overtone in &mut self.overtones {
            overtone.go_to(gain, UPDATE_FRAMES);
            gain *= share.max(0.0);
        }

        for (note, (ratio, loudness)) in self.notes.iter_mut().zip(NOTES) {
            note.update(self.key, ratio, loudness, movement);
        }
    }
}

impl Note {
    fn new(key: f32, random: &mut Random) -> Self {
        let spread = random.between(0.02, 0.14);
        let seconds_to_fade = random.between(0.4, 2.5);
        let mut drift = |seconds| Drift::new(random.split(), seconds);
        Self {
            phases: [0; 2],
            steps: [0; 2],
            spread,
            detune: [drift(9.0), drift(11.0)],
            swell: drift(12.0),
            key,
            presence: 1.0,
            presence_step: 1.0 / (seconds_to_fade * UPDATES_PER_SECOND as f32),
            gain: Glide::at(0.0),
        }
    }

    fn update(&mut self, key: f32, ratio: f32, loudness: f32, movement: f32) {
        // Sliding to a new key would sound like a siren. Each note fades out, moves while it
        // is silent, and fades back in, at its own pace, so that the chord never stops.
        if self.key == key {
            self.presence = (self.presence + self.presence_step).min(1.0);
        } else {
            self.presence = (self.presence - self.presence_step).max(0.0);
            if self.presence == 0.0 {
                self.key = key;
            }
        }
        let hertz = LOWEST_HERTZ * exp2(self.key * (1.0 / 12.0)) * ratio;

        let detune = self.detune.each_mut().map(Drift::next);
        for (ear, side) in [(0, -0.5), (1, 0.5)] {
            let hertz = hertz + self.spread * side + 0.4 * movement * detune[ear];
            self.steps[ear] = (hertz * (TURN / SAMPLE_RATE as f32)) as u32;
        }
        // A note can fade to a tenth, and never all the way out.
        let swell = 1.0 - 0.45 * movement * (1.0 - self.swell.next());
        self.gain.go_to(loudness * swell * ease(self.presence), UPDATE_FRAMES);
    }

    fn next(&mut self, ear: usize, overtones: &[f32; OVERTONES]) -> f32 {
        self.phases[ear] = self.phases[ear].wrapping_add(self.steps[ear]);
        let mut phase = 0_u32;
        overtones.iter().fold(0.0, |sum, gain| {
            phase = phase.wrapping_add(self.phases[ear]);
            sum + gain * sine(phase)
        })
    }
}
