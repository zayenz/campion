//! Building blocks for one machine that runs one job at a time, which a
//! solver embeds in its own loop.
//!
//! The workspaces and trees here are caller-owned: once their buffers have
//! grown to the number of jobs, another call with no more jobs allocates
//! nothing, and their results are a function of their inputs alone.
//!
//! [`JpsWorkspace`] computes Jackson's preemptive schedule for
//! 1|rj,pmtn|Lmax over plain slices of release dates, processing times and
//! due dates.
//!
//! Besides the schedule and its maximum lateness Lmax, the workspace returns
//! a witness Ω, a set of jobs whose bound min r(Ω) + p(Ω) − max d(Ω) equals
//! Lmax. Every schedule of Ω, preemptive or not, has a lateness at least that
//! bound, so the witness proves the schedule optimal and is the reason why no
//! schedule of the jobs does better.
//!
//! ```
//! use campion_machine_scheduling::JobId;
//! use campion_machine_scheduling::unary::JpsWorkspace;
//!
//! let release_dates = [0, 1, 6];
//! let processing_times = [5, 2, 2];
//! let due_dates = [9, 3, 7];
//! let mut workspace = JpsWorkspace::new();
//! workspace.solve(&release_dates, &processing_times, &due_dates)?;
//!
//! // Job 1 preempts job 0 at time 1 and completes at 3, then job 0 runs
//! // until 6, where job 2 preempts it and completes at 8, a lateness of 1.
//! assert_eq!(workspace.completions(), [9, 3, 8]);
//! assert_eq!(workspace.max_lateness(), Some(1));
//! // Job 2 alone needs 6 + 2 − 7 = 1.
//! assert_eq!(workspace.witness(), [JobId::new(2)]);
//! # Ok::<(), campion_machine_scheduling::unary::JpsError>(())
//! ```
//!
//! [`CarlierWorkspace`] runs Carlier's branch and bound for 1|rj,qj|Cmax over
//! slices of heads, processing times and tails: each job starts at its head or
//! later, and the makespan is max (S_j + p_j + q_j). The tails q_j = −d_j make
//! it 1|rj|Lmax. It honours a node and time budget, so a solver such as
//! shifting bottleneck can call it once per machine with the budget it has
//! left.
//!
//! ```
//! use campion_core::Limits;
//! use campion_machine_scheduling::JobId;
//! use campion_machine_scheduling::unary::CarlierWorkspace;
//!
//! // Job 0 is due at 100 and job 1, released at 1, at 0, so the tails are
//! // −100 and 0 and the makespan is the maximum lateness.
//! let heads = [0, 1];
//! let processing_times = [10, 1];
//! let tails = [-100, 0];
//! let mut workspace = CarlierWorkspace::new();
//! workspace.solve(&heads, &processing_times, &tails, Limits::default())?;
//!
//! // Schrage's schedule starts job 0 at 0, so job 1 completes at 11. Waiting
//! // for job 1 completes it at 2 and job 0 at 12, 88 early.
//! assert_eq!(workspace.sequence(), [JobId::new(1), JobId::new(0)]);
//! assert_eq!(workspace.starts(), [2, 1]);
//! assert_eq!(workspace.makespan(), Some(2));
//! assert!(workspace.is_optimal());
//! # Ok::<(), campion_machine_scheduling::unary::CarlierError>(())
//! ```
//!
//! [`ThetaTree`] and [`ThetaLambdaTree`] are Vilím's Θ-tree and Θ-Λ tree over
//! slices of earliest starts and processing times. A caller moves jobs in and
//! out of a set Θ, and of a second set Λ, in O(log n) time, and reads the
//! envelope ECT(Θ), the largest est(Ω) + p(Ω) over the subsets Ω of Θ, and
//! ECT(Θ, Λ), the largest envelope of Θ with one job of Λ added. On request
//! the trees return the jobs that attain each envelope and the job of Λ
//! responsible for the second. [`OverloadWorkspace`] uses a Θ-tree to find a
//! set Ω of jobs that cannot all run within their time windows because
//! est(Ω) + p(Ω) > lct(Ω).
//!
//! ```
//! use campion_machine_scheduling::JobId;
//! use campion_machine_scheduling::unary::{OverloadWorkspace, ThetaLambdaTree};
//!
//! let earliest_starts = [0, 2, 3];
//! let processing_times = [4, 3, 2];
//! let mut tree = ThetaLambdaTree::new();
//! tree.rebuild(&earliest_starts, &processing_times)?;
//! tree.insert(JobId::new(0));
//! tree.insert(JobId::new(1));
//! tree.insert_lambda(JobId::new(2));
//!
//! // Jobs 0 and 1 run from 0 for 4 + 3, and job 2 adds 2 more.
//! assert_eq!(tree.envelope(), Some(7));
//! assert_eq!(tree.envelope_with_lambda(), Some(9));
//! assert_eq!(tree.responsible_lambda(), Some(JobId::new(2)));
//! let mut jobs = Vec::new();
//! tree.envelope_with_lambda_jobs(&mut jobs);
//! assert_eq!(jobs, [JobId::new(0), JobId::new(1)]);
//!
//! // Jobs 1 and 2 need 3 + 3 from time 5 but must complete by 10.
//! let earliest_starts = [0, 5, 6];
//! let processing_times = [2, 3, 3];
//! let latest_completions = [10, 10, 10];
//! let mut overload = OverloadWorkspace::new();
//! overload.check(&earliest_starts, &processing_times, &latest_completions)?;
//! assert_eq!(overload.witness(), [JobId::new(1), JobId::new(2)]);
//! # Ok::<(), campion_machine_scheduling::unary::ThetaTreeError>(())
//! ```
//!
//! The workspaces and trees only compute schedules, bounds, envelopes and
//! witnesses. Rules that narrow the time windows of jobs, such as edge
//! finding, belong to a constraint solver instead.

use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::error::Error;
use std::fmt::{self, Display, Formatter};

use crate::model::{JobId, MachineId, Piece};

mod carlier;
mod theta;

pub use carlier::{CarlierError, CarlierWorkspace};
pub use theta::{OverloadWorkspace, ThetaLambdaTree, ThetaTree, ThetaTreeError};

/// The buffers and the result of Jackson's preemptive schedule on one
/// machine.
///
/// [`solve`](Self::solve) replaces the result, and the read methods return
/// the last solve's result. After a refused solve the workspace holds the
/// result of no jobs.
#[derive(Debug, Clone, Default)]
pub struct JpsWorkspace {
    /// Every job, by release date, ties broken by job id.
    release_order: Vec<usize>,
    /// The released jobs with work left, the earliest due date on top, ties
    /// broken by job id.
    ready: BinaryHeap<Reverse<(i64, usize)>>,
    /// The work each job has left.
    remaining: Vec<i64>,
    completions: Vec<i64>,
    schedule: Vec<Piece>,
    witness: Vec<JobId>,
    max_lateness: Option<i64>,
}

impl JpsWorkspace {
    /// Creates an empty workspace, which holds the result of no jobs.
    pub fn new() -> Self {
        Self::default()
    }

    /// Computes Jackson's preemptive schedule of the jobs whose release dates
    /// r_j, processing times p_j and due dates d_j the slices give, one entry
    /// per job, in job order.
    ///
    /// At every time the machine runs, among the released jobs with work
    /// left, the one of earliest due date, the lowest id among equal due
    /// dates. A newly released job therefore preempts the running job when it
    /// is due earlier. The schedule minimises the maximum lateness
    /// max (C_j − d_j) over all preemptive schedules (Horn 1974), and takes
    /// O(n log n) time for n jobs.
    ///
    /// Times may be negative, and a job of zero processing time completes
    /// when it is chosen.
    ///
    /// Returns a [`JpsError`] if the slices differ in length, a processing
    /// time is negative, the horizon max r_j + Σ p_j is not an `i64`, or a
    /// job's lateness could leave the `i64` range.
    pub fn solve(
        &mut self,
        release_dates: &[i64],
        processing_times: &[i64],
        due_dates: &[i64],
    ) -> Result<(), JpsError> {
        self.clear();
        check_jobs(release_dates, processing_times, due_dates)?;
        self.schedule_jobs(release_dates, processing_times, due_dates);
        self.find_witness(due_dates);
        Ok(())
    }

    /// Returns the pieces of the schedule in time order, each on machine 0
    /// and naming its job by index. A job of positive processing time has only
    /// positive pieces, and a job of zero processing time one empty piece.
    pub fn schedule(&self) -> &[Piece] {
        &self.schedule
    }

    /// Returns the completion C_j of each job, in job order.
    pub fn completions(&self) -> &[i64] {
        &self.completions
    }

    /// Returns the maximum lateness max (C_j − d_j), or `None` without jobs.
    pub fn max_lateness(&self) -> Option<i64> {
        self.max_lateness
    }

    /// Returns the witness Ω in increasing order of job id: jobs whose bound
    /// min r(Ω) + p(Ω) − max d(Ω) equals the maximum lateness. It is empty
    /// without jobs.
    ///
    /// Ω holds the jobs that run in the stretch before the first job of
    /// largest lateness completes, back to where the machine idles or runs a
    /// job due later than that one.
    pub fn witness(&self) -> &[JobId] {
        &self.witness
    }

    fn clear(&mut self) {
        self.release_order.clear();
        self.ready.clear();
        self.remaining.clear();
        self.completions.clear();
        self.schedule.clear();
        self.witness.clear();
        self.max_lateness = None;
    }

    /// Runs the simulation that [`solve`](Self::solve) describes and fills
    /// the schedule and the completions. The jobs must be checked.
    fn schedule_jobs(&mut self, release_dates: &[i64], processing_times: &[i64], due_dates: &[i64]) {
        let job_count = release_dates.len();
        self.release_order.extend(0..job_count);
        self.release_order
            .sort_unstable_by_key(|&job| (release_dates[job], job));
        self.remaining.extend_from_slice(processing_times);
        self.completions.resize(job_count, 0);
        self.ready.reserve(job_count);
        // Each piece ends where its job completes or where a job is released,
        // so there are at most 2n pieces.
        self.schedule.reserve(2 * job_count);

        let mut released = 0;
        let mut time = i64::MIN;
        loop {
            while let Some(&job) = self.release_order.get(released)
                && release_dates[job] <= time
            {
                self.ready.push(Reverse((due_dates[job], job)));
                released += 1;
            }
            let next_release = self.release_order.get(released).map(|&job| release_dates[job]);
            let Some(&Reverse((_, job))) = self.ready.peek() else {
                match next_release {
                    Some(release_date) => {
                        time = release_date;
                        continue;
                    }
                    None => break,
                }
            };
            // The checks keep every time within the horizon.
            let finish = time + self.remaining[job];
            let end = next_release.map_or(finish, |release_date| finish.min(release_date));
            self.add_piece(job, time, end);
            self.remaining[job] -= end - time;
            time = end;
            if self.remaining[job] == 0 {
                self.ready.pop();
                self.completions[job] = time;
            }
        }
    }

    /// Records that `job` runs over [start, end), extending the last piece if
    /// it is the same job's and ends at `start`.
    fn add_piece(&mut self, job: usize, start: i64, end: i64) {
        let job = JobId::new(job);
        if let Some(last) = self.schedule.last_mut()
            && last.job == job
            && last.end == start
        {
            last.end = end;
            return;
        }
        self.schedule.push(Piece {
            machine: MachineId::new(0),
            job,
            start,
            end,
        });
    }

    /// Sets the maximum lateness and the witness from the schedule.
    ///
    /// Let k be the first job of largest lateness, and t the start of the
    /// longest stretch that ends at C_k in which the machine runs only jobs
    /// due no later than d_k. Every job that runs in the stretch is released
    /// at t or later: had one been released earlier, the machine would have
    /// run it, not idled or run a job due later, just before t. Those jobs
    /// fill [t, C_k), so their bound is at least t + (C_k − t) − d_k, the
    /// lateness of k, and since no schedule beats the bound, it is exactly
    /// that.
    fn find_witness(&mut self, due_dates: &[i64]) {
        let latenesses = self
            .completions
            .iter()
            .zip(due_dates)
            .map(|(&completion, &due_date)| completion - due_date);
        let Some((critical, lateness)) = latenesses
            .enumerate()
            .min_by_key(|&(job, lateness)| (Reverse(lateness), job))
        else {
            return;
        };
        self.max_lateness = Some(lateness);

        let critical = JobId::new(critical);
        let last = self
            .schedule
            .iter()
            .rposition(|piece| piece.job == critical)
            .expect("every job has a piece");
        let mut first = last;
        while first > 0 {
            let earlier = self.schedule[first - 1];
            let is_contiguous = earlier.end == self.schedule[first].start;
            if !is_contiguous || due_dates[earlier.job.index()] > due_dates[critical.index()] {
                break;
            }
            first -= 1;
        }
        self.witness
            .extend(self.schedule[first..=last].iter().map(|piece| piece.job));
        self.witness.sort_unstable();
        self.witness.dedup();
    }
}

/// Checks the slices as [`JpsWorkspace::solve`] describes.
fn check_jobs(release_dates: &[i64], processing_times: &[i64], due_dates: &[i64]) -> Result<(), JpsError> {
    let job_count = release_dates.len();
    if processing_times.len() != job_count || due_dates.len() != job_count {
        return Err(JpsError::LengthMismatch {
            release_dates: job_count,
            processing_times: processing_times.len(),
            due_dates: due_dates.len(),
        });
    }
    if let Some(job) = processing_times.iter().position(|&time| time < 0) {
        return Err(JpsError::NegativeProcessingTime {
            job: JobId::new(job),
            processing_time: processing_times[job],
        });
    }
    let latest_release = release_dates.iter().copied().max().unwrap_or(0);
    let horizon = processing_times
        .iter()
        .try_fold(latest_release, |sum, &time| sum.checked_add(time))
        .ok_or(JpsError::TimeRange)?;
    // A job completes between r_j + p_j and the horizon, and the lateness
    // grows with the completion, so it stays in range if both ends do.
    for job in 0..job_count {
        let earliest_completion = release_dates[job] + processing_times[job];
        let due_date = due_dates[job];
        if earliest_completion.checked_sub(due_date).is_none() || horizon.checked_sub(due_date).is_none() {
            return Err(JpsError::LatenessRange { job: JobId::new(job) });
        }
    }
    Ok(())
}

/// The reason [`JpsWorkspace::solve`] refused its jobs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JpsError {
    /// The slices do not have one entry per job each.
    LengthMismatch {
        release_dates: usize,
        processing_times: usize,
        due_dates: usize,
    },
    /// A job has a negative processing time.
    NegativeProcessingTime { job: JobId, processing_time: i64 },
    /// The horizon, the latest release date plus the sum of the processing
    /// times, is not an `i64`.
    TimeRange,
    /// The lateness of `job` could leave the `i64` range.
    LatenessRange { job: JobId },
}

impl Display for JpsError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::LengthMismatch {
                release_dates,
                processing_times,
                due_dates,
            } => write!(
                formatter,
                "the jobs have {release_dates} release dates, {processing_times} processing times and \
                 {due_dates} due dates"
            ),
            Self::NegativeProcessingTime { job, processing_time } => write!(
                formatter,
                "job {} has the negative processing time {processing_time}",
                job.index()
            ),
            Self::TimeRange => write!(
                formatter,
                "the latest release date plus the total processing time is too large"
            ),
            Self::LatenessRange { job } => write!(formatter, "the lateness of job {} could overflow", job.index()),
        }
    }
}

impl Error for JpsError {}
