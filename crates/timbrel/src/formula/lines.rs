//! Reads each line of a list: what it changes, starts or strikes, and when.

use core::mem::replace;

use super::reader::Reader;
use super::steps::{has_result, op_with};
use super::{Builder, Kind, Meaning, Result, Section, Sink, Value};
use crate::file::Problem;
use crate::name::Name as Written;
use crate::program::{At, Code, Often, Op, Steps, Store, header};

impl<'t, 'p> Builder<'t, 'p> {
    /// Reads one line of a list.
    pub(crate) fn statement(&mut self, text: &'t str) -> Result<()> {
        self.temporaries = 0;
        // A line that starts with # is a note to people.
        if text.starts_with('#') {
            return Ok(());
        }
        let mut words = Reader::new(text);
        let first = words.name().ok_or(Problem::Expected("a name and ="))?;
        match first {
            "start" => self.start(&mut words)?,
            "strike" => self.strike(&mut words)?,
            "again" => {
                words.expect_word("after")?;
                let frames = self.still_number(&mut words)?;
                self.changes("again")?;
                if !self.own_voice().can_be_struck {
                    return Err(Problem::Missing(Written::of("struck")));
                }
                self.act(Code::StrikeAfter, &[frames], At::new(self.own_store(), header::DUE))?;
            }
            "end" => {
                if self.owner == 0 {
                    return Err(Problem::Wrong(Written::of("end"), "is only for voices"));
                }
                self.changes("end")?;
                self.act(Code::End, &[], At::new(Store::Voice, header::STATE))?;
            }
            "set_ring" => self.set_ring(&mut words)?,
            "stop_rings" => {
                words.expect("(")?;
                words.expect(")")?;
                self.changes("stop_rings")?;
                let (state, count) = (self.rings()?, self.own_voice().rings as usize);
                let b = At::new(Store::Number, count);
                self.push_op(Op { state, b, ..Op::new(Code::StopRings) })?;
            }
            name => self.assign(name, &mut words)?,
        }
        if words.peek().is_some() { Err(Problem::Expected("nothing more")) } else { Ok(()) }
    }

    /// Adds a step that has no result.
    fn act(&mut self, code: Code, inputs: &[Value], state: At) -> Result<()> {
        self.push_op(op_with(code, inputs, state))
    }

    pub(super) fn not_in_play(&self, name: &str) -> Result<()> {
        if self.section == Section::Play {
            return Err(Problem::Wrong(Written::of(name), "does not go in play"));
        }
        Ok(())
    }

    /// For what does more than give a new number a name.
    fn changes(&mut self, name: &str) -> Result<()> {
        self.changes_more = true;
        self.not_in_play(name)
    }

    pub(super) fn only_in_play(&self, name: &str) -> Result<()> {
        if self.section != Section::Play {
            return Err(Problem::Wrong(Written::of(name), "only goes in play"));
        }
        if self.sink != Sink::Main {
            return Err(Problem::Wrong(Written::of(name), "is not known as a sound starts"));
        }
        Ok(())
    }

    /// `name = ...`, `name += ...` or `name[...] = ...`
    fn assign(&mut self, name: &'t str, words: &mut Reader<'t>) -> Result<()> {
        if words.eat("[") {
            return self.assign_to_row(name, words);
        }
        let is_more = words.eat("+=");
        if !is_more {
            words.expect("=")?;
        }
        if name == "life" {
            return self.assign_life(words, is_more);
        }
        let own = self.find(name).filter(|found| found.owner == self.owner);
        if !is_more
            && own.is_none()
            && let Some(stream) = self.stream_expression(words)?
        {
            self.not_in_play("stream")?;
            let at = self.new_words(2)?;
            self.push_op(Op { to: at, ..stream })?;
            return self.add_name(name, Meaning::Stream(at));
        }
        let Some(own) = own else {
            if is_more {
                return Err(Problem::Unknown(Written::of(name)));
            }
            return self.assign_new(name, words);
        };
        self.changes_more = true;
        let Meaning::Value(before @ Value { at, kind: Kind::Number, is_stereo }) = own.meaning
        else {
            return Err(Problem::Wrong(Written::of(name), "cannot change"));
        };
        if at.is_signal() != (self.section == Section::Play) {
            let why = "is a number in one list and a signal in another";
            return Err(Problem::Wrong(Written::of(name), why));
        }
        if is_more && at.is_signal() && self.add_voices(at, is_stereo, words)? {
            return Ok(());
        }
        let mut value = self.formula(words)?;
        self.expect_number(value)?;
        // Adding one ear of something to both must not change it on the way.
        if is_stereo && !value.is_stereo && (value.at == at || value.at == at.plus(1)) {
            value = self.pure(Code::Copy, &[value])?;
        }
        if value.is_stereo && !is_stereo {
            return Err(Problem::Wrong(Written::of(name), "is one number, not two ears"));
        }
        if !at.is_signal() {
            let value = if is_more { self.pure(Code::Add, &[before, value])? } else { value };
            return self.keep(value, at, is_stereo);
        }
        let code = if is_more { Code::AddTo } else { Code::Copy };
        self.push_result(code, value, at, is_stereo)
    }

    fn assign_life(&mut self, words: &mut Reader<'t>, is_more: bool) -> Result<()> {
        if self.owner == 0 || is_more {
            return Err(Problem::Wrong(Written::of("life"), "is how long a voice sounds"));
        }
        self.changes("life")?;
        let frames = self.still_number(words)?;
        self.own_voice().has_life = true;
        self.act(Code::SetLife, &[frames], At::new(Store::Voice, header::LIFE))
    }

    fn assign_new(&mut self, name: &'t str, words: &mut Reader<'t>) -> Result<()> {
        let is_play = self.section == Section::Play;
        let first = self.signals;
        if is_play {
            // Room for the result, before anything that it is made of.
            self.new_result(true, true)?;
        }
        let value = self.formula(words)?;
        // What a sound or a voice sends out is always for two ears.
        let is_stereo = value.is_stereo || (is_play && name == "out");
        let at = if is_play {
            self.signals = first;
            self.new_result(true, is_stereo)?
        } else {
            self.expect_number(value)?;
            self.new_brief(1 + usize::from(is_stereo))?
        };
        self.keep(value, at, is_stereo)?;
        self.add_name(name, Meaning::Value(Value { at, is_stereo, ..value }))
    }

    /// Leaves a value at `at`. The last step can put it there itself, if it is what made it.
    fn keep(&mut self, value: Value, at: At, is_stereo: bool) -> Result<()> {
        // One with a name of its own has to stay where it is.
        let has_name = self.names[..self.name_count]
            .iter()
            .flatten()
            .any(|name| matches!(name.meaning, Meaning::Value(named) if named.at == value.at));
        if value.is_stereo == is_stereo
            && !has_name
            && (value.at.store() == Store::Temporary || value.at.is_signal())
            && let Some(op) = self.last_op()
            && op.to == value.at
            && op.ears() == 1 + usize::from(is_stereo)
            && has_result(op.code)
        {
            op.to = at;
            return Ok(());
        }
        self.push_result(Code::Copy, value, at, is_stereo)
    }

    /// Adds a step that puts a value at `at`, or adds it to what is there.
    fn push_result(&mut self, code: Code, value: Value, at: At, is_stereo: bool) -> Result<()> {
        let op = op_with(code, &[value], Op::NOTHING);
        self.push_op(Op { to: at, stereo: op.stereo | u8::from(is_stereo), ..op })
    }

    fn assign_to_row(&mut self, name: &'t str, words: &mut Reader<'t>) -> Result<()> {
        self.changes(name)?;
        let index = self.still_number(words)?;
        words.expect("]")?;
        words.expect("=")?;
        let found = self.find(name).ok_or(Problem::Unknown(Written::of(name)))?;
        let Meaning::Row { at, count, can_change: true } = found.meaning else {
            return Err(Problem::Wrong(Written::of(name), "is not a row that can change"));
        };
        if found.owner != self.owner {
            return Err(Problem::Wrong(Written::of(name), "belongs to the sound"));
        }
        let value = self.still_number(words)?;
        let count = self.number(f32::from(count))?;
        self.act(Code::Put, &[index, count, value], at)
    }

    /// `+= drop` adds every drop in turn. Returns false if this is an ordinary formula.
    fn add_voices(&mut self, at: At, is_stereo: bool, words: &mut Reader<'t>) -> Result<bool> {
        let mut ahead = *words;
        let Some(index) = ahead.name().and_then(|name| self.voice_called(name)) else {
            return Ok(false);
        };
        *words = ahead;
        let Some(known) = &mut self.known[index] else { return Ok(false) };
        let name = Written::of(known.text);
        if self.owner > 0 {
            return Err(Problem::Wrong(name, "is added in the play of the sound"));
        }
        if self.whens > 0 {
            return Err(Problem::Wrong(name, "is always added, so not inside of when"));
        }
        if replace(&mut known.heard_at, self.name_count) > 0 {
            return Err(Problem::Wrong(name, "is added twice"));
        }
        if !is_stereo {
            return Err(Problem::Expected("two ears to add a voice to, as pair(0, 0) has"));
        }
        let state = At::new(Store::Number, index);
        self.push_op(Op { stereo: 1, to: at, state, ..Op::new(Code::AddVoices) })?;
        Ok(true)
    }

    // Voices.

    /// `start drop`, `start drop(hertz = 200)`, `start all string` or `start bowl[2]`, and
    /// where its random numbers come `from`.
    fn start(&mut self, words: &mut Reader<'t>) -> Result<()> {
        self.not_in_play("start")?;
        if self.owner > 0 && matches!(self.section, Section::Start) {
            return Err(Problem::Wrong(
                Written::of("start"),
                "does not go in the start of a voice",
            ));
        }
        let mut index = self.voice_name(words)?;
        // Not a voice, so it can only be the word "all".
        let is_everyone = index.is_none();
        if is_everyone {
            index = self.voice_name(words)?;
        }
        let index = index.ok_or(Problem::Expected("the name of a voice"))?;
        let mut counter = Op::NOTHING;
        let mut again_from = 0;
        let pick = if is_everyone {
            counter = self.new_brief(1)?;
            let zero = self.number(0.0)?;
            self.keep(zero, counter, false)?;
            again_from = self.head.op_count;
            Some(Value::one(counter))
        } else {
            self.pick(words)?
        };
        let is_first = self.only_starts.replace(index as u8).is_none();
        self.changes_more |= !is_first || pick.is_some() || self.repeats > 0;
        let state = At::new(Store::Number, index);
        let skip = self.head.op_count as usize;
        match pick {
            Some(pick) => self.act(Code::ChooseAt, &[pick], state)?,
            None => self.act(Code::ChooseIdle, &[], state)?,
        }
        // The arguments come first in the file, and the random numbers first in time.
        let arguments = *words;
        words.skip_brackets()?;
        let has_stream = words.eat_word("from");
        if has_stream {
            let stream = self.stream_or_name(words)?;
            self.push_op(Op { to: At::new(Store::Other, header::STREAM), ..stream })?;
        }
        if let Some(known) = &mut self.known[index]
            && *known.has_stream.get_or_insert(has_stream) != has_stream
        {
            let why = "is started from a stream only sometimes, or after its own lists";
            return Err(Problem::Wrong(Written::of(known.text), why));
        }
        self.arguments(index, arguments, is_everyone)?;
        self.act(Code::Start, &[], state)?;
        self.set_skip(skip);
        if is_everyone {
            let room = self.number(f32::from(self.head.voices[index].room))?;
            self.go_back(counter, room.at, again_from)?;
        }
        Ok(())
    }

    /// `strike string[3](hertz = 220) after 480`
    fn strike(&mut self, words: &mut Reader<'t>) -> Result<()> {
        self.changes("strike")?;
        if self.owner > 0 {
            return Err(Problem::Wrong(Written::of("strike"), "is only for the sound itself"));
        }
        let index = self.voice_name(words)?.ok_or(Problem::Expected("the name of a voice"))?;
        if !self.head.voices[index].can_be_struck {
            let name = self.known[index].map_or("", |known| known.text);
            return Err(Problem::Wrong(Written::of(name), "has no struck list"));
        }
        let pick = match self.pick(words)? {
            Some(pick) => pick,
            None => self.number(0.0)?,
        };
        let state = At::new(Store::Number, index);
        let skip = self.head.op_count as usize;
        self.act(Code::ChoosePlaying, &[pick], state)?;
        let arguments = *words;
        words.skip_brackets()?;
        self.arguments(index, arguments, false)?;
        if words.eat_word("after") {
            let frames = self.still_number(words)?;
            self.act(Code::StrikeAfter, &[frames], At::new(Store::Other, header::DUE))?;
        } else {
            self.act(Code::Strike, &[], state)?;
        }
        self.set_skip(skip);
        Ok(())
    }

    fn voice_name(&mut self, words: &mut Reader<'t>) -> Result<Option<usize>> {
        let name = words.name().ok_or(Problem::Expected("the name of a voice"))?;
        match self.voice_called(name) {
            None if name != "all" => Err(Problem::Unknown(Written::of(name))),
            index => Ok(index),
        }
    }

    /// `[2]`, if it is there.
    fn pick(&mut self, words: &mut Reader<'t>) -> Result<Option<Value>> {
        if !words.eat("[") {
            return Ok(None);
        }
        let pick = self.still_number(words)?;
        words.expect("]")?;
        Ok(Some(pick))
    }

    /// `(hertz = 220, force = 1)`, if it is there. Each has to be named, and none left out,
    /// unless all of them are and they `may_wait`.
    fn arguments(&mut self, index: usize, mut words: Reader<'t>, may_wait: bool) -> Result<()> {
        let (from, to) = self.known[index].map_or((0, 0), |known| known.with);
        let mut given = 0_u32;
        if words.peek() != Some(b'(') && may_wait {
            // They are 0 until it is struck.
            for which in 0..to - from {
                let zero = self.number(0.0)?;
                self.keep(zero, At::new(Store::Other, header::SIZE + which), false)?;
            }
            return Ok(());
        }
        if words.eat("(") && !words.eat(")") {
            loop {
                self.temporaries = 0;
                let text = words.name().ok_or(Problem::Expected("a name and ="))?;
                let which = (from..to)
                    .position(|name| self.names[name].is_some_and(|name| name.text == text))
                    .ok_or(Problem::Unknown(Written::of(text)))?;
                if given >> which & 1 == 1 {
                    return Err(Problem::Repeated(Written::of(text)));
                }
                given |= 1 << which;
                words.expect("=")?;
                let value = self.still_number(&mut words)?;
                self.keep(value, At::new(Store::Other, header::SIZE + which), false)?;
                if words.eat(")") {
                    break;
                }
                words.expect(",")?;
            }
        }
        let missing = (from..to).zip(0..).find(|(_, which)| given >> which & 1 == 0);
        match missing.and_then(|(name, _)| self.names[name]) {
            Some(name) => Err(Problem::Wrong(Written::of(name.text), "is not given")),
            None => Ok(()),
        }
    }

    pub(super) fn rings(&mut self) -> Result<At> {
        let place = self.own_store();
        let voice = self.own_voice();
        if voice.rings == 0 {
            return Err(Problem::Expected("\"rings\", which says how many there are"));
        }
        Ok(At::new(place, voice.rings_at as usize))
    }

    /// `set_ring(which, hertz, seconds, force)`
    fn set_ring(&mut self, words: &mut Reader<'t>) -> Result<()> {
        self.changes("set_ring")?;
        let state = self.rings()?;
        words.expect("(")?;
        let [which, hertz, seconds, force] = self.inputs(words, Self::still_number)?;
        words.expect(")")?;
        let to = At::new(Store::Number, self.own_voice().rings as usize);
        let tune = Op { to, state, a: which.at, ..Op::new(Code::Tune) };
        self.push_op(Op { b: hertz.at, c: seconds.at, ..tune })?;
        self.push_op(Op { code: Code::Force, b: force.at, ..tune })
    }

    // Conditions and repeats.

    /// Skips what `read` adds unless the condition holds. What `otherwise` adds is the opposite.
    pub(crate) fn when<E>(
        &mut self,
        fault: impl Fn(Problem) -> E,
        condition: &'t str,
        read: impl FnOnce(&mut Self) -> core::result::Result<(), E>,
        otherwise: Option<impl FnOnce(&mut Self) -> core::result::Result<(), E>>,
    ) -> core::result::Result<(), E> {
        if self.section == Section::Play && self.owner > 0 {
            let why = "does not go in the play of a voice, but if(...) does";
            return Err(fault(Problem::Wrong(Written::of("when"), why)));
        }
        self.temporaries = 0;
        let mut words = Reader::new(condition);
        let condition = self.still_number(&mut words).map_err(&fault)?;
        if words.peek().is_some() {
            return Err(fault(Problem::Expected("nothing more")));
        }
        let skip = self.head.op_count as usize;
        self.act(Code::SkipUnless, &[condition], Op::NOTHING).map_err(&fault)?;
        let scope = self.open_scope();
        self.whens += 1;
        read(self)?;
        self.whens -= 1;
        self.close_scope(scope);
        let Some(otherwise) = otherwise else {
            self.set_skip(skip);
            return Ok(());
        };
        let skip_otherwise = self.head.op_count as usize;
        self.act(Code::Skip, &[], Op::NOTHING).map_err(&fault)?;
        self.set_skip(skip);
        let scope = self.open_scope();
        self.whens += 1;
        otherwise(self)?;
        self.whens -= 1;
        self.close_scope(scope);
        self.set_skip(skip_otherwise);
        Ok(())
    }

    /// Repeats what `read` adds, counting from 0 in `name`.
    pub(crate) fn repeat<E>(
        &mut self,
        fault: impl Fn(Problem) -> E,
        count: u16,
        name: &'t str,
        read: impl FnOnce(&mut Self) -> core::result::Result<(), E>,
    ) -> core::result::Result<(), E> {
        self.not_in_play("repeat").map_err(&fault)?;
        let scope = self.open_scope();
        let counter = self.new_brief(1).map_err(&fault)?;
        self.add_name(name, Meaning::Value(Value::one(counter))).map_err(&fault)?;
        let zero = self.number(0.0).map_err(&fault)?;
        self.keep(zero, counter, false).map_err(&fault)?;
        let from = self.head.op_count;
        self.repeats += 1;
        read(self)?;
        self.repeats -= 1;
        let count = self.number(f32::from(count)).map_err(&fault)?;
        self.go_back(counter, count.at, from).map_err(&fault)?;
        self.close_scope(scope);
        Ok(())
    }

    /// Makes the step at `index` skip everything after it so far.
    fn set_skip(&mut self, index: usize) {
        let count = self.head.op_count as usize - index - 1;
        self.ops[index].b = At::new(Store::Number, count);
    }

    fn go_back(&mut self, counter: At, count: At, from: u16) -> Result<()> {
        let steps = At::new(Store::Number, (self.head.op_count - from) as usize + 1);
        self.push_op(Op { to: counter, a: count, b: steps, ..Op::new(Code::Again) })
    }

    /// Sets how often something happens: the `chance` of it on any one frame, and the stream
    /// that decides.
    pub(crate) fn often(&mut self, chance: &'t str, stream: &'t str, steps: Steps) -> Result<()> {
        let chance = match self.find(chance).map(|name| name.meaning) {
            Some(Meaning::Value(Value { at, is_stereo: false, .. })) if !at.is_signal() => at,
            _ => {
                return Err(Problem::Wrong(
                    Written::of(chance),
                    "has to be the name of a number. Work it out in update, under a name",
                ));
            }
        };
        let stream = self.stream_called(stream)?;
        if stream.store() != Store::Sound {
            // All voices of a kind share one draw.
            return Err(Problem::Expected("a stream of the sound itself"));
        }
        if self.streams_of_chance().any(|other| other == stream) {
            return Err(Problem::Wrong(Written::of("stream"), "already decides something else"));
        }
        // One that waits to be struck cannot be told that it starts late.
        let voices = &self.head.voices;
        let only_starts = self
            .only_starts
            .filter(|kind| !self.changes_more && !voices[*kind as usize].can_be_struck);
        self.own_voice().often = Often { steps, chance, stream, only_starts };
        Ok(())
    }
}
