use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_core::{Direction, SolutionChecker};

use crate::model::{Instance, JobId, MachineId, Operation, OperationId, Selection, Shop};

/// Recomputes the makespan of a selection from the instance alone. This code
/// shares nothing with the solvers or the disjunctive-graph evaluator, so
/// that each checks the other.
///
/// The checks run in this order and report the first violation: the number of
/// machine orders, the job orders the shop needs and their number, each
/// machine order in machine id order, each job order in job id order, and
/// last the orders together for a cycle.
impl SolutionChecker for Instance {
    type Cost = i64;
    type Assignment = Selection;
    type Violation = Violation;

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn recompute_cost(&self, selection: &Selection) -> Result<i64, Violation> {
        let starts = self.start_times(selection)?;
        let completions = self
            .operations
            .iter()
            .zip(starts)
            .map(|(operation, start)| start + operation.processing_time);
        Ok(completions.max().unwrap_or(0))
    }
}

impl Instance {
    /// Returns the semi-active start time of each operation, indexed by
    /// operation id: each operation starts as soon as its job and machine
    /// predecessors have completed, from time 0. Reports the first violation
    /// in the order that [`SolutionChecker`] documents for `Instance`.
    pub fn start_times(&self, selection: &Selection) -> Result<Vec<i64>, Violation> {
        self.check_order_counts(selection)?;
        self.check_machine_orders(&selection.machine_orders)?;
        if let Some(job_orders) = &selection.job_orders {
            self.check_job_orders(job_orders)?;
        }
        let predecessors = Predecessors::new(self, selection);
        earliest_starts(self, &predecessors)
    }

    /// Checks that there is one machine order per machine, and job orders,
    /// one per job, exactly in an open shop.
    fn check_order_counts(&self, selection: &Selection) -> Result<(), Violation> {
        let found = selection.machine_orders.len();
        if found != self.machine_count {
            return Err(Violation::MachineOrderCount {
                expected: self.machine_count,
                found,
            });
        }
        match (self.shop, &selection.job_orders) {
            (Shop::Open, None) => Err(Violation::MissingJobOrders),
            (Shop::Open, Some(job_orders)) if job_orders.len() != self.job_count() => Err(Violation::JobOrderCount {
                expected: self.job_count(),
                found: job_orders.len(),
            }),
            (Shop::Open, Some(_)) | (Shop::Flow | Shop::Job, None) => Ok(()),
            (Shop::Flow | Shop::Job, Some(_)) => Err(Violation::UnexpectedJobOrders),
        }
    }

    fn check_machine_orders(&self, machine_orders: &[Vec<OperationId>]) -> Result<(), Violation> {
        let mut machine_operations = vec![Vec::new(); self.machine_count];
        for (index, operation) in self.operations.iter().enumerate() {
            machine_operations[operation.machine.0].push(OperationId(index));
        }
        let mut is_ordered = vec![false; self.operation_count()];
        for (index, sequence) in machine_orders.iter().enumerate() {
            let members = machine_operations[index].iter().copied();
            self.check_order(Order::Machine(MachineId(index)), sequence, members, &mut is_ordered)?;
        }
        Ok(())
    }

    fn check_job_orders(&self, job_orders: &[Vec<OperationId>]) -> Result<(), Violation> {
        let mut is_ordered = vec![false; self.operation_count()];
        for (index, sequence) in job_orders.iter().enumerate() {
            let job = JobId(index);
            self.check_order(Order::Job(job), sequence, self.job_operations(job), &mut is_ordered)?;
        }
        Ok(())
    }

    /// Checks that `sequence` names each of `members`, the operations that
    /// `order` must hold in ascending id order, exactly once. Marks them in
    /// `is_ordered`, which the other orders of the same kind share: each
    /// operation belongs to one of them only.
    fn check_order(
        &self,
        order: Order,
        sequence: &[OperationId],
        mut members: impl ExactSizeIterator<Item = OperationId>,
        is_ordered: &mut [bool],
    ) -> Result<(), Violation> {
        for &operation in sequence {
            let Some(named) = self.operations.get(operation.0) else {
                return Err(Violation::UnknownOperation { order, operation });
            };
            if !order.holds(named) {
                return Err(Violation::MisplacedOperation { order, operation });
            }
            if std::mem::replace(&mut is_ordered[operation.0], true) {
                return Err(Violation::RepeatedOperation { order, operation });
            }
        }
        // The sequence names distinct members only, so it lacks one exactly
        // when it is shorter.
        if sequence.len() < members.len() {
            let operation = members
                .find(|operation| !is_ordered[operation.0])
                .expect("a shorter sequence lacks a member");
            return Err(Violation::MissingOperation { order, operation });
        }
        Ok(())
    }
}

/// Each operation's predecessor along its job and along its machine, from
/// validated orders. Successors are the same arcs, read forwards.
struct Predecessors {
    job: Vec<Option<usize>>,
    machine: Vec<Option<usize>>,
}

impl Predecessors {
    /// Reads the job arcs from the routes in a flow or job shop and from the
    /// job orders in an open shop, and the machine arcs from the machine
    /// orders.
    fn new(instance: &Instance, selection: &Selection) -> Self {
        let operations = &instance.operations;
        let job = match &selection.job_orders {
            Some(job_orders) => predecessors_in(job_orders, operations.len()),
            // A job's operations are contiguous, in route order.
            None => (0..operations.len())
                .map(|operation| {
                    let follows_route = operation > 0 && operations[operation - 1].job == operations[operation].job;
                    follows_route.then(|| operation - 1)
                })
                .collect(),
        };
        let machine = predecessors_in(&selection.machine_orders, operations.len());
        Self { job, machine }
    }

    /// Returns the job and machine predecessors of `operation`.
    fn of(&self, operation: usize) -> impl Iterator<Item = usize> {
        self.job[operation].into_iter().chain(self.machine[operation])
    }
}

/// Returns each operation's predecessor in the one sequence that names it.
fn predecessors_in(sequences: &[Vec<OperationId>], operation_count: usize) -> Vec<Option<usize>> {
    let mut predecessors = vec![None; operation_count];
    for pair in sequences.iter().flat_map(|sequence| sequence.windows(2)) {
        predecessors[pair[1].0] = Some(pair[0].0);
    }
    predecessors
}

/// Computes each operation's earliest start, the length of the longest path
/// to it, in Kahn's topological order, or reports a cycle that stops the
/// order.
fn earliest_starts(instance: &Instance, predecessors: &Predecessors) -> Result<Vec<i64>, Violation> {
    let count = instance.operation_count();
    let mut successors = vec![Vec::with_capacity(2); count];
    for operation in 0..count {
        for predecessor in predecessors.of(operation) {
            successors[predecessor].push(operation);
        }
    }
    // The number of each operation's predecessors that have not completed.
    let mut waiting: Vec<usize> = (0..count).map(|operation| predecessors.of(operation).count()).collect();

    let mut starts = vec![0_i64; count];
    let mut ready: Vec<usize> = (0..count).rev().filter(|&operation| waiting[operation] == 0).collect();
    while let Some(operation) = ready.pop() {
        // A path passes each operation at most once, and the builder keeps
        // the sum of all processing times below i64::MAX, so this cannot
        // overflow.
        let completion = starts[operation] + instance.operations[operation].processing_time;
        for &successor in &successors[operation] {
            starts[successor] = starts[successor].max(completion);
            waiting[successor] -= 1;
            if waiting[successor] == 0 {
                ready.push(successor);
            }
        }
    }

    match waiting.iter().position(|&remaining| remaining > 0) {
        Some(blocked) => Err(Violation::Cycle {
            operations: cycle_blocking(blocked, predecessors, &waiting),
        }),
        None => Ok(starts),
    }
}

/// Returns a cycle that keeps Kahn's order from reaching `blocked`, in arc
/// order from its smallest operation id. Each operation that the order never
/// reached has a predecessor that it never reached either, so walking back
/// from `blocked` repeats an operation, and the walk from its first visit is
/// the cycle, reversed.
fn cycle_blocking(blocked: usize, predecessors: &Predecessors, waiting: &[usize]) -> Vec<OperationId> {
    let is_blocked = |operation: usize| waiting[operation] > 0;
    let mut walk = vec![blocked];
    let mut position_in_walk = vec![None; waiting.len()];
    position_in_walk[blocked] = Some(0);
    let first = loop {
        let current = *walk.last().expect("the walk starts at an operation");
        let previous = predecessors
            .of(current)
            .find(|&predecessor| is_blocked(predecessor))
            .expect("an operation that Kahn's order never reached has a predecessor that it never reached");
        if let Some(position) = position_in_walk[previous] {
            break position;
        }
        position_in_walk[previous] = Some(walk.len());
        walk.push(previous);
    };

    let mut cycle: Vec<OperationId> = walk[first..]
        .iter()
        .rev()
        .map(|&operation| OperationId(operation))
        .collect();
    let smallest = (0..cycle.len())
        .min_by_key(|&position| cycle[position])
        .expect("a cycle has an operation");
    cycle.rotate_left(smallest);
    cycle
}

/// Names one order of a [`Selection`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Order {
    /// The order of the machine's operations.
    Machine(MachineId),
    /// The order of the job's operations, in an open shop.
    Job(JobId),
}

impl Order {
    /// Returns whether the operation belongs in this order.
    fn holds(self, operation: &Operation) -> bool {
        match self {
            Self::Machine(machine) => operation.machine == machine,
            Self::Job(job) => operation.job == job,
        }
    }
}

impl Display for Order {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Machine(machine) => write!(formatter, "the order of machine {}", machine.index()),
            Self::Job(job) => write!(formatter, "the order of job {}", job.index()),
        }
    }
}

/// The reason a [`Selection`] is not a solution of an [`Instance`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Violation {
    /// The selection has `found` machine orders where the instance has
    /// `expected` machines.
    MachineOrderCount { expected: usize, found: usize },
    /// An open-shop selection has no job orders.
    MissingJobOrders,
    /// A flow-shop or job-shop selection has job orders, which the routes
    /// already fix.
    UnexpectedJobOrders,
    /// The selection has `found` job orders where the instance has `expected`
    /// jobs.
    JobOrderCount { expected: usize, found: usize },
    /// The order names an operation that the instance does not have.
    UnknownOperation { order: Order, operation: OperationId },
    /// The order names an operation of another machine or job.
    MisplacedOperation { order: Order, operation: OperationId },
    /// The order names the operation twice.
    RepeatedOperation { order: Order, operation: OperationId },
    /// The order lacks the operation. It is the one with the smallest id that
    /// the order lacks.
    MissingOperation { order: Order, operation: OperationId },
    /// The job and machine orders together require each of these operations
    /// to complete before the next one starts, and the last before the first.
    /// The list starts at its smallest operation id.
    Cycle { operations: Vec<OperationId> },
}

impl Display for Violation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::MachineOrderCount { expected, found } => write!(
                formatter,
                "the selection has {found} machine orders for {expected} machines"
            ),
            Self::MissingJobOrders => write!(formatter, "an open-shop selection needs job orders"),
            Self::UnexpectedJobOrders => {
                write!(
                    formatter,
                    "the routes fix the job orders, but the selection has its own"
                )
            }
            Self::JobOrderCount { expected, found } => {
                write!(formatter, "the selection has {found} job orders for {expected} jobs")
            }
            Self::UnknownOperation { order, operation } => write!(
                formatter,
                "{order} names operation {}, which does not exist",
                operation.index()
            ),
            Self::MisplacedOperation { order, operation } => {
                write!(
                    formatter,
                    "{order} names operation {}, which belongs to another",
                    operation.index()
                )
            }
            Self::RepeatedOperation { order, operation } => {
                write!(formatter, "{order} names operation {} twice", operation.index())
            }
            Self::MissingOperation { order, operation } => {
                write!(formatter, "{order} lacks operation {}", operation.index())
            }
            Self::Cycle { operations } => {
                let ids: Vec<String> = operations
                    .iter()
                    .map(|operation| operation.index().to_string())
                    .collect();
                write!(formatter, "the orders form the cycle {}", ids.join(" -> "))
            }
        }
    }
}

impl Error for Violation {}
