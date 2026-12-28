//! Turns a song into commands, and sends them in time.

use timbrel::{BLOCK_FRAMES, Command, CommandError, Engine, MAX_PENDING_COMMANDS, SAMPLE_RATE};

use crate::song::{Loudness, Part, Song, SongError};

/// How much of its time a note is held, if no slur ties it to the next.
const HELD: f64 = 0.9;

/// How long a part stays on after its last note, so that it can ring out.
const RING_OUT_SECONDS: f64 = 6.0;

/// How long the engine takes to fade out a layer.
const FADE_SECONDS: f64 = 1.5;

/// The longest that the engine holds a note.
const LONGEST_SECONDS: f64 = 600.0;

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
    /// # Errors
    ///
    /// If the song cannot be played: one of its layers is busy or not there, a sound is unknown
    /// or takes no notes, or a number is out of range. The engine then carries on as it was.
    pub fn start<const LAYERS: usize, const SOUNDS: usize>(
        song: &Song,
        first_layer: usize,
        engine: &mut Engine<LAYERS, SOUNDS>,
    ) -> Result<Self, SongError> {
        let mut player = Self::new(song, first_layer, engine.position())?;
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
    /// If something in the song itself is wrong.
    pub fn new(song: &Song, first_layer: usize, at: u64) -> Result<Self, SongError> {
        // Anyone can change a song after it was read.
        song.check()?;
        if first_layer.checked_add(song.parts.len()).is_none() {
            return Err(SongError(format!("there is no layer {first_layer}")));
        }
        let clock = Clock::new(song, at);
        let mut steps: Vec<_> = (first_layer..)
            .zip(&song.parts)
            .flat_map(|(layer, part)| {
                steps_of(part, &clock).into_iter().map(move |(at, action)| Step {
                    at,
                    layer,
                    action,
                })
            })
            .collect();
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
fn steps_of(part: &Part, clock: &Clock) -> Vec<(u64, Action)> {
    let mut steps = Vec::new();
    let mut loudness = Loudness::Mf;
    // Where the last note ends, and where the last of all does. A note can start before others
    // are over.
    let (mut end, mut last_end) = (0.0, 0.0_f64);
    for note in &part.notes {
        let start = note.at.unwrap_or(end);
        end = start + note.beats;
        last_end = last_end.max(end);
        loudness = note.loudness.unwrap_or(loudness);
        let held = if note.slur { 1.0 } else { HELD };
        let seconds = held * (clock.seconds_at(end) - clock.seconds_at(start));
        // Reading the song made sure of every pitch.
        for hertz in note.hertz().flatten() {
            let seconds = seconds.min(LONGEST_SECONDS) as f32;
            let note = Action::Play { hertz, force: loudness.force(), seconds };
            steps.push((clock.frame_at(start), note));
        }
    }
    steps.push((clock.frame_at(last_end) + frames(RING_OUT_SECONDS), Action::Stop));
    steps
}

/// Knows when each beat of a song comes.
struct Clock {
    /// The frame at which the song starts.
    start: u64,
    /// For each tempo: the beat and the second from which it holds, and the length of a beat.
    tempos: Vec<(f64, f64, f64)>,
}

impl Clock {
    fn new(song: &Song, start: u64) -> Self {
        let mut tempos = vec![(0.0, 0.0, 60.0 / song.tempo)];
        for change in &song.tempo_changes {
            let (beat, seconds, length) = tempos[tempos.len() - 1];
            tempos.push((change.at, seconds + (change.at - beat) * length, 60.0 / change.tempo));
        }
        Self { start, tempos }
    }

    /// How long into the song a beat comes.
    fn seconds_at(&self, beat: f64) -> f64 {
        let later = self.tempos.partition_point(|&(from, ..)| from <= beat);
        // The first is from beat 0 on, and no beat comes before that.
        let (from, seconds, length) = self.tempos[later - 1];
        seconds + (beat - from) * length
    }

    fn frame_at(&self, beat: f64) -> u64 {
        self.start + frames(self.seconds_at(beat))
    }
}

fn frames(seconds: f64) -> u64 {
    (seconds * f64::from(SAMPLE_RATE)).round() as u64
}
