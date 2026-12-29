//! Every sound that an engine can play at the moment, each read from its file.

use crate::file::{FileError, Problem};
use crate::program::{Head, Op, Program};
use crate::sound_file::read_sound;

/// Room for the steps and the numbers of a usual sound. All of them share what there is, so one can
/// have more and another less. Those that come with Timbrel take up to 186 and 129.
const USUAL_OPS: usize = 160;
const USUAL_NUMBERS: usize = 80;

/// The sounds that come with Timbrel, each as its name and its file.
///
/// They have no part of the engine to themselves: [`Engine::add_sound`](crate::Engine::add_sound)
/// reads files of the same kind, and can do all that these can. The engine adds one the first
/// time that it is started.
///
/// The features `noises`, `weather`, `animals`, `music` and `instruments` decide which of them there are.
pub const BUILT_IN_SOUNDS: &[(&str, &str)] = &[
    #[cfg(feature = "noises")]
    ("tone", include_str!("../sounds/tone.json")),
    #[cfg(feature = "noises")]
    ("noise", include_str!("../sounds/noise.json")),
    #[cfg(feature = "weather")]
    ("rain", include_str!("../sounds/rain.json")),
    #[cfg(feature = "animals")]
    ("crickets", include_str!("../sounds/crickets.json")),
    #[cfg(feature = "noises")]
    ("brown_noise", include_str!("../sounds/brown_noise.json")),
    #[cfg(feature = "weather")]
    ("wind", include_str!("../sounds/wind.json")),
    #[cfg(feature = "weather")]
    ("surf", include_str!("../sounds/surf.json")),
    #[cfg(feature = "weather")]
    ("stream", include_str!("../sounds/stream.json")),
    #[cfg(feature = "weather")]
    ("fire", include_str!("../sounds/fire.json")),
    #[cfg(feature = "noises")]
    ("fan", include_str!("../sounds/fan.json")),
    #[cfg(feature = "music")]
    ("drone", include_str!("../sounds/drone.json")),
    #[cfg(feature = "music")]
    ("chimes", include_str!("../sounds/chimes.json")),
    #[cfg(feature = "music")]
    ("strings", include_str!("../sounds/strings.json")),
    #[cfg(feature = "weather")]
    ("thunder", include_str!("../sounds/thunder.json")),
    #[cfg(feature = "animals")]
    ("birds", include_str!("../sounds/birds.json")),
    #[cfg(feature = "animals")]
    ("frogs", include_str!("../sounds/frogs.json")),
    #[cfg(feature = "animals")]
    ("owls", include_str!("../sounds/owls.json")),
    #[cfg(feature = "animals")]
    ("loons", include_str!("../sounds/loons.json")),
    #[cfg(feature = "animals")]
    ("cicadas", include_str!("../sounds/cicadas.json")),
    #[cfg(feature = "weather")]
    ("waterfall", include_str!("../sounds/waterfall.json")),
    #[cfg(feature = "weather")]
    ("tin_roof", include_str!("../sounds/tin_roof.json")),
    #[cfg(feature = "weather")]
    ("geyser", include_str!("../sounds/geyser.json")),
    #[cfg(feature = "weather")]
    ("mud_pots", include_str!("../sounds/mud_pots.json")),
    #[cfg(feature = "weather")]
    ("drips", include_str!("../sounds/drips.json")),
    #[cfg(feature = "weather")]
    ("leaves", include_str!("../sounds/leaves.json")),
    #[cfg(feature = "animals")]
    ("wolves", include_str!("../sounds/wolves.json")),
    #[cfg(feature = "animals")]
    ("geese", include_str!("../sounds/geese.json")),
    #[cfg(feature = "animals")]
    ("ravens", include_str!("../sounds/ravens.json")),
    #[cfg(feature = "animals")]
    ("bees", include_str!("../sounds/bees.json")),
    #[cfg(feature = "instruments")]
    ("piano", include_str!("../sounds/piano.json")),
    #[cfg(feature = "instruments")]
    ("electric_piano", include_str!("../sounds/electric_piano.json")),
    #[cfg(feature = "instruments")]
    ("organ", include_str!("../sounds/organ.json")),
    #[cfg(feature = "instruments")]
    ("guitar", include_str!("../sounds/guitar.json")),
    #[cfg(feature = "instruments")]
    ("bass", include_str!("../sounds/bass.json")),
    #[cfg(feature = "instruments")]
    ("violin", include_str!("../sounds/violin.json")),
    #[cfg(feature = "instruments")]
    ("flute", include_str!("../sounds/flute.json")),
    #[cfg(feature = "instruments")]
    ("clarinet", include_str!("../sounds/clarinet.json")),
    #[cfg(feature = "instruments")]
    ("bell", include_str!("../sounds/bell.json")),
    #[cfg(feature = "instruments")]
    ("marimba", include_str!("../sounds/marimba.json")),
    #[cfg(feature = "instruments")]
    ("pad", include_str!("../sounds/pad.json")),
    #[cfg(feature = "instruments")]
    ("drums", include_str!("../sounds/drums.json")),
    #[cfg(feature = "instruments")]
    ("double_bass", include_str!("../sounds/double_bass.json")),
    #[cfg(feature = "instruments")]
    ("cello", include_str!("../sounds/cello.json")),
    #[cfg(feature = "instruments")]
    ("trumpet", include_str!("../sounds/trumpet.json")),
    #[cfg(feature = "instruments")]
    ("trombone", include_str!("../sounds/trombone.json")),
    #[cfg(feature = "instruments")]
    ("french_horn", include_str!("../sounds/french_horn.json")),
    #[cfg(feature = "instruments")]
    ("tuba", include_str!("../sounds/tuba.json")),
    #[cfg(feature = "instruments")]
    ("oboe", include_str!("../sounds/oboe.json")),
    #[cfg(feature = "instruments")]
    ("saxophone", include_str!("../sounds/saxophone.json")),
    #[cfg(feature = "instruments")]
    ("timpani", include_str!("../sounds/timpani.json")),
    #[cfg(feature = "instruments")]
    ("marching_drums", include_str!("../sounds/marching_drums.json")),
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
pub(crate) type Slots = u64;

pub(crate) struct Library<const SOUNDS: usize> {
    heads: [Head; SOUNDS],
    /// The steps of every sound, one after the other without gaps, and then their numbers.
    ops: [[Op; USUAL_OPS]; SOUNDS],
    op_count: usize,
    numbers: [[f32; USUAL_NUMBERS]; SOUNDS],
    number_count: usize,
}

impl<const SOUNDS: usize> Library<SOUNDS> {
    pub(crate) const fn new() -> Self {
        const { assert!(SOUNDS <= Slots::BITS as usize, "an engine keeps 64 sounds at most") };
        Self {
            heads: [Head::EMPTY; _],
            ops: [[Op::NONE; _]; _],
            op_count: 0,
            numbers: [[0.0; _]; _],
            number_count: 0,
        }
    }

    pub(crate) fn program(&self, slot: usize) -> Program<'_> {
        let head = &self.heads[slot];
        Program {
            head,
            ops: &self.ops.as_flattened()[head.ops_at as usize..][..head.op_count as usize],
            numbers: &self.numbers.as_flattened()[head.numbers_at as usize..]
                [..head.number_count as usize],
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
        let slot = match self.read(file) {
            Err(error) if error.is_no_room() => {
                // Forgets what nothing plays, unless only the host could give it back.
                self.forget(in_use, |head| head.origin != Origin::Added);
                self.read(file)?
            }
            result => result?,
        };

        let name = self.heads[slot].name;
        // Not found yet, because its own place is still marked as empty.
        if let Some(before) = self.find(name.as_str()) {
            self.heads[before].origin = Origin::Replaced;
        }
        self.heads[slot].origin = origin;
        self.forget(in_use | 1 << slot, |head| head.origin == Origin::Replaced);
        Ok(slot)
    }

    /// Puts what is in a sound file into an empty place, which stays marked as empty.
    fn read(&mut self, file: &[u8]) -> Result<usize, FileError> {
        let slot = self.heads.iter().position(|head| head.origin == Origin::Nothing);
        let slot = slot.ok_or(FileError::at_first_line(Problem::NoRoom))?;

        let head = &mut self.heads[slot];
        let ops = &mut self.ops.as_flattened_mut()[self.op_count..];
        let numbers = &mut self.numbers.as_flattened_mut()[self.number_count..];
        if let Err(error) = read_sound(file, head, ops, numbers) {
            *head = Head::EMPTY;
            return Err(error);
        }
        (head.ops_at, head.numbers_at) = (self.op_count as u16, self.number_count as u16);
        self.op_count += head.op_count as usize;
        self.number_count += head.number_count as usize;
        Ok(slot)
    }

    fn forget(&mut self, in_use: Slots, can_go: impl Fn(&Head) -> bool) {
        for slot in 0..SOUNDS {
            let head = self.heads[slot];
            if head.origin == Origin::Nothing || in_use >> slot & 1 == 1 || !can_go(&head) {
                continue;
            }
            self.heads[slot] = Head::EMPTY;
            // Everything after it moves up.
            let ops_end = (head.ops_at + head.op_count) as usize;
            let numbers_end = (head.numbers_at + head.number_count) as usize;
            self.ops.as_flattened_mut().copy_within(ops_end..self.op_count, head.ops_at as usize);
            self.numbers
                .as_flattened_mut()
                .copy_within(numbers_end..self.number_count, head.numbers_at as usize);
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

#[cfg(all(test, feature = "weather", feature = "instruments"))]
mod tests {
    use super::*;

    /// Reading takes long, so what still fits is not read again.
    #[test]
    fn a_sound_is_only_forgotten_when_another_needs_its_room() {
        let mut library = Library::<6>::new();
        let weather = ["rain", "thunder", "wind", "surf", "stream", "fire"];
        let add = |library: &mut Library<6>, name| {
            let (_, file) = BUILT_IN_SOUNDS.iter().find(|(known, _)| *known == name).unwrap();
            library.add(file.as_bytes(), Origin::BuiltIn, 0).unwrap()
        };
        for name in weather {
            add(&mut library, name);
        }
        assert!(weather.iter().all(|name| library.find(name).is_some()));
        add(&mut library, "strings");
        assert!(library.find("strings").is_some() && library.find("rain").is_none());
    }
}
