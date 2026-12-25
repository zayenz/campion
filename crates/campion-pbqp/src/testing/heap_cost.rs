//! A cost type that is `Clone` but not `Copy`, for tests of the generic
//! code: a lexicographic cost whose components live on the heap and whose
//! width is chosen at run time, following campion-core's
//! [run-time width](campion_core::Cost#run-time-widths) rules.

use std::cell::Cell;
use std::cmp::Ordering;
use std::sync::Mutex;

use campion_core::{Cost, Lex};

use crate::local_search::GainCost;
use crate::propagation::PruningTop;
use crate::search::clique_slot::NoSlot;
use crate::search::{SharedCost, is_above_locked, load_locked, store_locked};

/// The most components a [`HeapCost`] holds.
pub(crate) const MAX_WIDTH: usize = 2;

thread_local! {
    /// The heap allocations that [`HeapCost`] values made on this thread.
    static ALLOCATIONS: Cell<usize> = const { Cell::new(0) };
}

/// Returns how many heap allocations [`HeapCost`] values made on this thread
/// while `block` ran.
pub(crate) fn allocations_in(block: impl FnOnce()) -> usize {
    let before = ALLOCATIONS.get();
    block();
    ALLOCATIONS.get() - before
}

/// A lexicographic cost of 1 to [`MAX_WIDTH`] `i64` components on the heap,
/// which compares, adds and narrows as [`Lex`] does at the same width.
///
/// [`ZERO`](Cost::ZERO) and [`INFINITY`](Cost::INFINITY) have no width and
/// allocate nothing. Every other value has a width. Operations read a
/// widthless value at the other operand's width, and two values of different
/// widths that meet panic.
///
/// [`clone_from`](Clone::clone_from) and the in-place arithmetic reuse a
/// value's storage: a value with a width keeps it when it becomes zero or
/// infinity, so only giving a widthless value a width allocates.
#[derive(Debug)]
pub(crate) enum HeapCost {
    Zero,
    Infinity,
    /// A cost with a width: finite, or infinite with every component
    /// `i64::MAX`, as [`Lex`] stores infinity.
    Wide(Vec<i64>),
}

impl HeapCost {
    /// Returns the cost with these components, most important first. A
    /// leading `i64::MAX` gives infinity.
    ///
    /// # Panics
    ///
    /// Panics unless there are 1 to [`MAX_WIDTH`] components.
    pub(crate) fn new(components: &[i64]) -> Self {
        assert!(
            (1..=MAX_WIDTH).contains(&components.len()),
            "a heap cost has 1 to {MAX_WIDTH} components"
        );
        let mut cost = Self::Wide(allocated(components.to_vec()));
        if components[0] == i64::MAX {
            cost.make_infinite();
        }
        cost
    }

    /// Returns this cost as a [`Lex`] of [`MAX_WIDTH`] components, with the
    /// missing trailing components zero. Infinity and the lowest cost map to
    /// their [`Lex`] counterparts, whose trailing components are not zero.
    pub(crate) fn to_lex(&self) -> Lex<MAX_WIDTH> {
        if self.is_infinite() {
            return Lex::INFINITY;
        }
        if self.is_lowest() {
            return Lex::new([i64::MIN; MAX_WIDTH]);
        }
        Lex::padded(self.wide().unwrap_or_default()).expect("a heap cost has at most MAX_WIDTH components")
    }

    /// Returns the components of a cost with a width.
    fn wide(&self) -> Option<&[i64]> {
        match self {
            Self::Wide(components) => Some(components),
            Self::Zero | Self::Infinity => None,
        }
    }

    /// Makes this cost infinite, in its own storage if it has any.
    fn make_infinite(&mut self) {
        match self {
            Self::Wide(components) => components.fill(i64::MAX),
            Self::Zero | Self::Infinity => *self = Self::Infinity,
        }
    }

    /// Replaces this cost with `self` `op` `other`, component by component in
    /// i128, narrowed as [`Lex`] narrows. `other` is finite or this cost
    /// infinite when `op` subtracts.
    fn combine(&mut self, other: &Self, op: fn(i128, i128) -> i128) {
        if self.is_infinite() || other.is_infinite() {
            self.make_infinite();
            return;
        }
        let Some(other) = other.wide() else {
            return;
        };
        if let Self::Zero = self {
            *self = Self::Wide(allocated(vec![0; other.len()]));
        }
        let Self::Wide(own) = self else {
            unreachable!("a finite cost is zero or has a width");
        };
        check_widths(own.len(), other.len());
        let mut exact = [0; MAX_WIDTH];
        for (k, exact) in exact.iter_mut().enumerate().take(own.len()) {
            *exact = op(i128::from(own[k]), i128::from(other[k]));
        }
        narrow_into(own, |k| exact[k]);
    }
}

/// Stores in `components` the cost whose component k is `exact(k)`, narrowed
/// as [`Lex`] narrows: a leading component at or above `i64::MAX` gives
/// infinity, one below `i64::MIN` the lowest cost, and a trailing component
/// outside `i64` panics.
fn narrow_into(components: &mut [i64], exact: impl Fn(usize) -> i128) {
    let leading = exact(0);
    if leading >= i128::from(i64::MAX) {
        components.fill(i64::MAX);
    } else if leading < i128::from(i64::MIN) {
        components.fill(i64::MIN);
    } else {
        components[0] = leading as i64;
        for (k, component) in components.iter_mut().enumerate().skip(1) {
            *component = narrow_trailing(k, exact(k));
        }
    }
}

/// Counts the allocation that made `components`.
fn allocated(components: Vec<i64>) -> Vec<i64> {
    ALLOCATIONS.set(ALLOCATIONS.get() + 1);
    components
}

/// Panics unless two costs of these widths may meet.
fn check_widths(first: usize, second: usize) {
    assert!(first == second, "heap costs of widths {first} and {second} met");
}

/// Narrows trailing component `component`, whose exact value is `exact`,
/// and panics outside `i64`, as [`Lex`] does.
fn narrow_trailing(component: usize, exact: i128) -> i64 {
    i64::try_from(exact).unwrap_or_else(|_| panic!("lexicographic component {component} left i64: {exact}"))
}

/// Returns component `k` of a finite cost, reading a widthless one as zero.
fn component(components: &[i64], k: usize) -> i128 {
    components.get(k).copied().map_or(0, i128::from)
}

impl Clone for HeapCost {
    fn clone(&self) -> Self {
        match self {
            Self::Zero => Self::Zero,
            Self::Infinity => Self::Infinity,
            Self::Wide(components) => Self::Wide(allocated(components.clone())),
        }
    }

    fn clone_from(&mut self, source: &Self) {
        match (self, source) {
            (Self::Wide(own), Self::Wide(other)) if own.len() == other.len() => own.copy_from_slice(other),
            (Self::Wide(own), Self::Zero) => own.fill(0),
            (Self::Wide(own), Self::Infinity) => own.fill(i64::MAX),
            (own, source) => *own = source.clone(),
        }
    }
}

impl PartialEq for HeapCost {
    fn eq(&self, other: &Self) -> bool {
        self.partial_cmp(other) == Some(Ordering::Equal)
    }
}

impl PartialOrd for HeapCost {
    /// Orders infinity above every finite cost and finite costs
    /// lexicographically, with a widthless zero read at the other's width.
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
                let width = own.len().max(theirs.len());
                (0..width)
                    .map(|k| component(own, k).cmp(&component(theirs, k)))
                    .find(|order| order.is_ne())
                    .unwrap_or(Ordering::Equal)
            }
        };
        Some(order)
    }
}

impl Cost for HeapCost {
    const ZERO: Self = Self::Zero;
    const INFINITY: Self = Self::Infinity;

    fn is_infinite(&self) -> bool {
        match self {
            Self::Zero => false,
            Self::Infinity => true,
            Self::Wide(components) => components[0] == i64::MAX,
        }
    }

    fn is_valid(&self) -> bool {
        true
    }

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
    /// as [`Lex`] does.
    fn minus_sum(&self, a: &Self, b: &Self) -> Self {
        debug_assert!(!a.is_infinite() && !b.is_infinite(), "cannot subtract infinity");
        if self.is_infinite() {
            return Self::Infinity;
        }
        let terms = [self, a, b].map(|cost| cost.wide().unwrap_or_default());
        let Some(width) = terms.iter().map(|term| term.len()).find(|&width| width > 0) else {
            return Self::Zero;
        };
        for term in terms.iter().filter(|term| !term.is_empty()) {
            check_widths(width, term.len());
        }
        let mut difference = allocated(vec![0; width]);
        narrow_into(&mut difference, |k| {
            component(terms[0], k) - component(terms[1], k) - component(terms[2], k)
        });
        Self::Wide(difference)
    }

    fn components(&self) -> Option<&[i64]> {
        Some(self.wide().unwrap_or_default())
    }
}

impl PruningTop for HeapCost {
    type Slot = NoSlot;

    fn pruning_top(upper_bound: Self, _epsilon: f64) -> Self {
        upper_bound
    }
}

impl SharedCost for HeapCost {
    type Cell = Mutex<HeapCost>;

    fn cell(cost: Self) -> Mutex<HeapCost> {
        Mutex::new(cost)
    }

    fn load(cell: &Mutex<HeapCost>) -> Self {
        load_locked(cell)
    }

    fn store(cell: &Mutex<HeapCost>, cost: &Self) {
        store_locked(cell, cost);
    }

    fn is_above(&self, cell: &Mutex<HeapCost>) -> bool {
        is_above_locked(self, cell)
    }
}

/// Sums as [`Lex`] at [`MAX_WIDTH`] components.
impl GainCost for HeapCost {
    type Sum = <Lex<MAX_WIDTH> as GainCost>::Sum;

    const ZERO_SUM: Self::Sum = <Lex<MAX_WIDTH> as GainCost>::ZERO_SUM;

    fn to_sum(self) -> Self::Sum {
        self.to_lex().to_sum()
    }

    fn sums_may_tie(first: Self::Sum, second: Self::Sum) -> bool {
        <Lex<MAX_WIDTH> as GainCost>::sums_may_tie(first, second)
    }
}

#[cfg(test)]
mod tests {
    use campion_core::{Limits, SolutionChecker};
    use campion_testkit::property_config;
    use proptest::prelude::*;

    use super::*;
    use crate::builder::BuildError;
    use crate::exact::{self, Config, Inputs, SolveError};
    use crate::generators::{Uniform, uniform};
    use crate::model::Instance;
    use crate::search::Incumbent;
    use crate::{brute_force, fusion, heuristic, lns, local_search};

    /// The exact configurations of the cost-type agreement tests.
    const SEQUENTIAL: [Config; 9] = [
        Config::DFS_BAB,
        Config::DFS_BAB_WDEG_EDAC,
        Config::HBFS_WDEG_EDAC,
        Config::DFS_BAB_WDEG_EDAC_LUBY,
        Config::DFS_BAB_WDEG_VAC_ROOT,
        Config::DFS_BAB_WDEG_VAC,
        Config::DFS_BAB_WDEG_EDAC_SUBST,
        Config::DFS_BAB_WDEG_EDAC_BE,
        Config::DFS_BAB_WDEG_EDAC_DDS,
    ];

    const BUDGET: Limits = Limits {
        time: None,
        nodes: Some(200),
    };

    fn heap(draw: i64) -> HeapCost {
        HeapCost::new(&[draw])
    }

    fn lex(draw: i64) -> Lex<1> {
        Lex::new([draw])
    }

    /// Returns a cost as an i64, the type the agreement tests compare in.
    fn narrow(cost: &HeapCost) -> i64 {
        if cost.is_infinite() {
            return i64::MAX;
        }
        cost.to_lex().to_array()[0]
    }

    /// Small instances from [`uniform`] as i64, [`Lex<1>`] and heap costs.
    fn instances() -> impl Strategy<Value = (Instance<i64>, Instance<Lex<1>>, Instance<HeapCost>)> {
        (1..=5_usize, 1..=3_usize, 0..=100_u32, 0..=40_u32, any::<u64>()).prop_map(
            |(nodes, max_options, edge_percent, forbidden_percent, seed)| {
                let parameters = Uniform {
                    nodes,
                    max_options,
                    edge_percent,
                    forbidden_percent,
                    max_magnitude: 5,
                };
                (
                    uniform(&parameters, seed, |draw| draw).unwrap(),
                    uniform(&parameters, seed, lex).unwrap(),
                    uniform(&parameters, seed, heap).unwrap(),
                )
            },
        )
    }

    fn components() -> impl Strategy<Value = Vec<i64>> {
        let component = prop_oneof![-1000_i64..=1000, Just(i64::MAX), Just(i64::MIN + 5), Just(i64::MAX - 5)];
        (1..=MAX_WIDTH).prop_flat_map(move |width| {
            (
                component.clone(),
                proptest::collection::vec(-1000_i64..=1000, width - 1),
            )
                .prop_map(|(leading, trailing)| [vec![leading], trailing].concat())
        })
    }

    /// Returns `cost`, of width `K` or widthless, as a [`Lex<K>`].
    fn as_lex<const K: usize>(cost: &HeapCost) -> Lex<K> {
        if cost.is_infinite() {
            return Lex::INFINITY;
        }
        Lex::padded(cost.components().unwrap()).unwrap()
    }

    /// Checks that plus, minus, minus_sum and comparison agree with [`Lex<K>`]
    /// for costs of width `K`.
    fn check_arithmetic<const K: usize>(first: &[i64], second: &[i64], third: &[i64]) -> Result<(), TestCaseError> {
        let (a, b, c) = (HeapCost::new(first), HeapCost::new(second), HeapCost::new(third));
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

    proptest! {
        #![proptest_config(property_config())]

        /// Plus, minus, comparison and minus_sum agree with [`Lex`] at the
        /// same width.
        #[test]
        fn arithmetic_agrees_with_lex(
            (first, second, third) in components().prop_flat_map(|first| {
                let width = first.len();
                let finite = proptest::collection::vec(-1000_i64..=1000, width);
                (Just(first), finite.clone(), finite)
            }),
        ) {
            match first.len() {
                1 => check_arithmetic::<1>(&first, &second, &third)?,
                _ => check_arithmetic::<2>(&first, &second, &third)?,
            }
        }

        /// The exact solvers agree with i64 in status and cost, and with
        /// [`Lex<1>`] also in nodes and assignment. Every solution passes the
        /// checker, as the i64 one does.
        #[test]
        fn exact_solvers_agree((narrow_instance, lex_instance, instance) in instances()) {
            for config in SEQUENTIAL {
                let wide = exact::solve(&lex_instance, config, &Inputs::default());
                let solved = exact::solve(&instance, config, &Inputs::default());
                let reference = exact::solve(&narrow_instance, config, &Inputs::default());
                let (wide, solved) = match (wide, solved) {
                    (Ok(wide), Ok(solved)) => (wide, solved),
                    (Err(wide), Err(solved)) => {
                        prop_assert_eq!(wide, solved);
                        prop_assert_eq!(solved, SolveError::VacNeedsIntegerCosts);
                        continue;
                    }
                    (wide, solved) => {
                        return Err(TestCaseError::fail(format!("{config:?}: {wide:?} but {solved:?}")));
                    }
                };
                prop_assert_eq!(solved.report.statistics.nodes, wide.report.statistics.nodes);
                let (outcome, wide) = (&solved.report.outcome, &wide.report.outcome);
                prop_assert_eq!(outcome.status(), wide.status());
                prop_assert_eq!(
                    outcome.solution().map(|solution| solution.assignment().clone()),
                    wide.solution().map(|solution| solution.assignment().clone())
                );
                let reference = reference.unwrap().report.outcome;
                prop_assert_eq!(outcome.status(), reference.status());
                prop_assert_eq!(
                    outcome.solution().map(|solution| narrow(&solution.cost())),
                    reference.solution().map(|solution| solution.cost())
                );
                if let Some(solution) = outcome.solution() {
                    prop_assert!(instance.check(solution).is_ok());
                }
            }
        }

        /// Brute force, the heuristics, local search, LNS and fusion agree
        /// with i64 in cost.
        #[test]
        fn other_solvers_agree((narrow_instance, _, instance) in instances()) {
            let cost = |solution: Option<&campion_core::Solution<HeapCost, _>>| solution.map(|solution| narrow(&solution.cost()));
            let brute = brute_force::solve(&instance, Limits::default()).unwrap().outcome;
            let reference = brute_force::solve(&narrow_instance, Limits::default()).unwrap().outcome;
            prop_assert_eq!(cost(brute.solution()), reference.solution().map(|solution| solution.cost()));
            for config in [heuristic::Config::RN_LLVM, heuristic::Config::RN_EARLY_LLVM, heuristic::Config::RN_EARLY_RATIO] {
                let solved = heuristic::solve(&instance, config).outcome;
                let reference = heuristic::solve(&narrow_instance, config).outcome;
                prop_assert_eq!(cost(solved.solution()), reference.solution().map(|solution| solution.cost()));
            }
            for method in [local_search::Method::Descent, local_search::Method::Tabu] {
                let config = local_search::Config { method, seed: 1 };
                let solved = local_search::solve(&instance, config, BUDGET).outcome;
                let reference = local_search::solve(&narrow_instance, config, BUDGET).outcome;
                prop_assert_eq!(cost(solved.solution()), reference.solution().map(|solution| solution.cost()));
            }
            let solved = lns::solve(&instance, lns::Config { seed: 1 }, BUDGET).report.outcome;
            let reference = lns::solve(&narrow_instance, lns::Config { seed: 1 }, BUDGET).report.outcome;
            prop_assert_eq!(cost(solved.solution()), reference.solution().map(|solution| solution.cost()));
            let solved = fusion::solve(&instance, fusion::Config { seed: 1 }, BUDGET).report.outcome;
            let reference = fusion::solve(&narrow_instance, fusion::Config { seed: 1 }, BUDGET).report.outcome;
            prop_assert_eq!(cost(solved.solution()), reference.solution().map(|solution| solution.cost()));
        }
    }

    #[test]
    fn the_clique_bound_is_refused_as_for_lex() {
        let mut builder = Instance::builder();
        builder
            .add_node(vec![HeapCost::new(&[1]), HeapCost::new(&[2])])
            .unwrap();
        let instance = builder.build().unwrap();
        let refusal = exact::solve(&instance, Config::DFS_BAB_WDEG_EDAC_LAP, &Inputs::default()).unwrap_err();
        assert_eq!(refusal, SolveError::CliqueBoundNeedsScalarCosts);
    }

    #[test]
    fn widthless_costs_read_at_the_other_width() {
        let zero = HeapCost::new(&[0, 0]);
        assert_eq!(HeapCost::ZERO, zero);
        assert_eq!(HeapCost::INFINITY, HeapCost::new(&[i64::MAX, 3]));
        assert!(HeapCost::ZERO < HeapCost::new(&[0, 1]));
        assert!(HeapCost::ZERO > HeapCost::new(&[-1, 5]));
        assert_eq!(HeapCost::ZERO.plus(HeapCost::new(&[4, -2])), HeapCost::new(&[4, -2]));
        assert_eq!(HeapCost::ZERO.components(), Some(&[][..]));
        let difference = HeapCost::ZERO.minus_sum(&HeapCost::new(&[1, 2]), &HeapCost::ZERO);
        assert_eq!(difference, HeapCost::new(&[-1, -2]));
    }

    #[test]
    #[should_panic(expected = "heap costs of widths 1 and 2 met")]
    fn costs_of_two_widths_panic_when_they_meet() {
        let _ = HeapCost::new(&[1]).plus(HeapCost::new(&[1, 2]));
    }

    #[test]
    fn storage_is_reused_in_place() {
        let mut cost = HeapCost::new(&[1, 2]);
        let other = HeapCost::new(&[3, 4]);
        let allocations = allocations_in(|| {
            cost.clone_from(&other);
            cost.plus_assign(&other);
            cost.minus_assign(&other);
            cost.clone_from(&HeapCost::ZERO);
            cost.plus_assign(&HeapCost::INFINITY);
            cost.clone_from(&other);
        });
        assert_eq!(allocations, 0);
        assert_eq!(cost, other);
    }

    /// Once the incumbent holds a cost, offers store into its storage.
    #[test]
    fn offers_reuse_the_incumbent_storage() {
        let incumbent = Incumbent::<HeapCost, usize>::new();
        assert!(incumbent.offer(HeapCost::new(&[5, 1]), &[0]));
        let (better, worse) = (HeapCost::new(&[3, 2]), HeapCost::new(&[9, 0]));
        let allocations = allocations_in(|| {
            assert!(incumbent.offer(better, &[1]));
            assert!(!incumbent.offer(worse, &[0]));
        });
        assert_eq!(allocations, 0);
        assert_eq!(incumbent.cost(), HeapCost::new(&[3, 2]));
    }

    #[test]
    fn the_builder_rejects_mixed_widths() {
        let mut builder = Instance::builder();
        builder.add_node(vec![HeapCost::ZERO, HeapCost::new(&[1])]).unwrap();
        builder
            .add_node(vec![HeapCost::new(&[1, 0]), HeapCost::INFINITY])
            .unwrap();
        assert_eq!(
            builder.build().unwrap_err(),
            BuildError::MixedWidths { expected: 1, found: 2 }
        );
    }

    #[test]
    fn the_builder_accepts_widthless_costs_beside_any_width() {
        let mut builder = Instance::builder();
        builder
            .add_node(vec![HeapCost::ZERO, HeapCost::new(&[1, 5]), HeapCost::INFINITY])
            .unwrap();
        builder.add_node(vec![HeapCost::new(&[2, -1]), HeapCost::ZERO]).unwrap();
        assert!(builder.build().is_ok());
    }

    /// A widthless entry in a table does not hide its other entries from the
    /// range rule.
    #[test]
    fn the_builder_bounds_components_beside_a_widthless_cost() {
        let mut builder = Instance::builder();
        builder
            .add_node(vec![HeapCost::new(&[0, 1 << 50]), HeapCost::ZERO])
            .unwrap();
        assert_eq!(
            builder.build().unwrap_err(),
            BuildError::ComponentRange { component: 1 }
        );
    }

    /// Every table of this instance has minimum 0, so c₀ has no width when
    /// bucket elimination takes over.
    #[test]
    fn bucket_elimination_takes_a_widthless_constant() {
        let mut builder = Instance::builder();
        let nodes: Vec<_> = (0..4)
            .map(|_| builder.add_node(vec![HeapCost::ZERO, HeapCost::ZERO]).unwrap())
            .collect();
        let costs = [1, 0, 0, 1].map(|cost| HeapCost::new(&[cost, cost]));
        let matrix = builder.add_matrix(2, 2, costs.to_vec()).unwrap();
        for (place, &first) in nodes.iter().enumerate() {
            for &second in &nodes[place + 1..] {
                builder.add_edge(first, second, matrix).unwrap();
            }
        }
        let instance = builder.build().unwrap();
        let solved = exact::solve(&instance, Config::DFS_BAB_WDEG_EDAC_BE, &Inputs::default()).unwrap();
        let solution = solved.report.outcome.solution().unwrap();
        assert_eq!(solution.cost(), HeapCost::new(&[2, 2]));
    }
}
