//! The `campion::machine_scheduling` part of the bridge.
//!
//! An instance is an opaque `Instance`, of jobs on machines, or `IntervalInstance`, of fixed
//! intervals, built by its builder or read from a native file, and it never changes. Job,
//! machine and interval ids cross as `size_t` values counting from zero in the order of
//! addition, as in Rust. Jackson's preemptive schedule and Carlier's branch and bound are
//! also the opaque workspaces `JpsWorkspace` and `CarlierWorkspace`, reused across solves.
//! Every result is the one Rust computes. The bridge exposes the preview solvers only, so
//! the brute-force oracle and `machine.subset_dp` stay in Rust.

use std::time::Duration;

use campion_core::Limits;
use campion_machine_scheduling::activity_selection::NonUnitWeight;
use campion_machine_scheduling::assignment::AssignmentError;
use campion_machine_scheduling::carlier;
use campion_machine_scheduling::formats::{ReadError, ReadErrorKind};
use campion_machine_scheduling::intervals::IntervalError;
use campion_machine_scheduling::lawler_moore::LawlerMooreError;
use campion_machine_scheduling::unary::{CarlierError, JpsError};
use campion_machine_scheduling::{BuildError, ClassError, JobId, Piece};

impl From<BuildError> for ffi::BuildError {
    fn from(error: BuildError) -> Self {
        match error {
            BuildError::UnknownJob(_) => Self::UnknownJob,
            BuildError::WrongProcessingTimes { .. } => Self::WrongProcessingTimes,
            BuildError::NegativeProcessingTime(_) => Self::NegativeProcessingTime,
            BuildError::NegativeReleaseDate { .. } => Self::NegativeReleaseDate,
            BuildError::NegativeDueDate { .. } => Self::NegativeDueDate,
            BuildError::NegativeWeight { .. } => Self::NegativeWeight,
            BuildError::EmptySteps(_) => Self::EmptySteps,
            BuildError::NegativeStepTime { .. } => Self::NegativeStepTime,
            BuildError::StepTimesNotIncreasing { .. } => Self::StepTimesNotIncreasing,
            BuildError::StepCostsDecrease { .. } => Self::StepCostsDecrease,
            BuildError::StepCostWithoutMaxCost(_) => Self::StepCostWithoutMaxCost,
            BuildError::NoMachines => Self::NoMachines,
            BuildError::SpeedBelowOne { .. } => Self::SpeedBelowOne,
            BuildError::PreemptionOnUnequalMachines => Self::PreemptionOnUnequalMachines,
            BuildError::MissingDueDate(_) => Self::MissingDueDate,
            BuildError::PrecedenceCycle => Self::PrecedenceCycle,
            BuildError::TimeRange => Self::TimeRange,
            BuildError::ObjectiveRange => Self::ObjectiveRange,
        }
    }
}

impl From<ReadError> for ffi::ReadError {
    fn from(error: ReadError) -> Self {
        match error.kind {
            ReadErrorKind::Layout { .. } => Self::Layout,
            ReadErrorKind::Build(_) | ReadErrorKind::Intervals(_) => Self::Model,
        }
    }
}

impl From<IntervalError> for ffi::IntervalError {
    fn from(error: IntervalError) -> Self {
        match error {
            IntervalError::NegativeStart { .. } => Self::NegativeStart,
            IntervalError::Empty { .. } => Self::Empty,
            IntervalError::NegativeWeight { .. } => Self::NegativeWeight,
            IntervalError::WeightRange => Self::WeightRange,
        }
    }
}

impl From<ClassError> for ffi::SolveError {
    fn from(error: ClassError) -> Self {
        match error {
            ClassError::MachineEnvironment => Self::MachineEnvironment,
            ClassError::NonIdenticalMachines => Self::NonIdenticalMachines,
            ClassError::ReleaseDates => Self::ReleaseDates,
            ClassError::Precedences => Self::Precedences,
            ClassError::NonPreemptive => Self::NonPreemptive,
            ClassError::Preemption => Self::Preemption,
            ClassError::UnequalWeights => Self::UnequalWeights,
            ClassError::Objective { .. } => Self::WrongObjective,
        }
    }
}

impl From<LawlerMooreError> for ffi::SolveError {
    fn from(error: LawlerMooreError) -> Self {
        match error {
            LawlerMooreError::OutsideClass(error) => error.into(),
            LawlerMooreError::TableTooLarge { .. } => Self::TableTooLarge,
        }
    }
}

impl From<AssignmentError> for ffi::SolveError {
    fn from(error: AssignmentError) -> Self {
        match error {
            AssignmentError::OutsideClass(error) => error.into(),
            AssignmentError::MatrixTooLarge { .. } => Self::MatrixTooLarge,
            AssignmentError::CostRange => Self::CostRange,
        }
    }
}

impl From<carlier::SolveError> for ffi::SolveError {
    fn from(error: carlier::SolveError) -> Self {
        match error {
            carlier::SolveError::OutsideClass(error) => error.into(),
            carlier::SolveError::TimeRange => Self::TimeRange,
        }
    }
}

impl From<NonUnitWeight> for ffi::SolveError {
    fn from(_: NonUnitWeight) -> Self {
        Self::NonUnitWeight
    }
}

impl From<JpsError> for ffi::SolveError {
    fn from(error: JpsError) -> Self {
        match error {
            JpsError::LengthMismatch { .. } => Self::LengthMismatch,
            JpsError::NegativeProcessingTime { .. } => Self::NegativeProcessingTime,
            JpsError::TimeRange => Self::TimeRange,
            JpsError::LatenessRange { .. } => Self::LatenessRange,
        }
    }
}

impl From<CarlierError> for ffi::SolveError {
    fn from(error: CarlierError) -> Self {
        match error {
            CarlierError::LengthMismatch { .. } => Self::LengthMismatch,
            CarlierError::NegativeProcessingTime { .. } => Self::NegativeProcessingTime,
            CarlierError::TimeRange => Self::TimeRange,
        }
    }
}

/// Returns the limits of a solve with at most `time_limit` seconds and `node_limit` search
/// nodes.
fn limits(time_limit: Option<f64>, node_limit: Option<u64>) -> Result<Limits, ffi::SolveError> {
    let time = time_limit
        .map(Duration::try_from_secs_f64)
        .transpose()
        .map_err(|_| ffi::SolveError::InvalidTimeLimit)?;
    Ok(Limits {
        time,
        nodes: node_limit,
    })
}

impl From<campion_core::Statistics> for ffi::Statistics {
    fn from(statistics: campion_core::Statistics) -> Self {
        Self {
            nodes: statistics.nodes,
            elapsed: statistics.elapsed.as_secs_f64(),
        }
    }
}

/// Copies the indices of `jobs` into `buffer`, keeping its allocation.
fn copy_jobs(buffer: &mut Vec<usize>, jobs: &[JobId]) {
    buffer.clear();
    buffer.extend(jobs.iter().map(|job| job.index()));
}

fn job_indices(jobs: &[JobId]) -> Vec<usize> {
    jobs.iter().map(|job| job.index()).collect()
}

/// The pieces of a schedule as four arrays, one entry per piece: machine `machines[k]`
/// works on job `jobs[k]` over [`starts[k]`, `ends[k]`).
#[derive(Default)]
struct PieceArrays {
    jobs: Vec<usize>,
    machines: Vec<usize>,
    starts: Vec<i64>,
    ends: Vec<i64>,
}

impl PieceArrays {
    fn new(pieces: &[Piece]) -> Self {
        let mut arrays = Self::default();
        arrays.copy_from(pieces, pieces.len());
        arrays
    }

    /// Replaces the arrays with `pieces`, keeping their allocations and making room for
    /// `capacity` pieces.
    fn copy_from(&mut self, pieces: &[Piece], capacity: usize) {
        self.jobs.clear();
        self.jobs.reserve(capacity);
        self.machines.clear();
        self.machines.reserve(capacity);
        self.starts.clear();
        self.starts.reserve(capacity);
        self.ends.clear();
        self.ends.reserve(capacity);
        for piece in pieces {
            self.jobs.push(piece.job.index());
            self.machines.push(piece.machine.index());
            self.starts.push(piece.start);
            self.ends.push(piece.end);
        }
    }
}

#[diplomat::bridge]
#[allow(
    clippy::needless_lifetimes,
    reason = "Diplomat requires named lifetimes on borrowed returns"
)]
#[diplomat::abi_rename = "campion_machine_scheduling_{0}"]
#[diplomat::attr(auto, namespace = "machine_scheduling")]
pub mod ffi {
    use std::mem;

    // Diplomat would take the solver modules, imported by name, for duplicates of the
    // free functions below.
    use campion_core::{Outcome, Report};
    use campion_machine_scheduling as solvers;
    use campion_machine_scheduling::formats::{intervals as interval_format, machine as machine_format};
    use campion_machine_scheduling::intervals::Interval;
    use campion_machine_scheduling::{JobId, Machines, Step, unary};

    use super::{PieceArrays, copy_jobs, job_indices, limits};
    use crate::guarded;

    /// The objective to minimise, a function of the completions C_j.
    #[diplomat::enum_convert(campion_machine_scheduling::Objective)]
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
        /// fmax, the largest job cost: the weighted lateness w_j·(C_j − d_j), or the
        /// job's step cost function.
        MaxCost,
    }

    /// Why the builder refused a value, or `build` an instance. Only `build` empties the
    /// builder.
    pub enum BuildError {
        /// A job id does not belong to this builder.
        UnknownJob,
        /// A job has the wrong number of processing times: one per machine on unrelated
        /// machines, else one.
        WrongProcessingTimes,
        /// A job has a negative processing time.
        NegativeProcessingTime,
        /// A job has a negative release date.
        NegativeReleaseDate,
        /// A job has a negative due date.
        NegativeDueDate,
        /// A job has a negative weight.
        NegativeWeight,
        /// A step table has no breakpoint.
        EmptySteps,
        /// The times and costs of a step table differ in length.
        StepLengthMismatch,
        /// A step table's first breakpoint has a negative time.
        NegativeStepTime,
        /// A step table's breakpoint does not come after the one before.
        StepTimesNotIncreasing,
        /// A step table's breakpoint costs less than the one before.
        StepCostsDecrease,
        /// A step table was given for an objective other than `MaxCost`.
        StepCostWithoutMaxCost,
        /// The machine environment has no machine.
        NoMachines,
        /// A uniform machine has a speed below 1.
        SpeedBelowOne,
        /// Preemption was allowed on uniform or unrelated machines.
        PreemptionOnUnequalMachines,
        /// The objective needs a due date that a job does not have.
        MissingDueDate,
        /// The precedences form a cycle.
        PrecedenceCycle,
        /// The release dates and durations are so large that the horizon could reach
        /// `INT64_MAX`.
        TimeRange,
        /// The weights, due dates or step costs are so large that an objective value
        /// could reach `INT64_MAX`.
        ObjectiveRange,
        /// Campion panicked, which is a bug.
        Panic,
    }

    /// Why `IntervalInstanceBuilder::build` refused the intervals.
    pub enum IntervalError {
        /// An interval starts before time 0.
        NegativeStart,
        /// An interval ends no later than it starts, so it holds no time.
        Empty,
        /// An interval has a negative weight.
        NegativeWeight,
        /// The weights add up to more than `INT64_MAX`.
        WeightRange,
        /// Campion panicked, which is a bug.
        Panic,
    }

    /// Why a reader refused a file.
    pub enum ReadError {
        /// The file does not have the layout of the format.
        Layout,
        /// The builder refused the file's values, for a reason that `BuildError` or
        /// `IntervalError` names.
        Model,
        /// Campion panicked, which is a bug.
        Panic,
    }

    /// Why a solve returned no result. The first eight name why an instance lies outside
    /// the solver's α|β|γ class. A reached limit is a result and not an error.
    pub enum SolveError {
        /// The solver needs a single machine.
        MachineEnvironment,
        /// The solver needs one or identical machines.
        NonIdenticalMachines,
        /// The solver does not allow release dates.
        ReleaseDates,
        /// The solver does not allow precedences.
        Precedences,
        /// The solver needs preemption.
        NonPreemptive,
        /// The solver does not allow preemption.
        Preemption,
        /// The solver needs equal weights.
        UnequalWeights,
        /// The solver minimises another objective than the instance's.
        WrongObjective,
        /// Lawler and Moore's table would be too large.
        TableTooLarge,
        /// The assignment's slot cost matrix would be too large.
        MatrixTooLarge,
        /// A slot cost of the assignment is so large that the assignment could overflow.
        CostRange,
        /// Activity selection needs every weight to be 1.
        NonUnitWeight,
        /// A workspace's slices do not have one entry per job each.
        LengthMismatch,
        /// A workspace's job has a negative processing time.
        NegativeProcessingTime,
        /// The times are too large for Carlier's search, or Jackson's preemptive
        /// schedule, to stay within `int64_t`.
        TimeRange,
        /// A job's lateness in Jackson's preemptive schedule could leave the `int64_t`
        /// range.
        LatenessRange,
        /// The time limit is negative, not a number, or too large.
        InvalidTimeLimit,
        /// Campion panicked, which is a bug. A workspace's answers have no meaning until
        /// its next solve.
        Panic,
    }

    /// Whether a search proved its schedule optimal or stopped at a limit with a feasible
    /// one.
    pub enum Status {
        /// The search closed every node, which proves the schedule optimal.
        Optimal,
        /// A time or node limit stopped the search, which kept the best schedule so far.
        Feasible,
    }

    /// The effort a solve spent: search nodes, and elapsed time in seconds.
    pub struct Statistics {
        pub nodes: u64,
        pub elapsed: f64,
    }

    /// Collects the jobs, release dates, due dates, weights, step costs and precedences of
    /// an instance on fixed machines with a fixed objective, checking each as it arrives.
    /// Job ids count up from zero in the order of addition.
    #[diplomat::opaque_mut]
    pub struct InstanceBuilder {
        machines: Machines,
        objective: solvers::Objective,
        builder: solvers::InstanceBuilder,
    }

    impl InstanceBuilder {
        /// Starts an instance on one machine.
        pub fn single(objective: Objective) -> Box<InstanceBuilder> {
            InstanceBuilder::new(Machines::Single, objective)
        }

        /// Starts an instance on `count` identical machines.
        pub fn identical(count: usize, objective: Objective) -> Box<InstanceBuilder> {
            InstanceBuilder::new(Machines::Identical { count }, objective)
        }

        /// Starts an instance on uniform machines, one per speed, on which job j takes
        /// ⌈p_j / s_i⌉ on the machine of speed s_i.
        pub fn uniform(speeds: &[i64], objective: Objective) -> Box<InstanceBuilder> {
            let speeds = speeds.to_vec();
            InstanceBuilder::new(Machines::Uniform { speeds }, objective)
        }

        /// Starts an instance on `count` unrelated machines, whose jobs
        /// `add_unrelated_job` adds.
        pub fn unrelated(count: usize, objective: Objective) -> Box<InstanceBuilder> {
            InstanceBuilder::new(Machines::Unrelated { count }, objective)
        }

        /// Adds a job of `processing_time` on one, identical or uniform machines, and
        /// returns its id.
        pub fn add_job(&mut self, processing_time: i64) -> Result<usize, BuildError> {
            guarded(BuildError::Panic, || Ok(self.builder.add_job(processing_time)?.index()))
        }

        /// Adds a job with one processing time per unrelated machine, and returns its id.
        pub fn add_unrelated_job(&mut self, processing_times: &[i64]) -> Result<usize, BuildError> {
            guarded(BuildError::Panic, || {
                Ok(self.builder.add_unrelated_job(processing_times)?.index())
            })
        }

        pub fn set_release_date(&mut self, job: usize, release_date: i64) -> Result<(), BuildError> {
            guarded(BuildError::Panic, || {
                Ok(self.builder.set_release_date(JobId::new(job), release_date)?)
            })
        }

        pub fn set_due_date(&mut self, job: usize, due_date: i64) -> Result<(), BuildError> {
            guarded(BuildError::Panic, || {
                Ok(self.builder.set_due_date(JobId::new(job), due_date)?)
            })
        }

        pub fn set_weight(&mut self, job: usize, weight: i64) -> Result<(), BuildError> {
            guarded(BuildError::Panic, || {
                Ok(self.builder.set_weight(JobId::new(job), weight)?)
            })
        }

        /// Gives `job` the step cost function whose breakpoint k costs `costs[k]` from
        /// `times[k]` on.
        pub fn set_step_cost(&mut self, job: usize, times: &[i64], costs: &[i64]) -> Result<(), BuildError> {
            guarded(BuildError::Panic, || {
                if times.len() != costs.len() {
                    return Err(BuildError::StepLengthMismatch);
                }
                let steps: Vec<Step> = times
                    .iter()
                    .zip(costs)
                    .map(|(&time, &cost)| Step { time, cost })
                    .collect();
                Ok(self.builder.set_step_cost(JobId::new(job), &steps)?)
            })
        }

        /// Adds "`after` starts no earlier than `before` completes".
        pub fn add_precedence(&mut self, before: usize, after: usize) -> Result<(), BuildError> {
            guarded(BuildError::Panic, || {
                Ok(self.builder.add_precedence(JobId::new(before), JobId::new(after))?)
            })
        }

        /// Lets every job run in several pieces, on one or identical machines.
        pub fn allow_preemption(&mut self) {
            self.builder.allow_preemption();
        }

        /// Returns the instance and leaves this builder without jobs on the same machines
        /// and objective, even on failure.
        pub fn build(&mut self) -> Result<Box<Instance>, BuildError> {
            guarded(BuildError::Panic, || {
                let empty = solvers::Instance::builder(self.machines.clone(), self.objective);
                let builder = mem::replace(&mut self.builder, empty);
                Ok(Box::new(Instance(builder.build()?)))
            })
        }

        fn new(machines: Machines, objective: Objective) -> Box<InstanceBuilder> {
            let objective = objective.into();
            Box::new(InstanceBuilder {
                builder: solvers::Instance::builder(machines.clone(), objective),
                machines,
                objective,
            })
        }
    }

    /// A checked machine-scheduling instance. It never changes once it is built.
    #[diplomat::opaque]
    pub struct Instance(solvers::Instance);

    impl Instance {
        /// Reads an instance in Campion's native machine-scheduling format from the
        /// file's bytes.
        pub fn read(input: &[u8]) -> Result<Box<Instance>, ReadError> {
            guarded(ReadError::Panic, || {
                Ok(Box::new(Instance(machine_format::read(input)?)))
            })
        }

        pub fn job_count(&self) -> usize {
            self.0.job_count()
        }

        pub fn machine_count(&self) -> usize {
            self.0.machine_count()
        }

        pub fn objective(&self) -> Objective {
            self.0.objective().into()
        }

        /// Whether both instances have the same machines, objective, jobs and
        /// precedences, with the same ids.
        pub fn equals(&self, other: &Instance) -> bool {
            self.0 == other.0
        }
    }

    /// The pieces of a schedule, one per entry of the four spans: `machines` works on
    /// `jobs` over [`starts`, `ends`).
    #[diplomat::opaque]
    pub struct Schedule(PieceArrays);

    impl Schedule {
        pub fn jobs<'a>(&'a self) -> &'a [usize] {
            &self.0.jobs
        }

        pub fn machines<'a>(&'a self) -> &'a [usize] {
            &self.0.machines
        }

        pub fn starts<'a>(&'a self) -> &'a [i64] {
            &self.0.starts
        }

        pub fn ends<'a>(&'a self) -> &'a [i64] {
            &self.0.ends
        }
    }

    /// A single-machine schedule that runs the jobs back to back from 0 in `order`, with
    /// one piece per job in job order, and its objective value.
    #[diplomat::opaque]
    pub struct Sequence {
        order: Vec<usize>,
        schedule: Schedule,
        value: i64,
    }

    impl Sequence {
        pub fn order<'a>(&'a self) -> &'a [usize] {
            &self.order
        }

        pub fn schedule<'a>(&'a self) -> &'a Schedule {
            &self.schedule
        }

        pub fn value(&self) -> i64 {
            self.value
        }

        fn new(sequence: solvers::Sequence) -> Box<Sequence> {
            Box::new(Sequence {
                order: job_indices(&sequence.order),
                schedule: Schedule(PieceArrays::new(&sequence.schedule)),
                value: sequence.value,
            })
        }
    }

    /// A schedule on parallel machines that its algorithm proves optimal, and its
    /// objective value.
    #[diplomat::opaque]
    pub struct ParallelSchedule {
        schedule: Schedule,
        value: i64,
    }

    impl ParallelSchedule {
        pub fn schedule<'a>(&'a self) -> &'a Schedule {
            &self.schedule
        }

        pub fn value(&self) -> i64 {
            self.value
        }

        fn new(schedule: &[solvers::Piece], value: i64) -> Box<ParallelSchedule> {
            Box::new(ParallelSchedule {
                schedule: Schedule(PieceArrays::new(schedule)),
                value,
            })
        }
    }

    /// A heuristic schedule on identical machines, with one piece per job in job order,
    /// its objective value, and a lower bound on the optimum.
    #[diplomat::opaque]
    pub struct Approximation {
        schedule: Schedule,
        value: i64,
        lower_bound: i64,
    }

    impl Approximation {
        pub fn schedule<'a>(&'a self) -> &'a Schedule {
            &self.schedule
        }

        pub fn value(&self) -> i64 {
            self.value
        }

        /// max(p_max, ⌈Σp / m⌉), at most `value`.
        pub fn lower_bound(&self) -> i64 {
            self.lower_bound
        }

        fn new(approximation: solvers::Approximation) -> Box<Approximation> {
            Box::new(Approximation {
                schedule: Schedule(PieceArrays::new(&approximation.schedule)),
                value: approximation.value,
                lower_bound: approximation.lower_bound,
            })
        }
    }

    /// Jackson's preemptive schedule, with its pieces in time order on machine 0, its
    /// maximum lateness, and the witness Ω, whose bound min r(Ω) + p(Ω) − max d(Ω) equals
    /// that lateness.
    #[diplomat::opaque]
    pub struct PreemptiveSchedule {
        schedule: Schedule,
        value: i64,
        witness: Vec<usize>,
    }

    impl PreemptiveSchedule {
        pub fn schedule<'a>(&'a self) -> &'a Schedule {
            &self.schedule
        }

        /// The maximum lateness, or 0 without jobs.
        pub fn value(&self) -> i64 {
            self.value
        }

        /// The jobs of Ω in increasing order of id, or none without jobs.
        pub fn witness<'a>(&'a self) -> &'a [usize] {
            &self.witness
        }
    }

    /// The best schedule of Carlier's branch and bound, with one piece per job in job
    /// order, its maximum lateness, a lower bound on the least maximum lateness, whether
    /// the search proved the schedule optimal, and the search's effort.
    #[diplomat::opaque]
    pub struct CarlierSchedule {
        status: Status,
        schedule: Schedule,
        value: i64,
        lower_bound: i64,
        statistics: Statistics,
    }

    impl CarlierSchedule {
        pub fn status(&self) -> Status {
            self.status
        }

        pub fn schedule<'a>(&'a self) -> &'a Schedule {
            &self.schedule
        }

        /// The maximum lateness, or 0 without jobs.
        pub fn value(&self) -> i64 {
            self.value
        }

        /// The least bound of the nodes still open, which equals `value` after
        /// `Optimal` and is below it after `Feasible`.
        pub fn lower_bound(&self) -> i64 {
            self.lower_bound
        }

        /// The nodes evaluated and the seconds elapsed.
        pub fn statistics(&self) -> Statistics {
            let Statistics { nodes, elapsed } = self.statistics;
            Statistics { nodes, elapsed }
        }
    }

    /// The buffers and the last result of Jackson's preemptive schedule on one machine,
    /// for 1|rj,pmtn|Lmax over plain spans. Once its buffers have grown to the number of
    /// jobs, a solve with no more jobs allocates nothing. Before the first solve, and
    /// after a refused one, it holds the result of no jobs.
    #[diplomat::opaque_mut]
    pub struct JpsWorkspace {
        solver: unary::JpsWorkspace,
        schedule: Schedule,
        witness: Vec<usize>,
    }

    impl JpsWorkspace {
        pub fn create() -> Box<JpsWorkspace> {
            Box::new(JpsWorkspace {
                solver: unary::JpsWorkspace::new(),
                schedule: Schedule(PieceArrays::default()),
                witness: Vec::new(),
            })
        }

        /// Computes Jackson's preemptive schedule of the jobs whose release dates,
        /// processing times and due dates the spans give, one entry per job, in job
        /// order. Times may be negative.
        pub fn solve(
            &mut self,
            release_dates: &[i64],
            processing_times: &[i64],
            due_dates: &[i64],
        ) -> Result<(), SolveError> {
            guarded(SolveError::Panic, || {
                let solved = self.solver.solve(release_dates, processing_times, due_dates);
                // A schedule has at most two pieces per job and a witness at most every
                // job, so later solves with no more jobs find room for both.
                let job_count = self.solver.completions().len();
                self.schedule.0.copy_from(self.solver.schedule(), 2 * job_count);
                self.witness.clear();
                self.witness.reserve(job_count);
                copy_jobs(&mut self.witness, self.solver.witness());
                Ok(solved?)
            })
        }

        /// The pieces in time order, each on machine 0. A job of positive processing
        /// time has only positive pieces, and a job of zero processing time one empty
        /// piece.
        pub fn schedule<'a>(&'a self) -> &'a Schedule {
            &self.schedule
        }

        /// The completion C_j of each job, in job order.
        pub fn completions<'a>(&'a self) -> &'a [i64] {
            self.solver.completions()
        }

        /// The maximum lateness max (C_j − d_j), or none without jobs.
        pub fn max_lateness(&self) -> Option<i64> {
            self.solver.max_lateness()
        }

        /// The witness Ω in increasing order of job id, whose bound
        /// min r(Ω) + p(Ω) − max d(Ω) equals the maximum lateness.
        pub fn witness<'a>(&'a self) -> &'a [usize] {
            &self.witness
        }
    }

    /// The buffers, the search state and the last result of Carlier's branch and bound
    /// for 1|rj,qj|Cmax over spans of heads, processing times and tails. The tails
    /// q_j = −d_j make the makespan the maximum lateness of 1|rj|Lmax. Once its buffers
    /// have grown to the search's size, a solve of no larger search allocates nothing.
    /// Before the first solve, and after a refused one, it holds the result of no jobs,
    /// except that a refused time limit leaves the last result in place.
    #[diplomat::opaque_mut]
    pub struct CarlierWorkspace {
        solver: unary::CarlierWorkspace,
        sequence: Vec<usize>,
    }

    impl CarlierWorkspace {
        pub fn create() -> Box<CarlierWorkspace> {
            Box::new(CarlierWorkspace {
                solver: unary::CarlierWorkspace::new(),
                sequence: Vec::new(),
            })
        }

        /// Finds a schedule of least makespan max (S_j + p_j + q_j) for the jobs whose
        /// heads r_j, processing times p_j and tails q_j the spans give, one entry per
        /// job, in job order, within at most `time_limit` seconds and `node_limit`
        /// search nodes, or `std::nullopt` for no limit. Each job starts at its head or
        /// later. Times may be negative.
        pub fn solve(
            &mut self,
            heads: &[i64],
            processing_times: &[i64],
            tails: &[i64],
            time_limit: Option<f64>,
            node_limit: Option<u64>,
        ) -> Result<(), SolveError> {
            guarded(SolveError::Panic, || {
                let limits = limits(time_limit, node_limit)?;
                let solved = self.solver.solve(heads, processing_times, tails, limits);
                copy_jobs(&mut self.sequence, self.solver.sequence());
                Ok(solved?)
            })
        }

        /// The jobs of the best schedule found, in the order the machine runs them.
        pub fn sequence<'a>(&'a self) -> &'a [usize] {
            &self.sequence
        }

        /// The start of each job in the best schedule found, in job order.
        pub fn starts<'a>(&'a self) -> &'a [i64] {
            self.solver.starts()
        }

        /// The makespan of the best schedule found, or none without jobs.
        pub fn makespan(&self) -> Option<i64> {
            self.solver.makespan()
        }

        /// The least bound of the nodes still open, or none without jobs. It equals the
        /// makespan when the schedule is optimal and is below it otherwise.
        pub fn lower_bound(&self) -> Option<i64> {
            self.solver.lower_bound()
        }

        /// Whether the search closed every node, which proves the schedule optimal.
        pub fn is_optimal(&self) -> bool {
            self.solver.is_optimal()
        }

        /// The nodes the last solve evaluated, the root always among them, and the
        /// seconds it took.
        pub fn statistics(&self) -> Statistics {
            self.solver.statistics().into()
        }
    }

    /// Collects the half-open intervals [start, end) of a fixed-interval instance, with
    /// their weights. Interval ids count up from zero in the order of addition. `build`
    /// checks them.
    #[diplomat::opaque_mut]
    pub struct IntervalInstanceBuilder(Vec<Interval>);

    impl IntervalInstanceBuilder {
        pub fn create() -> Box<IntervalInstanceBuilder> {
            Box::new(IntervalInstanceBuilder(Vec::new()))
        }

        /// Adds the interval [`start`, `end`) of `weight`, and returns its id.
        pub fn add_interval(&mut self, start: i64, end: i64, weight: i64) -> usize {
            self.0.push(Interval { start, end, weight });
            self.0.len() - 1
        }

        /// Returns the instance and leaves this builder empty, even on failure.
        pub fn build(&mut self) -> Result<Box<IntervalInstance>, IntervalError> {
            guarded(IntervalError::Panic, || {
                let intervals = mem::take(&mut self.0);
                Ok(Box::new(IntervalInstance(solvers::intervals::IntervalInstance::new(
                    intervals,
                )?)))
            })
        }
    }

    /// A checked fixed-interval instance. It never changes once it is built.
    #[diplomat::opaque]
    pub struct IntervalInstance(solvers::intervals::IntervalInstance);

    impl IntervalInstance {
        /// Reads an instance in Campion's native fixed-interval format from the file's
        /// bytes.
        pub fn read(input: &[u8]) -> Result<Box<IntervalInstance>, ReadError> {
            guarded(ReadError::Panic, || {
                Ok(Box::new(IntervalInstance(interval_format::read(input)?)))
            })
        }

        pub fn interval_count(&self) -> usize {
            self.0.interval_count()
        }

        /// Whether both instances have the same intervals, with the same ids.
        pub fn equals(&self, other: &IntervalInstance) -> bool {
            self.0 == other.0
        }
    }

    /// The most pairwise disjoint intervals, in increasing order of end, and one stabbing
    /// point per selected interval, which every interval of the instance holds one of.
    #[diplomat::opaque]
    pub struct ActivitySelection {
        intervals: Vec<usize>,
        points: Vec<i64>,
    }

    impl ActivitySelection {
        pub fn intervals<'a>(&'a self) -> &'a [usize] {
            &self.intervals
        }

        pub fn points<'a>(&'a self) -> &'a [i64] {
            &self.points
        }
    }

    /// Pairwise disjoint intervals of the largest total weight, in increasing order of
    /// end, that weight, and points of positive weight, in increasing order of time,
    /// whose weights add up to it.
    #[diplomat::opaque]
    pub struct WeightedSelection {
        intervals: Vec<usize>,
        value: i64,
        point_times: Vec<i64>,
        point_weights: Vec<i64>,
    }

    impl WeightedSelection {
        pub fn intervals<'a>(&'a self) -> &'a [usize] {
            &self.intervals
        }

        pub fn value(&self) -> i64 {
            self.value
        }

        pub fn point_times<'a>(&'a self) -> &'a [i64] {
            &self.point_times
        }

        pub fn point_weights<'a>(&'a self) -> &'a [i64] {
            &self.point_weights
        }
    }

    /// The machine of each interval, in interval id order, the number of machines, and a
    /// time that lies in that many intervals.
    #[diplomat::opaque]
    pub struct IntervalPartition {
        machines: Vec<usize>,
        machine_count: usize,
        point: Option<i64>,
    }

    impl IntervalPartition {
        pub fn machines<'a>(&'a self) -> &'a [usize] {
            &self.machines
        }

        pub fn machine_count(&self) -> usize {
            self.machine_count
        }

        /// A time in `machine_count` intervals, or none without intervals.
        pub fn point(&self) -> Option<i64> {
            self.point
        }
    }

    /// Minimises ΣwjCj on one machine by Smith's rule.
    pub fn smith(instance: &Instance) -> Result<Box<Sequence>, SolveError> {
        guarded(SolveError::Panic, || {
            Ok(Sequence::new(solvers::smith::solve(&instance.0)?))
        })
    }

    /// Minimises Lmax on one machine by Jackson's earliest due date rule.
    pub fn edd(instance: &Instance) -> Result<Box<Sequence>, SolveError> {
        guarded(SolveError::Panic, || {
            Ok(Sequence::new(solvers::edd::solve(&instance.0)?))
        })
    }

    /// Minimises ΣUj on one machine by Moore and Hodgson's algorithm.
    pub fn moore_hodgson(instance: &Instance) -> Result<Box<Sequence>, SolveError> {
        guarded(SolveError::Panic, || {
            Ok(Sequence::new(solvers::moore_hodgson::solve(&instance.0)?))
        })
    }

    /// Minimises ΣwjUj on one machine by Lawler and Moore's dynamic program.
    pub fn lawler_moore(instance: &Instance) -> Result<Box<Sequence>, SolveError> {
        guarded(SolveError::Panic, || {
            Ok(Sequence::new(solvers::lawler_moore::solve(&instance.0)?))
        })
    }

    /// Minimises fmax on one machine with precedences by Lawler's backward algorithm.
    pub fn lawler(instance: &Instance) -> Result<Box<Sequence>, SolveError> {
        guarded(SolveError::Panic, || {
            Ok(Sequence::new(solvers::lawler::solve(&instance.0)?))
        })
    }

    /// Minimises Cmax on identical machines with preemption by McNaughton's wrap-around
    /// rule.
    pub fn mcnaughton(instance: &Instance) -> Result<Box<ParallelSchedule>, SolveError> {
        guarded(SolveError::Panic, || {
            let found = solvers::mcnaughton::solve(&instance.0)?;
            Ok(ParallelSchedule::new(&found.schedule, found.value))
        })
    }

    /// Schedules for Cmax on identical machines by Graham's list scheduling, within
    /// 2 − 1/m of the optimum.
    pub fn list_scheduling(instance: &Instance) -> Result<Box<Approximation>, SolveError> {
        guarded(SolveError::Panic, || {
            Ok(Approximation::new(solvers::list::solve(&instance.0)?))
        })
    }

    /// Schedules for Cmax on identical machines by the longest processing time rule,
    /// within 4/3 − 1/(3m) of the optimum.
    pub fn lpt(instance: &Instance) -> Result<Box<Approximation>, SolveError> {
        guarded(SolveError::Panic, || {
            Ok(Approximation::new(solvers::lpt::solve(&instance.0)?))
        })
    }

    /// Minimises ΣCj on identical machines by the shortest processing time rule.
    pub fn spt(instance: &Instance) -> Result<Box<ParallelSchedule>, SolveError> {
        guarded(SolveError::Panic, || {
            let found = solvers::spt::solve(&instance.0)?;
            Ok(ParallelSchedule::new(&found.schedule, found.value))
        })
    }

    /// Minimises ΣCj on any machines by reducing it to an assignment.
    pub fn assignment(instance: &Instance) -> Result<Box<ParallelSchedule>, SolveError> {
        guarded(SolveError::Panic, || {
            let found = solvers::assignment::solve(&instance.0)?;
            Ok(ParallelSchedule::new(&found.schedule, found.value))
        })
    }

    /// Minimises Lmax on one machine with release dates and preemption by Jackson's
    /// preemptive schedule.
    pub fn jps(instance: &Instance) -> Result<Box<PreemptiveSchedule>, SolveError> {
        guarded(SolveError::Panic, || {
            let found = solvers::jps::solve(&instance.0)?;
            Ok(Box::new(PreemptiveSchedule {
                schedule: Schedule(PieceArrays::new(&found.schedule)),
                value: found.value,
                witness: job_indices(&found.witness),
            }))
        })
    }

    /// Minimises Lmax on one machine with release dates, without preemption, by Carlier's
    /// branch and bound, within at most `time_limit` seconds and `node_limit` search
    /// nodes, or `std::nullopt` for no limit.
    pub fn carlier(
        instance: &Instance,
        time_limit: Option<f64>,
        node_limit: Option<u64>,
    ) -> Result<Box<CarlierSchedule>, SolveError> {
        guarded(SolveError::Panic, || {
            let limits = limits(time_limit, node_limit)?;
            let Report { outcome, statistics } = solvers::carlier::solve(&instance.0, limits)?;
            let lower_bound = outcome.bound().expect("Carlier bounds every schedule it keeps");
            let (status, solution) = match outcome {
                Outcome::Optimal { solution, .. } => (Status::Optimal, solution),
                Outcome::Feasible { solution, .. } => (Status::Feasible, solution),
                Outcome::Infeasible | Outcome::Unknown { .. } => {
                    unreachable!("Carlier always keeps a schedule")
                }
            };
            Ok(Box::new(CarlierSchedule {
                status,
                schedule: Schedule(PieceArrays::new(solution.assignment())),
                value: solution.cost(),
                lower_bound,
                statistics: statistics.into(),
            }))
        })
    }

    /// Selects the most pairwise disjoint intervals of an instance whose weights are all 1.
    pub fn activity_selection(instance: &IntervalInstance) -> Result<Box<ActivitySelection>, SolveError> {
        guarded(SolveError::Panic, || {
            let selection = solvers::activity_selection::solve(&instance.0)?;
            Ok(Box::new(ActivitySelection {
                intervals: selection.intervals.iter().map(|interval| interval.index()).collect(),
                points: selection.points,
            }))
        })
    }

    /// Selects pairwise disjoint intervals of the largest total weight.
    pub fn weighted_intervals(instance: &IntervalInstance) -> Result<Box<WeightedSelection>, SolveError> {
        guarded(SolveError::Panic, || {
            let selection = solvers::weighted_intervals::solve(&instance.0);
            Ok(Box::new(WeightedSelection {
                intervals: selection.intervals.iter().map(|interval| interval.index()).collect(),
                value: selection.value,
                point_times: selection.points.iter().map(|point| point.time).collect(),
                point_weights: selection.points.iter().map(|point| point.weight).collect(),
            }))
        })
    }

    /// Puts every interval on one of the fewest machines, so that no two intervals on a
    /// machine overlap.
    pub fn interval_partitioning(instance: &IntervalInstance) -> Result<Box<IntervalPartition>, SolveError> {
        guarded(SolveError::Panic, || {
            let partition = solvers::interval_partitioning::solve(&instance.0);
            Ok(Box::new(IntervalPartition {
                machines: partition.machines.iter().map(|machine| machine.index()).collect(),
                machine_count: partition.machine_count,
                point: partition.point,
            }))
        })
    }
}
