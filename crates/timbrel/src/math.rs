//! Math that gives the same bits everywhere.

/// A quarter of a turn, for phases where the full range of `u32` is one turn.
pub(crate) const QUARTER_TURN: u32 = 1 << 30;

/// A whole turn, in the same units.
pub(crate) const TURN: f32 = 4_294_967_296.0;

/// Cosine of a phase. See [`sine`].
pub(crate) fn cosine(phase: u32) -> f32 {
    sine(phase.wrapping_add(QUARTER_TURN))
}

/// Sine of a phase where the full range of `u32` is one turn.
///
/// Whole-number phase wraps exactly, so a tone keeps its pitch all night. The
/// result is within 2.5e-7 of the true sine and never exceeds 1.
pub(crate) fn sine(phase: u32) -> f32 {
    // The closest five-term odd polynomial to sin(pi/2 * z) on [-1, 1].
    #[expect(clippy::approx_constant, reason = "fitted, and not quite pi/2")]
    const COEFFICIENTS: [f32; 5] =
        [1.570_796_3, -0.645_963_3, 0.079_688_22, -0.004_671_836_7, 0.000_150_626_85];
    const QUARTER: i32 = QUARTER_TURN as i32;

    // Mirror the outer half of the turn, so only -1/4 to 1/4 turn is left.
    let signed = phase as i32;
    let folded =
        if (-QUARTER..=QUARTER).contains(&signed) { signed } else { i32::MIN.wrapping_sub(signed) };
    let z = folded as f32 * (1.0 / QUARTER as f32);
    let square = z * z;
    let sum = COEFFICIENTS.iter().rev().fold(0.0, |sum, &coefficient| sum * square + coefficient);
    sum * z
}

/// How loud a sound is in the left and the right ear. `direction` runs from 0, all on the
/// left, to 1, all on the right. On the way over the two together stay as loud.
pub(crate) fn share_between_ears(direction: f32) -> (f32, f32) {
    let turn = (direction * QUARTER_TURN as f32) as u32;
    (cosine(turn), sine(turn))
}

/// Two to the power of `x`, for `x` above -126 and up to 127. Within 2 parts in 10 million.
pub(crate) fn exp2(x: f32) -> f32 {
    // The closest five-term polynomial to 2^part on [0, 1].
    const COEFFICIENTS: [f32; 6] =
        [0.999_999_9, 0.693_153_1, 0.240_153_62, 0.055_826_315, 0.008_989_343, 0.001_877_575_8];

    let whole = x as i32 - i32::from(x < 0.0);
    let part = x - whole as f32;
    let sum = COEFFICIENTS.iter().rev().fold(0.0, |sum, &coefficient| sum * part + coefficient);
    // Writing the exponent straight into the number multiplies by a power of two.
    sum * f32::from_bits(((whole + 127) as u32) << 23)
}

/// From 0 to 1 as `along` goes from 0 to 1, starting and ending gently.
pub(crate) fn ease(along: f32) -> f32 {
    let along = along.clamp(0.0, 1.0);
    along * along * (3.0 - 2.0 * along)
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::{exp2, sine};

    #[test]
    fn sine_is_close_to_the_true_value_all_the_way_round() {
        let worst = (0..=u32::MAX)
            .step_by(4_099)
            .map(|phase| {
                let turns = f64::from(phase) / 4_294_967_296.0;
                (f64::from(sine(phase)) - (turns * std::f64::consts::TAU).sin()).abs()
            })
            .fold(0.0, f64::max);
        assert!(worst < 2.5e-7, "worst error was {worst:e}");
    }

    #[test]
    fn sine_never_leaves_its_range() {
        const QUARTER: u32 = 1 << 30;
        assert_eq!(sine(0), 0.0);
        for near_peak in QUARTER - 100_000..QUARTER + 100_000 {
            assert!((0.999_999..=1.0).contains(&sine(near_peak)));
            assert!((-1.0..=-0.999_999).contains(&sine(near_peak + 2 * QUARTER)));
        }
    }

    #[test]
    fn exp2_is_close_to_the_true_value() {
        let worst = (-1_259_999..=1_270_000)
            .map(|step| {
                let x = step as f32 / 10_000.0;
                (f64::from(exp2(x)) / f64::from(x).exp2() - 1.0).abs()
            })
            .fold(0.0, f64::max);
        assert!(worst < 2e-7, "worst error was {worst:e}");
    }
}
