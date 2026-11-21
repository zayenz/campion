//! The seeded random number generator that every Campion family's instance
//! generators use.
//!
//! [`SplitMix64`] gives the same stream on every platform and in every release,
//! so a generator's seed pins its instance. Benchmark manifests record the
//! checksums of generated instances, so the stream and both bounded draws must
//! never change.
//!
//! ```
//! use campion_random::SplitMix64;
//!
//! let mut random = SplitMix64::new(7);
//! let die = 1 + random.below(6);
//! assert!((1..=6).contains(&die));
//! ```

/// The SplitMix64 generator of Steele, Lea and Flood (OOPSLA 2014).
#[derive(Clone, Debug)]
pub struct SplitMix64 {
    state: u64,
}

/// The increment of the state per draw, the odd number closest to 2^64 over the
/// golden ratio.
const GAMMA: u64 = 0x9e37_79b9_7f4a_7c15;

impl SplitMix64 {
    /// Returns the generator whose stream `seed` picks.
    pub const fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    /// Returns the next number of the stream.
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(GAMMA);
        let mut mixed = self.state;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^ (mixed >> 31)
    }

    /// Passes over the next `draws` numbers of the stream in constant time.
    pub fn skip(&mut self, draws: u64) {
        self.state = self.state.wrapping_add(draws.wrapping_mul(GAMMA));
    }

    /// Returns a value below `bound`, which must not be zero, without bias.
    /// Bounds can reach past 2^63, where a plain modulo would make low values
    /// twice as likely, so draws under `2^64 % bound` are thrown away. At most
    /// half of all draws are, and the stream holds every value, so this ends.
    pub fn below(&mut self, bound: u64) -> u64 {
        let first_accepted = bound.wrapping_neg() % bound;
        loop {
            let draw = self.next_u64();
            if draw >= first_accepted {
                return draw % bound;
            }
        }
    }

    /// Returns a value below `bound`, which must not be zero, as one draw
    /// modulo `bound`. The result is biased towards low values, by up to
    /// `bound / 2^64`, which is negligible for the small bounds where this is
    /// used. It stays because the generators that used it first have their
    /// instances pinned by checksum, and [`below`](Self::below) would change
    /// them. New code uses `below`.
    pub fn below_biased(&mut self, bound: u64) -> u64 {
        self.next_u64() % bound
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEED: u64 = 1234567;

    #[test]
    fn the_stream_matches_the_reference() {
        let mut random = SplitMix64::new(SEED);
        let draws: Vec<u64> = (0..3).map(|_| random.next_u64()).collect();
        assert_eq!(draws, [6457827717110365317, 3203168211198807973, 9817491932198370423]);
    }

    #[test]
    fn skipping_passes_over_draws() {
        let mut skipped = SplitMix64::new(SEED);
        skipped.skip(2);
        let mut stepped = SplitMix64::new(SEED);
        stepped.next_u64();
        stepped.next_u64();
        assert_eq!(skipped.next_u64(), stepped.next_u64());
    }

    #[test]
    fn unbiased_draws_match_the_reference() {
        let mut random = SplitMix64::new(SEED);
        let draws: Vec<u64> = (0..3).map(|_| random.below(10)).collect();
        assert_eq!(draws, [7, 3, 3]);
        // This bound throws away draws under 2^63 - 1, such as the first two of
        // the stream, so the first result is the third draw minus the bound.
        let mut random = SplitMix64::new(SEED);
        let draws: Vec<u64> = (0..3).map(|_| random.below((1 << 63) + 1)).collect();
        assert_eq!(draws, [594119895343594614, 7185550822603448012, 1672153600360275588]);
    }

    #[test]
    fn biased_draws_match_the_reference() {
        let mut random = SplitMix64::new(SEED);
        let draws: Vec<u64> = (0..3).map(|_| random.below_biased(100)).collect();
        assert_eq!(draws, [17, 73, 23]);
    }
}
