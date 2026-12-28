//! Turns a song into commands, and sends them in time.

use timbrel::{BLOCK_FRAMES, Command, CommandError, Engine, SAMPLE_RATE};

use crate::song::{Loudness, Part, Song};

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
    /// Gets a song ready to start at frame `at`. Its first part plays on `first_layer`, and each
    /// other on the next.
    ///
    /// Those layers have to be silent. The song stops them when it is over.
    pub fn new(song: &Song, first_layer: usize, at: u64) -> Self {
        let clock = Clock { song, start: at };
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
        Self { steps, sent: 0 }
    }

    /// Sends the engine all that happens in its next block. If more happens there than it can take
    /// at once, the rest comes a block later.
    ///
    /// # Errors
    ///
    /// If the engine refuses a command, such as one for a sound that it does not have. That one is
    /// left out, and the song can go on.
    pub fn send<const LAYERS: usize, const SOUNDS: usize>(
        &mut self,
        engine: &mut Engine<LAYERS, SOUNDS>,
    ) -> Result<(), CommandError> {
        let end = engine.position() + BLOCK_FRAMES as u64;
        while let Some(step) = self.steps.get(self.sent).filter(|step| step.at < end) {
            match engine.schedule(step.at, step.command()) {
                Err(CommandError::TooManyPending) => break,
                result => {
                    self.sent += 1;
                    result?;
                }
            }
        }
        Ok(())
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
fn steps_of(part: &Part, clock: &Clock<'_>) -> Vec<(u64, Action)> {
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
struct Clock<'a> {
    song: &'a Song,
    /// The frame at which the song starts.
    start: u64,
}

impl Clock<'_> {
    /// How long into the song a beat comes.
    fn seconds_at(&self, beat: f64) -> f64 {
        let (mut seconds, mut from, mut tempo) = (0.0, 0.0, self.song.tempo);
        for change in self.song.tempo_changes.iter().take_while(|change| change.at < beat) {
            seconds += (change.at - from) * 60.0 / tempo;
            (from, tempo) = (change.at, change.tempo);
        }
        seconds + (beat - from) * 60.0 / tempo
    }

    fn frame_at(&self, beat: f64) -> u64 {
        self.start + frames(self.seconds_at(beat))
    }
}

fn frames(seconds: f64) -> u64 {
    (seconds * f64::from(SAMPLE_RATE)).round() as u64
}
