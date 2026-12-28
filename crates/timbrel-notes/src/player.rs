//! Turns a song into commands, and sends them in time.

use timbrel::{BLOCK_FRAMES, Command, CommandError, Engine, MAX_PENDING_COMMANDS};

use crate::clock::{Clock, frames};
use crate::expression::{Phrases, Wandering};
use crate::song::{Loudness, Part, Song, SongError};

/// How much more force an accent gives a note. That is a little more than from one mark of
/// loudness to the next.
const ACCENT: f32 = 0.16;

/// How long a part stays on after its last note, so that it can ring out.
const RING_OUT_SECONDS: f64 = 6.0;

/// How long the engine takes to fade out a layer.
const FADE_SECONDS: f64 = 1.5;

/// The longest that the engine holds a note.
const LONGEST_SECONDS: f64 = 600.0;

/// How far from its beat a note can stray. Most are within a quarter of this.
const FARTHEST_SECONDS: f64 = 0.025;

/// How much louder or softer than its neighbors a note can be by chance.
const FARTHEST_STRESS: f64 = 0.1;

/// No note is played with less force than this, so that none is lost.
const SOFTEST: f32 = 0.05;

/// How much expression a player can have.
const EXPRESSIONS: std::ops::RangeInclusive<f64> = 0.0..=2.0;

/// Plays a song on an engine. Call [`send`](Self::send) before every block.
#[derive(Clone, Debug)]
pub struct Player {
    /// In the order in which they are sent.
    steps: Vec<Step>,
    /// How many of them have been.
    sent: usize,
}

/// One command, and the frame that it is for.
#[derive(Clone, Debug)]
struct Step {
    at: u64,
    layer: usize,
    action: Action,
}

#[derive(Clone, Debug)]
enum Action {
    Play { hertz: f32, force: f32, seconds: f32 },
    Stop,
}

impl Player {
    /// Starts a song on an engine. Its first part plays on `first_layer`, and each other on the
    /// next. They are the song's until it ends, and then it stops them.
    ///
    /// `expression` is how much the player adds that is not written, from 0 to 2. With 1, it leans
    /// into each phrase, slows down at the end, and strays a little in time and loudness, as
    /// people do. With 0, every note comes exactly as it is written.
    ///
    /// # Errors
    ///
    /// If the song cannot be played: one of its layers is busy or not there, a sound is unknown
    /// or takes no notes, or a number is out of range. The engine then carries on as it was.
    pub fn start<const LAYERS: usize, const SOUNDS: usize>(
        song: &Song,
        first_layer: usize,
        expression: f64,
        engine: &mut Engine<LAYERS, SOUNDS>,
    ) -> Result<Self, SongError> {
        let mut player = Self::new(song, first_layer, expression, engine.position())?;
        // `new` made sure that no layer is past the last number.
        let parts = || (first_layer..).zip(&song.parts);
        for (index, (layer, part)) in parts().enumerate() {
            let settings: Vec<_> =
                part.settings.iter().map(|(name, &value)| (name.as_str(), value)).collect();
            engine
                .check_instrument(layer, &part.sound, &settings, part.level)
                .map_err(|error| SongError(format!("part {}: {error}", index + 1)))?;
        }
        // Only a lack of room for that many different sounds is left to refuse.
        if let Err(error) = parts().try_for_each(|(layer, part)| start_part(layer, part, engine)) {
            player.stop(engine);
            return Err(SongError(error.to_string()));
        }
        Ok(player)
    }

    /// Gets the notes of a song ready for an engine that is somewhere else, such as on another
    /// thread. Start each part there, and send it the [`commands`](Self::commands), each before
    /// the block that it is for. The song starts at frame `at`.
    ///
    /// # Errors
    ///
    /// If something in the song itself is wrong, or `expression` is.
    pub fn new(
        song: &Song,
        first_layer: usize,
        expression: f64,
        at: u64,
    ) -> Result<Self, SongError> {
        // Anyone can change a song after it was read.
        song.check()?;
        if first_layer.checked_add(song.parts.len()).is_none() {
            return Err(SongError(format!("there is no layer {first_layer}")));
        }
        if !EXPRESSIONS.contains(&expression) {
            return Err(SongError("expression must be from 0 to 2".into()));
        }
        let clock = Clock::new(song, at, expression);
        let steps = song.parts.iter().enumerate().flat_map(|(index, part)| {
            let steps = steps_of(index, part, &clock, expression);
            steps.into_iter().map(move |(at, action)| Step {
                at,
                layer: first_layer + index,
                action,
            })
        });
        let mut steps: Vec<_> = steps.collect();
        // Those at the same time stay in order.
        steps.sort_by_key(|step| step.at);
        Ok(Self { steps, sent: 0 })
    }

    /// Sends the engine what happens in its next block. If that is more than it has room for, or
    /// more than [`MAX_PENDING_COMMANDS`], the rest comes a block later.
    ///
    /// If the song has lost a layer, because something else stopped it and plays there now, what
    /// the engine refuses is left out.
    pub fn send<const LAYERS: usize, const SOUNDS: usize>(
        &mut self,
        engine: &mut Engine<LAYERS, SOUNDS>,
    ) {
        let end = engine.position() + BLOCK_FRAMES as u64;
        for step in self.steps[self.sent..].iter().take(MAX_PENDING_COMMANDS) {
            // One for now needs no room, because it does not wait.
            if step.at >= end || (step.at > engine.position() && engine.room() == 0) {
                break;
            }
            self.sent += 1;
            let _ = engine.schedule(step.at, step.command());
        }
    }

    /// All that it sends, each with the frame that it is for.
    pub fn commands(&self) -> impl Iterator<Item = (u64, Command<'static>)> {
        self.steps.iter().map(|step| (step.at, step.command()))
    }

    /// Ends the song early. Its layers fade out, and nothing more is sent.
    pub fn stop<const LAYERS: usize, const SOUNDS: usize>(
        &mut self,
        engine: &mut Engine<LAYERS, SOUNDS>,
    ) {
        for step in &self.steps[self.sent..] {
            if let Action::Stop = step.action {
                // Now, and that is never refused. A layer that does not exist has nothing to stop.
                let _ = engine.schedule(0, step.command());
            }
        }
        self.sent = self.steps.len();
    }

    /// The first frame at which nothing of the song is left but its echo.
    pub fn end(&self) -> u64 {
        self.steps.last().map_or(0, |step| step.at + frames(FADE_SECONDS))
    }

    /// Whether all has been sent. The last notes have died away by then.
    pub fn is_done(&self) -> bool {
        self.sent == self.steps.len()
    }
}

impl Step {
    fn command(&self) -> Command<'static> {
        let layer = self.layer;
        match self.action {
            Action::Play { hertz, force, seconds } => {
                Command::PlayNote { layer, hertz, force, seconds }
            }
            Action::Stop => Command::Stop { layer },
        }
    }
}

/// Starts an instrument, which then waits in silence for its notes.
fn start_part<const LAYERS: usize, const SOUNDS: usize>(
    layer: usize,
    part: &Part,
    engine: &mut Engine<LAYERS, SOUNDS>,
) -> Result<(), CommandError> {
    let Part { sound, level, .. } = part;
    engine.schedule(0, Command::Start { layer, sound, settings: &[], level: *level })?;
    part.settings.iter().try_for_each(|(setting, &value)| {
        engine.schedule(0, Command::Set { layer, setting, value })
    })
}

/// The notes of one part, when they come, and when it stops.
fn steps_of(index: usize, part: &Part, clock: &Clock, expression: f64) -> Vec<(u64, Action)> {
    let wandering = Wandering::of(part);
    // One in time, and one in loudness
    let [time, stress] = [2 * index as u64, 2 * index as u64 + 1];
    let played = |beat| {
        let strayed = FARTHEST_SECONDS * wandering.at(time, beat);
        (clock.seconds_at(beat) + expression * strayed).max(0.0)
    };
    let starts: Vec<_> =
        part.timed().filter_map(|(start, _, note)| (!note.is_rest()).then_some(start)).collect();
    let mut leans = Phrases::of(part).leans(&starts).into_iter();

    let mut steps = Vec::new();
    let mut loudness = Loudness::Mf;
    // A note can start before others are over, so the last one need not be the last to end.
    let mut last_end = 0.0_f64;
    for (start, end, note) in part.timed() {
        last_end = last_end.max(end);
        loudness = note.loudness.unwrap_or(loudness);
        if note.is_rest() {
            continue;
        }
        let seconds = note.held() * (played(end) - played(start));
        let seconds = seconds.clamp(0.0, LONGEST_SECONDS) as f32;
        let leaned =
            leans.next().unwrap_or_default() + FARTHEST_STRESS * wandering.at(stress, start);
        let written = loudness.force() + if note.accent { ACCENT } else { 0.0 };
        let force = (written + (expression * leaned) as f32).clamp(SOFTEST, 1.0);
        let at = clock.frame_at(played(start));
        // Reading the song made sure of every pitch.
        for hertz in note.hertz().flatten() {
            steps.push((at, Action::Play { hertz, force, seconds }));
        }
    }
    steps.push((clock.frame_at(clock.seconds_at(last_end) + RING_OUT_SECONDS), Action::Stop));
    steps
}
