//! Shows that a warm [`CarlierWorkspace`] allocates nothing. This binary
//! installs the counting allocator, so it holds only what needs it.

use campion_core::Limits;
use campion_machine_scheduling::generators::{Environment, Parameters, generate};
use campion_machine_scheduling::unary::CarlierWorkspace;
use campion_machine_scheduling::{JobId, Objective};
use campion_testkit::{CountingAllocator, allocations_in};

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

/// The heads, processing times and tails of a generated instance of
/// 1|rj|Lmax, with the negated due dates as tails.
fn slices(jobs: usize, seed: u64) -> (Vec<i64>, Vec<i64>, Vec<i64>) {
    let parameters = Parameters {
        jobs,
        environment: Environment::Single,
        objective: Objective::MaxLateness,
        max_processing_time: 100,
        max_release_date: Some(40 * jobs as u32),
        max_due_date: Some(60 * jobs as u32),
        max_weight: None,
        max_steps: None,
        precedence_percent: 0,
        preemptive: false,
    };
    let instance = generate(&parameters, seed).unwrap();
    let jobs = || (0..instance.job_count()).map(JobId::new);
    (
        jobs().map(|job| instance.release_date(job)).collect(),
        jobs().map(|job| instance.processing_time(job).unwrap()).collect(),
        jobs().map(|job| -instance.due_date(job).unwrap()).collect(),
    )
}

#[test]
fn a_warm_workspace_repeats_a_solve_without_allocating() {
    let (heads, processing_times, tails) = slices(200, 0);
    let mut workspace = CarlierWorkspace::new();
    workspace
        .solve(&heads, &processing_times, &tails, Limits::default())
        .unwrap();

    let allocations = allocations_in(|| {
        for _ in 0..5 {
            workspace
                .solve(&heads, &processing_times, &tails, Limits::default())
                .unwrap();
        }
    });

    assert_eq!(allocations, 0);
    assert!(workspace.statistics().nodes > 1, "the search branches");
    assert!(workspace.is_optimal());
}
