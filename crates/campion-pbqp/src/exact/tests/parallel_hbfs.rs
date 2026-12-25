//! Tests of parallel hybrid best-first search: its results against brute
//! force at several thread counts, one thread against sequential HBFS, many
//! short runs, the summed node limit and the merged observer.

use super::portfolios::{Seen, Watcher, check_portfolio_claims, large_instance, threads};
use super::*;
use crate::generators::{Uniform, uniform};

const PHBFS: Config = Config::PHBFS_WDEG_EDAC;

/// Solves with parallel HBFS on `count` threads under `stop` below the root
/// and `limits`.
fn solve_parallel<C: ExactCost + Copy>(instance: &Instance<C>, count: usize, stop: Stop, limits: Limits) -> Solved<C> {
    let inputs = Inputs {
        limits,
        threads: threads(count),
        ..Inputs::default()
    };
    portfolio::run(instance, &[Worker::new(PHBFS)], false, stop, &inputs, &mut Unobserved).unwrap()
}

/// Checks that parallel HBFS proves the brute-force optimum on 1, 2 and 4
/// threads, with the root certificate of sequential HBFS: every worker
/// propagates its root under the same bound.
fn check_parallel_optimum<C: ExactCost + Copy>(instance: &Instance<C>) -> Result<(), TestCaseError> {
    let expected = optimum(instance);
    let sequential = solve_default(instance, Config::HBFS_WDEG_EDAC);
    for count in [1, 2, 4] {
        let solved = solve_parallel(instance, count, Stop::AtFixpoint, Limits::default());
        prop_assert_eq!(
            proven_optimum(instance, &solved.report.outcome),
            expected,
            "{} threads",
            count
        );
        prop_assert_eq!(solved.root_bound(), sequential.root_bound(), "{} threads", count);
    }
    Ok(())
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn parallel_optimum_matches_brute_force_i64(instance in instances(|draw| draw)) {
        check_parallel_optimum(&instance)?;
    }

    #[test]
    fn parallel_optimum_matches_brute_force_dyadic_f64(instance in instances(|draw| draw as f64 / 8.0)) {
        check_parallel_optimum(&instance)?;
    }

    #[test]
    fn parallel_limits_and_step_budgets_keep_claims_sound(
        instance in instances(|draw| draw),
        limit in 1..=16_u64,
        steps in 1..=4_u64,
    ) {
        let optimum = optimum(&instance);
        for count in [1, 2, 4] {
            let limits = Limits { nodes: Some(limit), ..Limits::default() };
            let outcome = solve_parallel(&instance, count, Stop::AtFixpoint, limits).report.outcome;
            check_portfolio_claims(&instance, &outcome, optimum)?;
            let outcome = solve_parallel(&instance, count, Stop::AfterSteps(steps), Limits::default()).report.outcome;
            check_portfolio_claims(&instance, &outcome, optimum)?;
        }
    }

    #[test]
    fn one_thread_repeats_sequential_hbfs(instance in instances(|draw| draw)) {
        let full = solve_default(&instance, Config::HBFS_WDEG_EDAC).report.statistics.nodes;
        for limit in [None, Some(1), Some((full / 2).max(1))] {
            let inputs = Inputs {
                limits: Limits { nodes: limit, ..Limits::default() },
                ..Inputs::default()
            };
            let mut alone = Watcher::default();
            let expected = solve_observed(&instance, Config::HBFS_WDEG_EDAC, &inputs, &mut alone).unwrap();
            let mut parallel = Watcher::default();
            let solved = solve_observed(&instance, PHBFS, &inputs, &mut parallel).unwrap();
            // The bounds are sampled at other points, so only the claims and
            // the search are compared.
            prop_assert_eq!(solved.report.outcome.status(), expected.report.outcome.status());
            prop_assert_eq!(solved.report.outcome.solution(), expected.report.outcome.solution());
            prop_assert_eq!(solved.report.statistics.nodes, expected.report.statistics.nodes);
            prop_assert_eq!(solved.root_bound(), expected.root_bound());
            prop_assert_eq!(parallel.costs(), alone.costs());
        }
    }

    #[test]
    fn parallel_workers_report_falling_costs_and_rising_bounds(instance in instances(|draw| draw)) {
        let optimum = optimum(&instance);
        let inputs = Inputs { threads: threads(4), ..Inputs::default() };
        let mut watcher = Watcher::default();
        let solved = solve_observed(&instance, PHBFS, &inputs, &mut watcher).unwrap();
        prop_assert_eq!(proven_optimum(&instance, &solved.report.outcome), optimum);
        let costs = watcher.costs();
        prop_assert!(costs.windows(2).all(|pair| pair[1] < pair[0]), "{costs:?}");
        let final_cost = solved.report.outcome.solution().map(|solution| solution.cost());
        prop_assert_eq!(costs.last().copied().copied(), final_cost);
        let bounds = watcher.bounds();
        prop_assert!(bounds.windows(2).all(|pair| pair[0] < pair[1]), "{bounds:?}");
        if let Some(optimum) = optimum {
            prop_assert!(bounds.iter().all(|&&bound| bound <= optimum), "{bounds:?} above {optimum}");
            prop_assert_eq!(bounds.last().copied().copied(), Some(optimum));
        }
        for seen in &watcher.seen {
            if let Seen::Solution(cost, assignment) = seen {
                prop_assert_eq!(instance.recompute_cost(assignment), Ok(*cost));
            }
        }
    }
}

/// Many short runs on two to eight threads, under node limits and step
/// budgets, none of which may claim a wrong optimum, infeasibility or bound.
#[test]
fn many_short_parallel_runs_claim_nothing_false() {
    let shapes = [
        Uniform {
            nodes: 6,
            max_options: 3,
            edge_percent: 60,
            forbidden_percent: 20,
            max_magnitude: 9,
        },
        Uniform {
            nodes: 7,
            max_options: 3,
            edge_percent: 40,
            forbidden_percent: 40,
            max_magnitude: 5,
        },
    ];
    let mut runs = 0;
    for seed in 0..8 {
        for shape in &shapes {
            let instance = uniform(shape, seed, |draw| draw).unwrap();
            let optimum = optimum(&instance);
            for count in [2, 4, 8] {
                for limit in [None, Some(1), Some(4), Some(16), Some(64)] {
                    for stop in [Stop::AtFixpoint, Stop::AfterSteps(2)] {
                        let limits = Limits {
                            nodes: limit,
                            ..Limits::default()
                        };
                        let outcome = solve_parallel(&instance, count, stop, limits).report.outcome;
                        check_portfolio_claims(&instance, &outcome, optimum).unwrap();
                        runs += 1;
                    }
                }
            }
        }
    }
    assert_eq!(runs, 480);
}

#[test]
fn the_node_limit_holds_for_all_parallel_workers_together() {
    let instance = large_instance();
    let limit = 8;
    let limits = Limits {
        nodes: Some(limit),
        ..Limits::default()
    };
    let report = solve_parallel(&instance, 4, Stop::AtFixpoint, limits).report;
    assert!(matches!(report.outcome.status(), Status::Feasible | Status::Unknown));
    let nodes = report.statistics.nodes;
    assert!((limit..=limit + 3).contains(&nodes), "{nodes} nodes");
}

#[test]
fn a_zero_time_limit_stops_every_parallel_worker_before_its_root() {
    let instance = large_instance();
    for count in [1, 2, 4, 8] {
        let limits = Limits {
            time: Some(Duration::ZERO),
            ..Limits::default()
        };
        let report = solve_parallel(&instance, count, Stop::AtFixpoint, limits).report;
        // The RN seed runs before the first search node, so a solution may
        // come with no bound.
        assert!(matches!(report.outcome.status(), Status::Feasible | Status::Unknown));
        assert_eq!(report.outcome.bound(), None);
        assert_eq!(report.statistics.nodes, 0);
    }
}

#[test]
fn an_observer_that_breaks_stops_every_parallel_worker() {
    let instance = large_instance();
    let inputs = Inputs {
        threads: threads(4),
        ..Inputs::default()
    };
    let mut watcher = Watcher {
        seen: Vec::new(),
        stops_at_solution: true,
    };
    let solved = solve_observed(&instance, PHBFS, &inputs, &mut watcher).unwrap();
    let costs = watcher.costs();
    assert_eq!(costs.len(), 1);
    let solution = solved.report.outcome.solution().unwrap();
    assert!(solution.cost() <= *costs[0]);
    assert!(matches!(
        solved.report.outcome.status(),
        Status::Feasible | Status::Optimal
    ));
    if let Some(bound) = solved.report.outcome.bound() {
        assert!(bound <= solution.cost());
    }
}
