//! The crate's draws from `campion-random`'s seeded generator: indices, sets of
//! distinct indices and floating-point values, which stay the same on every platform
//! and in every release.

use campion_random::SplitMix64;

/// Returns an index below `bound`, which must not be zero, without bias.
pub(crate) fn index_below(random: &mut SplitMix64, bound: usize) -> usize {
    // Below `bound`, which came from a `usize`.
    random.below(bound as u64) as usize
}

/// Returns `count` distinct indices below `bound`, in the order drawn, by a partial
/// Fisher-Yates shuffle of all the indices. `count` must be at most `bound`.
pub(crate) fn distinct_indices(random: &mut SplitMix64, bound: usize, count: usize) -> Vec<usize> {
    let mut indices: Vec<usize> = (0..bound).collect();
    for chosen in 0..count {
        let pick = chosen + index_below(random, bound - chosen);
        indices.swap(chosen, pick);
    }
    indices.truncate(count);
    indices
}

/// Returns a value in [0, 1) from the top 53 bits of a draw, which `f64` holds
/// exactly.
pub(crate) fn unit_f64(random: &mut SplitMix64) -> f64 {
    const SCALE: f64 = 1.0 / (1_u64 << 53) as f64;
    (random.next_u64() >> 11) as f64 * SCALE
}

/// Returns a value in (0, 1), the midpoint of one of 2^52 equal steps, from the top
/// 52 bits of a draw. Each midpoint takes 53 bits, which `f64` holds exactly, so the
/// value is never 0 or 1 and its logarithm is finite and negative.
#[cfg(feature = "experimental")]
pub(crate) fn open_unit_f64(random: &mut SplitMix64) -> f64 {
    const SCALE: f64 = 1.0 / (1_u64 << 52) as f64;
    ((random.next_u64() >> 12) as f64 + 0.5) * SCALE
}
