//! What a host can ask the engine to do.

use core::fmt;

use crate::harmony::LAST_SCALE;
use crate::layer::{LONGEST_LOOP, SHORTEST_FADE_FRAMES};
use crate::name::Name;
use crate::program::Head;
use crate::{MAX_PENDING_COMMANDS, MAX_SETTINGS, SAMPLE_RATE};

/// B, in half steps above C.
const HIGHEST_KEY: f32 = 11.0;

/// In seconds.
const FADE_RANGE: (f32, f32) = (0.0, 60.0);

/// The numbers of a note, and their ranges. The pitch goes from below the lowest C of any organ to
/// the highest that anyone can hear.
const NOTE_RANGES: [(&str, (f32, f32)); NUMBERS_OF_A_NOTE] =
    [("hertz", (8.0, 20_000.0)), ("force", (0.0, 1.0)), ("seconds", (0.0, 600.0))];

/// One instruction for the engine.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum Command<'a> {
    /// Fades a sound in on a layer, over 1.5 seconds unless [`Command::SetFade`] says otherwise.
    /// One that takes notes is there within 5 milliseconds.
    ///
    /// If the layer is already playing this sound, even while fading out, it carries on. Its
    /// level glides to the new one over the same time, and the settings that are given here over a
    /// quarter of a second. Everything else, such as its pan and echo, stays as it is. If it is
    /// playing another sound, or if there is no room, the start is ignored and counted in
    /// [`Engine::refused_starts`](crate::Engine::refused_starts).
    ///
    /// On a silent layer, a sound starts in the middle, close and without echo. To place it, send
    /// [`Command::Set`] after the start.
    Start {
        /// Which layer, counting from 0.
        layer: usize,
        /// What the sound is called: one of [`BUILT_IN_SOUNDS`](crate::BUILT_IN_SOUNDS), or one
        /// that was added with [`Engine::add_sound`](crate::Engine::add_sound).
        sound: &'a str,
        /// The settings that its file describes, each with its value. A new sound has its usual
        /// value for those that are left out.
        settings: &'a [(&'a str, f32)],
        /// Loudness, from 0 to 1.
        level: f32,
    },
    /// Glides a playing layer to a new level over 50 ms, or over what is left of
    /// its fade-in. Does nothing to a silent or stopping layer.
    SetLevel {
        /// Which layer, counting from 0.
        layer: usize,
        /// Loudness, from 0 to 1.
        level: f32,
    },
    /// Changes one setting of the sound that the layer plays, or will play by then. Does nothing
    /// to a silent layer.
    ///
    /// Each sound says in its file which settings it has, and whether one glides to a new value,
    /// over a quarter of a second, or is taken up by whatever starts next. Any sound also has
    /// these four, unless it has one of its own by the same name:
    ///
    /// - `pan`: where it is, from -1, all on the left, to 1, all on the right.
    /// - `distance`: how far away it is, from 0 to 1. Far sounds are softer, duller and echo more.
    /// - `echo`: how much of it goes to the echo that all sounds share, from 0 to 1.
    /// - `loop`: how many seconds pass before it starts over, from 1 to 600. Under 1, it never
    ///   does, and that is how every sound starts. Each time round after the first has the very
    ///   same samples, before any echo, until a setting changes. The end of each is blended into
    ///   the next over 2 seconds, or half the loop if that is shorter. The first begins when this
    ///   is set, unless the sound has been playing for less than one loop. A sound whose
    ///   file says `"loop": false` has none, such as a steady tone.
    Set {
        /// Which layer, counting from 0.
        layer: usize,
        /// What to change.
        setting: &'a str,
        /// The new value, in the range that the setting allows.
        value: f32,
    },
    /// Plays one note on a sound that takes them, as its file says under `note`. Does nothing to a
    /// silent layer. Start the sound first, at the same moment or before. It then waits in
    /// silence, unless it also makes a sound by itself.
    ///
    /// The key and the scale do not move this pitch, though the formulas of the sound may use
    /// them.
    PlayNote {
        /// Which layer, counting from 0.
        layer: usize,
        /// The pitch, from 8 to 20,000. The A that orchestras tune to is 440.
        hertz: f32,
        /// How hard it is played, from 0 to 1.
        force: f32,
        /// How long it is held, from 0 to 600. What is struck or plucked may ring on, or be over
        /// sooner. That is up to the sound.
        seconds: f32,
    },
    /// Fades a layer out, over 1.5 seconds unless [`Command::SetFade`] says otherwise, then frees
    /// it. Its echo dies away by itself.
    Stop {
        /// Which layer, counting from 0.
        layer: usize,
    },
    /// Changes how long sounds take to fade in and out, from the next [`Command::Start`] or
    /// [`Command::Stop`] on. Fades that are under way keep their time.
    SetFade {
        /// From 0 to 60. It starts at 1.5. Under 0.005 counts as that, so that nothing clicks.
        seconds: f32,
    },
    /// Glides the volume of the whole mix to a new value over 50 ms. It starts at 1.
    SetVolume {
        /// Loudness, from 0 to 1.
        volume: f32,
    },
    /// Glides the place that the echo comes from to a new size over a quarter of a
    /// second. It starts at 0.5. Only sounds that send something to the echo change.
    SetSpace {
        /// From 0, a room whose echo lasts 0.4 seconds, to 1, a valley where it lasts 6.
        /// High pitches die away sooner.
        space: f32,
    },
    /// Moves the drone, chimes and strings to a new key. It starts at 0. Each takes it up in its
    /// own time: the drone fades from one chord into the next, and chimes and strings
    /// change with their next note. For those two, G to B are the ones below C.
    SetKey {
        /// In half steps above C, from 0 to 11.
        key: f32,
    },
    /// Gives chimes and strings another set of five notes, from their next note on. It starts
    /// at 0. The drone has no third, so it fits them all.
    SetScale {
        /// 0 for major, 1 for minor, 2 for hirajoshi, from Japan, or 3 for slendro, from Java.
        /// Anything between is rounded.
        scale: f32,
    },
}

/// A command with every name looked up and every number checked.
#[derive(Clone, Copy)]
pub(crate) enum Action {
    Start {
        layer: usize,
        slot: usize,
        settings: Settings,
        level: f32,
    },
    SetLevel {
        layer: usize,
        level: f32,
    },
    /// Does nothing if the layer plays something other than what is in `slot` by then.
    Set {
        layer: usize,
        slot: usize,
        change: Change,
    },
    /// The same goes for this.
    PlayNote {
        layer: usize,
        slot: usize,
        note: Note,
    },
    Stop {
        layer: usize,
    },
    /// In frames.
    SetFade(u32),
    SetVolume(f32),
    SetSpace(f32),
    SetKey(f32),
    SetScale(f32),
}

impl Action {
    /// Whether the samples of this layer can be others from here on, before its level and place.
    pub(crate) fn changes_sound_of(&self, index: usize) -> bool {
        match self {
            Self::Start { layer, .. }
            | Self::PlayNote { layer, .. }
            | Self::Set {
                layer,
                change: Change::Own(..) | Change::Placing(Placing::Loop, _),
                ..
            } => *layer == index,
            Self::SetKey(_) | Self::SetScale(_) => true,
            _ => false,
        }
    }
}

/// The pitch of a note in hertz, its force, and its length in seconds. A sound file can give them
/// other names, but they always come in this order.
pub(crate) type Note = [f32; NUMBERS_OF_A_NOTE];
pub(crate) const NUMBERS_OF_A_NOTE: usize = 3;

/// One setting, and its new value.
#[derive(Clone, Copy)]
pub(crate) enum Change {
    /// A setting from the file of the sound, by its place there.
    Own(usize, f32),
    Placing(Placing, f32),
}

/// The settings from the file of a sound that a start gives, in the order of the file.
pub(crate) type Settings = [Option<f32>; MAX_SETTINGS];

/// Settings that every sound has.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Placing {
    Pan,
    Distance,
    Echo,
    Loop,
}

impl Placing {
    pub(crate) const ALL: [(Self, &str); 4] = [
        (Self::Pan, "pan"),
        (Self::Distance, "distance"),
        (Self::Echo, "echo"),
        (Self::Loop, "loop"),
    ];

    const fn range(self) -> (f32, f32) {
        match self {
            Self::Pan => (-1.0, 1.0),
            Self::Distance | Self::Echo => (0.0, 1.0),
            Self::Loop => (0.0, LONGEST_LOOP),
        }
    }
}

/// Why the engine turned a command down.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum CommandError {
    /// The layer number is too high.
    NoSuchLayer {
        /// The highest that this engine has.
        highest: usize,
    },
    /// Something plays on the layer with this number, or still fades out there.
    BusyLayer(usize),
    /// The level is not between 0 and 1.
    LevelOutOfRange,
    /// The volume is not between 0 and 1.
    VolumeOutOfRange,
    /// The space is not between 0 and 1.
    SpaceOutOfRange,
    /// The key is not between 0 and 11.
    KeyOutOfRange,
    /// The scale is not between 0 and 3.
    ScaleOutOfRange,
    /// The sound with this name plays by itself, and takes no notes.
    TakesNoNotes(Name),
    /// No sound has this name.
    NoSuchSound(Name),
    /// The sound has no setting with this name.
    NoSuchSetting {
        /// What the sound is called.
        sound: Name,
        /// The name that it does not have.
        setting: Name,
    },
    /// The sound has this setting, but takes it only from [`Command::Set`], once it has started.
    NotAtTheStart(Name),
    /// A setting, or a number of a note, is outside the range it allows.
    SettingOutOfRange {
        /// What it is called.
        setting: Name,
        /// The lowest value it can have.
        lowest: f32,
        /// The highest.
        highest: f32,
    },
    /// Too many different sounds are playing, waiting or added to read another. Or the engine has
    /// too few layers to ever loop this one.
    NoRoom,
    /// Too many commands are already waiting.
    TooManyPending,
}

impl fmt::Display for CommandError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoSuchLayer { highest } => {
                write!(formatter, "layer must be from 0 to {highest}")
            }
            Self::BusyLayer(layer) => write!(formatter, "layer {layer} is busy"),
            Self::LevelOutOfRange => formatter.write_str("level must be from 0 to 1"),
            Self::VolumeOutOfRange => formatter.write_str("volume must be from 0 to 1"),
            Self::SpaceOutOfRange => formatter.write_str("space must be from 0 to 1"),
            Self::KeyOutOfRange => {
                write!(formatter, "key must be from 0 to {}", HIGHEST_KEY as i32)
            }
            Self::ScaleOutOfRange => {
                write!(formatter, "scale must be from 0 to {}", LAST_SCALE as i32)
            }
            Self::TakesNoNotes(name) => write!(formatter, "{name} takes no notes"),
            Self::NoSuchSound(name) => write!(formatter, "there is no sound called \"{name}\""),
            Self::NoSuchSetting { sound, setting } => {
                write!(formatter, "{sound} has no {setting}")
            }
            Self::NotAtTheStart(setting) => {
                write!(
                    formatter,
                    "start takes no {setting}: start the sound, then set its {setting}"
                )
            }
            Self::SettingOutOfRange { setting, lowest, highest } => {
                // They are all whole. Printing decimals would add 20 kilobytes to a page.
                let (lowest, highest) = (*lowest as i32, *highest as i32);
                write!(formatter, "{setting} must be from {lowest} to {highest}")
            }
            Self::NoRoom => formatter.write_str("there is not enough room for this sound"),
            Self::TooManyPending => {
                write!(formatter, "no more than {MAX_PENDING_COMMANDS} commands can wait at once")
            }
        }
    }
}

impl core::error::Error for CommandError {}

pub(crate) fn check_level(level: f32) -> Result<f32, CommandError> {
    check(level, 1.0, CommandError::LevelOutOfRange)
}

/// Looks at a command for the whole mix. Returns nothing for the others.
pub(crate) fn check_mix(command: &Command<'_>) -> Result<Option<Action>, CommandError> {
    Ok(Some(match *command {
        Command::SetFade { seconds } => {
            check_range(Name::of("fade"), FADE_RANGE, seconds)?;
            Action::SetFade(((seconds * SAMPLE_RATE as f32) as u32).max(SHORTEST_FADE_FRAMES))
        }
        Command::SetVolume { volume } => {
            Action::SetVolume(check(volume, 1.0, CommandError::VolumeOutOfRange)?)
        }
        Command::SetSpace { space } => {
            Action::SetSpace(check(space, 1.0, CommandError::SpaceOutOfRange)?)
        }
        Command::SetKey { key } => {
            Action::SetKey(check(key, HIGHEST_KEY, CommandError::KeyOutOfRange)?)
        }
        Command::SetScale { scale } => {
            Action::SetScale(check(scale, LAST_SCALE, CommandError::ScaleOutOfRange)?)
        }
        _ => return Ok(None),
    }))
}

pub(crate) fn check_note(note: Note) -> Result<Note, CommandError> {
    for ((name, range), number) in NOTE_RANGES.into_iter().zip(note) {
        check_range(Name::of(name), range, number)?;
    }
    Ok(note)
}

/// Refuses anything that is not from 0 to `highest`, and so NaN too.
fn check(value: f32, highest: f32, error: CommandError) -> Result<f32, CommandError> {
    if (0.0..=highest).contains(&value) { Ok(value) } else { Err(error) }
}

/// Finds the settings that a sound starts with.
pub(crate) fn find_settings(sound: &Head, given: &[(&str, f32)]) -> Result<Settings, CommandError> {
    let mut settings = [None; MAX_SETTINGS];
    for (name, value) in given {
        let Some(index) = sound.setting_called(name) else {
            // Every sound has a pan, but not at its start.
            find_change(sound, name, 0.0)?;
            return Err(CommandError::NotAtTheStart(Name::of(name)));
        };
        settings[index] = Some(check_own(sound, index, *value)?);
    }
    Ok(settings)
}

/// Finds a setting of a sound that plays, its own or one that every sound has.
pub(crate) fn find_change(sound: &Head, name: &str, value: f32) -> Result<Change, CommandError> {
    if let Some(index) = sound.setting_called(name) {
        return check_own(sound, index, value).map(|value| Change::Own(index, value));
    }
    // Checked before the value, so that nobody corrects a loop that cannot be.
    if name == "loop" && !sound.can_loop {
        return Err(no_such_setting(sound, name));
    }
    match check_placing(name, value)? {
        Some((placing, value)) => Ok(Change::Placing(placing, value)),
        None => Err(no_such_setting(sound, name)),
    }
}

/// Finds a setting that every sound has. Returns nothing if `name` is not one.
pub(crate) fn check_placing(
    name: &str,
    value: f32,
) -> Result<Option<(Placing, f32)>, CommandError> {
    let Some((placing, _)) = Placing::ALL.into_iter().find(|(_, known)| *known == name) else {
        return Ok(None);
    };
    check_range(Name::of(name), placing.range(), value).map(|value| Some((placing, value)))
}

fn check_own(sound: &Head, index: usize, value: f32) -> Result<f32, CommandError> {
    let setting = &sound.settings[index];
    check_range(setting.name, (setting.from, setting.to), value)
}

fn check_range(
    setting: Name,
    (lowest, highest): (f32, f32),
    value: f32,
) -> Result<f32, CommandError> {
    // NaN is in no range.
    if (lowest..=highest).contains(&value) {
        Ok(value)
    } else {
        Err(CommandError::SettingOutOfRange { setting, lowest, highest })
    }
}

fn no_such_setting(sound: &Head, name: &str) -> CommandError {
    CommandError::NoSuchSetting { sound: sound.name, setting: Name::of(name) }
}
