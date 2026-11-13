use campion_graph::{Digraph, NodeId};
use campion_path_search::bellman_ford::{self, ShortestPathsOutcome};
use campion_path_search::single_source::Instance;
use campion_project_scheduling::cpm::{self, Analysis, CpmError, CriticalPath, Violation};
use campion_project_scheduling::formats::project;
use campion_project_scheduling::generators::{Network, precedence_only};
use campion_project_scheduling::{ActivityId, PrecedenceId, Project};
use campion_testkit::{property_config, shuffled};
use proptest::prelude::*;

const TEXTBOOK: &str = include_str!("fixtures/textbook.project");

const NETWORK: Network = Network {
    activities: 20,
    max_duration: 9,
    arc_percent: 25,
    max_lag_offset: 4,
};

/// Six activities with finish-to-start precedences:
///
/// | Activity | Duration | After |
/// |---|---|---|
/// | 0 | 3 | |
/// | 1 | 2 | |
/// | 2 | 4 | 0 |
/// | 3 | 3 | 0, 1 |
/// | 4 | 2 | 2, 3 |
/// | 5 | 1 | 3 |
fn textbook(deadline: &str) -> Project {
    let text = TEXTBOOK.replace("deadline none", &format!("deadline {deadline}"));
    project::read(text.as_bytes()).unwrap()
}

fn ids(indices: &[usize]) -> Vec<PrecedenceId> {
    indices.iter().map(|&index| PrecedenceId::new(index)).collect()
}

#[test]
fn the_textbook_project_has_its_hand_computed_analysis() {
    let project = textbook("none");
    let analysis = cpm::solve(&project).unwrap();

    assert_eq!(
        analysis,
        Analysis {
            duration: 9,
            earliest_starts: vec![0, 0, 3, 3, 7, 6],
            latest_starts: vec![0, 2, 3, 4, 7, 8],
            slacks: vec![0, 2, 0, 1, 0, 2],
            critical_path: Some(CriticalPath {
                first: ActivityId::new(0),
                precedences: ids(&[0, 3]),
            }),
        }
    );
    assert_eq!(cpm::check(&project, &analysis), Ok(()));
}

#[test]
fn a_deadline_sets_the_latest_starts() {
    let project = textbook("12");
    let analysis = cpm::solve(&project).unwrap();

    assert_eq!(analysis.duration, 9);
    assert_eq!(analysis.earliest_starts, [0, 0, 3, 3, 7, 6]);
    assert_eq!(analysis.latest_starts, [3, 5, 6, 7, 10, 11]);
    assert_eq!(analysis.slacks, [3, 5, 3, 4, 3, 5]);
    assert_eq!(cpm::check(&project, &analysis), Ok(()));
}

#[test]
fn a_deadline_below_the_duration_is_an_error() {
    assert_eq!(
        cpm::solve(&textbook("8")),
        Err(CpmError::DeadlineBelowDuration {
            deadline: 8,
            duration: 9
        })
    );
}

#[test]
fn a_single_activity_is_its_own_critical_path() {
    let mut builder = Project::builder();
    let only = builder.add_activity(5).unwrap();
    let project = builder.build().unwrap();
    let analysis = cpm::solve(&project).unwrap();

    assert_eq!(analysis.duration, 5);
    assert_eq!(
        analysis.critical_path,
        Some(CriticalPath {
            first: only,
            precedences: vec![],
        })
    );
    assert_eq!(cpm::check(&project, &analysis), Ok(()));
}

#[test]
fn a_project_without_activities_has_duration_zero() {
    let project = Project::builder().build().unwrap();
    let analysis = cpm::solve(&project).unwrap();

    assert_eq!(analysis.duration, 0);
    assert_eq!(analysis.critical_path, None);
    assert_eq!(cpm::check(&project, &analysis), Ok(()));
}

#[test]
fn negative_lags_in_an_acyclic_network_are_accepted() {
    // Activity 2 may start 3 before activity 1 does, which still delays it.
    let mut builder = Project::builder();
    let activities = [2, 2, 6].map(|duration| builder.add_activity(duration).unwrap());
    builder.add_precedence(activities[0], activities[1], 5).unwrap();
    builder.add_precedence(activities[1], activities[2], -3).unwrap();
    let project = builder.build().unwrap();
    let analysis = cpm::solve(&project).unwrap();

    assert_eq!(analysis.earliest_starts, [0, 5, 2]);
    assert_eq!(analysis.duration, 8);
    assert_eq!(
        analysis.critical_path,
        Some(CriticalPath {
            first: activities[0],
            precedences: ids(&[0, 1]),
        })
    );
    assert_eq!(cpm::check(&project, &analysis), Ok(()));
}

#[test]
fn a_cyclic_network_is_an_error_that_points_to_stn() {
    let mut builder = Project::builder();
    let first = builder.add_activity(1).unwrap();
    let second = builder.add_activity(1).unwrap();
    builder.add_precedence(first, second, 2).unwrap();
    builder.add_maximum_lag(first, second, 4).unwrap();
    let error = cpm::solve(&builder.build().unwrap()).unwrap_err();

    let CpmError::Cyclic { precedences } = &error else {
        panic!("the lags form a cycle, not {error}");
    };
    let mut sorted = precedences.clone();
    sorted.sort();
    assert_eq!(sorted, ids(&[0, 1]));
    assert!(error.to_string().contains("stn"), "{error}");
}

#[test]
fn durations_beyond_the_search_range_are_an_error() {
    // The builder accepts the duration, but the search needs four times its
    // room for two nodes.
    let mut builder = Project::builder();
    builder.add_activity(1 << 62).unwrap();
    assert_eq!(cpm::solve(&builder.build().unwrap()), Err(CpmError::TimeRange));
}

#[test]
fn the_duration_agrees_with_bellman_ford() {
    for seed in 0..40 {
        let project = precedence_only(&NETWORK, seed).unwrap();
        let analysis = cpm::solve(&project).unwrap();
        assert_eq!(analysis.duration, bellman_ford_duration(&project), "seed {seed}");
        assert_eq!(cpm::check(&project, &analysis), Ok(()), "seed {seed}");
    }
}

/// Finds the duration as the negated shortest distance to a sink, over the
/// negated lags, from a source joined to every activity.
fn bellman_ford_duration(project: &Project) -> i64 {
    let activities = project.activity_count() as u32;
    let (source, sink) = (activities, activities + 1);
    let mut sources = Vec::new();
    let mut targets = Vec::new();
    let mut weights = Vec::new();
    for precedence in project.precedences() {
        sources.push(precedence.from.index() as u32);
        targets.push(precedence.to.index() as u32);
        weights.push(-precedence.lag);
    }
    for activity in 0..activities {
        sources.extend([source, activity]);
        targets.extend([activity, sink]);
        weights.extend([0, -project.duration(ActivityId::new(activity as usize))]);
    }
    let graph = Digraph::from_edges(activities + 2, &sources, &targets).unwrap();
    let instance = Instance::directed(&graph, &weights, NodeId::new(source)).unwrap();
    let ShortestPathsOutcome::Optimal(paths) = bellman_ford::shortest_paths(&instance).unwrap() else {
        panic!("the network has no cycle");
    };
    -paths.distances[sink as usize]
}

#[test]
fn the_checker_rejects_tampered_starts() {
    let project = textbook("none");
    let analysis = cpm::solve(&project).unwrap();

    let mut late = analysis.clone();
    late.earliest_starts[1] = 1;
    late.slacks[1] = 1;
    assert_eq!(
        cpm::check(&project, &late),
        Err(Violation::EarlyStartNotTight {
            activity: ActivityId::new(1)
        })
    );

    let mut early = analysis.clone();
    early.earliest_starts[2] = 2;
    assert_eq!(
        cpm::check(&project, &early),
        Err(Violation::EarlyLagBroken {
            precedence: PrecedenceId::new(0)
        })
    );

    let mut too_early = analysis.clone();
    too_early.latest_starts[5] = 7;
    too_early.slacks[5] = 1;
    assert_eq!(
        cpm::check(&project, &too_early),
        Err(Violation::LateStartNotTight {
            activity: ActivityId::new(5)
        })
    );

    let mut too_late = analysis;
    too_late.latest_starts[3] = 5;
    assert_eq!(
        cpm::check(&project, &too_late),
        Err(Violation::LateLagBroken {
            precedence: PrecedenceId::new(4)
        })
    );
}

#[test]
fn the_checker_rejects_tampered_slacks() {
    let project = textbook("none");
    let mut analysis = cpm::solve(&project).unwrap();
    analysis.slacks[1] = 1;

    assert_eq!(
        cpm::check(&project, &analysis),
        Err(Violation::WrongSlack {
            activity: ActivityId::new(1)
        })
    );
}

#[test]
fn the_checker_rejects_tampered_chains() {
    let project = textbook("none");
    let analysis = cpm::solve(&project).unwrap();
    let with_chain = |first: usize, precedences: &[usize]| Analysis {
        critical_path: Some(CriticalPath {
            first: ActivityId::new(first),
            precedences: ids(precedences),
        }),
        ..analysis.clone()
    };

    // Precedence 4 leaves activity 3, not activity 2.
    assert_eq!(
        cpm::check(&project, &with_chain(0, &[0, 4])),
        Err(Violation::ChainBroken { position: 1 })
    );
    // Precedence 4 is not tight: activity 4 starts at 7, not 6.
    assert_eq!(
        cpm::check(&project, &with_chain(0, &[1, 4])),
        Err(Violation::ChainBroken { position: 1 })
    );
    assert_eq!(
        cpm::check(&project, &with_chain(0, &[0])),
        Err(Violation::ChainLength { length: 7 })
    );
    assert_eq!(
        cpm::check(&project, &with_chain(2, &[3])),
        Err(Violation::ChainStart {
            first: ActivityId::new(2)
        })
    );
    assert_eq!(
        cpm::check(&project, &with_chain(0, &[0, 3, 9])),
        Err(Violation::ChainBroken { position: 2 })
    );

    let mut longer = analysis.clone();
    longer.duration = 10;
    assert_eq!(cpm::check(&project, &longer), Err(Violation::ChainLength { length: 9 }));

    let missing = Analysis {
        critical_path: None,
        ..analysis
    };
    assert_eq!(cpm::check(&project, &missing), Err(Violation::MissingCriticalPath));
}

/// Adds the activities of `project` in the order `order` gives, so that
/// activity `order[k]` becomes activity k, and its precedences in their order.
fn reordered(project: &Project, order: &[usize]) -> Project {
    let mut builder = Project::builder();
    let mut new_ids = vec![ActivityId::new(0); order.len()];
    for &old in order {
        new_ids[old] = builder.add_activity(project.duration(ActivityId::new(old))).unwrap();
    }
    for precedence in project.precedences() {
        let (from, to) = (new_ids[precedence.from.index()], new_ids[precedence.to.index()]);
        builder.add_precedence(from, to, precedence.lag).unwrap();
    }
    builder.build().unwrap()
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn the_order_of_the_activities_leaves_the_duration_and_slacks(seed: u64, salt: u64) {
        let project = precedence_only(&NETWORK, seed).unwrap();
        let order = shuffled(project.activity_count(), salt);
        let original = cpm::solve(&project).unwrap();
        let permuted = cpm::solve(&reordered(&project, &order)).unwrap();

        prop_assert_eq!(permuted.duration, original.duration);
        let permuted_slacks: Vec<i64> = order.iter().map(|&old| original.slacks[old]).collect();
        prop_assert_eq!(permuted.slacks, permuted_slacks);
    }
}
