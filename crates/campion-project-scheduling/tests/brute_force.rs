//! The brute-force oracle against an independent time-indexed enumeration, the
//! serial scheme and the critical path method, and its refusals and limits.

mod common;

use std::fs;
use std::path::Path;

use campion_core::{Limits, Outcome, Report, Solution, SolutionChecker, Status};
use campion_project_scheduling::brute_force::{self, BruteForceError};
use campion_project_scheduling::cpm;
use campion_project_scheduling::formats::project as native;
use campion_project_scheduling::generators::{ResourceConstrained, resource_constrained};
use campion_project_scheduling::serial_sgs::{self, Rule, SgsError};
use campion_project_scheduling::{ActivityId, PrecedenceId, Project, ProjectBuilder, ResourceId, Schedule};
use common::unlimited;

const TINY: ResourceConstrained = ResourceConstrained {
    activities: 5,
    max_duration: 3,
    arc_percent: 30,
    max_extra_lag: 1,
    resources: 2,
    max_capacity: 3,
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

fn fixture(name: &str) -> Project {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name);
    native::read(&fs::read(path).unwrap()).unwrap()
}

/// Returns the least makespan of the optimal schedule that `solve` must find,
/// after checking it.
fn optimal_makespan(project: &Project) -> i64 {
    let report = brute_force::solve(project, Limits::default()).unwrap();
    let Outcome::Optimal { solution, .. } = report.outcome else {
        panic!("a classical project has an optimum, not {:?}", report.outcome)
    };
    assert_eq!(project.check(&solution), Ok(()));
    solution.cost()
}

/// Activity 0 precedes activity 1, which needs the whole resource of capacity 2,
/// and activity 2 is long. The latest finishes are 2, 3 and 3, so the LFT rule
/// takes the list 0, 1, 2, which delays activity 2 until activity 1 finishes, for
/// a makespan of 5. Starting activities 0 and 2 at 0 and activity 1 at 3 gives 4,
/// the optimum, since activity 1 cannot overlap activity 2.
fn lft_trap() -> Project {
    lft_trap_builder().build().unwrap()
}

fn lft_trap_builder() -> ProjectBuilder {
    let mut builder = Project::builder();
    let resource = builder.add_resource(2).unwrap();
    for (duration, demand) in [(1, 1), (1, 2), (3, 1)] {
        let activity = builder.add_activity(duration).unwrap();
        builder.set_demand(activity, resource, demand).unwrap();
    }
    builder
        .add_precedence(ActivityId::new(0), ActivityId::new(1), 1)
        .unwrap();
    builder
}

fn unit_activities(count: usize) -> Project {
    let mut builder = Project::builder();
    for _ in 0..count {
        builder.add_activity(1).unwrap();
    }
    builder.build().unwrap()
}

/// Finds the least makespan by trying every integer start from 0 to a horizon for
/// each activity in id order, keeping only starts that meet the precedences among
/// the activities so far and the capacities, and that finish before the best
/// makespan found. It shares no code with the serial scheme.
///
/// Some optimal schedule is active, and in an active schedule each start is a
/// ready time or another activity's finish, so no start exceeds the sum of the
/// durations and of the amounts by which the lags exceed them.
fn time_indexed_makespan(project: &Project) -> i64 {
    let activities = project.activity_count();
    let horizon: i64 = (0..activities)
        .map(|activity| project.duration(ActivityId::new(activity)))
        .sum::<i64>()
        + project
            .precedences()
            .iter()
            .map(|precedence| precedence.lag - project.duration(precedence.from))
            .sum::<i64>();
    let mut search = TimeIndexed {
        project,
        horizon,
        usage: vec![vec![0; 2 * horizon as usize + 1]; project.resource_count()],
        starts: vec![0; activities],
        best: i64::MAX,
    };
    search.assign(0);
    search.best
}

struct TimeIndexed<'a> {
    project: &'a Project,
    horizon: i64,
    /// Per resource, the demand in use at each time.
    usage: Vec<Vec<i64>>,
    starts: Schedule,
    best: i64,
}

impl TimeIndexed<'_> {
    fn assign(&mut self, index: usize) {
        if index == self.project.activity_count() {
            let makespan = (0..index)
                .map(|activity| self.starts[activity] + self.project.duration(ActivityId::new(activity)))
                .max()
                .unwrap_or(0);
            self.best = self.best.min(makespan);
            return;
        }
        let activity = ActivityId::new(index);
        let duration = self.project.duration(activity);
        for start in 0..=self.horizon {
            if start + duration >= self.best {
                break;
            }
            self.starts[index] = start;
            if !self.meets_precedences(index) || !self.fits(activity, start) {
                continue;
            }
            self.add_usage(activity, start, 1);
            self.assign(index + 1);
            self.add_usage(activity, start, -1);
        }
    }

    /// Returns whether the starts of activities 0 to `index` meet every
    /// precedence between `index` and an earlier activity.
    fn meets_precedences(&self, index: usize) -> bool {
        self.project.precedences().iter().all(|precedence| {
            let (from, to) = (precedence.from.index(), precedence.to.index());
            from.max(to) != index || self.starts[to] >= self.starts[from] + precedence.lag
        })
    }

    fn fits(&self, activity: ActivityId, start: i64) -> bool {
        let times = start as usize..(start + self.project.duration(activity)) as usize;
        (0..self.project.resource_count()).all(|resource| {
            let demand = self.project.demand(activity, ResourceId::new(resource));
            let capacity = self.project.capacity(ResourceId::new(resource));
            self.usage[resource][times.clone()]
                .iter()
                .all(|&used| used + demand <= capacity)
        })
    }

    fn add_usage(&mut self, activity: ActivityId, start: i64, sign: i64) {
        let times = start as usize..(start + self.project.duration(activity)) as usize;
        for resource in 0..self.project.resource_count() {
            let demand = self.project.demand(activity, ResourceId::new(resource));
            for used in &mut self.usage[resource][times.clone()] {
                *used += sign * demand;
            }
        }
    }
}

#[test]
fn the_oracle_agrees_with_a_time_indexed_enumeration_on_tiny_projects() {
    for seed in 0..60 {
        let project = resource_constrained(&TINY, seed).unwrap();
        assert_eq!(
            optimal_makespan(&project),
            time_indexed_makespan(&project),
            "seed {seed}"
        );
    }
}

#[test]
fn the_oracle_finds_the_hand_worked_optimum() {
    // Activities 1 and 2 form a chain that cannot overlap activities 0 and 3,
    // which need the whole resource, so 3 + 1 + 2 + 2 = 8 is the least makespan.
    assert_eq!(optimal_makespan(&fixture("rcpsp.project")), 8);
}

#[test]
fn the_oracle_beats_the_lft_rule_where_it_is_not_optimal() {
    let project = lft_trap();

    assert_eq!(serial_sgs::solve(&project, Rule::Lft).unwrap().makespan, 5);
    let report = brute_force::solve(&project, Limits::default()).unwrap();
    let solution = Solution::new(vec![0, 3, 0], 4).unwrap();
    assert_eq!(report.outcome, Outcome::Optimal { solution, witness: () });
    // Three activities with one precedence have three activity lists.
    assert_eq!(report.statistics.nodes, 3);
}

#[test]
fn no_priority_rule_beats_the_oracle_on_small_projects() {
    for seed in 0..20 {
        let project = resource_constrained(&SMALL, seed).unwrap();
        let optimum = optimal_makespan(&project);
        for rule in Rule::ALL {
            assert!(
                serial_sgs::solve(&project, rule).unwrap().makespan >= optimum,
                "seed {seed}"
            );
        }
    }
}

#[test]
fn with_unlimited_capacities_the_oracle_reaches_the_critical_path_duration() {
    for seed in 0..20 {
        let project = unlimited(&resource_constrained(&SMALL, seed).unwrap());
        assert_eq!(
            optimal_makespan(&project),
            cpm::solve(&project).unwrap().duration,
            "seed {seed}"
        );
    }
}

#[test]
fn a_project_above_the_size_limit_is_refused() {
    let one_list = Limits {
        nodes: Some(1),
        ..Limits::default()
    };
    assert!(brute_force::solve(&unit_activities(10), one_list).is_ok());
    assert_eq!(
        brute_force::solve(&unit_activities(11), Limits::default()),
        Err(BruteForceError::TooManyActivityLists)
    );
}

#[test]
fn stopping_on_a_limit_never_reports_optimal() {
    let project = lft_trap();
    let limited_to = |nodes| Limits {
        nodes: Some(nodes),
        ..Limits::default()
    };

    let Report { outcome, statistics } = brute_force::solve(&project, limited_to(0)).unwrap();
    assert_eq!(outcome, Outcome::Unknown { bound: None });
    assert_eq!(statistics.nodes, 0);

    // The first list is 0, 1, 2, the LFT rule's.
    let Report { outcome, statistics } = brute_force::solve(&project, limited_to(1)).unwrap();
    let solution = Solution::new(vec![0, 1, 2], 5).unwrap();
    assert_eq!(outcome, Outcome::Feasible { solution, bound: None });
    assert_eq!(statistics.nodes, 1);

    let report = brute_force::solve(&project, limited_to(3)).unwrap();
    assert_eq!(report.outcome.status(), Status::Optimal);
}

#[test]
fn a_deadline_below_the_least_makespan_is_infeasible() {
    // The critical path duration is 3, but the least makespan is 4.
    let mut builder = lft_trap_builder();
    builder.set_deadline(3).unwrap();
    let project = builder.build().unwrap();

    let report = brute_force::solve(&project, Limits::default()).unwrap();

    assert_eq!(report.outcome, Outcome::Infeasible);
}

#[test]
fn a_maximum_lag_is_refused() {
    assert_eq!(
        brute_force::solve(&fixture("maximum-lag.project"), Limits::default()),
        Err(BruteForceError::Scheme(SgsError::LagBelowDuration {
            precedence: PrecedenceId::new(1)
        }))
    );
}
