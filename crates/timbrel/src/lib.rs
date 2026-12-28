//! Makes sound from code instead of playing recordings.
//!
//! An [`Engine`] has 16 layers, and each plays one sound. Every sound has a level, a
//! place from left to right and near to far, and a share of one echo. It can go on without
//! ever repeating, or loop. Sounds that play notes share one key and one scale.
//!
//! Each sound is a file of settings and formulas. Those in [`BUILT_IN_SOUNDS`] come with the crate,
//! and [`Engine::add_sound`] reads yours. `docs/SOUNDS.md` in the repository says how to write one.
//!
//! [`Engine::open_scene`] opens a file with a seed and the sounds to start with.
//!
//! The same seed and the same commands give the same samples, bit for bit, on
//! every platform. The crate has no standard library, which guards two promises:
//!
//! - **The same bits everywhere.** The system's `sin`, `exp` and fused multiply-add,
//!   which differ between platforms, do not compile here.
//! - **No allocation while rendering.** The WebAssembly build has no allocator, so
//!   code that allocates fails to link there.
//!
//! ```
//! use timbrel::{BLOCK_FRAMES, Command, Engine};
//!
//! let mut engine = Box::new(const { Engine::new(7) });
//! let settings = &[("hertz", 220.0)];
//! engine.schedule(0, Command::Start { layer: 0, sound: "tone", settings, level: 0.5 })?;
//!
//! let (mut left, mut right) = ([0.0; BLOCK_FRAMES], [0.0; BLOCK_FRAMES]);
//! engine.render(&mut left, &mut right);
//! # Ok::<(), timbrel::CommandError>(())
//! ```
#![no_std]
#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod arithmetic;
mod command;
mod cost;
mod echo;
mod engine;
mod file;
mod filter;
mod formula;
mod glide;
mod harmony;
mod json;
mod layer;
mod library;
mod limiter;
mod math;
mod name;
mod place;
mod player;
mod program;
mod random;
mod scene;
mod signals;
mod sound_file;
mod tone;

pub use command::{Command, CommandError};
pub use engine::Engine;
pub use file::FileError;
pub use library::BUILT_IN_SOUNDS;
pub use name::Name;

/// Samples per second, on every platform. Hosts convert if a device differs.
pub const SAMPLE_RATE: u32 = 48_000;

/// Frames in one rendered block. A frame is one left and one right sample.
pub const BLOCK_FRAMES: usize = 128;

/// How many layers can sound at once.
pub const MAX_LAYERS: usize = 16;

/// How many commands can wait for a later frame.
pub const MAX_PENDING_COMMANDS: usize = 64;

/// The most bytes that a scene file or a sound file can have. The longest sound that comes with
/// Timbrel needs about 5,000, and so does a scene with every layer and setting.
pub const MAX_FILE_BYTES: usize = 65_536;

/// How many sounds an engine can keep ready at once.
pub const MAX_SOUNDS: usize = 32;

/// The most settings that one sound can have.
pub const MAX_SETTINGS: usize = 8;

/// The most letters that a name in a sound file can have.
pub const MAX_NAME_LETTERS: usize = 20;
