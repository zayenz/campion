use std::error::Error;
use std::fmt::{self, Display, Formatter};

use crate::model::{Instance, JobId, MachineId, Operation, Shop, Visit};

impl Instance {
    /// Starts a `shop` without jobs on `machine_count` machines.
    pub fn builder(shop: Shop, machine_count: usize) -> InstanceBuilder {
        InstanceBuilder {
            shop,
            machine_count,
            operations: Vec::new(),
            job_starts: vec![0],
        }
    }
}

/// Collects the jobs of an [`Instance`], checking each job as it arrives.
/// [`build`](Self::build) checks the machines and the range of times.
///
/// A job visits each machine at most once, in every shop type.
#[derive(Debug)]
pub struct InstanceBuilder {
    shop: Shop,
    machine_count: usize,
    operations: Vec<Operation>,
    job_starts: Vec<usize>,
}

impl InstanceBuilder {
    /// Adds a job that makes `visits`, one operation per visit, and returns
    /// its id. The operations get consecutive ids in visit order.
    ///
    /// - In a flow shop the job must visit machines 0 to m − 1 in that order.
    /// - In a job shop the visits are the job's route, on distinct machines.
    ///   The job may skip machines.
    /// - In an open shop the visits are on distinct machines, and their order
    ///   means nothing.
    ///
    /// The checks run in this order and report the first error: each visit's
    /// machine and processing time, in visit order, then the shop's rule for
    /// the route. A job that fails is not added.
    pub fn add_job(&mut self, visits: &[Visit]) -> Result<JobId, BuildError> {
        for visit in visits {
            if visit.machine.0 >= self.machine_count {
                return Err(BuildError::UnknownMachine(visit.machine));
            }
            if visit.processing_time < 0 {
                return Err(BuildError::NegativeProcessingTime {
                    machine: visit.machine,
                    time: visit.processing_time,
                });
            }
        }
        match self.shop {
            Shop::Flow => self.check_flow_route(visits)?,
            Shop::Job | Shop::Open if visits.is_empty() => return Err(BuildError::EmptyJob),
            Shop::Job | Shop::Open => self.check_distinct_machines(visits)?,
        }

        let job = JobId(self.job_starts.len() - 1);
        self.operations.extend(visits.iter().map(|visit| Operation {
            job,
            machine: visit.machine,
            processing_time: visit.processing_time,
        }));
        self.job_starts.push(self.operations.len());
        Ok(job)
    }

    /// Checks the instance as a whole and returns it.
    ///
    /// Returns [`BuildError::NoMachines`] without machines. Returns
    /// [`BuildError::TimeRange`] unless the sum of all processing times is
    /// below `i64::MAX`. Every path through the operations, along job and
    /// machine orders, passes each operation at most once, so this bounds
    /// every start time, completion and makespan that any selection gives.
    pub fn build(self) -> Result<Instance, BuildError> {
        if self.machine_count == 0 {
            return Err(BuildError::NoMachines);
        }
        let total_time = self
            .operations
            .iter()
            .try_fold(0_i64, |total, operation| total.checked_add(operation.processing_time));
        if total_time.is_none_or(|total| total == i64::MAX) {
            return Err(BuildError::TimeRange);
        }
        Ok(Instance {
            shop: self.shop,
            machine_count: self.machine_count,
            operations: self.operations,
            job_starts: self.job_starts,
        })
    }

    /// Checks that the visits are to machines 0 to m − 1, in that order.
    fn check_flow_route(&self, visits: &[Visit]) -> Result<(), BuildError> {
        let is_flow_route = visits.len() == self.machine_count
            && visits.iter().enumerate().all(|(index, visit)| visit.machine.0 == index);
        if !is_flow_route {
            return Err(BuildError::NotFlowRoute);
        }
        Ok(())
    }

    /// Checks that no machine is visited twice. The machines must exist.
    fn check_distinct_machines(&self, visits: &[Visit]) -> Result<(), BuildError> {
        let mut is_visited = vec![false; self.machine_count];
        for visit in visits {
            if std::mem::replace(&mut is_visited[visit.machine.0], true) {
                return Err(BuildError::RepeatedMachine(visit.machine));
            }
        }
        Ok(())
    }
}

/// The reason the builder refused a job or an instance. A refused job was
/// never added, so the errors name no job.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuildError {
    /// A visit names a machine that the instance does not have.
    UnknownMachine(MachineId),
    /// A visit to `machine` has a negative processing time.
    NegativeProcessingTime { machine: MachineId, time: i64 },
    /// A job-shop or open-shop job has no visit.
    EmptyJob,
    /// A job visits the machine twice.
    RepeatedMachine(MachineId),
    /// A flow-shop job does not visit machines 0 to m − 1 once each, in that
    /// order.
    NotFlowRoute,
    /// The instance has no machine.
    NoMachines,
    /// The processing times are so large that a completion could reach
    /// `i64::MAX`.
    TimeRange,
}

impl Display for BuildError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownMachine(machine) => write!(formatter, "machine {} does not exist", machine.index()),
            Self::NegativeProcessingTime { machine, time } => write!(
                formatter,
                "the visit to machine {} has the negative processing time {time}",
                machine.index()
            ),
            Self::EmptyJob => write!(formatter, "a job has no visit"),
            Self::RepeatedMachine(machine) => {
                write!(formatter, "a job visits machine {} twice", machine.index())
            }
            Self::NotFlowRoute => write!(
                formatter,
                "a flow-shop job does not visit every machine once in machine order"
            ),
            Self::NoMachines => write!(formatter, "the instance has no machine"),
            Self::TimeRange => write!(formatter, "the processing times are too large to add up"),
        }
    }
}

impl Error for BuildError {}
