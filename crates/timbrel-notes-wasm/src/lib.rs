//! Songs in a web page: a song file goes in, and the commands that play it come out.
//!
//! This is a module of its own, apart from the engine, so that a page without songs never loads
//! it. `web/notes.js` calls it.

use std::cell::RefCell;

use serde::Serialize;
use timbrel::Command;
use timbrel_notes::{Player, Song, SongError};

thread_local! {
    /// The file on its way in, and then the answer on its way out.
    static TEXT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// A command as `Engine.send` in `web/engine.js` takes it.
#[derive(Serialize)]
struct Sent<'a> {
    at: u64,
    #[serde(flatten)]
    action: Action<'a>,
}

#[derive(Serialize)]
#[serde(tag = "do", rename_all = "snake_case")]
enum Action<'a> {
    Start { layer: usize, sound: &'a str, level: f32 },
    Set { layer: usize, setting: &'a str, value: f32 },
    PlayNote { layer: usize, hertz: f32, force: f32, seconds: f32 },
    Stop { layer: usize },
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

/// Reads the song that was put there. Then the text is its commands as JSON, with frames counted
/// from its start, or, if this returns 0, what is wrong with it.
#[unsafe(no_mangle)]
extern "C" fn read_song(first_layer: usize) -> u32 {
    TEXT.with_borrow_mut(|text| {
        let answer = commands(text, first_layer);
        let is_song = answer.is_ok();
        *text = answer.unwrap_or_else(String::into_bytes);
        is_song.into()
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

fn commands(file: &[u8], first_layer: usize) -> Result<Vec<u8>, String> {
    let file = std::str::from_utf8(file).map_err(|error| error.to_string())?;
    let song: Song = file.parse().map_err(|error: SongError| error.to_string())?;
    let player = Player::new(&song, first_layer, 0).map_err(|error| error.to_string())?;
    let sent: Vec<_> =
        player.commands().map(|(at, command)| Sent { at, action: action(command) }).collect();
    serde_json::to_vec(&sent).map_err(|error| error.to_string())
}

fn action(command: Command<'_>) -> Action<'_> {
    match command {
        Command::Start { layer, sound, level, .. } => Action::Start { layer, sound, level },
        Command::Set { layer, setting, value } => Action::Set { layer, setting, value },
        Command::PlayNote { layer, hertz, force, seconds } => {
            Action::PlayNote { layer, hertz, force, seconds }
        }
        Command::Stop { layer } => Action::Stop { layer },
        other => unreachable!("a song never sends {other:?}"),
    }
}
