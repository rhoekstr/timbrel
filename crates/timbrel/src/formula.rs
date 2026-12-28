//! Turns the formulas of a sound file into steps.
//!
//! A formula does what the same arithmetic in Rust would do, in the same order and with the
//! same rounding. Anything that can be known from the file alone is worked out here.

mod lines;
mod names;
mod reader;
mod steps;
mod terms;

use core::mem::replace;

use crate::command::NUMBERS_OF_A_NOTE;
use crate::file::Problem;
use crate::name::Name as Written;
use crate::program::{At, Head, MAX_WORDS, Op, SETTING_WORDS, Steps, Store, Voice, header};
pub(crate) use names::check_name;

type Result<T> = core::result::Result<T, Problem>;

/// The most names that can be known at once, in the whole file.
const MAX_NAMES: usize = 128;

/// The most steps that prepare what signals remember, for one voice.
const MAX_BEGIN_OPS: usize = 40;

/// The most streams that make noise.
const MAX_NOISES: usize = 16;

/// Which list of a sound or a voice is being read.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Section {
    Start,
    Struck,
    Update,
    Often,
    Note,
    Play,
}

/// What a name stands for.
#[derive(Clone, Copy)]
enum Meaning {
    Value(Value),
    /// A source of random numbers.
    Stream(At),
    /// A row of numbers.
    Row {
        at: At,
        count: u16,
        can_change: bool,
    },
    Setting(u8),
}

#[derive(Clone, Copy)]
struct Name<'t> {
    text: &'t str,
    /// 0 for the sound, and one more than its number for a voice.
    owner: usize,
    meaning: Meaning,
}

/// What a voice is called, and what is known of it before its own lists are read.
#[derive(Clone, Copy)]
struct KnownVoice<'t> {
    text: &'t str,
    /// Its first names are the numbers that it is started or struck with.
    with: (usize, usize),
    /// Whether it has random numbers of its own, once anything has decided that.
    has_stream: Option<bool>,
    /// How many names there were where it is added to the sound, or 0 if it never is.
    heard_at: usize,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Number,
    /// Where a tone is in its cycle.
    Phase,
}

/// What a formula, or a part of one, comes to.
#[derive(Clone, Copy)]
struct Value {
    at: At,
    kind: Kind,
    /// Whether there is one for each ear.
    is_stereo: bool,
}

impl Value {
    /// One number, for both ears.
    const fn one(at: At) -> Self {
        Self { at, kind: Kind::Number, is_stereo: false }
    }

    fn ears(self) -> usize {
        1 + usize::from(self.is_stereo)
    }
}

/// Where new steps go.
#[derive(Clone, Copy, PartialEq)]
enum Sink {
    Main,
    Begin,
    BeginOnce,
}

struct BeginOps {
    ops: [Op; MAX_BEGIN_OPS],
    count: usize,
}

pub(crate) struct Builder<'t, 'p> {
    pub(crate) head: &'p mut Head,
    ops: &'p mut [Op],
    numbers: &'p mut [f32],
    names: [Option<Name<'t>>; MAX_NAMES],
    name_count: usize,
    known: [Option<KnownVoice<'t>>; crate::program::MAX_VOICES],
    owner: usize,
    section: Section,
    /// Where the steps of this voice begin. Those of its sound can be anywhere.
    own_ops_from: usize,
    /// How many words the sound and this voice have so far.
    sound_words: usize,
    voice_words: usize,
    signals: usize,
    /// The most that the sound has used at once.
    sound_signals: usize,
    /// Signals of settings, counted from the last one down.
    setting_signals: usize,
    temporaries: usize,
    sink: Sink,
    begin: BeginOps,
    begin_once: BeginOps,
    /// Whether what happens by chance starts one voice and does nothing else, as far as it has
    /// been read, and which kind of voice.
    only_starts: Option<u8>,
    changes_more: bool,
    /// Numbers with a name that may turn out to be needed in one list only: where each is, and
    /// how many it has.
    briefs: [Option<(At, usize)>; MAX_NAMES],
    /// Streams that make noise.
    noises: [Option<(usize, At)>; MAX_NOISES],
    /// How many `when` this is inside, and how many `repeat`.
    whens: u32,
    repeats: u32,
    depth: u32,
    /// How many numbers were looked up so far.
    searches: u32,
    /// Whether what is being read has to hold still from one update to the next.
    holds_still: bool,
}

/// The names of a row or a voice's numbers, which a scope forgets when it ends.
#[derive(Clone, Copy)]
pub(crate) struct Scope {
    names: usize,
    signals: usize,
}

impl<'t, 'p> Builder<'t, 'p> {
    pub(crate) fn new(head: &'p mut Head, ops: &'p mut [Op], numbers: &'p mut [f32]) -> Self {
        *head = Head::EMPTY;
        Self {
            head,
            ops,
            numbers,
            names: [None; _],
            name_count: 0,
            known: [None; _],
            owner: 0,
            section: Section::Start,
            own_ops_from: 0,
            sound_words: header::SIZE,
            voice_words: 0,
            signals: 0,
            sound_signals: 0,
            setting_signals: 0,
            temporaries: 0,
            sink: Sink::Main,
            begin: BeginOps { ops: [Op::NONE; _], count: 0 },
            begin_once: BeginOps { ops: [Op::NONE; _], count: 0 },
            only_starts: None,
            changes_more: false,
            briefs: [None; _],
            noises: [None; _],
            whens: 0,
            repeats: 0,
            depth: 0,
            searches: 0,
            holds_still: false,
        }
    }

    // What the file says before its formulas.

    pub(crate) fn add_setting(&mut self, text: &'t str) -> Result<()> {
        let index = self.head.setting_count - 1;
        self.sound_words += SETTING_WORDS;
        self.add_name(text, Meaning::Setting(index))
    }

    /// Makes room for the numbers of a note, right after the settings. Only its list knows them.
    pub(crate) fn make_room_for_note(&mut self) -> Result<At> {
        let settings = usize::from(self.head.setting_count);
        debug_assert_eq!(self.sound_words, header::SIZE + SETTING_WORDS * settings);
        self.new_words(NUMBERS_OF_A_NOTE)
    }

    /// Gives one number of a note a name.
    pub(crate) fn add_note_name(&mut self, text: &'t str, at: At) -> Result<()> {
        self.add_name(text, Meaning::Value(Value::one(at)))
    }

    /// Adds a row that the whole sound can read, and nobody can change.
    pub(crate) fn add_table(
        &mut self,
        text: &'t str,
        numbers: impl Iterator<Item = f32>,
    ) -> Result<()> {
        let from = self.head.number_count as usize;
        for number in numbers {
            self.push_number(number)?;
        }
        let count = self.head.number_count - from as u16;
        if count == 0 {
            return Err(Problem::Wrong(Written::of(text), "has no numbers"));
        }
        let at = At::new(Store::Number, from);
        self.add_name(text, Meaning::Row { at, count, can_change: false })
    }

    /// Makes room for a row that this sound or voice can change. It starts with zeros.
    pub(crate) fn add_row(&mut self, text: &'t str, count: u16) -> Result<()> {
        let at = self.new_words(count as usize)?;
        self.add_name(text, Meaning::Row { at, count, can_change: true })
    }

    pub(crate) fn add_rings(&mut self, count: u16) -> Result<()> {
        // They are kept in groups of four.
        let at = self.new_words((count as usize).div_ceil(4) * crate::filter::Quad::WORDS)?;
        let voice = self.own_voice();
        (voice.rings, voice.rings_at) = (count, at.index() as u16);
        Ok(())
    }

    /// Makes a kind of voice known, and the numbers that it is started or struck with.
    pub(crate) fn add_voice(
        &mut self,
        text: &'t str,
        room: u16,
        can_be_struck: bool,
        with: impl Iterator<Item = &'t str>,
    ) -> Result<()> {
        let index = self.head.voice_count as usize;
        if index == self.known.len() {
            return Err(Problem::TooMany("kinds of voice"));
        }
        if self.voice_called(text).is_some() || self.find(text).is_some() {
            return Err(Problem::Repeated(Written::of(text)));
        }
        check_name(text)?;
        let voice = &mut self.head.voices[index];
        (voice.room, voice.can_be_struck) = (room, can_be_struck);
        self.head.voice_count += 1;
        (self.owner, self.voice_words) = (index + 1, header::SIZE);
        let from = self.name_count;
        for text in with {
            let at = self.new_words(1)?;
            self.add_name(text, Meaning::Value(Value::one(at)))?;
        }
        let with = (from, self.name_count);
        self.head.voices[index].inputs = (with.1 - with.0) as u16;
        let (has_stream, heard_at) = (None, 0);
        self.known[index] = Some(KnownVoice { text, with, has_stream, heard_at });
        self.owner = 0;
        Ok(())
    }

    /// Goes on with the lists of this voice. It knows the signals of the sound that come before
    /// it is added to them.
    pub(crate) fn enter_voice(&mut self, index: usize) -> Scope {
        let scope = self.open_scope();
        (self.owner, self.signals) = (index + 1, 0);
        self.own_ops_from = self.head.op_count as usize;
        self.voice_words = header::SIZE;
        if let Some(known) = &mut self.known[index] {
            self.voice_words += known.with.1 - known.with.0;
            known.has_stream.get_or_insert(false);
        }
        scope
    }

    pub(crate) fn leave_voice(&mut self, scope: Scope) {
        self.close_scope(scope);
        (self.owner, self.own_ops_from) = (0, 0);
    }

    /// Reads one list of formulas into steps of its own.
    pub(crate) fn section<E>(
        &mut self,
        section: Section,
        read: impl FnOnce(&mut Self) -> core::result::Result<(), E>,
    ) -> core::result::Result<Steps, E> {
        self.section = section;
        (self.only_starts, self.changes_more) = (None, false);
        let from = self.head.op_count;
        let scope = self.open_scope();
        read(self)?;
        // What happens by chance or by a note can fall between any two frames, so nothing else may
        // count on the names in it.
        if matches!(section, Section::Often | Section::Note) {
            self.close_scope(scope);
        }
        Ok(Steps { from, to: self.head.op_count })
    }

    /// Ends the lists of the sound or of this voice.
    pub(crate) fn finish_owner(&mut self) -> Result<()> {
        for once in [false, true] {
            let from = self.head.op_count;
            let kept = if once { &mut self.begin_once } else { &mut self.begin };
            let (ops, count) = (kept.ops, replace(&mut kept.count, 0));
            for op in &ops[..count] {
                self.push_op(*op)?;
            }
            let steps = Steps { from, to: self.head.op_count };
            let voice = self.own_voice();
            *(if once { &mut voice.begin_once } else { &mut voice.begin }) = steps;
        }
        if self.owner > 0 {
            self.forget_briefs();
            self.own_voice().size = self.voice_words as u16;
        }
        Ok(())
    }

    /// Gives everything its place, once the whole file has been read.
    pub(crate) fn finish(&mut self) -> Result<()> {
        self.forget_briefs();
        // The numbers in the file come first, then what the sound remembers, then its voices.
        let base = self.head.number_count;
        let mut next = base as usize + self.sound_words;
        if next > MAX_WORDS {
            return Err(Problem::TooMany("numbers to remember"));
        }
        let sound = &mut self.head.sound;
        (sound.room, sound.base, sound.size) = (1, base, self.sound_words as u16);
        for index in 0..self.head.voice_count as usize {
            let Some(known) = self.known[index] else { continue };
            let voice = &mut self.head.voices[index];
            let is_silent = voice.play.is_empty();
            if is_silent == (known.heard_at > 0) {
                let why = if is_silent { "makes no sound" } else { "is never added to the sound" };
                return Err(Problem::Wrong(Written::of(known.text), why));
            }
            voice.base = next as u16;
            next += voice.size as usize * voice.room as usize;
            if next > MAX_WORDS {
                return Err(Problem::TooMany("numbers to remember for all these voices"));
            }
        }

        self.head.word_count = next as u16;

        let count = self.head.op_count as usize;
        for op in &mut self.ops[..count] {
            for at in [&mut op.to, &mut op.a, &mut op.b, &mut op.c, &mut op.state] {
                at.settle(base);
            }
        }
        for voice in self.head.voices.iter_mut().chain([&mut self.head.sound]) {
            voice.often.chance.settle(base);
            voice.often.stream.settle(base);
        }
        Ok(())
    }

    pub(crate) fn own_voice(&mut self) -> &mut Voice {
        match self.owner {
            0 => &mut self.head.sound,
            owner => &mut self.head.voices[owner - 1],
        }
    }
}
