//! The Θ-tree, the Θ-Λ tree and the overload check against brute force over
//! the subsets of the jobs, and their refusals.

use campion_machine_scheduling::JobId;
use campion_machine_scheduling::unary::{OverloadWorkspace, ThetaLambdaTree, ThetaTree, ThetaTreeError};
use proptest::prelude::*;

/// The earliest starts and processing times of some jobs.
#[derive(Debug, Clone)]
struct Jobs {
    earliest_starts: Vec<i64>,
    processing_times: Vec<i64>,
}

impl Jobs {
    /// Returns est(Ω) + p(Ω) for a set Ω of job indices, or `None` when it is
    /// empty.
    fn completion_bound(&self, set: &[usize]) -> Option<i64> {
        let earliest_start = set.iter().map(|&job| self.earliest_starts[job]).min()?;
        Some(earliest_start + set.iter().map(|&job| self.processing_times[job]).sum::<i64>())
    }

    /// Returns the largest est(Ω) + p(Ω) over the subsets Ω of `theta` with
    /// `extra` added.
    fn envelope_of(&self, theta: &[usize], extra: Option<usize>) -> Option<i64> {
        (0..1_u32 << theta.len())
            .filter_map(|mask| {
                let mut set: Vec<usize> = (0..theta.len())
                    .filter(|&bit| mask & (1 << bit) != 0)
                    .map(|bit| theta[bit])
                    .collect();
                set.extend(extra);
                self.completion_bound(&set)
            })
            .max()
    }
}

/// Where the test puts each job.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Membership {
    Theta,
    Lambda,
    Absent,
}

fn members(memberships: &[Membership], wanted: Membership) -> Vec<usize> {
    (0..memberships.len())
        .filter(|&job| memberships[job] == wanted)
        .collect()
}

fn indices(jobs: &[JobId]) -> Vec<usize> {
    jobs.iter().map(|job| job.index()).collect()
}

/// Checks both envelopes and the reported sets of `tree` against the jobs and
/// their memberships alone.
fn check_tree(tree: &ThetaLambdaTree, jobs: &Jobs, memberships: &[Membership]) {
    let theta = members(memberships, Membership::Theta);
    let lambda = members(memberships, Membership::Lambda);
    let envelope = jobs.envelope_of(&theta, None);
    let envelope_with_lambda = lambda
        .iter()
        .map(|&job| jobs.envelope_of(&theta, Some(job)))
        .max()
        .unwrap_or(None)
        .max(envelope);
    assert_eq!(tree.envelope(), envelope);
    assert_eq!(tree.envelope_with_lambda(), envelope_with_lambda);

    let mut reported = Vec::new();
    tree.envelope_jobs(&mut reported);
    let reported = indices(&reported);
    assert!(reported.iter().all(|job| theta.contains(job)));
    assert_eq!(jobs.completion_bound(&reported), envelope);

    let mut reported = Vec::new();
    tree.envelope_with_lambda_jobs(&mut reported);
    let mut reported = indices(&reported);
    assert!(reported.iter().all(|job| theta.contains(job)));
    match tree.responsible_lambda() {
        Some(responsible) => {
            assert!(lambda.contains(&responsible.index()));
            assert!(envelope_with_lambda > envelope);
            reported.push(responsible.index());
        }
        None => assert_eq!(envelope_with_lambda, envelope),
    }
    assert_eq!(jobs.completion_bound(&reported), envelope_with_lambda);
}

/// Up to eight jobs with few distinct earliest starts, so that starts repeat,
/// and processing times from zero.
fn small_jobs() -> impl Strategy<Value = Jobs> {
    (0_usize..=8).prop_flat_map(|count| {
        (
            prop::collection::vec(-3_i64..4, count),
            prop::collection::vec(0_i64..6, count),
        )
            .prop_map(|(earliest_starts, processing_times)| Jobs {
                earliest_starts,
                processing_times,
            })
    })
}

proptest! {
    #[test]
    fn the_trees_match_brute_force_after_every_move(
        jobs in small_jobs(),
        moves in prop::collection::vec((0_usize..8, 0_u8..3), 0..40),
    ) {
        let mut tree = ThetaLambdaTree::new();
        tree.rebuild(&jobs.earliest_starts, &jobs.processing_times).unwrap();
        let mut memberships = vec![Membership::Absent; jobs.earliest_starts.len()];
        check_tree(&tree, &jobs, &memberships);
        if memberships.is_empty() {
            return Ok(());
        }
        for (job, kind) in moves {
            let job = job % memberships.len();
            let id = JobId::new(job);
            memberships[job] = match kind {
                0 => {
                    tree.insert(id);
                    Membership::Theta
                }
                1 => {
                    tree.insert_lambda(id);
                    Membership::Lambda
                }
                _ => {
                    tree.remove(id);
                    Membership::Absent
                }
            };
            check_tree(&tree, &jobs, &memberships);
        }
    }

    #[test]
    fn the_theta_tree_matches_brute_force_after_every_move(
        jobs in small_jobs(),
        moves in prop::collection::vec((0_usize..8, any::<bool>()), 0..40),
    ) {
        let mut tree = ThetaTree::new();
        tree.rebuild(&jobs.earliest_starts, &jobs.processing_times).unwrap();
        let mut theta = vec![false; jobs.earliest_starts.len()];
        if theta.is_empty() {
            return Ok(());
        }
        for (job, inserts) in moves {
            let job = job % theta.len();
            if inserts {
                tree.insert(JobId::new(job));
            } else {
                tree.remove(JobId::new(job));
            }
            theta[job] = inserts;
            let members: Vec<usize> = (0..theta.len()).filter(|&job| theta[job]).collect();
            let mut reported = Vec::new();
            tree.envelope_jobs(&mut reported);
            let reported = indices(&reported);
            prop_assert_eq!(tree.envelope(), jobs.envelope_of(&members, None));
            prop_assert!(reported.iter().all(|job| members.contains(job)));
            prop_assert_eq!(jobs.completion_bound(&reported), tree.envelope());
        }
    }

    #[test]
    fn the_overload_check_finds_an_overload_whenever_one_exists(
        (jobs, latest_completions) in small_jobs().prop_flat_map(|jobs| {
            let count = jobs.earliest_starts.len();
            (Just(jobs), prop::collection::vec(0_i64..12, count))
        }),
    ) {
        let mut workspace = OverloadWorkspace::new();
        workspace
            .check(&jobs.earliest_starts, &jobs.processing_times, &latest_completions)
            .unwrap();

        let count = latest_completions.len();
        let is_overloaded = |set: &[usize]| {
            let latest_completion = set.iter().map(|&job| latest_completions[job]).max();
            jobs.completion_bound(set) > latest_completion
        };
        let exists = (1..1_u32 << count).any(|mask| {
            let set: Vec<usize> = (0..count).filter(|&job| mask & (1 << job) != 0).collect();
            is_overloaded(&set)
        });
        let witness = indices(workspace.witness());
        prop_assert_eq!(!witness.is_empty(), exists);
        if exists {
            prop_assert!(is_overloaded(&witness));
        }
    }
}

#[test]
fn moving_a_job_into_theta_changes_the_responsible_lambda() {
    let jobs = Jobs {
        earliest_starts: vec![0, 0, 1],
        processing_times: vec![3, 2, 4],
    };
    let mut tree = ThetaLambdaTree::new();
    tree.rebuild(&jobs.earliest_starts, &jobs.processing_times).unwrap();
    tree.insert(JobId::new(0));
    tree.insert_lambda(JobId::new(1));
    tree.insert_lambda(JobId::new(2));
    // Job 2 adds 4 to job 0's 0 + 3, job 1 only 2.
    assert_eq!(tree.envelope_with_lambda(), Some(7));
    assert_eq!(tree.responsible_lambda(), Some(JobId::new(2)));

    tree.insert(JobId::new(2));
    // Θ = {0, 2} completes at 7, and job 1 adds 2.
    assert_eq!(tree.envelope(), Some(7));
    assert_eq!(tree.envelope_with_lambda(), Some(9));
    assert_eq!(tree.responsible_lambda(), Some(JobId::new(1)));
    let mut jobs = Vec::new();
    tree.envelope_with_lambda_jobs(&mut jobs);
    assert_eq!(jobs, [JobId::new(0), JobId::new(2)]);
}

#[test]
fn empty_trees_report_no_envelope_and_no_jobs() {
    let mut tree = ThetaLambdaTree::new();
    let mut jobs = vec![JobId::new(5)];
    let check_empty = |tree: &ThetaLambdaTree, jobs: &mut Vec<JobId>| {
        assert_eq!(tree.envelope(), None);
        assert_eq!(tree.envelope_with_lambda(), None);
        assert_eq!(tree.responsible_lambda(), None);
        tree.envelope_jobs(jobs);
        assert!(jobs.is_empty());
        jobs.push(JobId::new(5));
        tree.envelope_with_lambda_jobs(jobs);
        assert!(jobs.is_empty());
    };
    check_empty(&tree, &mut jobs);
    tree.rebuild(&[], &[]).unwrap();
    check_empty(&tree, &mut jobs);
    tree.rebuild(&[1, 2], &[3, 4]).unwrap();
    check_empty(&tree, &mut jobs);
    tree.insert(JobId::new(1));
    tree.remove(JobId::new(1));
    check_empty(&tree, &mut jobs);

    let mut theta_tree = ThetaTree::new();
    assert_eq!(theta_tree.envelope(), None);
    theta_tree.rebuild(&[], &[]).unwrap();
    assert_eq!(theta_tree.envelope(), None);

    let mut workspace = OverloadWorkspace::new();
    workspace.check(&[], &[], &[]).unwrap();
    assert!(workspace.witness().is_empty());
}

#[test]
fn a_lambda_job_that_does_not_raise_the_envelope_is_not_responsible() {
    let mut tree = ThetaLambdaTree::new();
    tree.rebuild(&[0, 1], &[5, 0]).unwrap();
    tree.insert(JobId::new(0));
    tree.insert_lambda(JobId::new(1));
    assert_eq!(tree.envelope_with_lambda(), Some(5));
    assert_eq!(tree.responsible_lambda(), None);
    let mut jobs = Vec::new();
    tree.envelope_with_lambda_jobs(&mut jobs);
    assert_eq!(jobs, [JobId::new(0)]);
}

#[test]
fn times_at_the_edge_of_the_range_are_accepted() {
    let mut tree = ThetaLambdaTree::new();
    tree.rebuild(&[i64::MIN, i64::MAX - 15], &[5, 10]).unwrap();
    tree.insert(JobId::new(0));
    assert_eq!(tree.envelope(), Some(i64::MIN + 5));
    tree.insert_lambda(JobId::new(1));
    assert_eq!(tree.envelope_with_lambda(), Some(i64::MAX - 5));
    tree.insert(JobId::new(1));
    assert_eq!(tree.envelope(), Some(i64::MAX - 5));

    // Every start is negative, yet Σ p alone reaches i64::MAX.
    tree.rebuild(&[-10, -10], &[i64::MAX - 1, 1]).unwrap();
    tree.insert(JobId::new(0));
    tree.insert(JobId::new(1));
    assert_eq!(tree.envelope(), Some(i64::MAX - 10));
}

#[test]
fn the_trees_refuse_bad_slices_and_then_hold_no_jobs() {
    let mut tree = ThetaLambdaTree::new();
    let mut refuse = |earliest_starts: &[i64], processing_times: &[i64], error: ThetaTreeError| {
        tree.rebuild(&[0], &[4]).unwrap();
        tree.insert(JobId::new(0));
        assert_eq!(tree.rebuild(earliest_starts, processing_times), Err(error));
        assert_eq!(tree.envelope(), None);
        assert_eq!(tree.envelope_with_lambda(), None);
    };
    refuse(
        &[0, 1],
        &[2],
        ThetaTreeError::LengthMismatch {
            earliest_starts: 2,
            processing_times: 1,
        },
    );
    refuse(
        &[0, 1],
        &[2, -1],
        ThetaTreeError::NegativeProcessingTime {
            job: JobId::new(1),
            processing_time: -1,
        },
    );
    refuse(&[i64::MAX - 15, 0], &[10, 6], ThetaTreeError::TimeRange);
    refuse(&[-10, -10], &[i64::MAX, 1], ThetaTreeError::TimeRange);

    let mut theta_tree = ThetaTree::new();
    theta_tree.rebuild(&[0], &[4]).unwrap();
    theta_tree.insert(JobId::new(0));
    assert_eq!(
        theta_tree.rebuild(&[0], &[-4]),
        Err(ThetaTreeError::NegativeProcessingTime {
            job: JobId::new(0),
            processing_time: -4,
        })
    );
    assert_eq!(theta_tree.envelope(), None);
}

#[test]
fn the_overload_check_refuses_bad_slices_and_then_has_no_witness() {
    let mut workspace = OverloadWorkspace::new();
    let mut refuse = |latest_completions: &[i64], processing_times: &[i64], error: ThetaTreeError| {
        workspace.check(&[0, 0], &[3, 3], &[4, 4]).unwrap();
        assert!(!workspace.witness().is_empty());
        assert_eq!(
            workspace.check(&[0, 0], processing_times, latest_completions),
            Err(error)
        );
        assert!(workspace.witness().is_empty());
    };
    refuse(
        &[4],
        &[3, 3],
        ThetaTreeError::LatestCompletionsLength {
            jobs: 2,
            latest_completions: 1,
        },
    );
    refuse(
        &[4, 4],
        &[3],
        ThetaTreeError::LengthMismatch {
            earliest_starts: 2,
            processing_times: 1,
        },
    );
    refuse(&[4, 4], &[i64::MAX, 1], ThetaTreeError::TimeRange);
}
