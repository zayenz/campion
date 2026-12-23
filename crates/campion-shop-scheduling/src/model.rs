/// Identifies a job. Job ids count up from zero in the order the builder added
/// the jobs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct JobId(pub(crate) usize);

impl JobId {
    /// Creates the id of the job at `index`, whether or not that job exists.
    pub const fn new(index: usize) -> Self {
        Self(index)
    }

    /// Returns the position of the job in the instance.
    pub fn index(self) -> usize {
        self.0
    }
}

/// Identifies a machine. Machine ids count up from zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MachineId(pub(crate) usize);

impl MachineId {
    /// Creates the id of the machine at `index`, whether or not that machine
    /// exists.
    pub const fn new(index: usize) -> Self {
        Self(index)
    }

    /// Returns the position of the machine in the instance.
    pub fn index(self) -> usize {
        self.0
    }
}

/// Identifies an operation, one visit of a job to a machine. Operation ids
/// count up from zero in the order the builder added the jobs, and within a
/// job in the order of its visits, so the operations of a job are contiguous.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct OperationId(pub(crate) usize);

impl OperationId {
    /// Creates the id of the operation at `index`, whether or not that
    /// operation exists.
    pub const fn new(index: usize) -> Self {
        Self(index)
    }

    /// Returns the position of the operation in the instance.
    pub fn index(self) -> usize {
        self.0
    }
}

/// The shop type, the α field of the α|β|γ notation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Shop {
    /// Every job visits every machine once, in machine id order (F).
    Flow,
    /// Each job visits its machines in its own route order (J).
    Job,
    /// Each job visits its machines in any order, which the solution chooses
    /// (O).
    Open,
}

/// One visit of a job to a machine, as the builder takes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Visit {
    pub machine: MachineId,
    pub processing_time: i64,
}

/// One operation of an instance: `job` occupies `machine` for
/// `processing_time`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Operation {
    pub job: JobId,
    pub machine: MachineId,
    pub processing_time: i64,
}

/// A checked shop-scheduling instance: jobs of operations on machines.
///
/// [`InstanceBuilder`](crate::InstanceBuilder) is the only way to make one.
/// The read methods panic if an id does not belong to the instance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Instance {
    pub(crate) shop: Shop,
    pub(crate) machine_count: usize,
    /// The operations in id order.
    pub(crate) operations: Vec<Operation>,
    /// The id of each job's first operation, then the operation count, so job
    /// j owns the ids from `job_starts[j]` up to `job_starts[j + 1]`.
    pub(crate) job_starts: Vec<usize>,
}

impl Instance {
    /// Returns the shop type.
    pub fn shop(&self) -> Shop {
        self.shop
    }

    /// Returns the number of machines.
    pub fn machine_count(&self) -> usize {
        self.machine_count
    }

    /// Returns the number of jobs.
    pub fn job_count(&self) -> usize {
        self.job_starts.len() - 1
    }

    /// Returns the number of operations.
    pub fn operation_count(&self) -> usize {
        self.operations.len()
    }

    /// Returns the operation with id `operation`.
    pub fn operation(&self, operation: OperationId) -> Operation {
        self.operations[operation.0]
    }

    /// Returns the operations of `job` in id order. In a flow or job shop this
    /// is the job's route. In an open shop it is the order in which the
    /// builder took the visits, which implies no precedence.
    pub fn job_operations(&self, job: JobId) -> impl ExactSizeIterator<Item = OperationId> + use<> {
        (self.job_starts[job.0]..self.job_starts[job.0 + 1]).map(OperationId)
    }
}

/// A solution: the order in which each machine processes its operations and,
/// in an open shop, the order in which each job visits its machines. The start
/// times follow semi-actively: each operation starts as soon as its job and
/// machine predecessors have completed.
///
/// A flow-shop selection need not be a permutation schedule: each machine may
/// order the jobs differently.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Selection {
    /// One order per machine, in machine id order, naming each operation on
    /// that machine once.
    pub machine_orders: Vec<Vec<OperationId>>,
    /// In an open shop, one order per job, in job id order, naming each
    /// operation of that job once. `None` in a flow or job shop, where the
    /// route fixes the job order.
    pub job_orders: Option<Vec<Vec<OperationId>>>,
}
