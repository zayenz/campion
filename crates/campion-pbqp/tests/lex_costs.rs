//! Lexicographic runs of every solver agree with i128 runs of the folded
//! instance: the fold of the lexicographic optimum is the i128 optimum, and
//! the i128 optimum's assignment has the lexicographic optimum's cost. Runs
//! on [`HeapLex`] agree with runs on [`Lex`] of the same width.

use std::num::NonZeroUsize;

use campion_core::{Cost, HeapLex, Lex, Limits, Outcome, SolutionChecker, Status};
use campion_pbqp::exact::{self, Config, Inputs, Portfolio, SolveError};
use campion_pbqp::generators::{Encoding, Layout, Priority, PriorityOrder, layout_priorities};
use campion_pbqp::lex::{self, Fold};
use campion_pbqp::local_search::Method;
use campion_pbqp::proof::{self, EncodeError, ProofError};
use campion_pbqp::{Assignment, Instance, brute_force, fusion, heuristic, lns, local_search};
use campion_testkit::{assert_claims_hold, property_config};
use proptest::prelude::*;

const TWO: NonZeroUsize = NonZeroUsize::new(2).expect("2 is not zero");

/// The moves or search nodes that local search, LNS and fusion may use.
const BUDGET: Limits = Limits {
    time: None,
    nodes: Some(2_000),
};

/// The sequential exact configurations: plain search, each consistency, RII,
/// dead-end elimination, HBFS, bucket elimination, improving substitutions,
/// decomposition during search and register symmetry.
const SEQUENTIAL: [Config; 10] = [
    Config::DFS_BAB,
    Config::DFS_BAB_WDEG_EDAC,
    Config::DFS_BAB_FDAC,
    Config::DFS_BAB_RII,
    Config::DFS_BAB_WDEG_EDAC_DEE,
    Config::HBFS_WDEG_EDAC,
    Config::DFS_BAB_WDEG_EDAC_BE,
    Config::DFS_BAB_WDEG_EDAC_SUBST,
    Config::DFS_BAB_WDEG_EDAC_DDS,
    Config::DFS_BAB_WDEG_EDAC_SYM,
];

/// Each exact run's status, cost and assignment.
fn exact_runs<C: exact::ExactCost>(instance: &Instance<C>) -> Vec<(Status, Option<C>, Option<Assignment>)> {
    let mut reports: Vec<_> = SEQUENTIAL
        .iter()
        .map(|&config| exact::solve(instance, config, &Inputs::default()).unwrap().report)
        .collect();
    let two = Inputs {
        threads: TWO,
        ..Inputs::default()
    };
    for config in [Config::DHBFS_WDEG_EDAC, Config::PHBFS_WDEG_EDAC] {
        reports.push(exact::solve(instance, config, &two).unwrap().report);
    }
    reports.push(
        exact::solve_portfolio(instance, &Portfolio::default(), &two)
            .unwrap()
            .report,
    );
    reports
        .iter()
        .map(|report| {
            let solution = report.outcome.solution();
            (
                report.outcome.status(),
                solution.map(|solution| solution.cost()),
                solution.map(|solution| solution.assignment().clone()),
            )
        })
        .collect()
}

/// Checks that every solver on `lex` agrees with the exact runs on `folded`,
/// an i128 instance with the same nodes whose costs are `lex`'s folded, and
/// returns the lexicographic optimum.
fn assert_agrees<const K: usize>(lex: &Instance<Lex<K>>, folded: &Instance<i128>) -> Option<Lex<K>> {
    let fold = Fold::of(lex).unwrap();
    let broad = exact_runs(folded);
    let narrow = exact_runs(lex);
    let optimum = narrow[0].1;
    for ((status, cost, _), (broad_status, broad_cost, broad_assignment)) in narrow.iter().zip(&broad) {
        assert_eq!(status, broad_status);
        assert_eq!(*cost, optimum, "every exact run finds the one optimum");
        assert_eq!(cost.map(|cost| fold.cost(cost).unwrap()), *broad_cost);
        if let Some(assignment) = broad_assignment {
            assert_eq!(Some(lex.recompute_cost(assignment).unwrap()), optimum);
        }
    }
    for (_, cost, assignment) in &narrow {
        let recomputed = assignment
            .as_ref()
            .map(|assignment| lex.recompute_cost(assignment).unwrap());
        assert_eq!(recomputed, *cost);
    }

    for config in [
        heuristic::Config::RN_LLVM,
        heuristic::Config::RN_EARLY_LLVM,
        heuristic::Config::RN_EARLY_RATIO,
    ] {
        assert_claims_hold(lex, &heuristic::solve(lex, config).outcome, optimum);
    }
    for method in [Method::Descent, Method::Tabu] {
        let config = local_search::Config { method, seed: 1 };
        assert_claims_hold(lex, &local_search::solve(lex, config, BUDGET).outcome, optimum);
    }
    let report = lns::solve(lex, lns::Config { seed: 1 }, BUDGET).report;
    assert_claims_hold(lex, &report.outcome, optimum);
    let report = fusion::solve(lex, fusion::Config { seed: 1 }, BUDGET).report;
    assert_claims_hold(lex, &report.outcome, optimum);
    optimum
}

/// Returns `instance` with `map` applied to every cost, with its labels.
fn mapped<C: Cost, D: Cost>(instance: &Instance<C>, map: impl Fn(C) -> D) -> Instance<D> {
    let costs = |costs: &[C]| costs.iter().map(|cost| map(cost.clone())).collect();
    let mut builder = Instance::builder();
    for node in instance.nodes() {
        builder.add_node(costs(instance.vector(node.original_costs()))).unwrap();
    }
    for edge in instance.edges() {
        let matrix = instance.matrix(edge.original_matrix());
        let id = builder
            .add_matrix(matrix.rows(), matrix.cols(), costs(matrix.costs()))
            .unwrap();
        builder.add_edge(edge.first(), edge.second(), id).unwrap();
    }
    builder.build().unwrap()
}

/// Negates every odd component of a finite cost, so that priorities count
/// against or for an assignment in turn.
fn negate_odd<const K: usize>(cost: Lex<K>) -> Lex<K> {
    if cost.is_infinite() {
        return cost;
    }
    let mut components = cost.to_array();
    for component in components.iter_mut().skip(1).step_by(2) {
        *component = -*component;
    }
    Lex::new(components)
}

/// Returns a lexicographic cost as a [`HeapLex`] of the same width.
fn on_heap<const K: usize>(cost: Lex<K>) -> HeapLex {
    HeapLex::new(cost.to_array().to_vec())
}

/// Returns a [`HeapLex`] cost of at most `K` components, or a widthless one,
/// as a [`Lex<K>`] padded with zeros.
fn padded<const K: usize>(cost: &HeapLex) -> Lex<K> {
    if cost.is_infinite() {
        return Lex::INFINITY;
    }
    Lex::padded(cost.components().unwrap()).unwrap()
}

fn brute_optimum<C: Cost>(instance: &Instance<C>) -> Option<C> {
    let report = brute_force::solve(instance, Limits::default()).unwrap();
    report.outcome.solution().map(|solution| solution.cost())
}

fn priority() -> impl Strategy<Value = Priority> {
    (0..=3_u64, 0..=100_u32).prop_map(|(max, percent)| Priority { max, percent })
}

/// Small layouts: two or three layers of three or four ops, at most one hub,
/// at most four options, and two to five priorities with violations.
fn layout_parameters() -> impl Strategy<Value = Layout> {
    (
        2..=3_usize,
        3..=4_usize,
        2..=4_usize,
        0..=1_usize,
        1..=6_usize,
        0..=60_u32,
        prop::collection::vec(priority(), 1..=4),
        any::<bool>(),
    )
        .prop_map(
            |(layers, block, max_options, hubs, tables, violation_percent, priorities, reversed)| Layout {
                layers,
                block,
                skip_percent: 50,
                singleton_percent: 20,
                min_options: 2,
                median_options: 2,
                max_options,
                hubs,
                hub_degree: 2,
                tables,
                violation_percent,
                priorities,
                order: if reversed {
                    PriorityOrder::Reversed
                } else {
                    PriorityOrder::Listed
                },
            },
        )
}

/// Small layouts with 9 to 12 priorities with violations, beyond the widest
/// `Lex` that the CLI ships.
fn wide_parameters() -> impl Strategy<Value = Layout> {
    (layout_parameters(), prop::collection::vec(priority(), 8..=11)).prop_map(|(parameters, priorities)| Layout {
        priorities,
        ..parameters
    })
}

/// Checks that `heap` and `lex`, the same instance in two cost types, give
/// every sequential exact configuration, and restarts, the same status,
/// optimum and nodes, and the heuristics, local search, LNS and fusion the
/// same costs.
fn assert_heap_agrees<const K: usize>(heap: &Instance<HeapLex>, lex: &Instance<Lex<K>>) {
    for config in SEQUENTIAL.into_iter().chain([Config::DFS_BAB_WDEG_EDAC_LUBY]) {
        let heap_report = exact::solve(heap, config, &Inputs::default()).unwrap().report;
        let lex_report = exact::solve(lex, config, &Inputs::default()).unwrap().report;
        assert_eq!(heap_report.statistics.nodes, lex_report.statistics.nodes, "{config:?}");
        assert_eq!(heap_report.outcome.status(), lex_report.outcome.status(), "{config:?}");
        let heap_cost = found(&heap_report.outcome).map(|cost| padded(&cost));
        assert_eq!(heap_cost, found(&lex_report.outcome), "{config:?}");
    }
    let heap_costs: Vec<_> = primal_costs(heap)
        .iter()
        .map(|cost| cost.as_ref().map(padded))
        .collect();
    assert_eq!(heap_costs, primal_costs(lex));
}

/// Returns the costs that the heuristics, local search, LNS and fusion find
/// on `instance`.
fn primal_costs<C: exact::ExactCost>(instance: &Instance<C>) -> Vec<Option<C>> {
    let mut costs: Vec<_> = [
        heuristic::Config::RN_LLVM,
        heuristic::Config::RN_EARLY_LLVM,
        heuristic::Config::RN_EARLY_RATIO,
    ]
    .into_iter()
    .map(|config| found(&heuristic::solve(instance, config).outcome))
    .collect();
    for method in [Method::Descent, Method::Tabu] {
        let config = local_search::Config { method, seed: 1 };
        costs.push(found(&local_search::solve(instance, config, BUDGET).outcome));
    }
    costs.push(found(
        &lns::solve(instance, lns::Config { seed: 1 }, BUDGET).report.outcome,
    ));
    costs.push(found(
        &fusion::solve(instance, fusion::Config { seed: 1 }, BUDGET)
            .report
            .outcome,
    ));
    costs
}

/// Returns the cost of an outcome's solution.
fn found<C: Cost, W>(outcome: &Outcome<C, Assignment, W>) -> Option<C> {
    outcome.solution().map(|solution| solution.cost())
}

/// Tiny layouts, which brute force solves at once, with at most four
/// priorities.
fn tiny_parameters() -> impl Strategy<Value = Layout> {
    layout_parameters().prop_map(|mut parameters| {
        parameters.priorities.truncate(3);
        Layout {
            layers: 2,
            block: 3,
            max_options: parameters.max_options.min(3),
            ..parameters
        }
    })
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn lex_runs_agree_with_i128_runs_of_the_full_encoding(parameters in layout_parameters(), seed: u64) {
        let priorities = layout_priorities(&parameters, seed);
        let folded = priorities.fold::<i128>(Encoding::Full).unwrap();
        let count = priorities.priority_count();
        let used = |cost: &[i64]| cost[..count].to_vec();
        let widest = assert_agrees(&priorities.lex::<8>().unwrap(), &folded).map(|cost| used(&cost.to_array()));
        let narrowest = match count {
            ..=2 => assert_agrees(&priorities.lex::<2>().unwrap(), &folded).map(|cost| used(&cost.to_array())),
            3..=4 => assert_agrees(&priorities.lex::<4>().unwrap(), &folded).map(|cost| used(&cost.to_array())),
            _ => widest.clone(),
        };
        prop_assert_eq!(widest, narrowest);
    }

    #[test]
    fn negative_priorities_agree_with_their_fold(parameters in layout_parameters(), seed: u64) {
        let instance = mapped(&layout_priorities(&parameters, seed).lex::<8>().unwrap(), negate_odd);
        assert_agrees(&instance, &lex::fold(&instance).unwrap());
    }

    #[test]
    fn negative_priorities_reach_the_brute_force_optimum(parameters in tiny_parameters(), seed: u64) {
        let instance = mapped(&layout_priorities(&parameters, seed).lex::<4>().unwrap(), negate_odd);
        let optimum = assert_agrees(&instance, &lex::fold(&instance).unwrap());
        prop_assert_eq!(optimum, brute_optimum(&instance));
    }

    /// Trailing components near 2⁴⁰ stay exact through every solver, which
    /// a trailing overflow would fail in debug builds.
    #[test]
    fn large_trailing_components_reach_the_brute_force_optimum(parameters in tiny_parameters(), seed: u64) {
        let small = mapped(&layout_priorities(&parameters, seed).lex::<4>().unwrap(), negate_odd);
        let scale = |cost: Lex<4>| {
            let [first, rest @ ..] = cost.to_array();
            if cost.is_infinite() { cost } else { Lex::new([first, rest[0] << 38, rest[1] << 36, rest[2] - (1 << 40)]) }
        };
        let instance = mapped(&small, scale);
        let optimum = brute_optimum(&instance);
        for (status, cost, _) in exact_runs(&instance) {
            prop_assert_eq!((status, cost), (Status::Optimal, optimum));
        }
        for method in [Method::Descent, Method::Tabu] {
            let config = local_search::Config { method, seed: 1 };
            assert_claims_hold(&instance, &local_search::solve(&instance, config, BUDGET).outcome, optimum);
        }
        assert_heap_agrees(&mapped(&instance, on_heap), &instance);
    }

    #[test]
    fn heap_runs_agree_with_lex_runs_of_the_same_width(parameters in wide_parameters(), seed: u64) {
        let priorities = layout_priorities(&parameters, seed);
        assert_heap_agrees(&priorities.heap_lex().unwrap(), &priorities.lex::<12>().unwrap());
    }
}

/// The builder ignores the width of an infinite cost, so the solvers must
/// too. On a triangle they compare infinite and finite costs of the tables.
#[test]
fn heap_runs_take_infinite_costs_of_another_width() {
    let cost = |first, second| Lex::new([first, second, 0]);
    let inf = Lex::<3>::INFINITY;
    let mut builder = Instance::builder();
    let nodes = [
        [cost(1, 2), inf, cost(0, 3)],
        [cost(0, 2), cost(3, 1), cost(0, 0)],
        [cost(0, 2), cost(1, 1), inf],
    ]
    .map(|costs| builder.add_node(costs.to_vec()).unwrap());
    let costs = vec![
        inf,
        cost(0, 1),
        cost(1, 0),
        cost(0, 0),
        cost(2, 2),
        inf,
        cost(0, 4),
        inf,
        cost(5, 0),
    ];
    let matrix = builder.add_matrix(3, 3, costs).unwrap();
    for (first, second) in [(0, 1), (1, 2), (0, 2)] {
        builder.add_edge(nodes[first], nodes[second], matrix).unwrap();
    }
    let instance = builder.build().unwrap();
    let heap = mapped(&instance, |cost| {
        if cost.is_infinite() {
            HeapLex::new(vec![i64::MAX, 1])
        } else {
            on_heap(cost)
        }
    });
    assert_heap_agrees(&heap, &instance);
}

fn lex_instance() -> Instance<Lex<4>> {
    campion_pbqp::formats::pbqp::read(include_bytes!("fixtures/lex.pbqp")).unwrap()
}

#[test]
fn vac_refuses_lexicographic_costs() {
    let (instance, heap) = (lex_instance(), mapped(&lex_instance(), on_heap));
    for config in [Config::DFS_BAB_WDEG_VAC_ROOT, Config::DFS_BAB_WDEG_VAC] {
        let error = exact::solve(&instance, config, &Inputs::default()).unwrap_err();
        assert_eq!(error, SolveError::VacNeedsIntegerCosts);
        let error = exact::solve(&heap, config, &Inputs::default()).unwrap_err();
        assert_eq!(error, SolveError::VacNeedsIntegerCosts);
    }
}

#[test]
fn the_lap_clique_bound_refuses_lexicographic_costs() {
    let error = exact::solve(&lex_instance(), Config::DFS_BAB_WDEG_EDAC_LAP, &Inputs::default()).unwrap_err();
    assert_eq!(error, SolveError::CliqueBoundNeedsScalarCosts);
    let heap = mapped(&lex_instance(), on_heap);
    let error = exact::solve(&heap, Config::DFS_BAB_WDEG_EDAC_LAP, &Inputs::default()).unwrap_err();
    assert_eq!(error, SolveError::CliqueBoundNeedsScalarCosts);
}

/// Every table of this instance has minimum 0, so c₀ has no width when
/// bucket elimination takes over.
#[test]
fn bucket_elimination_takes_a_widthless_constant() {
    let mut builder = Instance::builder();
    let nodes: Vec<_> = (0..4)
        .map(|_| builder.add_node(vec![HeapLex::ZERO, HeapLex::ZERO]).unwrap())
        .collect();
    let costs = [1, 0, 0, 1].map(|cost| HeapLex::new(vec![cost, cost]));
    let matrix = builder.add_matrix(2, 2, costs.to_vec()).unwrap();
    for (place, &first) in nodes.iter().enumerate() {
        for &second in &nodes[place + 1..] {
            builder.add_edge(first, second, matrix).unwrap();
        }
    }
    let instance = builder.build().unwrap();
    let solved = exact::solve(&instance, Config::DFS_BAB_WDEG_EDAC_BE, &Inputs::default()).unwrap();
    assert_eq!(found(&solved.report.outcome), Some(HeapLex::new(vec![2, 2])));
}

/// Each component spreads by 2⁴⁶, so the proof's first weight would be
/// near 2¹³⁸.
#[test]
fn proofs_refuse_a_fold_out_of_range_before_writing() {
    let wide = Lex::new([1 << 46; 4]);
    let mut builder = Instance::builder();
    builder.add_node(vec![Lex::ZERO, wide]).unwrap();
    let instance = builder.build().unwrap();
    let (mut opb, mut log) = (Vec::new(), Vec::new());
    let error = proof::solve_exact(&instance, Config::DFS_BAB, &Inputs::default(), &mut opb, &mut log).unwrap_err();
    assert!(matches!(error, ProofError::FoldRange), "{error:?}");
    let error = proof::solve_lns(&instance, lns::Config { seed: 1 }, BUDGET, &mut opb, &mut log).unwrap_err();
    assert!(matches!(error, ProofError::FoldRange), "{error:?}");
    let error = proof::solve_fusion(&instance, fusion::Config { seed: 1 }, BUDGET, &mut opb, &mut log).unwrap_err();
    assert!(matches!(error, ProofError::FoldRange), "{error:?}");
    let error = proof::write_opb(&instance, &mut opb).unwrap_err();
    assert!(matches!(error, EncodeError::FoldRange), "{error:?}");
    assert!(opb.is_empty() && log.is_empty());
}
