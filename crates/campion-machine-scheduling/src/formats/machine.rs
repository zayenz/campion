//! Campion's native machine-scheduling format, specified in
//! `formats/machine.md` in the crate, with `formats/machine.iris` as the reader
//! spec for its layout.
//!
//! ```
//! use campion_machine_scheduling::formats::machine;
//! use campion_machine_scheduling::{JobId, Objective};
//!
//! let file = b"# Two jobs on one machine. The second may start once the first completes.
//! machine-scheduling 2 2 0 1
//! machines single
//! objective lmax
//! preemption no
//! job 0 0 1 3
//! job 1 2 1 4
//! due 0 5
//! due 1 6
//! precedence 0 1
//! ";
//! let read = machine::read(file)?;
//! assert_eq!(read.objective(), Objective::MaxLateness);
//! assert_eq!(read.release_date(JobId::new(1)), 2);
//! assert_eq!(read.due_date(JobId::new(0)), Some(5));
//!
//! let mut written = Vec::new();
//! machine::write(&read, &mut written)?;
//! assert_eq!(machine::read(&written)?, read);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! A file has a header with the counts of jobs, due dates, step tables and
//! precedences, then a machines line, an objective line and a preemption line,
//! then one record per job, per due date, per step table and per precedence.
//!
//! # Errors
//!
//! A [`ReadError`] has the line at fault. A file that breaks the layout is
//! reported by Iris. A value that the
//! [`InstanceBuilder`](crate::InstanceBuilder) refuses as it arrives is
//! reported at the record that holds it. A refusal of the instance as a whole,
//! such as [`BuildError::PrecedenceCycle`] or a speed below 1, has no line.

use std::io;

use gecode_iris::{Data, Params, iris};

use super::{ReadError, ReadErrorKind, layout_error, record_line};
use crate::{BuildError, CostFunction, Instance, JobId, MachineId, Machines, Objective, Step};

/// The name Iris gives the input in its messages.
const ORIGIN: &str = "campion-machine";

/// Reads an instance, as the [module documentation](self) describes.
///
/// `input` holds the file's bytes, already decompressed.
pub fn read(input: &[u8]) -> Result<Instance, ReadError> {
    let spec = iris!(file = "formats/machine.iris");
    let data = spec.read(input, ORIGIN, &Params::new()).map_err(layout_error)?;
    File { input, data: &data }.build()
}

/// Writes `instance` with one record per line.
pub fn write(instance: &Instance, out: &mut impl io::Write) -> io::Result<()> {
    let jobs = (0..instance.job_count()).map(JobId::new);
    let due_dates: Vec<(JobId, i64)> = jobs
        .clone()
        .filter_map(|job| instance.due_date(job).map(|due_date| (job, due_date)))
        .collect();
    let step_tables: Vec<(JobId, &[Step])> = jobs
        .clone()
        .filter_map(|job| match instance.cost_function(job) {
            Some(CostFunction::Steps(steps)) => Some((job, steps)),
            _ => None,
        })
        .collect();
    writeln!(
        out,
        "machine-scheduling {} {} {} {}",
        instance.job_count(),
        due_dates.len(),
        step_tables.len(),
        instance.precedences().len()
    )?;
    write_machines(instance.machines(), out)?;
    writeln!(out, "objective {}", objective_name(instance.objective()))?;
    writeln!(
        out,
        "preemption {}",
        if instance.allows_preemption() { "yes" } else { "no" }
    )?;
    for job in jobs {
        write_job(instance, job, out)?;
    }
    for (job, due_date) in due_dates {
        writeln!(out, "due {} {due_date}", job.index())?;
    }
    for (job, steps) in step_tables {
        write_step_table(job, steps, out)?;
    }
    for precedence in instance.precedences() {
        writeln!(
            out,
            "precedence {} {}",
            precedence.before.index(),
            precedence.after.index()
        )?;
    }
    Ok(())
}

/// Writes the record of `job`, with one processing time per machine on
/// unrelated machines.
fn write_job(instance: &Instance, job: JobId, out: &mut impl io::Write) -> io::Result<()> {
    let (release_date, weight) = (instance.release_date(job), instance.weight(job));
    write!(out, "job {} {release_date} {weight}", job.index())?;
    match instance.processing_time(job) {
        Some(processing_time) => write!(out, " {processing_time}")?,
        None => {
            for machine in (0..instance.machine_count()).map(MachineId::new) {
                write!(out, " {}", instance.duration(job, machine))?;
            }
        }
    }
    writeln!(out)
}

fn write_step_table(job: JobId, steps: &[Step], out: &mut impl io::Write) -> io::Result<()> {
    write!(out, "steps {} {}", job.index(), steps.len())?;
    for step in steps {
        write!(out, " {} {}", step.time, step.cost)?;
    }
    writeln!(out)
}

fn write_machines(machines: &Machines, out: &mut impl io::Write) -> io::Result<()> {
    match machines {
        Machines::Single => writeln!(out, "machines single"),
        Machines::Identical { count } => writeln!(out, "machines identical {count}"),
        Machines::Uniform { speeds } => {
            write!(out, "machines uniform {}", speeds.len())?;
            for speed in speeds {
                write!(out, " {speed}")?;
            }
            writeln!(out)
        }
        Machines::Unrelated { count } => writeln!(out, "machines unrelated {count}"),
    }
}

/// The objectives with their names in the format, which follow the γ field of
/// the α|β|γ notation.
const OBJECTIVE_NAMES: [(Objective, &str); 7] = [
    (Objective::Makespan, "cmax"),
    (Objective::MaxLateness, "lmax"),
    (Objective::WeightedCompletion, "sum-wc"),
    (Objective::LateJobs, "sum-u"),
    (Objective::WeightedLateJobs, "sum-wu"),
    (Objective::WeightedTardiness, "sum-wt"),
    (Objective::MaxCost, "fmax"),
];

fn objective_name(objective: Objective) -> &'static str {
    let (_, name) = OBJECTIVE_NAMES
        .iter()
        .find(|&&(named, _)| named == objective)
        .expect("every objective has a name");
    name
}

/// A file that Iris has accepted, with its data.
struct File<'a> {
    input: &'a [u8],
    data: &'a Data,
}

impl File<'_> {
    /// Hands the records to an instance builder in file order.
    fn build(&self) -> Result<Instance, ReadError> {
        let mut builder = Instance::builder(self.machines(), self.objective());

        let [release_dates, weights] = ["release_date", "weight"].map(|name| self.column(name));
        for (index, (&release_date, &weight)) in release_dates.iter().zip(weights).enumerate() {
            let refused = |error| self.refusal(error, "job", index);
            let job = builder
                .add_unrelated_job(self.row("processing_time", index))
                .map_err(refused)?;
            builder.set_release_date(job, release_date).map_err(refused)?;
            builder.set_weight(job, weight).map_err(refused)?;
        }

        let [due_jobs, due_dates] = ["due_job", "due_date"].map(|name| self.column(name));
        for (index, (&job, &due_date)) in due_jobs.iter().zip(due_dates).enumerate() {
            let refused = |error| self.refusal(error, "due", index);
            builder.set_due_date(job_id(job), due_date).map_err(refused)?;
        }

        for (index, &job) in self.column("step_job").iter().enumerate() {
            let refused = |error| self.refusal(error, "steps", index);
            let steps = self.steps(index);
            builder.set_step_cost(job_id(job), &steps).map_err(refused)?;
        }

        let [befores, afters] = ["before", "after"].map(|name| self.column(name));
        for (&before, &after) in befores.iter().zip(afters) {
            builder
                .add_precedence(job_id(before), job_id(after))
                .expect("the spec has checked the job ids");
        }

        if self.word("preemption") == "yes" {
            builder.allow_preemption();
        }
        builder.build().map_err(|error| ReadError {
            line: None,
            kind: ReadErrorKind::Build(error),
        })
    }

    fn machines(&self) -> Machines {
        let count = || {
            let count = self
                .data
                .int("machine_count")
                .expect("the spec defines the machine count");
            count as usize
        };
        match self.word("environment") {
            "single" => Machines::Single,
            "identical" => Machines::Identical { count: count() },
            "uniform" => Machines::Uniform {
                speeds: self.column("speed").to_vec(),
            },
            "unrelated" => Machines::Unrelated { count: count() },
            other => unreachable!("the spec has checked the environment, not {other}"),
        }
    }

    fn objective(&self) -> Objective {
        let name = self.word("objective");
        let (objective, _) = OBJECTIVE_NAMES
            .iter()
            .find(|&&(_, named)| named == name)
            .expect("the spec has checked the objective name");
        *objective
    }

    /// Returns the step table at `index` among the file's step tables.
    fn steps(&self, index: usize) -> Vec<Step> {
        let step_count = self.column("step_count")[index] as usize;
        (0..step_count)
            .map(|step| {
                let pair = self
                    .data
                    .ints("step", &[index, step])
                    .expect("the spec reads each step as a pair");
                Step {
                    time: pair[0],
                    cost: pair[1],
                }
            })
            .collect()
    }

    /// Returns a builder refusal placed at the record at `index` among those
    /// that start with `keyword`.
    fn refusal(&self, error: BuildError, keyword: &str, index: usize) -> ReadError {
        ReadError {
            line: record_line(self.input, keyword, index),
            kind: ReadErrorKind::Build(error),
        }
    }

    fn word(&self, name: &str) -> &str {
        let value = self.data.value(name, &[]).and_then(|value| value.as_str());
        value.expect("the spec defines this word")
    }

    fn column(&self, name: &str) -> &[i64] {
        self.data
            .ints(name, &[])
            .expect("the spec defines this integer for every record")
    }

    fn row(&self, name: &str, index: usize) -> &[i64] {
        self.data
            .ints(name, &[index])
            .expect("the spec defines this array for every record")
    }
}

/// Converts a file id, which the spec has checked, to a job id.
fn job_id(id: i64) -> JobId {
    JobId::new(id as usize)
}
