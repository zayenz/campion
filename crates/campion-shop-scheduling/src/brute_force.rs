//! The family's oracle, which the shop algorithms are compared with on small
//! instances.
//!
//! [`solve`] tries every order of each machine's operations, and in an open
//! shop every order of each job's operations, so it serves on small instances
//! only:
//!
//! ```
//! use campion_core::{Limits, Status};
//! use campion_shop_scheduling::{Instance, MachineId, Shop, Visit, brute_force};
//!
//! let visit = |machine, processing_time| Visit { machine: MachineId::new(machine), processing_time };
//! let mut builder = Instance::builder(Shop::Job, 2);
//! builder.add_job(&[visit(0, 3), visit(1, 2)])?;
//! builder.add_job(&[visit(1, 4), visit(0, 1)])?;
//! let instance = builder.build()?;
//!
//! // Machine 1 carries 6 units of work, and starting both jobs at once
//! // finishes it by 6.
//! let report = brute_force::solve(&instance, Limits::default())?;
//! assert_eq!(report.outcome.status(), Status::Optimal);
//! assert_eq!(report.outcome.solution().unwrap().cost(), 6);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # Optimality
//!
//! The makespan is a regular objective, so some semi-active schedule is
//! optimal. Every semi-active schedule is the schedule of the selection that
//! orders each machine's operations, and in an open shop each job's
//! operations, by start, and every acyclic selection is enumerated.
//!
//! The oracle computes its own start times. It shares no code with the
//! [checker](campion_core::SolutionChecker) of [`Instance`], which the tests
//! use to check it.

use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::ops::ControlFlow;
use std::time::Instant;

use campion_core::{Limits, Outcome, Report, Solution, Statistics};

use crate::model::{Instance, JobId, OperationId, Selection, Shop};

/// The most selections [`solve`] agrees to enumerate, counted as the product
/// of k! over the machines, k being the number of a machine's operations, and
/// in an open shop also over the jobs, k being the number of a job's
/// operations. A job shop of four jobs on four machines has 24⁴ selections,
/// and an open shop of three jobs on three machines 6⁶.
pub const MAX_SELECTIONS: u64 = 1 << 22;

/// Finds a selection of least makespan by trying every order of each
/// machine's operations, and in an open shop every order of each job's
/// operations.
///
/// It builds the orders one at a time, machines in id order and then jobs in
/// id order, and fills each position with the remaining operations in id
/// order. It skips an operation whose arc from its predecessor in the order
/// would close a cycle with the arcs so far, since such a selection has no
/// schedule. Among equal makespans it keeps the first selection it reaches.
/// Each complete acyclic selection counts as one search node.
///
/// If `limits` stop the solve before the last selection, the outcome is
/// [`Outcome::Feasible`] with the best selection so far, or
/// [`Outcome::Unknown`] if it completed none.
///
/// Returns [`BruteForceError::TooManySelections`] without searching if the
/// instance has more than [`MAX_SELECTIONS`] selections.
pub fn solve(instance: &Instance, limits: Limits) -> Result<Report<i64, Selection>, BruteForceError> {
    let orders = orders_to_fill(instance);
    refuse_too_many_selections(&orders)?;

    let mut search = Search::new(instance, orders, limits);
    let tried_all = search.extend(0).is_continue();
    search.statistics.elapsed = search.start.elapsed();

    // Ordering the operations by a topological order of the job arcs gives an
    // acyclic selection, so a full enumeration finds one.
    let outcome = match (search.best, tried_all) {
        (Some(solution), true) => Outcome::Optimal { solution, witness: () },
        (Some(solution), false) => Outcome::Feasible { solution, bound: None },
        (None, _) => Outcome::Unknown { bound: None },
    };
    Ok(Report {
        outcome,
        statistics: search.statistics,
    })
}

/// The reason [`solve`] refused an instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BruteForceError {
    /// The instance has more than [`MAX_SELECTIONS`] selections to enumerate.
    TooManySelections,
}

impl Display for BruteForceError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooManySelections => write!(
                formatter,
                "the instance has more than {MAX_SELECTIONS} selections to enumerate"
            ),
        }
    }
}

impl Error for BruteForceError {}

/// One order of the selection that the search fills: the operations it must
/// hold, and the sequence of them chosen so far.
struct OrderInProgress {
    members: Vec<OperationId>,
    sequence: Vec<OperationId>,
}

/// Returns the orders that a selection of `instance` chooses: one per machine,
/// in machine id order, then in an open shop one per job, in job id order.
fn orders_to_fill(instance: &Instance) -> Vec<OrderInProgress> {
    let mut machine_members = vec![Vec::new(); instance.machine_count()];
    for operation in (0..instance.operation_count()).map(OperationId::new) {
        machine_members[instance.operation(operation).machine.index()].push(operation);
    }
    let job_members: Vec<Vec<OperationId>> = match instance.shop() {
        Shop::Open => (0..instance.job_count())
            .map(|job| instance.job_operations(JobId::new(job)).collect())
            .collect(),
        Shop::Flow | Shop::Job => Vec::new(),
    };
    machine_members
        .into_iter()
        .chain(job_members)
        .map(|members| OrderInProgress {
            sequence: Vec::with_capacity(members.len()),
            members,
        })
        .collect()
}

fn refuse_too_many_selections(orders: &[OrderInProgress]) -> Result<(), BruteForceError> {
    let mut selections: u64 = 1;
    for order in orders {
        for count in 1..=order.members.len() as u64 {
            selections = selections
                .checked_mul(count)
                .filter(|&product| product <= MAX_SELECTIONS)
                .ok_or(BruteForceError::TooManySelections)?;
        }
    }
    Ok(())
}

/// The depth-first enumeration of selections. The orders before the current
/// one are complete, and the current one holds a prefix of its sequence.
///
/// `successors` holds the arcs of the routes, in a flow or job shop, and the
/// arcs between consecutive operations of the sequences so far. The search
/// pushes an arc when it appends an operation and pops it when it removes the
/// operation, so the arcs leave each list in the reverse order they joined.
struct Search<'a> {
    instance: &'a Instance,
    limits: Limits,
    start: Instant,
    statistics: Statistics,
    orders: Vec<OrderInProgress>,
    successors: Vec<Vec<OperationId>>,
    /// Scratch space for [`reaches`](Self::reaches).
    is_visited: Vec<bool>,
    best: Option<Solution<i64, Selection>>,
}

impl<'a> Search<'a> {
    fn new(instance: &'a Instance, orders: Vec<OrderInProgress>, limits: Limits) -> Self {
        let count = instance.operation_count();
        let mut successors = vec![Vec::new(); count];
        if instance.shop() != Shop::Open {
            for job in (0..instance.job_count()).map(JobId::new) {
                let route: Vec<OperationId> = instance.job_operations(job).collect();
                for pair in route.windows(2) {
                    successors[pair[0].index()].push(pair[1]);
                }
            }
        }
        Self {
            instance,
            limits,
            start: Instant::now(),
            statistics: Statistics::default(),
            orders,
            successors,
            is_visited: vec![false; count],
            best: None,
        }
    }

    /// Tries every completion of the current order, `current`, and the orders
    /// after it, or breaks when the limits are reached.
    fn extend(&mut self, current: usize) -> ControlFlow<()> {
        let Some(order) = self.orders.get(current) else {
            return self.record_selection();
        };
        if order.sequence.len() == order.members.len() {
            return self.extend(current + 1);
        }
        let last = order.sequence.last().copied();
        for index in 0..order.members.len() {
            let operation = self.orders[current].members[index];
            if self.orders[current].sequence.contains(&operation) {
                continue;
            }
            if let Some(last) = last {
                if self.reaches(operation, last) {
                    continue;
                }
                self.successors[last.index()].push(operation);
            }
            self.orders[current].sequence.push(operation);
            let flow = self.extend(current);
            self.orders[current].sequence.pop();
            if let Some(last) = last {
                self.successors[last.index()].pop();
            }
            flow?;
        }
        ControlFlow::Continue(())
    }

    /// Returns whether a path of arcs leads from `from` to `to`.
    fn reaches(&mut self, from: OperationId, to: OperationId) -> bool {
        self.is_visited.fill(false);
        self.is_visited[from.index()] = true;
        let mut pending = vec![from];
        while let Some(operation) = pending.pop() {
            if operation == to {
                return true;
            }
            for &successor in &self.successors[operation.index()] {
                if !std::mem::replace(&mut self.is_visited[successor.index()], true) {
                    pending.push(successor);
                }
            }
        }
        false
    }

    /// Counts the complete selection as a node and keeps it if its makespan is
    /// the least so far, or breaks if the limits are already reached.
    fn record_selection(&mut self) -> ControlFlow<()> {
        self.statistics.elapsed = self.start.elapsed();
        if self.limits.is_reached_by(&self.statistics) {
            return ControlFlow::Break(());
        }
        self.statistics.nodes += 1;
        let makespan = self.makespan();
        if self.best.as_ref().is_none_or(|best| makespan < best.cost()) {
            let selection = self.selection();
            self.best = Some(Solution::new(selection, makespan).expect("a makespan is finite"));
        }
        ControlFlow::Continue(())
    }

    /// Returns the makespan of the semi-active schedule of the complete,
    /// acyclic selection: the longest path through the arcs, each operation
    /// weighing its processing time, found in Kahn's topological order.
    fn makespan(&self) -> i64 {
        let count = self.instance.operation_count();
        let mut predecessor_counts = vec![0_usize; count];
        for successor in self.successors.iter().flatten() {
            predecessor_counts[successor.index()] += 1;
        }
        let mut starts = vec![0_i64; count];
        let mut ready: Vec<usize> = (0..count)
            .filter(|&operation| predecessor_counts[operation] == 0)
            .collect();
        let mut makespan = 0;
        while let Some(operation) = ready.pop() {
            // A path passes each operation at most once, and the builder keeps
            // the sum of all processing times below i64::MAX.
            let completion = starts[operation] + self.instance.operation(OperationId::new(operation)).processing_time;
            makespan = makespan.max(completion);
            for successor in &self.successors[operation] {
                starts[successor.index()] = starts[successor.index()].max(completion);
                predecessor_counts[successor.index()] -= 1;
                if predecessor_counts[successor.index()] == 0 {
                    ready.push(successor.index());
                }
            }
        }
        makespan
    }

    /// Returns the complete selection.
    fn selection(&self) -> Selection {
        let mut sequences = self.orders.iter().map(|order| order.sequence.clone());
        let machine_orders = sequences.by_ref().take(self.instance.machine_count()).collect();
        let job_orders = (self.instance.shop() == Shop::Open).then(|| sequences.collect());
        Selection {
            machine_orders,
            job_orders,
        }
    }
}
