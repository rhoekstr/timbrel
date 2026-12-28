//! Turns a song into commands, and sends them in time.

use std::fmt::Display;

use timbrel::{BLOCK_FRAMES, Command, CommandError, Engine, SAMPLE_RATE};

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
    Start { sound: String, level: f32 },
    Set { setting: String, value: f32 },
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
    /// or takes no notes, or a number is out of range. Nothing sounds then.
    pub fn start<const LAYERS: usize, const SOUNDS: usize>(
        song: &Song,
        first_layer: usize,
        engine: &mut Engine<LAYERS, SOUNDS>,
    ) -> Result<Self, SongError> {
        let mut player = Self::new(song, first_layer, engine.position())?;
        // `new` made sure that no layer is past the last number.
        for (index, part) in song.parts.iter().enumerate() {
            let layer = first_layer + index;
            let in_part = |error: &dyn Display| SongError(format!("part {}: {error}", index + 1));
            if !engine.is_free(layer).map_err(|error| in_part(&error))? {
                return Err(in_part(&format_args!("layer {layer} is busy")));
            }
            if !engine.takes_notes(&part.sound).map_err(|error| in_part(&error))? {
                return Err(in_part(&format_args!("{} takes no notes", part.sound)));
            }
        }
        // The levels and settings are all that is left to refuse, and they are for right now.
        if let Err(error) = player.try_to_send(engine) {
            player.stop(engine);
            return Err(SongError(error.to_string()));
        }
        Ok(player)
    }

    /// Gets a song ready for an engine that is somewhere else, such as on another thread. Send it
    /// the [`commands`](Self::commands), each before the block that it is for. The song starts at
    /// frame `at`.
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
        // Those at the same time stay in order, so that each part starts before it plays.
        steps.sort_by_key(|step| step.at);
        Ok(Self { steps, sent: 0 })
    }

    /// Sends the engine all that happens in its next block. If more happens there than it has
    /// room for, the rest comes a block later.
    ///
    /// If the song has lost a layer, because something else stopped it and plays there now, what
    /// the engine refuses is left out.
    pub fn send<const LAYERS: usize, const SOUNDS: usize>(
        &mut self,
        engine: &mut Engine<LAYERS, SOUNDS>,
    ) {
        while self.try_to_send(engine).is_err() {}
    }

    /// Stops at the first command that the engine refuses, and leaves that one out.
    fn try_to_send<const LAYERS: usize, const SOUNDS: usize>(
        &mut self,
        engine: &mut Engine<LAYERS, SOUNDS>,
    ) -> Result<(), CommandError> {
        let end = engine.position() + BLOCK_FRAMES as u64;
        while let Some(step) = self.steps.get(self.sent).filter(|step| step.at < end)
            && engine.room() > 0
        {
            self.sent += 1;
            engine.schedule(step.at, step.command())?;
        }
        Ok(())
    }

    /// All that it sends, each with the frame that it is for.
    pub fn commands(&self) -> impl Iterator<Item = (u64, Command<'_>)> {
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
    fn command(&self) -> Command<'_> {
        let layer = self.layer;
        match &self.action {
            Action::Start { sound, level } => {
                Command::Start { layer, sound, settings: &[], level: *level }
            }
            Action::Set { setting, value } => Command::Set { layer, setting, value: *value },
            &Action::Play { hertz, force, seconds } => {
                Command::PlayNote { layer, hertz, force, seconds }
            }
            Action::Stop => Command::Stop { layer },
        }
    }
}

/// Everything that one part does, and when.
fn steps_of(part: &Part, clock: &Clock) -> Vec<(u64, Action)> {
    let start = Action::Start { sound: part.sound.clone(), level: part.level };
    let settings = part
        .settings
        .iter()
        .map(|(setting, &value)| Action::Set { setting: setting.clone(), value });
    let mut steps: Vec<_> =
        [start].into_iter().chain(settings).map(|action| (clock.start, action)).collect();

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
