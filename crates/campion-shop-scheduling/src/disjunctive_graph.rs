use std::error::Error;
use std::fmt::{self, Display, Formatter};

use crate::model::{Instance, MachineId, OperationId, Shop};

/// The disjunctive graph of a flow or job shop under a set of machine orders,
/// with its heads, tails, makespan, critical path and critical blocks.
///
/// The graph has one node per operation. A job arc joins each operation to the
/// next one on its job's route, and a machine arc joins each operation to the
/// next one in its machine's order. [`evaluate`](Self::evaluate) takes the
/// machine orders and [`swap`](Self::swap) exchanges two adjacent operations
/// in one of them. Each recomputes the whole graph. For n operations and m
/// machines, `evaluate` takes O(n + m) time and `swap` O(n), and neither
/// allocates once the graph has evaluated an instance with at least as many
/// operations and machines.
///
/// A machine order lists any subset of the machine's operations, each at most
/// once, in the order it fixes. An empty order leaves the machine unsequenced:
/// its operations keep only their job arcs. The orders are complete when every
/// machine lists all its operations, which gives the semi-active schedule of a
/// [`Selection`](crate::Selection).
///
/// The results, for the orders the graph holds:
///
/// - The head r_o of operation o is the longest path from time 0 to its
///   start, which is its semi-active start time.
/// - The tail q_o is the longest path from its completion to the end, without
///   its own processing time p_o, as Carlier's 1|rj,qj|Cmax takes it.
/// - The makespan is the largest r_o + p_o, which equals the largest
///   r_o + p_o + q_o, or 0 without operations.
/// - The critical path runs from an operation with head 0 to one that
///   completes at the makespan, and each of its operations is tight: it starts
///   when its predecessor on the path completes. It ends at the operation with
///   the smallest id that completes at the makespan. Walking back, it takes
///   the machine predecessor when that is tight, otherwise the job
///   predecessor.
/// - The critical blocks are the maximal runs of consecutive path operations
///   on one machine, single operations included, as Nowicki and Smutnicki
///   (Management Science 42, 1996) define them. They partition the path, and
///   the operations of a block are adjacent in their machine's order.
///
/// The results depend only on the instance and the orders, so they repeat
/// exactly. Operations of length zero are ordinary nodes: they can tie and lie
/// on the critical path.
///
/// After a failed [`evaluate`](Self::evaluate) the graph holds the result of
/// no operations and no machines. A rejected [`swap`](Self::swap) leaves the
/// orders and every result as they were.
///
/// ```
/// use campion_shop_scheduling::{DisjunctiveGraph, Instance, MachineId, OperationId, Shop, Visit};
///
/// let visit = |machine, processing_time| Visit { machine: MachineId::new(machine), processing_time };
/// let mut builder = Instance::builder(Shop::Job, 3);
/// builder.add_job(&[visit(0, 3), visit(1, 2), visit(2, 2)])?; // operations 0, 1, 2
/// builder.add_job(&[visit(0, 2), visit(2, 1), visit(1, 4)])?; // operations 3, 4, 5
/// builder.add_job(&[visit(1, 4), visit(2, 3)])?; // operations 6, 7
/// let instance = builder.build()?;
///
/// let ids = |operations: &[usize]| operations.iter().copied().map(OperationId::new).collect::<Vec<_>>();
/// let mut graph = DisjunctiveGraph::new();
/// graph.evaluate(&instance, &[ids(&[0, 3]), ids(&[6, 1, 5]), ids(&[2, 4, 7])])?;
/// assert_eq!(graph.makespan(), 13);
/// assert_eq!(graph.critical_path(), ids(&[6, 1, 2, 4, 5]));
/// let blocks: Vec<&[OperationId]> = graph.critical_blocks().collect();
/// assert_eq!(blocks, [&ids(&[6, 1])[..], &ids(&[2, 4]), &ids(&[5])]);
///
/// // Running operation 4 before 2 on machine 2 shortens the schedule.
/// graph.swap(OperationId::new(2), OperationId::new(4))?;
/// assert_eq!(graph.machine_order(MachineId::new(2)).collect::<Vec<_>>(), ids(&[4, 2, 7]));
/// assert_eq!(graph.makespan(), 11);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, Default)]
pub struct DisjunctiveGraph {
    processing_times: Vec<i64>,
    /// The machine of each operation.
    machines: Vec<usize>,
    job_predecessors: Vec<Option<usize>>,
    job_successors: Vec<Option<usize>>,
    /// The machine arcs. With `machine_firsts` they are the only record of
    /// the machine orders.
    machine_predecessors: Vec<Option<usize>>,
    machine_successors: Vec<Option<usize>>,
    /// The first listed operation of each machine, `None` for an empty order.
    machine_firsts: Vec<Option<usize>>,
    /// Scratch: the operations in Kahn's topological order, which also serves
    /// as its queue.
    topological_order: Vec<usize>,
    /// Scratch: the number of each operation's predecessors that Kahn's order
    /// has not reached, at most 2.
    waiting: Vec<u8>,
    /// Scratch: whether a machine order has listed the operation.
    is_listed: Vec<bool>,
    heads: Vec<i64>,
    tails: Vec<i64>,
    makespan: i64,
    critical_path: Vec<OperationId>,
    /// The position in `critical_path` of each block's first operation, then
    /// the path length, so block b runs from `block_starts[b]` up to
    /// `block_starts[b + 1]`. Empty without operations.
    block_starts: Vec<usize>,
}

impl DisjunctiveGraph {
    /// Creates an empty graph, which holds the result of no operations.
    pub fn new() -> Self {
        Self::default()
    }

    /// Evaluates `instance` under `machine_orders`, one order per machine in
    /// machine id order, each complete or partial. The graph copies what it
    /// needs from the instance, so later calls do not take it.
    ///
    /// The checks run in this order and report the first error: the shop
    /// type, the number of orders, each order in machine id order with its
    /// entries in sequence order, and last the orders together for a cycle.
    /// After an error the graph holds the result of no operations.
    pub fn evaluate(
        &mut self,
        instance: &Instance,
        machine_orders: &[Vec<OperationId>],
    ) -> Result<(), EvaluationError> {
        let result = self
            .load(instance, machine_orders)
            .and_then(|()| self.recompute().map_err(|CycleError| EvaluationError::Cycle));
        if result.is_err() {
            self.clear();
        }
        result
    }

    /// Exchanges `first` and `second`, which follow each other directly in
    /// their machine's order, so that `second` runs first, and recomputes the
    /// results.
    ///
    /// Returns [`CycleError`] and leaves the orders and results as they were
    /// if the exchange closes a cycle. Exchanging two adjacent operations on
    /// a critical path closes no cycle when every processing time is
    /// positive, but it can when some are zero.
    ///
    /// # Panics
    ///
    /// Panics unless `second` directly follows `first` in a machine order.
    pub fn swap(&mut self, first: OperationId, second: OperationId) -> Result<(), CycleError> {
        assert!(
            self.machine_successors.get(first.0) == Some(&Some(second.0)),
            "swap takes an operation and its direct machine successor"
        );
        self.exchange(first.0, second.0);
        if self.recompute().is_err() {
            self.exchange(second.0, first.0);
            return Err(CycleError);
        }
        Ok(())
    }

    /// Returns each operation's head, its earliest start, indexed by
    /// operation id.
    pub fn heads(&self) -> &[i64] {
        &self.heads
    }

    /// Returns each operation's tail, the longest path from its completion
    /// to the end, indexed by operation id.
    pub fn tails(&self) -> &[i64] {
        &self.tails
    }

    /// Returns the largest completion, or 0 without operations.
    pub fn makespan(&self) -> i64 {
        self.makespan
    }

    /// Returns the critical path in arc order, empty without operations.
    pub fn critical_path(&self) -> &[OperationId] {
        &self.critical_path
    }

    /// Returns the critical blocks in path order. Together they are the
    /// critical path.
    pub fn critical_blocks(&self) -> impl ExactSizeIterator<Item = &[OperationId]> + '_ {
        self.block_starts
            .windows(2)
            .map(|bounds| &self.critical_path[bounds[0]..bounds[1]])
    }

    /// Returns the operations that `machine`'s order lists, in that order.
    ///
    /// # Panics
    ///
    /// Panics if the last evaluated instance has no such machine, or the last
    /// evaluation failed.
    pub fn machine_order(&self, machine: MachineId) -> impl Iterator<Item = OperationId> + '_ {
        std::iter::successors(self.machine_firsts[machine.0], |&operation| {
            self.machine_successors[operation]
        })
        .map(OperationId)
    }

    /// Copies the processing times, machines and routes of `instance` and
    /// links `machine_orders` into machine arcs, checking each entry.
    fn load(&mut self, instance: &Instance, machine_orders: &[Vec<OperationId>]) -> Result<(), EvaluationError> {
        if instance.shop == Shop::Open {
            return Err(EvaluationError::OpenShop);
        }
        if machine_orders.len() != instance.machine_count {
            return Err(EvaluationError::MachineOrderCount {
                expected: instance.machine_count,
                found: machine_orders.len(),
            });
        }
        let operations = &instance.operations;
        let count = operations.len();
        self.processing_times.clear();
        self.processing_times
            .extend(operations.iter().map(|operation| operation.processing_time));
        self.machines.clear();
        self.machines
            .extend(operations.iter().map(|operation| operation.machine.0));

        reset(&mut self.job_predecessors, count, None);
        reset(&mut self.job_successors, count, None);
        // A job's operations are contiguous, in route order.
        for operation in 1..count {
            if operations[operation - 1].job == operations[operation].job {
                self.job_predecessors[operation] = Some(operation - 1);
                self.job_successors[operation - 1] = Some(operation);
            }
        }

        // The path buffers hold at most every operation, so reserving that
        // much keeps later swaps from allocating.
        self.critical_path.clear();
        self.critical_path.reserve(count);
        self.block_starts.clear();
        self.block_starts.reserve(count + 1);
        self.link_machine_orders(instance, machine_orders)
    }

    /// Links consecutive entries of each machine order by a machine arc and
    /// checks that each entry is an operation of that machine, listed once.
    fn link_machine_orders(
        &mut self,
        instance: &Instance,
        machine_orders: &[Vec<OperationId>],
    ) -> Result<(), EvaluationError> {
        let count = instance.operation_count();
        reset(&mut self.machine_predecessors, count, None);
        reset(&mut self.machine_successors, count, None);
        reset(&mut self.machine_firsts, instance.machine_count, None);
        reset(&mut self.is_listed, count, false);
        for (index, sequence) in machine_orders.iter().enumerate() {
            let machine = MachineId(index);
            let mut previous = None;
            for &operation in sequence {
                let Some(named) = instance.operations.get(operation.0) else {
                    return Err(EvaluationError::UnknownOperation { machine, operation });
                };
                if named.machine != machine {
                    return Err(EvaluationError::MisplacedOperation { machine, operation });
                }
                if std::mem::replace(&mut self.is_listed[operation.0], true) {
                    return Err(EvaluationError::RepeatedOperation { machine, operation });
                }
                match previous {
                    None => self.machine_firsts[index] = Some(operation.0),
                    Some(previous) => {
                        self.machine_successors[previous] = Some(operation.0);
                        self.machine_predecessors[operation.0] = Some(previous);
                    }
                }
                previous = Some(operation.0);
            }
        }
        Ok(())
    }

    /// Recomputes every result from the arcs, or reports a cycle.
    ///
    /// Invariant: nothing that the read methods return changes before the
    /// topological sort has succeeded, so a cycle leaves the previous results
    /// intact. `swap` depends on this to undo a rejected exchange.
    fn recompute(&mut self) -> Result<(), CycleError> {
        self.sort_topologically()?;
        self.compute_heads();
        self.compute_tails();
        self.trace_critical_path();
        Ok(())
    }

    /// Fills `topological_order` by Kahn's algorithm, or reports a cycle when
    /// it cannot reach every operation.
    fn sort_topologically(&mut self) -> Result<(), CycleError> {
        let count = self.processing_times.len();
        self.waiting.clear();
        self.waiting.extend((0..count).map(|operation| {
            u8::from(self.job_predecessors[operation].is_some())
                + u8::from(self.machine_predecessors[operation].is_some())
        }));
        self.topological_order.clear();
        self.topological_order
            .extend((0..count).filter(|&operation| self.waiting[operation] == 0));
        let mut next = 0;
        while let Some(&operation) = self.topological_order.get(next) {
            next += 1;
            for successor in [self.job_successors[operation], self.machine_successors[operation]]
                .into_iter()
                .flatten()
            {
                self.waiting[successor] -= 1;
                if self.waiting[successor] == 0 {
                    self.topological_order.push(successor);
                }
            }
        }
        if self.topological_order.len() < count {
            return Err(CycleError);
        }
        Ok(())
    }

    /// Computes each head, the latest completion of the operation's
    /// predecessors, in topological order, and the makespan.
    fn compute_heads(&mut self) {
        reset(&mut self.heads, self.processing_times.len(), 0);
        // A path passes each operation at most once, and the builder keeps
        // the sum of all processing times below i64::MAX, so no sum here or
        // below can overflow.
        for &operation in &self.topological_order {
            self.heads[operation] = [self.job_predecessors[operation], self.machine_predecessors[operation]]
                .into_iter()
                .flatten()
                .map(|predecessor| self.heads[predecessor] + self.processing_times[predecessor])
                .max()
                .unwrap_or(0);
        }
        self.makespan = (0..self.heads.len())
            .map(|operation| self.completion(operation))
            .max()
            .unwrap_or(0);
    }

    /// Computes each tail, the longest path from the operation's completion
    /// to the end, in reverse topological order.
    fn compute_tails(&mut self) {
        reset(&mut self.tails, self.processing_times.len(), 0);
        for &operation in self.topological_order.iter().rev() {
            self.tails[operation] = [self.job_successors[operation], self.machine_successors[operation]]
                .into_iter()
                .flatten()
                .map(|successor| self.processing_times[successor] + self.tails[successor])
                .max()
                .unwrap_or(0);
        }
    }

    /// Walks back from the critical path's end through tight predecessors,
    /// machine first, and splits the path into blocks.
    fn trace_critical_path(&mut self) {
        self.critical_path.clear();
        self.block_starts.clear();
        let Some(end) = (0..self.heads.len()).find(|&operation| self.completion(operation) == self.makespan) else {
            return;
        };
        // Each head is the largest completion of its predecessors, so an
        // operation with a predecessor has a tight one, and the walk stops
        // only at an operation with head 0.
        let mut current = Some(end);
        while let Some(operation) = current {
            self.critical_path.push(OperationId(operation));
            let is_tight = |&predecessor: &usize| self.completion(predecessor) == self.heads[operation];
            current = self.machine_predecessors[operation]
                .filter(is_tight)
                .or(self.job_predecessors[operation].filter(is_tight));
        }
        self.critical_path.reverse();

        // A job visits a machine at most once, so consecutive path operations
        // on one machine are joined by a machine arc, and a block ends
        // exactly where the path leaves its machine by a job arc.
        self.block_starts.push(0);
        for position in 1..self.critical_path.len() {
            let previous = self.critical_path[position - 1].0;
            if self.machine_successors[previous] != Some(self.critical_path[position].0) {
                self.block_starts.push(position);
            }
        }
        self.block_starts.push(self.critical_path.len());
    }

    fn completion(&self, operation: usize) -> i64 {
        self.heads[operation] + self.processing_times[operation]
    }

    /// Relinks the machine order so that `second`, which directly follows
    /// `first`, runs directly before it instead.
    fn exchange(&mut self, first: usize, second: usize) {
        let before = self.machine_predecessors[first];
        let after = self.machine_successors[second];
        match before {
            Some(before) => self.machine_successors[before] = Some(second),
            None => self.machine_firsts[self.machines[first]] = Some(second),
        }
        if let Some(after) = after {
            self.machine_predecessors[after] = Some(first);
        }
        self.machine_predecessors[second] = before;
        self.machine_successors[second] = Some(first);
        self.machine_predecessors[first] = Some(second);
        self.machine_successors[first] = after;
    }

    /// Leaves the result of no operations and no machines.
    fn clear(&mut self) {
        let Self {
            processing_times,
            machines,
            job_predecessors,
            job_successors,
            machine_predecessors,
            machine_successors,
            machine_firsts,
            topological_order,
            waiting,
            is_listed,
            heads,
            tails,
            makespan,
            critical_path,
            block_starts,
        } = self;
        processing_times.clear();
        machines.clear();
        job_predecessors.clear();
        job_successors.clear();
        machine_predecessors.clear();
        machine_successors.clear();
        machine_firsts.clear();
        topological_order.clear();
        waiting.clear();
        is_listed.clear();
        heads.clear();
        tails.clear();
        *makespan = 0;
        critical_path.clear();
        block_starts.clear();
    }
}

/// Makes `buffer` hold `len` copies of `value`, reusing its capacity.
fn reset<T: Clone>(buffer: &mut Vec<T>, len: usize, value: T) {
    buffer.clear();
    buffer.resize(len, value);
}

/// The reason [`DisjunctiveGraph::evaluate`] refused machine orders.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvaluationError {
    /// The instance is an open shop, whose job orders are part of a solution.
    OpenShop,
    /// There are `found` machine orders where the instance has `expected`
    /// machines.
    MachineOrderCount { expected: usize, found: usize },
    /// The machine's order names an operation that the instance does not
    /// have.
    UnknownOperation { machine: MachineId, operation: OperationId },
    /// The machine's order names an operation of another machine.
    MisplacedOperation { machine: MachineId, operation: OperationId },
    /// The machine's order names the operation twice.
    RepeatedOperation { machine: MachineId, operation: OperationId },
    /// The job and machine orders together form a cycle. The solution
    /// checker's [`start_times`](crate::Instance::start_times) names one for
    /// complete orders.
    Cycle,
}

impl Display for EvaluationError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::OpenShop => write!(
                formatter,
                "the disjunctive graph takes flow and job shops, not open shops"
            ),
            Self::MachineOrderCount { expected, found } => {
                write!(formatter, "there are {found} machine orders for {expected} machines")
            }
            Self::UnknownOperation { machine, operation } => write!(
                formatter,
                "the order of machine {} names operation {}, which does not exist",
                machine.index(),
                operation.index()
            ),
            Self::MisplacedOperation { machine, operation } => write!(
                formatter,
                "the order of machine {} names operation {}, which belongs to another",
                machine.index(),
                operation.index()
            ),
            Self::RepeatedOperation { machine, operation } => write!(
                formatter,
                "the order of machine {} names operation {} twice",
                machine.index(),
                operation.index()
            ),
            Self::Cycle => write!(formatter, "the job and machine orders form a cycle"),
        }
    }
}

impl Error for EvaluationError {}

/// The reason [`DisjunctiveGraph::swap`] rejected an exchange: it would close
/// a cycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CycleError;

impl Display for CycleError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "the swap would close a cycle")
    }
}

impl Error for CycleError {}
