//! Campion's native shop-scheduling format, specified in `formats/shop.md` in
//! the crate, with `formats/shop.iris` as the reader spec for its layout.
//!
//! ```
//! use campion_shop_scheduling::formats::shop;
//! use campion_shop_scheduling::{JobId, MachineId, Shop};
//!
//! let file = b"# Two jobs on two machines, each with its own route.
//! shop-scheduling 2 2
//! shop job
//! job 0 2 0 3 1 2
//! job 1 2 1 4 0 1
//! ";
//! let read = shop::read(file)?;
//! assert_eq!(read.shop(), Shop::Job);
//! let second = read.job_operations(JobId::new(1)).next().unwrap();
//! assert_eq!(read.operation(second).machine, MachineId::new(1));
//!
//! let mut written = Vec::new();
//! shop::write(&read, &mut written)?;
//! assert_eq!(shop::read(&written)?, read);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! A file has a header with the counts of jobs and machines, then a shop line,
//! then one record per job with its visits in route order.
//!
//! # Errors
//!
//! A [`ReadError`] has the line at fault. A file that breaks the layout is
//! reported by Iris. A job that the [`InstanceBuilder`](crate::InstanceBuilder)
//! refuses is reported at its record. A refusal of the instance as a whole,
//! such as [`BuildError::NoMachines`](crate::BuildError::NoMachines), has no
//! line.

use std::io;

use gecode_iris::{Data, Params, iris};

use super::{ReadError, ReadErrorKind, instance_error, layout_error, visits};
use crate::{Instance, JobId, Shop};

/// The name Iris gives the input in its messages.
const ORIGIN: &str = "campion-shop";

/// The bytes that separate tokens in Iris.
const SEPARATORS: [char; 6] = [' ', '\t', '\n', '\r', '\x0b', '\x0c'];

/// Reads an instance, as the [module documentation](self) describes.
///
/// `input` holds the file's bytes, already decompressed.
pub fn read(input: &[u8]) -> Result<Instance, ReadError> {
    let spec = iris!(file = "formats/shop.iris");
    let data = spec.read(input, ORIGIN, &Params::new()).map_err(layout_error)?;
    build(input, &data)
}

/// Writes `instance` with one record per line.
pub fn write(instance: &Instance, out: &mut impl io::Write) -> io::Result<()> {
    writeln!(
        out,
        "shop-scheduling {} {}",
        instance.job_count(),
        instance.machine_count()
    )?;
    writeln!(out, "shop {}", shop_name(instance.shop()))?;
    for job in (0..instance.job_count()).map(JobId::new) {
        let operations = instance.job_operations(job);
        write!(out, "job {} {}", job.index(), operations.len())?;
        for operation in operations.map(|operation| instance.operation(operation)) {
            write!(out, " {} {}", operation.machine.index(), operation.processing_time)?;
        }
        writeln!(out)?;
    }
    Ok(())
}

/// The shop types with their names in the format.
const SHOP_NAMES: [(Shop, &str); 3] = [(Shop::Flow, "flow"), (Shop::Job, "job"), (Shop::Open, "open")];

fn shop_name(shop: Shop) -> &'static str {
    let (_, name) = SHOP_NAMES
        .iter()
        .find(|&&(named, _)| named == shop)
        .expect("every shop has a name");
    name
}

/// Hands the job records of a file that Iris has accepted to an instance
/// builder in file order.
fn build(input: &[u8], data: &Data) -> Result<Instance, ReadError> {
    let name = data
        .value("shop", &[])
        .and_then(|value| value.as_str())
        .expect("the spec reads the shop");
    let (shop, _) = SHOP_NAMES
        .iter()
        .find(|&&(_, named)| named == name)
        .expect("the spec has checked the shop name");
    let count = |name| data.int(name).expect("the spec reads the counts") as usize;
    let mut builder = Instance::builder(*shop, count("machine_count"));
    for job in 0..count("job_count") {
        let row = |name| data.ints(name, &[job]).expect("the spec reads the visits of every job");
        builder
            .add_job(&visits(row("machine"), row("processing_time")))
            .map_err(|error| ReadError {
                line: job_line(input, job),
                kind: ReadErrorKind::Build(error),
            })?;
    }
    builder.build().map_err(instance_error)
}

/// Returns the line, counted from one, on which the record of `job` starts.
/// Iris data has no positions, so this finds the line in a file that Iris has
/// accepted. There the word `job` starts each job record and otherwise stands
/// only on the shop line and in comments. Several records may share a line.
fn job_line(input: &[u8], job: usize) -> Option<usize> {
    let text = str::from_utf8(input).expect("Iris accepted the input, so it is UTF-8");
    let mut lines_of_jobs = (1..).zip(text.split('\n')).flat_map(|(number, line)| {
        let mut tokens = line.split(SEPARATORS).filter(|token| !token.is_empty()).peekable();
        let has_jobs = tokens
            .peek()
            .is_some_and(|first| *first != "shop" && !first.starts_with('#'));
        tokens
            .filter(move |&token| has_jobs && token == "job")
            .map(move |_| number)
    });
    lines_of_jobs.nth(job)
}
