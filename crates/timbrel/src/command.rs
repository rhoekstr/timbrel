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
}

/// One instruction for the engine.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum Command {
    /// Fades a sound in on a layer over 1.5 seconds.
    ///
    /// If the layer is already playing this exact sound, even while fading out,
    /// it carries on at the new level. If it is playing a different sound, the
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
    /// Too many commands are already waiting.
    TooManyPending,
}

impl fmt::Display for CommandError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoSuchLayer => write!(formatter, "layer must be from 0 to {}", MAX_LAYERS - 1),
            Self::LevelOutOfRange => formatter.write_str("level must be from 0 to 1"),
            Self::PitchOutOfRange => formatter.write_str("pitch must be from 20 to 20,000 Hz"),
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
            Self::Stop { layer } => (layer, 0.0),
        };
        if layer >= MAX_LAYERS {
            return Err(CommandError::NoSuchLayer);
        }
        if !(0.0..=1.0).contains(&level) {
            return Err(CommandError::LevelOutOfRange);
        }
        if let Self::Start { sound: Sound::Tone { hertz }, .. } = *self
            && !(20.0..=20_000.0).contains(&hertz)
        {
            return Err(CommandError::PitchOutOfRange);
        }
        Ok(())
    }
}
