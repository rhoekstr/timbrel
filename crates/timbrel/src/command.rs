//! What a host can ask the engine to do.

use core::fmt;

use crate::chimes::LAST_SCALE;
use crate::crickets::MAX_CRICKETS;
use crate::{MAX_LAYERS, MAX_PENDING_COMMANDS};

/// Something a layer can play.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum Sound {
    /// A steady sine tone, the same on the left and right.
    Tone {
        /// Pitch, from 20 to 20,000 Hz.
        hertz: f32,
    },
    /// White noise, different on the left and right.
    Noise,
    /// Rain that never repeats. It grows and eases by itself over minutes, by up to
    /// 0.16 either side of `intensity`. Both settings run from 0 to 1.
    Rain {
        /// From a drizzle, about 25 close drops a second, to a downpour, about 650.
        intensity: f32,
        /// From all around you to far away: softer, duller, and no single drops.
        distance: f32,
    },
    /// Crickets at night, each with its own pitch, rhythm and place. They take a rest now
    /// and then, and the closest come first. From the fourth on, one in five purrs instead
    /// of chirping.
    Crickets {
        /// How many, from 1 to 24. A part of one is a softer cricket.
        count: f32,
        /// In degrees Celsius, from 10 to 35. Warm crickets chirp faster.
        temperature: f32,
    },
    /// Brown noise, a deep roar, steady or in waves, and different on the left and right.
    BrownNoise {
        /// From 0, true brown noise, to 1, with less of the deepest part and more hiss.
        brightness: f32,
        /// From 0, steady, to 1, waves that break every 7 to 13 seconds.
        swell: f32,
    },
    /// Wind, with gusts that come unevenly. Both settings run from 0 to 1.
    Wind {
        /// From a breeze to a gale: louder, brighter, and howling at the top.
        strength: f32,
        /// From a steady flow to gusts with lulls between them.
        gustiness: f32,
    },
    /// Waves breaking on a shore, one at a time, with a few bigger ones now and then.
    Surf {
        /// From small waves that break every 4 to 8 seconds, to big ones every 7 to 15.
        size: f32,
    },
    /// Water running over stones.
    Stream {
        /// From a trickle, about 40 bubbles a second, to a rush, about 400 and bigger.
        flow: f32,
    },
    /// A wood fire. Both settings run from 0 to 1.
    Fire {
        /// From embers to a bonfire: louder and deeper.
        size: f32,
        /// From flames alone to wood that never stops snapping.
        crackle: f32,
    },
    /// An electric fan.
    Fan {
        /// From low to high, 0 to 1. The blades take a few seconds to follow a change.
        speed: f32,
    },
    /// A held chord of a root, its fifths and its octaves, in slow motion.
    Drone {
        /// The root, in half steps from 0, a low C, to 11, the B above it.
        key: f32,
        /// From bright, 0, to mellow, 1.
        warmth: f32,
        /// From nearly still, 0, to notes that swell, fade and beat faster against each
        /// other, 1.
        movement: f32,
    },
    /// Chimes in a breeze. When they are big they are bowls, mostly struck one at a time.
    Chimes {
        /// From a gust about every 14 seconds, 0, to more than one a second, 1.
        pace: f32,
        /// From small and high, 0, to big, deep and long, 1.
        size: f32,
        /// Which five notes: 0 for major, 1 for minor, 2 for hirajoshi, from Japan, or 3 for
        /// slendro, from Java. Anything between is rounded.
        scale: f32,
    },
}

impl Sound {
    /// Each setting it starts with, and its value.
    pub(crate) fn settings(self) -> impl Iterator<Item = (Setting, f32)> {
        use Setting::*;
        let settings = match self {
            Self::Noise => [None, None, None],
            Self::Tone { hertz } => [Some((Hertz, hertz)), None, None],
            Self::Rain { intensity, distance } => {
                [Some((Intensity, intensity)), Some((Distance, distance)), None]
            }
            Self::Crickets { count, temperature } => {
                [Some((Count, count)), Some((Temperature, temperature)), None]
            }
            Self::BrownNoise { brightness, swell } => {
                [Some((Brightness, brightness)), Some((Swell, swell)), None]
            }
            Self::Wind { strength, gustiness } => {
                [Some((Strength, strength)), Some((Gustiness, gustiness)), None]
            }
            Self::Surf { size } => [Some((Size, size)), None, None],
            Self::Stream { flow } => [Some((Flow, flow)), None, None],
            Self::Fire { size, crackle } => [Some((Size, size)), Some((Crackle, crackle)), None],
            Self::Fan { speed } => [Some((Speed, speed)), None, None],
            Self::Drone { key, warmth, movement } => {
                [Some((Key, key)), Some((Warmth, warmth)), Some((Movement, movement))]
            }
            Self::Chimes { pace, size, scale } => {
                [Some((Pace, pace)), Some((Size, size)), Some((Scale, scale))]
            }
        };
        settings.into_iter().flatten()
    }
}

/// Something about a sound that can change while it plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Setting {
    /// The pitch of a tone, from 20 to 20,000 Hz.
    Hertz,
    /// How hard rain falls, from 0 to 1.
    Intensity,
    /// How far away the sound is, from 0 to 1. Far sounds are softer, duller and echo more.
    /// Rain has its own kind of distance, described at [`Sound::Rain`], which adds no echo.
    Distance,
    /// How many crickets there are, from 1 to 24.
    Count,
    /// How warm the crickets' night is, from 10 to 35 degrees Celsius.
    Temperature,
    /// How bright brown noise is, from 0 to 1.
    Brightness,
    /// How much brown noise rises and falls in waves, from 0 to 1.
    Swell,
    /// How hard the wind blows, from 0 to 1.
    Strength,
    /// How much the wind comes in gusts, from 0 to 1.
    Gustiness,
    /// How big the waves, the fire or the chimes are, from 0 to 1.
    Size,
    /// How much water runs in the stream, from 0 to 1.
    Flow,
    /// How much the fire crackles, from 0 to 1.
    Crackle,
    /// How fast the fan is, from 0 to 1.
    Speed,
    /// The root of the drone, in half steps above C, from 0 to 11.
    Key,
    /// How mellow the drone is, from 0 to 1.
    Warmth,
    /// How much the drone changes by itself, from 0 to 1.
    Movement,
    /// How often the chimes are struck, from 0 to 1.
    Pace,
    /// The notes of the chimes: 0 for major, 1 for minor, 2 for hirajoshi, 3 for slendro.
    Scale,
    /// Where any sound is, from -1, all on the left, to 1, all on the right.
    Pan,
    /// How much of any sound goes to the echo they share, from 0 to 1.
    Echo,
}

/// One instruction for the engine.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum Command {
    /// Fades a sound in on a layer over 1.5 seconds.
    ///
    /// If the layer is already playing this kind of sound, even while fading out,
    /// it carries on. Its level glides to the new one over 1.5 seconds, and the
    /// settings in `sound` over a quarter of a second. Everything else, such as its pan
    /// and echo, stays as it is. If it is playing a different kind, the start is ignored
    /// and counted in [`Engine::refused_starts`](crate::Engine::refused_starts).
    ///
    /// On a silent layer, a sound starts in the middle, close and without echo. To place
    /// it, send [`Command::Set`] after the start.
    Start {
        /// Which layer, counting from 0.
        layer: usize,
        /// What to play.
        sound: Sound,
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
    /// Glides one setting of a playing sound to a new value over a quarter of a
    /// second, with a few exceptions. Each cricket takes up a new temperature at its next
    /// chirp, and each chime a new size or scale when it is struck next. The blades of a fan
    /// take a few seconds. Waves already rolling in keep their size, so in big surf the next
    /// wave of a new size can take 14 seconds to start.
    /// Does nothing to a silent layer, or if the layer's sound has no such setting.
    Set {
        /// Which layer, counting from 0.
        layer: usize,
        /// What to change.
        setting: Setting,
        /// The new value, in the range that the setting allows.
        value: f32,
    },
    /// Fades a layer out over 1.5 seconds, then frees it. Its echo dies away by itself.
    Stop {
        /// Which layer, counting from 0.
        layer: usize,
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
}

/// Why the engine turned a command down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandError {
    /// The layer number is too high.
    NoSuchLayer,
    /// The level is not between 0 and 1.
    LevelOutOfRange,
    /// The volume is not between 0 and 1.
    VolumeOutOfRange,
    /// The space is not between 0 and 1.
    SpaceOutOfRange,
    /// A setting is outside the range it allows.
    SettingOutOfRange(Setting),
    /// Too many commands are already waiting.
    TooManyPending,
}

impl fmt::Display for CommandError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoSuchLayer => write!(formatter, "layer must be from 0 to {}", MAX_LAYERS - 1),
            Self::LevelOutOfRange => formatter.write_str("level must be from 0 to 1"),
            Self::VolumeOutOfRange => formatter.write_str("volume must be from 0 to 1"),
            Self::SpaceOutOfRange => formatter.write_str("space must be from 0 to 1"),
            Self::SettingOutOfRange(setting) => {
                let (lowest, highest) = setting.range();
                write!(formatter, "{} must be from {lowest} to {highest}", setting.name())
            }
            Self::TooManyPending => {
                write!(formatter, "no more than {MAX_PENDING_COMMANDS} commands can wait at once")
            }
        }
    }
}

impl core::error::Error for CommandError {}

impl Command {
    /// Checks every number, so nothing after this has to.
    pub(crate) fn check(&self) -> Result<(), CommandError> {
        if let Self::Start { layer, .. }
        | Self::SetLevel { layer, .. }
        | Self::Set { layer, .. }
        | Self::Stop { layer } = *self
            && layer >= MAX_LAYERS
        {
            return Err(CommandError::NoSuchLayer);
        }
        match *self {
            Self::Start { sound, level, .. } => {
                check(level, CommandError::LevelOutOfRange)?;
                sound.settings().try_for_each(|(setting, value)| setting.check(value))
            }
            Self::SetLevel { level, .. } => check(level, CommandError::LevelOutOfRange),
            Self::SetVolume { volume } => check(volume, CommandError::VolumeOutOfRange),
            Self::SetSpace { space } => check(space, CommandError::SpaceOutOfRange),
            Self::Set { setting, value, .. } => setting.check(value),
            Self::Stop { .. } => Ok(()),
        }
    }
}

impl Setting {
    /// Every setting there is.
    pub const ALL: [Self; 20] = [
        Self::Hertz,
        Self::Intensity,
        Self::Distance,
        Self::Count,
        Self::Temperature,
        Self::Brightness,
        Self::Swell,
        Self::Strength,
        Self::Gustiness,
        Self::Size,
        Self::Flow,
        Self::Crackle,
        Self::Speed,
        Self::Key,
        Self::Warmth,
        Self::Movement,
        Self::Pace,
        Self::Scale,
        Self::Pan,
        Self::Echo,
    ];

    /// What the setting is called in Python and JavaScript.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Hertz => "hertz",
            Self::Intensity => "intensity",
            Self::Distance => "distance",
            Self::Count => "count",
            Self::Temperature => "temperature",
            Self::Brightness => "brightness",
            Self::Swell => "swell",
            Self::Strength => "strength",
            Self::Gustiness => "gustiness",
            Self::Size => "size",
            Self::Flow => "flow",
            Self::Crackle => "crackle",
            Self::Speed => "speed",
            Self::Key => "key",
            Self::Warmth => "warmth",
            Self::Movement => "movement",
            Self::Pace => "pace",
            Self::Scale => "scale",
            Self::Pan => "pan",
            Self::Echo => "echo",
        }
    }

    const fn range(self) -> (f32, f32) {
        match self {
            Self::Hertz => (20.0, 20_000.0),
            Self::Pan => (-1.0, 1.0),
            Self::Count => (1.0, MAX_CRICKETS as f32),
            Self::Temperature => (10.0, 35.0),
            Self::Key => (0.0, 11.0),
            Self::Scale => (0.0, LAST_SCALE),
            _ => (0.0, 1.0),
        }
    }

    fn check(self, value: f32) -> Result<(), CommandError> {
        let (lowest, highest) = self.range();
        // NaN is in no range.
        if (lowest..=highest).contains(&value) {
            Ok(())
        } else {
            Err(CommandError::SettingOutOfRange(self))
        }
    }
}

/// Refuses anything that is not from 0 to 1, and so NaN too.
fn check(value: f32, error: CommandError) -> Result<(), CommandError> {
    if (0.0..=1.0).contains(&value) { Ok(()) } else { Err(error) }
}
