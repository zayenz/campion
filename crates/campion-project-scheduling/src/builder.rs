use std::collections::BTreeMap;
use std::error::Error;
use std::fmt::{self, Display, Formatter};

use crate::model::{ActivityId, Precedence, PrecedenceId, Project, ResourceId};

impl Project {
    /// Starts an empty project.
    pub fn builder() -> ProjectBuilder {
        ProjectBuilder {
            durations: Vec::new(),
            precedences: Vec::new(),
            capacities: Vec::new(),
            demands: BTreeMap::new(),
            deadline: None,
        }
    }
}

/// Collects the activities, precedences and resources of a [`Project`],
/// checking each as it arrives.
#[derive(Debug)]
pub struct ProjectBuilder {
    durations: Vec<i64>,
    precedences: Vec<Precedence>,
    capacities: Vec<i64>,
    demands: BTreeMap<(ActivityId, ResourceId), i64>,
    deadline: Option<i64>,
}

impl ProjectBuilder {
    /// Adds a renewable resource with `capacity` units available at any time.
    pub fn add_resource(&mut self, capacity: i64) -> Result<ResourceId, BuildError> {
        if capacity < 0 {
            return Err(BuildError::NegativeCapacity(capacity));
        }
        self.capacities.push(capacity);
        Ok(ResourceId(self.capacities.len() - 1))
    }

    /// Adds an activity that runs for `duration`. It demands no resource until
    /// [`set_demand`](Self::set_demand) says otherwise.
    pub fn add_activity(&mut self, duration: i64) -> Result<ActivityId, BuildError> {
        if duration < 0 {
            return Err(BuildError::NegativeDuration(duration));
        }
        self.durations.push(duration);
        Ok(ActivityId(self.durations.len() - 1))
    }

    /// Sets how much of `resource` that `activity` holds while it runs,
    /// replacing any earlier demand.
    pub fn set_demand(&mut self, activity: ActivityId, resource: ResourceId, demand: i64) -> Result<(), BuildError> {
        self.check_activity(activity)?;
        let capacity = *self
            .capacities
            .get(resource.0)
            .ok_or(BuildError::UnknownResource(resource))?;
        if demand < 0 {
            return Err(BuildError::NegativeDemand {
                activity,
                resource,
                demand,
            });
        }
        if demand > capacity {
            return Err(BuildError::DemandAboveCapacity {
                activity,
                resource,
                demand,
                capacity,
            });
        }
        self.demands.insert((activity, resource), demand);
        Ok(())
    }

    /// Adds the minimum lag "`to` starts at least `lag` after `from` starts".
    /// A negative lag lets `to` start before `from`.
    pub fn add_precedence(&mut self, from: ActivityId, to: ActivityId, lag: i64) -> Result<PrecedenceId, BuildError> {
        self.check_activity(from)?;
        self.check_activity(to)?;
        if from == to {
            return Err(BuildError::SelfPrecedence(from));
        }
        self.precedences.push(Precedence { from, to, lag });
        Ok(PrecedenceId(self.precedences.len() - 1))
    }

    /// Adds the maximum lag "`to` starts at most `max_lag` after `from`
    /// starts", which the project stores as the precedence from `to` to `from`
    /// with lag `-max_lag`.
    pub fn add_maximum_lag(
        &mut self,
        from: ActivityId,
        to: ActivityId,
        max_lag: i64,
    ) -> Result<PrecedenceId, BuildError> {
        let lag = max_lag.checked_neg().ok_or(BuildError::TimeRange)?;
        self.add_precedence(to, from, lag)
    }

    /// Requires every activity to finish by `deadline`.
    pub fn set_deadline(&mut self, deadline: i64) -> Result<(), BuildError> {
        if deadline < 0 {
            return Err(BuildError::NegativeDeadline(deadline));
        }
        self.deadline = Some(deadline);
        Ok(())
    }

    /// Checks the time and demand ranges and returns the project.
    ///
    /// Returns [`BuildError::TimeRange`] unless the sum H of all durations and
    /// of the magnitudes of all lags is below `i64::MAX`, which is the infinite
    /// [`Cost`](campion_core::Cost). Every sum of lags along a simple path,
    /// every earliest start and finish, and the horizon of a serial schedule
    /// is then at most H, so solvers can add those times without overflow.
    ///
    /// Returns [`BuildError::DemandRange`] unless the demands on each resource
    /// sum to below `i64::MAX`, so that no resource load can overflow.
    pub fn build(self) -> Result<Project, BuildError> {
        if horizon(&self.durations, &self.precedences).is_none() {
            return Err(BuildError::TimeRange);
        }
        self.check_demand_sums()?;

        let resources = self.capacities.len();
        let mut demands = vec![0; self.durations.len() * resources];
        for (&(activity, resource), &demand) in &self.demands {
            demands[activity.0 * resources + resource.0] = demand;
        }
        Ok(Project {
            durations: self.durations,
            precedences: self.precedences,
            capacities: self.capacities,
            demands,
            deadline: self.deadline,
        })
    }

    fn check_activity(&self, activity: ActivityId) -> Result<(), BuildError> {
        if activity.0 < self.durations.len() {
            Ok(())
        } else {
            Err(BuildError::UnknownActivity(activity))
        }
    }

    fn check_demand_sums(&self) -> Result<(), BuildError> {
        let mut sums = vec![0_i64; self.capacities.len()];
        for (&(_, resource), &demand) in &self.demands {
            let sum = &mut sums[resource.0];
            *sum = sum
                .checked_add(demand)
                .filter(|&sum| sum < i64::MAX)
                .ok_or(BuildError::DemandRange(resource))?;
        }
        Ok(())
    }
}

/// Returns H, the sum of all durations and lag magnitudes, if it is below
/// `i64::MAX`.
fn horizon(durations: &[i64], precedences: &[Precedence]) -> Option<i64> {
    let lag_magnitudes = precedences.iter().map(|precedence| precedence.lag.checked_abs());
    let mut terms = durations.iter().map(|&duration| Some(duration)).chain(lag_magnitudes);
    let sum = terms.try_fold(0_i64, |sum, term| sum.checked_add(term?))?;
    (sum < i64::MAX).then_some(sum)
}

/// The reason [`ProjectBuilder`] refused a project.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuildError {
    /// An activity id does not belong to this builder.
    UnknownActivity(ActivityId),
    /// A resource id does not belong to this builder.
    UnknownResource(ResourceId),
    /// An activity has a negative duration.
    NegativeDuration(i64),
    /// A resource has a negative capacity.
    NegativeCapacity(i64),
    /// An activity demands a negative amount of a resource.
    NegativeDemand {
        activity: ActivityId,
        resource: ResourceId,
        demand: i64,
    },
    /// An activity demands more of a resource than the resource has.
    DemandAboveCapacity {
        activity: ActivityId,
        resource: ResourceId,
        demand: i64,
        capacity: i64,
    },
    /// A precedence has the same activity at both ends.
    SelfPrecedence(ActivityId),
    /// The deadline is negative.
    NegativeDeadline(i64),
    /// The durations and lags are so large that a sum of times could reach
    /// `i64::MAX`.
    TimeRange,
    /// The demands on a resource are so large that its load could reach
    /// `i64::MAX`.
    DemandRange(ResourceId),
}

impl Display for BuildError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownActivity(activity) => write!(formatter, "activity {} does not exist", activity.index()),
            Self::UnknownResource(resource) => write!(formatter, "resource {} does not exist", resource.index()),
            Self::NegativeDuration(duration) => write!(formatter, "the duration {duration} is negative"),
            Self::NegativeCapacity(capacity) => write!(formatter, "the capacity {capacity} is negative"),
            Self::NegativeDemand {
                activity,
                resource,
                demand,
            } => write!(
                formatter,
                "activity {} demands {demand} of resource {}, which is negative",
                activity.index(),
                resource.index()
            ),
            Self::DemandAboveCapacity {
                activity,
                resource,
                demand,
                capacity,
            } => write!(
                formatter,
                "activity {} demands {demand} of resource {}, which has only {capacity}",
                activity.index(),
                resource.index()
            ),
            Self::SelfPrecedence(activity) => {
                write!(formatter, "a precedence joins activity {} to itself", activity.index())
            }
            Self::NegativeDeadline(deadline) => write!(formatter, "the deadline {deadline} is negative"),
            Self::TimeRange => write!(formatter, "the durations and lags are too large to add up safely"),
            Self::DemandRange(resource) => write!(
                formatter,
                "the demands on resource {} are too large to add up safely",
                resource.index()
            ),
        }
    }
}

impl Error for BuildError {}
