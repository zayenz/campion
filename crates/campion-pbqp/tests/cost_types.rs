//! i64 and i128 runs of every solver agree on instances that both hold, down
//! to the node counts of the deterministic ones, and i128 solves instances
//! whose costs i64 cannot hold.

use std::num::NonZeroUsize;

use campion_core::{Cost, Limits, Report, Status};
use campion_pbqp::exact::{self, Config, Inputs, Portfolio};
use campion_pbqp::formats::pbqp;
use campion_pbqp::generators::{Regalloc, Uniform, regalloc, uniform};
use campion_pbqp::local_search::Method;
use campion_pbqp::{Assignment, Instance, brute_force, fusion, heuristic, lns, local_search};
use campion_testkit::{assert_claims_hold, property_config};
use proptest::prelude::*;

const TWO: NonZeroUsize = NonZeroUsize::new(2).expect("2 is not zero");

/// The moves or search nodes that local search, LNS and fusion may use.
const BUDGET: Limits = Limits {
    time: None,
    nodes: Some(2_000),
};

/// The sequential exact configurations, including VAC and improving
/// substitutions, whose VACε runs on the cost type.
const SEQUENTIAL: [Config; 7] = [
    Config::DFS_BAB,
    Config::DFS_BAB_WDEG_EDAC,
    Config::HBFS_WDEG_EDAC,
    Config::DFS_BAB_WDEG_EDAC_LUBY,
    Config::DFS_BAB_WDEG_VAC_ROOT,
    Config::DFS_BAB_WDEG_VAC,
    Config::DFS_BAB_WDEG_EDAC_SUBST,
];

/// A run's result with its costs as i128, ∞ as `None`.
#[derive(Debug, PartialEq)]
struct Run {
    status: Status,
    cost: Option<i128>,
    bound: Option<i128>,
    assignment: Option<Assignment>,
    nodes: u64,
}

fn wide<C: Cost + Copy + Into<i128>>(cost: C) -> Option<i128> {
    (!cost.is_infinite()).then(|| cost.into())
}

/// Returns the run of `report` on `instance`, after checking its claims
/// against the brute-force `optimum`.
fn run<C: Cost + Copy + Into<i128>, W>(
    instance: &Instance<C>,
    report: &Report<C, Assignment, W>,
    optimum: Option<C>,
) -> Run {
    let outcome = &report.outcome;
    assert_claims_hold(instance, outcome, optimum);
    Run {
        status: outcome.status(),
        cost: outcome.solution().and_then(|solution| wide(solution.cost())),
        bound: outcome.bound().and_then(wide),
        assignment: outcome.solution().map(|solution| solution.assignment().clone()),
        nodes: report.statistics.nodes,
    }
}

fn exact_inputs(threads: NonZeroUsize) -> Inputs {
    Inputs {
        threads,
        ..Inputs::default()
    }
}

/// Runs every deterministic solver on `instance`, in a fixed order.
fn deterministic_runs<C: exact::ExactCost + Copy + Into<i128>>(instance: &Instance<C>) -> Vec<Run> {
    let brute = brute_force::solve(instance, Limits::default()).unwrap();
    let optimum = brute.outcome.solution().map(|solution| solution.cost());
    let mut runs = vec![run(instance, &brute, optimum)];
    for config in [
        heuristic::Config::RN_LLVM,
        heuristic::Config::RN_EARLY_LLVM,
        heuristic::Config::RN_EARLY_RATIO,
    ] {
        runs.push(run(instance, &heuristic::solve(instance, config), optimum));
    }
    for config in SEQUENTIAL {
        let solved = exact::solve(instance, config, &Inputs::default()).unwrap();
        runs.push(run(instance, &solved.report, optimum));
    }
    let dhbfs = exact::solve(instance, Config::DHBFS_WDEG_EDAC, &exact_inputs(TWO)).unwrap();
    runs.push(run(instance, &dhbfs.report, optimum));
    for method in [Method::Descent, Method::Tabu] {
        let config = local_search::Config { method, seed: 1 };
        runs.push(run(instance, &local_search::solve(instance, config, BUDGET), optimum));
    }
    let config = lns::Config { seed: 1 };
    runs.push(run(instance, &lns::solve(instance, config, BUDGET).report, optimum));
    let config = fusion::Config { seed: 1 };
    runs.push(run(instance, &fusion::solve(instance, config, BUDGET).report, optimum));
    runs
}

/// Runs the solvers whose threads race, PHBFS and the default portfolio at
/// two threads, and returns each status with its optimum or `None`.
fn racing_runs<C: exact::ExactCost + Copy + Into<i128>>(instance: &Instance<C>) -> Vec<(Status, Option<i128>)> {
    let optimum = brute_force::solve(instance, Limits::default())
        .unwrap()
        .outcome
        .solution()
        .map(|solution| solution.cost());
    let phbfs = exact::solve(instance, Config::PHBFS_WDEG_EDAC, &exact_inputs(TWO)).unwrap();
    let portfolio = exact::solve_portfolio(instance, &Portfolio::default(), &exact_inputs(TWO)).unwrap();
    [phbfs, portfolio]
        .iter()
        .map(|solved| {
            let run = run(instance, &solved.report, optimum);
            (run.status, run.cost)
        })
        .collect()
}

fn assert_types_agree(narrow: &Instance<i64>, broad: &Instance<i128>) {
    assert_eq!(deterministic_runs(narrow), deterministic_runs(broad));
    assert_eq!(racing_runs(narrow), racing_runs(broad));
}

fn uniform_pair(parameters: &Uniform, seed: u64) -> (Instance<i64>, Instance<i128>) {
    (
        uniform(parameters, seed, |draw| draw).unwrap(),
        uniform(parameters, seed, i128::from).unwrap(),
    )
}

fn regalloc_pair(parameters: &Regalloc, seed: u64) -> (Instance<i64>, Instance<i128>) {
    (
        regalloc(parameters, seed, |draw| draw).unwrap(),
        regalloc(parameters, seed, i128::from).unwrap(),
    )
}

fn uniform_parameters(max_magnitude: u32) -> impl Strategy<Value = Uniform> {
    (1..=6_usize, 1..=4_usize, 0..=100_u32, 0..=40_u32).prop_map(
        move |(nodes, max_options, edge_percent, forbidden_percent)| Uniform {
            nodes,
            max_options,
            edge_percent,
            forbidden_percent,
            max_magnitude,
        },
    )
}

fn regalloc_parameters() -> impl Strategy<Value = Regalloc> {
    (1..=6_usize, 1..=4_usize, 0..=100_u32).prop_map(|(nodes, registers, coalesce_percent)| Regalloc {
        nodes,
        program_points: 8,
        max_live_range: 4,
        registers,
        single_percent: 30,
        remat_percent: 20,
        coalesce_percent,
        max_cost: 40,
    })
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn i64_and_i128_agree_on_uniform_instances(parameters in uniform_parameters(40), seed: u64) {
        let (narrow, broad) = uniform_pair(&parameters, seed);
        assert_types_agree(&narrow, &broad);
    }

    #[test]
    fn i64_and_i128_agree_on_regalloc_instances(parameters in regalloc_parameters(), seed: u64) {
        let (narrow, broad) = regalloc_pair(&parameters, seed);
        assert_types_agree(&narrow, &broad);
    }
}

/// Named instances with costs up to 1000, so that no product of the ratio
/// rule or of VAC's scaling saturates either type, give the same nodes,
/// costs and assignments under both types.
#[test]
fn named_instances_search_the_same_nodes_under_both_types() {
    let file = include_bytes!("fixtures/tiny.pbqp");
    assert_types_agree(&pbqp::read(file).unwrap(), &pbqp::read(file).unwrap());
    for seed in [1, 7, 42] {
        let parameters = Uniform {
            nodes: 7,
            max_options: 4,
            edge_percent: 60,
            forbidden_percent: 15,
            max_magnitude: 1000,
        };
        let (narrow, broad) = uniform_pair(&parameters, seed);
        assert_types_agree(&narrow, &broad);
        let parameters = Regalloc {
            nodes: 7,
            program_points: 10,
            max_live_range: 5,
            registers: 3,
            single_percent: 30,
            remat_percent: 20,
            coalesce_percent: 50,
            max_cost: 1000,
        };
        let (narrow, broad) = regalloc_pair(&parameters, seed);
        assert_types_agree(&narrow, &broad);
    }
}

/// Costs around 10²⁵, far beyond i64, solve to brute force's optimum under
/// the default configuration with and without its LAP clique bound, VAC, PHBFS and the portfolio.
#[test]
fn i128_solves_costs_beyond_i64() {
    const SCALE: i128 = 10_i128.pow(24);
    let parameters = Uniform {
        nodes: 6,
        max_options: 3,
        edge_percent: 60,
        forbidden_percent: 10,
        max_magnitude: 40,
    };
    for seed in [3, 11] {
        let instance = uniform(&parameters, seed, |draw| i128::from(draw) * SCALE).unwrap();
        let brute = brute_force::solve(&instance, Limits::default()).unwrap();
        let optimum = brute.outcome.solution().map(|solution| solution.cost());
        assert!(
            optimum.is_some_and(|cost| cost.abs() > i128::from(i64::MAX)),
            "{optimum:?}"
        );
        for config in [
            Config::DFS_BAB_WDEG_EDAC_LAP,
            Config::DFS_BAB_WDEG_EDAC,
            Config::DFS_BAB_WDEG_VAC,
        ] {
            let solved = exact::solve(&instance, config, &Inputs::default()).unwrap();
            assert_eq!(solved.report.outcome.status(), Status::Optimal);
            assert_claims_hold(&instance, &solved.report.outcome, optimum);
            assert!(solved.root_bound().is_none());
        }
        for (status, cost) in racing_runs(&instance) {
            assert_eq!((status, cost), (Status::Optimal, optimum));
        }
    }
}

/// Local search keeps an i128 score exact when one node's costs sit just
/// below ∞: a move's new score fits, though the old score plus the move's
/// gain does not.
#[test]
fn local_search_scores_costs_near_i128_infinity() {
    let high = i128::MAX - 1000;
    let mut builder = Instance::<i128>::builder();
    builder.add_node(vec![high, high]).unwrap();
    let nodes: Vec<_> = (0..4).map(|_| builder.add_node(vec![1, 2]).unwrap()).collect();
    for (index, &first) in nodes.iter().enumerate() {
        for &second in &nodes[index + 1..] {
            let matrix = builder.add_matrix(2, 2, vec![1, 3, 3, 1]).unwrap();
            builder.add_edge(first, second, matrix).unwrap();
        }
    }
    let instance = builder.build().unwrap();
    let optimum = brute_force::solve(&instance, Limits::default())
        .unwrap()
        .outcome
        .solution()
        .map(|solution| solution.cost());
    for method in [Method::Descent, Method::Tabu] {
        let config = local_search::Config { method, seed: 1 };
        let report = local_search::solve(&instance, config, BUDGET);
        assert_claims_hold(&instance, &report.outcome, optimum);
    }
}
