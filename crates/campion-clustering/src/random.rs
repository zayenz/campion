//! The crate's small random number generator, which keeps seeded results the same
//! on every platform and in every release.

/// The SplitMix64 generator of Steele, Lea and Flood (OOPSLA 2014).
pub(crate) struct SplitMix64 {
    pub(crate) state: u64,
}

impl SplitMix64 {
    pub(crate) fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut mixed = self.state;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^ (mixed >> 31)
    }

    /// Returns a value below `bound`, which must not be zero, without bias.
    /// Draws under `2^64 % bound` are thrown away, so that every value is equally
    /// likely. At most half of all draws are, and the stream holds every value, so
    /// this ends.
    pub(crate) fn below(&mut self, bound: usize) -> usize {
        let bound = bound as u64;
        let first_accepted = bound.wrapping_neg() % bound;
        loop {
            let draw = self.next();
            if draw >= first_accepted {
                // Below `bound`, which came from a `usize`.
                return (draw % bound) as usize;
            }
        }
    }

    /// Returns a value in [0, 1) from the top 53 bits of a draw, which `f64` holds
    /// exactly.
    pub(crate) fn unit_f64(&mut self) -> f64 {
        const SCALE: f64 = 1.0 / (1_u64 << 53) as f64;
        (self.next() >> 11) as f64 * SCALE
    }

    /// Returns a value in (0, 1), the midpoint of one of 2^52 equal steps, from the top
    /// 52 bits of a draw. Each midpoint takes 53 bits, which `f64` holds exactly, so the
    /// value is never 0 or 1 and its logarithm is finite and negative.
    #[cfg(feature = "experimental")]
    pub(crate) fn open_unit_f64(&mut self) -> f64 {
        const SCALE: f64 = 1.0 / (1_u64 << 52) as f64;
        ((self.next() >> 12) as f64 + 0.5) * SCALE
    }
}
