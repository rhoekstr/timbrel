//! The web side of Timbrel: plain functions that a page or a worklet can call.
//!
//! Each copy of this module holds one engine. Frame numbers arrive as `f64`,
//! JavaScript's own number type, which is exact far past any real length.
//! Text goes in and out through `letters`. Whatever can be refused returns 0 if it was
//! accepted, or how many letters of plain ASCII there say why it was not.
#![cfg_attr(target_arch = "wasm32", no_std)]

use core::cell::UnsafeCell;
use core::fmt::{self, Display, Write};
use core::str::from_utf8;

use timbrel::{
    BLOCK_FRAMES, Command, CommandError, MAX_FILE_BYTES, MAX_SETTINGS, USUAL_LAYERS, USUAL_SOUNDS,
};

#[cfg(target_feature = "atomics")]
compile_error!("the engine is not shared safely between threads, so build without them");

/// How many layers and sounds there is room for. `scripts/build-small.sh` shows how to ask for
/// others as it is built.
const LAYERS: usize = number_or(option_env!("TIMBREL_LAYERS"), USUAL_LAYERS);
const SOUNDS: usize = number_or(option_env!("TIMBREL_SOUNDS"), USUAL_SOUNDS);

type Engine = timbrel::Engine<LAYERS, SOUNDS>;

const fn number_or(text: Option<&str>, usual: usize) -> usize {
    let Some(text) = text else { return usual };
    match usize::from_str_radix(text, 10) {
        Ok(number) => number,
        Err(_) => panic!("TIMBREL_LAYERS and TIMBREL_SOUNDS have to be whole numbers"),
    }
}

struct Module {
    engine: Engine,
    left: [f32; BLOCK_FRAMES],
    right: [f32; BLOCK_FRAMES],
}

struct SingleThreaded<T>(UnsafeCell<T>);

// SAFETY: this module is built without threads or shared memory, so only one
// thread can ever reach it.
unsafe impl<T> Sync for SingleThreaded<T> {}

/// Holds a file or some names on their way in, or the reason for a refusal on its way out. A file
/// that is one byte too big still fits, so that the engine can say so.
static LETTERS: SingleThreaded<[u8; MAX_FILE_BYTES + 1]> =
    SingleThreaded(UnsafeCell::new([0; MAX_FILE_BYTES + 1]));

static MODULE: SingleThreaded<Module> = SingleThreaded(UnsafeCell::new(Module {
    engine: Engine::with_seed(0),
    left: [0.0; BLOCK_FRAMES],
    right: [0.0; BLOCK_FRAMES],
}));

fn with_module<T>(use_it: impl FnOnce(&mut Module) -> T) -> T {
    // SAFETY: there is one thread, and no exported function calls another, so
    // this is the only reference while it lasts.
    use_it(unsafe { &mut *MODULE.0.get() })
}

/// Uses the engine with the first `length` bytes in `letters`, and leaves the reason there if it
/// refuses.
fn with_letters<E: Display>(
    length: usize,
    use_them: impl FnOnce(&mut Engine, &[u8]) -> Result<(), E>,
) -> usize {
    // SAFETY: there is one thread, and no exported function calls another, so
    // this is the only reference while it lasts.
    let letters = unsafe { &mut *LETTERS.0.get() };
    let given = &letters[..length.min(letters.len())];
    let Err(error) = with_module(|module| use_them(&mut module.engine, given)) else { return 0 };
    let mut answer = Answer { letters, length: 0 };
    // An answer that ran out of room would still say something.
    let _ = write!(answer, "{error}");
    answer.length
}

fn schedule(at: f64, command: Command<'_>) -> usize {
    with_letters(0, |engine, _| engine.schedule(at as u64, command))
}

/// Starts over, silent. Only the sounds that were added stay.
#[unsafe(no_mangle)]
extern "C" fn reset(seed: f64) {
    with_module(|module| module.engine.start_over(seed as u64));
}

/// How many layers there are.
#[unsafe(no_mangle)]
extern "C" fn layers() -> usize {
    LAYERS
}

/// How many more commands can wait for a later frame.
#[unsafe(no_mangle)]
extern "C" fn room() -> usize {
    with_module(|module| module.engine.room())
}

/// Where to put text before calling what needs it, and where to find the answer.
#[unsafe(no_mangle)]
extern "C" fn letters() -> *mut u8 {
    LETTERS.0.get().cast()
}

/// Starts over with the scene file in `letters`, which is `length` bytes long.
#[cfg(feature = "scenes")]
#[unsafe(no_mangle)]
extern "C" fn open_scene(length: usize) -> usize {
    with_letters(length, |engine, file| engine.open_scene(file))
}

/// Reads the sound file in `letters`, which is `length` bytes long.
#[unsafe(no_mangle)]
extern "C" fn add_sound(length: usize) -> usize {
    with_letters(length, |engine, file| engine.add_sound(file))
}

struct Answer<'a> {
    letters: &'a mut [u8],
    length: usize,
}

impl Write for Answer<'_> {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        let room = self.letters.get_mut(self.length..).unwrap_or_default();
        room.get_mut(..text.len()).ok_or(fmt::Error)?.copy_from_slice(text.as_bytes());
        self.length += text.len();
        Ok(())
    }
}

/// The settings that every sound has: pan, distance, echo and loop.
const PLACE_SETTINGS: usize = 4;

/// Reads the name of a sound from the first line, and one setting from each line after that: its
/// name, a space and the value.
fn with_sound(
    text: &[u8],
    use_it: impl FnOnce(&str, &[(&str, f32)]) -> Result<(), CommandError>,
) -> Result<(), CommandError> {
    let mut lines = from_utf8(text).unwrap_or_default().lines();
    let sound = lines.next().unwrap_or_default();
    // One more than a sound can have, so that the engine sees a name it does not know.
    let mut settings = [("", 0.0); MAX_SETTINGS + PLACE_SETTINGS + 1];
    let mut count = 0;
    for (setting, line) in settings.iter_mut().zip(lines) {
        let (name, value) = line.split_once(' ').unwrap_or((line, ""));
        // Through 64 bits, as JavaScript rounds. Anything else is not a number, and refused.
        *setting = (name, value.parse::<f64>().unwrap_or(f64::NAN) as f32);
        count += 1;
    }
    use_it(sound, &settings[..count])
}

/// Starts the sound in `letters`, as `with_sound` reads it.
#[unsafe(no_mangle)]
extern "C" fn start(at: f64, layer: usize, level: f32, length: usize) -> usize {
    with_letters(length, |engine, text| {
        with_sound(text, |sound, settings| {
            engine.schedule(at as u64, Command::Start { layer, sound, settings, level })
        })
    })
}

/// Checks an instrument in the same way, and starts nothing.
#[unsafe(no_mangle)]
extern "C" fn check_instrument(layer: usize, level: f32, length: usize) -> usize {
    with_letters(length, |engine, text| {
        with_sound(text, |sound, settings| engine.check_instrument(layer, sound, settings, level))
    })
}

/// Changes the setting whose name is in `letters`.
#[unsafe(no_mangle)]
extern "C" fn set(at: f64, layer: usize, value: f32, length: usize) -> usize {
    with_letters(length, |engine, name| {
        let setting = from_utf8(name).unwrap_or_default();
        engine.schedule(at as u64, Command::Set { layer, setting, value })
    })
}

#[unsafe(no_mangle)]
extern "C" fn set_level(at: f64, layer: usize, level: f32) -> usize {
    schedule(at, Command::SetLevel { layer, level })
}

#[unsafe(no_mangle)]
extern "C" fn play_note(at: f64, layer: usize, hertz: f32, force: f32, seconds: f32) -> usize {
    schedule(at, Command::PlayNote { layer, hertz, force, seconds })
}

#[unsafe(no_mangle)]
extern "C" fn stop(at: f64, layer: usize) -> usize {
    schedule(at, Command::Stop { layer })
}

#[unsafe(no_mangle)]
extern "C" fn set_fade(at: f64, seconds: f32) -> usize {
    schedule(at, Command::SetFade { seconds })
}

#[unsafe(no_mangle)]
extern "C" fn set_volume(at: f64, volume: f32) -> usize {
    schedule(at, Command::SetVolume { volume })
}

#[unsafe(no_mangle)]
extern "C" fn set_space(at: f64, space: f32) -> usize {
    schedule(at, Command::SetSpace { space })
}

#[unsafe(no_mangle)]
extern "C" fn set_key(at: f64, key: f32) -> usize {
    schedule(at, Command::SetKey { key })
}

#[unsafe(no_mangle)]
extern "C" fn set_scale(at: f64, scale: f32) -> usize {
    schedule(at, Command::SetScale { scale })
}

/// Renders one block into the memory that `left` and `right` point to.
#[unsafe(no_mangle)]
extern "C" fn render() {
    with_module(|module| module.engine.render(&mut module.left, &mut module.right));
}

#[unsafe(no_mangle)]
extern "C" fn left() -> *const f32 {
    with_module(|module| module.left.as_ptr())
}

#[unsafe(no_mangle)]
extern "C" fn right() -> *const f32 {
    with_module(|module| module.right.as_ptr())
}

#[unsafe(no_mangle)]
extern "C" fn broken_layers() -> u32 {
    with_module(|module| module.engine.broken_layers())
}

#[unsafe(no_mangle)]
extern "C" fn refused_starts() -> u32 {
    with_module(|module| module.engine.refused_starts())
}

#[cfg(target_arch = "wasm32")]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    core::arch::wasm32::unreachable()
}
