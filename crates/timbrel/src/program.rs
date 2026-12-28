//! What a sound file becomes when it is read: short lists of steps, and the numbers they need.

use core::ops::Deref;

use crate::MAX_SETTINGS;
use crate::library::Origin;
use crate::name::Name;

/// The most steps that one sound can have, in all of its lists.
pub(crate) const MAX_OPS: usize = 448;

/// The most different numbers that can be written in one file.
pub(crate) const MAX_NUMBERS: usize = 224;

/// The most kinds of voice in one sound.
pub(crate) const MAX_VOICES: usize = 6;

/// How many numbers a playing sound can remember, with those that are written in its file.
pub(crate) const MAX_WORDS: usize = 1_408;

/// How many signals the sound can hold at once. A stereo one counts twice.
pub(crate) const MAX_SIGNALS: usize = 40;

/// The same for each of its voices.
pub(crate) const MAX_VOICE_SIGNALS: usize = 32;

/// How many unnamed numbers one formula can hold at once.
pub(crate) const MAX_TEMPORARIES: usize = 24;

/// The same, with the names that only one list uses.
pub(crate) const MAX_BRIEF: usize = 64;

/// The most rings in one voice.
pub(crate) const MAX_RINGS: usize = 16;

/// Each voice, and the sound itself, begins with these words.
pub(crate) mod header {
    /// Not 0 while it plays.
    pub(crate) const STATE: usize = 0;
    /// How many more frames it sounds, if it says so at all.
    pub(crate) const LIFE: usize = 1;
    /// One more than the frames left until it is struck, or 0 if it is not going to be.
    pub(crate) const DUE: usize = 2;
    /// Its random numbers, in two words.
    pub(crate) const STREAM: usize = 3;
    /// Which of its kind it is, counted from 0.
    pub(crate) const INDEX: usize = 5;
    /// How many frames of this run pass before it starts.
    pub(crate) const LATE: usize = 6;
    pub(crate) const SIZE: usize = 7;
}

/// Where a step finds a number, or leaves one.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct At(u16);

/// The kinds of place that numbers are kept in.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Store {
    /// Written in the file. Once the file has been read, those that the sound remembers have
    /// their place after these, so that both are found in the same way.
    Number,
    /// Remembered by the sound.
    Sound,
    /// Remembered by the voice that is running.
    Voice,
    /// Remembered by the voice that is being started or struck.
    Other,
    /// Forgotten after the formula, or after the list if it has a name.
    Temporary,
    /// Different on every frame, for the whole sound.
    Signal,
    /// The same, for the voice that is running.
    VoiceSignal,
}

impl At {
    const INDEX_BITS: u32 = 13;

    pub(crate) const fn new(store: Store, index: usize) -> Self {
        Self((store as u16) << Self::INDEX_BITS | index as u16)
    }

    pub(crate) const fn store(self) -> Store {
        match self.0 >> Self::INDEX_BITS {
            0 => Store::Number,
            1 => Store::Sound,
            2 => Store::Voice,
            3 => Store::Other,
            4 => Store::Temporary,
            5 => Store::Signal,
            _ => Store::VoiceSignal,
        }
    }

    pub(crate) const fn index(self) -> usize {
        (self.0 & ((1 << Self::INDEX_BITS) - 1)) as usize
    }

    pub(crate) const fn is_signal(self) -> bool {
        matches!(self.store(), Store::Signal | Store::VoiceSignal)
    }

    /// Finds what the sound remembers from `base` on, after the numbers in the file.
    pub(crate) fn settle(&mut self, base: u16) {
        if self.store() == Store::Sound {
            *self = Self::new(Store::Number, self.index() + base as usize);
        }
    }

    /// The number this many places on. The right ear follows the left.
    pub(crate) const fn plus(self, count: usize) -> Self {
        Self(self.0 + count as u16)
    }
}

/// Something that a step does. `a`, `b` and `c` are what it works on.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Code {
    // Arithmetic. These depend on nothing but their numbers, up to and with `Place`. The order
    // matters: `is_arithmetic` goes by it.
    Copy,
    Negate,
    Add,
    Subtract,
    Multiply,
    Divide,
    Remainder,
    Less,
    LessOrEqual,
    Equal,
    NotEqual,
    And,
    Or,
    Min,
    Max,
    Clamp,
    /// `b` if `a` is not 0, and otherwise `c`.
    If,
    Exp2,
    Abs,
    Sign,
    Whole,
    Ease,
    /// `a` is in turns.
    Sine,
    Grains,
    Fading,

    // These join or change over the two ears.
    Pair,
    Swap,
    Place,

    // The key and the scale of the whole mix.
    Key,
    Scale,
    Note,
    Neighbor,

    // Random numbers. `state` is the stream.
    Between,
    /// Leaves a new stream at `to`.
    Split,
    /// Leaves the stream itself there.
    CopyStream,
    Repeatable,
    /// Its stream is at `b`.
    Drift,

    // Rows of numbers. `b` is how many there are, and `state` is the first.
    Get,
    Put,

    // What happens next. `b` is how many steps to skip.
    SkipUnless,
    Skip,
    /// Adds 1 to `to`, and goes back `b` steps while it is under `a`.
    Again,

    // Voices. `state` is which kind of voice.
    /// Chooses a voice to start: the one at `a`, or any that is off.
    ChooseIdle,
    ChooseAt,
    /// Chooses one that is on, to strike it.
    ChoosePlaying,
    Start,
    Strike,
    StrikeAfter,
    End,
    SetLife,
    /// `to` says how many rings there are, here and in the next one.
    Tune,
    Force,
    /// `b` says it here, and for `Rings`.
    StopRings,

    // Signals. `state` is what they remember.
    AddTo,
    AddVoices,
    Noise,
    Smooth,
    Band1,
    Band2,
    Ring,
    Rings,
    Leak,
    Line,
    Phase,
    Turn,
    /// Of a phase, times `b`.
    SineOf,
    Touch,
    Glide,
    Tone,
    Due,
}

impl Code {
    /// Whether the result depends on nothing but `a`, `b` and `c`.
    pub(crate) const fn is_arithmetic(self) -> bool {
        self as u8 <= Self::Place as u8
    }

    /// Whether this is a filter or a tone, which remembers something in the words at `state`.
    pub(crate) const fn has_memory(self) -> bool {
        matches!(
            self,
            Self::Smooth
                | Self::Band1
                | Self::Band2
                | Self::Ring
                | Self::Leak
                | Self::Line
                | Self::Phase
                | Self::Touch
                | Self::Glide
                | Self::Tone
                | Self::Due
        )
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Op {
    pub(crate) code: Code,
    /// Whether the result, `a`, `b` and `c` are for two ears, one bit for each.
    pub(crate) stereo: u8,
    pub(crate) to: At,
    pub(crate) a: At,
    pub(crate) b: At,
    pub(crate) c: At,
    pub(crate) state: At,
}

impl Op {
    pub(crate) const NONE: Self = Self::new(Code::Copy);

    pub(crate) const NOTHING: At = At::new(Store::Number, 0);

    pub(crate) const fn new(code: Code) -> Self {
        let nothing = Self::NOTHING;
        Self { code, stereo: 0, to: nothing, a: nothing, b: nothing, c: nothing, state: nothing }
    }

    pub(crate) const fn ears(self) -> usize {
        1 + (self.stereo & 1) as usize
    }

    /// Where `a`, `b` or `c`, counted from 0, is for this ear.
    pub(crate) const fn input(self, which: usize, ear: usize) -> At {
        let at = [self.a, self.b, self.c][which];
        if self.stereo >> (which + 1) & 1 == 1 { at.plus(ear) } else { at }
    }
}

/// Some of the steps, one after the other.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Steps {
    pub(crate) from: u16,
    pub(crate) to: u16,
}

impl Steps {
    pub(crate) const NONE: Self = Self { from: 0, to: 0 };

    pub(crate) const fn is_empty(self) -> bool {
        self.from == self.to
    }
}

/// A kind of voice, or the sound itself.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Voice {
    /// How many there can be at once.
    pub(crate) room: u16,
    /// How many numbers each is started with.
    pub(crate) inputs: u16,
    /// Where the words of the first one are, and how many each has.
    pub(crate) base: u16,
    pub(crate) size: u16,
    pub(crate) has_life: bool,
    /// Whether it has a list for when it is struck, even an empty one.
    pub(crate) can_be_struck: bool,
    /// Where its rings begin, and how many there are.
    pub(crate) rings_at: u16,
    pub(crate) rings: u16,

    pub(crate) start: Steps,
    pub(crate) struck: Steps,
    pub(crate) update: Steps,
    pub(crate) play: Steps,
    /// Sets what its signals remember, as it starts and whenever it is struck.
    pub(crate) begin: Steps,
    /// The same, only as it starts.
    pub(crate) begin_once: Steps,

    pub(crate) often: Often,
    /// Which signal is what is heard of it. It is stereo.
    pub(crate) out: u8,
}

impl Voice {
    /// Where the words of each begin.
    pub(crate) fn places(&self) -> impl Iterator<Item = usize> + use<> {
        let (base, size) = (self.base as usize, self.size as usize);
        (0..self.room as usize).map(move |index| base + index * size)
    }

    pub(crate) const EMPTY: Self = Self {
        room: 0,
        inputs: 0,
        base: 0,
        size: 0,
        has_life: false,
        can_be_struck: false,
        rings_at: 0,
        rings: 0,
        start: Steps::NONE,
        struck: Steps::NONE,
        update: Steps::NONE,
        play: Steps::NONE,
        begin: Steps::NONE,
        begin_once: Steps::NONE,
        often: Often::NEVER,
        out: 0,
    };
}

/// Something that can happen on any frame.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Often {
    pub(crate) steps: Steps,
    pub(crate) chance: At,
    pub(crate) stream: At,
    /// The kind of voice that it starts, if it starts one and does nothing else.
    pub(crate) only_starts: Option<u8>,
}

impl Often {
    pub(crate) const NEVER: Self =
        Self { steps: Steps::NONE, chance: Op::NOTHING, stream: Op::NOTHING, only_starts: None };

    pub(crate) const fn can_happen(&self) -> bool {
        !self.steps.is_empty()
    }
}

/// How a setting moves to a new value.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Movement {
    AtOnce,
    /// A little at every update.
    Slowly,
    /// A little on every frame, as this signal.
    Smoothly(u8),
}

/// One setting of a sound.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Setting {
    pub(crate) name: Name,
    pub(crate) from: f32,
    pub(crate) to: f32,
    pub(crate) usual: f32,
    pub(crate) movement: Movement,
}

impl Setting {
    pub(crate) const EMPTY: Self =
        Self { name: Name::NONE, from: 0.0, to: 0.0, usual: 0.0, movement: Movement::AtOnce };
}

/// How many words each setting takes: what it is now, and a glide.
pub(crate) const SETTING_WORDS: usize = 5;

/// A sound that is ready to play, but for its steps and its numbers.
#[derive(Clone, Copy)]
pub(crate) struct Head {
    pub(crate) name: Name,
    pub(crate) origin: Origin,
    /// Whether it can loop. One that repeats by itself should not.
    pub(crate) can_loop: bool,
    pub(crate) settings: [Setting; MAX_SETTINGS],
    pub(crate) setting_count: u8,
    pub(crate) sound: Voice,
    /// What it does with a note, if it takes any.
    pub(crate) note: Option<Steps>,
    pub(crate) voices: [Voice; MAX_VOICES],
    pub(crate) voice_count: u8,
    /// Where its steps and its numbers are among those of all sounds.
    pub(crate) ops_at: u16,
    pub(crate) op_count: u16,
    pub(crate) numbers_at: u16,
    pub(crate) number_count: u16,
    /// How many words it takes to play it, with its numbers.
    pub(crate) word_count: u16,
}

impl Head {
    pub(crate) const EMPTY: Self = Self {
        name: Name::NONE,
        origin: Origin::Nothing,
        can_loop: true,
        settings: [Setting::EMPTY; _],
        setting_count: 0,
        sound: Voice::EMPTY,
        note: None,
        voices: [Voice::EMPTY; _],
        voice_count: 0,
        ops_at: 0,
        op_count: 0,
        numbers_at: 0,
        number_count: 0,
        word_count: 0,
    };

    pub(crate) fn settings(&self) -> &[Setting] {
        &self.settings[..self.setting_count as usize]
    }

    pub(crate) fn setting_called(&self, name: &str) -> Option<usize> {
        self.settings().iter().position(|setting| setting.name.as_str() == name)
    }

    pub(crate) fn voices(&self) -> &[Voice] {
        &self.voices[..self.voice_count as usize]
    }
}

/// All that it takes to play a sound.
#[derive(Clone, Copy)]
pub(crate) struct Program<'a> {
    pub(crate) head: &'a Head,
    pub(crate) ops: &'a [Op],
    pub(crate) numbers: &'a [f32],
}

impl Deref for Program<'_> {
    type Target = Head;

    fn deref(&self) -> &Head {
        self.head
    }
}
