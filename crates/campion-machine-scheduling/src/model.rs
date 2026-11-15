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

/// The machine environment, the α field of the α|β|γ notation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Machines {
    /// One machine (1).
    Single,
    /// `count` identical machines (P), on which job j takes p_j.
    Identical { count: usize },
    /// Uniform machines (Q), one per speed. Job j takes ⌈p_j / s_i⌉ on the
    /// machine of speed s_i.
    Uniform { speeds: Vec<i64> },
    /// `count` unrelated machines (R), on which job j takes its own p_ij.
    Unrelated { count: usize },
}

/// The objective to minimise, the γ field of the α|β|γ notation. Each is a
/// function of the completion times C_j.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Objective {
    /// Cmax, the largest completion.
    Makespan,
    /// Lmax, the largest lateness C_j − d_j.
    MaxLateness,
    /// ΣwC, the sum of w_j·C_j.
    WeightedCompletion,
    /// ΣU, the number of late jobs, those with C_j > d_j.
    LateJobs,
    /// ΣwU, the sum of the weights of the late jobs.
    WeightedLateJobs,
    /// ΣwT, the sum of w_j·max(0, C_j − d_j).
    WeightedTardiness,
    /// fmax, the largest job cost f_j(C_j), given by
    /// [`Instance::cost_function`].
    MaxCost,
}

/// A breakpoint of a step cost function: from `time` on, until the next
/// breakpoint, the job costs `cost`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Step {
    pub time: i64,
    pub cost: i64,
}

/// The cost f_j of a job as a function of its completion, for the
/// [`Objective::MaxCost`] objective.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CostFunction<'a> {
    /// f(C) = weight·(C − due_date).
    WeightedLateness { weight: i64, due_date: i64 },
    /// A non-decreasing step function. f(C) is the cost of the last
    /// breakpoint whose time is at most C, or the first cost when C comes
    /// before every breakpoint.
    Steps(&'a [Step]),
}

impl CostFunction<'_> {
    /// Returns the cost of completing at `completion`, or `None` if the cost
    /// does not fit in an `i64` or the step table is empty.
    pub fn at(self, completion: i64) -> Option<i64> {
        match self {
            Self::WeightedLateness { weight, due_date } => weight.checked_mul(completion.checked_sub(due_date)?),
            Self::Steps(steps) => {
                let reached = steps.partition_point(|step| step.time <= completion);
                steps.get(reached.saturating_sub(1)).map(|step| step.cost)
            }
        }
    }
}

/// The precedence "`after` starts no earlier than `before` completes".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Precedence {
    pub before: JobId,
    pub after: JobId,
}

/// A stretch of time in which `machine` works on `job`: the half-open
/// interval [start, end).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Piece {
    pub machine: MachineId,
    pub job: JobId,
    pub start: i64,
    pub end: i64,
}

/// The pieces of a schedule, in any order. Without preemption each job has one
/// piece.
pub type Schedule = Vec<Piece>;

/// A checked machine-scheduling instance: jobs with processing times, release
/// dates, due dates, weights, step costs and precedences on a machine
/// environment, with an objective and a preemption flag.
///
/// [`InstanceBuilder`](crate::InstanceBuilder) is the only way to make one.
/// The read methods panic if an id does not belong to the instance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Instance {
    pub(crate) machines: Machines,
    pub(crate) objective: Objective,
    /// One processing time per job, or on unrelated machines one per job and
    /// machine, job-major.
    pub(crate) processing_times: Vec<i64>,
    pub(crate) release_dates: Vec<i64>,
    pub(crate) due_dates: Vec<Option<i64>>,
    pub(crate) weights: Vec<i64>,
    pub(crate) step_costs: Vec<Option<Vec<Step>>>,
    pub(crate) precedences: Vec<Precedence>,
    pub(crate) preemptive: bool,
}

impl Instance {
    /// Returns the number of jobs.
    pub fn job_count(&self) -> usize {
        self.release_dates.len()
    }

    /// Returns the machine environment.
    pub fn machines(&self) -> &Machines {
        &self.machines
    }

    /// Returns the number of machines.
    pub fn machine_count(&self) -> usize {
        match &self.machines {
            Machines::Single => 1,
            Machines::Identical { count } | Machines::Unrelated { count } => *count,
            Machines::Uniform { speeds } => speeds.len(),
        }
    }

    /// Returns the objective to minimise.
    pub fn objective(&self) -> Objective {
        self.objective
    }

    /// Returns the processing time p_j of `job`, or `None` on unrelated
    /// machines, where each machine has its own time.
    pub fn processing_time(&self, job: JobId) -> Option<i64> {
        match self.machines {
            Machines::Unrelated { .. } => None,
            _ => Some(self.processing_times[job.0]),
        }
    }

    /// Returns how long `job` takes on `machine`: p_j on one or identical
    /// machines, ⌈p_j / s_i⌉ on uniform machines and p_ij on unrelated
    /// machines.
    pub fn duration(&self, job: JobId, machine: MachineId) -> i64 {
        assert!(machine.0 < self.machine_count(), "machine {} does not exist", machine.0);
        match &self.machines {
            Machines::Single | Machines::Identical { .. } => self.processing_times[job.0],
            Machines::Uniform { speeds } => {
                let (work, speed) = (self.processing_times[job.0], speeds[machine.0]);
                // The builder keeps speeds at 1 or more and work at 0 or more.
                work / speed + i64::from(work % speed != 0)
            }
            Machines::Unrelated { count } => self.processing_times[job.0 * count + machine.0],
        }
    }

    /// Returns the earliest start of `job`, 0 unless the builder set one.
    pub fn release_date(&self, job: JobId) -> i64 {
        self.release_dates[job.0]
    }

    /// Returns the due date of `job`, if the builder set one.
    pub fn due_date(&self, job: JobId) -> Option<i64> {
        self.due_dates[job.0]
    }

    /// Returns the weight of `job`, 1 unless the builder set one.
    pub fn weight(&self, job: JobId) -> i64 {
        self.weights[job.0]
    }

    /// Returns the cost function of `job` under [`Objective::MaxCost`]: its
    /// step table if it has one, else its weighted lateness. Returns `None`
    /// for a job with neither a step table nor a due date, which only other
    /// objectives allow.
    pub fn cost_function(&self, job: JobId) -> Option<CostFunction<'_>> {
        match &self.step_costs[job.0] {
            Some(steps) => Some(CostFunction::Steps(steps)),
            None => self.due_dates[job.0].map(|due_date| CostFunction::WeightedLateness {
                weight: self.weights[job.0],
                due_date,
            }),
        }
    }

    /// Returns every precedence, in the order the builder added them.
    pub fn precedences(&self) -> &[Precedence] {
        &self.precedences
    }

    /// Returns whether some job has a release date after 0.
    pub fn has_release_dates(&self) -> bool {
        self.release_dates.iter().any(|&release_date| release_date > 0)
    }

    /// Returns whether the instance has any precedence.
    pub fn has_precedences(&self) -> bool {
        !self.precedences.is_empty()
    }

    /// Returns whether a job may be split into several pieces.
    pub fn allows_preemption(&self) -> bool {
        self.preemptive
    }

    /// Computes the objective from the completion of every job, or 0 without
    /// jobs. It shares no code with the checker, which recomputes it on its own.
    ///
    /// The builder keeps the objective of every schedule that completes by its
    /// horizon below `i64::MAX` without overflow, and the solvers' schedules do.
    pub(crate) fn objective_value(&self, completions: &[i64]) -> i64 {
        let jobs = (0..self.job_count()).map(JobId::new);
        let completion = |job: JobId| completions[job.index()];
        let lateness = |job: JobId| {
            let due_date = self
                .due_date(job)
                .expect("the builder requires due dates for this objective");
            completion(job) - due_date
        };
        let is_late = |job: &JobId| lateness(*job) > 0;
        match self.objective() {
            Objective::Makespan => jobs.map(completion).max().unwrap_or(0),
            Objective::MaxLateness => jobs.map(lateness).max().unwrap_or(0),
            Objective::WeightedCompletion => jobs.map(|job| self.weight(job) * completion(job)).sum(),
            Objective::LateJobs => jobs.filter(is_late).count() as i64,
            Objective::WeightedLateJobs => jobs.filter(is_late).map(|job| self.weight(job)).sum(),
            Objective::WeightedTardiness => jobs.map(|job| self.weight(job) * lateness(job).max(0)).sum(),
            Objective::MaxCost => jobs
                .map(|job| {
                    let cost_function = self
                        .cost_function(job)
                        .expect("the builder requires a due date or step table for the maximum cost");
                    cost_function
                        .at(completion(job))
                        .expect("the builder keeps every cost within the horizon in range")
                })
                .max()
                .unwrap_or(0),
        }
    }
}
