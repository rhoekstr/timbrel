//! The web side of Timbrel: plain functions that a page or a worklet can call.
//!
//! Each copy of this module holds one engine. Frame numbers arrive as `f64`,
//! JavaScript's own number type, which is exact far past any real length.
//! Commands return 0 when accepted, or a code that `web/engine.js` explains.
#![cfg_attr(target_arch = "wasm32", no_std)]

use core::cell::UnsafeCell;

use timbrel::{BLOCK_FRAMES, Command, CommandError, Engine, Setting, Sound};

#[cfg(target_feature = "atomics")]
compile_error!("the engine is not shared safely between threads, so build without them");

struct Module {
    engine: Engine,
    left: [f32; BLOCK_FRAMES],
    right: [f32; BLOCK_FRAMES],
}

struct SingleThreaded(UnsafeCell<Module>);

// SAFETY: this module is built without threads or shared memory, so only one
// thread can ever reach it.
unsafe impl Sync for SingleThreaded {}

static MODULE: SingleThreaded = SingleThreaded(UnsafeCell::new(Module {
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
        Err(CommandError::SettingOutOfRange(setting)) => 6 + setting as u32,
    }
}

/// Starts over with a fresh, silent engine.
#[unsafe(no_mangle)]
extern "C" fn reset(seed: f64) {
    with_module(|module| module.engine = Engine::new(seed as u64));
}

#[unsafe(no_mangle)]
extern "C" fn start_tone(at: f64, layer: usize, hertz: f32, level: f32) -> u32 {
    schedule(at, Command::Start { layer, sound: Sound::Tone { hertz }, level })
}

#[unsafe(no_mangle)]
extern "C" fn start_noise(at: f64, layer: usize, level: f32) -> u32 {
    schedule(at, Command::Start { layer, sound: Sound::Noise, level })
}

#[unsafe(no_mangle)]
extern "C" fn start_rain(at: f64, layer: usize, intensity: f32, distance: f32, level: f32) -> u32 {
    schedule(at, Command::Start { layer, sound: Sound::Rain { intensity, distance }, level })
}

#[unsafe(no_mangle)]
extern "C" fn start_crickets(
    at: f64,
    layer: usize,
    count: f32,
    temperature: f32,
    level: f32,
) -> u32 {
    schedule(at, Command::Start { layer, sound: Sound::Crickets { count, temperature }, level })
}

#[unsafe(no_mangle)]
extern "C" fn start_brown_noise(
    at: f64,
    layer: usize,
    brightness: f32,
    swell: f32,
    level: f32,
) -> u32 {
    schedule(at, Command::Start { layer, sound: Sound::BrownNoise { brightness, swell }, level })
}

#[unsafe(no_mangle)]
extern "C" fn start_wind(at: f64, layer: usize, strength: f32, gustiness: f32, level: f32) -> u32 {
    schedule(at, Command::Start { layer, sound: Sound::Wind { strength, gustiness }, level })
}

#[unsafe(no_mangle)]
extern "C" fn start_surf(at: f64, layer: usize, size: f32, level: f32) -> u32 {
    schedule(at, Command::Start { layer, sound: Sound::Surf { size }, level })
}

#[unsafe(no_mangle)]
extern "C" fn start_stream(at: f64, layer: usize, flow: f32, level: f32) -> u32 {
    schedule(at, Command::Start { layer, sound: Sound::Stream { flow }, level })
}

#[unsafe(no_mangle)]
extern "C" fn start_fire(at: f64, layer: usize, size: f32, crackle: f32, level: f32) -> u32 {
    schedule(at, Command::Start { layer, sound: Sound::Fire { size, crackle }, level })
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
