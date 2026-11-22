//! Seeded instance generators, shared by tests and benchmarks.
//!
//! [`generate`] draws jobs on a machine environment, with optional release
//! dates, due dates, weights, step costs and precedences, and
//! [`generate_intervals`] draws fixed intervals, with optional weights.
//!
//! The same parameters and seed give the same instance on every platform and
//! in every release, because the generator draws from `campion-random`'s seeded
//! generator rather than depend on a library's stream.
//!
//! ```
//! use campion_machine_scheduling::Objective;
//! use campion_machine_scheduling::generators::{Environment, Parameters, generate};
//!
//! let parameters = Parameters {
//!     jobs: 8,
//!     environment: Environment::Identical { machines: 3 },
//!     objective: Objective::WeightedTardiness,
//!     max_processing_time: 10,
//!     max_release_date: Some(20),
//!     max_due_date: Some(40),
//!     max_weight: Some(5),
//!     max_steps: None,
//!     precedence_percent: 10,
//!     preemptive: false,
//! };
//! let instance = generate(&parameters, 42)?;
//! assert_eq!(instance.job_count(), 8);
//! assert_eq!(instance, generate(&parameters, 42)?);
//! # Ok::<(), campion_machine_scheduling::BuildError>(())
//! ```

use campion_random::SplitMix64;

use crate::builder::{BuildError, InstanceBuilder};
use crate::intervals::{Interval, IntervalError, IntervalInstance};
use crate::model::{Instance, JobId, Machines, Objective, Step};

/// The machine environment of a generated instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Environment {
    /// One machine.
    Single,
    /// Identical machines.
    Identical { machines: usize },
    /// Uniform machines, each with a speed drawn from 1 to `max_speed`.
    Uniform { machines: usize, max_speed: u32 },
    /// Unrelated machines, on which each job draws a processing time per
    /// machine.
    Unrelated { machines: usize },
}

/// The parameters of [`generate`]. Each optional attribute is drawn only when
/// its maximum is given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Parameters {
    /// The number of jobs.
    pub jobs: usize,
    pub environment: Environment,
    pub objective: Objective,
    /// The longest processing time. Each job draws its processing times from
    /// zero to this.
    pub max_processing_time: u32,
    /// The latest release date, drawn for each job from zero.
    pub max_release_date: Option<u32>,
    /// The latest due date, drawn for each job from zero.
    pub max_due_date: Option<u32>,
    /// The largest weight, drawn for each job from zero.
    pub max_weight: Option<u32>,
    /// The most breakpoints in a step table, which each job draws from one to
    /// this, for [`Objective::MaxCost`] only. Each breakpoint comes from 1 to
    /// `max_processing_time + 1` after the one before, the first from 0 to
    /// `max_processing_time`, and each cost rises by 0 to
    /// `max_processing_time`.
    pub max_steps: Option<u32>,
    /// The chance, in percent, that a pair of jobs has a precedence.
    pub precedence_percent: u32,
    /// Whether jobs may be split into pieces.
    pub preemptive: bool,
}

/// Generates an instance.
///
/// Each pair of jobs i < j gets the precedence from i to j with chance
/// `precedence_percent`. The precedences all run from lower to higher ids, so
/// they form no cycle.
///
/// Returns the builder's error for combinations the builder refuses, such as
/// preemption on uniform machines, an objective that needs due dates without
/// `max_due_date`, or times too large to add up safely.
pub fn generate(parameters: &Parameters, seed: u64) -> Result<Instance, BuildError> {
    let mut random = SplitMix64::new(seed);
    let machines = draw_machines(&mut random, parameters.environment);
    let mut builder = Instance::builder(machines, parameters.objective);
    add_jobs(&mut builder, &mut random, parameters)?;
    add_precedences(&mut builder, &mut random, parameters)?;
    if parameters.preemptive {
        builder.allow_preemption();
    }
    builder.build()
}

/// The parameters of [`generate_intervals`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IntervalParameters {
    /// The number of intervals.
    pub intervals: usize,
    /// The latest start, drawn for each interval from zero.
    pub max_start: u32,
    /// The longest interval. Each interval draws its length from one to this.
    pub max_length: u32,
    /// The largest weight, drawn for each interval from one. Every weight is 1
    /// without it.
    pub max_weight: Option<u32>,
}

/// Generates fixed intervals, each drawing its start, then its length, then
/// its weight.
///
/// ```
/// use campion_machine_scheduling::generators::{IntervalParameters, generate_intervals};
///
/// let parameters = IntervalParameters {
///     intervals: 8,
///     max_start: 50,
///     max_length: 10,
///     max_weight: Some(5),
/// };
/// let instance = generate_intervals(&parameters, 42)?;
/// assert_eq!(instance.interval_count(), 8);
/// assert_eq!(instance, generate_intervals(&parameters, 42)?);
/// # Ok::<(), campion_machine_scheduling::intervals::IntervalError>(())
/// ```
///
/// Returns [`IntervalError::Empty`] when `max_length` is 0 and there is an
/// interval.
pub fn generate_intervals(parameters: &IntervalParameters, seed: u64) -> Result<IntervalInstance, IntervalError> {
    let mut random = SplitMix64::new(seed);
    let intervals = (0..parameters.intervals)
        .map(|_| {
            let start = up_to(&mut random, parameters.max_start);
            let end = start + one_to(&mut random, parameters.max_length);
            let weight = parameters.max_weight.map_or(1, |max| one_to(&mut random, max));
            Interval { start, end, weight }
        })
        .collect();
    IntervalInstance::new(intervals)
}

fn draw_machines(random: &mut SplitMix64, environment: Environment) -> Machines {
    match environment {
        Environment::Single => Machines::Single,
        Environment::Identical { machines } => Machines::Identical { count: machines },
        Environment::Uniform { machines, max_speed } => Machines::Uniform {
            speeds: (0..machines).map(|_| one_to(random, max_speed)).collect(),
        },
        Environment::Unrelated { machines } => Machines::Unrelated { count: machines },
    }
}

/// Adds the jobs with their processing times and optional attributes.
fn add_jobs(builder: &mut InstanceBuilder, random: &mut SplitMix64, parameters: &Parameters) -> Result<(), BuildError> {
    let max_processing_time = parameters.max_processing_time;
    for _ in 0..parameters.jobs {
        let job = match parameters.environment {
            Environment::Unrelated { machines } => {
                let processing_times: Vec<i64> = (0..machines).map(|_| up_to(random, max_processing_time)).collect();
                builder.add_unrelated_job(&processing_times)?
            }
            _ => builder.add_job(up_to(random, max_processing_time))?,
        };
        if let Some(max) = parameters.max_release_date {
            builder.set_release_date(job, up_to(random, max))?;
        }
        if let Some(max) = parameters.max_due_date {
            builder.set_due_date(job, up_to(random, max))?;
        }
        if let Some(max) = parameters.max_weight {
            builder.set_weight(job, up_to(random, max))?;
        }
        if let Some(max) = parameters.max_steps {
            let steps = draw_steps(random, max, max_processing_time);
            builder.set_step_cost(job, &steps)?;
        }
    }
    Ok(())
}

/// Draws a step table as [`Parameters::max_steps`] describes.
fn draw_steps(random: &mut SplitMix64, max_steps: u32, max_processing_time: u32) -> Vec<Step> {
    let count = one_to(random, max_steps);
    let mut time = up_to(random, max_processing_time);
    let mut cost = up_to(random, max_processing_time);
    let mut steps = Vec::new();
    for _ in 0..count {
        steps.push(Step { time, cost });
        time += 1 + up_to(random, max_processing_time);
        cost += up_to(random, max_processing_time);
    }
    steps
}

fn add_precedences(
    builder: &mut InstanceBuilder,
    random: &mut SplitMix64,
    parameters: &Parameters,
) -> Result<(), BuildError> {
    for after in 0..parameters.jobs {
        for before in 0..after {
            if is_chosen(random, parameters.precedence_percent) {
                builder.add_precedence(JobId(before), JobId(after))?;
            }
        }
    }
    Ok(())
}

/// Returns true with a chance of `percent` percent.
fn is_chosen(random: &mut SplitMix64, percent: u32) -> bool {
    random.below_biased(100) < u64::from(percent)
}

/// Returns a value from zero to `max`.
fn up_to(random: &mut SplitMix64, max: u32) -> i64 {
    random.below_biased(u64::from(max) + 1) as i64
}

/// Returns a value from one to `max`, or 0 if `max` is 0, which the
/// builder refuses as a speed or a number of steps, and an interval refuses as
/// its length.
fn one_to(random: &mut SplitMix64, max: u32) -> i64 {
    if max == 0 {
        return 0;
    }
    1 + random.below_biased(u64::from(max)) as i64
}
