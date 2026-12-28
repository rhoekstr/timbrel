//! Sheet music in a web page: MusicXML goes in and a song file comes out, or the other way round.
//!
//! This is a module of its own, so that a page without sheet music never loads it.
//! `web/musicxml.js` calls it.

use std::cell::RefCell;

use serde::Serialize;
use timbrel_musicxml::{ReadScore, WrittenScore};
use timbrel_notes::{Song, SongError};

thread_local! {
    /// The file on its way in, and then the answer on its way out.
    static TEXT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// What `web/musicxml.js` returns.
#[derive(Serialize)]
struct Answer {
    file: String,
    left_out: Vec<String>,
}

/// Makes room for a file of `length` bytes, and says where it goes.
#[unsafe(no_mangle)]
extern "C" fn room_for(length: usize) -> *mut u8 {
    TEXT.with_borrow_mut(|text| {
        text.clear();
        text.resize(length, 0);
        text.as_mut_ptr()
    })
}

/// Turns the sheet music that was put there into a song. Then the text is an [`Answer`] as JSON,
/// or, if this returns 0, what is wrong with it.
#[unsafe(no_mangle)]
extern "C" fn read_score() -> u32 {
    answer(|xml| {
        let ReadScore { song, left_out } =
            timbrel_musicxml::read(xml).map_err(|error| error.to_string())?;
        Ok(Answer { file: song.to_string(), left_out })
    })
}

/// Turns the song that was put there into sheet music, and answers as [`read_score`] does.
#[unsafe(no_mangle)]
extern "C" fn write_score() -> u32 {
    answer(|file| {
        let song: Song = file.parse().map_err(|error: SongError| error.to_string())?;
        let WrittenScore { xml, left_out } =
            timbrel_musicxml::write(&song).map_err(|error| error.to_string())?;
        Ok(Answer { file: xml, left_out })
    })
}

/// Where the answer is.
#[unsafe(no_mangle)]
extern "C" fn text() -> *const u8 {
    TEXT.with_borrow(|text| text.as_ptr())
}

/// How many bytes of it there are.
#[unsafe(no_mangle)]
extern "C" fn length() -> usize {
    TEXT.with_borrow(Vec::len)
}

fn answer(convert: impl Fn(&str) -> Result<Answer, String>) -> u32 {
    TEXT.with_borrow_mut(|text| {
        let answer = std::str::from_utf8(text)
            .map_err(|error| error.to_string())
            .and_then(convert)
            .and_then(|answer| serde_json::to_vec(&answer).map_err(|error| error.to_string()));
        let is_right = answer.is_ok();
        *text = answer.unwrap_or_else(String::into_bytes);
        is_right.into()
    })
}
