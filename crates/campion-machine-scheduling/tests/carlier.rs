//! Carlier's branch and bound against the brute-force oracle, through the
//! model's checker, under a node limit, and its refusals.

use campion_core::{Limits, Report, Solution, SolutionChecker, Status};
use campion_machine_scheduling::carlier::{self, SolveError};
use campion_machine_scheduling::generators::{Environment, Parameters, generate};
use campion_machine_scheduling::unary::{CarlierError, CarlierWorkspace};
use campion_machine_scheduling::{ClassError, Instance, JobId, Machines, Objective, Schedule, brute_force};
use proptest::prelude::*;

/// A generated instance of 1|rj|Lmax.
fn release_lateness(jobs: usize, seed: u64) -> Instance {
    let parameters = Parameters {
        jobs,
        environment: Environment::Single,
        objective: Objective::MaxLateness,
        max_processing_time: 9,
        max_release_date: Some(4 * jobs as u32),
        max_due_date: Some(5 * jobs as u32),
        max_weight: None,
        max_steps: None,
        precedence_percent: 0,
        preemptive: false,
    };
    generate(&parameters, seed).unwrap()
}

/// Returns the brute-force oracle's optimal maximum lateness.
fn optimum(instance: &Instance) -> i64 {
    let report = brute_force::solve(instance, Limits::default()).unwrap();
    assert_eq!(report.outcome.status(), Status::Optimal);
    report.outcome.solution().unwrap().cost()
}

/// Solves `instance` within `limits`, checks the schedule with the model's
/// checker and the bound against the cost, and returns the report.
fn checked_solve(instance: &Instance, limits: Limits) -> Report<i64, Schedule> {
    let report = carlier::solve(instance, limits).unwrap();
    let solution = report.outcome.solution().unwrap();
    let checked = Solution::new(solution.assignment().clone(), solution.cost()).unwrap();
    assert_eq!(instance.check(&checked), Ok(()));
    let bound = report.outcome.bound().unwrap();
    match report.outcome.status() {
        Status::Optimal => assert_eq!(bound, solution.cost()),
        status => {
            assert_eq!(status, Status::Feasible);
            assert!(bound < solution.cost());
        }
    }
    report
}

/// The heads, processing times and tails of some jobs.
#[derive(Debug, Clone)]
struct Jobs {
    heads: Vec<i64>,
    processing_times: Vec<i64>,
    tails: Vec<i64>,
}

impl Jobs {
    /// Returns the least makespan over every job order, each run as early as
    /// the heads allow.
    fn least_makespan(&self) -> Option<i64> {
        let mut order: Vec<usize> = (0..self.heads.len()).collect();
        let mut least = None;
        self.permute(&mut order, 0, &mut least);
        least
    }

    fn permute(&self, order: &mut [usize], fixed: usize, least: &mut Option<i64>) {
        if fixed == order.len() {
            *least = match (*least, self.makespan_in_order(order)) {
                (Some(best), Some(makespan)) => Some(best.min(makespan)),
                (best, makespan) => best.or(makespan),
            };
            return;
        }
        for next in fixed..order.len() {
            order.swap(fixed, next);
            self.permute(order, fixed + 1, least);
            order.swap(fixed, next);
        }
    }

    fn makespan_in_order(&self, order: &[usize]) -> Option<i64> {
        let mut free = i64::MIN;
        let mut makespan = None;
        for &job in order {
            if self.processing_times[job] == 0 {
                makespan = makespan.max(Some(self.heads[job] + self.tails[job]));
                continue;
            }
            free = free.max(self.heads[job]) + self.processing_times[job];
            makespan = makespan.max(Some(free + self.tails[job]));
        }
        makespan
    }

    /// Returns the makespan of the schedule that runs `sequence` from
    /// `starts`, after checking that each job starts at its head or later and
    /// after the job before it completes.
    fn makespan_of(&self, sequence: &[JobId], starts: &[i64]) -> Option<i64> {
        let mut free = i64::MIN;
        let mut makespan = None;
        for job in sequence.iter().map(|job| job.index()) {
            let start = starts[job];
            if self.processing_times[job] == 0 {
                assert_eq!(start, self.heads[job]);
                makespan = makespan.max(Some(start + self.tails[job]));
                continue;
            }
            assert!(start >= self.heads[job].max(free));
            free = start + self.processing_times[job];
            makespan = makespan.max(Some(free + self.tails[job]));
        }
        makespan
    }

    fn solve(&self, workspace: &mut CarlierWorkspace) {
        workspace
            .solve(&self.heads, &self.processing_times, &self.tails, Limits::default())
            .unwrap();
    }
}

/// Jobs with heads and tails on both sides of zero, which only the slices
/// allow.
fn signed_jobs(max_jobs: usize) -> impl Strategy<Value = Jobs> {
    (0..=max_jobs).prop_flat_map(|job_count| {
        (
            prop::collection::vec(-20..20_i64, job_count),
            prop::collection::vec(0..8_i64, job_count),
            prop::collection::vec(-20..20_i64, job_count),
        )
            .prop_map(|(heads, processing_times, tails)| Jobs {
                heads,
                processing_times,
                tails,
            })
    })
}

#[test]
fn an_empty_job_can_complete_during_another_job() {
    let mut builder = Instance::builder(Machines::Single, Objective::MaxLateness);
    let long = builder.add_job(10).unwrap();
    let empty = builder.add_job(0).unwrap();
    builder.set_due_date(long, 10).unwrap();
    builder.set_release_date(empty, 5).unwrap();
    builder.set_due_date(empty, 5).unwrap();
    let instance = builder.build().unwrap();
    assert_eq!(optimum(&instance), 0);
    assert_eq!(checked_solve(&instance, Limits::default()).outcome.bound(), Some(0));
}

proptest! {
    #![proptest_config(campion_testkit::property_config())]

    #[test]
    fn the_schedule_is_optimal_as_the_oracle_finds(jobs in 0..=8_usize, seed in any::<u64>()) {
        let instance = release_lateness(jobs, seed);
        let report = checked_solve(&instance, Limits::default());
        prop_assert_eq!(report.outcome.status(), Status::Optimal);
        prop_assert_eq!(report.outcome.solution().unwrap().cost(), optimum(&instance));
    }

    #[test]
    fn the_slices_take_negative_heads_and_tails(jobs in signed_jobs(7)) {
        let mut workspace = CarlierWorkspace::new();
        jobs.solve(&mut workspace);
        prop_assert!(workspace.is_optimal());
        prop_assert_eq!(workspace.makespan(), jobs.least_makespan());
        prop_assert_eq!(workspace.lower_bound(), workspace.makespan());
        prop_assert_eq!(jobs.makespan_of(workspace.sequence(), workspace.starts()), workspace.makespan());
    }

    #[test]
    fn a_warm_workspace_gives_the_result_of_a_fresh_one(first in signed_jobs(20), second in signed_jobs(20)) {
        let mut warm = CarlierWorkspace::new();
        first.solve(&mut warm);
        second.solve(&mut warm);
        let mut fresh = CarlierWorkspace::new();
        second.solve(&mut fresh);

        prop_assert_eq!(warm.sequence(), fresh.sequence());
        prop_assert_eq!(warm.starts(), fresh.starts());
        prop_assert_eq!(warm.makespan(), fresh.makespan());
        prop_assert_eq!(warm.statistics().nodes, fresh.statistics().nodes);
    }
}

#[test]
fn branching_beats_schrage_s_schedule() {
    // Schrage's schedule starts job 0 at 0, so job 1, released at 1 and due
    // at 0, completes at 11. Keeping the machine idle until 1 makes it 2 late.
    let mut builder = Instance::builder(Machines::Single, Objective::MaxLateness);
    let long = builder.add_job(10).unwrap();
    let urgent = builder.add_job(1).unwrap();
    builder.set_release_date(urgent, 1).unwrap();
    builder.set_due_date(long, 100).unwrap();
    builder.set_due_date(urgent, 0).unwrap();
    let instance = builder.build().unwrap();

    let schrage = checked_solve(
        &instance,
        Limits {
            nodes: Some(1),
            ..Limits::default()
        },
    );
    assert_eq!(schrage.outcome.solution().unwrap().cost(), 11);
    assert_eq!(schrage.outcome.status(), Status::Feasible);
    let report = checked_solve(&instance, Limits::default());
    assert_eq!(report.outcome.status(), Status::Optimal);
    assert_eq!(report.outcome.solution().unwrap().cost(), 2);
    assert_eq!(report.statistics.nodes, 2);
}

#[test]
fn generated_instances_need_branching() {
    let instances = (0..200).map(|seed| release_lateness(8, seed));
    let branched = instances
        .filter(|instance| checked_solve(instance, Limits::default()).statistics.nodes > 1)
        .count();
    assert!(branched > 10, "only {branched} instances branched");
}

#[test]
fn a_node_limit_keeps_a_bound_at_most_the_optimum() {
    let limits = Limits {
        nodes: Some(1),
        ..Limits::default()
    };
    let mut stopped = 0;
    for seed in 0..200 {
        let instance = release_lateness(8, seed);
        let report = checked_solve(&instance, limits);
        let optimum = optimum(&instance);
        let cost = report.outcome.solution().unwrap().cost();
        assert!(report.outcome.bound().unwrap() <= optimum, "seed {seed}");
        assert!(optimum <= cost, "seed {seed}");
        assert!(report.statistics.nodes <= 1, "seed {seed}");
        if report.outcome.status() == Status::Feasible {
            stopped += 1;
        }
    }
    assert!(stopped > 10, "only {stopped} instances stopped short");
}

#[test]
fn the_slices_refuse_mismatched_lengths_and_values_that_could_overflow() {
    let mut workspace = CarlierWorkspace::new();
    let mut solve = |heads: &[i64], processing_times: &[i64], tails: &[i64]| {
        workspace.solve(heads, processing_times, tails, Limits::default())
    };

    assert_eq!(
        solve(&[0, 0], &[1], &[0, 0]),
        Err(CarlierError::LengthMismatch {
            heads: 2,
            processing_times: 1,
            tails: 2,
        })
    );
    assert_eq!(
        solve(&[0, 0], &[1, -1], &[0, 0]),
        Err(CarlierError::NegativeProcessingTime {
            job: JobId::new(1),
            processing_time: -1,
        })
    );
    let quarter = i64::MAX / 4;
    assert_eq!(solve(&[quarter, 0], &[1, 1], &[0, 0]), Err(CarlierError::TimeRange));
    assert_eq!(solve(&[0, 0], &[1, 1], &[0, i64::MIN]), Err(CarlierError::TimeRange));
    assert_eq!(solve(&[quarter - 2, 0], &[1, 1], &[0, 0]), Ok(()));
    assert_eq!(workspace.makespan(), Some(i64::MAX / 4 - 1));

    workspace.solve(&[0], &[1], &[0, 0], Limits::default()).unwrap_err();
    assert_eq!(workspace.makespan(), None);
    assert!(workspace.sequence().is_empty());
    assert!(workspace.is_optimal());
}

/// Builds two jobs of time 1, the second released at 1 and due at 1, on
/// `machines`, with a precedence between them if `precedence`.
fn refused(machines: Machines, objective: Objective, preemptive: bool, precedence: bool) -> Instance {
    let mut builder = Instance::builder(machines, objective);
    let first = builder.add_job(1).unwrap();
    let second = builder.add_job(1).unwrap();
    builder.set_release_date(second, 1).unwrap();
    builder.set_due_date(first, 1).unwrap();
    builder.set_due_date(second, 1).unwrap();
    if precedence {
        builder.add_precedence(first, second).unwrap();
    }
    if preemptive {
        builder.allow_preemption();
    }
    builder.build().unwrap()
}

#[test]
fn the_model_solver_refuses_instances_outside_its_class() {
    let lateness = Objective::MaxLateness;
    let solve = |instance: Instance| carlier::solve(&instance, Limits::default()).map(drop);
    let outside = |error| Err(SolveError::OutsideClass(error));

    assert_eq!(solve(refused(Machines::Single, lateness, false, false)), Ok(()));
    assert_eq!(
        solve(refused(Machines::Identical { count: 2 }, lateness, false, false)),
        outside(ClassError::MachineEnvironment)
    );
    assert_eq!(
        solve(refused(
            Machines::Uniform { speeds: vec![1, 2] },
            lateness,
            false,
            false
        )),
        outside(ClassError::MachineEnvironment)
    );
    assert_eq!(
        solve(refused(Machines::Single, lateness, false, true)),
        outside(ClassError::Precedences)
    );
    assert_eq!(
        solve(refused(Machines::Single, Objective::LateJobs, false, false)),
        outside(ClassError::Objective {
            required: lateness,
            found: Objective::LateJobs,
        })
    );
    assert_eq!(
        solve(refused(Machines::Single, lateness, true, false)),
        outside(ClassError::Preemption)
    );
}

#[test]
fn the_model_solver_refuses_due_dates_too_large_for_the_search() {
    let mut builder = Instance::builder(Machines::Single, Objective::MaxLateness);
    let job = builder.add_job(1).unwrap();
    builder.set_due_date(job, i64::MAX / 2).unwrap();
    let instance = builder.build().unwrap();

    assert_eq!(
        carlier::solve(&instance, Limits::default()).map(drop),
        Err(SolveError::TimeRange)
    );
}

#[test]
fn no_jobs_cost_nothing() {
    let instance = Instance::builder(Machines::Single, Objective::MaxLateness)
        .build()
        .unwrap();
    let report = checked_solve(&instance, Limits::default());

    assert_eq!(report.outcome.status(), Status::Optimal);
    assert_eq!(report.outcome.solution().unwrap().cost(), 0);
    assert_eq!(report.statistics.nodes, 0);
}
