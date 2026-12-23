//! Flow-shop and job-shop instances in the layout of Taillard's benchmark
//! files (É. Taillard, "Benchmarks for basic scheduling problems", European
//! Journal of Operational Research 64, 1993). The reader spec is
//! `formats/taillard.iris` in the crate.
//!
//! ```
//! use campion_shop_scheduling::formats::taillard;
//! use campion_shop_scheduling::{JobId, Shop};
//!
//! let file = b"number of jobs, number of machines, initial seed, upper bound and lower bound :
//!            3           2        1234          12          10
//! processing times :
//!   5  8  2
//!   6  3  9
//! ";
//! let instance = taillard::read(file)?;
//! assert_eq!(instance.shop(), Shop::Flow);
//! let times: Vec<i64> = instance
//!     .job_operations(JobId::new(1))
//!     .map(|operation| instance.operation(operation).processing_time)
//!     .collect();
//! assert_eq!(times, [8, 3]);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # Layout
//!
//! A file holds one or more instances, one after another, each starting with
//! a label line:
//!
//! - A flow-shop instance has the label `number of jobs, number of machines,
//!   initial seed, upper bound and lower bound :`, a line of those five
//!   numbers, the line `processing times :`, and one row of processing times
//!   per machine with one column per job.
//! - A job-shop instance has the label `Nb of jobs, Nb of Machines, Time seed,
//!   Machine seed, Upper bound, Lower bound`, a line of those six numbers, the
//!   line `Times` and one row of processing times per job, then the line
//!   `Machines` and one row per job of the machines in route order. The file
//!   numbers machines from 1, and the reader numbers them from 0.
//!
//! The reader keeps neither the seeds nor the bounds.
//!
//! # Errors
//!
//! A [`ReadError`] has the line at fault, which Iris reports. Processing times
//! too large to add up give [`BuildError::TimeRange`](crate::BuildError::TimeRange)
//! without a line.

use gecode_iris::{Data, iris};

use super::{ReadError, instance_error, only_instance, read_instances, visits};
use crate::{Instance, MachineId, Shop, Visit};

/// The name Iris gives the input in its messages.
const ORIGIN: &str = "taillard";

/// Reads every instance of a file, in file order, as the
/// [module documentation](self) describes.
///
/// `input` holds the file's bytes, already decompressed.
pub fn read_all(input: &[u8]) -> Result<Vec<Instance>, ReadError> {
    let spec = iris!(file = "formats/taillard.iris");
    let instances = read_instances(&spec, input, ORIGIN)?;
    instances.iter().map(instance).collect()
}

/// Reads a file that holds one instance. Returns
/// [`ReadErrorKind::SeveralInstances`](super::ReadErrorKind::SeveralInstances)
/// for a file with several.
pub fn read(input: &[u8]) -> Result<Instance, ReadError> {
    only_instance(read_all(input)?)
}

/// Builds the flow or job shop of one instance's data. Only a flow-shop
/// instance has `time_by_machine`.
fn instance(data: &Data) -> Result<Instance, ReadError> {
    let count = |name| data.int(name).expect("the spec reads the counts") as usize;
    let (job_count, machine_count) = (count("n_jobs"), count("n_machines"));
    let is_flow_shop = data.value("time_by_machine", &[]).is_ok();
    let shop = if is_flow_shop { Shop::Flow } else { Shop::Job };
    let mut builder = Instance::builder(shop, machine_count);
    for job in 0..job_count {
        let row = |name| data.ints(name, &[job]).expect("the spec reads a row per job");
        let job_visits = if is_flow_shop {
            flow_visits(data, job, machine_count)
        } else {
            visits(row("machine"), row("time_by_job"))
        };
        builder
            .add_job(&job_visits)
            .expect("the spec has checked the machines and the processing times");
    }
    builder.build().map_err(instance_error)
}

/// Returns the visits of `job` in a flow shop, whose times the file holds
/// in one row per machine.
fn flow_visits(data: &Data, job: usize, machine_count: usize) -> Vec<Visit> {
    (0..machine_count)
        .map(|machine| {
            let row = data
                .ints("time_by_machine", &[machine])
                .expect("the spec reads a row per machine");
            Visit {
                machine: MachineId::new(machine),
                processing_time: row[job],
            }
        })
        .collect()
}
