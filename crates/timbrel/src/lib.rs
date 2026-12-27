//! Makes sound from code instead of playing recordings.
//!
//! An [`Engine`] has 16 layers, and each plays one sound. Every sound has a level, a
//! place from left to right and near to far, and a share of one echo. It can go on without
//! ever repeating, or loop. Sounds that play notes share one key and one scale.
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
//! use timbrel::{BLOCK_FRAMES, Command, Engine, Sound};
//!
//! let mut engine = Engine::new(7);
//! let start = Command::Start { layer: 0, sound: Sound::Tone { hertz: 220.0 }, level: 0.5 };
//! engine.schedule(0, start)?;
//!
//! let (mut left, mut right) = ([0.0; BLOCK_FRAMES], [0.0; BLOCK_FRAMES]);
//! engine.render(&mut left, &mut right);
//! # Ok::<(), timbrel::CommandError>(())
//! ```
#![no_std]
#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod brown_noise;
mod chimes;
mod command;
mod crickets;
mod drift;
mod drone;
mod echo;
mod engine;
mod fan;
mod filter;
mod fire;
mod glide;
mod harmony;
mod json;
mod layer;
mod limiter;
mod math;
mod place;
mod pool;
mod rain;
mod random;
mod scene;
mod stream;
mod strings;
mod surf;
mod tap;
mod tone;
mod wind;

pub use command::{Command, CommandError, Setting, Sound};
pub use engine::Engine;
pub use scene::SceneError;

/// Samples per second, on every platform. Hosts convert if a device differs.
pub const SAMPLE_RATE: u32 = 48_000;

/// Frames in one rendered block. A frame is one left and one right sample.
pub const BLOCK_FRAMES: usize = 128;

/// How many layers can sound at once.
pub const MAX_LAYERS: usize = 16;

/// How many commands can wait for a later frame.
pub const MAX_PENDING_COMMANDS: usize = 64;

/// The most bytes a scene file can have. One with every layer and setting needs about 5,000.
pub const MAX_SCENE_BYTES: usize = 65_536;
