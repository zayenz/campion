use campion_core::{Solution, SolutionChecker};
use campion_graph::{Digraph, NodeId};
use campion_path_search::bellman_ford::{self, ShortestPathsOutcome};
use campion_path_search::single_source::Instance;
use campion_project_scheduling::generators::{MaximumLags, Network, maximum_lags, precedence_only};
use campion_project_scheduling::stn::{self, Analysis, Consistency, MinimalNetwork, Options, StnError, Violation};
use campion_project_scheduling::{ActivityId, PrecedenceId, Project, cpm};

const NETWORK: Network = Network {
    activities: 20,
    max_duration: 9,
    arc_percent: 25,
    max_lag_offset: 4,
};

const WITH_MINIMAL_NETWORK: Options = Options { minimal_network: true };

const MAXIMUM_LAGS: MaximumLags = MaximumLags {
    network: NETWORK,
    maximum_lag_percent: 15,
    max_slack: 3,
};

fn ids(indices: &[usize]) -> Vec<PrecedenceId> {
    indices.iter().map(|&index| PrecedenceId::new(index)).collect()
}

fn consistent(consistency: Consistency) -> Analysis {
    match consistency {
        Consistency::Consistent(analysis) => analysis,
        Consistency::Inconsistent { cycle } => panic!("the lags are consistent, not blocked by {cycle:?}"),
    }
}

/// Three activities: 1 starts 2 to 4 after 0, and 2 at least 3 after 1 and at
/// most 6 after 0, so 1 starts at most 3 after 0 in fact.
fn window() -> Project {
    let mut builder = Project::builder();
    let activities = [2, 1, 3].map(|duration| builder.add_activity(duration).unwrap());
    builder.add_precedence(activities[0], activities[1], 2).unwrap();
    builder.add_maximum_lag(activities[0], activities[1], 4).unwrap();
    builder.add_precedence(activities[1], activities[2], 3).unwrap();
    builder.add_maximum_lag(activities[0], activities[2], 6).unwrap();
    builder.build().unwrap()
}

#[test]
fn a_window_network_has_its_hand_computed_analysis() {
    let project = window();
    let consistency = stn::solve(&project, WITH_MINIMAL_NETWORK).unwrap();
    assert_eq!(stn::check(&project, &consistency), Ok(()));

    assert_eq!(
        consistent(consistency),
        Analysis {
            earliest_starts: vec![0, 2, 5],
            start_sum: 7,
            minimal_network: Some(MinimalNetwork {
                lags: vec![
                    Some(0),
                    Some(2),
                    Some(5),
                    Some(-3),
                    Some(0),
                    Some(3),
                    Some(-6),
                    Some(-4),
                    Some(0)
                ],
            }),
        }
    );
}

#[test]
fn a_pair_without_a_path_has_no_implied_lag() {
    let mut builder = Project::builder();
    let first = builder.add_activity(1).unwrap();
    let second = builder.add_activity(1).unwrap();
    builder.add_precedence(first, second, 1).unwrap();
    let analysis = consistent(stn::solve(&builder.build().unwrap(), WITH_MINIMAL_NETWORK).unwrap());
    let network = analysis.minimal_network.unwrap();
    assert_eq!(network.lag(first, second), Some(1));
    assert_eq!(network.lag(second, first), None);
}

#[test]
fn the_minimal_network_is_left_out_by_default() {
    let analysis = consistent(stn::solve(&window(), Options::default()).unwrap());
    assert_eq!(analysis.minimal_network, None);
    assert_eq!(analysis.earliest_starts, [0, 2, 5]);
}

#[test]
fn the_checker_rejects_a_feasible_but_later_schedule() {
    let project = window();
    let analysis = consistent(stn::solve(&project, Options::default()).unwrap());

    // Starting activity 2 one later still meets every lag, but is not earliest.
    let mut later = analysis.clone();
    later.earliest_starts[2] = 6;
    later.start_sum = 8;
    assert_eq!(project.check(&Solution::new(vec![0, 2, 6], 9).unwrap()), Ok(()));
    assert_eq!(
        stn::check(&project, &Consistency::Consistent(later)),
        Err(Violation::StartNotTight {
            activity: ActivityId::new(2)
        })
    );

    let mut early = analysis.clone();
    early.earliest_starts[2] = 4;
    early.start_sum = 6;
    assert_eq!(
        stn::check(&project, &Consistency::Consistent(early)),
        Err(Violation::LagBroken {
            precedence: PrecedenceId::new(2)
        })
    );

    let mut wrong_sum = analysis;
    wrong_sum.start_sum = 8;
    assert_eq!(
        stn::check(&project, &Consistency::Consistent(wrong_sum)),
        Err(Violation::WrongStartSum { start_sum: 7 })
    );
}

#[test]
fn the_checker_rejects_a_tampered_minimal_network() {
    let project = window();
    let analysis = consistent(stn::solve(&project, WITH_MINIMAL_NETWORK).unwrap());
    let with_lag = |entry: usize, lag: Option<i64>| {
        let mut tampered = analysis.clone();
        tampered.minimal_network.as_mut().unwrap().lags[entry] = lag;
        stn::check(&project, &Consistency::Consistent(tampered))
    };

    // From activity 0 to activity 2, 6 is feasible but not a path's length.
    assert_eq!(
        with_lag(2, Some(6)),
        Err(Violation::MinimalLagNotTight {
            from: ActivityId::new(0),
            to: ActivityId::new(2)
        })
    );
    assert_eq!(
        with_lag(2, Some(4)),
        Err(Violation::MinimalLagBroken {
            from: ActivityId::new(0),
            precedence: PrecedenceId::new(2)
        })
    );
    assert_eq!(
        with_lag(2, None),
        Err(Violation::MinimalLagBroken {
            from: ActivityId::new(0),
            precedence: PrecedenceId::new(2)
        })
    );
    assert_eq!(
        with_lag(4, Some(1)),
        Err(Violation::SelfLagNotZero {
            activity: ActivityId::new(1)
        })
    );
}

#[test]
fn starts_agree_with_cpm_on_precedence_only_projects() {
    for seed in 0..40 {
        let project = precedence_only(&NETWORK, seed).unwrap();
        let consistency = stn::solve(&project, Options::default()).unwrap();
        assert_eq!(stn::check(&project, &consistency), Ok(()), "seed {seed}");
        let starts = consistent(consistency).earliest_starts;
        assert_eq!(starts, cpm::solve(&project).unwrap().earliest_starts, "seed {seed}");
    }
}

#[test]
fn contradictory_lags_give_a_checked_positive_cycle() {
    let mut builder = Project::builder();
    let first = builder.add_activity(1).unwrap();
    let second = builder.add_activity(1).unwrap();
    builder.add_precedence(first, second, 3).unwrap();
    builder.add_maximum_lag(first, second, 2).unwrap();
    let project = builder.build().unwrap();

    let consistency = stn::solve(&project, WITH_MINIMAL_NETWORK).unwrap();
    assert_eq!(stn::check(&project, &consistency), Ok(()));
    let Consistency::Inconsistent { cycle } = consistency else {
        panic!("the lags contradict each other");
    };
    let mut sorted = cycle;
    sorted.sort();
    assert_eq!(sorted, ids(&[0, 1]));
}

#[test]
fn a_positive_cycle_in_a_disconnected_component_is_found() {
    // Activities 0 to 2 form a consistent chain, and activities 3 and 4,
    // joined to nothing else, contradict each other.
    let mut builder = Project::builder();
    let activities = [1, 2, 3, 1, 1].map(|duration| builder.add_activity(duration).unwrap());
    builder.add_precedence(activities[0], activities[1], 1).unwrap();
    builder.add_precedence(activities[1], activities[2], 2).unwrap();
    builder.add_precedence(activities[3], activities[4], 5).unwrap();
    builder.add_maximum_lag(activities[3], activities[4], 4).unwrap();
    let project = builder.build().unwrap();

    let consistency = stn::solve(&project, Options::default()).unwrap();
    assert_eq!(stn::check(&project, &consistency), Ok(()));
    let Consistency::Inconsistent { cycle } = consistency else {
        panic!("activities 3 and 4 contradict each other");
    };
    let mut sorted = cycle;
    sorted.sort();
    assert_eq!(sorted, ids(&[2, 3]));
}

#[test]
fn the_checker_rejects_tampered_cycles() {
    let project = window();
    let check_cycle = |cycle: &[usize]| stn::check(&project, &Consistency::Inconsistent { cycle: ids(cycle) });

    // Precedences 0 and 1 close a cycle of total 2 - 4.
    assert_eq!(check_cycle(&[0, 1]), Err(Violation::CycleNotPositive { total: -2 }));
    assert_eq!(check_cycle(&[0, 2]), Err(Violation::CycleNotClosed));
    assert_eq!(check_cycle(&[0, 3]), Err(Violation::CycleBroken { position: 1 }));
    assert_eq!(check_cycle(&[0, 9]), Err(Violation::CycleBroken { position: 1 }));
    assert_eq!(check_cycle(&[]), Err(Violation::CycleBroken { position: 0 }));

    // The window is consistent, so its earliest starts refute any claimed cycle.
    let analysis = consistent(stn::solve(&project, Options::default()).unwrap());
    assert_eq!(stn::check(&project, &Consistency::Consistent(analysis)), Ok(()));
}

#[test]
fn generated_maximum_lags_are_consistent_and_checked() {
    for seed in 0..40 {
        let project = maximum_lags(&MAXIMUM_LAGS, seed).unwrap();
        let consistency = stn::solve(&project, WITH_MINIMAL_NETWORK).unwrap();
        assert_eq!(stn::check(&project, &consistency), Ok(()), "seed {seed}");
        assert!(matches!(consistency, Consistency::Consistent(_)), "seed {seed}");
    }
}

#[test]
fn the_minimal_network_agrees_with_bellman_ford_from_every_activity() {
    for seed in 0..20 {
        let project = maximum_lags(&MAXIMUM_LAGS, seed).unwrap();
        let network = consistent(stn::solve(&project, WITH_MINIMAL_NETWORK).unwrap())
            .minimal_network
            .unwrap();
        for from in (0..project.activity_count()).map(ActivityId::new) {
            let row: Vec<Option<i64>> = (0..project.activity_count())
                .map(|to| network.lag(from, ActivityId::new(to)))
                .collect();
            assert_eq!(row, bellman_ford_lags(&project, from), "seed {seed}, from {from:?}");
        }
    }
}

/// Finds the longest lag paths from `from` as negated shortest distances over
/// the negated lags.
fn bellman_ford_lags(project: &Project, from: ActivityId) -> Vec<Option<i64>> {
    let (sources, targets): (Vec<u32>, Vec<u32>) = project
        .precedences()
        .iter()
        .map(|precedence| (precedence.from.index() as u32, precedence.to.index() as u32))
        .unzip();
    let weights: Vec<i64> = project.precedences().iter().map(|precedence| -precedence.lag).collect();
    let graph = Digraph::from_edges(project.activity_count() as u32, &sources, &targets).unwrap();
    let instance = Instance::directed(&graph, &weights, NodeId::new(from.index() as u32)).unwrap();
    let ShortestPathsOutcome::Optimal(paths) = bellman_ford::shortest_paths(&instance).unwrap() else {
        panic!("the network is consistent");
    };
    paths
        .distances
        .iter()
        .map(|&distance| (distance != i64::MAX).then_some(-distance))
        .collect()
}

#[test]
fn a_deadline_below_the_earliest_duration_is_an_error() {
    let mut builder = Project::builder();
    let first = builder.add_activity(2).unwrap();
    let second = builder.add_activity(3).unwrap();
    builder.add_precedence(first, second, 2).unwrap();
    builder.set_deadline(4).unwrap();
    assert_eq!(
        stn::solve(&builder.build().unwrap(), Options::default()),
        Err(StnError::DeadlineBelowDuration {
            deadline: 4,
            duration: 5
        })
    );
}

#[test]
fn lags_beyond_the_search_range_are_an_error() {
    let mut builder = Project::builder();
    let first = builder.add_activity(0).unwrap();
    let second = builder.add_activity(0).unwrap();
    builder.add_precedence(first, second, 1 << 61).unwrap();
    assert_eq!(
        stn::solve(&builder.build().unwrap(), Options::default()),
        Err(StnError::TimeRange)
    );
}

#[test]
fn a_project_without_activities_is_consistent() {
    let project = Project::builder().build().unwrap();
    let consistency = stn::solve(&project, WITH_MINIMAL_NETWORK).unwrap();
    assert_eq!(stn::check(&project, &consistency), Ok(()));
    assert_eq!(
        consistent(consistency),
        Analysis {
            earliest_starts: vec![],
            start_sum: 0,
            minimal_network: Some(MinimalNetwork { lags: vec![] }),
        }
    );
}
