/// Identifies an activity. Activity ids count up from zero in the order the
/// builder added the activities.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ActivityId(pub(crate) usize);

impl ActivityId {
    /// Creates the id of the activity at `index`, whether or not that activity
    /// exists.
    pub fn new(index: usize) -> Self {
        Self(index)
    }

    /// Returns the position of the activity in the project.
    pub fn index(self) -> usize {
        self.0
    }
}

/// Identifies a precedence. Precedence ids count up from zero in the order the
/// builder added the precedences, minimum and maximum lags alike.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PrecedenceId(pub(crate) usize);

impl PrecedenceId {
    /// Creates the id of the precedence at `index`, whether or not that
    /// precedence exists.
    pub fn new(index: usize) -> Self {
        Self(index)
    }

    /// Returns the position of the precedence in [`Project::precedences`].
    pub fn index(self) -> usize {
        self.0
    }
}

/// Identifies a renewable resource. Resource ids count up from zero in the
/// order the builder added the resources.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ResourceId(pub(crate) usize);

impl ResourceId {
    /// Creates the id of the resource at `index`, whether or not that resource
    /// exists.
    pub fn new(index: usize) -> Self {
        Self(index)
    }

    /// Returns the position of the resource in the project.
    pub fn index(self) -> usize {
        self.0
    }
}

/// A generalised start-to-start precedence: the start of `to` is at least the
/// start of `from` plus `lag`, for a lag of either sign.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Precedence {
    pub from: ActivityId,
    pub to: ActivityId,
    pub lag: i64,
}

/// One start time per activity, in id order.
pub type Schedule = Vec<i64>;

/// A checked project: activities with durations, generalised precedences,
/// renewable resources with the activities' demands, and an optional deadline.
///
/// [`ProjectBuilder`](crate::ProjectBuilder) is the only way to make one. The
/// read methods panic if an id does not belong to the project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    pub(crate) durations: Vec<i64>,
    pub(crate) precedences: Vec<Precedence>,
    pub(crate) capacities: Vec<i64>,
    /// One demand per activity and resource, activity-major.
    pub(crate) demands: Vec<i64>,
    pub(crate) deadline: Option<i64>,
}

impl Project {
    /// Returns the number of activities.
    pub fn activity_count(&self) -> usize {
        self.durations.len()
    }

    /// Returns how long `activity` runs.
    pub fn duration(&self, activity: ActivityId) -> i64 {
        self.durations[activity.0]
    }

    /// Returns every precedence, in id order.
    pub fn precedences(&self) -> &[Precedence] {
        &self.precedences
    }

    /// Returns the precedence with id `precedence`.
    pub fn precedence(&self, precedence: PrecedenceId) -> Precedence {
        self.precedences[precedence.0]
    }

    /// Returns the number of resources.
    pub fn resource_count(&self) -> usize {
        self.capacities.len()
    }

    /// Returns how much of `resource` is available at any time.
    pub fn capacity(&self, resource: ResourceId) -> i64 {
        self.capacities[resource.0]
    }

    /// Returns how much of `resource` that `activity` holds while it runs, or
    /// 0 if the builder set no demand.
    pub fn demand(&self, activity: ActivityId, resource: ResourceId) -> i64 {
        let resources = self.resource_count();
        let demands = &self.demands[activity.0 * resources..(activity.0 + 1) * resources];
        demands[resource.0]
    }

    /// Returns the time by which every activity must finish, if there is one.
    pub fn deadline(&self) -> Option<i64> {
        self.deadline
    }
}
