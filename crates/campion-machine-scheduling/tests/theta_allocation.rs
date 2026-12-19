//! Shows that warm Θ-trees and a warm [`OverloadWorkspace`] allocate nothing.
//! This binary installs the counting allocator, so it holds only what needs
//! it.

use campion_machine_scheduling::JobId;
use campion_machine_scheduling::unary::{OverloadWorkspace, ThetaLambdaTree, ThetaTree};
use campion_testkit::{CountingAllocator, allocations_in};

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

/// The earliest starts, processing times and latest completions of `jobs`
/// jobs. The jobs need about 50 time units each but start within 20 per job,
/// and their time windows are only a little longer than the jobs.
fn slices(jobs: usize) -> (Vec<i64>, Vec<i64>, Vec<i64>) {
    let horizon = 20 * jobs as i64;
    let jobs = 0..jobs as i64;
    let earliest_starts: Vec<i64> = jobs.clone().map(|job| (job * 7919) % horizon).collect();
    let processing_times: Vec<i64> = jobs.clone().map(|job| 1 + (job * 31) % 100).collect();
    let latest_completions = jobs
        .map(|job| (job * 17) % 300)
        .zip(earliest_starts.iter().zip(&processing_times))
        .map(|(slack, (earliest_start, processing_time))| earliest_start + processing_time + slack)
        .collect();
    (earliest_starts, processing_times, latest_completions)
}

/// Rebuilds `tree`, puts the even jobs in Θ and the odd ones in Λ, removes
/// every third job, and reads every result into `jobs`.
fn exercise_tree(tree: &mut ThetaLambdaTree, earliest_starts: &[i64], processing_times: &[i64], jobs: &mut Vec<JobId>) {
    tree.rebuild(earliest_starts, processing_times).unwrap();
    for job in (0..earliest_starts.len()).map(JobId::new) {
        if job.index() % 2 == 0 {
            tree.insert(job);
        } else {
            tree.insert_lambda(job);
        }
    }
    for job in (0..earliest_starts.len()).step_by(3).map(JobId::new) {
        tree.remove(job);
    }
    assert!(tree.envelope() < tree.envelope_with_lambda());
    assert!(tree.responsible_lambda().is_some());
    tree.envelope_jobs(jobs);
    tree.envelope_with_lambda_jobs(jobs);
}

#[test]
fn warm_trees_rebuild_update_and_read_without_allocating() {
    let (earliest_starts, processing_times, _) = slices(2000);
    let (fewer_starts, fewer_times, _) = slices(50);
    let mut tree = ThetaLambdaTree::new();
    let mut theta_tree = ThetaTree::new();
    // Room for every job, the largest set a tree can report.
    let mut jobs = Vec::with_capacity(earliest_starts.len());
    exercise_tree(&mut tree, &earliest_starts, &processing_times, &mut jobs);
    theta_tree.rebuild(&earliest_starts, &processing_times).unwrap();

    let allocations = allocations_in(|| {
        exercise_tree(&mut tree, &earliest_starts, &processing_times, &mut jobs);
        exercise_tree(&mut tree, &fewer_starts, &fewer_times, &mut jobs);
        theta_tree.rebuild(&earliest_starts, &processing_times).unwrap();
        for job in (0..earliest_starts.len()).map(JobId::new) {
            theta_tree.insert(job);
        }
        theta_tree.envelope_jobs(&mut jobs);
        theta_tree.remove(JobId::new(0));
        assert!(theta_tree.envelope().is_some());
    });

    assert_eq!(allocations, 0);
    assert!(!jobs.is_empty());
}

#[test]
fn a_warm_overload_check_allocates_nothing() {
    let (earliest_starts, processing_times, latest_completions) = slices(2000);
    let mut workspace = OverloadWorkspace::new();
    workspace
        .check(&earliest_starts, &processing_times, &latest_completions)
        .unwrap();

    let allocations = allocations_in(|| {
        for _ in 0..5 {
            workspace
                .check(&earliest_starts, &processing_times, &latest_completions)
                .unwrap();
        }
    });

    assert_eq!(allocations, 0);
    assert!(!workspace.witness().is_empty(), "the jobs are overloaded");
}
