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
    /// Bounds can reach past 2^63, where a plain modulo would make low values
    /// twice as likely, so draws under `2^64 % bound` are thrown away. At most
    /// half of all draws are, and the stream holds every value, so this ends.
    pub(crate) fn below(&mut self, bound: u64) -> u64 {
        let first_accepted = bound.wrapping_neg() % bound;
        loop {
            let draw = self.next();
            if draw >= first_accepted {
                return draw % bound;
            }
        }
    }
}
