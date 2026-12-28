//! The arithmetic of formulas, for single numbers and for signals.
//!
//! Everything works on `LANES` numbers side by side, one for each voice that is worked out at
//! the same time.

use core::array::from_fn;
use core::f32::consts::LOG2_E;

use crate::SAMPLE_RATE;
use crate::math::{TURN, ease, exp2, share_between_ears, sine};
use crate::program::Code;
use crate::random::grains;

/// Says once what each step does, for one number at a time. `$one`, `$two` and `$three` are
/// macros that do it to all of them.
macro_rules! what_it_does {
    ($code:expr, $one:ident, $two:ident, $three:ident) => {
        match $code {
            Code::Copy => $one!(|a: f32| a),
            Code::Negate => $one!(|a: f32| -a),
            Code::Exp2 => $one!(any_exp2),
            Code::Abs => $one!(f32::abs),
            Code::Sign => $one!(f32::signum),
            Code::Whole => $one!(whole),
            Code::Ease => $one!(ease),
            Code::Sine => $one!(|turns: f32| sine(phase_of(turns))),
            Code::Grains => $one!(grains),
            Code::Fading => $one!(|seconds: f32| any_exp2(-LOG2_E / (seconds * SAMPLES))),
            Code::Turn => $one!(|phase: f32| phase.to_bits() as f32 * (1.0 / TURN)),
            Code::SineOf => {
                $two!(|phase: f32, times: f32| { sine(phase.to_bits().wrapping_mul(times as u32)) })
            }
            Code::Add => $two!(|a: f32, b: f32| a + b),
            Code::Subtract => $two!(|a: f32, b: f32| a - b),
            Code::Multiply => $two!(|a: f32, b: f32| a * b),
            Code::Divide => $two!(|a: f32, b: f32| a / b),
            Code::Remainder => $two!(remainder),
            Code::Less => $two!(|a: f32, b: f32| truth(a < b)),
            Code::LessOrEqual => $two!(|a: f32, b: f32| truth(a <= b)),
            Code::Equal => $two!(|a: f32, b: f32| truth(a == b)),
            Code::NotEqual => $two!(|a: f32, b: f32| truth(a != b)),
            Code::And => $two!(|a: f32, b: f32| truth(a != 0.0 && b != 0.0)),
            Code::Or => $two!(|a: f32, b: f32| truth(a != 0.0 || b != 0.0)),
            Code::Min => $two!(|a: f32, b: f32| if b < a { b } else { a }),
            Code::Max => $two!(|a: f32, b: f32| if b > a { b } else { a }),
            Code::Clamp => $three!(|a: f32, low: f32, high: f32| {
                let a = if a < low { low } else { a };
                if a > high { high } else { a }
            }),
            Code::If => $three!(|a: f32, b: f32, c: f32| if a != 0.0 { b } else { c }),
            // Everything else needs more than numbers.
            _ => $one!(|_: f32| 0.0),
        }
    };
}

/// Works out one step. `inputs` is what it works on, for each ear. With one ear, the second
/// result means nothing.
#[inline(always)]
pub(crate) fn evaluate<const LANES: usize>(
    code: Code,
    [left, right]: [[[f32; LANES]; 3]; 2],
    ears: usize,
) -> [[f32; LANES]; 2] {
    match code {
        Code::Pair => [left[0], left[1]],
        Code::Swap => [right[0], left[0]],
        Code::Place => place(left[0]),
        _ => {
            let first = evaluate_one(code, left);
            [first, if ears == 2 { evaluate_one(code, right) } else { first }]
        }
    }
}

#[inline(always)]
fn evaluate_one<const LANES: usize>(code: Code, [a, b, c]: [[f32; LANES]; 3]) -> [f32; LANES] {
    macro_rules! one {
        ($work:expr) => {
            a.map($work)
        };
    }
    macro_rules! two {
        ($work:expr) => {
            from_fn(|lane| $work(a[lane], b[lane]))
        };
    }
    macro_rules! three {
        ($work:expr) => {
            from_fn(|lane| $work(a[lane], b[lane], c[lane]))
        };
    }
    what_it_does!(code, one, two, three)
}

/// What a step for a signal works on: numbers that hold still, or some for each frame.
#[derive(Clone, Copy)]
pub(crate) enum Input<'a, const LANES: usize> {
    Still([f32; LANES]),
    Changing(&'a [[f32; LANES]]),
}

/// Works out one step for one ear, for as many frames as there are results.
pub(crate) fn evaluate_all<const LANES: usize>(
    code: Code,
    results: &mut [[f32; LANES]],
    [a, b, c]: [Input<'_, LANES>; 3],
) {
    macro_rules! one {
        ($work:expr) => {
            one(results, a, $work)
        };
    }
    macro_rules! two {
        ($work:expr) => {
            two(results, a, b, $work)
        };
    }
    macro_rules! three {
        ($work:expr) => {
            three(results, [a, b, c], $work)
        };
    }
    what_it_does!(code, one, two, three)
}

#[inline(always)]
fn one<const LANES: usize>(
    results: &mut [[f32; LANES]],
    a: Input<'_, LANES>,
    work: impl Fn(f32) -> f32,
) {
    match a {
        Input::Still(a) => results.fill(a.map(work)),
        Input::Changing(a) => {
            let numbers = results.as_flattened_mut().iter_mut().zip(a.as_flattened());
            numbers.for_each(|(result, a)| *result = work(*a));
        }
    }
}

#[inline(always)]
fn two<const LANES: usize>(
    results: &mut [[f32; LANES]],
    a: Input<'_, LANES>,
    b: Input<'_, LANES>,
    work: impl Fn(f32, f32) -> f32,
) {
    match (a, b) {
        (Input::Still(a), Input::Still(b)) => results.fill(from_fn(|lane| work(a[lane], b[lane]))),
        (Input::Changing(a), Input::Still(b)) => {
            for (result, a) in results.iter_mut().zip(a) {
                *result = from_fn(|lane| work(a[lane], b[lane]));
            }
        }
        (Input::Still(a), Input::Changing(b)) => {
            for (result, b) in results.iter_mut().zip(b) {
                *result = from_fn(|lane| work(a[lane], b[lane]));
            }
        }
        (Input::Changing(a), Input::Changing(b)) => {
            let numbers = a.as_flattened().iter().zip(b.as_flattened());
            let numbers = results.as_flattened_mut().iter_mut().zip(numbers);
            numbers.for_each(|(result, (a, b))| *result = work(*a, *b));
        }
    }
}

/// Rarely needed, so it is short instead of fast.
#[inline(always)]
fn three<const LANES: usize>(
    results: &mut [[f32; LANES]],
    inputs: [Input<'_, LANES>; 3],
    work: impl Fn(f32, f32, f32) -> f32,
) {
    for (frame, result) in results.iter_mut().enumerate() {
        let [a, b, c] = inputs.map(|input| match input {
            Input::Still(numbers) => numbers,
            Input::Changing(numbers) => numbers[frame],
        });
        *result = from_fn(|lane| work(a[lane], b[lane], c[lane]));
    }
}

/// How loud something is in the left and the right ear, for each lane.
#[inline(always)]
pub(crate) fn place<const LANES: usize>(direction: [f32; LANES]) -> [[f32; LANES]; 2] {
    let ears = direction.map(share_between_ears);
    [ears.map(|(left, _)| left), ears.map(|(_, right)| right)]
}

const SAMPLES: f32 = SAMPLE_RATE as f32;

fn truth(is_true: bool) -> f32 {
    if is_true { 1.0 } else { 0.0 }
}

/// Takes away what is after the point.
fn whole(number: f32) -> f32 {
    /// From here on, every number is whole.
    const ALL_WHOLE: f32 = 8_388_608.0;
    if number.abs() < ALL_WHOLE { number as i32 as f32 } else { number }
}

/// What is left of `a` after taking away `b` as often as it fits.
///
/// Dividing takes longer the more often that is, up to a hundred times as long. So past the point
/// where a number is too rough to say what is left, there is nothing.
fn remainder(a: f32, b: f32) -> f32 {
    const ROUGH: f32 = 16_777_216.0;
    let is_rough = b != 0.0 && a.is_finite() && a.abs() >= b.abs() * ROUGH;
    if is_rough { 0.0 } else { a % b }
}

/// Two to the power of `x`, for any `x`. The result is never more than about 10^38.
fn any_exp2(x: f32) -> f32 {
    exp2(x.clamp(-125.0, 127.0))
}

/// Where this many turns end. Only the part after the last whole turn counts.
fn phase_of(turns: f32) -> u32 {
    let part = remainder(turns, 1.0);
    // Below 0 it turns the other way.
    if part < 0.0 { ((-part * TURN) as u32).wrapping_neg() } else { (part * TURN) as u32 }
}
