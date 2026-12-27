//! What a host can ask the engine to do.

use core::fmt;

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
}

/// Something about a sound that can change while it plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Setting {
    /// The pitch of a tone, from 20 to 20,000 Hz.
    Hertz,
    /// How hard rain falls, from 0 to 1.
    Intensity,
    /// How far away rain is, from 0 to 1.
    Distance,
    /// How many crickets there are, from 1 to 24.
    Count,
    /// How warm the crickets' night is, from 10 to 35 degrees Celsius.
    Temperature,
    /// How bright brown noise is, from 0 to 1.
    Brightness,
    /// How much brown noise rises and falls in waves, from 0 to 1.
    Swell,
}

/// One instruction for the engine.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum Command {
    /// Fades a sound in on a layer over 1.5 seconds.
    ///
    /// If the layer is already playing this kind of sound, even while fading out,
    /// it carries on. Its level glides to the new one over 1.5 seconds, and its
    /// settings over a quarter of a second. If it is playing a different kind, the
    /// start is ignored and counted in [`Engine::refused_starts`](crate::Engine::refused_starts).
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
    /// second, except that each cricket takes up a new temperature at its next chirp.
    /// Does nothing if the layer's sound has no such setting.
    Set {
        /// Which layer, counting from 0.
        layer: usize,
        /// What to change.
        setting: Setting,
        /// The new value, in the range that the setting allows.
        value: f32,
    },
    /// Fades a layer out over 1.5 seconds, then frees it.
    Stop {
        /// Which layer, counting from 0.
        layer: usize,
    },
}

/// Why the engine turned a command down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandError {
    /// The layer number is too high.
    NoSuchLayer,
    /// The level is not between 0 and 1.
    LevelOutOfRange,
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
        let (Self::Start { layer, .. }
        | Self::SetLevel { layer, .. }
        | Self::Set { layer, .. }
        | Self::Stop { layer }) = *self;
        if layer >= MAX_LAYERS {
            return Err(CommandError::NoSuchLayer);
        }
        match *self {
            Self::Start { sound, level, .. } => {
                check_level(level)?;
                match sound {
                    Sound::Tone { hertz } => Setting::Hertz.check(hertz),
                    Sound::Noise => Ok(()),
                    Sound::Rain { intensity, distance } => {
                        Setting::Intensity.check(intensity)?;
                        Setting::Distance.check(distance)
                    }
                    Sound::Crickets { count, temperature } => {
                        Setting::Count.check(count)?;
                        Setting::Temperature.check(temperature)
                    }
                    Sound::BrownNoise { brightness, swell } => {
                        Setting::Brightness.check(brightness)?;
                        Setting::Swell.check(swell)
                    }
                }
            }
            Self::SetLevel { level, .. } => check_level(level),
            Self::Set { setting, value, .. } => setting.check(value),
            Self::Stop { .. } => Ok(()),
        }
    }
}

impl Setting {
    /// Every setting there is.
    pub const ALL: [Self; 7] = [
        Self::Hertz,
        Self::Intensity,
        Self::Distance,
        Self::Count,
        Self::Temperature,
        Self::Brightness,
        Self::Swell,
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
        }
    }

    const fn range(self) -> (f32, f32) {
        match self {
            Self::Hertz => (20.0, 20_000.0),
            Self::Intensity | Self::Distance | Self::Brightness | Self::Swell => (0.0, 1.0),
            Self::Count => (1.0, MAX_CRICKETS as f32),
            Self::Temperature => (10.0, 35.0),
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

fn check_level(level: f32) -> Result<(), CommandError> {
    if (0.0..=1.0).contains(&level) { Ok(()) } else { Err(CommandError::LevelOutOfRange) }
}
