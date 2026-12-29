use std::fmt::Debug;

mod heap_lex;
mod lex;

pub use heap_lex::HeapLex;
pub use lex::Lex;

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
/// `i64` is the primary exact cost type and represents infinity as
/// `i64::MAX`. `i128` is a second exact type, chosen explicitly for costs too
/// large for `i64`, with infinity as `i128::MAX`. [`Lex`] compares several
/// `i64` priorities in order, and [`HeapLex`] does the same for a number of
/// priorities chosen at run time. `f64` uses IEEE infinity.
///
/// Callers compare costs with the ordinary operators. The order is total on
/// [valid](Cost::is_valid) costs, because `plus` and `minus` never turn valid
/// costs into NaN.
///
/// # Clone, not Copy
///
/// `Cost` requires [`Clone`] rather than [`Copy`], so that a cost may own
/// heap storage. Code that keeps costs in working state updates them in
/// place: [`plus_assign`](Cost::plus_assign) and
/// [`minus_assign`](Cost::minus_assign) reuse the target's storage, and
/// [`Clone::clone_from`] copies into storage that already exists. Once warm,
/// a solver's cost moves, the trail that undoes them and its shared
/// incumbent then allocate no storage for costs. The PBQP working graph moves
/// costs in place, its trail keeps the slots of popped values for the next
/// push, and its incumbent stores with `clone_from` and compares in place.
/// Reads that compute a cost, such as a reparametrised cost, still return a
/// new value. For a `Copy` type every clone is a plain copy, so none of this
/// costs anything.
///
/// Code written for small scalar costs states `Copy` as an extra bound:
/// campion-graph, campion-path-search, campion-flow and campion-clustering,
/// [`HalvableCost`], the bindings, and in campion-pbqp the proof logs, VAC
/// and the LAP clique slot.
///
/// # Run-time widths
///
/// A cost type may fix its number of components when it makes a value
/// rather than in its type, as [`HeapLex`] does. Such a type follows these
/// rules.
///
/// - [`ZERO`](Cost::ZERO) and [`INFINITY`](Cost::INFINITY) are constants, so
///   they have no width. An operation reads a widthless value at the other
///   operand's width: zero is the identity and equals the all-zero cost of
///   every width, and infinity absorbs every cost and equals every infinite
///   cost. [`components`](Cost::components) returns `Some(&[])` for a
///   widthless value, so a test for a type with components still finds
///   them. Callers rule out infinity first and then read missing components
///   as 0.
/// - All finite costs of one instance have the same width. A family checks
///   this when it builds an instance and returns a typed error, as PBQP's
///   `BuildError::MixedWidths` does. An infinite cost may have any width.
/// - Two finite values of different widths that meet later, in an operation
///   or a comparison, are a bug in the caller, and the type panics in every
///   build with a message that names both widths.
pub trait Cost: Clone + PartialOrd + Debug {
    /// The cost of a free choice, and the identity of [`plus`](Cost::plus).
    const ZERO: Self;

    /// The cost of a forbidden choice, which is above every finite cost.
    const INFINITY: Self;

    /// Returns whether this cost is [`INFINITY`](Cost::INFINITY).
    fn is_infinite(&self) -> bool;

    /// Returns whether this cost is finite or infinity. NaN and negative
    /// infinity are not valid costs.
    fn is_valid(&self) -> bool;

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

    /// Returns whether this cost is the lowest finite cost, which finite sums
    /// below it saturate to.
    ///
    /// ```
    /// use campion_core::Cost;
    ///
    /// assert!(i64::MIN.is_lowest());
    /// assert!(!(i64::MIN + 1).is_lowest());
    /// ```
    ///
    /// The provided method doubles a clone: the lowest cost is the only
    /// negative cost that doubling leaves unchanged. A type whose clone
    /// allocates, or whose `plus` can panic, overrides it.
    #[inline]
    fn is_lowest(&self) -> bool {
        *self < Self::ZERO && self.clone().plus(self.clone()) == *self
    }

    /// Adds `other` to this cost in place, as [`plus`](Cost::plus) does.
    ///
    /// The provided method computes `self.plus(other)` on clones, which
    /// costs nothing for a `Copy` type. A type whose clone allocates
    /// overrides it to reuse its own storage.
    #[inline]
    fn plus_assign(&mut self, other: &Self) {
        *self = self.clone().plus(other.clone());
    }

    /// Subtracts the finite cost `finite` from this cost in place, as
    /// [`minus`](Cost::minus) does.
    ///
    /// The provided method works on clones, as
    /// [`plus_assign`](Cost::plus_assign) does.
    ///
    /// # Panics
    ///
    /// Panics if `finite` is infinity, as [`minus`](Cost::minus) does.
    #[inline]
    fn minus_assign(&mut self, finite: &Self) {
        *self = self.clone().minus(finite.clone());
    }

    /// Subtracts the sum of two finite costs from this cost, `self − (a + b)`,
    /// saturating only the whole: a partial result that the whole brings back
    /// into range does not saturate.
    ///
    /// ```
    /// use campion_core::Cost;
    ///
    /// assert_eq!(5_i64.minus_sum(&(i64::MIN + 10), &(i64::MAX - 20)), 16);
    /// assert!(i64::INFINITY.minus_sum(&1, &-1).is_infinite());
    /// ```
    ///
    /// On `i64` and `i128` the result is exact wherever the whole is a finite
    /// value of the type. On
    /// `f64` the partial results round: the provided method computes
    /// `(self − a) − b` when `a` and `b` have the same sign, so that
    /// `self − a` lies between `self` and the result, and `self − (a + b)`
    /// otherwise, so that `a + b` lies between `a` and `b`.
    ///
    /// `a` and `b` must be finite.
    ///
    /// # Panics
    ///
    /// The provided method panics if `a` or `b` is infinity, as
    /// [`minus`](Cost::minus) does. The `i64` and `i128` implementations check
    /// this only in debug builds.
    #[inline]
    fn minus_sum(&self, a: &Self, b: &Self) -> Self {
        if (*a < Self::ZERO) == (*b < Self::ZERO) {
            self.clone().minus(a.clone()).minus(b.clone())
        } else {
            self.clone().minus(a.clone().plus(b.clone()))
        }
    }

    /// Returns the components of a [lexicographic](Lex) cost, most important
    /// first, or `None` for a scalar cost.
    ///
    /// ```
    /// use campion_core::{Cost, Lex};
    ///
    /// assert_eq!(Lex::new([2, -1]).components(), Some(&[2, -1][..]));
    /// assert_eq!(5_i64.components(), None);
    /// ```
    #[inline]
    fn components(&self) -> Option<&[i64]> {
        None
    }
}

impl Cost for i64 {
    const ZERO: Self = 0;
    const INFINITY: Self = i64::MAX;

    #[inline]
    fn is_infinite(&self) -> bool {
        *self == Self::INFINITY
    }

    fn is_valid(&self) -> bool {
        true
    }

    #[inline]
    fn plus(self, other: Self) -> Self {
        if self == Self::INFINITY || other == Self::INFINITY {
            return Self::INFINITY;
        }
        self.saturating_add(other)
    }

    #[inline]
    fn minus(self, finite: Self) -> Self {
        assert!(finite != Self::INFINITY, "cannot subtract infinity");
        if self == Self::INFINITY {
            return Self::INFINITY;
        }
        self.saturating_sub(finite)
    }

    /// Subtracts exactly, without the sign test of the provided method: the
    /// partial result is checked, and only an overflow takes the wide path.
    ///
    /// `a` and `b` must be finite. Only debug builds check this, because the
    /// solvers call this method on every reparametrised matrix entry they
    /// read, with terms that are finite by construction. A release build
    /// subtracts an infinite `a` or `b` as the number `i64::MAX`, and the
    /// result has no meaning.
    ///
    /// # Panics
    ///
    /// In debug builds, panics if `a` or `b` is infinity.
    #[inline]
    fn minus_sum(&self, &a: &Self, &b: &Self) -> Self {
        debug_assert!(a != Self::INFINITY && b != Self::INFINITY, "cannot subtract infinity");
        if *self == Self::INFINITY {
            return Self::INFINITY;
        }
        match self.checked_sub(a).and_then(|partial| partial.checked_sub(b)) {
            Some(whole) => whole,
            None => minus_sum_wide(*self, a, b),
        }
    }
}

/// Returns `cost − a − b` computed in 128 bits and saturated to the `i64`
/// range, for the rare sums whose partial result overflows.
#[cold]
fn minus_sum_wide(cost: i64, a: i64, b: i64) -> i64 {
    let whole = i128::from(cost) - i128::from(a) - i128::from(b);
    i64::try_from(whole).unwrap_or(if whole < 0 { i64::MIN } else { i64::MAX })
}

impl Cost for i128 {
    const ZERO: Self = 0;
    const INFINITY: Self = i128::MAX;

    #[inline]
    fn is_infinite(&self) -> bool {
        *self == Self::INFINITY
    }

    fn is_valid(&self) -> bool {
        true
    }

    #[inline]
    fn plus(self, other: Self) -> Self {
        if self == Self::INFINITY || other == Self::INFINITY {
            return Self::INFINITY;
        }
        self.saturating_add(other)
    }

    #[inline]
    fn minus(self, finite: Self) -> Self {
        assert!(finite != Self::INFINITY, "cannot subtract infinity");
        if self == Self::INFINITY {
            return Self::INFINITY;
        }
        self.saturating_sub(finite)
    }

    /// Subtracts exactly with the same contract as the `i64` method. There is
    /// no wider type to fall back on, so an overflowing partial result takes
    /// the sign-ordered path of the provided method, which is exact in
    /// integers: its partial result lies between `self` and the whole, or
    /// between `a` and `b`, so it overflows only when the whole does.
    ///
    /// # Panics
    ///
    /// In debug builds, panics if `a` or `b` is infinity.
    #[inline]
    fn minus_sum(&self, &a: &Self, &b: &Self) -> Self {
        debug_assert!(a != Self::INFINITY && b != Self::INFINITY, "cannot subtract infinity");
        if *self == Self::INFINITY {
            return Self::INFINITY;
        }
        match self.checked_sub(a).and_then(|partial| partial.checked_sub(b)) {
            Some(whole) => whole,
            None => minus_sum_sign_ordered(*self, a, b),
        }
    }
}

/// Returns `cost − a − b` saturated to the `i128` range, for the rare sums
/// whose partial result overflows. A partial result that saturates already
/// lies beyond the whole's side of the range, so the whole saturates too.
#[cold]
fn minus_sum_sign_ordered(cost: i128, a: i128, b: i128) -> i128 {
    if (a < 0) == (b < 0) {
        cost.saturating_sub(a).saturating_sub(b)
    } else {
        cost.saturating_sub(a + b)
    }
}

impl Cost for f64 {
    const ZERO: Self = 0.0;
    const INFINITY: Self = f64::INFINITY;

    // Compares rather than calling `f64::is_infinite`, which is also true for
    // negative infinity.
    #[inline]
    fn is_infinite(&self) -> bool {
        *self == Self::INFINITY
    }

    fn is_valid(&self) -> bool {
        !self.is_nan() && *self != f64::NEG_INFINITY
    }

    #[inline]
    fn plus(self, other: Self) -> Self {
        clamp_to_lowest(self + other)
    }

    #[inline]
    fn minus(self, finite: Self) -> Self {
        assert!(finite != Self::INFINITY, "cannot subtract infinity");
        clamp_to_lowest(self - finite)
    }
}

/// A [`Cost`] that can be halved, which the duals of a blossom algorithm need.
///
/// Those duals stay exact only if halving loses nothing, so an `i64` must be even:
///
/// ```
/// use campion_core::HalvableCost;
///
/// assert_eq!(6_i64.half(), 3);
/// assert_eq!((-6_i64).half(), -3);
/// assert_eq!(1.5_f64.half(), 0.75);
/// ```
pub trait HalvableCost: Cost + Copy {
    /// Returns half of this cost.
    ///
    /// On `i64` the result is exact. On `f64` it is exact unless it is subnormal,
    /// and NaN stays NaN. An `f64` solve can still lose precision in its sums, so
    /// exact halving does not make its result exact.
    ///
    /// # Panics
    ///
    /// Panics if this cost is infinity, or an odd `i64`. Neither has a half of its
    /// type, so the call is a bug in the caller.
    fn half(self) -> Self;
}

impl HalvableCost for i64 {
    fn half(self) -> Self {
        assert!(self != Self::INFINITY, "cannot halve infinity");
        assert!(self % 2 == 0, "cannot halve an odd cost");
        self / 2
    }
}

impl HalvableCost for f64 {
    fn half(self) -> Self {
        assert!(self != Self::INFINITY, "cannot halve infinity");
        self / 2.0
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
    pub(super) fn assert_shared_rules<C: Cost>(finite: &[C]) {
        for cost in finite {
            assert!(cost.is_valid());
            assert!(!cost.is_infinite());
            assert!(*cost < C::INFINITY);

            assert!(C::INFINITY.plus(cost.clone()).is_infinite());
            assert!(cost.clone().plus(C::INFINITY).is_infinite());
            assert!(C::INFINITY.minus(cost.clone()).is_infinite());

            assert_eq!(cost.clone().plus(C::ZERO), *cost);
            assert_eq!(C::ZERO.plus(cost.clone()), *cost);
            assert_eq!(cost.clone().minus(C::ZERO), *cost);

            let mut sum = cost.clone();
            sum.plus_assign(&C::INFINITY);
            assert!(sum.is_infinite());
            sum.minus_assign(cost);
            assert!(sum.is_infinite());
            let mut difference = cost.clone();
            difference.minus_assign(&C::ZERO);
            difference.plus_assign(&C::ZERO);
            assert_eq!(difference, *cost);
        }
        assert!(C::INFINITY.is_valid());
        assert!(C::INFINITY.plus(C::INFINITY).is_infinite());
    }

    #[test]
    fn i64_follows_the_shared_rules() {
        assert_shared_rules(&[i64::MIN, -1, 0, 1, i64::MAX - 1]);
    }

    #[test]
    fn i128_follows_the_shared_rules() {
        assert_shared_rules(&[i128::MIN, -1, 0, 1, i128::MAX - 1]);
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
    fn i64_minus_sum_is_exact_where_a_partial_result_overflows() {
        assert_eq!(5_i64.minus_sum(&(i64::MIN + 10), &(i64::MAX - 20)), 16);
        assert_eq!(5_i64.minus_sum(&(i64::MAX - 20), &(i64::MIN + 10)), 16);
    }

    #[test]
    fn i64_minus_sum_keeps_infinity() {
        assert!(i64::INFINITY.minus_sum(&(i64::MAX - 1), &i64::MIN).is_infinite());
    }

    #[test]
    fn i64_minus_sum_saturates_the_whole() {
        assert!((i64::MAX - 1).minus_sum(&-1, &0).is_infinite());
        assert_eq!(i64::MIN.minus_sum(&1, &1), i64::MIN);
    }

    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "cannot subtract infinity")]
    fn i64_minus_sum_refuses_to_subtract_infinity() {
        1_i64.minus_sum(&0, &i64::INFINITY);
    }

    #[test]
    fn i128_minus_sum_is_exact_where_a_partial_result_overflows() {
        assert_eq!(5_i128.minus_sum(&(i128::MIN + 10), &(i128::MAX - 20)), 16);
        assert_eq!(5_i128.minus_sum(&(i128::MAX - 20), &(i128::MIN + 10)), 16);
        // The first partial result overflows near each end of the range.
        assert_eq!((i128::MAX - 1).minus_sum(&-2, &3), i128::MAX - 2);
        assert_eq!((i128::MIN + 1).minus_sum(&2, &-5), i128::MIN + 4);
    }

    #[test]
    fn i128_minus_sum_keeps_infinity() {
        assert!(i128::INFINITY.minus_sum(&(i128::MAX - 1), &i128::MIN).is_infinite());
    }

    #[test]
    fn i128_minus_sum_saturates_the_whole() {
        assert!((i128::MAX - 1).minus_sum(&-1, &0).is_infinite());
        assert!((i128::MAX - 1).minus_sum(&-1, &-1).is_infinite());
        assert!(0_i128.minus_sum(&(i128::MIN + 1), &-5).is_infinite());
        assert_eq!(i128::MIN.minus_sum(&1, &1), i128::MIN);
        assert_eq!((-5_i128).minus_sum(&(i128::MAX - 1), &3), i128::MIN);
    }

    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "cannot subtract infinity")]
    fn i128_minus_sum_refuses_to_subtract_infinity() {
        1_i128.minus_sum(&0, &i128::INFINITY);
    }

    #[test]
    #[should_panic(expected = "cannot subtract infinity")]
    fn f64_minus_sum_refuses_to_subtract_infinity() {
        1.0_f64.minus_sum(&f64::INFINITY, &-1.0);
    }

    #[test]
    fn f64_minus_sum_rounds_in_the_documented_order() {
        // Opposite signs: 1 − (1e16 + −1e16), where (1 − 1e16) + 1e16 is 0.
        assert_eq!(1.0_f64.minus_sum(&1e16, &-1e16), 1.0);
        // Equal signs: (1 − 2⁵³) − 1, where 1 − (2⁵³ + 1) is 1 − 2⁵³.
        let two_53 = 9_007_199_254_740_992.0_f64;
        assert_eq!(1.0_f64.minus_sum(&two_53, &1.0), -two_53);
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
        assert!(Cost::is_infinite(&f64::MAX.plus(f64::MAX)));
        assert!(Cost::is_infinite(&f64::MAX.minus(f64::MIN)));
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
        assert!(!Cost::is_infinite(&f64::NEG_INFINITY));
    }

    #[test]
    fn f64_arithmetic_keeps_nan_visible() {
        assert!(!f64::NAN.plus(1.0).is_valid());
        assert!(!f64::NAN.minus(1.0).is_valid());
    }

    #[test]
    fn i64_halves_even_costs_exactly() {
        assert_eq!(0_i64.half(), 0);
        assert_eq!(14_i64.half(), 7);
        assert_eq!((-14_i64).half(), -7);
        assert_eq!((i64::MAX - 1).half(), i64::MAX / 2);
        assert_eq!(i64::MIN.half(), i64::MIN / 2);
    }

    #[test]
    #[should_panic(expected = "cannot halve an odd cost")]
    fn i64_refuses_to_halve_an_odd_cost() {
        3_i64.half();
    }

    #[test]
    #[should_panic(expected = "cannot halve an odd cost")]
    fn i64_refuses_to_halve_a_negative_odd_cost() {
        (-3_i64).half();
    }

    #[test]
    #[should_panic(expected = "cannot halve infinity")]
    fn i64_refuses_to_halve_infinity() {
        i64::INFINITY.half();
    }

    #[test]
    fn f64_halves_costs() {
        assert_eq!(0.0_f64.half(), 0.0);
        assert_eq!(3.0_f64.half(), 1.5);
        assert_eq!((-3.0_f64).half(), -1.5);
        assert_eq!(f64::MAX.half() * 2.0, f64::MAX);
    }

    #[test]
    fn f64_halving_keeps_nan_visible() {
        assert!(!f64::NAN.half().is_valid());
    }

    #[test]
    #[should_panic(expected = "cannot halve infinity")]
    fn f64_refuses_to_halve_infinity() {
        f64::INFINITY.half();
    }
}
