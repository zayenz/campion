use std::cmp::Ordering;

use super::Cost;
use super::lex::narrow_trailing;

/// A lexicographic cost whose number of priorities is chosen when a value is
/// made, with its `i64` components on the heap.
///
/// It compares, adds and narrows as [`Lex`](super::Lex) of the same width
/// does, including Lex's [arithmetic](super::Lex#arithmetic): the leading
/// component saturates, and a trailing component that leaves `i64` panics.
/// Use it where the width is known only at run time, such as a file with
/// more priorities than a shipped `Lex` size holds:
///
/// ```
/// use campion_core::{Cost, HeapLex};
///
/// let fewer_violations = HeapLex::new(vec![0, 900, 9]);
/// let more_violations = HeapLex::new(vec![1, 0, 0]);
/// assert!(fewer_violations < more_violations);
/// let sum = HeapLex::new(vec![1, 2, 3]).plus(HeapLex::new(vec![0, -5, 1]));
/// assert_eq!(sum, HeapLex::new(vec![1, -3, 4]));
/// ```
///
/// # Width
///
/// The type follows the [run-time width](Cost#run-time-widths) rules of
/// [`Cost`]:
///
/// - [`ZERO`](Cost::ZERO) and [`INFINITY`](Cost::INFINITY) have no width and
///   allocate nothing. An operation reads them at the other operand's width:
///   zero equals the all-zero cost of every width, and infinity equals every
///   infinite cost. [`components`](Cost::components) returns `Some(&[])` for
///   both.
/// - Every value made by [`new`](HeapLex::new) has a width of at least 1, and
///   a leading `i64::MAX` makes it infinite.
/// - Two finite values of different widths that meet in an operation or a
///   comparison panic, naming both widths. An infinite value meets a value of
///   any width.
///
/// ```
/// use campion_core::{Cost, HeapLex};
///
/// assert_eq!(HeapLex::ZERO, HeapLex::new(vec![0, 0, 0]));
/// assert_eq!(HeapLex::INFINITY, HeapLex::new(vec![i64::MAX, 4]));
/// assert!(HeapLex::ZERO > HeapLex::new(vec![0, -1]));
/// assert_eq!(HeapLex::ZERO.components(), Some(&[][..]));
/// ```
///
/// ```should_panic
/// use campion_core::{Cost, HeapLex};
///
/// // Widths 2 and 3 meet, which is a bug in the caller.
/// let _ = HeapLex::new(vec![1, 2]).plus(HeapLex::new(vec![1, 2, 3]));
/// ```
///
/// # Storage
///
/// [`plus_assign`](Cost::plus_assign), [`minus_assign`](Cost::minus_assign)
/// and [`clone_from`](Clone::clone_from) work in the target's storage, so
/// they allocate only when they give a widthless value a width. A value
/// keeps its storage when it becomes zero or infinite. [`plus`](Cost::plus)
/// and [`minus`](Cost::minus) work in the storage of `self`, and
/// [`minus_sum`](Cost::minus_sum) allocates its result.
///
/// Prefer [`Lex`](super::Lex) where the width is known when compiling. At
/// width 12, PBQP's depth-first solver with `HeapLex` retired 2.4 to 3.4
/// times the instructions it retired with `Lex<12>`, over the same search, on
/// generated layout instances of 470 to 17,473 nodes with and without EDAC.
///
/// The type has no proof support: proof logging needs a cost type that is
/// `Copy`.
#[derive(Debug)]
pub struct HeapLex(Repr);

#[derive(Debug)]
enum Repr {
    Zero,
    Infinity,
    /// A cost with a width: finite, or infinite with every component
    /// `i64::MAX`, as `Lex` stores infinity.
    Wide(Box<[i64]>),
}

impl HeapLex {
    /// Returns the cost with these components, most important first. A
    /// leading `i64::MAX` gives infinity, which keeps the width.
    ///
    /// # Panics
    ///
    /// Panics if `components` is empty, as `Lex<0>` fails to compile.
    pub fn new(components: Vec<i64>) -> Self {
        assert!(
            !components.is_empty(),
            "a lexicographic cost needs at least one component"
        );
        let mut cost = Self(Repr::Wide(components.into_boxed_slice()));
        if cost.is_infinite() {
            cost.make_infinite();
        }
        cost
    }

    /// Returns the components of a cost with a width.
    fn wide(&self) -> Option<&[i64]> {
        match &self.0 {
            Repr::Wide(components) => Some(components),
            Repr::Zero | Repr::Infinity => None,
        }
    }

    /// Makes this cost infinite, in its own storage if it has any.
    fn make_infinite(&mut self) {
        match &mut self.0 {
            Repr::Wide(components) => components.fill(i64::MAX),
            Repr::Zero | Repr::Infinity => self.0 = Repr::Infinity,
        }
    }

    /// Replaces this cost with `self` `op` `other`, component by component
    /// in i128 and narrowed as `Lex` narrows. When `op` subtracts, `other`
    /// is finite.
    fn combine(&mut self, other: &Self, op: fn(i128, i128) -> i128) {
        if self.is_infinite() || other.is_infinite() {
            self.make_infinite();
            return;
        }
        let Some(other) = other.wide() else {
            return;
        };
        if let Repr::Zero = self.0 {
            self.0 = Repr::Wide(vec![0; other.len()].into_boxed_slice());
        }
        let Repr::Wide(own) = &mut self.0 else {
            unreachable!("a finite cost is zero or has a width");
        };
        check_widths(own.len(), other.len());
        // Each component reads only its own pair, so the result can be
        // written in place once the leading component is known.
        let leading = op(i128::from(own[0]), i128::from(other[0]));
        if leading >= i128::from(i64::MAX) {
            own.fill(i64::MAX);
        } else if leading < i128::from(i64::MIN) {
            own.fill(i64::MIN);
        } else {
            own[0] = leading as i64;
            for (k, component) in own.iter_mut().enumerate().skip(1) {
                *component = narrow_trailing(k, op(i128::from(*component), i128::from(other[k])));
            }
        }
    }
}

/// Panics unless two costs of these widths may meet.
fn check_widths(first: usize, second: usize) {
    assert!(
        first == second,
        "lexicographic costs of widths {first} and {second} met"
    );
}

/// Returns component `k` of a finite cost, reading a widthless one as zero.
fn component(components: &[i64], k: usize) -> i128 {
    components.get(k).copied().map_or(0, i128::from)
}

impl Clone for HeapLex {
    fn clone(&self) -> Self {
        Self(match &self.0 {
            Repr::Zero => Repr::Zero,
            Repr::Infinity => Repr::Infinity,
            Repr::Wide(components) => Repr::Wide(components.clone()),
        })
    }

    /// Copies `source` into this value's storage when both have the same
    /// width or `source` has none, and clones otherwise.
    fn clone_from(&mut self, source: &Self) {
        match (&mut self.0, &source.0) {
            (Repr::Wide(own), Repr::Wide(other)) if own.len() == other.len() => own.copy_from_slice(other),
            (Repr::Wide(own), Repr::Zero) => own.fill(0),
            (Repr::Wide(own), Repr::Infinity) => own.fill(i64::MAX),
            _ => *self = source.clone(),
        }
    }
}

impl PartialEq for HeapLex {
    fn eq(&self, other: &Self) -> bool {
        self.partial_cmp(other) == Some(Ordering::Equal)
    }
}

impl PartialOrd for HeapLex {
    /// Orders infinity above every finite cost and finite costs
    /// lexicographically, with a widthless zero read at the other's width.
    ///
    /// # Panics
    ///
    /// Panics if both costs are finite, both have a width and the widths
    /// differ.
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        let order = match (self.is_infinite(), other.is_infinite()) {
            (true, true) => Ordering::Equal,
            (true, false) => Ordering::Greater,
            (false, true) => Ordering::Less,
            (false, false) => {
                let (own, theirs) = (self.wide().unwrap_or_default(), other.wide().unwrap_or_default());
                if !own.is_empty() && !theirs.is_empty() {
                    check_widths(own.len(), theirs.len());
                }
                (0..own.len().max(theirs.len()))
                    .map(|k| component(own, k).cmp(&component(theirs, k)))
                    .find(|order| order.is_ne())
                    .unwrap_or(Ordering::Equal)
            }
        };
        Some(order)
    }
}

impl Cost for HeapLex {
    const ZERO: Self = Self(Repr::Zero);
    const INFINITY: Self = Self(Repr::Infinity);

    #[inline]
    fn is_infinite(&self) -> bool {
        match &self.0 {
            Repr::Zero => false,
            Repr::Infinity => true,
            Repr::Wide(components) => components[0] == i64::MAX,
        }
    }

    fn is_valid(&self) -> bool {
        true
    }

    /// Returns whether every component is `i64::MIN`, without the clone of
    /// the provided method.
    fn is_lowest(&self) -> bool {
        self.wide()
            .is_some_and(|components| components.iter().all(|&component| component == i64::MIN))
    }

    fn plus(mut self, other: Self) -> Self {
        self.plus_assign(&other);
        self
    }

    fn minus(mut self, finite: Self) -> Self {
        self.minus_assign(&finite);
        self
    }

    fn plus_assign(&mut self, other: &Self) {
        self.combine(other, |own, other| own + other);
    }

    fn minus_assign(&mut self, finite: &Self) {
        assert!(!finite.is_infinite(), "cannot subtract infinity");
        self.combine(finite, |own, finite| own - finite);
    }

    /// Subtracts each component exactly in i128 and narrows only the whole,
    /// as `Lex` does. A finite result with a width is one allocation.
    ///
    /// # Panics
    ///
    /// In debug builds, panics if `a` or `b` is infinity, as `Lex` does. In
    /// every build, panics if two finite costs have different widths, or if a
    /// trailing component of the result leaves `i64`.
    fn minus_sum(&self, a: &Self, b: &Self) -> Self {
        debug_assert!(!a.is_infinite() && !b.is_infinite(), "cannot subtract infinity");
        if self.is_infinite() {
            return Self::INFINITY;
        }
        let terms = [self, a, b].map(|cost| cost.wide().unwrap_or_default());
        let Some(width) = terms.iter().map(|term| term.len()).find(|&width| width > 0) else {
            return Self::ZERO;
        };
        for term in terms.iter().filter(|term| !term.is_empty()) {
            check_widths(width, term.len());
        }
        let exact = |k| component(terms[0], k) - component(terms[1], k) - component(terms[2], k);
        let leading = exact(0);
        let components = if leading >= i128::from(i64::MAX) {
            vec![i64::MAX; width]
        } else if leading < i128::from(i64::MIN) {
            vec![i64::MIN; width]
        } else {
            (0..width)
                .map(|k| match k {
                    0 => leading as i64,
                    _ => narrow_trailing(k, exact(k)),
                })
                .collect()
        };
        Self(Repr::Wide(components.into_boxed_slice()))
    }

    /// Returns the components, most important first, or an empty slice for
    /// the widthless [`ZERO`](Cost::ZERO) and [`INFINITY`](Cost::INFINITY).
    fn components(&self) -> Option<&[i64]> {
        Some(self.wide().unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::super::Lex;
    use super::*;

    fn heap(components: &[i64]) -> HeapLex {
        HeapLex::new(components.to_vec())
    }

    /// Returns `cost`, of width `K` or widthless, as a [`Lex<K>`].
    fn as_lex<const K: usize>(cost: &HeapLex) -> Lex<K> {
        if cost.is_infinite() {
            return Lex::INFINITY;
        }
        Lex::padded(cost.components().unwrap()).unwrap()
    }

    /// Checks that plus, minus, minus_sum, comparison, `is_infinite` and
    /// `is_lowest` agree with [`Lex<K>`] on costs of width `K`.
    fn check_arithmetic<const K: usize>(first: &[i64], second: &[i64], third: &[i64]) -> Result<(), TestCaseError> {
        let (a, b, c) = (heap(first), heap(second), heap(third));
        let lex = |components: &[i64]| Lex::<K>::padded(components).unwrap();
        let (la, lb, lc) = (lex(first), lex(second), lex(third));
        prop_assert_eq!(as_lex::<K>(&a.clone().plus(b.clone())), la.plus(lb));
        prop_assert_eq!(as_lex::<K>(&b.clone().plus(a.clone())), lb.plus(la));
        prop_assert_eq!(as_lex::<K>(&a.clone().minus(b.clone())), la.minus(lb));
        prop_assert_eq!(as_lex::<K>(&a.minus_sum(&b, &c)), la.minus_sum(&lb, &lc));
        prop_assert_eq!(a.partial_cmp(&b), la.partial_cmp(&lb));
        prop_assert_eq!(a.is_infinite(), la.is_infinite());
        prop_assert_eq!(a.is_lowest(), la.is_lowest());
        Ok(())
    }

    /// A first cost of width 1, 3 or 12, whose leading component may be
    /// infinite or near either end of the range, and two finite costs of the
    /// same width.
    fn triples() -> impl Strategy<Value = (Vec<i64>, Vec<i64>, Vec<i64>)> {
        let leading = prop_oneof![
            -1000_i64..=1000,
            Just(i64::MAX),
            Just(i64::MIN),
            Just(i64::MIN + 5),
            Just(i64::MAX - 5)
        ];
        prop_oneof![Just(1_usize), Just(3), Just(12)].prop_flat_map(move |width| {
            let trailing = proptest::collection::vec(-1000_i64..=1000, width - 1);
            let first = (leading.clone(), trailing).prop_map(|(leading, trailing)| [vec![leading], trailing].concat());
            let finite = proptest::collection::vec(-1000_i64..=1000, width);
            (first, finite.clone(), finite)
        })
    }

    #[test]
    fn heap_lex_follows_the_shared_rules() {
        super::super::tests::assert_shared_rules(&[
            heap(&[i64::MIN; 3]),
            heap(&[-1, i64::MAX, 0]),
            heap(&[0, -4, 7]),
            heap(&[0; 3]),
            HeapLex::ZERO,
            heap(&[i64::MAX - 1, i64::MIN, 5]),
        ]);
    }

    proptest! {
        #[test]
        fn arithmetic_agrees_with_lex((first, second, third) in triples()) {
            match first.len() {
                1 => check_arithmetic::<1>(&first, &second, &third)?,
                3 => check_arithmetic::<3>(&first, &second, &third)?,
                _ => check_arithmetic::<12>(&first, &second, &third)?,
            }
        }
    }

    #[test]
    fn widthless_costs_read_at_the_other_width() {
        assert_eq!(HeapLex::ZERO, heap(&[0, 0]));
        assert_eq!(HeapLex::INFINITY, heap(&[i64::MAX, 3]));
        assert!(HeapLex::ZERO < heap(&[0, 1]));
        assert!(HeapLex::ZERO > heap(&[-1, 5]));
        assert!(HeapLex::INFINITY > heap(&[i64::MAX - 1, 5]));
        assert_eq!(HeapLex::ZERO.plus(heap(&[4, -2])), heap(&[4, -2]));
        assert_eq!(HeapLex::ZERO.minus(heap(&[4, -2])), heap(&[-4, 2]));
        assert_eq!(HeapLex::ZERO.components(), Some(&[][..]));
        assert_eq!(HeapLex::INFINITY.components(), Some(&[][..]));
        assert_eq!(HeapLex::ZERO.minus_sum(&heap(&[1, 2]), &HeapLex::ZERO), heap(&[-1, -2]));
        assert_eq!(HeapLex::ZERO.minus_sum(&HeapLex::ZERO, &HeapLex::ZERO), HeapLex::ZERO);
    }

    #[test]
    fn an_infinite_cost_keeps_its_width() {
        let infinite = heap(&[i64::MAX, 3, -2]);
        assert_eq!(infinite.components(), Some(&[i64::MAX; 3][..]));
        let mut cost = heap(&[1, 2]);
        cost.plus_assign(&HeapLex::INFINITY);
        assert_eq!(cost.components(), Some(&[i64::MAX; 2][..]));
    }

    #[test]
    fn an_infinite_cost_meets_costs_of_every_width() {
        let infinite = heap(&[i64::MAX, 1]);
        let finite = heap(&[4, 0, 2]);
        assert!(infinite > finite && finite < infinite);
        assert_eq!(infinite, heap(&[i64::MAX; 3]));
        assert!(finite.plus(infinite).is_infinite());
    }

    #[test]
    #[should_panic(expected = "a lexicographic cost needs at least one component")]
    fn a_cost_without_components_panics() {
        HeapLex::new(Vec::new());
    }

    #[test]
    #[should_panic(expected = "lexicographic costs of widths 1 and 2 met")]
    fn costs_of_two_widths_panic_when_they_meet() {
        let _ = heap(&[1]).plus(heap(&[1, 2]));
    }

    #[test]
    #[should_panic(expected = "lexicographic costs of widths 3 and 2 met")]
    fn costs_of_two_widths_panic_when_compared() {
        let _ = heap(&[1, 0, 0]) < heap(&[1, 2]);
    }

    #[test]
    #[should_panic(expected = "lexicographic component 2 left i64: -9223372036854775809")]
    fn a_trailing_overflow_fails() {
        heap(&[0, 5, i64::MIN]).minus(heap(&[0, 2, 1]));
    }

    #[test]
    #[should_panic(expected = "lexicographic component 1 left i64: 9223372036854775808")]
    fn a_trailing_overflow_in_minus_sum_fails() {
        heap(&[0, i64::MAX]).minus_sum(&heap(&[0, -1]), &HeapLex::ZERO);
    }

    #[test]
    #[should_panic(expected = "cannot subtract infinity")]
    fn heap_lex_refuses_to_subtract_infinity() {
        heap(&[1, 2]).minus(HeapLex::INFINITY);
    }
}
