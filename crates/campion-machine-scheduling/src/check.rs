use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_core::{Direction, SolutionChecker};

use crate::model::{Instance, JobId, MachineId, Objective, Piece, Schedule};

/// Recomputes the objective of a schedule from the instance alone. This code
/// shares nothing with the solvers, so that a mistake in a solver cannot hide
/// here too.
///
/// The checks run in this order and report the first violation: each piece in
/// schedule order, then each job in id order, then each machine in id order,
/// then each precedence in the order the builder added them, and last the
/// range of the objective.
impl SolutionChecker for Instance {
    type Cost = i64;
    type Assignment = Schedule;
    type Violation = Violation;

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn recompute_cost(&self, schedule: &Schedule) -> Result<i64, Violation> {
        check_pieces(self, schedule)?;
        let spans = check_jobs(self, schedule)?;
        check_machines(self, schedule)?;
        check_precedences(self, &spans)?;
        objective_value(self, &spans)
    }
}

/// When a job first starts and when it completes.
#[derive(Debug, Clone, Copy)]
struct Span {
    start: i64,
    completion: i64,
}

/// Checks that each piece names a job and machine of the instance and runs
/// forwards from time 0 or later.
fn check_pieces(instance: &Instance, schedule: &[Piece]) -> Result<(), Violation> {
    for (
        piece,
        &Piece {
            machine,
            job,
            start,
            end,
        },
    ) in schedule.iter().enumerate()
    {
        if job.0 >= instance.job_count() {
            return Err(Violation::UnknownJob { piece });
        }
        if machine.0 >= instance.machine_count() {
            return Err(Violation::UnknownMachine { piece });
        }
        if start < 0 {
            return Err(Violation::NegativeStart { piece, start });
        }
        if end < start {
            return Err(Violation::ReversedPiece { piece, start, end });
        }
    }
    Ok(())
}

/// Checks the pieces of each job and returns the span of each job, in id
/// order. The pieces must already be checked.
fn check_jobs(instance: &Instance, schedule: &[Piece]) -> Result<Vec<Span>, Violation> {
    let mut pieces_by_job = vec![Vec::new(); instance.job_count()];
    for &piece in schedule {
        pieces_by_job[piece.job.0].push(piece);
    }
    pieces_by_job
        .into_iter()
        .enumerate()
        .map(|(index, pieces)| check_job(instance, JobId(index), pieces))
        .collect()
}

/// Checks the pieces of `job` and returns its span. A job with several pieces
/// needs preemption, positive pieces and no two pieces at once. The pieces
/// must together do the job's work, and the first must start no earlier than
/// the release date.
fn check_job(instance: &Instance, job: JobId, mut pieces: Vec<Piece>) -> Result<Span, Violation> {
    if pieces.is_empty() {
        return Err(Violation::UnscheduledJob { job });
    }
    let is_split = pieces.len() > 1;
    if is_split && !instance.allows_preemption() {
        return Err(Violation::PreemptionNotAllowed { job });
    }
    if is_split && pieces.iter().any(|piece| piece.start == piece.end) {
        return Err(Violation::EmptyPiece { job });
    }
    pieces.sort_unstable_by_key(|piece| (piece.start, piece.end));
    if let Some((_, later)) = first_overlap(&pieces) {
        return Err(Violation::JobOverlap { job, time: later.start });
    }

    // Preemption is only allowed where every machine takes p_j, so any
    // piece's machine gives the work that the job needs.
    let required = instance.duration(job, pieces[0].machine);
    // The pieces are disjoint intervals within [0, i64::MAX], so the sum of
    // their lengths cannot overflow.
    let done = pieces.iter().map(|piece| piece.end - piece.start).sum();
    if done != required {
        return Err(Violation::WrongWork { job, required, done });
    }

    let start = pieces[0].start;
    let release_date = instance.release_date(job);
    if start < release_date {
        return Err(Violation::StartBeforeRelease {
            job,
            start,
            release_date,
        });
    }
    let completion = pieces.iter().map(|piece| piece.end).max().expect("the job has a piece");
    Ok(Span { start, completion })
}

/// Returns the first pair of neighbours that overlap, earlier piece first, if
/// any do. The pieces must be positive and sorted by start. If any two
/// overlap, then so do two neighbours, and the first such pair overlaps from
/// the earliest time at which any two do: the start of its later piece.
fn first_overlap(pieces: &[Piece]) -> Option<(Piece, Piece)> {
    pieces
        .windows(2)
        .map(|pair| (pair[0], pair[1]))
        .find(|(earlier, later)| later.start < earlier.end)
}

/// Checks that no machine works on two pieces at once. Pieces of zero length
/// occupy no time.
fn check_machines(instance: &Instance, schedule: &[Piece]) -> Result<(), Violation> {
    let mut pieces_by_machine = vec![Vec::new(); instance.machine_count()];
    for &piece in schedule.iter().filter(|piece| piece.start < piece.end) {
        pieces_by_machine[piece.machine.0].push(piece);
    }
    for (index, mut pieces) in pieces_by_machine.into_iter().enumerate() {
        pieces.sort_unstable_by_key(|piece| (piece.start, piece.end, piece.job));
        if let Some((earlier, later)) = first_overlap(&pieces) {
            return Err(Violation::MachineOverlap {
                machine: MachineId(index),
                first: earlier.job,
                second: later.job,
                time: later.start,
            });
        }
    }
    Ok(())
}

/// Checks that every job starts no earlier than each of its predecessors
/// completes.
fn check_precedences(instance: &Instance, spans: &[Span]) -> Result<(), Violation> {
    for precedence in instance.precedences() {
        if spans[precedence.after.0].start < spans[precedence.before.0].completion {
            return Err(Violation::BrokenPrecedence {
                before: precedence.before,
                after: precedence.after,
            });
        }
    }
    Ok(())
}

/// Computes the objective from the completions with checked arithmetic, or 0
/// for an instance without jobs.
///
/// Completions and due dates are non-negative, so a lateness cannot overflow.
fn objective_value(instance: &Instance, spans: &[Span]) -> Result<i64, Violation> {
    let completion = |job: JobId| spans[job.0].completion;
    let lateness = |job: JobId| {
        let due_date = instance
            .due_date(job)
            .expect("the builder requires due dates for this objective");
        completion(job) - due_date
    };
    let is_late = |job: &JobId| lateness(*job) > 0;
    let jobs = (0..instance.job_count()).map(JobId);

    let value = match instance.objective() {
        Objective::Makespan => checked_max(jobs.map(|job| Some(completion(job)))),
        Objective::MaxLateness => checked_max(jobs.map(|job| Some(lateness(job)))),
        Objective::WeightedCompletion => checked_sum(jobs.map(|job| instance.weight(job).checked_mul(completion(job)))),
        Objective::LateJobs => i64::try_from(jobs.filter(is_late).count()).ok(),
        Objective::WeightedLateJobs => checked_sum(jobs.filter(is_late).map(|job| Some(instance.weight(job)))),
        Objective::WeightedTardiness => {
            checked_sum(jobs.map(|job| instance.weight(job).checked_mul(lateness(job).max(0))))
        }
        Objective::MaxCost => checked_max(jobs.map(|job| {
            let cost_function = instance
                .cost_function(job)
                .expect("the builder requires a due date or step table for the maximum cost");
            cost_function.at(completion(job))
        })),
    };
    value.filter(|&value| value < i64::MAX).ok_or(Violation::CostOutOfRange)
}

/// Returns the sum of the terms, or `None` if a term is `None` or the sum
/// overflows.
fn checked_sum(mut terms: impl Iterator<Item = Option<i64>>) -> Option<i64> {
    terms.try_fold(0_i64, |sum, term| sum.checked_add(term?))
}

/// Returns the largest value, 0 if there is none, or `None` if a value is
/// `None`.
fn checked_max(mut values: impl Iterator<Item = Option<i64>>) -> Option<i64> {
    let largest = values.try_fold(None, |largest: Option<i64>, value| Some(largest.max(Some(value?))))?;
    Some(largest.unwrap_or(0))
}

/// The reason a schedule is not a solution of an [`Instance`]. A `piece` is
/// the position of a piece in the schedule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Violation {
    /// The piece names a job that the instance does not have.
    UnknownJob { piece: usize },
    /// The piece names a machine that the instance does not have.
    UnknownMachine { piece: usize },
    /// The piece starts before time 0.
    NegativeStart { piece: usize, start: i64 },
    /// The piece ends before it starts.
    ReversedPiece { piece: usize, start: i64, end: i64 },
    /// The job has no piece.
    UnscheduledJob { job: JobId },
    /// The job has several pieces, but the instance does not allow preemption.
    PreemptionNotAllowed { job: JobId },
    /// The job has several pieces, and one of them is empty.
    EmptyPiece { job: JobId },
    /// Two pieces of the job overlap from `time`, so it runs twice at once.
    JobOverlap { job: JobId, time: i64 },
    /// The job's pieces do `done` units of work where the job needs
    /// `required`: its duration on the piece's machine without preemption, or
    /// its processing time in total with preemption.
    WrongWork { job: JobId, required: i64, done: i64 },
    /// The job starts before its release date.
    StartBeforeRelease { job: JobId, start: i64, release_date: i64 },
    /// The machine works on pieces of `first` and `second` at once from
    /// `time`.
    MachineOverlap {
        machine: MachineId,
        first: JobId,
        second: JobId,
        time: i64,
    },
    /// The job `after` starts before its predecessor `before` completes.
    BrokenPrecedence { before: JobId, after: JobId },
    /// The objective value reaches `i64::MAX`, the infinite cost.
    CostOutOfRange,
}

impl Display for Violation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownJob { piece } => write!(formatter, "piece {piece} names a job that does not exist"),
            Self::UnknownMachine { piece } => {
                write!(formatter, "piece {piece} names a machine that does not exist")
            }
            Self::NegativeStart { piece, start } => write!(formatter, "piece {piece} starts at {start}, before 0"),
            Self::ReversedPiece { piece, start, end } => {
                write!(formatter, "piece {piece} ends at {end}, before its start {start}")
            }
            Self::UnscheduledJob { job } => write!(formatter, "job {} has no piece", job.index()),
            Self::PreemptionNotAllowed { job } => write!(
                formatter,
                "job {} has several pieces, but preemption is not allowed",
                job.index()
            ),
            Self::EmptyPiece { job } => write!(formatter, "job {} has an empty piece among several", job.index()),
            Self::JobOverlap { job, time } => {
                write!(formatter, "job {} runs twice at once from time {time}", job.index())
            }
            Self::WrongWork { job, required, done } => write!(
                formatter,
                "job {} gets {done} units of work but needs {required}",
                job.index()
            ),
            Self::StartBeforeRelease {
                job,
                start,
                release_date,
            } => write!(
                formatter,
                "job {} starts at {start}, before its release date {release_date}",
                job.index()
            ),
            Self::MachineOverlap {
                machine,
                first,
                second,
                time,
            } => write!(
                formatter,
                "machine {} works on jobs {} and {} at once from time {time}",
                machine.index(),
                first.index(),
                second.index()
            ),
            Self::BrokenPrecedence { before, after } => write!(
                formatter,
                "job {} starts before its predecessor {} completes",
                after.index(),
                before.index()
            ),
            Self::CostOutOfRange => write!(formatter, "the objective value is too large to represent"),
        }
    }
}

impl Error for Violation {}
