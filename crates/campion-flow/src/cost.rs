use std::cmp::Ordering;

use campion_core::Cost;

/// A [`Cost`] that a [`Network`](crate::Network) can carry, with the checked
/// arithmetic of its total cost and its certificates.
///
/// `i64` computes a product or a sum of products in checked `i128` and narrows
/// the result once to a finite `i64`. `f64` rounds each operation in the order
/// that the caller fixes, and refuses a result that is not finite, as the
/// [network documentation](crate::network#f64) explains.
///
/// ```
/// use std::cmp::Ordering;
///
/// use campion_flow::FlowCost;
///
/// assert_eq!(3_i64.times(-4), Some(-12));
/// assert_eq!(i64::MIN.times(-1), None);
/// assert_eq!(1_i64.checked_plus(i64::MAX - 1), None);
/// assert_eq!(2_i64.reduced_cost_sign(i64::MAX - 1, i64::MAX), Some(Ordering::Greater));
/// assert_eq!(f64::MAX.times(2), None);
/// ```
pub trait FlowCost: Cost + Copy {
    /// Whether the solver's potential updates are exact within the network range.
    const EXACT: bool = false;

    /// Sums (cost, flow) products in edge order. Integer flows use a checked
    /// i128 accumulator and narrow only the final total to a finite i64.
    fn total(mut terms: impl Iterator<Item = (Self, i64)>) -> Option<Self> {
        terms.try_fold(Self::ZERO, |sum, (cost, flow)| sum.checked_plus(cost.times(flow)?))
    }

    /// Returns `flow` times this finite cost, or `None` if the product is not a
    /// finite cost.
    fn times(self, flow: i64) -> Option<Self>;

    /// Returns this finite cost plus `other`, or `None` if the sum is not a finite
    /// cost.
    fn checked_plus(self, other: Self) -> Option<Self>;

    /// Returns how the reduced cost of an arc of this finite cost compares with zero:
    /// this cost plus the potential of its tail minus that of its head, both finite.
    /// It is `None` if the reduced cost is not finite.
    fn reduced_cost_sign(self, tail_potential: Self, head_potential: Self) -> Option<Ordering>;
}

impl FlowCost for i64 {
    const EXACT: bool = true;

    fn total(mut terms: impl Iterator<Item = (Self, i64)>) -> Option<Self> {
        finite_i64(terms.try_fold(0_i128, |sum, (cost, flow)| {
            sum.checked_add(i128::from(cost) * i128::from(flow))
        })?)
    }

    fn times(self, flow: i64) -> Option<Self> {
        finite_i64(i128::from(flow) * i128::from(self))
    }

    fn checked_plus(self, other: Self) -> Option<Self> {
        finite_i64(i128::from(self) + i128::from(other))
    }

    fn reduced_cost_sign(self, tail_potential: Self, head_potential: Self) -> Option<Ordering> {
        let reduced = i128::from(self) + i128::from(tail_potential) - i128::from(head_potential);
        Some(reduced.cmp(&0))
    }
}

/// Narrows an exact result to a finite `i64`, which excludes `i64::MAX`, the
/// infinity of [`Cost`].
fn finite_i64(exact: i128) -> Option<i64> {
    i64::try_from(exact).ok().filter(|&value| value != i64::MAX)
}

impl FlowCost for f64 {
    fn times(self, flow: i64) -> Option<Self> {
        Some(flow as f64 * self).filter(|product| product.is_finite())
    }

    fn checked_plus(self, other: Self) -> Option<Self> {
        Some(self + other).filter(|sum| sum.is_finite())
    }

    fn reduced_cost_sign(self, tail_potential: Self, head_potential: Self) -> Option<Ordering> {
        let reduced = self + tail_potential - head_potential;
        if reduced.is_finite() {
            reduced.partial_cmp(&0.0)
        } else {
            None
        }
    }
}
