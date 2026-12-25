//! Lexicographic runs of every solver agree with i128 runs of the folded
//! instance: the fold of the lexicographic optimum is the i128 optimum, and
//! the i128 optimum's assignment has the lexicographic optimum's cost.

use std::num::NonZeroUsize;

use campion_core::{Cost, Lex, Limits, SolutionChecker, Status};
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
/// dead-end elimination, HBFS, bucket elimination, improving substitutions
/// and decomposition during search.
const SEQUENTIAL: [Config; 9] = [
    Config::DFS_BAB,
    Config::DFS_BAB_WDEG_EDAC,
    Config::DFS_BAB_FDAC,
    Config::DFS_BAB_RII,
    Config::DFS_BAB_WDEG_EDAC_DEE,
    Config::HBFS_WDEG_EDAC,
    Config::DFS_BAB_WDEG_EDAC_BE,
    Config::DFS_BAB_WDEG_EDAC_SUBST,
    Config::DFS_BAB_WDEG_EDAC_DDS,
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
fn mapped<const K: usize>(instance: &Instance<Lex<K>>, map: impl Fn(Lex<K>) -> Lex<K>) -> Instance<Lex<K>> {
    let costs = |costs: &[Lex<K>]| costs.iter().map(|&cost| map(cost)).collect();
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

fn brute_optimum<C: Cost + Copy>(instance: &Instance<C>) -> Option<C> {
    let report = brute_force::solve(instance, Limits::default()).unwrap();
    report.outcome.solution().map(|solution| solution.cost())
}

/// Small layouts: two or three layers of three or four ops, at most one hub,
/// at most four options, and two to five priorities with violations.
fn layout_parameters() -> impl Strategy<Value = Layout> {
    let priority = (0..=3_u64, 0..=100_u32).prop_map(|(max, percent)| Priority { max, percent });
    (
        2..=3_usize,
        3..=4_usize,
        2..=4_usize,
        0..=1_usize,
        1..=6_usize,
        0..=60_u32,
        prop::collection::vec(priority, 1..=4),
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
    }
}

fn lex_instance() -> Instance<Lex<4>> {
    campion_pbqp::formats::pbqp::read(include_bytes!("fixtures/lex.pbqp")).unwrap()
}

#[test]
fn vac_refuses_lexicographic_costs() {
    let instance = lex_instance();
    for config in [Config::DFS_BAB_WDEG_VAC_ROOT, Config::DFS_BAB_WDEG_VAC] {
        let error = exact::solve(&instance, config, &Inputs::default()).unwrap_err();
        assert_eq!(error, SolveError::VacNeedsIntegerCosts);
    }
}

#[test]
fn the_lap_clique_bound_refuses_lexicographic_costs() {
    let error = exact::solve(&lex_instance(), Config::DFS_BAB_WDEG_EDAC_LAP, &Inputs::default()).unwrap_err();
    assert_eq!(error, SolveError::CliqueBoundNeedsScalarCosts);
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
