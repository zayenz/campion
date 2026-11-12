use campion_core::{CheckError, Solution, SolutionChecker};
use campion_project_scheduling::{ActivityId, PrecedenceId, Project, ResourceId, Violation};

/// A project of four activities on two resources, with a deadline of 10:
///
/// | Activity | Duration | Pool (capacity 2) | Machine (capacity 1) |
/// |---|---|---|---|
/// | 0 | 3 | 1 | 0 |
/// | 1 | 0 | 0 | 1 |
/// | 2 | 2 | 2 | 1 |
/// | 3 | 4 | 0 | 1 |
struct Fixture {
    project: Project,
    /// Activity 2 starts after activity 0 finishes.
    finish_start: PrecedenceId,
    /// Activity 3 starts at least 1 after activity 1.
    milestone_lag: PrecedenceId,
    /// Activity 3 starts at most 5 after activity 0.
    maximum_lag: PrecedenceId,
    machine: ResourceId,
}

fn fixture() -> Fixture {
    let mut builder = Project::builder();
    let pool = builder.add_resource(2).unwrap();
    let machine = builder.add_resource(1).unwrap();
    let activities = [3, 0, 2, 4].map(|duration| builder.add_activity(duration).unwrap());
    builder.set_demand(activities[0], pool, 1).unwrap();
    builder.set_demand(activities[1], machine, 1).unwrap();
    builder.set_demand(activities[2], pool, 2).unwrap();
    builder.set_demand(activities[2], machine, 1).unwrap();
    builder.set_demand(activities[3], machine, 1).unwrap();
    let finish_start = builder.add_precedence(activities[0], activities[2], 3).unwrap();
    builder.add_precedence(activities[0], activities[1], -1).unwrap();
    let milestone_lag = builder.add_precedence(activities[1], activities[3], 1).unwrap();
    let maximum_lag = builder.add_maximum_lag(activities[0], activities[3], 5).unwrap();
    builder.set_deadline(10).unwrap();
    Fixture {
        project: builder.build().unwrap(),
        finish_start,
        milestone_lag,
        maximum_lag,
        machine,
    }
}

#[test]
fn a_feasible_schedule_has_its_makespan() {
    let Fixture { project, .. } = fixture();
    // Activity 2 starts on the pool as activity 0 releases it, and activity 1
    // takes no time inside activity 2 on the machine.
    let schedule = vec![0, 4, 3, 5];
    assert_eq!(project.recompute_cost(&schedule), Ok(9));
    assert_eq!(project.check(&Solution::new(schedule, 9).unwrap()), Ok(()));
}

#[test]
fn a_negative_start_is_rejected() {
    let Fixture { project, .. } = fixture();
    assert_eq!(
        project.recompute_cost(&vec![0, -1, 3, 5]),
        Err(Violation::NegativeStart {
            activity: ActivityId::new(1),
            start: -1
        })
    );
}

#[test]
fn a_missed_deadline_is_rejected() {
    let Fixture { project, .. } = fixture();
    assert_eq!(
        project.recompute_cost(&vec![2, 4, 5, 7]),
        Err(Violation::DeadlineMissed {
            activity: ActivityId::new(3),
            finish: 11
        })
    );
}

#[test]
fn a_broken_minimum_lag_is_rejected() {
    let fixture = fixture();
    assert_eq!(
        fixture.project.recompute_cost(&vec![0, 5, 3, 5]),
        Err(Violation::BrokenLag {
            precedence: fixture.milestone_lag,
            from_start: 5,
            to_start: 5
        })
    );
    assert_eq!(
        fixture.project.recompute_cost(&vec![1, 0, 3, 5]),
        Err(Violation::BrokenLag {
            precedence: fixture.finish_start,
            from_start: 1,
            to_start: 3
        })
    );
}

#[test]
fn a_broken_maximum_lag_is_rejected() {
    let fixture = fixture();
    // The maximum lag is stored from activity 3 to activity 0.
    assert_eq!(
        fixture.project.recompute_cost(&vec![0, 0, 3, 6]),
        Err(Violation::BrokenLag {
            precedence: fixture.maximum_lag,
            from_start: 6,
            to_start: 0
        })
    );
}

#[test]
fn an_overloaded_resource_is_rejected() {
    let fixture = fixture();
    assert_eq!(
        fixture.project.recompute_cost(&vec![0, 0, 3, 4]),
        Err(Violation::Overload {
            resource: fixture.machine,
            time: 4,
            load: 2
        })
    );
}

#[test]
fn back_to_back_activities_share_a_unit_resource() {
    let mut builder = Project::builder();
    let machine = builder.add_resource(1).unwrap();
    for _ in 0..2 {
        let activity = builder.add_activity(2).unwrap();
        builder.set_demand(activity, machine, 1).unwrap();
    }
    let project = builder.build().unwrap();
    assert_eq!(project.recompute_cost(&vec![2, 0]), Ok(4));
    assert_eq!(
        project.recompute_cost(&vec![1, 0]),
        Err(Violation::Overload {
            resource: machine,
            time: 1,
            load: 2
        })
    );
}

#[test]
fn a_wrong_makespan_is_rejected() {
    let Fixture { project, .. } = fixture();
    let claimed = Solution::new(vec![0, 4, 3, 5], 8).unwrap();
    assert_eq!(
        project.check(&claimed),
        Err(CheckError::WrongCost {
            claimed: 8,
            recomputed: 9
        })
    );
}
