//! Keeps the finished mix from ever getting too loud.

/// The loudest a sample can be: 1 dB below full level, which leaves headphones and
/// speakers a little room.
const CEILING: f32 = 0.891;

/// How much the gain comes back with each frame, about 3 dB a second. It is slow so that
/// the change is hard to hear.
const RECOVERY: f32 = 1.000_007_2;

/// Turns the whole mix down when it would pass the ceiling, then slowly back up.
///
/// It turns down at once, on the very frame that needs it, so it never has to look ahead
/// and adds no delay. A mix that stays under the ceiling passes through untouched.
pub(crate) struct Limiter {
    gain: f32,
}

impl Limiter {
    pub(crate) const fn new() -> Self {
        Self { gain: 1.0 }
    }

    /// Both ears are turned down together, so nothing moves to one side.
    pub(crate) fn next(&mut self, [left, right]: [f32; 2]) -> [f32; 2] {
        let peak = left.abs().max(right.abs());
        self.gain = (self.gain * RECOVERY).min(1.0);
        if peak * self.gain > CEILING {
            self.gain = CEILING / peak;
        }
        [left * self.gain, right * self.gain]
    }
}
