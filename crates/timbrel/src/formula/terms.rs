//! Reads formulas, from what binds least to what binds most, and the functions in them.

use core::mem::replace;

use super::reader::Reader;
use super::{Builder, Kind, Meaning, Name, Result, Section, Sink, Value};
use crate::SAMPLE_RATE;
use crate::file::Problem;
use crate::glide::Glide;
use crate::layer::UPDATES_PER_SECOND;
use crate::name::Name as Written;
use crate::program::{At, Code, MAX_SIGNALS, Movement, Op, SETTING_WORDS, Store, header};

/// How many formulas can be inside each other.
const DEEPEST: u32 = 12;

/// The functions that make or change a signal.
const IN_PLAY: [&str; 11] =
    ["noise", "smooth", "band", "ring", "rings", "leak", "line", "phase", "touch", "glide", "tone"];

impl<'t, 'p> Builder<'t, 'p> {
    pub(super) fn formula(&mut self, words: &mut Reader<'t>) -> Result<Value> {
        self.depth += 1;
        if self.depth > DEEPEST {
            return Err(Problem::Expected("fewer brackets inside each other"));
        }
        let mut value = self.both(words)?;
        while words.eat_word("or") {
            let other = self.both(words)?;
            value = self.pure(Code::Or, &[value, other])?;
        }
        self.depth -= 1;
        Ok(value)
    }

    /// A formula for something that holds still from one update to the next, as the pitch of a
    /// filter does. A setting in it is where its glide has got to.
    fn still(&mut self, words: &mut Reader<'t>) -> Result<Value> {
        let before = core::mem::replace(&mut self.holds_still, true);
        let value = self.formula(words).and_then(|value| self.expect_still(value));
        self.holds_still = before;
        value
    }

    /// The same, for one number.
    pub(super) fn still_number(&mut self, words: &mut Reader<'t>) -> Result<Value> {
        let value = self.still(words)?;
        self.expect_mono(value)
    }

    fn both(&mut self, words: &mut Reader<'t>) -> Result<Value> {
        let mut value = self.comparison(words)?;
        while words.eat_word("and") {
            let other = self.comparison(words)?;
            value = self.pure(Code::And, &[value, other])?;
        }
        Ok(value)
    }

    fn comparison(&mut self, words: &mut Reader<'t>) -> Result<Value> {
        let value = self.sum(words)?;
        // The longer signs come first, because the shorter ones begin the same way.
        const SIGNS: [(&str, Code, bool); 6] = [
            ("<=", Code::LessOrEqual, false),
            (">=", Code::LessOrEqual, true),
            ("==", Code::Equal, false),
            ("!=", Code::NotEqual, false),
            ("<", Code::Less, false),
            (">", Code::Less, true),
        ];
        for (sign, code, is_turned) in SIGNS {
            if words.eat(sign) {
                let other = self.sum(words)?;
                let inputs = if is_turned { [other, value] } else { [value, other] };
                return self.pure(code, &inputs);
            }
        }
        Ok(value)
    }

    fn sum(&mut self, words: &mut Reader<'t>) -> Result<Value> {
        self.chain(words, [("+", Code::Add), ("-", Code::Subtract)], Self::product)
    }

    fn product(&mut self, words: &mut Reader<'t>) -> Result<Value> {
        let signs = [("*", Code::Multiply), ("/", Code::Divide), ("%", Code::Remainder)];
        self.chain(words, signs, Self::negated)
    }

    pub(super) fn chain<const COUNT: usize>(
        &mut self,
        words: &mut Reader<'t>,
        signs: [(&str, Code); COUNT],
        part: fn(&mut Self, &mut Reader<'t>) -> Result<Value>,
    ) -> Result<Value> {
        let mut value = part(self, words)?;
        while let Some((_, code)) = signs.iter().find(|(sign, _)| words.eat(sign)) {
            let other = part(self, words)?;
            value = self.pure(*code, &[value, other])?;
        }
        Ok(value)
    }

    fn negated(&mut self, words: &mut Reader<'t>) -> Result<Value> {
        if words.eat("-") {
            let value = self.part(words)?;
            return self.pure(Code::Negate, &[value]);
        }
        self.part(words)
    }

    /// A number, a name, a function, or a formula in brackets.
    fn part(&mut self, words: &mut Reader<'t>) -> Result<Value> {
        if words.eat("(") {
            let value = self.formula(words)?;
            words.expect(")")?;
            return Ok(value);
        }
        if let Some(number) = words.number()? {
            return self.number(number);
        }
        let name = words.name().ok_or(Problem::Expected("a number, a name or a bracket"))?;
        if words.eat("(") {
            return self.function(name, words);
        }
        if words.eat("[") {
            return self.element(name, words);
        }
        self.named(name)
    }

    fn named(&mut self, text: &'t str) -> Result<Value> {
        let Some(name) = self.find(text) else {
            return self.built_in_number(text);
        };
        match name.meaning {
            Meaning::Setting(index) => {
                let index = index as usize;
                let movement = self.head.settings[index].movement;
                let is_still = self.section != Section::Play || self.holds_still;
                if is_still || movement == Movement::AtOnce {
                    let word = header::SIZE + SETTING_WORDS * index;
                    return Ok(Value::one(At::new(Store::Sound, word)));
                }
                self.only_in_play(text)?;
                let signal = if let Movement::Smoothly(signal) = movement {
                    signal
                } else {
                    self.setting_signals += 1;
                    self.check_signals()?;
                    (MAX_SIGNALS - self.setting_signals) as u8
                };
                self.head.settings[index].movement = Movement::Smoothly(signal);
                Ok(Value::one(At::new(Store::Signal, signal as usize)))
            }
            Meaning::Value(value) => {
                if value.at.is_signal() {
                    self.only_in_play(text)?;
                }
                Ok(value)
            }
            Meaning::Stream(_) => {
                Err(Problem::Wrong(Written::of(text), "is a stream, for between, noise or drift"))
            }
            Meaning::Row { .. } => {
                Err(Problem::Wrong(Written::of(text), "is a row, and needs a [number]"))
            }
        }
    }

    fn built_in_number(&mut self, text: &'t str) -> Result<Value> {
        match text {
            "samples" => self.number(SAMPLE_RATE as f32),
            "updates" => self.number(UPDATES_PER_SECOND as f32),
            "index" if self.owner > 0 => Ok(Value::one(At::new(Store::Voice, header::INDEX))),
            "key" => self.step(Code::Key, &[], Op::NOTHING, false, false),
            "scale" => self.step(Code::Scale, &[], Op::NOTHING, false, false),
            "due" => {
                self.only_in_play("due")?;
                let due = At::new(self.own_store(), header::DUE);
                self.step(Code::Due, &[], due, true, false)
            }
            _ => Err(Problem::Unknown(Written::of(text))),
        }
    }

    /// One number of a row.
    fn element(&mut self, text: &'t str, words: &mut Reader<'t>) -> Result<Value> {
        let index = self.still_number(words)?;
        words.expect("]")?;
        let name = self.find(text).ok_or(Problem::Unknown(Written::of(text)))?;
        let Meaning::Row { at, count, .. } = name.meaning else {
            return Err(Problem::Wrong(Written::of(text), "is not a row"));
        };
        let count = self.number(f32::from(count))?;
        self.step(Code::Get, &[index, count], at, false, false)
    }

    /// The first inputs of a function, each read by `read`.
    pub(super) fn inputs<const COUNT: usize>(
        &mut self,
        words: &mut Reader<'t>,
        read: fn(&mut Self, &mut Reader<'t>) -> Result<Value>,
    ) -> Result<[Value; COUNT]> {
        let mut inputs = [Value::one(Op::NOTHING); COUNT];
        for (index, input) in inputs.iter_mut().enumerate() {
            if index > 0 {
                words.expect(",")?;
            }
            *input = read(self, words)?;
        }
        Ok(inputs)
    }

    /// The signal that a function changes, and the comma after it.
    fn first_input(&mut self, words: &mut Reader<'t>) -> Result<Value> {
        let input = self.formula(words)?;
        self.expect_number(input)?;
        words.expect(",").map(|()| input)
    }

    /// All of them, for a function that always has as many. Then the closing bracket.
    fn all_inputs<const COUNT: usize>(&mut self, words: &mut Reader<'t>) -> Result<[Value; COUNT]> {
        let inputs = self.inputs(words, Self::formula)?;
        words.expect(")")?;
        Ok(inputs)
    }

    fn function(&mut self, name: &'t str, words: &mut Reader<'t>) -> Result<Value> {
        let one = match name {
            "exp2" => Code::Exp2,
            "abs" => Code::Abs,
            "sign" => Code::Sign,
            "whole" => Code::Whole,
            "ease" => Code::Ease,
            "grains" => Code::Grains,
            "fading" => Code::Fading,
            "swap" => Code::Swap,
            "place" => Code::Place,
            _ => Code::Copy,
        };
        if one != Code::Copy {
            let inputs = self.all_inputs::<1>(words)?;
            if one == Code::Place {
                self.expect_mono(inputs[0])?;
            }
            return self.pure(one, &inputs);
        }
        match name {
            "min" => self.all_inputs::<2>(words).and_then(|inputs| self.pure(Code::Min, &inputs)),
            "max" => self.all_inputs::<2>(words).and_then(|inputs| self.pure(Code::Max, &inputs)),
            "clamp" => {
                self.all_inputs::<3>(words).and_then(|inputs| self.pure(Code::Clamp, &inputs))
            }
            "if" => self.all_inputs::<3>(words).and_then(|inputs| self.pure(Code::If, &inputs)),
            "pair" => {
                let inputs = self.all_inputs::<2>(words)?;
                for input in inputs {
                    self.expect_mono(input)?;
                }
                self.pure(Code::Pair, &inputs)
            }
            "left" | "right" => {
                let [value] = self.all_inputs(words)?;
                self.expect_number(value)?;
                let ear = usize::from(value.is_stereo && name == "right");
                Ok(Value { at: value.at.plus(ear), is_stereo: false, ..value })
            }
            "sine" => {
                let value = self.formula(words)?;
                if value.kind == Kind::Number {
                    words.expect(")")?;
                    return self.pure(Code::Sine, &[value]);
                }
                let times = if words.eat(",") { self.formula(words)? } else { self.number(1.0)? };
                words.expect(")")?;
                if self
                    .known(times, 0)
                    .is_none_or(|times| times < 0.0 || times as u32 as f32 != times)
                {
                    return Err(Problem::Expected("a whole number of times"));
                }
                self.step(Code::SineOf, &[value, times], Op::NOTHING, true, value.is_stereo)
            }
            "turn" => {
                let [value] = self.all_inputs(words)?;
                if value.kind != Kind::Phase {
                    return Err(Problem::Expected("a phase"));
                }
                self.step(Code::Turn, &[value], Op::NOTHING, true, value.is_stereo)
            }
            "note" => self.harmony_function::<2>(Code::Note, words),
            "neighbor" => self.harmony_function::<3>(Code::Neighbor, words),
            "between" | "repeatable" | "drift" => self.random_function(name, words),
            _ if IN_PLAY.contains(&name) => {
                self.only_in_play(name)?;
                self.signal_function(name, words)
            }
            _ => Err(Problem::Unknown(Written::of(name))),
        }
    }

    /// One that asks the key and the scale, and so cannot be known from the file.
    fn harmony_function<const COUNT: usize>(
        &mut self,
        code: Code,
        words: &mut Reader<'t>,
    ) -> Result<Value> {
        let inputs = self.inputs::<COUNT>(words, Self::still_number)?;
        words.expect(")")?;
        self.step(code, &inputs, Op::NOTHING, false, false)
    }

    /// The name of a stream after a comma, or the usual one. Then the closing bracket.
    fn last_stream(&mut self, words: &mut Reader<'t>) -> Result<At> {
        let stream = if words.eat(",") {
            let name = words.name().ok_or(Problem::Expected("the name of a stream"))?;
            self.stream_called(name)?
        } else {
            self.usual_stream()
        };
        words.expect(")")?;
        Ok(stream)
    }

    fn random_function(&mut self, name: &str, words: &mut Reader<'t>) -> Result<Value> {
        self.not_in_play(name)?;
        let first = self.still_number(words)?;
        if name == "drift" {
            if self.section != Section::Update || self.repeats > 0 {
                return Err(Problem::Wrong(
                    Written::of(name),
                    "only goes in update, and not in a repeat",
                ));
            }
            let stream = self.last_stream(words)?;
            let state = self.new_words(4)?;
            // It has finished the move before the first one.
            let one = self.number(1.0)?;
            self.begin_with(Sink::BeginOnce, |builder| {
                builder.push_op(Op { to: state.plus(2), a: one.at, ..Op::new(Code::Copy) })
            })?;
            let stream = Value { at: stream, ..first };
            return self.step(Code::Drift, &[first, stream], state, false, false);
        }
        words.expect(",")?;
        let second = self.still_number(words)?;
        let stream = self.last_stream(words)?;
        let code = if name == "between" { Code::Between } else { Code::Repeatable };
        self.step(code, &[first, second], stream, false, false)
    }

    /// Adds steps that run before the signals do.
    fn begin_with<T>(
        &mut self,
        sink: Sink,
        read: impl FnOnce(&mut Self) -> Result<T>,
    ) -> Result<T> {
        let before = replace(&mut self.sink, sink);
        let result = read(self);
        self.sink = before;
        result
    }

    /// Reads a formula that is worked out as the voice starts, and leaves it at `to`.
    fn beginning(&mut self, sink: Sink, words: &mut Reader<'t>, to: At) -> Result<()> {
        self.begin_with(sink, |builder| {
            let value = builder.still_number(words)?;
            builder.push_op(Op { to, a: value.at, ..Op::new(Code::Copy) })
        })
    }

    fn signal_function(&mut self, name: &str, words: &mut Reader<'t>) -> Result<Value> {
        match name {
            "noise" => {
                let stream = if words.eat(")") {
                    self.usual_stream()
                } else {
                    let name = words.name().ok_or(Problem::Expected("the name of a stream"))?;
                    words.expect(")")?;
                    self.stream_called(name)?
                };
                self.keep_for_noise(stream)?;
                self.step(Code::Noise, &[], stream, true, true)
            }
            "smooth" => {
                let input = self.first_input(words)?;
                let hertz = self.still(words)?;
                words.expect(")")?;
                self.filter(Code::Smooth, 1, &[input, hertz])
            }
            "band" => {
                let input = self.first_input(words)?;
                let [low, high] = self.inputs(words, Self::still)?;
                let inputs = [input, low, high];
                let steps = if words.eat(",") { self.formula(words)? } else { self.number(2.0)? };
                words.expect(")")?;
                match self.known(steps, 0) {
                    Some(1.0) => self.filter(Code::Band1, 2, &inputs),
                    Some(2.0) => self.filter(Code::Band2, 3, &inputs),
                    _ => Err(Problem::Expected("1 or 2 steps")),
                }
            }
            "ring" => {
                let input = self.first_input(words)?;
                let [hertz, seconds] = self.inputs(words, Self::still)?;
                let value = self.filter(Code::Ring, 2, &[input, hertz, seconds])?;
                if words.eat(",") {
                    let state = self.last_op().map_or(Op::NOTHING, |op| op.state);
                    if value.is_stereo {
                        return Err(Problem::Expected("one ear only for a ring that is struck"));
                    }
                    self.beginning(Sink::Begin, words, state)?;
                }
                words.expect(")")?;
                Ok(value)
            }
            "rings" => {
                let [push] = self.all_inputs(words)?;
                self.expect_number(push)?;
                self.expect_mono(push)?;
                let state = self.rings()?;
                let own = &self.ops[self.own_ops_from..self.head.op_count as usize];
                if own.iter().any(|op| op.code == Code::Rings && op.state == state) {
                    return Err(Problem::Wrong(Written::of("rings"), "is used twice"));
                }
                let b = At::new(Store::Number, self.own_voice().rings as usize);
                let result = self.step(Code::Rings, &[push], state, true, false)?;
                if let Some(op) = self.last_op() {
                    op.b = b;
                }
                Ok(result)
            }
            "leak" => {
                let input = self.first_input(words)?;
                let keep = self.still_number(words)?;
                let state = self.new_zeros(input.ears())?;
                if words.eat(",") {
                    self.beginning(Sink::Begin, words, state)?;
                    if input.is_stereo {
                        let to = state.plus(1);
                        self.begin_with(Sink::Begin, |builder| {
                            builder.push_op(Op { to, a: state, ..Op::new(Code::Copy) })
                        })?;
                    }
                }
                words.expect(")")?;
                self.step(Code::Leak, &[input, keep], state, true, input.is_stereo)
            }
            "line" => {
                let state = self.new_words(1)?;
                self.beginning(Sink::Begin, words, state)?;
                words.expect(",")?;
                let step = self.still_number(words)?;
                words.expect(")")?;
                self.step(Code::Line, &[step], state, true, false)
            }
            "phase" => {
                let [turns] = self.all_inputs(words)?;
                self.expect_number(turns)?;
                let state = self.new_zeros(turns.ears())?;
                let value = self.step(Code::Phase, &[turns], state, true, turns.is_stereo)?;
                Ok(Value { kind: Kind::Phase, ..value })
            }
            "touch" => {
                let seconds = self.still_number(words)?;
                words.expect(")")?;
                let state = self.new_zeros(1)?;
                self.step(Code::Touch, &[seconds], state, true, false)
            }
            "glide" => {
                let mut again = *words;
                let value = self.still(words)?;
                words.expect(")")?;
                let state = self.new_words(Glide::WORDS * value.ears())?;
                self.begin_with(Sink::BeginOnce, |builder| {
                    let value = builder.still(&mut again)?;
                    for ear in 0..value.ears() {
                        let (to, a) = (state.plus(Glide::WORDS * ear), value.at.plus(ear));
                        builder.push_op(Op { to, a, ..Op::new(Code::Copy) })?;
                    }
                    Ok(())
                })?;
                self.step(Code::Glide, &[value], state, true, value.is_stereo)
            }
            "tone" => {
                let hertz = self.still_number(words)?;
                words.expect(")")?;
                let state = self.new_words(crate::tone::Tone::WORDS)?;
                self.step(Code::Tone, &[hertz], state, true, false)
            }
            _ => Err(Problem::Unknown(Written::of(name))),
        }
    }

    /// Words for what a signal remembers, which are 0 as it starts and whenever it is struck.
    fn new_zeros(&mut self, count: usize) -> Result<At> {
        let state = self.new_words(count)?;
        let zero = self.number(0.0)?;
        for place in 0..count {
            self.begin_with(Sink::Begin, |builder| {
                builder.push_op(Op { to: state.plus(place), a: zero.at, ..Op::new(Code::Copy) })
            })?;
        }
        Ok(state)
    }

    /// A step that remembers this many numbers for each ear.
    pub(super) fn filter(&mut self, code: Code, words: usize, inputs: &[Value]) -> Result<Value> {
        self.expect_number(inputs[0])?;
        let is_stereo = inputs.iter().any(|input| input.is_stereo);
        let state = self.new_words(words * (1 + usize::from(is_stereo)))?;
        self.step(code, inputs, state, true, is_stereo)
    }

    /// Which signal `out` is, once play has been read.
    pub(crate) fn finish_play(&mut self) -> Result<()> {
        let found = self.find("out").filter(|name| name.owner == self.owner);
        let Some(Name { meaning: Meaning::Value(Value { at, kind: Kind::Number, .. }), .. }) =
            found
        else {
            return Err(Problem::Missing(Written::of("out")));
        };
        self.own_voice().out = at.index() as u8;
        Ok(())
    }
}
