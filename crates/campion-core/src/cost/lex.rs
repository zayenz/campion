use super::Cost;

/// A lexicographic cost: `K` priorities, each an `i64`, compared in priority
/// order (D2).
///
/// Component 0 is the most important. One cost is below another when it is
/// lower at the first component where the two differ, so no weight can trade
/// a lower priority against a higher one:
///
/// ```
/// use campion_core::{Cost, Lex};
///
/// let fewer_violations = Lex::new([0, 900, 9]);
/// let more_violations = Lex::new([1, 0, 0]);
/// assert!(fewer_violations < more_violations);
/// assert_eq!(Lex::new([1, 2, 3]).plus(Lex::new([0, -5, 1])), Lex::new([1, -3, 4]));
/// assert!(Lex::<3>::INFINITY.plus(Lex::new([-1, 0, 0])).is_infinite());
/// ```
///
/// # Infinity
///
/// A leading component of `i64::MAX` makes the cost infinite, and every
/// infinite cost is stored as `[i64::MAX; K]`, so the derived equality and
/// order hold: infinity is above every finite cost, whose leading component
/// is below `i64::MAX`. The lowest finite cost is `[i64::MIN; K]`.
///
/// # Arithmetic
///
/// [`plus`](Cost::plus), [`minus`](Cost::minus) and
/// [`minus_sum`](Cost::minus_sum) work component by component, exactly in
/// `i128`, and then narrow each component back to `i64`:
///
/// - The leading component follows the scalar rule: a sum at or above
///   `i64::MAX` is infinity, and one below `i64::MIN` gives the lowest
///   finite cost.
/// - A trailing component has no infinity of its own. One that leaves `i64`
///   fails a debug assertion, and saturates in release builds, which is no
///   longer exact. The range rule below keeps every trailing sum of a
///   solve inside `i64`.
///
/// `minus_sum` is exact wherever the whole result is in range, as on `i64`.
///
/// # Range rule
///
/// For each component k, let M_k be the sum, over every node vector and
/// every edge matrix of an instance, a shared table counting once per use
/// and a stored table that nothing uses counting once, of the table's largest |component k| among its finite entries. A
/// `campion-pbqp` instance builder refuses a lexicographic instance unless
/// M_k is at most [`COMPONENT_LIMIT`](Lex::COMPONENT_LIMIT), 2⁴⁷, for every
/// k. Every original-scale sum and the normalisation offset then stay within
/// M_k, each normalised entry within 2·M_k and each normalised sum within
/// 2⁴⁸, which leaves a factor of 2¹⁵ below `i64::MAX` for the cost moves of
/// a solve.
///
/// That factor is an engineering margin, not a proof. A cost move keeps the
/// leading component of every working cost between zero and the instance's
/// worst total, as on scalar costs, because the leading component of a
/// lexicographic minimum is the minimum of the leading components. Trailing
/// components have no such bound: chains of moves could in principle carry
/// one beyond the margin, and the debug assertion is the guard.
///
/// Negative trailing components are legal, also after normalisation: a
/// normalised cost is only lexicographically non-negative.
///
/// # Width
///
/// `K` is at least 1, and a cost with no components does not compile:
///
/// ```compile_fail
/// use campion_core::{Cost, Lex};
///
/// let _ = Lex::<0>::ZERO;
/// ```
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Lex<const K: usize>([i64; K]);

impl<const K: usize> Lex<K> {
    /// The largest sum of component magnitudes that an instance may have in
    /// any component, as the [range rule](Lex#range-rule) states.
    pub const COMPONENT_LIMIT: i64 = 1 << 47;

    /// Fails to compile for `K` = 0. Every way to make a value goes through
    /// it, so a `Lex` always has a leading component.
    const NONEMPTY: () = assert!(K >= 1, "a lexicographic cost needs at least one component");

    /// The lowest finite cost.
    const LOWEST: Self = {
        let () = Self::NONEMPTY;
        Self([i64::MIN; K])
    };

    /// Returns the cost with these components, most important first. A
    /// leading `i64::MAX` gives infinity.
    pub const fn new(components: [i64; K]) -> Self {
        let () = Self::NONEMPTY;
        if components[0] == i64::MAX {
            Self([i64::MAX; K])
        } else {
            Self(components)
        }
    }

    /// Returns the cost with `components` followed by zeros, or `None` if
    /// there are more than `K` of them.
    ///
    /// ```
    /// use campion_core::Lex;
    ///
    /// assert_eq!(Lex::<4>::padded(&[3, -1]), Some(Lex::new([3, -1, 0, 0])));
    /// assert_eq!(Lex::<2>::padded(&[1, 2, 3]), None);
    /// ```
    pub fn padded(components: &[i64]) -> Option<Self> {
        let mut padded = [0; K];
        padded.get_mut(..components.len())?.copy_from_slice(components);
        Some(Self::new(padded))
    }

    /// Returns the components, most important first.
    pub fn to_array(self) -> [i64; K] {
        self.0
    }

    /// Returns the cost whose component k is `exact(k)`, narrowed as the
    /// [arithmetic](Lex#arithmetic) describes.
    #[inline]
    fn narrowed(exact: impl Fn(usize) -> i128) -> Self {
        let leading = exact(0);
        if leading >= i128::from(i64::MAX) {
            return Self::INFINITY;
        }
        if leading < i128::from(i64::MIN) {
            return Self::LOWEST;
        }
        Self(std::array::from_fn(|k| match k {
            0 => leading as i64,
            _ => narrow_trailing(exact(k)),
        }))
    }
}

/// Narrows a trailing component, which the range rule keeps inside `i64`.
#[inline]
fn narrow_trailing(exact: i128) -> i64 {
    debug_assert!(
        i64::try_from(exact).is_ok(),
        "a trailing lexicographic component left i64: {exact}"
    );
    i64::try_from(exact).unwrap_or(if exact < 0 { i64::MIN } else { i64::MAX })
}

impl<const K: usize> Cost for Lex<K> {
    const ZERO: Self = {
        let () = Self::NONEMPTY;
        Self([0; K])
    };
    const INFINITY: Self = {
        let () = Self::NONEMPTY;
        Self([i64::MAX; K])
    };

    #[inline]
    fn is_infinite(self) -> bool {
        self.0[0] == i64::MAX
    }

    fn is_valid(self) -> bool {
        true
    }

    #[inline]
    fn plus(self, other: Self) -> Self {
        if self.is_infinite() || other.is_infinite() {
            return Self::INFINITY;
        }
        Self::narrowed(|k| i128::from(self.0[k]) + i128::from(other.0[k]))
    }

    #[inline]
    fn minus(self, finite: Self) -> Self {
        assert!(!finite.is_infinite(), "cannot subtract infinity");
        if self.is_infinite() {
            return Self::INFINITY;
        }
        Self::narrowed(|k| i128::from(self.0[k]) - i128::from(finite.0[k]))
    }

    /// Subtracts each component exactly in `i128`, so no partial result can
    /// overflow.
    ///
    /// # Panics
    ///
    /// In debug builds, panics if `a` or `b` is infinity, as the `i64`
    /// method does.
    #[inline]
    fn minus_sum(self, a: Self, b: Self) -> Self {
        debug_assert!(!a.is_infinite() && !b.is_infinite(), "cannot subtract infinity");
        if self.is_infinite() {
            return Self::INFINITY;
        }
        Self::narrowed(|k| i128::from(self.0[k]) - i128::from(a.0[k]) - i128::from(b.0[k]))
    }

    fn components(&self) -> Option<&[i64]> {
        Some(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    /// Components within the range rule's normalised bound, 2⁴⁸.
    fn component() -> impl Strategy<Value = i64> {
        -(1_i64 << 48)..=(1 << 48)
    }

    fn finite() -> impl Strategy<Value = Lex<3>> {
        prop::array::uniform3(component()).prop_map(Lex::new)
    }

    /// Costs whose components lie within 2³⁰.
    fn small() -> impl Strategy<Value = Lex<3>> {
        prop::array::uniform3(-(1_i64 << 30)..=(1 << 30)).prop_map(Lex::new)
    }

    /// Folds a cost whose components lie within 2³¹ into one `i128` that
    /// orders as the cost does.
    fn folded(cost: Lex<3>) -> i128 {
        let weight = 1_i128 << 33;
        cost.to_array()
            .iter()
            .fold(0, |total, &component| total * weight + i128::from(component))
    }

    #[test]
    fn lex_follows_the_shared_rules() {
        super::super::tests::assert_shared_rules(&[
            Lex::new([i64::MIN; 3]),
            Lex::new([-1, i64::MAX, 0]),
            Lex::new([0, -4, 7]),
            Lex::new([0; 3]),
            Lex::new([i64::MAX - 1, i64::MIN, 5]),
        ]);
    }

    #[test]
    fn a_leading_maximum_is_the_one_infinity() {
        assert_eq!(Lex::new([i64::MAX, 3, -2]), Lex::<3>::INFINITY);
        assert_eq!(Lex::<3>::padded(&[i64::MAX]), Some(Lex::INFINITY));
        assert!(Lex::new([i64::MAX - 1, i64::MAX, i64::MAX]) < Lex::INFINITY);
    }

    #[test]
    fn the_leading_component_saturates_as_a_scalar_does() {
        assert!(Lex::new([i64::MAX - 1, 0]).plus(Lex::new([1, -9])).is_infinite());
        assert_eq!(Lex::new([i64::MIN, 4]).plus(Lex::new([-1, 0])), Lex::new([i64::MIN; 2]));
        assert_eq!(Lex::new([i64::MIN, 4]).minus(Lex::new([1, 0])), Lex::new([i64::MIN; 2]));
    }

    #[test]
    fn minus_sum_is_exact_where_a_partial_result_overflows() {
        let near_top = Lex::new([0, i64::MAX - 10]);
        assert_eq!(
            near_top.minus_sum(Lex::new([0, -20]), Lex::new([0, 25])),
            Lex::new([0, i64::MAX - 15])
        );
    }

    #[test]
    #[should_panic(expected = "cannot subtract infinity")]
    fn lex_refuses_to_subtract_infinity() {
        Lex::new([1, 2]).minus(Lex::INFINITY);
    }

    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "a trailing lexicographic component left i64")]
    fn a_trailing_overflow_fails_in_debug_builds() {
        Lex::new([0, i64::MAX]).plus(Lex::new([0, 1]));
    }

    proptest! {
        #[test]
        fn arithmetic_is_componentwise_in_range(a in finite(), b in finite(), c in finite()) {
            let wide = |cost: Lex<3>| cost.to_array().map(i128::from);
            let (x, y, z) = (wide(a), wide(b), wide(c));
            prop_assert_eq!(wide(a.plus(b)), std::array::from_fn(|k| x[k] + y[k]));
            prop_assert_eq!(wide(a.minus(b)), std::array::from_fn(|k| x[k] - y[k]));
            prop_assert_eq!(wide(a.minus_sum(b, c)), std::array::from_fn(|k| x[k] - y[k] - z[k]));
        }

        #[test]
        fn the_order_agrees_with_a_folded_integer(a in small(), b in small()) {
            prop_assert_eq!(a.cmp(&b), folded(a).cmp(&folded(b)));
            prop_assert_eq!(folded(a.plus(b)), folded(a) + folded(b));
        }

        #[test]
        fn infinity_absorbs_every_finite_cost(a in finite()) {
            prop_assert_eq!(a.plus(Lex::INFINITY), Lex::INFINITY);
            prop_assert_eq!(Lex::INFINITY.minus(a), Lex::INFINITY);
            prop_assert_eq!(Lex::INFINITY.minus_sum(a, a), Lex::INFINITY);
            prop_assert!(a < Lex::INFINITY);
        }
    }
}
