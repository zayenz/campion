//! The family's oracle, which the exact algorithms are compared with on small
//! instances.
//!
//! [`solve`] tries every job order, and on several machines every machine
//! assignment, so it serves on small non-preemptive instances only:
//!
//! ```
//! use campion_core::{Limits, Status};
//! use campion_machine_scheduling::{Instance, Machines, Objective, brute_force};
//!
//! let mut builder = Instance::builder(Machines::Single, Objective::WeightedCompletion);
//! let long = builder.add_job(3)?;
//! builder.add_job(1)?;
//! builder.set_weight(long, 2)?;
//! let instance = builder.build()?;
//!
//! // The short job first costs 1·1 + 2·4 = 9, the long one first 2·3 + 1·4 = 10.
//! let report = brute_force::solve(&instance, Limits::default())?;
//! assert_eq!(report.outcome.status(), Status::Optimal);
//! assert_eq!(report.outcome.solution().unwrap().cost(), 9);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::mem;
use std::ops::ControlFlow;
use std::time::Instant;

use campion_core::{Limits, Outcome, Report, Solution, Statistics};

use crate::model::{Instance, JobId, MachineId, Objective, Piece, Schedule};

/// The most schedules [`solve`] agrees to enumerate, counted as n!·mⁿ for n
/// jobs on m machines. At this size a solve takes seconds.
pub const MAX_SCHEDULES: u64 = 1 << 26;

/// Finds a schedule of least objective value by trying every order of the
/// jobs that the precedences allow, and on several machines every assignment
/// of the jobs to machines.
///
/// Each order is scheduled semi-actively: in turn, each job starts as early as
/// its release date, its predecessors and its machine allow, after the jobs
/// before it on that machine. Ordering the jobs of an optimal schedule by
/// start, then completion, gives such an order whose semi-active schedule
/// completes no job later, so for the model's regular objectives the
/// enumeration reaches an optimum.
///
/// The schedule has one piece per job, in job order. Among equal costs the
/// solver keeps the schedule it reaches first: it fills each position of the
/// order with the jobs in id order, and each job with the machines in id
/// order. Each complete schedule tried counts as one search node.
///
/// If `limits` stop the solve before the last schedule, the outcome is
/// [`Outcome::Feasible`] with the best schedule so far, or
/// [`Outcome::Unknown`] if it tried none.
///
/// Returns [`BruteForceError::PreemptionAllowed`] for a preemptive instance,
/// and [`BruteForceError::TooManySchedules`] without searching if n!·mⁿ is
/// above [`MAX_SCHEDULES`].
pub fn solve(instance: &Instance, limits: Limits) -> Result<Report<i64, Schedule>, BruteForceError> {
    if instance.allows_preemption() {
        return Err(BruteForceError::PreemptionAllowed);
    }
    refuse_too_many_schedules(instance)?;

    let mut search = Search::new(instance, limits);
    let tried_all = search.extend().is_continue();
    search.statistics.elapsed = search.start.elapsed();

    // The precedences are acyclic, so a full enumeration tries at least one
    // schedule.
    let outcome = match (search.best, tried_all) {
        (Some(solution), true) => Outcome::Optimal(solution),
        (Some(solution), false) => Outcome::Feasible {
            solution,
            lower_bound: None,
        },
        (None, _) => Outcome::Unknown { lower_bound: None },
    };
    Ok(Report {
        outcome,
        statistics: search.statistics,
    })
}

/// The reason [`solve`] refused an instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BruteForceError {
    /// The instance allows preemption, which the oracle does not enumerate.
    PreemptionAllowed,
    /// The instance has more than [`MAX_SCHEDULES`] schedules to enumerate.
    TooManySchedules,
}

impl Display for BruteForceError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::PreemptionAllowed => write!(formatter, "the brute-force oracle does not allow preemption"),
            Self::TooManySchedules => write!(
                formatter,
                "the instance has more than {MAX_SCHEDULES} schedules to enumerate"
            ),
        }
    }
}

impl Error for BruteForceError {}

fn refuse_too_many_schedules(instance: &Instance) -> Result<(), BruteForceError> {
    let machines = instance.machine_count() as u64;
    let mut schedules: u64 = 1;
    for jobs in 1..=instance.job_count() as u64 {
        schedules = schedules
            .checked_mul(jobs)
            .and_then(|product| product.checked_mul(machines))
            .filter(|&product| product <= MAX_SCHEDULES)
            .ok_or(BruteForceError::TooManySchedules)?;
    }
    Ok(())
}

/// The depth-first enumeration of job orders and machine assignments. The
/// jobs placed so far form a prefix of the order, scheduled semi-actively.
struct Search<'a> {
    instance: &'a Instance,
    limits: Limits,
    start: Instant,
    statistics: Statistics,
    predecessors: Vec<Vec<JobId>>,
    successors: Vec<Vec<JobId>>,
    /// Per job, how many of its predecessors are not yet placed.
    unplaced_predecessor_counts: Vec<usize>,
    is_placed: Vec<bool>,
    /// Per job, its completion. Only the entries of placed jobs are current.
    completions: Vec<i64>,
    /// Per machine, the completion of the last job placed on it.
    machine_free_times: Vec<i64>,
    /// The pieces of the placed jobs, in the order they were placed.
    pieces: Schedule,
    best: Option<Solution<i64, Schedule>>,
}

impl<'a> Search<'a> {
    fn new(instance: &'a Instance, limits: Limits) -> Self {
        let jobs = instance.job_count();
        let mut predecessors = vec![Vec::new(); jobs];
        let mut successors = vec![Vec::new(); jobs];
        for precedence in instance.precedences() {
            predecessors[precedence.after.index()].push(precedence.before);
            successors[precedence.before.index()].push(precedence.after);
        }
        Self {
            instance,
            limits,
            start: Instant::now(),
            statistics: Statistics::default(),
            unplaced_predecessor_counts: predecessors.iter().map(Vec::len).collect(),
            predecessors,
            successors,
            is_placed: vec![false; jobs],
            completions: vec![0; jobs],
            machine_free_times: vec![0; instance.machine_count()],
            pieces: Vec::with_capacity(jobs),
            best: None,
        }
    }

    /// Tries every completion of the current prefix, or breaks when the limits
    /// are reached.
    fn extend(&mut self) -> ControlFlow<()> {
        if self.pieces.len() == self.instance.job_count() {
            return self.record_schedule();
        }
        for index in 0..self.instance.job_count() {
            if self.is_placed[index] || self.unplaced_predecessor_counts[index] > 0 {
                continue;
            }
            for machine in (0..self.instance.machine_count()).map(MachineId::new) {
                let previous_free_time = self.place(JobId::new(index), machine);
                let flow = self.extend();
                self.unplace(JobId::new(index), machine, previous_free_time);
                flow?;
            }
        }
        ControlFlow::Continue(())
    }

    /// Places `job` next on `machine`, as early as it can start, and returns
    /// the machine's previous free time for [`unplace`](Self::unplace).
    fn place(&mut self, job: JobId, machine: MachineId) -> i64 {
        let predecessors_done = self.predecessors[job.index()]
            .iter()
            .map(|predecessor| self.completions[predecessor.index()])
            .max()
            .unwrap_or(0);
        let start = self
            .instance
            .release_date(job)
            .max(predecessors_done)
            .max(self.machine_free_times[machine.index()]);
        // Each start is at most the largest release date plus the durations
        // placed before, so every end stays within the builder's horizon.
        let end = start + self.instance.duration(job, machine);
        self.completions[job.index()] = end;
        self.is_placed[job.index()] = true;
        for successor in &self.successors[job.index()] {
            self.unplaced_predecessor_counts[successor.index()] -= 1;
        }
        self.pieces.push(Piece {
            machine,
            job,
            start,
            end,
        });
        mem::replace(&mut self.machine_free_times[machine.index()], end)
    }

    /// Undoes the [`place`](Self::place) of `job` on `machine`, which must be
    /// the last placement.
    fn unplace(&mut self, job: JobId, machine: MachineId, previous_free_time: i64) {
        self.pieces.pop();
        self.is_placed[job.index()] = false;
        for successor in &self.successors[job.index()] {
            self.unplaced_predecessor_counts[successor.index()] += 1;
        }
        self.machine_free_times[machine.index()] = previous_free_time;
    }

    /// Counts the complete schedule as a node and keeps it if it is the best
    /// so far, or breaks if the limits are already reached.
    fn record_schedule(&mut self) -> ControlFlow<()> {
        self.statistics.elapsed = self.start.elapsed();
        if self.limits.is_reached_by(&self.statistics) {
            return ControlFlow::Break(());
        }
        self.statistics.nodes += 1;
        let cost = objective_value(self.instance, &self.completions);
        if self.best.as_ref().is_none_or(|best| cost < best.cost()) {
            let mut schedule = self.pieces.clone();
            schedule.sort_unstable_by_key(|piece| piece.job);
            self.best = Some(Solution::new(schedule, cost).expect("the builder keeps every objective value finite"));
        }
        ControlFlow::Continue(())
    }
}

/// Computes the objective from the completion of every job, or 0 without
/// jobs. It shares no code with the checker, which recomputes it on its own.
///
/// The builder keeps the objective of every schedule that completes by its
/// horizon below `i64::MAX` without overflow, and semi-active schedules do.
fn objective_value(instance: &Instance, completions: &[i64]) -> i64 {
    let jobs = (0..instance.job_count()).map(JobId::new);
    let completion = |job: JobId| completions[job.index()];
    let lateness = |job: JobId| {
        let due_date = instance
            .due_date(job)
            .expect("the builder requires due dates for this objective");
        completion(job) - due_date
    };
    let is_late = |job: &JobId| lateness(*job) > 0;
    match instance.objective() {
        Objective::Makespan => jobs.map(completion).max().unwrap_or(0),
        Objective::MaxLateness => jobs.map(lateness).max().unwrap_or(0),
        Objective::WeightedCompletion => jobs.map(|job| instance.weight(job) * completion(job)).sum(),
        Objective::LateJobs => jobs.filter(is_late).count() as i64,
        Objective::WeightedLateJobs => jobs.filter(is_late).map(|job| instance.weight(job)).sum(),
        Objective::WeightedTardiness => jobs.map(|job| instance.weight(job) * lateness(job).max(0)).sum(),
        Objective::MaxCost => jobs
            .map(|job| {
                let cost_function = instance
                    .cost_function(job)
                    .expect("the builder requires a due date or step table for the maximum cost");
                cost_function
                    .at(completion(job))
                    .expect("the builder keeps every cost within the horizon in range")
            })
            .max()
            .unwrap_or(0),
    }
}
