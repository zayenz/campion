//! Job-shop instances in the layout of the OR-Library job-shop files, which
//! JSPLIB also uses. The reader spec is `jobshop` from the Iris 0.1 format
//! library, copied unchanged as `formats/jobshop.iris` in the crate, with its
//! notices in `formats/NOTICE.md`.
//!
//! ```
//! use campion_shop_scheduling::formats::jobshop;
//! use campion_shop_scheduling::{JobId, MachineId, Shop};
//!
//! let file = b"# Two jobs on two machines
//! 2 2
//! 0 3 1 2
//! 1 4 0 1
//! ";
//! let instance = jobshop::read(file)?;
//! assert_eq!(instance.shop(), Shop::Job);
//! let second = instance.job_operations(JobId::new(1)).next().unwrap();
//! assert_eq!(instance.operation(second).machine, MachineId::new(1));
//! assert_eq!(instance.operation(second).processing_time, 4);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # Layout
//!
//! An instance is a line with the number of jobs and the number of machines,
//! then one line per job with a machine and a processing time per operation,
//! in route order. Machines are numbered from 0, and every job visits every
//! machine once. The reader skips `#` comments, lines of `+` and free text
//! before an instance, and an `instance NAME` line names the instance. A file
//! may hold several instances. The spec also bounds the sum of all processing
//! times of an instance by Gecode's largest integer, 2147483646.
//!
//! # Errors
//!
//! A [`ReadError`] has the line at fault, which Iris reports. The spec checks
//! everything the [`InstanceBuilder`](crate::InstanceBuilder) would refuse.

use gecode_iris::{Data, iris};

use super::{ReadError, only_instance, read_instances, visits};
use crate::{Instance, Shop};

/// The name Iris gives the input in its messages.
const ORIGIN: &str = "jobshop";

/// Reads every instance of a file, in file order, as the
/// [module documentation](self) describes.
///
/// `input` holds the file's bytes, already decompressed.
pub fn read_all(input: &[u8]) -> Result<Vec<Instance>, ReadError> {
    let spec = iris!(file = "formats/jobshop.iris");
    let instances = read_instances(&spec, input, ORIGIN)?;
    Ok(instances.iter().map(instance).collect())
}

/// Reads a file that holds one instance. Returns
/// [`ReadErrorKind::SeveralInstances`](super::ReadErrorKind::SeveralInstances)
/// for a file with several.
pub fn read(input: &[u8]) -> Result<Instance, ReadError> {
    only_instance(read_all(input)?)
}

/// Builds the job shop of one instance's data.
fn instance(data: &Data) -> Instance {
    let count = |name| data.int(name).expect("the spec reads the counts") as usize;
    let mut builder = Instance::builder(Shop::Job, count("n_machines"));
    for job in 0..count("n_jobs") {
        let row = |name| data.ints(name, &[job]).expect("the spec reads a row per job");
        builder
            .add_job(&visits(row("machine"), row("duration")))
            .expect("the spec has checked the machines and the processing times");
    }
    builder
        .build()
        .expect("the spec has bounded the sum of the processing times")
}
