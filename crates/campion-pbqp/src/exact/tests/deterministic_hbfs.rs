//! Tests of deterministic parallel hybrid best-first search: its results
//! against brute force, its claims under limits, and the same result,
//! statistics and observed progress on every run and at every thread count.

use super::portfolios::{Seen, Watcher, check_portfolio_claims, large_instance, threads};
use super::*;

const DHBFS: Config = Config::DHBFS_WDEG_EDAC;

/// Rounds of three tasks, so that small instances run several in a round.
const THREE_TASKS: Config = Config {
    strategy: crate::exact::Strategy::DeterministicHbfs {
        tasks: NonZeroUsize::new(3).unwrap(),
    },
    ..DHBFS
};

/// Everything a solve shows but its elapsed time: its outcome, with the root
/// bound and its certificate, its node count, and what its observer received.
#[derive(Debug, PartialEq)]
struct Run<C> {
    outcome: Outcome<C, Assignment, Option<Bound<C, Certificate>>>,
    nodes: u64,
    seen: Vec<Seen<C>>,
}

/// Solves under `config` on `count` threads within `limits`, watching the
/// progress.
fn run<C: ExactCost + Copy>(instance: &Instance<C>, config: Config, count: usize, limits: Limits) -> Run<C> {
    let inputs = Inputs {
        limits,
        threads: threads(count),
        ..Inputs::default()
    };
    let mut watcher = Watcher {
        seen: Vec::new(),
        stops_at_solution: false,
    };
    let solved = solve_observed(instance, config, &inputs, &mut watcher).unwrap();
    Run {
        outcome: solved.report.outcome,
        nodes: solved.report.statistics.nodes,
        seen: watcher.seen,
    }
}

/// Checks that `config` gives the same run on 1, 2, 4 and 8 threads, and
/// again on 8, within `limits`.
fn check_identity<C: ExactCost + Copy>(
    instance: &Instance<C>,
    config: Config,
    limits: Limits,
) -> Result<(), TestCaseError> {
    let expected = run(instance, config, 1, limits);
    for count in [2, 4, 8, 8] {
        prop_assert_eq!(&run(instance, config, count, limits), &expected, "{} threads", count);
    }
    Ok(())
}

/// Solves with deterministic HBFS on `count` threads under `stop` below the
/// root and `limits`.
fn solve_deterministic<C: ExactCost + Copy>(
    instance: &Instance<C>,
    count: usize,
    stop: Stop,
    limits: Limits,
) -> Solved<C> {
    let inputs = Inputs {
        limits,
        threads: threads(count),
        ..Inputs::default()
    };
    portfolio::run(instance, &[Worker::new(DHBFS)], false, stop, &inputs, &mut Unobserved).unwrap()
}

/// Checks that deterministic HBFS proves the brute-force optimum on 1, 2
/// and 4 threads, with the root certificate of sequential HBFS: every worker
/// propagates its root under the same bound.
fn check_deterministic_optimum<C: ExactCost + Copy>(instance: &Instance<C>) -> Result<(), TestCaseError> {
    let expected = optimum(instance);
    let sequential = solve_default(instance, Config::HBFS_WDEG_EDAC);
    for count in [1, 2, 4] {
        let solved = solve_deterministic(instance, count, Stop::AtFixpoint, Limits::default());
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
    fn deterministic_optimum_matches_brute_force_i64(instance in instances(|draw| draw)) {
        check_deterministic_optimum(&instance)?;
    }

    #[test]
    fn deterministic_optimum_matches_brute_force_dyadic_f64(instance in instances(|draw| draw as f64 / 8.0)) {
        check_deterministic_optimum(&instance)?;
    }

    #[test]
    fn deterministic_limits_and_step_budgets_keep_claims_sound(
        instance in instances(|draw| draw),
        limit in 1..=16_u64,
        steps in 1..=4_u64,
    ) {
        let optimum = optimum(&instance);
        for count in [1, 4] {
            let limits = Limits { nodes: Some(limit), ..Limits::default() };
            let report = solve_deterministic(&instance, count, Stop::AtFixpoint, limits).report;
            check_portfolio_claims(&instance, &report.outcome, optimum)?;
            prop_assert!(report.statistics.nodes <= limit, "{} nodes", report.statistics.nodes);
            let outcome = solve_deterministic(&instance, count, Stop::AfterSteps(steps), Limits::default())
                .report
                .outcome;
            check_portfolio_claims(&instance, &outcome, optimum)?;
        }
    }

    #[test]
    fn deterministic_runs_agree_across_thread_counts(instance in instances(|draw| draw)) {
        let dway = Config { branching: Branching::DWay, ..THREE_TASKS };
        for config in [DHBFS, THREE_TASKS, dway] {
            let full = run(&instance, config, 1, Limits::default()).nodes;
            for limit in [None, Some(1), Some((full / 3).max(1)), Some((full / 2).max(1))] {
                let limits = Limits { nodes: limit, ..Limits::default() };
                check_identity(&instance, config, limits)?;
            }
        }
    }
}

/// A register-allocation instance that takes about 12 000 nodes to solve,
/// so many full rounds, with ties in the open list.
fn hard_instance() -> Instance<i64> {
    let parameters = Regalloc {
        nodes: 30,
        program_points: 40,
        max_live_range: 8,
        registers: 3,
        single_percent: 40,
        remat_percent: 30,
        coalesce_percent: 30,
        max_cost: 9,
    };
    regalloc(&parameters, 7, |draw| draw).unwrap()
}

/// Many full rounds agree at every thread count, also under RII, whose
/// reductions create edges.
#[test]
fn many_full_rounds_agree_across_thread_counts() {
    let instance = hard_instance();
    for config in [
        DHBFS,
        Config {
            rii: Rii::Search,
            ..DHBFS
        },
    ] {
        for limit in [1_500, 4_000] {
            let limits = Limits {
                nodes: Some(limit),
                ..Limits::default()
            };
            check_identity(&instance, config, limits).unwrap();
        }
    }
}

#[test]
fn the_node_limit_is_never_passed() {
    let instance = hard_instance();
    for limit in [1, 7, 8, 9, 1_001, 2_500] {
        let limits = Limits {
            nodes: Some(limit),
            ..Limits::default()
        };
        let report = solve_deterministic(&instance, 4, Stop::AtFixpoint, limits).report;
        assert!(matches!(report.outcome.status(), Status::Feasible | Status::Unknown));
        assert_eq!(report.statistics.nodes, limit);
    }
}

#[test]
fn zero_limits_stop_before_the_root() {
    let instance = large_instance();
    let zero_time = Limits {
        time: Some(Duration::ZERO),
        ..Limits::default()
    };
    let zero_nodes = Limits {
        nodes: Some(0),
        ..Limits::default()
    };
    for limits in [zero_time, zero_nodes] {
        for count in [1, 8] {
            let report = solve_deterministic(&instance, count, Stop::AtFixpoint, limits).report;
            // The RN seed runs before the first search node, so a solution
            // may come with no bound.
            assert!(matches!(report.outcome.status(), Status::Feasible | Status::Unknown));
            assert_eq!(report.outcome.bound(), None);
            assert_eq!(report.statistics.nodes, 0);
        }
    }
}

/// An observer that breaks at the first solution ends the search at that
/// round's barrier, and receives nothing after it, at every thread count.
/// Without a seed, the first solution comes from a round.
#[test]
fn an_observer_that_breaks_stops_after_the_same_round() {
    let instance = large_instance();
    let unseeded = Config { seed: None, ..DHBFS };
    let stopped = |count| {
        let inputs = Inputs {
            threads: threads(count),
            ..Inputs::default()
        };
        let mut watcher = Watcher {
            seen: Vec::new(),
            stops_at_solution: true,
        };
        let solved = solve_observed(&instance, unseeded, &inputs, &mut watcher).unwrap();
        (solved.report.outcome, solved.report.statistics.nodes, watcher.seen)
    };
    let (outcome, nodes, seen) = stopped(1);
    let solutions = seen.iter().filter(|seen| matches!(seen, Seen::Solution(..))).count();
    assert_eq!(solutions, 1);
    assert!(matches!(seen.last(), Some(Seen::Solution(..))));
    assert!(nodes > 0);
    assert_eq!(outcome.status(), Status::Feasible);
    for count in [2, 4, 8] {
        assert_eq!(
            stopped(count),
            (outcome.clone(), nodes, seen.clone()),
            "{count} threads"
        );
    }
}
