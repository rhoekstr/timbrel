//! Turns sheet music into songs for [Timbrel](timbrel_notes), and songs into sheet music.
//!
//! The files are MusicXML 4.0, which nearly every program for sheet music can open and save.
//!
//! ```
//! let song = r#"{
//!     "format": "timbrel-song/0.1",
//!     "tempo": 96,
//!     "parts": [{ "sound": "flute", "settings": { "vibrato": 0.2 }, "notes": [
//!         { "pitch": "C4", "slur": true }, { "pitch": "E4", "beats": 5 }
//!     ] }]
//! }"#;
//! let sheet = timbrel_musicxml::write(&song.parse()?)?;
//! assert_eq!(sheet.left_out, ["part 1: the setting vibrato"]);
//!
//! let read = timbrel_musicxml::read(&sheet.xml)?;
//! assert_eq!(read.song.parts[0].notes[1].beats, 5.0);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! Neither kind of file can say all that the other can. What did not fit is in `left_out`, in
//! words that can be shown to a person.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod instruments;
mod left_out;
mod reader;
mod repeats;
mod tones;
mod writer;

pub use reader::{ReadError, ReadScore, read};
pub use writer::{WrittenScore, write};

/// How finely time is counted: this many to a beat. A beat in up to 16 equal parts comes out exact,
/// and so do hundredths.
const TICKS: i64 = 3_603_600;

fn beats(ticks: i64) -> f64 {
    ticks as f64 / TICKS as f64
}
