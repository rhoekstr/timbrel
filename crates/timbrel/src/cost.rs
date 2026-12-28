//! Works out how much time a sound can take at worst, before it ever plays.
//!
//! Without this, a small file with a few repeats inside each other could hold up the sound for
//! hours. It counts simple steps, each of which takes a few billionths of a second.

use crate::MAX_PENDING_COMMANDS;
use crate::layer::UPDATE_FRAMES;
use crate::player::FEWEST_FRAMES;
use crate::program::{Code, MAX_OPS, MAX_VOICES, Program, Steps, Voice};
use crate::signals::VOICE_LANES;

/// The most steps in the start of a sound, which has to fit in one block with all that plays. Of
/// those that come with Timbrel, birds have the most: 3,903.
const MOST_AT_START: u32 = 16_384;

/// The most steps from one update to the next. Of the sounds that come with Timbrel, the piano
/// could need the most: 44,192, if all of its strings were struck at once and each on its own
/// frame.
///
/// The slowest file found that this lets through takes half a millisecond of the 2.7 that a block
/// has, in WebAssembly on an Apple M4. What this does not count are the cuts of other commands: 64
/// changes of its settings in every block take such a file to 1.3.
const MOST_IN_A_RUN: u32 = 45_056;

/// About how many simple steps it takes to work out one signal from one update to the next, for
/// up to four voices side by side.
const SIGNAL: u32 = 16;

/// How many more it takes for each time that something cuts the run in two.
const CUT: u32 = 4;

/// What each kind of voice takes, to start one and to strike one.
#[derive(Clone, Copy, Default)]
struct Costs {
    start: [u32; MAX_VOICES],
    strike: [u32; MAX_VOICES],
}

/// Whether a sound can be worked out in time, however it is played.
pub(crate) fn is_quick_enough(program: Program<'_>) -> bool {
    let (start, run) = costs(program);
    start <= MOST_AT_START && run <= MOST_IN_A_RUN
}

/// How many steps the start takes, and then those from one update to the next.
fn costs(program: Program<'_>) -> (u32, u32) {
    // In all lists but those of signals.
    let cost = |steps, costs: &Costs| cost_of(program, steps, costs, 1);
    let mut costs = Costs::default();
    // The start of a voice cannot start another, and only the sound itself can strike one.
    for (kind, voice) in program.voices().iter().enumerate() {
        let [start, begin, once] =
            [voice.start, voice.begin, voice.begin_once].map(|steps| cost(steps, &costs));
        // Its words are cleared first.
        costs.start[kind] =
            [start, begin, once, voice.size.into()].into_iter().fold(0, u32::saturating_add);
    }
    for (kind, voice) in program.voices().iter().enumerate() {
        costs.strike[kind] = cost(voice.struck, &costs).saturating_add(cost(voice.begin, &costs));
    }

    let sound = &program.sound;
    let kinds = || program.voices().iter().chain([sound]);
    // Whatever is struck or happens in the middle of a run cuts it for the whole sound.
    let cuts = kinds().map(|voice| if voice.can_be_struck { voice.room.into() } else { 0 });
    // So does every note.
    let notes = if program.note.is_some() { MAX_PENDING_COMMANDS as u32 } else { 0 };
    let parts = 1 + notes + cuts.chain(kinds().map(events)).sum::<u32>();
    let run_of = |voice: &Voice, strike: u32, parts: u32, groups: u32| {
        // At most one strike can be waiting, and it sets the next one at least a run ahead.
        let strikes = if voice.can_be_struck { strike.saturating_mul(2) } else { 0 };
        let each = cost(voice.update, &costs).saturating_add(strikes);
        let often = cost(voice.often.steps, &costs).saturating_mul(events(voice));
        let signals = cost_of(program, voice.play, &costs, parts.min(UPDATE_FRAMES));
        [each.saturating_mul(voice.room.into()), often, signals.saturating_mul(groups)]
            .into_iter()
            .fold(0, u32::saturating_add)
    };
    let [start, struck, begin, once] =
        [sound.start, sound.struck, sound.begin, sound.begin_once].map(|steps| cost(steps, &costs));
    let voices = program.voices().iter().zip(costs.strike);
    let runs = voices.map(|(voice, strike)| {
        // The voices that are worked out side by side can start and end apart.
        let own_parts = if voice.has_life { 2 * VOICE_LANES as u32 } else { 0 };
        run_of(voice, strike, parts + own_parts, u32::from(voice.room).div_ceil(VOICE_LANES as u32))
    });
    let run = runs.fold(run_of(sound, struck.saturating_add(begin), parts, 1), u32::saturating_add);
    // All the notes that can wait may be for this one sound, and come in one run.
    let note = cost(program.note.unwrap_or(Steps::NONE), &costs);
    let run = run.saturating_add(note.saturating_mul(notes));
    (start.saturating_add(begin).saturating_add(once), run)
}

/// How often something can happen by chance to a kind of voice, from one update to the next.
fn events(voice: &Voice) -> u32 {
    if !voice.often.can_happen() {
        return 0;
    }
    // Every voice has a chance of its own, but only one of them can have it on any one frame.
    UPDATE_FRAMES / FEWEST_FRAMES * u32::from(voice.room).min(FEWEST_FRAMES)
}

/// How many simple steps a list takes at most, with all its repeats. A list of signals runs once
/// for each of the `parts` that a run is cut into.
fn cost_of(program: Program<'_>, steps: Steps, costs: &Costs, parts: u32) -> u32 {
    let signal = SIGNAL + CUT * (parts - 1);
    // What everything before each step takes.
    let mut before = [0_u32; MAX_OPS + 1];
    let mut total = 0_u32;
    for (index, op) in program.ops[steps.from as usize..steps.to as usize].iter().enumerate() {
        before[index] = total;
        let kind = op.state.index();
        let cost = match op.code {
            Code::Start => costs.start[kind],
            // Every strike begins with this step, whether it comes now or `after` a while. So it
            // is counted here, and not at `Strike`.
            Code::ChoosePlaying => costs.strike[kind],
            Code::Again => {
                let once = total - before[index + 1 - op.b.index()];
                let times = program.numbers[op.a.index()] as u32;
                once.saturating_mul(times - 1)
            }
            // A sine and a division or two.
            Code::Tune | Code::Drift => 8,
            Code::Rings => signal * (op.b.index() as u32).div_ceil(4),
            _ if op.to.is_signal() => {
                let each = match op.code {
                    // Neither can be worked out for many frames side by side.
                    Code::Remainder => 4,
                    Code::Sine => 8,
                    _ => 1,
                };
                // Most steps cost far less than a signal's worth, even for two ears.
                each * signal * if each > 1 { op.ears() as u32 } else { 1 }
            }
            _ => parts,
        };
        total = total.saturating_add(cost).saturating_add(1);
    }
    total
}
