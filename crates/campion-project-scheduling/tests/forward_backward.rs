//! Forward-backward improvement against its starting schedules, the
//! brute-force oracle and the lower bounds.

use campion_core::{Limits, Solution, SolutionChecker};
use campion_project_scheduling::forward_backward;
use campion_project_scheduling::generators::{ResourceConstrained, resource_constrained};
use campion_project_scheduling::serial_sgs::{Rule, SgsError, SgsSchedule};
use campion_project_scheduling::{Project, brute_force, lower_bounds, multipass, parallel_sgs, serial_sgs};

const GENERATED: ResourceConstrained = ResourceConstrained {
    activities: 30,
    max_duration: 8,
    arc_percent: 10,
    max_extra_lag: 2,
    resources: 3,
    max_capacity: 6,
    demand_percent: 60,
};

const SMALL: ResourceConstrained = ResourceConstrained {
    activities: 8,
    max_duration: 6,
    arc_percent: 20,
    max_extra_lag: 2,
    resources: 2,
    max_capacity: 4,
    demand_percent: 50,
};

fn check(project: &Project, schedule: &SgsSchedule) {
    let solution = Solution::new(schedule.starts.clone(), schedule.makespan).unwrap();
    assert_eq!(project.check(&solution), Ok(()));
}

#[test]
fn improving_a_schedule_never_lengthens_it() {
    for seed in 0..40 {
        let project = resource_constrained(&GENERATED, seed).unwrap();
        let mut starting = vec![multipass::solve(&project).unwrap().schedule];
        for rule in Rule::ALL {
            starting.push(serial_sgs::solve(&project, rule).unwrap());
            starting.push(parallel_sgs::solve(&project, rule).unwrap());
        }

        for schedule in &starting {
            let improved = forward_backward::improve(&project, &schedule.starts).unwrap();

            check(&project, &improved);
            assert!(improved.makespan <= schedule.makespan, "seed {seed}");
        }
    }
}

#[test]
fn solve_improves_multipass_and_sometimes_shortens_it() {
    let mut shortened = 0;
    for seed in 0..40 {
        let project = resource_constrained(&GENERATED, seed).unwrap();
        let multipass = multipass::solve(&project).unwrap().schedule;

        let improved = forward_backward::solve(&project).unwrap();

        check(&project, &improved);
        assert!(improved.makespan <= multipass.makespan, "seed {seed}");
        assert!(
            improved.makespan >= lower_bounds::lower_bound(&project).unwrap(),
            "seed {seed}"
        );
        shortened += usize::from(improved.makespan < multipass.makespan);
    }
    assert!(shortened > 0, "forward-backward never beat multipass");
}

#[test]
fn forward_backward_never_beats_the_oracle_on_small_projects() {
    for seed in 0..20 {
        let project = resource_constrained(&SMALL, seed).unwrap();
        let report = brute_force::solve(&project, Limits::default()).unwrap();
        let optimum = report.outcome.solution().unwrap().cost();

        assert!(
            forward_backward::solve(&project).unwrap().makespan >= optimum,
            "seed {seed}"
        );
    }
}

#[test]
fn a_schedule_of_the_wrong_length_is_refused() {
    let project = resource_constrained(&SMALL, 0).unwrap();

    assert_eq!(
        forward_backward::improve(&project, &[0, 0]),
        Err(SgsError::ScheduleLength { expected: 8, found: 2 })
    );
}

#[test]
fn a_cycle_through_activities_of_duration_zero_is_refused() {
    let mut builder = Project::builder();
    let first = builder.add_activity(0).unwrap();
    let second = builder.add_activity(0).unwrap();
    builder.add_precedence(first, second, 0).unwrap();
    builder.add_precedence(second, first, 0).unwrap();
    let project = builder.build().unwrap();

    assert_eq!(
        forward_backward::improve(&project, &[0, 0]),
        Err(SgsError::PrecedenceCycle)
    );
}
