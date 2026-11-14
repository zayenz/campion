use std::error::Error;
use std::fmt::{self, Display, Formatter};

use crate::model::{Instance, JobId, MachineId, Machines, Objective, Precedence, Step};

impl Instance {
    /// Starts an instance without jobs on `machines`, minimising `objective`.
    pub fn builder(machines: Machines, objective: Objective) -> InstanceBuilder {
        InstanceBuilder {
            machines,
            objective,
            processing_times: Vec::new(),
            release_dates: Vec::new(),
            due_dates: Vec::new(),
            weights: Vec::new(),
            step_costs: Vec::new(),
            precedences: Vec::new(),
            preemptive: false,
        }
    }
}

/// Collects the jobs of an [`Instance`], checking each value as it arrives.
/// [`build`](Self::build) checks the machines, the due dates the objective
/// needs, the precedences as a whole and the ranges of times and costs.
#[derive(Debug)]
pub struct InstanceBuilder {
    machines: Machines,
    objective: Objective,
    processing_times: Vec<i64>,
    release_dates: Vec<i64>,
    due_dates: Vec<Option<i64>>,
    weights: Vec<i64>,
    step_costs: Vec<Option<Vec<Step>>>,
    precedences: Vec<Precedence>,
    preemptive: bool,
}

impl InstanceBuilder {
    /// Adds a job with processing time p_j on one, identical or uniform
    /// machines. The job has release date 0, no due date and weight 1 until a
    /// setter says otherwise.
    ///
    /// Returns [`BuildError::WrongProcessingTimes`] on unrelated machines with
    /// more than one machine, which need one time per machine.
    pub fn add_job(&mut self, processing_time: i64) -> Result<JobId, BuildError> {
        self.add_job_with_times(&[processing_time])
    }

    /// Adds a job on unrelated machines with one processing time p_ij per
    /// machine, in machine order. The job has release date 0, no due date and
    /// weight 1 until a setter says otherwise.
    ///
    /// Returns [`BuildError::WrongProcessingTimes`] unless there is one time
    /// per machine, or a single time on the other environments.
    pub fn add_unrelated_job(&mut self, processing_times: &[i64]) -> Result<JobId, BuildError> {
        self.add_job_with_times(processing_times)
    }

    /// Sets the time before which `job` cannot start.
    pub fn set_release_date(&mut self, job: JobId, release_date: i64) -> Result<(), BuildError> {
        self.check_job(job)?;
        if release_date < 0 {
            return Err(BuildError::NegativeReleaseDate { job, release_date });
        }
        self.release_dates[job.0] = release_date;
        Ok(())
    }

    /// Sets the time by which `job` should complete.
    pub fn set_due_date(&mut self, job: JobId, due_date: i64) -> Result<(), BuildError> {
        self.check_job(job)?;
        if due_date < 0 {
            return Err(BuildError::NegativeDueDate { job, due_date });
        }
        self.due_dates[job.0] = Some(due_date);
        Ok(())
    }

    /// Sets the weight of `job` in the weighted objectives and in its weighted
    /// lateness under [`Objective::MaxCost`].
    pub fn set_weight(&mut self, job: JobId, weight: i64) -> Result<(), BuildError> {
        self.check_job(job)?;
        if weight < 0 {
            return Err(BuildError::NegativeWeight { job, weight });
        }
        self.weights[job.0] = weight;
        Ok(())
    }

    /// Gives `job` a step cost function in place of its weighted lateness,
    /// under [`Objective::MaxCost`] only. The breakpoints need non-negative,
    /// strictly increasing times and non-decreasing costs.
    pub fn set_step_cost(&mut self, job: JobId, steps: &[Step]) -> Result<(), BuildError> {
        self.check_job(job)?;
        if self.objective != Objective::MaxCost {
            return Err(BuildError::StepCostWithoutMaxCost(job));
        }
        check_steps(job, steps)?;
        self.step_costs[job.0] = Some(steps.to_vec());
        Ok(())
    }

    /// Adds the precedence "`after` starts no earlier than `before`
    /// completes".
    pub fn add_precedence(&mut self, before: JobId, after: JobId) -> Result<(), BuildError> {
        self.check_job(before)?;
        self.check_job(after)?;
        self.precedences.push(Precedence { before, after });
        Ok(())
    }

    /// Lets jobs be split into several pieces, which only one or identical
    /// machines allow.
    pub fn allow_preemption(&mut self) {
        self.preemptive = true;
    }

    /// Checks the instance as a whole and returns it.
    ///
    /// The checks run in this order and report the first error: the machines
    /// and preemption, the due dates the objective needs, the precedences for
    /// cycles, then the ranges of times and costs.
    ///
    /// Returns [`BuildError::TimeRange`] unless the horizon H, the largest
    /// release date plus the sum over the jobs of their longest duration, is
    /// below `i64::MAX`. Returns [`BuildError::ObjectiveRange`] unless every
    /// schedule whose completions are at most H has an objective below
    /// `i64::MAX` that can be computed without overflow. Every semi-active
    /// schedule, where no job could start earlier, completes by H.
    pub fn build(self) -> Result<Instance, BuildError> {
        self.check_machines()?;
        self.check_due_dates()?;
        self.check_precedences_acyclic()?;
        let instance = self.into_instance();
        let horizon = horizon(&instance).ok_or(BuildError::TimeRange)?;
        check_objective_range(&instance, horizon)?;
        Ok(instance)
    }

    fn add_job_with_times(&mut self, processing_times: &[i64]) -> Result<JobId, BuildError> {
        let expected = match self.machines {
            Machines::Unrelated { count } => count,
            _ => 1,
        };
        if processing_times.len() != expected {
            return Err(BuildError::WrongProcessingTimes {
                expected,
                found: processing_times.len(),
            });
        }
        if let Some(&negative) = processing_times.iter().find(|&&time| time < 0) {
            return Err(BuildError::NegativeProcessingTime(negative));
        }
        self.processing_times.extend_from_slice(processing_times);
        self.release_dates.push(0);
        self.due_dates.push(None);
        self.weights.push(1);
        self.step_costs.push(None);
        Ok(JobId(self.release_dates.len() - 1))
    }

    fn check_job(&self, job: JobId) -> Result<(), BuildError> {
        if job.0 < self.release_dates.len() {
            Ok(())
        } else {
            Err(BuildError::UnknownJob(job))
        }
    }

    fn check_machines(&self) -> Result<(), BuildError> {
        let has_machines = match &self.machines {
            Machines::Single => true,
            Machines::Identical { count } | Machines::Unrelated { count } => *count > 0,
            Machines::Uniform { speeds } => !speeds.is_empty(),
        };
        if !has_machines {
            return Err(BuildError::NoMachines);
        }
        if let Machines::Uniform { speeds } = &self.machines
            && let Some(index) = speeds.iter().position(|&speed| speed < 1)
        {
            return Err(BuildError::SpeedBelowOne {
                machine: MachineId(index),
                speed: speeds[index],
            });
        }
        let has_equal_machines = matches!(self.machines, Machines::Single | Machines::Identical { .. });
        if self.preemptive && !has_equal_machines {
            return Err(BuildError::PreemptionOnUnequalMachines);
        }
        Ok(())
    }

    /// Checks that every job has a due date if the objective uses it, which
    /// under [`Objective::MaxCost`] is every job without a step table.
    fn check_due_dates(&self) -> Result<(), BuildError> {
        let missing = |index: usize| match self.objective {
            Objective::Makespan | Objective::WeightedCompletion => false,
            Objective::MaxLateness
            | Objective::LateJobs
            | Objective::WeightedLateJobs
            | Objective::WeightedTardiness => self.due_dates[index].is_none(),
            Objective::MaxCost => self.due_dates[index].is_none() && self.step_costs[index].is_none(),
        };
        match (0..self.due_dates.len()).find(|&index| missing(index)) {
            Some(index) => Err(BuildError::MissingDueDate(JobId(index))),
            None => Ok(()),
        }
    }

    /// Checks that the precedences form no cycle by Kahn's algorithm: it
    /// removes jobs without remaining predecessors until none is left, which
    /// fails exactly when a cycle remains. A job that precedes itself is a
    /// cycle.
    fn check_precedences_acyclic(&self) -> Result<(), BuildError> {
        let jobs = self.release_dates.len();
        let mut successors = vec![Vec::new(); jobs];
        let mut predecessor_counts = vec![0_usize; jobs];
        for precedence in &self.precedences {
            successors[precedence.before.0].push(precedence.after.0);
            predecessor_counts[precedence.after.0] += 1;
        }
        let mut ready: Vec<usize> = (0..jobs).filter(|&job| predecessor_counts[job] == 0).collect();
        let mut removed = 0;
        while let Some(job) = ready.pop() {
            removed += 1;
            for &successor in &successors[job] {
                predecessor_counts[successor] -= 1;
                if predecessor_counts[successor] == 0 {
                    ready.push(successor);
                }
            }
        }
        if removed == jobs {
            Ok(())
        } else {
            Err(BuildError::PrecedenceCycle)
        }
    }

    fn into_instance(self) -> Instance {
        Instance {
            machines: self.machines,
            objective: self.objective,
            processing_times: self.processing_times,
            release_dates: self.release_dates,
            due_dates: self.due_dates,
            weights: self.weights,
            step_costs: self.step_costs,
            precedences: self.precedences,
            preemptive: self.preemptive,
        }
    }
}

/// Checks a step table: non-empty, with non-negative, strictly increasing
/// times and non-decreasing costs.
fn check_steps(job: JobId, steps: &[Step]) -> Result<(), BuildError> {
    let first = steps.first().ok_or(BuildError::EmptySteps(job))?;
    if first.time < 0 {
        return Err(BuildError::NegativeStepTime { job, time: first.time });
    }
    for pair in steps.windows(2) {
        let (previous, next) = (pair[0], pair[1]);
        if next.time <= previous.time {
            return Err(BuildError::StepTimesNotIncreasing { job, time: next.time });
        }
        if next.cost < previous.cost {
            return Err(BuildError::StepCostsDecrease { job, cost: next.cost });
        }
    }
    Ok(())
}

/// Returns the horizon H, the largest release date plus the sum over the jobs
/// of their longest duration on any machine, if it is below `i64::MAX`.
fn horizon(instance: &Instance) -> Option<i64> {
    let jobs = (0..instance.job_count()).map(JobId);
    let latest_release = jobs.clone().map(|job| instance.release_date(job)).max().unwrap_or(0);
    let mut longest_durations = jobs.map(|job| {
        (0..instance.machine_count())
            .map(|machine| instance.duration(job, MachineId(machine)))
            .max()
            .expect("the machines were checked to be at least one")
    });
    let sum = longest_durations.try_fold(latest_release, i64::checked_add)?;
    (sum < i64::MAX).then_some(sum)
}

/// Checks that every schedule whose completions are at most `horizon` has an
/// objective below `i64::MAX` that can be computed without overflow.
///
/// Completions and due dates are non-negative, so a lateness C_j − d_j cannot
/// overflow, and its magnitude is at most max(H, d_j).
fn check_objective_range(instance: &Instance, horizon: i64) -> Result<(), BuildError> {
    let mut jobs = (0..instance.job_count()).map(JobId);
    let in_range = match instance.objective() {
        Objective::Makespan | Objective::MaxLateness | Objective::LateJobs => true,
        Objective::WeightedCompletion | Objective::WeightedTardiness => {
            sum_below_max(jobs.map(|job| instance.weight(job).checked_mul(horizon)))
        }
        Objective::WeightedLateJobs => sum_below_max(jobs.map(|job| Some(instance.weight(job)))),
        Objective::MaxCost => jobs.all(|job| has_cost_in_range(instance, job, horizon)),
    };
    if in_range {
        Ok(())
    } else {
        Err(BuildError::ObjectiveRange)
    }
}

/// Returns whether the fmax cost of `job` stays below `i64::MAX` for every
/// completion up to `horizon`. A step table's last cost is its largest, and a
/// weighted lateness has magnitude at most w_j·max(H, d_j).
fn has_cost_in_range(instance: &Instance, job: JobId, horizon: i64) -> bool {
    match &instance.step_costs[job.0] {
        Some(steps) => steps.last().is_some_and(|step| step.cost < i64::MAX),
        None => {
            let largest_lateness = instance.due_date(job).map_or(horizon, |due_date| due_date.max(horizon));
            instance
                .weight(job)
                .checked_mul(largest_lateness)
                .is_some_and(|cost| cost < i64::MAX)
        }
    }
}

/// Returns whether the terms add up to below `i64::MAX`, where `None` is a
/// term that already overflowed.
fn sum_below_max(mut terms: impl Iterator<Item = Option<i64>>) -> bool {
    terms
        .try_fold(0_i64, |sum, term| sum.checked_add(term?))
        .is_some_and(|sum| sum < i64::MAX)
}

/// The reason [`InstanceBuilder`] refused an instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuildError {
    /// A job id does not belong to this builder.
    UnknownJob(JobId),
    /// A job has `found` processing times where the machines need
    /// `expected`: one per machine on unrelated machines, else one.
    WrongProcessingTimes { expected: usize, found: usize },
    /// A job has a negative processing time.
    NegativeProcessingTime(i64),
    /// A job has a negative release date.
    NegativeReleaseDate { job: JobId, release_date: i64 },
    /// A job has a negative due date.
    NegativeDueDate { job: JobId, due_date: i64 },
    /// A job has a negative weight.
    NegativeWeight { job: JobId, weight: i64 },
    /// A step table has no breakpoint.
    EmptySteps(JobId),
    /// A step table's first breakpoint has a negative time.
    NegativeStepTime { job: JobId, time: i64 },
    /// A step table's breakpoint at `time` does not come after the one before.
    StepTimesNotIncreasing { job: JobId, time: i64 },
    /// A step table's breakpoint costs `cost`, less than the one before.
    StepCostsDecrease { job: JobId, cost: i64 },
    /// A step table was given for an objective other than
    /// [`Objective::MaxCost`].
    StepCostWithoutMaxCost(JobId),
    /// The machine environment has no machine.
    NoMachines,
    /// A uniform machine has a speed below 1.
    SpeedBelowOne { machine: MachineId, speed: i64 },
    /// Preemption was allowed on uniform or unrelated machines.
    PreemptionOnUnequalMachines,
    /// The objective needs a due date that the job does not have.
    MissingDueDate(JobId),
    /// The precedences form a cycle.
    PrecedenceCycle,
    /// The release dates and durations are so large that the horizon could
    /// reach `i64::MAX`.
    TimeRange,
    /// The weights, due dates or step costs are so large that an objective
    /// value could reach `i64::MAX`.
    ObjectiveRange,
}

impl Display for BuildError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownJob(job) => write!(formatter, "job {} does not exist", job.index()),
            Self::WrongProcessingTimes { expected, found } => write!(
                formatter,
                "a job needs {expected} processing times on these machines but has {found}"
            ),
            Self::NegativeProcessingTime(time) => write!(formatter, "the processing time {time} is negative"),
            Self::NegativeReleaseDate { job, release_date } => write!(
                formatter,
                "job {} has the negative release date {release_date}",
                job.index()
            ),
            Self::NegativeDueDate { job, due_date } => {
                write!(formatter, "job {} has the negative due date {due_date}", job.index())
            }
            Self::NegativeWeight { job, weight } => {
                write!(formatter, "job {} has the negative weight {weight}", job.index())
            }
            Self::EmptySteps(job) => write!(formatter, "the step table of job {} is empty", job.index()),
            Self::NegativeStepTime { job, time } => write!(
                formatter,
                "the step table of job {} starts at the negative time {time}",
                job.index()
            ),
            Self::StepTimesNotIncreasing { job, time } => write!(
                formatter,
                "the step table of job {} has time {time} out of increasing order",
                job.index()
            ),
            Self::StepCostsDecrease { job, cost } => write!(
                formatter,
                "the step table of job {} decreases to cost {cost}",
                job.index()
            ),
            Self::StepCostWithoutMaxCost(job) => write!(
                formatter,
                "job {} has a step table, but the objective is not the maximum cost",
                job.index()
            ),
            Self::NoMachines => write!(formatter, "there is no machine"),
            Self::SpeedBelowOne { machine, speed } => {
                write!(formatter, "machine {} has speed {speed}, below 1", machine.index())
            }
            Self::PreemptionOnUnequalMachines => {
                write!(formatter, "preemption is only allowed on one or identical machines")
            }
            Self::MissingDueDate(job) => write!(formatter, "job {} needs a due date", job.index()),
            Self::PrecedenceCycle => write!(formatter, "the precedences form a cycle"),
            Self::TimeRange => write!(
                formatter,
                "the release dates and durations are too large to add up safely"
            ),
            Self::ObjectiveRange => write!(formatter, "the objective could be too large to compute safely"),
        }
    }
}

impl Error for BuildError {}
