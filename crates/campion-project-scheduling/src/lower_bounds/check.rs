use std::error::Error;
use std::fmt::{self, Display, Formatter};

use super::EnergyWitness;
use crate::model::{ActivityId, Project, ResourceId};

impl Project {
    /// Confirms that no schedule of the project finishes by the witness's
    /// horizon, from the project alone and sharing no code with
    /// [`interval_energy`](super::interval_energy), and reports the first
    /// problem it finds.
    ///
    /// It requires, in this order:
    ///
    /// 1. A resource that exists and a window [start, end) with start < end.
    /// 2. Precedences that admit a schedule at all. The check finds each
    ///    activity's head, the longest path to it from time 0, and its tail,
    ///    the longest path from it to the end of the project with its own
    ///    duration included, by relaxing every precedence (i, j, l) until no
    ///    value changes: head_j ≥ head_i + l and tail_i ≥ l + tail_j. A cycle
    ///    of positive total lag never settles.
    /// 3. A horizon of at least every head plus tail, so that each activity has
    ///    a start in [head, horizon − tail].
    /// 4. Contributions of activities that exist, each named once, with a work
    ///    of 0 or more and no more than the activity's overlap with the window
    ///    at both of those extreme starts.
    /// 5. An energy, the sum of each contribution's demand on the resource times
    ///    its work, above the capacity times the window's length.
    ///
    /// Every schedule meets S ≥ head, and every schedule that finishes by the
    /// horizon meets S + tail ≤ horizon, by induction along the precedences.
    /// An activity's overlap with the window is a concave function of its
    /// start, clamped at 0, so over [head, horizon − tail] it is smallest at
    /// one end. Step 4 thus makes each work a time the activity holds its
    /// demand inside the window in every such schedule, and step 5 shows that
    /// the resource cannot supply it. The arithmetic is in `i128`, so no
    /// claimed value can overflow.
    pub fn check_energy_witness(&self, witness: &EnergyWitness) -> Result<(), Violation> {
        let resource = witness.resource;
        if resource.0 >= self.resource_count() {
            return Err(Violation::UnknownResource { resource });
        }
        let (start, end) = (i128::from(witness.start), i128::from(witness.end));
        if start >= end {
            return Err(Violation::EmptyWindow);
        }
        let paths = PathLengths::new(self).ok_or(Violation::PositiveLagCycle)?;
        let length = paths.critical_path_length();
        if i128::from(witness.horizon) < length {
            return Err(Violation::HorizonBelowCriticalPath { length });
        }
        let energy = checked_energy(self, witness, &paths)?;
        let available = i128::from(self.capacity(resource)) * (end - start);
        if energy <= available {
            return Err(Violation::EnergyWithinCapacity { energy, available });
        }
        Ok(())
    }
}

/// Checks step 4 of [`Project::check_energy_witness`] and returns the energy
/// that the contributions demand of the witness's resource.
fn checked_energy(project: &Project, witness: &EnergyWitness, paths: &PathLengths) -> Result<i128, Violation> {
    let (start, end) = (i128::from(witness.start), i128::from(witness.end));
    let horizon = i128::from(witness.horizon);
    let mut seen = vec![false; project.activity_count()];
    let mut energy = 0;
    for contribution in &witness.contributions {
        let activity = contribution.activity;
        let Some(was_seen) = seen.get_mut(activity.0) else {
            return Err(Violation::UnknownActivity { activity });
        };
        if std::mem::replace(was_seen, true) {
            return Err(Violation::RepeatedActivity { activity });
        }
        let duration = i128::from(project.duration(activity));
        let overlap = |begin: i128| (end.min(begin + duration) - start.max(begin)).max(0);
        let earliest = paths.heads[activity.0];
        let latest = horizon - paths.tails[activity.0];
        let work = i128::from(contribution.work);
        if work < 0 || work > overlap(earliest).min(overlap(latest)) {
            return Err(Violation::WorkOutOfRange { activity });
        }
        energy += i128::from(project.demand(activity, witness.resource)) * work;
    }
    Ok(energy)
}

/// The heads and tails of every activity, as step 2 of
/// [`Project::check_energy_witness`] finds them.
struct PathLengths {
    heads: Vec<i128>,
    tails: Vec<i128>,
}

impl PathLengths {
    /// Relaxes every precedence in rounds until no value changes, or returns
    /// `None` if the values still change after one round more than there are
    /// activities.
    fn new(project: &Project) -> Option<Self> {
        let activities = project.activity_count();
        let mut heads = vec![0; activities];
        let mut tails: Vec<i128> = (0..activities)
            .map(|index| i128::from(project.duration(ActivityId(index))))
            .collect();
        for _ in 0..=activities {
            let mut changed = false;
            for precedence in project.precedences() {
                let (from, to, lag) = (precedence.from.0, precedence.to.0, i128::from(precedence.lag));
                if heads[from] + lag > heads[to] {
                    heads[to] = heads[from] + lag;
                    changed = true;
                }
                if lag + tails[to] > tails[from] {
                    tails[from] = lag + tails[to];
                    changed = true;
                }
            }
            if !changed {
                return Some(Self { heads, tails });
            }
        }
        None
    }

    /// Returns the largest head plus tail, or 0 without activities.
    fn critical_path_length(&self) -> i128 {
        self.heads
            .iter()
            .zip(&self.tails)
            .map(|(head, tail)| head + tail)
            .max()
            .unwrap_or(0)
    }
}

/// The reason an [`EnergyWitness`] does not prove that no schedule of a
/// [`Project`] finishes by its horizon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Violation {
    /// The project has no such resource.
    UnknownResource { resource: ResourceId },
    /// The window's start is not before its end.
    EmptyWindow,
    /// The precedences form a cycle of positive total lag, which no schedule
    /// meets.
    PositiveLagCycle,
    /// The horizon is below `length`, the longest chain of lags and a final
    /// duration.
    HorizonBelowCriticalPath { length: i128 },
    /// A contribution names an activity that the project does not have.
    UnknownActivity { activity: ActivityId },
    /// Two contributions name the activity.
    RepeatedActivity { activity: ActivityId },
    /// The activity's work is negative, or more than it must run inside the
    /// window.
    WorkOutOfRange { activity: ActivityId },
    /// The contributions need `energy`, no more than the `available` energy of
    /// the resource inside the window.
    EnergyWithinCapacity { energy: i128, available: i128 },
}

impl Display for Violation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownResource { resource } => {
                write!(formatter, "resource {} does not exist", resource.index())
            }
            Self::EmptyWindow => write!(formatter, "the window's start is not before its end"),
            Self::PositiveLagCycle => write!(formatter, "the precedences form a cycle of positive total lag"),
            Self::HorizonBelowCriticalPath { length } => {
                write!(formatter, "the horizon is below the critical path length {length}")
            }
            Self::UnknownActivity { activity } => {
                write!(formatter, "activity {} does not exist", activity.index())
            }
            Self::RepeatedActivity { activity } => {
                write!(formatter, "activity {} contributes twice", activity.index())
            }
            Self::WorkOutOfRange { activity } => write!(
                formatter,
                "the work of activity {} is negative or more than it must run inside the window",
                activity.index()
            ),
            Self::EnergyWithinCapacity { energy, available } => write!(
                formatter,
                "the contributions need {energy}, within the {available} that the resource offers in the window"
            ),
        }
    }
}

impl Error for Violation {}
