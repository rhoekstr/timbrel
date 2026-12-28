//! Every sound that an engine can play at the moment, each read from its file.

use crate::MAX_SOUNDS;
use crate::file::{FileError, Problem};
use crate::program::{Head, MAX_NUMBERS, MAX_OPS, Op, Program};
use crate::sound_file::read_sound;

/// Room for the steps and the numbers of all sounds together. Those that come with Timbrel take
/// less than half.
const ALL_OPS: usize = 3_072;
const ALL_NUMBERS: usize = 1_536;

/// The sounds that come with Timbrel, each as its name and its file.
///
/// They have no part of the engine to themselves: [`Engine::add_sound`](crate::Engine::add_sound)
/// reads files of the same kind, and can do all that these can. The engine adds one the first
/// time that it is started.
pub const BUILT_IN_SOUNDS: [(&str, &str); 13] = [
    ("tone", include_str!("../sounds/tone.json")),
    ("noise", include_str!("../sounds/noise.json")),
    ("rain", include_str!("../sounds/rain.json")),
    ("crickets", include_str!("../sounds/crickets.json")),
    ("brown_noise", include_str!("../sounds/brown_noise.json")),
    ("wind", include_str!("../sounds/wind.json")),
    ("surf", include_str!("../sounds/surf.json")),
    ("stream", include_str!("../sounds/stream.json")),
    ("fire", include_str!("../sounds/fire.json")),
    ("fan", include_str!("../sounds/fan.json")),
    ("drone", include_str!("../sounds/drone.json")),
    ("chimes", include_str!("../sounds/chimes.json")),
    ("strings", include_str!("../sounds/strings.json")),
];

/// Why a sound is kept.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Origin {
    /// The place is empty.
    Nothing,
    /// It can be read again at any time, so it can make way.
    BuiltIn,
    /// The host gave it, and may start it at any time.
    Added,
    /// The host gave another with the same name. It only stays while something plays it.
    Replaced,
}

/// Which places are in use, one bit for each.
pub(crate) type Slots = u32;

pub(crate) struct Library {
    heads: [Head; MAX_SOUNDS],
    /// The steps of every sound, one after the other without gaps, and then their numbers.
    ops: [Op; ALL_OPS],
    op_count: usize,
    numbers: [f32; ALL_NUMBERS],
    number_count: usize,
}

const _: () = assert!(MAX_SOUNDS <= Slots::BITS as usize);

impl Library {
    pub(crate) const fn new() -> Self {
        Self {
            heads: [Head::EMPTY; _],
            ops: [Op::NONE; _],
            op_count: 0,
            numbers: [0.0; _],
            number_count: 0,
        }
    }

    pub(crate) fn program(&self, slot: usize) -> Program<'_> {
        let head = &self.heads[slot];
        Program {
            head,
            ops: &self.ops[head.ops_at as usize..][..head.op_count as usize],
            numbers: &self.numbers[head.numbers_at as usize..][..head.number_count as usize],
        }
    }

    /// Where the sound with this name is, if it was read already.
    pub(crate) fn find(&self, name: &str) -> Option<usize> {
        self.heads.iter().position(|head| {
            matches!(head.origin, Origin::BuiltIn | Origin::Added) && head.name.as_str() == name
        })
    }

    /// Reads a sound file, and returns where the sound is. It takes the place of any other with
    /// the same name. Whatever is in `in_use` stays as it is, and so does everything if this
    /// fails.
    pub(crate) fn add(
        &mut self,
        file: &[u8],
        origin: Origin,
        in_use: Slots,
    ) -> Result<usize, FileError> {
        if self.room().is_none() {
            // Forgets what nothing plays, unless only the host could give it back.
            self.forget(in_use, |head| head.origin != Origin::Added);
        }
        let slot = self.room().ok_or(FileError::at_first_line(Problem::NoRoom))?;

        let head = &mut self.heads[slot];
        let ops = &mut self.ops[self.op_count..][..MAX_OPS];
        let numbers = &mut self.numbers[self.number_count..][..MAX_NUMBERS];
        if let Err(error) = read_sound(file, head, ops, numbers) {
            *head = Head::EMPTY;
            return Err(error);
        }
        let name = head.name;
        (head.ops_at, head.numbers_at) = (self.op_count as u16, self.number_count as u16);
        self.op_count += head.op_count as usize;
        self.number_count += head.number_count as usize;

        // Not found yet, because its own place is still marked as empty.
        if let Some(before) = self.find(name.as_str()) {
            self.heads[before].origin = Origin::Replaced;
        }
        self.heads[slot].origin = origin;
        self.forget(in_use | 1 << slot, |head| head.origin == Origin::Replaced);
        Ok(slot)
    }

    /// An empty place, if the largest sound would fit as well.
    fn room(&self) -> Option<usize> {
        let has_room =
            self.op_count + MAX_OPS <= ALL_OPS && self.number_count + MAX_NUMBERS <= ALL_NUMBERS;
        let slot = self.heads.iter().position(|head| head.origin == Origin::Nothing);
        slot.filter(|_| has_room)
    }

    fn forget(&mut self, in_use: Slots, can_go: impl Fn(&Head) -> bool) {
        for slot in 0..MAX_SOUNDS {
            let head = self.heads[slot];
            if head.origin == Origin::Nothing || in_use >> slot & 1 == 1 || !can_go(&head) {
                continue;
            }
            self.heads[slot] = Head::EMPTY;
            // Everything after it moves up.
            let ops_end = (head.ops_at + head.op_count) as usize;
            let numbers_end = (head.numbers_at + head.number_count) as usize;
            self.ops.copy_within(ops_end..self.op_count, head.ops_at as usize);
            self.numbers.copy_within(numbers_end..self.number_count, head.numbers_at as usize);
            self.op_count -= head.op_count as usize;
            self.number_count -= head.number_count as usize;
            for other in &mut self.heads {
                if other.origin != Origin::Nothing && other.ops_at >= head.ops_at {
                    other.ops_at -= head.op_count;
                    other.numbers_at -= head.number_count;
                }
            }
        }
    }
}
