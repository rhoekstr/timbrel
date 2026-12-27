//! Slow change that never strays far.

use crate::layer::UPDATES_PER_SECOND;
use crate::math::ease;
use crate::random::Random;

/// Wanders between -1 and 1, and keeps coming back to the middle. Step it once an update.
///
/// It eases from one random value to the next. Each is chosen without looking at
/// the last, so it cannot creep away however long it runs.
pub(crate) struct Drift {
    random: Random,
    /// How long one move takes on average, in updates.
    updates_per_move: f32,
    from: f32,
    to: f32,
    /// How far through this move, from 0 to 1.
    progress: f32,
    step: f32,
}

impl Drift {
    /// Starts in the middle. Each move takes about `seconds`, give or take half, if `next` is
    /// called once an update.
    pub(crate) fn new(random: Random, seconds: f32) -> Self {
        let updates_per_move = seconds * UPDATES_PER_SECOND as f32;
        Self { random, updates_per_move, from: 0.0, to: 0.0, progress: 1.0, step: 0.0 }
    }

    pub(crate) fn next(&mut self) -> f32 {
        if self.progress >= 1.0 {
            self.from = self.to;
            self.to = self.random.between(-1.0, 1.0);
            self.step = 1.0 / (self.updates_per_move * self.random.between(0.5, 1.5));
            self.progress = 0.0;
        }
        self.progress += self.step;
        self.from + (self.to - self.from) * ease(self.progress)
    }
}

#[cfg(test)]
mod tests {
    use super::Drift;
    use crate::random::Random;

    #[test]
    fn it_moves_smoothly_and_stays_centered() {
        let mut drift = Drift::new(Random::new(3), 0.4);
        let (mut before, mut sum, mut lowest, mut highest) = (0.0, 0.0, 0.0_f32, 0.0_f32);
        for _ in 0..1_000_000 {
            let value = drift.next();
            // The steepest part of the longest, quickest move: 2 * 1.5 / 150.
            assert!((value - before).abs() <= 0.0201);
            before = value;
            sum += f64::from(value);
            lowest = lowest.min(value);
            highest = highest.max(value);
        }
        assert!((sum / 1e6).abs() < 0.03);
        assert!((-1.0..-0.95).contains(&lowest) && (0.95..=1.0).contains(&highest));
    }
}
