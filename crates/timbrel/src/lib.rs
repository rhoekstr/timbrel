//! Procedural audio: nature sounds, instruments and sounds of your own, made from code, with no
//! recordings.
//!
//! An [`Engine`] has 64 layers unless you ask for another number, and each plays one sound. Every
//! sound has a level, a place from left to right and near to far, and a share of one echo. It can
//! go on without ever repeating, or loop. The drone, the chimes and the strings share one key and
//! one scale. An instrument plays the notes that you send it with [`Command::PlayNote`].
//!
//! Each sound is a file of settings and formulas. Those in [`BUILT_IN_SOUNDS`] come with the crate,
//! and [`Engine::add_sound`] reads yours. `docs/SOUNDS.md` in the repository says how to write one.
//!
//! `Engine::open_scene` opens a file with a seed and the sounds to start with.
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
//!
//! # A smaller engine
//!
//! An app that needs less can leave the rest out. In its `Cargo.toml`, switch the default features
//! off and name the parts that it wants:
//!
//! ```toml
//! [dependencies.timbrel]
//! git = "https://github.com/rhoekstr/timbrel"
//! default-features = false
//! features = ["weather"]
//! ```
//!
//! | Feature | What it brings |
//! | --- | --- |
//! | `echo` | The echo, which is 127 kilobytes of memory. Without it, `echo` and `SetSpace` are still accepted but nothing echoes, and distant sounds are only softer and duller |
//! | `scenes` | `Engine::open_scene` |
//! | `noises` | The sounds `tone`, `noise`, `brown_noise` and `fan` |
//! | `weather` | `rain`, `tin_roof`, `thunder`, `wind`, `leaves`, `surf`, `stream`, `waterfall`, `drips`, `geyser`, `mud_pots` and `fire` |
//! | `animals` | `crickets`, `birds`, `frogs`, `owls`, `loons`, `cicadas`, `wolves`, `geese`, `ravens` and `bees` |
//! | `music` | `drone`, `chimes` and `strings` |
//! | `instruments` | `piano`, `electric_piano`, `organ`, `guitar`, `bass`, `violin`, `flute`, `clarinet`, `bell`, `marimba`, `pad`, `drums`, `double_bass`, `cello`, `trumpet`, `trombone`, `french_horn`, `tuba`, `oboe`, `saxophone`, `timpani` and `marching_drums` |
//!
//! The type of the engine says how much it has room for. This one has 4 layers and keeps 6 sounds
//! ready:
//!
//! ```
//! let engine = timbrel::Engine::<4, 6>::with_seed(7);
//! ```
//!
//! Apart from the missing echo, none of this changes the samples of what is left.
#![no_std]
#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod arithmetic;
mod command;
mod cost;
#[cfg_attr(not(feature = "echo"), path = "no_echo.rs")]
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
mod memory;
mod name;
mod place;
mod player;
mod program;
mod random;
#[cfg(feature = "scenes")]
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

/// How many layers can sound at once, unless the type of the [`Engine`] says otherwise.
pub const USUAL_LAYERS: usize = 64;

/// How many commands can wait for a later frame.
pub const MAX_PENDING_COMMANDS: usize = 64;

/// The most bytes that a scene file or a sound file can have. The longest sound that comes with
/// Timbrel needs about 5,000, and so does a scene with every layer and setting.
pub const MAX_FILE_BYTES: usize = 65_536;

/// How many sounds an engine can keep ready at once, unless its type says otherwise.
pub const USUAL_SOUNDS: usize = 64;

/// The most settings that one sound can have.
pub const MAX_SETTINGS: usize = 8;

/// The most letters that a name in a sound file can have.
pub const MAX_NAME_LETTERS: usize = 20;
