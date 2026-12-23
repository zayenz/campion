//! Giffler and Thompson's algorithm for J‖Cmax with dispatching rules.
//!
//! ```
//! use campion_core::{Solution, SolutionChecker};
//! use campion_shop_scheduling::giffler_thompson::{self, Rule};
//! use campion_shop_scheduling::{Instance, MachineId, OperationId, Shop, Visit};
//!
//! let visit = |machine, processing_time| Visit { machine: MachineId::new(machine), processing_time };
//! let mut builder = Instance::builder(Shop::Job, 2);
//! builder.add_job(&[visit(0, 3), visit(1, 2)])?; // operations 0 and 1
//! builder.add_job(&[visit(1, 4), visit(0, 1)])?; // operations 2 and 3
//! let instance = builder.build()?;
//!
//! let schedule = giffler_thompson::solve(&instance, Rule::Mwkr)?;
//! let ids = |operations: [usize; 2]| operations.map(OperationId::new).to_vec();
//! assert_eq!(schedule.selection.machine_orders, [ids([0, 3]), ids([2, 1])]);
//! assert_eq!(schedule.makespan, 6);
//! // Machine 1 carries 6 units of work, so the schedule is optimal.
//! assert_eq!(schedule.lower_bound, 6);
//! let solution = Solution::new(schedule.selection, schedule.makespan).unwrap();
//! assert_eq!(instance.check(&solution), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # The algorithm
//!
//! The algorithm schedules one operation per step, appending it to its
//! machine's order. The schedulable operations are each job's first
//! unscheduled one. Operation o can start at es(o), the later of its job's and
//! its machine's last completion, and complete at ec(o) = es(o) + p(o). A step
//!
//! 1. picks the schedulable operation o* of least ec and its machine M, ties
//!    to an operation of positive length and then to the lowest operation id;
//! 2. forms the conflict set: o* and every schedulable operation on M with
//!    es(o) < ec(o*);
//! 3. schedules the operation of the conflict set that the [`Rule`] prefers,
//!    ties to the lowest operation id, at its es.
//!
//! Each step scans the n jobs, so a schedule of N operations takes O(N·n)
//! time. Every start is the earliest that the job and machine orders allow,
//! so the start times are those of the semi-active schedule of the selection,
//! which the instance's checker recomputes.
//!
//! The schedule is also active: no operation can start earlier without
//! delaying another. No unscheduled operation can complete before ec(o*), and
//! the scheduled one starts before that, so none fits in the gap ahead of it.
//! Giffler and Thompson (Operations Research 8, 1960) introduced the scheme.
//!
//! Operations of zero length need two additions. One picked as o* has
//! es(o*) = ec(o*), so step 2 adds it to the conflict set by name. It starts
//! at ec(o*), so an operation of positive length that completes then would fit
//! ahead of it; step 1 picks the longer one instead.
//!
//! # Lower bound and outcome
//!
//! The schedule carries [`makespan_lower_bound`], the larger of the longest
//! job and the largest machine load. The algorithm is a heuristic, so
//! [`into_outcome`](Schedule::into_outcome) proves the schedule optimal
//! only when its makespan meets the bound.

use campion_core::{Outcome, Solution};

use crate::bound::makespan_lower_bound;
use crate::class::{ClassError, refuse_open_shop};
use crate::model::{Instance, JobId, OperationId, Selection};

/// A dispatching rule, which picks the operation to schedule from the
/// conflict set. Ties go to the lowest operation id, and so to the lowest job
/// id, since the conflict set holds one operation per job.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Rule {
    /// Shortest processing time: the operation of least processing time.
    Spt,
    /// Longest processing time: the operation of greatest processing time.
    Lpt,
    /// Most work remaining: the operation whose job has the greatest sum of
    /// processing times left to schedule, its own included. This is the
    /// default.
    #[default]
    Mwkr,
    /// Least work remaining: the operation whose job has the least sum of
    /// processing times left to schedule, its own included.
    Lwkr,
}

impl Rule {
    /// Every rule, in declaration order.
    pub const ALL: [Rule; 4] = [Rule::Spt, Rule::Lpt, Rule::Mwkr, Rule::Lwkr];

    /// Returns the rule's lower-case name, such as `mwkr`, which run records
    /// use.
    pub fn name(self) -> &'static str {
        match self {
            Rule::Spt => "spt",
            Rule::Lpt => "lpt",
            Rule::Mwkr => "mwkr",
            Rule::Lwkr => "lwkr",
        }
    }
}

/// The schedule that [`solve`] builds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Schedule {
    /// The machine orders, as a solution that the instance's checker takes.
    pub selection: Selection,
    /// The makespan of the semi-active schedule of `selection`.
    pub makespan: i64,
    /// The instance's [`makespan_lower_bound`], which no schedule can beat.
    pub lower_bound: i64,
}

impl Schedule {
    /// Returns the schedule as an outcome: optimal when the makespan meets
    /// the lower bound, which proves it, and feasible with the bound
    /// otherwise.
    pub fn into_outcome(self) -> Outcome<i64, Selection> {
        let solution = Solution::new(self.selection, self.makespan).expect("a makespan is finite");
        if self.makespan == self.lower_bound {
            Outcome::Optimal { solution, witness: () }
        } else {
            Outcome::Feasible {
                solution,
                bound: Some(self.lower_bound.into()),
            }
        }
    }
}

/// Builds a schedule of a flow or job shop under `rule`, as [the
/// module](self) describes. A flow shop is a job shop whose routes all follow
/// machine id order.
///
/// Returns a [`ClassError`] for an open shop, whose job orders the algorithm
/// does not choose.
pub fn solve(instance: &Instance, rule: Rule) -> Result<Schedule, ClassError> {
    refuse_open_shop(instance)?;
    let mut state = Dispatch::new(instance);
    for _ in 0..instance.operation_count() {
        let operation = state.next_operation(rule);
        state.schedule(operation);
    }
    Ok(Schedule {
        lower_bound: makespan_lower_bound(instance),
        makespan: state.machine_completions.iter().copied().max().unwrap_or(0),
        selection: Selection {
            machine_orders: state.machine_orders,
            job_orders: None,
        },
    })
}

/// The partial schedule of [`solve`]. A job's operations are contiguous and
/// in route order, so its first unscheduled operation is the one after its
/// last scheduled one.
struct Dispatch<'a> {
    instance: &'a Instance,
    /// Each job's first unscheduled operation, `None` once the job is done.
    next: Vec<Option<OperationId>>,
    job_completions: Vec<i64>,
    /// Each job's processing time left to schedule.
    remaining_work: Vec<i64>,
    machine_completions: Vec<i64>,
    machine_orders: Vec<Vec<OperationId>>,
}

impl<'a> Dispatch<'a> {
    fn new(instance: &'a Instance) -> Self {
        let jobs = (0..instance.job_count()).map(JobId::new);
        Self {
            instance,
            next: jobs.clone().map(|job| instance.job_operations(job).next()).collect(),
            job_completions: vec![0; instance.job_count()],
            remaining_work: jobs.map(|job| job_length(instance, job)).collect(),
            machine_completions: vec![0; instance.machine_count()],
            machine_orders: vec![Vec::new(); instance.machine_count()],
        }
    }

    /// Returns the operation of the conflict set that `rule` prefers.
    ///
    /// # Panics
    ///
    /// Panics if every operation is scheduled.
    fn next_operation(&self, rule: Rule) -> OperationId {
        let schedulable = || self.next.iter().flatten().copied();
        let first = schedulable()
            .min_by_key(|&operation| {
                let is_empty = self.processing_time(operation) == 0;
                (self.earliest_completion(operation), is_empty, operation)
            })
            .expect("an operation remains");
        let machine = self.instance.operation(first).machine;
        let first_completion = self.earliest_completion(first);
        schedulable()
            .filter(|&operation| {
                operation == first
                    || (self.instance.operation(operation).machine == machine
                        && self.earliest_start(operation) < first_completion)
            })
            .min_by_key(|&operation| (self.priority(rule, operation), operation))
            .expect("the conflict set holds the first completing operation")
    }

    /// Returns the key that `rule` minimises. Times are non-negative, so a
    /// negation cannot overflow.
    fn priority(&self, rule: Rule, operation: OperationId) -> i64 {
        let remaining_work = || self.remaining_work[self.instance.operation(operation).job.index()];
        match rule {
            Rule::Spt => self.processing_time(operation),
            Rule::Lpt => -self.processing_time(operation),
            Rule::Mwkr => -remaining_work(),
            Rule::Lwkr => remaining_work(),
        }
    }

    /// Starts `operation`, a schedulable one, at its earliest start.
    fn schedule(&mut self, operation: OperationId) {
        let completion = self.earliest_completion(operation);
        let job = self.instance.operation(operation).job.index();
        let machine = self.instance.operation(operation).machine.index();
        self.job_completions[job] = completion;
        self.machine_completions[machine] = completion;
        self.remaining_work[job] -= self.processing_time(operation);
        self.machine_orders[machine].push(operation);
        let following = operation.index() + 1;
        self.next[job] = (following < self.instance.job_starts[job + 1]).then_some(OperationId::new(following));
    }

    fn earliest_start(&self, operation: OperationId) -> i64 {
        let operation = self.instance.operation(operation);
        self.job_completions[operation.job.index()].max(self.machine_completions[operation.machine.index()])
    }

    fn earliest_completion(&self, operation: OperationId) -> i64 {
        // A sum of processing times stays below i64::MAX, as the builder
        // ensures, so no completion overflows.
        self.earliest_start(operation) + self.processing_time(operation)
    }

    fn processing_time(&self, operation: OperationId) -> i64 {
        self.instance.operation(operation).processing_time
    }
}

/// Returns the sum of `job`'s processing times.
fn job_length(instance: &Instance, job: JobId) -> i64 {
    instance
        .job_operations(job)
        .map(|operation| instance.operation(operation).processing_time)
        .sum()
}
