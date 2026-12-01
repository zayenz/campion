//! Jackson's preemptive schedule against the bounds of job sets, through the
//! model's checker, and its refusals.

use campion_core::{Solution, SolutionChecker};
use campion_machine_scheduling::generators::{Environment, Parameters, generate};
use campion_machine_scheduling::jps::{self, PreemptiveSchedule};
use campion_machine_scheduling::unary::{JpsError, JpsWorkspace};
use campion_machine_scheduling::{ClassError, Instance, JobId, Machines, Objective};
use proptest::prelude::*;

/// The release dates, processing times and due dates of some jobs.
#[derive(Debug, Clone)]
struct Jobs {
    release_dates: Vec<i64>,
    processing_times: Vec<i64>,
    due_dates: Vec<i64>,
}

impl Jobs {
    fn of(instance: &Instance) -> Self {
        let jobs = || (0..instance.job_count()).map(JobId::new);
        Self {
            release_dates: jobs().map(|job| instance.release_date(job)).collect(),
            processing_times: jobs().map(|job| instance.processing_time(job).unwrap()).collect(),
            due_dates: jobs().map(|job| instance.due_date(job).unwrap()).collect(),
        }
    }

    /// Returns min r(Ω) + p(Ω) − max d(Ω), which no schedule's maximum
    /// lateness beats, for a non-empty set Ω of job indices.
    fn bound(&self, set: impl IntoIterator<Item = usize> + Clone) -> i128 {
        let earliest_release = set
            .clone()
            .into_iter()
            .map(|job| self.release_dates[job])
            .min()
            .unwrap();
        let work: i128 = set
            .clone()
            .into_iter()
            .map(|job| i128::from(self.processing_times[job]))
            .sum();
        let latest_due_date = set.into_iter().map(|job| self.due_dates[job]).max().unwrap();
        i128::from(earliest_release) + work - i128::from(latest_due_date)
    }

    /// Returns the largest bound over every non-empty set of jobs.
    fn largest_bound(&self) -> i128 {
        let job_count = self.release_dates.len();
        (1..1_u32 << job_count)
            .map(|mask| self.bound((0..job_count).filter(|job| mask & (1 << job) != 0)))
            .max()
            .unwrap()
    }
}

/// A generated instance of 1|rj,pmtn|Lmax.
fn preemptive_lateness(jobs: usize, seed: u64) -> Instance {
    let parameters = Parameters {
        jobs,
        environment: Environment::Single,
        objective: Objective::MaxLateness,
        max_processing_time: 9,
        max_release_date: Some(5 * jobs as u32),
        max_due_date: Some(5 * jobs as u32),
        max_weight: None,
        max_steps: None,
        precedence_percent: 0,
        preemptive: true,
    };
    generate(&parameters, seed).unwrap()
}

/// Solves `instance`, checks the schedule with the model's checker and the
/// witness against the instance's data, and returns the result.
fn checked_solve(instance: &Instance) -> PreemptiveSchedule {
    let result = jps::solve(instance).unwrap();
    let solution = Solution::new(result.schedule.clone(), result.value).unwrap();
    assert_eq!(instance.check(&solution), Ok(()));
    if instance.job_count() > 0 {
        let witness = result.witness.iter().map(|job| job.index());
        assert_eq!(Jobs::of(instance).bound(witness), i128::from(result.value));
    } else {
        assert!(result.witness.is_empty());
    }
    result
}

/// Jobs with times on both sides of zero, which only the slices allow.
fn signed_jobs(max_jobs: usize) -> impl Strategy<Value = Jobs> {
    (0..=max_jobs).prop_flat_map(|job_count| {
        (
            prop::collection::vec(-30..30_i64, job_count),
            prop::collection::vec(0..8_i64, job_count),
            prop::collection::vec(-30..30_i64, job_count),
        )
            .prop_map(|(release_dates, processing_times, due_dates)| Jobs {
                release_dates,
                processing_times,
                due_dates,
            })
    })
}

proptest! {
    #![proptest_config(campion_testkit::property_config())]

    #[test]
    fn the_lateness_equals_the_bound_of_the_witness(jobs in 0..=60_usize, seed in any::<u64>()) {
        checked_solve(&preemptive_lateness(jobs, seed));
    }

    #[test]
    fn the_lateness_equals_the_largest_bound_of_any_job_set(jobs in 1..=9_usize, seed in any::<u64>()) {
        let instance = preemptive_lateness(jobs, seed);
        let result = checked_solve(&instance);
        prop_assert_eq!(i128::from(result.value), Jobs::of(&instance).largest_bound());
    }

    #[test]
    fn the_slices_take_negative_times(jobs in signed_jobs(9)) {
        let mut workspace = JpsWorkspace::new();
        workspace.solve(&jobs.release_dates, &jobs.processing_times, &jobs.due_dates).unwrap();
        let Some(lateness) = workspace.max_lateness() else {
            prop_assert!(jobs.release_dates.is_empty());
            return Ok(());
        };
        let witness = workspace.witness().iter().map(|job| job.index());
        prop_assert_eq!(jobs.bound(witness), i128::from(lateness));
        prop_assert_eq!(jobs.largest_bound(), i128::from(lateness));
    }

    #[test]
    fn a_warm_workspace_gives_the_result_of_a_fresh_one(first in signed_jobs(20), second in signed_jobs(20)) {
        let solve = |workspace: &mut JpsWorkspace, jobs: &Jobs| {
            workspace.solve(&jobs.release_dates, &jobs.processing_times, &jobs.due_dates).unwrap();
        };
        let mut warm = JpsWorkspace::new();
        solve(&mut warm, &first);
        solve(&mut warm, &second);
        let mut fresh = JpsWorkspace::new();
        solve(&mut fresh, &second);

        prop_assert_eq!(warm.schedule(), fresh.schedule());
        prop_assert_eq!(warm.completions(), fresh.completions());
        prop_assert_eq!(warm.max_lateness(), fresh.max_lateness());
        prop_assert_eq!(warm.witness(), fresh.witness());
    }
}

#[test]
fn a_job_of_zero_processing_time_completes_when_it_is_chosen() {
    let mut workspace = JpsWorkspace::new();
    workspace.solve(&[0, 1], &[3, 0], &[2, 5]).unwrap();

    // Job 1, due later, waits for job 0 and completes at 3 in an empty piece.
    assert_eq!(workspace.completions(), [3, 3]);
    assert_eq!(workspace.schedule().len(), 2);
    assert_eq!(workspace.max_lateness(), Some(1));
    assert_eq!(workspace.witness(), [JobId::new(0)]);
}

#[test]
fn the_slices_refuse_mismatched_lengths_and_values_that_could_overflow() {
    let mut workspace = JpsWorkspace::new();

    assert_eq!(
        workspace.solve(&[0, 0], &[1], &[0, 0]),
        Err(JpsError::LengthMismatch {
            release_dates: 2,
            processing_times: 1,
            due_dates: 2,
        })
    );
    assert_eq!(
        workspace.solve(&[0, 0], &[1, -1], &[0, 0]),
        Err(JpsError::NegativeProcessingTime {
            job: JobId::new(1),
            processing_time: -1,
        })
    );
    assert_eq!(
        workspace.solve(&[i64::MAX - 1, 0], &[1, 1], &[0, 0]),
        Err(JpsError::TimeRange)
    );
    assert_eq!(
        workspace.solve(&[0, 0], &[1, 1], &[0, i64::MIN]),
        Err(JpsError::LatenessRange { job: JobId::new(1) })
    );
    assert_eq!(
        workspace.solve(&[i64::MIN, 0], &[0, 1], &[1, 0]),
        Err(JpsError::LatenessRange { job: JobId::new(0) })
    );
    assert_eq!(workspace.max_lateness(), None);
    assert!(workspace.schedule().is_empty());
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
    let solve = |instance: Instance| jps::solve(&instance).map(drop);

    assert_eq!(solve(refused(Machines::Single, lateness, true, false)), Ok(()));
    assert_eq!(
        solve(refused(Machines::Identical { count: 2 }, lateness, true, false)),
        Err(ClassError::MachineEnvironment)
    );
    assert_eq!(
        solve(refused(Machines::Single, lateness, true, true)),
        Err(ClassError::Precedences)
    );
    assert_eq!(
        solve(refused(Machines::Single, Objective::LateJobs, true, false)),
        Err(ClassError::Objective {
            required: lateness,
            found: Objective::LateJobs,
        })
    );
    assert_eq!(
        solve(refused(Machines::Single, lateness, false, false)),
        Err(ClassError::NonPreemptive)
    );
}
