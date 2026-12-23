//! Tests of the discrepancy limit: the branches it lets the search explore
//! and cut, the claims of a search that cut a branch, the unlimited result
//! under a large enough limit, and the strategies that refuse it.

use super::portfolios::threads;
use super::*;

/// Configurations that take a discrepancy limit: both branching modes,
/// seeded and unseeded, with dom/wdeg and EDAC, with RII and with Luby
/// restarts.
const LIMITED: [Config; 8] = [
    UNSEEDED[0],
    UNSEEDED[1],
    Config::DFS_BAB,
    CONFIGS[9],
    Config::DFS_BAB_WDEG_EDAC,
    Config::DFS_BAB_WDEG_EDAC_RII,
    LUBY[1],
    LUBY[2],
];

fn limited(limit: u64) -> Inputs {
    Inputs {
        discrepancy_limit: Some(limit),
        ..Inputs::default()
    }
}

/// Returns a limit that no path can pass: each node takes at most its
/// domain size less one discrepancies, by d-way branching once or by that
/// many removals.
fn never_cutting(instance: &Instance<i64>) -> u64 {
    (0..instance.node_count())
        .map(|node| instance.domain_size(NodeId::new(node)) as u64 - 1)
        .sum()
}

/// An open search node as the events show it.
struct Opened<'e> {
    path: &'e [Decision],
    /// The discrepancies of the path to the node.
    discrepancies: u64,
    /// How many of its branches the search explored, pruned or cut.
    taken: u64,
}

/// Checks, from the events of a solve under `branching` and `limit`, that
/// every explored branch is within the limit and every cut one beyond it.
/// A branch adds its position in its node's value order under d-way
/// branching, the order in which the search takes them, and 1 for a removal
/// under binary branching. Returns whether the search's last run cut a
/// branch: each Luby run covers the whole tree, so a later run that cuts
/// none proves its result.
fn check_discrepancies(
    events: &[RecordedSearch<i64>],
    branching: Branching,
    limit: u64,
) -> Result<bool, TestCaseError> {
    let mut stack: Vec<Opened<'_>> = Vec::new();
    // The discrepancies of the path to the node that propagates.
    let mut current = 0;
    let mut has_cut = false;
    for event in events {
        let (path, decision) = match event {
            RecordedSearch::Open { path, .. } => {
                stack.push(Opened {
                    path,
                    discrepancies: current,
                    taken: 0,
                });
                continue;
            }
            RecordedSearch::Close { path, .. } => {
                prop_assert_eq!(stack.pop().map(|opened| opened.path), Some(path.as_slice()));
                continue;
            }
            RecordedSearch::Restart => {
                stack.clear();
                current = 0;
                has_cut = false;
                continue;
            }
            RecordedSearch::Branch { path, decision, .. }
            | RecordedSearch::Prune { path, decision, .. }
            | RecordedSearch::Cut { path, decision, .. } => (path, *decision),
            _ => continue,
        };
        let top = stack.last_mut().expect("a branch leaves an open node");
        prop_assert_eq!(top.path, path.as_slice());
        let position = match (branching, decision) {
            (Branching::DWay, _) => top.taken,
            (Branching::Binary, Decision::Assign { .. }) => 0,
            (Branching::Binary, Decision::Remove { .. }) => 1,
        };
        top.taken += 1;
        let discrepancies = top.discrepancies + position;
        match event {
            RecordedSearch::Branch { .. } => {
                prop_assert!(discrepancies <= limit, "{event:?} has {discrepancies} discrepancies");
                current = discrepancies;
            }
            RecordedSearch::Cut { .. } => {
                prop_assert!(discrepancies > limit, "{event:?} has {discrepancies} discrepancies");
                has_cut = true;
            }
            _ => {}
        }
    }
    Ok(has_cut)
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn a_discrepancy_limit_cuts_the_paths_beyond_it_and_claims_only_what_it_covered(
        instance in instances(|draw| draw),
    ) {
        let optimum = optimum(&instance);
        for config in LIMITED {
            for limit in [0, 1, 2] {
                let (solved, events) = solve_recorded(&instance, config, Stop::AtFixpoint, &limited(limit));
                let report = &solved.report;
                let has_cut = check_discrepancies(&events, config.branching, limit)?;
                check_frames(&events)?;
                prop_assert_eq!(nodes_below_root(&events) as u64, report.statistics.nodes - 1);
                check_partial_claims(&instance, &report.outcome, optimum)?;
                if has_cut {
                    prop_assert!(matches!(report.outcome.status(), Status::Feasible | Status::Unknown));
                    prop_assert!(report.outcome.bound().is_some());
                }
            }
        }
    }

    #[test]
    fn a_limit_that_never_cuts_proves_the_unlimited_result(instance in instances(|draw| draw)) {
        let inputs = limited(never_cutting(&instance));
        for config in LIMITED {
            let unlimited = solve_default(&instance, config);
            let solved = solve(&instance, config, &inputs).unwrap();
            if unlimited.components.is_some_and(|components| components.count > 1) {
                // Only the unlimited search splits its root, so it may visit
                // other nodes and end with another optimal assignment.
                prop_assert_eq!(solved.report.outcome.status(), unlimited.report.outcome.status());
                prop_assert_eq!(solved.report.outcome.bound(), unlimited.report.outcome.bound());
            } else {
                prop_assert_eq!(&solved.report.outcome, &unlimited.report.outcome);
                prop_assert_eq!(solved.report.statistics.nodes, unlimited.report.statistics.nodes);
            }
        }
    }
}

#[test]
fn a_limit_of_zero_follows_the_value_order_only() {
    for instance in [soft_k4(), three_colouring_k4()] {
        for config in LIMITED {
            let (_, events) = solve_recorded(&instance, config, Stop::AtFixpoint, &limited(0));
            check_discrepancies(&events, config.branching, 0).unwrap();
            let removes = events.iter().any(|event| {
                matches!(
                    event,
                    RecordedSearch::Branch {
                        decision: Decision::Remove { .. },
                        ..
                    }
                )
            });
            assert!(!removes, "{config:?} removed an option");
        }
    }
}

#[test]
fn a_cut_search_claims_neither_infeasibility_nor_optimality() {
    let unseeded = Config {
        seed: None,
        ..Config::DFS_BAB
    };
    for config in [unseeded, d_way(unseeded)] {
        let outcome = solve(&three_colouring_k4(), config, &limited(0))
            .unwrap()
            .report
            .outcome;
        assert!(matches!(outcome, Outcome::Unknown { bound: Some(_) }), "{outcome:?}");

        let instance = soft_k4();
        let outcome = solve(&instance, config, &limited(0)).unwrap().report.outcome;
        assert!(matches!(outcome, Outcome::Feasible { .. }), "{outcome:?}");
        check_partial_claims(&instance, &outcome, optimum(&instance)).unwrap();
    }
}

#[test]
fn frontier_strategies_refuse_a_discrepancy_limit() {
    let instance = soft_k4();
    for config in [Config::HBFS_WDEG_EDAC, Config::PHBFS_WDEG_EDAC, Config::DHBFS_WDEG_EDAC] {
        assert_eq!(
            solve(&instance, config, &limited(1)).err(),
            Some(SolveError::UnsupportedDiscrepancyLimit(config.strategy))
        );
    }

    let mixed: Portfolio = "pbqp.dfs_bab_wdeg_edac, pbqp.hbfs_wdeg_edac(threads=2)"
        .parse()
        .unwrap();
    let inputs = Inputs {
        threads: threads(2),
        ..limited(1)
    };
    assert_eq!(
        solve_portfolio(&instance, &mixed, &inputs).err(),
        Some(SolveError::UnsupportedDiscrepancyLimit(super::super::Strategy::Hbfs))
    );
    // On one thread the portfolio selects only its DFS worker.
    assert!(solve_portfolio(&instance, &mixed, &limited(1)).is_ok());
}

#[test]
fn a_portfolio_applies_the_limit_to_each_worker() {
    let instance = soft_k4();
    let portfolio: Portfolio = "pbqp.dfs_bab_wdeg_edac(seed=none), pbqp.dfs_bab_wdeg_edac_luby(seed=none,threads=2)"
        .parse()
        .unwrap();
    let inputs = Inputs {
        threads: threads(2),
        ..limited(0)
    };
    let outcome = solve_portfolio(&instance, &portfolio, &inputs).unwrap().report.outcome;
    assert!(
        matches!(outcome.status(), Status::Feasible | Status::Unknown),
        "{outcome:?}"
    );
    check_partial_claims(&instance, &outcome, optimum(&instance)).unwrap();
}

const fn d_way(config: Config) -> Config {
    Config {
        branching: Branching::DWay,
        ..config
    }
}
