//! Shows that a warm [`JpsWorkspace`] allocates nothing. This binary installs
//! the counting allocator, so it holds only what needs it.

use campion_machine_scheduling::generators::{Environment, Parameters, generate};
use campion_machine_scheduling::unary::JpsWorkspace;
use campion_machine_scheduling::{JobId, Objective};
use campion_testkit::{CountingAllocator, allocations_in};

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

/// The release dates, processing times and due dates of a generated instance
/// of 1|rj,pmtn|Lmax.
fn slices(jobs: usize, seed: u64) -> (Vec<i64>, Vec<i64>, Vec<i64>) {
    let parameters = Parameters {
        jobs,
        environment: Environment::Single,
        objective: Objective::MaxLateness,
        max_processing_time: 100,
        max_release_date: Some(50 * jobs as u32),
        max_due_date: Some(50 * jobs as u32),
        max_weight: None,
        max_steps: None,
        precedence_percent: 0,
        preemptive: true,
    };
    let instance = generate(&parameters, seed).unwrap();
    let jobs = || (0..instance.job_count()).map(JobId::new);
    (
        jobs().map(|job| instance.release_date(job)).collect(),
        jobs().map(|job| instance.processing_time(job).unwrap()).collect(),
        jobs().map(|job| instance.due_date(job).unwrap()).collect(),
    )
}

#[test]
fn a_warm_workspace_repeats_a_solve_without_allocating() {
    let (release_dates, processing_times, due_dates) = slices(2000, 0);
    let mut workspace = JpsWorkspace::new();
    workspace.solve(&release_dates, &processing_times, &due_dates).unwrap();

    let allocations = allocations_in(|| {
        for _ in 0..5 {
            workspace.solve(&release_dates, &processing_times, &due_dates).unwrap();
        }
    });

    assert_eq!(allocations, 0);
    assert!(workspace.schedule().len() > 2000, "the schedule preempts");
    assert!(!workspace.witness().is_empty());
}

#[test]
fn a_warm_workspace_solves_fewer_jobs_without_allocating() {
    let (release_dates, processing_times, due_dates) = slices(2000, 1);
    let (fewer_releases, fewer_times, fewer_due_dates) = slices(50, 2);
    let mut workspace = JpsWorkspace::new();
    workspace.solve(&release_dates, &processing_times, &due_dates).unwrap();

    let allocations = allocations_in(|| {
        workspace
            .solve(&fewer_releases, &fewer_times, &fewer_due_dates)
            .unwrap();
    });

    assert_eq!(allocations, 0);
    assert_eq!(workspace.completions().len(), 50);
}
