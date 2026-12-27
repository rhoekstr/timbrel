//! What a host can ask the engine to do.

use core::fmt;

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
    /// Rain that never repeats. Both settings run from 0 to 1.
    Rain {
        /// From a few separate drops to a downpour.
        intensity: f32,
        /// From all around you to far away: softer, duller, and no single drops.
        distance: f32,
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
}

/// One instruction for the engine.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum Command {
    /// Fades a sound in on a layer over 1.5 seconds.
    ///
    /// If the layer is already playing this kind of sound, even while fading out,
    /// it carries on and glides to the new level and settings. If it is playing a
    /// different kind, the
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
    /// second. Does nothing if the layer's sound has no such setting.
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
    /// The pitch is not between 20 and 20,000 Hz.
    PitchOutOfRange,
    /// The intensity or distance is not between 0 and 1.
    SettingOutOfRange,
    /// Too many commands are already waiting.
    TooManyPending,
}

impl fmt::Display for CommandError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoSuchLayer => write!(formatter, "layer must be from 0 to {}", MAX_LAYERS - 1),
            Self::LevelOutOfRange => formatter.write_str("level must be from 0 to 1"),
            Self::PitchOutOfRange => formatter.write_str("pitch must be from 20 to 20,000 Hz"),
            Self::SettingOutOfRange => {
                formatter.write_str("intensity and distance must be from 0 to 1")
            }
            Self::TooManyPending => {
                write!(formatter, "no more than {MAX_PENDING_COMMANDS} commands can wait at once")
            }
        }
    }
}

impl core::error::Error for CommandError {}

impl Command {
    /// Checks every number, so nothing after this has to. NaN fails both range checks.
    pub(crate) fn check(&self) -> Result<(), CommandError> {
        let (layer, level) = match *self {
            Self::Start { layer, level, .. } | Self::SetLevel { layer, level } => (layer, level),
            Self::Set { layer, .. } | Self::Stop { layer } => (layer, 0.0),
        };
        if layer >= MAX_LAYERS {
            return Err(CommandError::NoSuchLayer);
        }
        if !(0.0..=1.0).contains(&level) {
            return Err(CommandError::LevelOutOfRange);
        }
        match *self {
            Self::Start { sound: Sound::Tone { hertz }, .. } => Setting::Hertz.check(hertz),
            Self::Start { sound: Sound::Rain { intensity, distance }, .. } => {
                Setting::Intensity.check(intensity)?;
                Setting::Distance.check(distance)
            }
            Self::Set { setting, value, .. } => setting.check(value),
            _ => Ok(()),
        }
    }
}

impl Setting {
    fn check(self, value: f32) -> Result<(), CommandError> {
        let (range, error) = match self {
            Self::Hertz => (20.0..=20_000.0, CommandError::PitchOutOfRange),
            Self::Intensity | Self::Distance => (0.0..=1.0, CommandError::SettingOutOfRange),
        };
        if range.contains(&value) { Ok(()) } else { Err(error) }
    }
}
