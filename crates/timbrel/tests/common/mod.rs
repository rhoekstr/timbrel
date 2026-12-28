//! Sounds as the tests write them down.

use timbrel::Command;

/// What a sound is called, and its settings.
pub type Sound = (&'static str, &'static [(&'static str, f32)]);

/// A sound with settings that are worked out in a test. They stay until all tests are over.
pub fn sound(name: &'static str, settings: &[(&'static str, f32)]) -> Sound {
    (name, Box::leak(settings.into()))
}

/// The command that starts a sound.
pub fn begin(layer: usize, (sound, settings): Sound, level: f32) -> Command<'static> {
    Command::Start { layer, sound, settings, level }
}
