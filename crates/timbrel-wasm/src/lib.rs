//! The web side of Timbrel: plain functions that a page or a worklet can call.
//!
//! Each copy of this module holds one engine. Frame numbers arrive as `f64`,
//! JavaScript's own number type, which is exact far past any real length.
//! Commands return 0 when accepted, or a code that `web/engine.js` explains.
#![cfg_attr(target_arch = "wasm32", no_std)]

use core::cell::UnsafeCell;
use core::fmt::{self, Write};

use timbrel::{BLOCK_FRAMES, Command, CommandError, Engine, MAX_SCENE_BYTES, Setting, Sound};

#[cfg(target_feature = "atomics")]
compile_error!("the engine is not shared safely between threads, so build without them");

struct Module {
    engine: Engine,
    left: [f32; BLOCK_FRAMES],
    right: [f32; BLOCK_FRAMES],
}

struct SingleThreaded<T>(UnsafeCell<T>);

// SAFETY: this module is built without threads or shared memory, so only one
// thread can ever reach it.
unsafe impl<T> Sync for SingleThreaded<T> {}

/// Holds a scene file on its way in, or the reason it was refused on its way out. A file that
/// is one byte too big still fits, so that the engine can say so.
static LETTERS: SingleThreaded<[u8; MAX_SCENE_BYTES + 1]> =
    SingleThreaded(UnsafeCell::new([0; MAX_SCENE_BYTES + 1]));

static MODULE: SingleThreaded<Module> = SingleThreaded(UnsafeCell::new(Module {
    engine: Engine::new(0),
    left: [0.0; BLOCK_FRAMES],
    right: [0.0; BLOCK_FRAMES],
}));

fn with_module<T>(use_it: impl FnOnce(&mut Module) -> T) -> T {
    // SAFETY: there is one thread, and no exported function calls another, so
    // this is the only reference while it lasts.
    use_it(unsafe { &mut *MODULE.0.get() })
}

fn schedule(at: f64, command: Command) -> u32 {
    match with_module(|module| module.engine.schedule(at as u64, command)) {
        Ok(()) => 0,
        Err(CommandError::NoSuchLayer) => 1,
        Err(CommandError::LevelOutOfRange) => 2,
        Err(CommandError::TooManyPending) => 3,
        Err(CommandError::VolumeOutOfRange) => 4,
        Err(CommandError::SpaceOutOfRange) => 5,
        Err(CommandError::KeyOutOfRange) => 6,
        Err(CommandError::ScaleOutOfRange) => 7,
        Err(CommandError::SettingOutOfRange(setting)) => 8 + setting as u32,
    }
}

/// Starts over with a fresh, silent engine.
#[unsafe(no_mangle)]
extern "C" fn reset(seed: f64) {
    with_module(|module| module.engine = Engine::new(seed as u64));
}

/// Where to put a scene file before calling `open_scene`, and where to find its answer.
#[unsafe(no_mangle)]
extern "C" fn letters() -> *mut u8 {
    LETTERS.0.get().cast()
}

/// Starts over with an engine that plays the scene file in `letters`, which is `length` bytes
/// long. Returns 0, or if it refuses the file, how many letters of plain ASCII say why.
#[unsafe(no_mangle)]
extern "C" fn open_scene(length: usize) -> usize {
    // SAFETY: there is one thread, and no exported function calls another, so
    // this is the only reference while it lasts.
    let letters = unsafe { &mut *LETTERS.0.get() };
    let file = &letters[..length.min(letters.len())];
    match Engine::from_scene(file) {
        Ok(engine) => {
            with_module(|module| module.engine = engine);
            0
        }
        Err(error) => {
            let mut answer = Answer { letters, length: 0 };
            // An answer that ran out of room would still say something.
            let _ = write!(answer, "{error}");
            answer.length
        }
    }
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

/// Makes a function that starts each sound. It takes the sound's settings in this order,
/// between the layer and the level.
macro_rules! starts {
    ($($start:ident: $sound:ident { $($setting:ident),* })*) => {$(
        #[unsafe(no_mangle)]
        extern "C" fn $start(at: f64, layer: usize, $($setting: f32,)* level: f32) -> u32 {
            schedule(at, Command::Start { layer, sound: Sound::$sound { $($setting),* }, level })
        }
    )*};
}

starts! {
    start_tone: Tone { hertz }
    start_noise: Noise {}
    start_rain: Rain { intensity, distance }
    start_crickets: Crickets { count, temperature }
    start_brown_noise: BrownNoise { brightness, swell }
    start_wind: Wind { strength, gustiness }
    start_surf: Surf { size }
    start_stream: Stream { flow }
    start_fire: Fire { size, crackle }
    start_fan: Fan { speed }
    start_drone: Drone { warmth, movement }
    start_chimes: Chimes { pace, size }
    start_strings: Strings { tune, tempo, melody, touch, timing }
}

/// `setting` is a place in [`Setting::ALL`], which `web/engine.js` repeats.
#[unsafe(no_mangle)]
extern "C" fn set(at: f64, layer: usize, setting: usize, value: f32) -> u32 {
    schedule(at, Command::Set { layer, setting: Setting::ALL[setting], value })
}

#[unsafe(no_mangle)]
extern "C" fn set_level(at: f64, layer: usize, level: f32) -> u32 {
    schedule(at, Command::SetLevel { layer, level })
}

#[unsafe(no_mangle)]
extern "C" fn stop(at: f64, layer: usize) -> u32 {
    schedule(at, Command::Stop { layer })
}

#[unsafe(no_mangle)]
extern "C" fn set_volume(at: f64, volume: f32) -> u32 {
    schedule(at, Command::SetVolume { volume })
}

#[unsafe(no_mangle)]
extern "C" fn set_space(at: f64, space: f32) -> u32 {
    schedule(at, Command::SetSpace { space })
}

#[unsafe(no_mangle)]
extern "C" fn set_key(at: f64, key: f32) -> u32 {
    schedule(at, Command::SetKey { key })
}

#[unsafe(no_mangle)]
extern "C" fn set_scale(at: f64, scale: f32) -> u32 {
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
