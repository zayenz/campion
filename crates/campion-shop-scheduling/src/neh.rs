//! The NEH heuristic for F|prmu|Cmax, with Taillard's acceleration of the
//! insertion step.
//!
//! ```
//! use campion_core::{Solution, SolutionChecker};
//! use campion_shop_scheduling::{Instance, JobId, MachineId, Shop, Visit, makespan_lower_bound, neh};
//!
//! let mut builder = Instance::builder(Shop::Flow, 3);
//! for times in [[3, 4, 2], [1, 5, 4], [4, 1, 3]] {
//!     let visits: Vec<Visit> = (0..3)
//!         .map(|machine| Visit { machine: MachineId::new(machine), processing_time: times[machine] })
//!         .collect();
//!     builder.add_job(&visits)?;
//! }
//! let instance = builder.build()?;
//!
//! let schedule = neh::solve(&instance)?;
//! // Job 2 makes 15 both between jobs 1 and 0 and after them, so it takes
//! // the first of the two positions.
//! assert_eq!(schedule.order, [JobId::new(1), JobId::new(2), JobId::new(0)]);
//! assert_eq!(schedule.makespan, 15);
//! assert!(makespan_lower_bound(&instance) <= schedule.makespan);
//! let solution = Solution::new(schedule.selection, schedule.makespan).unwrap();
//! assert_eq!(instance.check(&solution), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use std::cmp::Reverse;

use crate::class::{ClassError, refuse_other_shop};
use crate::model::{Instance, JobId, Shop};
use crate::permutation::{PermutationSchedule, schedule_permutation};

/// Builds a permutation schedule of a flow shop with the NEH heuristic of
/// Nawaz, Enscore and Ham (1983).
///
/// NEH orders the jobs by non-increasing total processing time, ties by job
/// id. It takes the jobs in that order and inserts each into the partial
/// sequence at the position that gives the partial sequence the smallest
/// makespan, the first such position when several tie. Taillard's
/// acceleration (1990) evaluates all k + 1 positions of an insertion into k
/// jobs in O(km) time on m machines, so the heuristic takes O(n²m) time for n
/// jobs.
///
/// The schedule need not be optimal. [`makespan_lower_bound`] gives a bound
/// on the optimum, and a makespan equal to it proves the schedule optimal.
///
/// Returns a [`ClassError`] unless the instance is a flow shop.
///
/// [`makespan_lower_bound`]: crate::makespan_lower_bound
pub fn solve(instance: &Instance) -> Result<PermutationSchedule, ClassError> {
    refuse_other_shop(instance, Shop::Flow)?;
    let times = Times::new(instance);
    let mut insertion = Insertion::default();
    let mut sequence: Vec<usize> = Vec::with_capacity(times.job_count);
    for job in initial_order(&times) {
        let position = insertion.best_position(&times, &sequence, job);
        sequence.insert(position, job);
    }
    Ok(schedule_permutation(
        instance,
        sequence.into_iter().map(JobId::new).collect(),
    ))
}

/// The processing times of a flow shop, one row of machine times per job.
struct Times {
    job_count: usize,
    machine_count: usize,
    /// The time of job j on machine i at `j * machine_count + i`.
    rows: Vec<i64>,
}

impl Times {
    fn new(instance: &Instance) -> Self {
        // A flow-shop job visits every machine in id order, and the operations
        // of a job are contiguous, so the operations in id order are the rows.
        let rows = instance
            .operations
            .iter()
            .map(|operation| operation.processing_time)
            .collect();
        Self {
            job_count: instance.job_count(),
            machine_count: instance.machine_count(),
            rows,
        }
    }

    /// Returns the times of `job` on the machines in id order.
    fn of(&self, job: usize) -> &[i64] {
        &self.rows[job * self.machine_count..(job + 1) * self.machine_count]
    }
}

/// Returns the jobs in non-increasing order of total processing time, ties by
/// job id.
fn initial_order(times: &Times) -> Vec<usize> {
    let mut jobs: Vec<usize> = (0..times.job_count).collect();
    jobs.sort_by_key(|&job| (Reverse(times.of(job).iter().sum::<i64>()), job));
    jobs
}

/// The heads and tails of a partial sequence, which Taillard's acceleration
/// computes once per insertion. The buffers are reused between insertions.
#[derive(Default)]
struct Insertion {
    /// The completion of the job at position k on machine i, at
    /// `k * machine_count + i`.
    heads: Vec<i64>,
    /// The time from the start of the job at position k on machine i to the
    /// end of the partial schedule, at `k * machine_count + i`.
    tails: Vec<i64>,
}

impl Insertion {
    /// Returns the position in `sequence` at which inserting `job` gives the
    /// smallest makespan, the first such position when several tie.
    ///
    /// Inserted at position k, the job completes on machine i at
    /// f(k, i) = max(f(k, i − 1), heads(k − 1, i)) + p(job, i), and the
    /// makespan is the largest f(k, i) + tails(k, i), where the job formerly
    /// at position k now follows. Heads before the first position and tails
    /// after the last are 0.
    fn best_position(&mut self, times: &Times, sequence: &[usize], job: usize) -> usize {
        self.compute_heads_and_tails(times, sequence);
        let machine_count = times.machine_count;
        let job_times = times.of(job);
        let mut best_position = 0;
        let mut best_makespan = i64::MAX;
        for position in 0..=sequence.len() {
            let heads_before = position
                .checked_sub(1)
                .map(|before| &self.heads[before * machine_count..position * machine_count]);
            let tails_after = (position < sequence.len())
                .then(|| &self.tails[position * machine_count..(position + 1) * machine_count]);
            let mut completion = 0;
            let mut makespan = 0;
            for (machine, &time) in job_times.iter().enumerate() {
                let machine_free = heads_before.map_or(0, |heads| heads[machine]);
                completion = completion.max(machine_free) + time;
                makespan = makespan.max(completion + tails_after.map_or(0, |tails| tails[machine]));
            }
            if makespan < best_makespan {
                best_position = position;
                best_makespan = makespan;
            }
        }
        best_position
    }

    /// Computes the heads and tails of `sequence`.
    fn compute_heads_and_tails(&mut self, times: &Times, sequence: &[usize]) {
        let machine_count = times.machine_count;
        let cells = sequence.len() * machine_count;
        self.heads.clear();
        self.heads.resize(cells, 0);
        self.tails.clear();
        self.tails.resize(cells, 0);
        // A head or a tail is the length of a path that passes each operation
        // at most once, and the builder keeps the sum of all processing times
        // below i64::MAX.
        for (position, &job) in sequence.iter().enumerate() {
            for (machine, &time) in times.of(job).iter().enumerate() {
                let cell = position * machine_count + machine;
                let previous_job = if position > 0 {
                    self.heads[cell - machine_count]
                } else {
                    0
                };
                let previous_machine = if machine > 0 { self.heads[cell - 1] } else { 0 };
                self.heads[cell] = previous_job.max(previous_machine) + time;
            }
        }
        for (position, &job) in sequence.iter().enumerate().rev() {
            for (machine, &time) in times.of(job).iter().enumerate().rev() {
                let cell = position * machine_count + machine;
                let next_job = if position + 1 < sequence.len() {
                    self.tails[cell + machine_count]
                } else {
                    0
                };
                let next_machine = if machine + 1 < machine_count {
                    self.tails[cell + 1]
                } else {
                    0
                };
                self.tails[cell] = next_job.max(next_machine) + time;
            }
        }
    }
}
