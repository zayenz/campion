use std::fmt::Debug;

/// An ordered, additive cost with an explicit infinity.
///
/// Infinity marks a forbidden choice. It absorbs every other cost, and there
/// is no negative infinity. Family code adds and subtracts with
/// [`plus`](Cost::plus) and [`minus`](Cost::minus), because `+` and `-` on
/// `i64` know nothing about infinity:
///
/// ```
/// use campion_core::Cost;
///
/// assert_eq!(2_i64.plus(3), 5);
/// assert!(i64::INFINITY.plus(-1).is_infinite());
/// assert!(f64::INFINITY.minus(1.0).is_infinite());
/// ```
///
/// `i64` is the exact cost type and represents infinity as `i64::MAX`. `f64`
/// uses IEEE infinity.
///
/// Callers compare costs with the ordinary operators. The order is total on
/// [valid](Cost::is_valid) costs, because `plus` and `minus` never turn valid
/// costs into NaN.
pub trait Cost: Copy + PartialOrd + Debug {
    /// The cost of a free choice, and the identity of [`plus`](Cost::plus).
    const ZERO: Self;

    /// The cost of a forbidden choice, which is above every finite cost.
    const INFINITY: Self;

    /// Returns whether this cost is [`INFINITY`](Cost::INFINITY).
    fn is_infinite(self) -> bool;

    /// Returns whether this cost is finite or infinity. NaN and negative
    /// infinity are not valid costs.
    fn is_valid(self) -> bool;

    /// Adds two costs.
    ///
    /// The sum is infinity if either cost is infinity, even when the other
    /// cost is negative. A finite sum at or above the top of the range becomes
    /// infinity. A finite sum below the lowest finite cost stays at that
    /// lowest cost, because there is no negative infinity to fall to.
    fn plus(self, other: Self) -> Self;

    /// Subtracts a finite cost from this cost.
    ///
    /// Infinity minus a finite cost stays infinity. Finite results saturate
    /// as in [`plus`](Cost::plus).
    ///
    /// # Panics
    ///
    /// Panics if `finite` is infinity. The result would have no value, so the
    /// call is a bug in the caller.
    fn minus(self, finite: Self) -> Self;
}

impl Cost for i64 {
    const ZERO: Self = 0;
    const INFINITY: Self = i64::MAX;

    fn is_infinite(self) -> bool {
        self == Self::INFINITY
    }

    fn is_valid(self) -> bool {
        true
    }

    fn plus(self, other: Self) -> Self {
        if self == Self::INFINITY || other == Self::INFINITY {
            return Self::INFINITY;
        }
        self.saturating_add(other)
    }

    fn minus(self, finite: Self) -> Self {
        assert!(finite != Self::INFINITY, "cannot subtract infinity");
        if self == Self::INFINITY {
            return Self::INFINITY;
        }
        self.saturating_sub(finite)
    }
}

impl Cost for f64 {
    const ZERO: Self = 0.0;
    const INFINITY: Self = f64::INFINITY;

    // Compares rather than calling `f64::is_infinite`, which is also true for
    // negative infinity.
    fn is_infinite(self) -> bool {
        self == Self::INFINITY
    }

    fn is_valid(self) -> bool {
        !self.is_nan() && self != f64::NEG_INFINITY
    }

    fn plus(self, other: Self) -> Self {
        clamp_to_lowest(self + other)
    }

    fn minus(self, finite: Self) -> Self {
        assert!(finite != Self::INFINITY, "cannot subtract infinity");
        clamp_to_lowest(self - finite)
    }
}

/// Replaces the negative infinity of an overflowing finite result with the
/// lowest finite cost. `f64::max` would also replace NaN, which must stay
/// visible as an invalid cost.
fn clamp_to_lowest(result: f64) -> f64 {
    if result == f64::NEG_INFINITY { f64::MIN } else { result }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Checks the rules that every cost type shares. `finite` holds negative,
    /// zero and positive costs.
    fn assert_shared_rules<C: Cost>(finite: &[C]) {
        for &cost in finite {
            assert!(cost.is_valid());
            assert!(!cost.is_infinite());
            assert!(cost < C::INFINITY);

            assert!(C::INFINITY.plus(cost).is_infinite());
            assert!(cost.plus(C::INFINITY).is_infinite());
            assert!(C::INFINITY.minus(cost).is_infinite());

            assert_eq!(cost.plus(C::ZERO), cost);
            assert_eq!(C::ZERO.plus(cost), cost);
            assert_eq!(cost.minus(C::ZERO), cost);
        }
        assert!(C::INFINITY.is_valid());
        assert!(C::INFINITY.plus(C::INFINITY).is_infinite());
    }

    #[test]
    fn i64_follows_the_shared_rules() {
        assert_shared_rules(&[i64::MIN, -1, 0, 1, i64::MAX - 1]);
    }

    #[test]
    fn f64_follows_the_shared_rules() {
        assert_shared_rules(&[f64::MIN, -0.5, 0.0, 0.5, f64::MAX]);
    }

    #[test]
    #[should_panic(expected = "cannot subtract infinity")]
    fn i64_refuses_to_subtract_infinity() {
        1_i64.minus(i64::INFINITY);
    }

    #[test]
    #[should_panic(expected = "cannot subtract infinity")]
    fn f64_refuses_to_subtract_infinity() {
        1.0_f64.minus(f64::INFINITY);
    }

    #[test]
    fn i64_infinity_is_its_largest_value() {
        assert_eq!(<i64 as Cost>::INFINITY, i64::MAX);
    }

    #[test]
    fn i64_overflow_reaches_infinity() {
        let top = i64::MAX - 1;
        assert!(top.plus(1).is_infinite());
        assert!(top.plus(top).is_infinite());
        assert!(top.minus(-1).is_infinite());
    }

    #[test]
    fn i64_underflow_stops_at_the_lowest_cost() {
        assert_eq!(i64::MIN.plus(-1), i64::MIN);
        assert_eq!(i64::MIN.minus(1), i64::MIN);
    }

    #[test]
    fn f64_infinity_is_ieee_infinity() {
        assert_eq!(<f64 as Cost>::INFINITY, f64::INFINITY);
    }

    #[test]
    fn f64_overflow_reaches_infinity() {
        assert!(Cost::is_infinite(f64::MAX.plus(f64::MAX)));
        assert!(Cost::is_infinite(f64::MAX.minus(f64::MIN)));
    }

    #[test]
    fn f64_underflow_stops_at_the_lowest_cost() {
        assert_eq!(f64::MIN.plus(f64::MIN), f64::MIN);
        assert_eq!(f64::MIN.minus(f64::MAX), f64::MIN);
    }

    #[test]
    fn f64_nan_and_negative_infinity_are_invalid() {
        assert!(!f64::NAN.is_valid());
        assert!(!f64::NEG_INFINITY.is_valid());
        assert!(!Cost::is_infinite(f64::NEG_INFINITY));
    }

    #[test]
    fn f64_arithmetic_keeps_nan_visible() {
        assert!(!f64::NAN.plus(1.0).is_valid());
        assert!(!f64::NAN.minus(1.0).is_valid());
    }
}
