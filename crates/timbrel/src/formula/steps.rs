//! Puts steps together, and works out at once what the file alone decides.

use super::{Builder, Kind, Result, Sink, Value};
use crate::arithmetic::evaluate;
use crate::file::Problem;
use crate::program::{
    At, Code, MAX_NUMBERS, MAX_OPS, MAX_SIGNALS, MAX_TEMPORARIES, MAX_VOICE_SIGNALS, Op, Store,
};

/// How many numbers there can be in all formulas together, with what they come to before the
/// sound plays.
const MOST_SEARCHES: u32 = 2_048;

impl<'t, 'p> Builder<'t, 'p> {
    pub(super) fn push_op(&mut self, op: Op) -> Result<()> {
        let kept = match self.sink {
            Sink::Main => {
                let count = self.head.op_count as usize;
                if count == MAX_OPS {
                    return Err(Problem::TooMany("formulas"));
                }
                if count == self.ops.len() {
                    return Err(Problem::NoRoom);
                }
                self.ops[count] = op;
                self.head.op_count += 1;
                return Ok(());
            }
            Sink::Begin => &mut self.begin,
            Sink::BeginOnce => &mut self.begin_once,
        };
        let place = kept.ops.get_mut(kept.count).ok_or(Problem::TooMany("signals"))?;
        *place = op;
        kept.count += 1;
        Ok(())
    }

    pub(super) fn last_op(&mut self) -> Option<&mut Op> {
        let count = self.head.op_count as usize;
        self.ops[..count].last_mut()
    }

    pub(super) fn push_number(&mut self, number: f32) -> Result<At> {
        let count = self.head.number_count as usize;
        if count == MAX_NUMBERS {
            return Err(Problem::TooMany("different numbers"));
        }
        if count == self.numbers.len() {
            return Err(Problem::NoRoom);
        }
        self.numbers[count] = number;
        self.head.number_count += 1;
        Ok(At::new(Store::Number, count))
    }

    pub(super) fn number(&mut self, number: f32) -> Result<Value> {
        // Each takes a search, and a file is read while the sound plays.
        self.searches += 1;
        if self.searches > MOST_SEARCHES {
            return Err(Problem::TooMany("numbers"));
        }
        let known = &self.numbers[..self.head.number_count as usize];
        let at = match known.iter().position(|known| known.to_bits() == number.to_bits()) {
            Some(index) => At::new(Store::Number, index),
            None => self.push_number(number)?,
        };
        Ok(Value::one(at))
    }

    /// The number that a value is, if the file alone decides it.
    pub(super) fn known(&self, value: Value, ear: usize) -> Option<f32> {
        let at = value.at.plus(ear * usize::from(value.is_stereo));
        (at.store() == Store::Number).then(|| self.numbers[at.index()])
    }

    /// A place for a result that has no name yet.
    pub(super) fn new_result(&mut self, is_signal: bool, is_stereo: bool) -> Result<At> {
        let ears = 1 + usize::from(is_stereo);
        if is_signal {
            let place = if self.owner == 0 { Store::Signal } else { Store::VoiceSignal };
            let at = At::new(place, self.signals);
            self.signals += ears;
            if self.owner == 0 {
                self.sound_signals = self.sound_signals.max(self.signals);
            }
            return self.check_signals().map(|()| at);
        }
        let at = At::new(Store::Temporary, self.temporaries);
        self.temporaries += ears;
        if self.temporaries > MAX_TEMPORARIES {
            return Err(Problem::Expected("a shorter formula"));
        }
        Ok(at)
    }

    pub(super) fn check_signals(&self) -> Result<()> {
        let has_room = self.sound_signals + self.setting_signals <= MAX_SIGNALS
            && (self.owner == 0 || self.signals <= MAX_VOICE_SIGNALS);
        if has_room { Ok(()) } else { Err(Problem::TooMany("signals at once")) }
    }

    /// Adds arithmetic, or works it out now if the file has all of its numbers.
    pub(super) fn pure(&mut self, code: Code, inputs: &[Value]) -> Result<Value> {
        for input in inputs {
            self.expect_number(*input)?;
        }
        let is_stereo = match code {
            Code::Pair | Code::Swap | Code::Place => true,
            _ => inputs.iter().any(|input| input.is_stereo),
        };
        let mut known = [[[0.0]; 3]; 2];
        let is_known = inputs.iter().enumerate().all(|(which, input)| {
            (0..2).all(|ear| {
                let number = self.known(*input, ear);
                known[ear][which] = [number.unwrap_or_default()];
                number.is_some()
            })
        });
        if is_known {
            let results = evaluate(code, known, 2).map(|[result]| result);
            if !is_stereo {
                return self.number(results[0]);
            }
            let at = self.push_number(results[0])?;
            self.push_number(results[1])?;
            return Ok(Value { at, kind: Kind::Number, is_stereo });
        }
        let is_signal = inputs.iter().any(|input| input.at.is_signal());
        self.step(code, inputs, Op::NOTHING, is_signal, is_stereo)
    }

    /// Adds any step that has a result.
    pub(super) fn step(
        &mut self,
        code: Code,
        inputs: &[Value],
        state: At,
        is_signal: bool,
        is_stereo: bool,
    ) -> Result<Value> {
        let to = self.new_result(is_signal, is_stereo)?;
        let op = op_with(code, inputs, state);
        self.push_op(Op { to, stereo: op.stereo | u8::from(is_stereo), ..op })?;
        Ok(Value { at: to, kind: Kind::Number, is_stereo })
    }

    pub(super) fn expect_number(&self, value: Value) -> Result<()> {
        match value.kind {
            Kind::Number => Ok(()),
            Kind::Phase => Err(Problem::Expected("sine(...) or turn(...) around a phase")),
        }
    }

    /// Refuses a signal where a filter or the like needs a number that holds still.
    pub(super) fn expect_still(&self, value: Value) -> Result<Value> {
        self.expect_number(value)?;
        if value.at.is_signal() {
            return Err(Problem::Expected(
                "something that is worked out in update, not on every sample",
            ));
        }
        Ok(value)
    }

    pub(super) fn expect_mono(&self, value: Value) -> Result<Value> {
        if value.is_stereo { Err(Problem::Expected("one number, not two ears")) } else { Ok(value) }
    }
}

/// A step with these inputs, and no place for a result yet.
pub(super) fn op_with(code: Code, inputs: &[Value], state: At) -> Op {
    let mut op = Op { state, ..Op::new(code) };
    for (which, input) in inputs.iter().enumerate() {
        *[&mut op.a, &mut op.b, &mut op.c][which] = input.at;
        op.stereo |= u8::from(input.is_stereo) << (which + 1);
    }
    op
}

/// Whether the step leaves one result at `to`, and does nothing else there.
pub(super) fn has_result(code: Code) -> bool {
    !matches!(code, Code::AddTo | Code::AddVoices | Code::Again)
}
