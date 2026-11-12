use campion_core::SolutionChecker;
use campion_project_scheduling::generators::{
    MaximumLags, Network, ResourceConstrained, maximum_lags, precedence_only, resource_constrained,
};
use campion_project_scheduling::{ActivityId, Project, ResourceId};

const NETWORK: Network = Network {
    activities: 12,
    max_duration: 6,
    arc_percent: 40,
    max_lag_offset: 8,
};

const MAXIMUM_LAGS: MaximumLags = MaximumLags {
    network: NETWORK,
    maximum_lag_percent: 40,
    max_slack: 3,
};

const RESOURCE_CONSTRAINED: ResourceConstrained = ResourceConstrained {
    activities: 12,
    max_duration: 6,
    arc_percent: 30,
    max_extra_lag: 2,
    resources: 3,
    max_capacity: 5,
    demand_percent: 60,
};

#[test]
fn a_seed_repeats_its_project() {
    assert_eq!(precedence_only(&NETWORK, 7), precedence_only(&NETWORK, 7));
    assert_ne!(precedence_only(&NETWORK, 7), precedence_only(&NETWORK, 8));
    assert_eq!(maximum_lags(&MAXIMUM_LAGS, 7), maximum_lags(&MAXIMUM_LAGS, 7));
    assert_ne!(maximum_lags(&MAXIMUM_LAGS, 7), maximum_lags(&MAXIMUM_LAGS, 8));
    assert_eq!(
        resource_constrained(&RESOURCE_CONSTRAINED, 7),
        resource_constrained(&RESOURCE_CONSTRAINED, 7)
    );
    assert_ne!(
        resource_constrained(&RESOURCE_CONSTRAINED, 7),
        resource_constrained(&RESOURCE_CONSTRAINED, 8)
    );
}

#[test]
fn precedence_only_projects_are_acyclic_with_lags_of_both_signs() {
    let project = precedence_only(&NETWORK, 1).unwrap();
    assert_eq!(project.activity_count(), 12);
    assert_eq!(project.resource_count(), 0);
    assert_eq!(project.deadline(), None);
    assert!(
        project
            .precedences()
            .iter()
            .all(|precedence| precedence.from < precedence.to)
    );
    assert!(project.precedences().iter().any(|precedence| precedence.lag < 0));
    assert!(project.precedences().iter().any(|precedence| precedence.lag > 0));
}

#[test]
fn resource_constrained_projects_are_classical() {
    let project = resource_constrained(&RESOURCE_CONSTRAINED, 1).unwrap();
    assert_eq!(project.resource_count(), 3);
    assert!(!project.precedences().is_empty());
    for precedence in project.precedences() {
        assert!(precedence.from < precedence.to);
        assert!(precedence.lag >= project.duration(precedence.from));
    }
    let mut demands = 0;
    for activity in (0..project.activity_count()).map(ActivityId::new) {
        for resource in (0..project.resource_count()).map(ResourceId::new) {
            let demand = project.demand(activity, resource);
            assert!(demand <= project.capacity(resource));
            demands += usize::from(demand > 0);
        }
    }
    assert!(demands > 0);
}

#[test]
fn maximum_lag_projects_close_cycles_and_stay_feasible() {
    let project = maximum_lags(&MAXIMUM_LAGS, 1).unwrap();
    let precedences = project.precedences();
    let closes_a_cycle = precedences.iter().any(|back| {
        back.lag < 0
            && precedences
                .iter()
                .any(|forward| (forward.from, forward.to) == (back.to, back.from))
    });
    assert!(closes_a_cycle);

    let schedule = earliest_starts(&project);
    assert!(project.recompute_cost(&schedule).is_ok());
}

/// Relaxes every precedence from all-zero starts until none changes, which
/// gives the earliest starts of a project whose lags admit a schedule.
fn earliest_starts(project: &Project) -> Vec<i64> {
    let mut starts = vec![0; project.activity_count()];
    for _ in 0..=project.activity_count() {
        let mut changed = false;
        for precedence in project.precedences() {
            let earliest = starts[precedence.from.index()] + precedence.lag;
            if starts[precedence.to.index()] < earliest {
                starts[precedence.to.index()] = earliest;
                changed = true;
            }
        }
        if !changed {
            return starts;
        }
    }
    panic!("the lags of the project form a positive cycle");
}
