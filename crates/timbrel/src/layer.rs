//! One playing sound, its level and its place.

use core::mem::replace;

use crate::command::{Change, Note, Placing, Settings};
use crate::glide::Glide;
use crate::harmony::Harmony;
use crate::math::share_between_ears;
use crate::place::Place;
use crate::player::Player;
use crate::program::Program;
use crate::random::Random;
use crate::signals::Signals;
use crate::{BLOCK_FRAMES, MAX_SETTINGS, SAMPLE_RATE};

/// How long a layer takes to fade in or out.
const FADE_FRAMES: u32 = SAMPLE_RATE * 3 / 2;

/// The same for one that waits for notes: 5 milliseconds. A note that comes with the start would
/// otherwise be faded in too.
const NOTES_FADE_FRAMES: u32 = SAMPLE_RATE / 200;

/// How long a change of any other setting takes.
pub(crate) const SETTING_FRAMES: u32 = SAMPLE_RATE / 4;

/// How long a change of level, or of the volume of the whole mix, takes.
pub(crate) const LEVEL_FRAMES: u32 = SAMPLE_RATE / 20;

/// In seconds.
pub(crate) const LONGEST_LOOP: f32 = 600.0;

/// How long the end of a loop takes to blend into its start, unless half the loop is shorter.
const BLEND_FRAMES: u32 = SAMPLE_RATE * 2;

/// How many frames pass between updates of the slow parts of a sound.
pub(crate) const UPDATE_FRAMES: u32 = 64;
pub(crate) const UPDATES_PER_SECOND: u32 = SAMPLE_RATE / UPDATE_FRAMES;

/// How long a change of a setting takes, for one that moves once an update.
pub(crate) const SETTING_UPDATES: u32 = SETTING_FRAMES / UPDATE_FRAMES;

/// How long a sound takes to fade in.
fn fade_in_frames(program: Program<'_>) -> u32 {
    if program.note.is_some() { NOTES_FADE_FRAMES } else { FADE_FRAMES }
}

/// Counts one frame down, and says whether this is one on which the slow parts move.
pub(crate) fn is_update_due(frames_to_update: &mut u32) -> bool {
    let is_due = *frames_to_update == 0;
    if is_due {
        *frames_to_update = UPDATE_FRAMES;
    }
    *frames_to_update -= 1;
    is_due
}

pub(crate) struct Layer {
    /// Where the sound that it plays is in the library.
    slot: usize,
    /// The latest settings of the sound, in the order of its file.
    settings: [f32; MAX_SETTINGS],
    harmony: Harmony,
    player: Player,
    repeat: Repeat,
    gain: Glide,
    place: Place,
    stopping: bool,
    made: Made,
}

/// Frames that are worked out already, before their level and place. A change of either cuts the
/// time up, and this way it does not cut the work.
struct Made {
    frames: [[f32; 2]; BLOCK_FRAMES],
    from: usize,
    to: usize,
}

/// What it takes to work out the next frames of a layer.
pub(crate) struct Stage<'a> {
    pub(crate) program: Program<'a>,
    /// Room to work in, which may hold anything.
    pub(crate) signals: &'a mut Signals,
}

/// How a sound loops.
///
/// Nothing is recorded. A sound grows from its seed, so starting it again from the same one
/// gives the same samples, and only the blend between two rounds needs both at once.
struct Repeat {
    /// Every round starts from a copy of this.
    random: Random,
    /// How long one round is, or 0 to never repeat.
    round_frames: u32,
    /// How long ago this round started.
    age: u32,
    /// The round before, while it fades out.
    before: Option<Player>,
    /// How long that fade lasts.
    blend_frames: u32,
}

impl Repeat {
    /// A round that has been cut short still finishes the blend that it began with.
    fn is_round_over(&self) -> bool {
        self.round_frames > 0 && self.age >= self.round_frames && self.before.is_none()
    }

    /// How long until the blend or the round ends.
    fn frames_to_change(&self) -> u32 {
        if self.before.is_some() {
            self.blend_frames - self.age
        } else if self.round_frames > 0 {
            self.round_frames - self.age
        } else {
            u32::MAX
        }
    }
}

impl Layer {
    pub(crate) fn start(
        program: Program<'_>,
        slot: usize,
        given: &Settings,
        level: f32,
        harmony: Harmony,
        random: Random,
    ) -> Self {
        let settings =
            core::array::from_fn(|index| given[index].unwrap_or(program.settings[index].usual));
        let mut layer = Self {
            slot,
            settings,
            harmony,
            player: Player::silent(),
            repeat: Repeat { random, round_frames: 0, age: 0, before: None, blend_frames: 0 },
            gain: Glide::at(0.0),
            place: Place::new(),
            stopping: false,
            made: Made { frames: [[0.0; 2]; BLOCK_FRAMES], from: 0, to: 0 },
        };
        layer.player.start(program, &settings, harmony, &layer.repeat.random);
        layer.gain.go_to(level, fade_in_frames(program));
        layer
    }

    pub(crate) fn slot(&self) -> usize {
        self.slot
    }

    /// Carries on, and moves to the settings that are given.
    pub(crate) fn resume(&mut self, program: Program<'_>, given: &Settings, level: f32) {
        for (index, value) in given.iter().enumerate() {
            if let Some(value) = value {
                self.set(program, Change::Own(index, *value));
            }
        }
        // One that was on its way out comes back as fast as a new one would.
        let frames = if self.stopping { fade_in_frames(program) } else { FADE_FRAMES };
        self.stopping = false;
        self.gain.go_to(level, frames);
    }

    pub(crate) fn set_harmony(&mut self, harmony: Harmony) {
        self.harmony = harmony;
    }

    pub(crate) fn set(&mut self, program: Program<'_>, change: Change) {
        let (glide, value) = match change {
            Change::Own(index, value) => {
                // The next round starts with this.
                self.settings[index] = value;
                self.player.set(program, index, value);
                // A round that is fading out must not hold on to the old value.
                if let Some(before) = &mut self.repeat.before {
                    before.set(program, index, value);
                }
                return;
            }
            Change::Placing(Placing::Loop, seconds) => return self.set_loop(seconds),
            Change::Placing(Placing::Distance, value) => (&mut self.place.distance, value),
            Change::Placing(Placing::Pan, value) => (&mut self.place.pan, value),
            Change::Placing(Placing::Echo, value) => (&mut self.place.echo, value),
        };
        glide.go_to(value, SETTING_UPDATES);
    }

    pub(crate) fn play_note(&mut self, program: Program<'_>, note: Note) {
        self.player.play_note(program, self.harmony, note);
    }

    pub(crate) fn set_level(&mut self, level: f32) {
        if !self.stopping {
            // A layer that is still fading in keeps its slow fade.
            self.gain.go_to(level, LEVEL_FRAMES.max(self.gain.steps_left()));
        }
    }

    pub(crate) fn stop(&mut self) {
        if !self.stopping {
            self.stopping = true;
            self.gain.go_to(0.0, FADE_FRAMES);
        }
    }

    /// Makes everything after this not a number, which no setting can do.
    #[cfg(test)]
    pub(crate) fn break_it(&mut self) {
        self.gain = Glide::at(f32::NAN);
    }

    pub(crate) fn has_ended(&self) -> bool {
        self.stopping && self.gain.steps_left() == 0
    }

    fn set_loop(&mut self, seconds: f32) {
        self.repeat.round_frames =
            if seconds < 1.0 { 0 } else { (seconds * SAMPLE_RATE as f32) as u32 };
    }

    /// Whether more has to be worked out for the next frames.
    pub(crate) fn is_out(&self) -> bool {
        self.made.from == self.made.to
    }

    /// Works out the next `count` frames, a block at most, when it is out of them. Nothing may
    /// change the sound before they are used up.
    pub(crate) fn make(&mut self, stage: &mut Stage<'_>, count: usize) {
        // Put aside while it is filled.
        let mut frames = self.made.frames;
        self.fill(stage, &mut frames[..count]);
        self.made = Made { frames, from: 0, to: count };
    }

    /// Replaces `frames` with the next ones, and starts a new round whenever one is over.
    fn fill(&mut self, stage: &mut Stage<'_>, frames: &mut [[f32; 2]]) {
        let mut rest = frames;
        while !rest.is_empty() {
            if self.repeat.is_round_over() {
                self.start_round(stage.program);
            }
            let count = rest.len().min(self.repeat.frames_to_change() as usize);
            let (now, later) = rest.split_at_mut(count);
            if self.repeat.before.is_some() {
                self.fill_blending(stage, now);
            } else {
                self.player.fill(stage.program, self.harmony, stage.signals, now);
            }
            self.repeat.age = self.repeat.age.saturating_add(count as u32);
            if self.repeat.age >= self.repeat.blend_frames {
                self.repeat.before = None;
            }
            rest = later;
        }
    }

    fn start_round(&mut self, program: Program<'_>) {
        self.repeat.before = Some(replace(&mut self.player, Player::silent()));
        self.player.start(program, &self.settings, self.harmony, &self.repeat.random);
        self.repeat.blend_frames = BLEND_FRAMES.min(self.repeat.round_frames / 2);
        self.repeat.age = 0;
    }

    /// Fades out the round before under the new one. `frames` has a block at most.
    fn fill_blending(&mut self, stage: &mut Stage<'_>, frames: &mut [[f32; 2]]) {
        let Repeat { age, before: Some(before), blend_frames, .. } = &mut self.repeat else {
            return;
        };
        let mut storage = [[0.0; 2]; BLOCK_FRAMES];
        let ending = &mut storage[..frames.len()];
        before.fill(stage.program, self.harmony, stage.signals, ending);
        self.player.fill(stage.program, self.harmony, stage.signals, frames);
        for (at, (frame, ending)) in (*age..).zip(frames.iter_mut().zip(ending)) {
            // Two different stretches of a sound stay as loud together as one alone, unless they
            // hold the same notes. So a drone can swell a little here.
            let (fade_out, fade_in) = share_between_ears(at as f32 / *blend_frames as f32);
            for (sample, ending) in frame.iter_mut().zip(ending) {
                *sample = *sample * fade_in + *ending * fade_out;
            }
        }
    }

    /// Adds this layer's next frames to `mix`, and its share of the echo to `echo`. They have to
    /// be worked out already.
    ///
    /// Returns false, and adds nothing, if any of it is not a number. One bad sample would
    /// otherwise circle in the echo forever. Only a sound file that is written badly is known
    /// to cause this.
    #[must_use]
    pub(crate) fn mix_into(&mut self, mix: &mut [[f32; 2]], echo: &mut [[f32; 2]]) -> bool {
        let frames = &mut self.made.frames[self.made.from..self.made.to][..mix.len()];
        self.made.from += mix.len();
        self.gain.apply_to(frames);
        // It looks at all of them even if the first is bad, which takes less time.
        if !frames.iter().flatten().fold(true, |so_far, sample| so_far & sample.is_finite()) {
            return false;
        }

        if self.place.is_neutral() {
            for (mix, frame) in mix.iter_mut().zip(frames) {
                add(mix, *frame);
            }
        } else {
            for ((mix, echo), frame) in mix.iter_mut().zip(echo).zip(frames) {
                let (direct, sent) = self.place.next(*frame);
                add(mix, direct);
                add(echo, sent);
            }
        }
        true
    }
}

/// Adds one frame to another.
pub(crate) fn add(sum: &mut [f32; 2], [left, right]: [f32; 2]) {
    sum[0] += left;
    sum[1] += right;
}
