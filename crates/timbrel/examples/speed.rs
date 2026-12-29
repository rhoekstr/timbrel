//! Times single blocks: `cargo run --release --package timbrel --example speed`.
//!
//! A block has 2,666,667 ns to finish. Each one is timed in many identical runs
//! and its fastest time kept, which removes pauses the engine did not cause.

use std::hint::black_box;
use std::time::Instant;

use timbrel::{BLOCK_FRAMES, Command, Engine, MAX_PENDING_COMMANDS};

/// What a sound is called, and its settings.
type Sound = (&'static str, &'static [(&'static str, f32)]);

/// How many layers play.
const IN_USE: usize = 16;

const BLOCKS: usize = 2_500;
const RUNS: usize = 5;

/// Makes one of the many commands in a block, given how many came before it.
type Change = fn(usize) -> Command<'static>;

/// What changes nothing in the sound itself.
fn new_level(index: usize) -> Command<'static> {
    Command::SetLevel { layer: index % IN_USE, level: 0.1 }
}

/// What does, for one sound after another.
fn new_intensity(index: usize) -> Command<'static> {
    let value = if index / IN_USE % 2 == 0 { 0.9 } else { 1.0 };
    Command::Set { layer: index % IN_USE, setting: "intensity", value }
}

/// What does so for all of them at once.
fn new_key(index: usize) -> Command<'static> {
    Command::SetKey { key: (index % 12) as f32 }
}

/// And a note, long enough that every voice is soon in use. Each falls on a frame of its own.
fn new_note(index: usize) -> Command<'static> {
    let hertz = 110.0 * (1 + index % 13) as f32;
    Command::PlayNote { layer: index % IN_USE, hertz, force: 0.7, seconds: 10.0 }
}

/// Times 16 layers in use, with as many commands in each block as there can be if there is a `change`.
/// If `is_placed`, each one is off to a side, far away and echoing.
fn measure(name: &str, (sound, settings): Sound, change: Option<Change>, is_placed: bool) {
    let mut fastest = vec![u128::MAX; BLOCKS];
    let (mut left, mut right) = ([0.0; BLOCK_FRAMES], [0.0; BLOCK_FRAMES]);
    for _ in 0..RUNS {
        let mut engine = Box::new(const { Engine::new(7) });
        for layer in 0..IN_USE {
            engine
                .schedule(0, Command::Start { layer, sound, settings, level: 0.1 })
                .expect("the start is valid");
            // Even a move to where it already is would cost time in the first blocks.
            if is_placed {
                for setting in ["pan", "distance", "echo"] {
                    engine
                        .schedule(0, Command::Set { layer, setting, value: 0.5 })
                        .expect("the setting is valid");
                }
            }
        }
        for fastest in &mut fastest {
            if let Some(change) = change {
                for index in 0..MAX_PENDING_COMMANDS {
                    let at = engine.position() + 1 + index as u64;
                    engine
                        .schedule(at, change(index))
                        .expect("the queue is empty before each block");
                }
            }
            let began = Instant::now();
            engine.render(black_box(&mut left), black_box(&mut right));
            *fastest = (*fastest).min(began.elapsed().as_nanos());
        }
    }
    fastest.sort_unstable();
    let average = fastest.iter().sum::<u128>() / BLOCKS as u128;
    let (rare, slowest) = (fastest[BLOCKS * 999 / 1_000], fastest[BLOCKS - 1]);
    println!("{name}: average {average}, 99.9% under {rare}, slowest {slowest} ns");
}

fn main() {
    let tone: Sound = ("tone", &[("hertz", 440.0)]);
    let noise: Sound = ("noise", &[]);
    let downpour: Sound = ("rain", &[("intensity", 1.0), ("distance", 0.0)]);
    let drizzle: Sound = ("rain", &[("intensity", 0.0), ("distance", 0.0)]);
    let crickets: Sound = ("crickets", &[("count", 24.0), ("temperature", 35.0)]);
    let brown_noise: Sound = ("brown_noise", &[("brightness", 0.5), ("swell", 1.0)]);
    let wind: Sound = ("wind", &[("strength", 1.0), ("gustiness", 1.0)]);
    let surf: Sound = ("surf", &[("size", 0.0)]);
    let stream: Sound = ("stream", &[("flow", 1.0)]);
    let fire: Sound = ("fire", &[("size", 1.0), ("crackle", 1.0)]);
    let fan: Sound = ("fan", &[("speed", 1.0)]);
    let drone: Sound = ("drone", &[("warmth", 0.0), ("movement", 1.0)]);
    let bowls: Sound = ("chimes", &[("pace", 1.0), ("size", 1.0)]);
    let strings: Sound = (
        "strings",
        &[("tune", 1.0), ("tempo", 200.0), ("melody", 1.0), ("touch", 1.0), ("timing", 1.0)],
    );
    let thunder: Sound = ("thunder", &[("pace", 1.0), ("nearness", 1.0)]);
    let birds: Sound = ("birds", &[("count", 12.0), ("pace", 1.0)]);
    let frogs: Sound = ("frogs", &[("count", 16.0), ("size", 1.0)]);
    let owls: Sound = ("owls", &[("pace", 1.0)]);
    let loons: Sound = ("loons", &[("pace", 1.0), ("laughter", 1.0)]);
    let cicadas: Sound = ("cicadas", &[("count", 12.0), ("heat", 1.0)]);
    let waterfall: Sound = ("waterfall", &[("size", 0.0)]);
    let tin_roof: Sound = ("tin_roof", &[("intensity", 1.0), ("ringing", 1.0)]);
    let geyser: Sound = ("geyser", &[("power", 1.0)]);
    let mud_pots: Sound = ("mud_pots", &[("pace", 1.0), ("thickness", 1.0)]);
    let drips: Sound = ("drips", &[("pace", 1.0), ("cave", 1.0)]);
    let leaves: Sound = ("leaves", &[("breeze", 1.0), ("dryness", 1.0)]);
    let wolves: Sound = ("wolves", &[("count", 6.0), ("pace", 1.0)]);
    let geese: Sound = ("geese", &[("count", 12.0), ("excitement", 1.0)]);
    let ravens: Sound = ("ravens", &[("pace", 1.0), ("hoarseness", 1.0)]);
    let bees: Sound = ("bees", &[("count", 16.0), ("temper", 1.0)]);
    measure("16 noises", noise, None, false);
    measure("16 tones", tone, None, false);
    measure("16 downpours", downpour, None, false);
    measure("16 drizzles", drizzle, None, false);
    measure("16 fields of 24 crickets", crickets, None, false);
    measure("16 brown noises", brown_noise, None, false);
    measure("16 winds", wind, None, false);
    measure("16 shores", surf, None, false);
    measure("16 streams", stream, None, false);
    measure("16 fires", fire, None, false);
    measure("16 fans", fan, None, false);
    measure("16 drones", drone, None, false);
    measure("16 sets of bowls", bowls, None, false);
    measure("16 sets of strings", strings, None, false);
    measure("16 storms", thunder, None, false);
    measure("16 choirs of 12 birds", birds, None, false);
    measure("16 ponds of 16 frogs", frogs, None, false);
    measure("16 pairs of owls", owls, None, false);
    measure("16 lakes of loons", loons, None, false);
    measure("16 trees of 12 cicadas", cicadas, None, false);
    measure("16 waterfalls", waterfall, None, false);
    measure("16 tin roofs", tin_roof, None, false);
    measure("16 geysers", geyser, None, false);
    measure("16 fields of mud", mud_pots, None, false);
    measure("16 caves that drip", drips, None, false);
    measure("16 trees with leaves", leaves, None, false);
    measure("16 packs of 6 wolves", wolves, None, false);
    measure("16 flocks of 12 geese", geese, None, false);
    measure("16 trios of ravens", ravens, None, false);
    measure("16 hives of 16 bees", bees, None, false);
    measure("16 noises, all placed", noise, None, true);
    measure("16 fields of 24 crickets, all placed", crickets, None, true);
    measure("16 streams, all placed", stream, None, true);
    measure("16 noises, 64 new levels", noise, Some(new_level), false);
    measure("16 tones, 64 new levels", tone, Some(new_level), false);
    measure("16 downpours, 64 new levels", downpour, Some(new_level), false);
    measure("16 downpours, 64 new settings", downpour, Some(new_intensity), false);
    measure("16 sets of strings, 64 new keys", strings, Some(new_key), false);
    for instrument in [
        "piano",
        "electric_piano",
        "organ",
        "guitar",
        "bass",
        "violin",
        "flute",
        "clarinet",
        "bell",
        "marimba",
        "pad",
        "drums",
        "double_bass",
        "cello",
        "trumpet",
        "trombone",
        "french_horn",
        "tuba",
        "oboe",
        "saxophone",
        "timpani",
        "marching_drums",
    ] {
        measure(&format!("16 of {instrument}, 64 notes"), (instrument, &[]), Some(new_note), false);
    }
}
