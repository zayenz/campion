//! The `campion::project_scheduling` part of the bridge.
//!
//! A project is an opaque `Project`, built by its builder or read from a native project,
//! PSPLIB or RCPSP/max file, and it never changes. Activity, precedence and resource ids
//! cross as `size_t` values counting from zero in the order of addition, as in Rust. A
//! resource's timetable is the opaque `Profile` workspace. Every result is the one Rust
//! computes.

use campion_core::Cost;
use campion_project_scheduling::cpm::CpmError;
use campion_project_scheduling::formats::{ReadError, ReadErrorKind};
use campion_project_scheduling::serial_sgs::{SgsError, SgsSchedule};
use campion_project_scheduling::stn::{Consistency, StnError};
use campion_project_scheduling::{BuildError, PrecedenceId, Project};

impl From<BuildError> for ffi::BuildError {
    fn from(error: BuildError) -> Self {
        match error {
            BuildError::UnknownActivity(_) => Self::UnknownActivity,
            BuildError::UnknownResource(_) => Self::UnknownResource,
            BuildError::NegativeDuration(_) => Self::NegativeDuration,
            BuildError::NegativeCapacity(_) => Self::NegativeCapacity,
            BuildError::NegativeDemand { .. } => Self::NegativeDemand,
            BuildError::DemandAboveCapacity { .. } => Self::DemandAboveCapacity,
            BuildError::SelfPrecedence(_) => Self::SelfPrecedence,
            BuildError::NegativeDeadline(_) => Self::NegativeDeadline,
            BuildError::TimeRange => Self::TimeRange,
            BuildError::DemandRange(_) => Self::DemandRange,
        }
    }
}

impl From<ReadError> for ffi::ReadError {
    fn from(error: ReadError) -> Self {
        match error.kind {
            ReadErrorKind::Layout { .. } => Self::Layout,
            ReadErrorKind::Build(_) => Self::Model,
        }
    }
}

impl From<CpmError> for ffi::SolveError {
    fn from(error: CpmError) -> Self {
        match error {
            CpmError::Cyclic { .. } => Self::Cyclic,
            CpmError::DeadlineBelowDuration { .. } => Self::DeadlineBelowDuration,
            CpmError::TimeRange => Self::TimeRange,
            CpmError::TooLarge => Self::TooLarge,
        }
    }
}

impl From<StnError> for ffi::SolveError {
    fn from(error: StnError) -> Self {
        match error {
            StnError::DeadlineBelowDuration { .. } => Self::DeadlineBelowDuration,
            StnError::TimeRange => Self::TimeRange,
            StnError::StartSumOverflow => Self::StartSumOverflow,
            StnError::TooLarge => Self::TooLarge,
        }
    }
}

impl From<SgsError> for ffi::SolveError {
    fn from(error: SgsError) -> Self {
        match error {
            SgsError::LagBelowDuration { .. } => Self::NotClassical,
            SgsError::PrecedenceCycle => Self::Cyclic,
            SgsError::Cpm(error) => error.into(),
            SgsError::ListLength { .. }
            | SgsError::UnknownActivity(_)
            | SgsError::RepeatedActivity(_)
            | SgsError::ListBreaksPrecedence { .. }
            | SgsError::ScheduleLength { .. } => {
                unreachable!("the bridge decodes and improves only the lists and schedules of the heuristics")
            }
        }
    }
}

/// The implied lag of a pair that no path of lags joins, below every lag.
const NO_LAG: i64 = -<i64 as Cost>::INFINITY;

fn precedence_indices(precedences: &[PrecedenceId]) -> Vec<usize> {
    precedences.iter().map(|precedence| precedence.index()).collect()
}

/// The outcome of a temporal network solve, flattened. After `Consistent`, the earliest
/// starts, their sum and, if asked for, the minimal network have meaning. After
/// `Inconsistent`, only `cycle` does.
struct FlatStnOutcome {
    status: ffi::StnStatus,
    earliest_starts: Vec<i64>,
    start_sum: i64,
    minimal_network: Vec<i64>,
    cycle: Vec<usize>,
}

impl FlatStnOutcome {
    fn new(consistency: Consistency) -> Self {
        match consistency {
            Consistency::Consistent(analysis) => Self {
                status: ffi::StnStatus::Consistent,
                earliest_starts: analysis.earliest_starts,
                start_sum: analysis.start_sum,
                minimal_network: analysis
                    .minimal_network
                    .map(|network| network.lags.iter().map(|lag| lag.unwrap_or(NO_LAG)).collect())
                    .unwrap_or_default(),
                cycle: Vec::new(),
            },
            Consistency::Inconsistent { cycle } => Self {
                status: ffi::StnStatus::Inconsistent,
                earliest_starts: Vec::new(),
                start_sum: 0,
                minimal_network: Vec::new(),
                cycle: precedence_indices(&cycle),
            },
        }
    }
}

/// A heuristic's schedule with max(LB0, LB1) of its project.
struct BoundedSchedule {
    starts: Vec<i64>,
    makespan: i64,
    lower_bound: i64,
}

impl BoundedSchedule {
    fn new(project: &Project, schedule: SgsSchedule) -> Self {
        let lower_bound = campion_project_scheduling::lower_bounds::lower_bound(project)
            .expect("the heuristic's own critical path analysis of the project succeeded");
        Self {
            starts: schedule.starts,
            makespan: schedule.makespan,
            lower_bound,
        }
    }
}

/// A timetable whose placements and queries keep every sum of times and of loads within
/// `i64`, so that `campion_project_scheduling::cumulative::Profile` never overflows.
/// Every time and duration lies within ±`TIME_BOUND`, and no load exceeds
/// `demand_total`, the sum of the placed demands.
struct CheckedProfile {
    profile: campion_project_scheduling::cumulative::Profile,
    demand_total: i64,
}

/// The largest magnitude of a start or a duration that a `Profile` accepts, 2^61. A
/// finish is then 2^62 at most, and so is every start that a query considers, `from` or
/// a finish, so it and a duration add up to below 2^63.
const TIME_BOUND: i64 = 1 << 61;

impl CheckedProfile {
    fn new(capacity: i64) -> Result<Self, ffi::ProfileError> {
        check_capacity(capacity)?;
        Ok(Self {
            profile: campion_project_scheduling::cumulative::Profile::new(capacity),
            demand_total: 0,
        })
    }

    /// Empties the profile, keeping its buffer.
    fn reset(&mut self, capacity: i64) -> Result<(), ffi::ProfileError> {
        check_capacity(capacity)?;
        self.profile.reset(capacity);
        self.demand_total = 0;
        Ok(())
    }

    fn add(&mut self, start: i64, duration: i64, demand: i64) -> Result<(), ffi::ProfileError> {
        let demand_total = self.checked_demand_total(start, duration, demand)?;
        self.profile.add(start, duration, demand);
        self.demand_total = demand_total;
        Ok(())
    }

    fn earliest_fit(&self, from: i64, duration: i64, demand: i64) -> Result<Option<i64>, ffi::ProfileError> {
        self.checked_demand_total(from, duration, demand)?;
        Ok(self.profile.earliest_fit(from, duration, demand))
    }

    fn fits(&self, start: i64, duration: i64, demand: i64) -> Result<bool, ffi::ProfileError> {
        self.checked_demand_total(start, duration, demand)?;
        Ok(self.profile.fits(start, duration, demand))
    }

    /// Checks an activity against the bounds and returns the placed demands plus its
    /// `demand`.
    fn checked_demand_total(&self, start: i64, duration: i64, demand: i64) -> Result<i64, ffi::ProfileError> {
        if duration < 0 {
            return Err(ffi::ProfileError::NegativeDuration);
        }
        if demand < 0 {
            return Err(ffi::ProfileError::NegativeDemand);
        }
        if !(-TIME_BOUND..=TIME_BOUND).contains(&start) || duration > TIME_BOUND {
            return Err(ffi::ProfileError::TimeRange);
        }
        self.demand_total
            .checked_add(demand)
            .ok_or(ffi::ProfileError::DemandRange)
    }
}

fn check_capacity(capacity: i64) -> Result<(), ffi::ProfileError> {
    if capacity < 0 {
        return Err(ffi::ProfileError::NegativeCapacity);
    }
    Ok(())
}

#[diplomat::bridge]
#[allow(
    clippy::needless_lifetimes,
    reason = "Diplomat requires named lifetimes on borrowed returns"
)]
#[diplomat::abi_rename = "campion_project_scheduling_{0}"]
#[diplomat::attr(auto, namespace = "project_scheduling")]
pub mod ffi {
    use std::mem;

    use campion_project_scheduling as solvers;
    use campion_project_scheduling::formats::{project, psplib, rcpsp_max};
    use campion_project_scheduling::{ActivityId, ResourceId};
    use diplomat_runtime::DiplomatOption;

    use super::{BoundedSchedule, CheckedProfile, FlatStnOutcome, precedence_indices};
    use crate::guarded;

    /// Why the builder refused a value, or `build` a project. Only `build` empties the
    /// builder.
    pub enum BuildError {
        /// An activity id does not belong to this builder.
        UnknownActivity,
        /// A resource id does not belong to this builder.
        UnknownResource,
        /// An activity has a negative duration.
        NegativeDuration,
        /// A resource has a negative capacity.
        NegativeCapacity,
        /// An activity demands a negative amount of a resource.
        NegativeDemand,
        /// An activity demands more of a resource than the resource has.
        DemandAboveCapacity,
        /// A precedence has the same activity at both ends.
        SelfPrecedence,
        /// The deadline is negative.
        NegativeDeadline,
        /// The durations and lags are so large that a sum of times could reach
        /// `INT64_MAX`.
        TimeRange,
        /// The demands on a resource are so large that its load could reach `INT64_MAX`.
        DemandRange,
        /// Campion panicked, which is a bug.
        Panic,
    }

    /// Why a reader refused a file.
    pub enum ReadError {
        /// The file does not have the layout of the format.
        Layout,
        /// The builder refused the file's values, for a reason that `BuildError` names.
        Model,
        /// Campion panicked, which is a bug.
        Panic,
    }

    /// Why a solve returned no result.
    pub enum SolveError {
        /// The precedences form a cycle. `cpm` refuses every cycle, and `stn` handles
        /// them. The heuristics refuse a cycle, which classical lags allow only through
        /// activities of duration zero.
        Cyclic,
        /// The project's deadline is below its earliest duration.
        DeadlineBelowDuration,
        /// The durations and lags are too large for a path search's range rule.
        TimeRange,
        /// The earliest starts that `stn` finds add up to `INT64_MAX` or more.
        StartSumOverflow,
        /// The project has too many activities or precedences, or its minimal network
        /// does not fit in memory.
        TooLarge,
        /// A precedence's lag is below the duration of its first activity, so the
        /// project is not classical RCPSP, which the heuristics need. Every negative and
        /// maximum lag is one of these.
        NotClassical,
        /// Campion panicked, which is a bug.
        Panic,
    }

    /// The priority rule of a schedule-generation scheme. Ties go to the activity of
    /// lowest id.
    #[diplomat::enum_convert(campion_project_scheduling::serial_sgs::Rule)]
    pub enum Rule {
        /// Latest finish time: the smallest latest start plus duration first.
        Lft,
        /// Latest start time: the smallest latest start first.
        Lst,
        /// Most total successors: the activity that precedes the most others, directly
        /// or not, first.
        Mts,
        /// Greatest rank positional weight: the largest own duration plus immediate
        /// successors' durations first.
        Grpw,
    }

    /// A schedule-generation scheme.
    #[diplomat::enum_convert(campion_project_scheduling::multipass::Scheme)]
    pub enum Scheme {
        /// The serial scheme, which builds active schedules.
        Serial,
        /// The parallel scheme, which builds non-delay schedules.
        Parallel,
    }

    /// Whether a project's lags admit a schedule.
    pub enum StnStatus {
        /// Some schedule meets every lag, and the outcome holds the earliest starts.
        Consistent,
        /// No schedule meets every lag, and the outcome holds a cycle of lags with a
        /// positive total that proves it.
        Inconsistent,
    }

    /// Why a `Profile` refused a capacity, a placement or a query.
    pub enum ProfileError {
        /// The capacity is negative.
        NegativeCapacity,
        /// The duration is negative.
        NegativeDuration,
        /// The demand is negative.
        NegativeDemand,
        /// A start or duration has a magnitude above 2^61.
        TimeRange,
        /// The demands placed and the one placed or asked about add up to more than
        /// `INT64_MAX`.
        DemandRange,
        /// Campion panicked, which is a bug. The profile's answers have no meaning until
        /// its next `reset`.
        Panic,
    }

    /// Collects the resources, activities, demands, precedences and deadline of a
    /// project, checking each as it arrives. Ids count up from zero in the order of
    /// addition.
    #[diplomat::opaque_mut]
    pub struct ProjectBuilder(solvers::ProjectBuilder);

    impl ProjectBuilder {
        pub fn create() -> Box<ProjectBuilder> {
            Box::new(ProjectBuilder(solvers::Project::builder()))
        }

        /// Adds a renewable resource with `capacity` units, and returns its id.
        pub fn add_resource(&mut self, capacity: i64) -> Result<usize, BuildError> {
            guarded(BuildError::Panic, || Ok(self.0.add_resource(capacity)?.index()))
        }

        /// Adds an activity of `duration`, and returns its id.
        pub fn add_activity(&mut self, duration: i64) -> Result<usize, BuildError> {
            guarded(BuildError::Panic, || Ok(self.0.add_activity(duration)?.index()))
        }

        /// Sets how many units of `resource` the activity holds while it runs.
        pub fn set_demand(&mut self, activity: usize, resource: usize, demand: i64) -> Result<(), BuildError> {
            guarded(BuildError::Panic, || {
                Ok(self
                    .0
                    .set_demand(ActivityId::new(activity), ResourceId::new(resource), demand)?)
            })
        }

        /// Adds "`second` starts at least `lag` after `first` starts", and returns its
        /// id.
        pub fn add_precedence(&mut self, first: usize, second: usize, lag: i64) -> Result<usize, BuildError> {
            guarded(BuildError::Panic, || {
                let precedence = self
                    .0
                    .add_precedence(ActivityId::new(first), ActivityId::new(second), lag)?;
                Ok(precedence.index())
            })
        }

        /// Adds "`second` starts at most `max_lag` after `first` starts", which is the
        /// precedence from `second` to `first` with lag `-max_lag`, and returns its id.
        pub fn add_maximum_lag(&mut self, first: usize, second: usize, max_lag: i64) -> Result<usize, BuildError> {
            guarded(BuildError::Panic, || {
                let precedence = self
                    .0
                    .add_maximum_lag(ActivityId::new(first), ActivityId::new(second), max_lag)?;
                Ok(precedence.index())
            })
        }

        /// Sets the time by which every activity must finish.
        pub fn set_deadline(&mut self, deadline: i64) -> Result<(), BuildError> {
            guarded(BuildError::Panic, || Ok(self.0.set_deadline(deadline)?))
        }

        /// Returns the project and leaves this builder empty, even on failure.
        pub fn build(&mut self) -> Result<Box<Project>, BuildError> {
            guarded(BuildError::Panic, || {
                let builder = mem::replace(&mut self.0, solvers::Project::builder());
                Ok(Box::new(Project(builder.build()?)))
            })
        }
    }

    /// A checked project. It never changes once it is built.
    #[diplomat::opaque]
    pub struct Project(solvers::Project);

    impl Project {
        /// Reads a project in Campion's native project format from the file's bytes.
        pub fn read(input: &[u8]) -> Result<Box<Project>, ReadError> {
            guarded(ReadError::Panic, || Ok(Box::new(Project(project::read(input)?))))
        }

        /// Reads a PSPLIB single-mode `.sm` file from its bytes.
        pub fn read_psplib(input: &[u8]) -> Result<Box<Project>, ReadError> {
            guarded(ReadError::Panic, || Ok(Box::new(Project(psplib::read(input)?))))
        }

        /// Reads an RCPSP/max file in the ProGen/max layout from its bytes.
        pub fn read_rcpsp_max(input: &[u8]) -> Result<Box<Project>, ReadError> {
            guarded(ReadError::Panic, || Ok(Box::new(Project(rcpsp_max::read(input)?))))
        }

        pub fn activity_count(&self) -> usize {
            self.0.activity_count()
        }

        pub fn precedence_count(&self) -> usize {
            self.0.precedences().len()
        }

        pub fn resource_count(&self) -> usize {
            self.0.resource_count()
        }

        /// The time by which every activity must finish, if the project has one.
        pub fn deadline(&self) -> Option<i64> {
            self.0.deadline()
        }

        /// Whether both projects have the same activities, precedences, resources and
        /// deadline, with the same ids.
        pub fn equals(&self, other: &Project) -> bool {
            self.0 == other.0
        }
    }

    /// A chain of precedences, each tight under the earliest starts, from `first`, which
    /// starts at 0, to an activity that finishes at the project duration.
    #[diplomat::opaque]
    pub struct CriticalPath {
        first: usize,
        precedences: Vec<usize>,
    }

    impl CriticalPath {
        /// The activity that starts the chain.
        pub fn first(&self) -> usize {
            self.first
        }

        /// The precedences in chain order: the first leaves `first`, and each later one
        /// leaves the activity that the one before it enters.
        pub fn precedences<'a>(&'a self) -> &'a [usize] {
            &self.precedences
        }
    }

    /// The critical path method's analysis of a project. The per-activity values are in
    /// id order.
    #[diplomat::opaque]
    pub struct CpmAnalysis(solvers::cpm::Analysis, Option<Box<CriticalPath>>);

    impl CpmAnalysis {
        /// The largest earliest finish, or 0 without activities.
        pub fn duration(&self) -> i64 {
            self.0.duration
        }

        pub fn earliest_starts<'a>(&'a self) -> &'a [i64] {
            &self.0.earliest_starts
        }

        /// Each activity's latest start against the deadline, or against the duration
        /// if the project has no deadline.
        pub fn latest_starts<'a>(&'a self) -> &'a [i64] {
            &self.0.latest_starts
        }

        /// Each activity's latest start minus its earliest start.
        pub fn slacks<'a>(&'a self) -> &'a [i64] {
            &self.0.slacks
        }

        /// A critical path, or none for a project without activities.
        pub fn critical_path<'a>(&'a self) -> Option<&'a CriticalPath> {
            self.1.as_deref()
        }
    }

    /// Whether a project's lags admit a schedule, with the witness either way. After
    /// `Consistent`, `cycle` is empty. After `Inconsistent`, only `cycle` has meaning.
    #[diplomat::opaque]
    pub struct StnOutcome(FlatStnOutcome);

    impl StnOutcome {
        pub fn status(&self) -> StnStatus {
            self.0.status
        }

        /// Each activity's earliest start, in id order.
        pub fn earliest_starts<'a>(&'a self) -> &'a [i64] {
            &self.0.earliest_starts
        }

        /// The sum of the earliest starts.
        pub fn start_sum(&self) -> i64 {
            self.0.start_sum
        }

        /// The minimal network, if it was asked for, and empty otherwise: the implied lag
        /// from activity i to activity j at i · n + j, for n activities, or
        /// `-campion::graph::INF` where no path of lags joins them.
        pub fn minimal_network<'a>(&'a self) -> &'a [i64] {
            &self.0.minimal_network
        }

        /// Precedences in cycle order whose lags have a positive total: the first leaves
        /// the activity where the last ends, and each later one leaves the activity where
        /// the one before it ends.
        pub fn cycle<'a>(&'a self) -> &'a [usize] {
            &self.0.cycle
        }
    }

    /// A heuristic's schedule of a classical RCPSP project: each activity's start in id
    /// order, the makespan, and max(LB0, LB1), a lower bound on every schedule's makespan.
    #[diplomat::opaque]
    pub struct SgsSchedule(BoundedSchedule);

    impl SgsSchedule {
        pub fn starts<'a>(&'a self) -> &'a [i64] {
            &self.0.starts
        }

        pub fn makespan(&self) -> i64 {
            self.0.makespan
        }

        pub fn lower_bound(&self) -> i64 {
            self.0.lower_bound
        }
    }

    /// The best schedule of multipass, as `SgsSchedule` has it, with the scheme and rule
    /// of the pass that built it.
    #[diplomat::opaque]
    pub struct MultipassSchedule {
        schedule: BoundedSchedule,
        scheme: Scheme,
        rule: Rule,
    }

    impl MultipassSchedule {
        pub fn starts<'a>(&'a self) -> &'a [i64] {
            &self.schedule.starts
        }

        pub fn makespan(&self) -> i64 {
            self.schedule.makespan
        }

        pub fn lower_bound(&self) -> i64 {
            self.schedule.lower_bound
        }

        pub fn scheme(&self) -> Scheme {
            self.scheme
        }

        pub fn rule(&self) -> Rule {
            self.rule
        }
    }

    /// The timetable of one renewable resource: the load that placed activities put on it
    /// over time. An activity placed at start S with duration p holds its demand over
    /// [S, S + p). The profile does not check placements against the capacity, so a
    /// caller may overload it on purpose. Once its buffer has grown to the number of
    /// placements, `reset` and the same placements again allocate nothing.
    ///
    /// Starts and durations have magnitudes of 2^61 at most, durations and demands are
    /// not negative, and the demands placed and the one placed or asked about add up to
    /// `INT64_MAX` at most, so no sum overflows. A refused call leaves the profile as it was.
    #[diplomat::opaque_mut]
    pub struct Profile(CheckedProfile);

    impl Profile {
        /// Creates an empty profile of a resource with `capacity` units.
        pub fn create(capacity: i64) -> Result<Box<Profile>, ProfileError> {
            Ok(Box::new(Profile(CheckedProfile::new(capacity)?)))
        }

        /// Empties the profile and gives it `capacity`, keeping its buffer.
        pub fn reset(&mut self, capacity: i64) -> Result<(), ProfileError> {
            self.0.reset(capacity)
        }

        pub fn capacity(&self) -> i64 {
            self.0.profile.capacity()
        }

        pub fn load_at(&self, time: i64) -> i64 {
            self.0.profile.load_at(time)
        }

        /// Places an activity that holds `demand` units from `start` for `duration`.
        pub fn add(&mut self, start: i64, duration: i64, demand: i64) -> Result<(), ProfileError> {
            guarded(ProfileError::Panic, || self.0.add(start, duration, demand))
        }

        /// The earliest start from `from` on at which an activity of `duration` and
        /// `demand` keeps the load within the capacity throughout, or none if `demand` is
        /// above the capacity. An activity of duration zero or demand zero fits at `from`.
        pub fn earliest_fit(&self, from: i64, duration: i64, demand: i64) -> Result<DiplomatOption<i64>, ProfileError> {
            guarded(ProfileError::Panic, || {
                Ok(self.0.earliest_fit(from, duration, demand)?.into())
            })
        }

        /// Whether an activity of `duration` and `demand` that starts at `start` keeps the
        /// load within the capacity throughout.
        pub fn fits(&self, start: i64, duration: i64, demand: i64) -> Result<bool, ProfileError> {
            guarded(ProfileError::Panic, || self.0.fits(start, duration, demand))
        }
    }

    /// Finds the earliest and latest starts, the slacks and a critical path of an acyclic
    /// project's lag network, ignoring resources.
    pub fn cpm(project: &Project) -> Result<Box<CpmAnalysis>, SolveError> {
        guarded(SolveError::Panic, || {
            let analysis = solvers::cpm::solve(&project.0)?;
            let critical_path = analysis.critical_path.as_ref().map(|path| {
                Box::new(CriticalPath {
                    first: path.first.index(),
                    precedences: precedence_indices(&path.precedences),
                })
            });
            Ok(Box::new(CpmAnalysis(analysis, critical_path)))
        })
    }

    /// Decides whether the lags of a project admit a schedule, as a simple temporal
    /// network, and finds the minimal network of a consistent one if `minimal_network`.
    pub fn stn(project: &Project, minimal_network: bool) -> Result<Box<StnOutcome>, SolveError> {
        guarded(SolveError::Panic, || {
            let options = solvers::stn::Options { minimal_network };
            let consistency = solvers::stn::solve(&project.0, options)?;
            Ok(Box::new(StnOutcome(FlatStnOutcome::new(consistency))))
        })
    }

    /// Schedules a classical RCPSP project by the serial scheme under `rule`.
    pub fn serial_sgs(project: &Project, rule: Rule) -> Result<Box<SgsSchedule>, SolveError> {
        guarded(SolveError::Panic, || {
            let schedule = solvers::serial_sgs::solve(&project.0, rule.into())?;
            Ok(Box::new(SgsSchedule(BoundedSchedule::new(&project.0, schedule))))
        })
    }

    /// Schedules a classical RCPSP project by the parallel scheme under `rule`.
    pub fn parallel_sgs(project: &Project, rule: Rule) -> Result<Box<SgsSchedule>, SolveError> {
        guarded(SolveError::Panic, || {
            let schedule = solvers::parallel_sgs::solve(&project.0, rule.into())?;
            Ok(Box::new(SgsSchedule(BoundedSchedule::new(&project.0, schedule))))
        })
    }

    /// Keeps the first schedule of least makespan of both schemes under every rule.
    pub fn multipass(project: &Project) -> Result<Box<MultipassSchedule>, SolveError> {
        guarded(SolveError::Panic, || {
            let best = solvers::multipass::solve(&project.0)?;
            Ok(Box::new(MultipassSchedule {
                schedule: BoundedSchedule::new(&project.0, best.schedule),
                scheme: best.scheme.into(),
                rule: best.rule.into(),
            }))
        })
    }

    /// Improves the multipass schedule of a classical RCPSP project by forward-backward
    /// justification.
    pub fn forward_backward(project: &Project) -> Result<Box<SgsSchedule>, SolveError> {
        guarded(SolveError::Panic, || {
            let schedule = solvers::forward_backward::solve(&project.0)?;
            Ok(Box::new(SgsSchedule(BoundedSchedule::new(&project.0, schedule))))
        })
    }
}
