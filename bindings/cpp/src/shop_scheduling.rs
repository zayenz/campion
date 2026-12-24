//! The `campion::shop_scheduling` part of the bridge.
//!
//! An instance is an opaque `Instance` of a flow, job or open shop, built by its builder or
//! read from a native shop or a Taillard file, and it never changes. Job, machine and
//! operation ids cross as `size_t` values counting from zero, as in Rust. A solution is a
//! `Schedule`: the order of operations on each machine, each operation's start and the
//! makespan. Every result is the one Rust computes. The bridge exposes the preview solvers
//! only, so Giffler and Thompson's algorithm and the brute-force oracle stay in Rust.

use campion_shop_scheduling::formats::{ReadError, ReadErrorKind};
use campion_shop_scheduling::{BuildError, ClassError, Instance, PermutationSchedule};

impl From<BuildError> for ffi::BuildError {
    fn from(error: BuildError) -> Self {
        match error {
            BuildError::UnknownMachine(_) => Self::UnknownMachine,
            BuildError::NegativeProcessingTime { .. } => Self::NegativeProcessingTime,
            BuildError::EmptyJob => Self::EmptyJob,
            BuildError::RepeatedMachine(_) => Self::RepeatedMachine,
            BuildError::NotFlowRoute => Self::NotFlowRoute,
            BuildError::NoMachines => Self::NoMachines,
            BuildError::TimeRange => Self::TimeRange,
        }
    }
}

impl From<ReadError> for ffi::ReadError {
    fn from(error: ReadError) -> Self {
        match error.kind {
            ReadErrorKind::Layout { .. } => Self::Layout,
            ReadErrorKind::Build(_) => Self::Model,
            ReadErrorKind::SeveralInstances { .. } => Self::SeveralInstances,
        }
    }
}

impl From<ClassError> for ffi::SolveError {
    fn from(error: ClassError) -> Self {
        match error {
            ClassError::Shop { .. } => Self::WrongShop,
            ClassError::MachineCount { .. } => Self::WrongMachineCount,
        }
    }
}

/// A schedule's machine orders as one array of operations with offsets, so that machine i
/// runs `machine_orders[machine_offsets[i]..machine_offsets[i + 1]]`, and the start of
/// each operation in id order.
struct FlatSchedule {
    machine_orders: Vec<usize>,
    machine_offsets: Vec<usize>,
    starts: Vec<i64>,
    makespan: i64,
}

impl FlatSchedule {
    fn new(instance: &Instance, schedule: PermutationSchedule) -> Self {
        let starts = instance
            .start_times(&schedule.selection)
            .expect("the solver's selection is feasible");
        let mut machine_orders = Vec::with_capacity(instance.operation_count());
        let mut machine_offsets = vec![0];
        for order in &schedule.selection.machine_orders {
            machine_orders.extend(order.iter().map(|operation| operation.index()));
            machine_offsets.push(machine_orders.len());
        }
        Self {
            machine_orders,
            machine_offsets,
            starts,
            makespan: schedule.makespan,
        }
    }
}

#[diplomat::bridge]
#[allow(
    clippy::needless_lifetimes,
    reason = "Diplomat requires named lifetimes on borrowed returns"
)]
#[diplomat::abi_rename = "campion_shop_scheduling_{0}"]
#[diplomat::attr(auto, namespace = "shop_scheduling")]
pub mod ffi {
    use std::mem;

    // Diplomat would take the solver modules, imported by name, for duplicates of the
    // free functions below.
    use campion_shop_scheduling as solvers;
    use campion_shop_scheduling::formats::{shop as shop_format, taillard as taillard_format};
    use campion_shop_scheduling::{MachineId, Visit};

    use super::FlatSchedule;
    use crate::guarded;

    /// The shop type, the α field of the α|β|γ notation.
    #[diplomat::enum_convert(campion_shop_scheduling::Shop)]
    pub enum Shop {
        /// Every job visits every machine once, in machine id order (F).
        Flow,
        /// Each job visits its machines in its own route order (J).
        Job,
        /// Each job visits its machines in any order, which the solution chooses (O).
        Open,
    }

    /// Why the builder refused a job, or `build` an instance. Only `build` empties the
    /// builder.
    pub enum BuildError {
        /// The machines and processing times of a job differ in length.
        LengthMismatch,
        /// A visit names a machine that the instance does not have.
        UnknownMachine,
        /// A visit has a negative processing time.
        NegativeProcessingTime,
        /// A job-shop or open-shop job has no visit.
        EmptyJob,
        /// A job visits a machine twice.
        RepeatedMachine,
        /// A flow-shop job does not visit machines 0 to m − 1 once each, in that order.
        NotFlowRoute,
        /// The instance has no machine.
        NoMachines,
        /// The processing times are so large that a completion could reach `INT64_MAX`.
        TimeRange,
        /// Campion panicked, which is a bug.
        Panic,
    }

    /// Why a reader refused a file.
    pub enum ReadError {
        /// The file does not have the layout of the format.
        Layout,
        /// The builder refused the file's values, for a reason that `BuildError` names.
        Model,
        /// The file holds several instances, and the reader returns one.
        SeveralInstances,
        /// Campion panicked, which is a bug.
        Panic,
    }

    /// Why a solve returned no result: the instance lies outside the solver's α|β|γ
    /// class.
    pub enum SolveError {
        /// The solver needs another shop type, such as a flow shop.
        WrongShop,
        /// The solver needs another number of machines, such as two.
        WrongMachineCount,
        /// Campion panicked, which is a bug.
        Panic,
    }

    /// Collects the jobs of an instance of a fixed shop type on a fixed number of
    /// machines, checking each job as it arrives. Job ids count up from zero in the order
    /// of addition, and so do operation ids, a job's operations in the order of its
    /// visits.
    #[diplomat::opaque_mut]
    pub struct InstanceBuilder {
        shop: solvers::Shop,
        machine_count: usize,
        builder: solvers::InstanceBuilder,
    }

    impl InstanceBuilder {
        /// Starts a `shop` without jobs on `machine_count` machines.
        pub fn create(shop: Shop, machine_count: usize) -> Box<InstanceBuilder> {
            let shop = shop.into();
            Box::new(InstanceBuilder {
                shop,
                machine_count,
                builder: solvers::Instance::builder(shop, machine_count),
            })
        }

        /// Adds a job that visits `machines[k]` for `processing_times[k]`, one operation
        /// per visit, and returns its id. In a flow shop the job visits machines 0 to
        /// m − 1 in that order, in a job shop the visits are its route, and in an open
        /// shop their order means nothing. A refused job is not added.
        pub fn add_job(&mut self, machines: &[usize], processing_times: &[i64]) -> Result<usize, BuildError> {
            guarded(BuildError::Panic, || {
                if machines.len() != processing_times.len() {
                    return Err(BuildError::LengthMismatch);
                }
                let visits: Vec<Visit> = machines
                    .iter()
                    .zip(processing_times)
                    .map(|(&machine, &processing_time)| Visit {
                        machine: MachineId::new(machine),
                        processing_time,
                    })
                    .collect();
                Ok(self.builder.add_job(&visits)?.index())
            })
        }

        /// Returns the instance and leaves this builder without jobs on the same shop type
        /// and machines, even on failure.
        pub fn build(&mut self) -> Result<Box<Instance>, BuildError> {
            guarded(BuildError::Panic, || {
                let empty = solvers::Instance::builder(self.shop, self.machine_count);
                let builder = mem::replace(&mut self.builder, empty);
                Ok(Box::new(Instance(builder.build()?)))
            })
        }
    }

    /// A checked shop-scheduling instance. It never changes once it is built.
    #[diplomat::opaque]
    pub struct Instance(solvers::Instance);

    impl Instance {
        /// Reads an instance in Campion's native shop format from the file's bytes.
        pub fn read(input: &[u8]) -> Result<Box<Instance>, ReadError> {
            guarded(ReadError::Panic, || Ok(Box::new(Instance(shop_format::read(input)?))))
        }

        /// Reads a Taillard flow-shop or job-shop file that holds one instance from its
        /// bytes.
        pub fn read_taillard(input: &[u8]) -> Result<Box<Instance>, ReadError> {
            guarded(ReadError::Panic, || {
                Ok(Box::new(Instance(taillard_format::read(input)?)))
            })
        }

        pub fn shop(&self) -> Shop {
            self.0.shop().into()
        }

        pub fn machine_count(&self) -> usize {
            self.0.machine_count()
        }

        pub fn job_count(&self) -> usize {
            self.0.job_count()
        }

        pub fn operation_count(&self) -> usize {
            self.0.operation_count()
        }

        /// Whether both instances have the same shop type, machines and jobs, with the
        /// same ids.
        pub fn equals(&self, other: &Instance) -> bool {
            self.0 == other.0
        }
    }

    /// A semi-active schedule: the order in which each machine runs its operations, each
    /// operation's start, and the makespan, the largest completion.
    #[diplomat::opaque]
    pub struct Schedule(FlatSchedule);

    impl Schedule {
        /// The machine orders one after the other, in machine id order. Machine i runs
        /// the operations at positions `machine_offsets()[i]` up to, but not including,
        /// `machine_offsets()[i + 1]`.
        pub fn machine_orders<'a>(&'a self) -> &'a [usize] {
            &self.0.machine_orders
        }

        /// Where each machine's order starts in `machine_orders`, then the number of
        /// operations: one entry more than there are machines.
        pub fn machine_offsets<'a>(&'a self) -> &'a [usize] {
            &self.0.machine_offsets
        }

        /// Each operation's start, in operation id order.
        pub fn starts<'a>(&'a self) -> &'a [i64] {
            &self.0.starts
        }

        pub fn makespan(&self) -> i64 {
            self.0.makespan
        }
    }

    /// Minimises the makespan of a flow shop on two machines by Johnson's rule, which
    /// runs one job order on both machines.
    pub fn johnson(instance: &Instance) -> Result<Box<Schedule>, SolveError> {
        guarded(SolveError::Panic, || {
            let schedule = solvers::johnson::solve(&instance.0)?;
            Ok(Box::new(Schedule(FlatSchedule::new(&instance.0, schedule))))
        })
    }

    /// Builds a permutation schedule of a flow shop by the NEH heuristic with Taillard's
    /// acceleration. The schedule need not be optimal; `makespan_lower_bound` bounds the
    /// optimum.
    pub fn neh(instance: &Instance) -> Result<Box<Schedule>, SolveError> {
        guarded(SolveError::Panic, || {
            let schedule = solvers::neh::solve(&instance.0)?;
            Ok(Box::new(Schedule(FlatSchedule::new(&instance.0, schedule))))
        })
    }

    /// The larger of the largest machine load and the longest job, or 0 without
    /// operations. No schedule of the instance has a smaller makespan.
    pub fn makespan_lower_bound(instance: &Instance) -> Result<i64, SolveError> {
        guarded(SolveError::Panic, || Ok(solvers::makespan_lower_bound(&instance.0)))
    }
}
