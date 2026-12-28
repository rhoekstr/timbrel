//! Seeded random numbers.

/// SplitMix64: 64 bits of state, and no repeat for 2^64 draws.
///
/// A 32-bit generator shared by 32 stereo layers would repeat in under half an hour.
#[derive(Clone)]
pub(crate) struct Random {
    state: u64,
}

/// How far the state moves for each draw.
const STEP: u64 = 0x9e37_79b9_7f4a_7c15;

impl Random {
    pub(crate) const fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    /// A generator for one part of a sound. Its numbers depend only on the
    /// seed and `key`, so adding another part never changes this one.
    pub(crate) fn for_part(seed: u64, key: [u64; 2]) -> Self {
        let state = key.iter().fold(seed, |state, part| Self::new(state ^ part).next());
        Self::new(state)
    }

    fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(STEP);
        let mut mixed = self.state;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^ (mixed >> 31)
    }

    pub(crate) const fn read(words: &[u32]) -> Self {
        Self { state: words[0] as u64 | (words[1] as u64) << 32 }
    }

    pub(crate) const fn write(&self, words: &mut [u32]) {
        words[0] = self.state as u32;
        words[1] = (self.state >> 32) as u32;
    }

    /// Takes back this many draws, so that they come again.
    pub(crate) const fn go_back(&mut self, draws: usize) {
        self.state = self.state.wrapping_sub(STEP.wrapping_mul(draws as u64));
    }

    /// Two independent values, evenly spread from -1 up to but not including 1.
    pub(crate) fn next_pair(&mut self) -> (f32, f32) {
        // The top 24 bits of each half convert to `f32` without rounding.
        let spread = |half: u32| (half as i32 >> 8) as f32 * (1.0 / 8_388_608.0);
        let bits = self.next();
        (spread((bits >> 32) as u32), spread(bits as u32))
    }

    /// Evenly spread from `low` up to `high`.
    pub(crate) fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * (0.5 + 0.5 * self.next_pair().0)
    }

    /// A seed for [`Random::for_part`]. It is the same for as long as nothing is drawn.
    pub(crate) const fn seed(&self) -> u64 {
        self.state
    }

    /// A new generator whose numbers have nothing to do with this one's.
    pub(crate) fn split(&mut self) -> Self {
        Self::new(self.next())
    }
}

/// Turns noise into separate grains: about 4,000 a second, of all sizes, and silence between.
///
/// For leaves that touch and bubbles that burst, which even noise would turn into static.
pub(crate) fn grains(noise: f32) -> f32 {
    const RAREST: f32 = 0.92;
    (noise.abs() - RAREST).max(0.0) * noise.signum() * (1.0 / (1.0 - RAREST))
}

#[cfg(test)]
mod tests {
    use super::Random;

    #[test]
    fn matches_the_published_sequence() {
        // The reference values for SplitMix64 seeded with 1234567.
        let mut random = Random::new(1_234_567);
        let drawn = [random.next(), random.next(), random.next()];
        assert_eq!(
            drawn,
            [6_457_827_717_110_365_317, 3_203_168_211_198_807_973, 9_817_491_932_198_370_423]
        );
    }

    #[test]
    fn pairs_are_centered_even_and_unrelated() {
        let mut random = Random::new(1);
        let count = 1_000_000;
        let (mut sum, mut squares, mut products) = (0.0, 0.0, 0.0);
        for _ in 0..count {
            let (a, b) = random.next_pair();
            assert!((-1.0..1.0).contains(&a) && (-1.0..1.0).contains(&b));
            sum += f64::from(a);
            squares += f64::from(a) * f64::from(a);
            products += f64::from(a) * f64::from(b);
        }
        let count = f64::from(count);
        assert!((sum / count).abs() < 0.003);
        assert!((squares / count - 1.0 / 3.0).abs() < 0.002);
        assert!((products / count).abs() < 0.002);
    }

    #[test]
    fn each_part_gets_its_own_numbers() {
        let first = |key| Random::for_part(7, key).next();
        assert_eq!(first([0, 0]), first([0, 0]));
        assert_ne!(first([0, 0]), first([1, 0]));
        assert_ne!(first([0, 1]), first([1, 0]));
    }
}
