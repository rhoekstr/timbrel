//! Songs for [Timbrel](timbrel).
//!
//! A [`Song`] is a file of notes, counted in beats. A [`Player`] turns them into commands and
//! sends each to the engine just in time, as any app could. The engine knows nothing of songs.
//!
//! ```
//! use timbrel::{BLOCK_FRAMES, Engine};
//! use timbrel_notes::{Player, Song};
//!
//! let song: Song = r#"{
//!     "format": "timbrel-song/0.1",
//!     "tempo": 120,
//!     "parts": [{ "sound": "piano", "notes": [
//!         { "pitch": "C4" }, { "pitch": "E4" }, { "pitch": "C4 E4 G4", "beats": 2 }
//!     ] }]
//! }"#.parse()?;
//!
//! let mut engine = Box::new(const { Engine::new(7) });
//! let mut player = Player::start(&song, 0, 1.0, &mut engine)?;
//! let (mut left, mut right) = ([0.0; BLOCK_FRAMES], [0.0; BLOCK_FRAMES]);
//! while !player.is_done() {
//!     player.send(&mut engine);
//!     engine.render(&mut left, &mut right);
//!     // Hand the samples to the speaker here.
//! }
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! The same song gives the same samples everywhere. Nothing here uses the system's `sin` or
//! `powf`, which differ between platforms.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod clock;
mod expression;
mod pitch;
mod player;
mod song;

pub use pitch::is_pitch;
pub use player::Player;
pub use song::{
    FORMAT, LONGEST_FILE, LONGEST_IN_BEATS, Loudness, MOST_NOTES, Note, Part, Song, SongError,
    TempoChange,
};
