use std::error::Error;
use std::fmt::{self, Display, Formatter};

use super::Analysis;
use crate::model::{ActivityId, Precedence, PrecedenceId, Project};

/// Confirms `analysis` from `project` alone, sharing no code with
/// [`solve`](super::solve), and reports the first problem it finds.
///
/// It requires, in this order:
///
/// 1. A start and a slack per activity.
/// 2. Earliest starts that are potentials: each at 0 or later, finishing by
///    the duration, and meeting every lag.
/// 3. A critical path for a project with activities and none without. The
///    chain starts with an activity at time 0, each of its precedences leaves
///    the activity the chain has reached and is tight under the earliest
///    starts, and its last activity finishes at the duration. Without
///    activities, the duration is 0.
/// 4. Earliest starts that are the earliest: tight lags join each activity to
///    one that starts at 0.
/// 5. A deadline, if there is one, of at least the duration. It is the horizon,
///    and otherwise the duration is.
/// 6. Latest starts that meet every lag and finish by the horizon.
/// 7. Latest starts that are the latest: tight lags join each activity to one
///    that finishes at the horizon.
/// 8. Each slack equal to the latest start minus the earliest start.
///
/// Steps 2 and 3 prove the duration the shortest, since every schedule starts
/// the chain's activities at least as late as the earliest starts do. Step 4
/// shows each earliest start to be the length of a path from time 0, which
/// with step 2 makes it the longest. Steps 6 and 7 prove the latest starts the
/// same way from the horizon. The arithmetic is in `i128`, so no claimed value
/// can overflow.
pub fn check(project: &Project, analysis: &Analysis) -> Result<(), Violation> {
    let activities = project.activity_count();
    let lengths = [
        analysis.earliest_starts.len(),
        analysis.latest_starts.len(),
        analysis.slacks.len(),
    ];
    if let Some(&found) = lengths.iter().find(|&&length| length != activities) {
        return Err(Violation::WrongLength {
            expected: activities,
            found,
        });
    }
    let starts = &analysis.earliest_starts;
    check_earliest_starts(project, starts, analysis.duration)?;
    check_critical_path(project, analysis)?;
    let early_roots = starts.iter().map(|&start| start == 0).collect();
    let early_steps = tight_lags(project, starts).map(|(from, to)| (from.0, to.0));
    if let Some(activity) = first_unanchored(early_roots, early_steps) {
        return Err(Violation::EarlyStartNotTight { activity });
    }

    let horizon = match project.deadline() {
        Some(deadline) if deadline < analysis.duration => {
            return Err(Violation::DeadlineBelowDuration {
                deadline,
                duration: analysis.duration,
            });
        }
        Some(deadline) => deadline,
        None => analysis.duration,
    };
    let latest = &analysis.latest_starts;
    check_latest_starts(project, latest, horizon)?;
    let late_roots = (0..activities)
        .map(|index| finish(project, latest, ActivityId(index)) == i128::from(horizon))
        .collect();
    let late_steps = tight_lags(project, latest).map(|(from, to)| (to.0, from.0));
    if let Some(activity) = first_unanchored(late_roots, late_steps) {
        return Err(Violation::LateStartNotTight { activity });
    }

    for (index, &slack) in analysis.slacks.iter().enumerate() {
        if i128::from(slack) != i128::from(latest[index]) - i128::from(starts[index]) {
            return Err(Violation::WrongSlack {
                activity: ActivityId(index),
            });
        }
    }
    Ok(())
}

/// Checks step 2 of [`check`].
fn check_earliest_starts(project: &Project, starts: &[i64], duration: i64) -> Result<(), Violation> {
    for (index, &start) in starts.iter().enumerate() {
        let activity = ActivityId(index);
        if start < 0 {
            return Err(Violation::EarlyStartBeforeZero { activity });
        }
        if finish(project, starts, activity) > i128::from(duration) {
            return Err(Violation::FinishAfterDuration { activity });
        }
    }
    match first_broken_lag(project, starts) {
        Some(precedence) => Err(Violation::EarlyLagBroken { precedence }),
        None => Ok(()),
    }
}

/// Checks step 3 of [`check`].
fn check_critical_path(project: &Project, analysis: &Analysis) -> Result<(), Violation> {
    let starts = &analysis.earliest_starts;
    let Some(path) = &analysis.critical_path else {
        return match project.activity_count() {
            0 if analysis.duration == 0 => Ok(()),
            0 => Err(Violation::ChainLength { length: 0 }),
            _ => Err(Violation::MissingCriticalPath),
        };
    };
    if starts.get(path.first.0) != Some(&0) {
        return Err(Violation::ChainStart { first: path.first });
    }
    let mut reached = path.first;
    for (position, &id) in path.precedences.iter().enumerate() {
        let continues = project
            .precedences()
            .get(id.0)
            .filter(|precedence| precedence.from == reached && lag_excess(precedence, starts) == 0);
        let Some(precedence) = continues else {
            return Err(Violation::ChainBroken { position });
        };
        reached = precedence.to;
    }
    let length = finish(project, starts, reached);
    if length != i128::from(analysis.duration) {
        return Err(Violation::ChainLength { length });
    }
    Ok(())
}

/// Checks step 6 of [`check`].
fn check_latest_starts(project: &Project, starts: &[i64], horizon: i64) -> Result<(), Violation> {
    for activity in (0..starts.len()).map(ActivityId) {
        if finish(project, starts, activity) > i128::from(horizon) {
            return Err(Violation::LateFinishAfterHorizon { activity });
        }
    }
    match first_broken_lag(project, starts) {
        Some(precedence) => Err(Violation::LateLagBroken { precedence }),
        None => Ok(()),
    }
}

fn finish(project: &Project, starts: &[i64], activity: ActivityId) -> i128 {
    i128::from(starts[activity.0]) + i128::from(project.duration(activity))
}

/// Returns how far `starts` exceed the precedence's lag: below zero if they
/// break it, and zero if it is tight.
fn lag_excess(precedence: &Precedence, starts: &[i64]) -> i128 {
    i128::from(starts[precedence.to.0]) - i128::from(starts[precedence.from.0]) - i128::from(precedence.lag)
}

fn first_broken_lag(project: &Project, starts: &[i64]) -> Option<PrecedenceId> {
    let is_broken = |precedence: &Precedence| lag_excess(precedence, starts) < 0;
    project.precedences().iter().position(is_broken).map(PrecedenceId)
}

/// Returns the (from, to) activities of each precedence that `starts` meet
/// with equality.
fn tight_lags<'a>(project: &'a Project, starts: &'a [i64]) -> impl Iterator<Item = (ActivityId, ActivityId)> + 'a {
    project
        .precedences()
        .iter()
        .filter(|precedence| lag_excess(precedence, starts) == 0)
        .map(|precedence| (precedence.from, precedence.to))
}

/// Returns the activity of lowest id that no sequence of `steps`, each from an
/// activity index to another, reaches from an activity marked in `roots`.
fn first_unanchored(roots: Vec<bool>, steps: impl Iterator<Item = (usize, usize)>) -> Option<ActivityId> {
    let mut successors = vec![Vec::new(); roots.len()];
    for (from, to) in steps {
        successors[from].push(to);
    }
    let mut anchored = roots;
    let mut pending: Vec<usize> = (0..anchored.len()).filter(|&index| anchored[index]).collect();
    while let Some(index) = pending.pop() {
        for &next in &successors[index] {
            if !anchored[next] {
                anchored[next] = true;
                pending.push(next);
            }
        }
    }
    anchored.iter().position(|&is_anchored| !is_anchored).map(ActivityId)
}

/// The reason an [`Analysis`] is not the critical path analysis of a
/// [`Project`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Violation {
    /// The earliest starts, the latest starts or the slacks do not have one
    /// entry per activity.
    WrongLength { expected: usize, found: usize },
    /// The activity's earliest start is before 0.
    EarlyStartBeforeZero { activity: ActivityId },
    /// The activity's earliest finish is after the duration.
    FinishAfterDuration { activity: ActivityId },
    /// The earliest starts break the precedence's lag.
    EarlyLagBroken { precedence: PrecedenceId },
    /// The project has activities but the analysis has no critical path.
    MissingCriticalPath,
    /// The critical path does not start with an activity whose earliest start
    /// is 0.
    ChainStart { first: ActivityId },
    /// The precedence at `position` of the critical path does not exist, does
    /// not leave the activity the chain has reached, or is not tight.
    ChainBroken { position: usize },
    /// The critical path ends at `length` rather than at the duration.
    ChainLength { length: i128 },
    /// No chain of tight lags joins the activity to one that starts at 0, so
    /// its earliest start is too late.
    EarlyStartNotTight { activity: ActivityId },
    /// The project's deadline is below the duration.
    DeadlineBelowDuration { deadline: i64, duration: i64 },
    /// The activity's latest finish is after the horizon.
    LateFinishAfterHorizon { activity: ActivityId },
    /// The latest starts break the precedence's lag.
    LateLagBroken { precedence: PrecedenceId },
    /// No chain of tight lags joins the activity to one that finishes at the
    /// horizon, so its latest start is too early.
    LateStartNotTight { activity: ActivityId },
    /// The activity's slack is not its latest start minus its earliest start.
    WrongSlack { activity: ActivityId },
}

impl Display for Violation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::WrongLength { expected, found } => {
                write!(
                    formatter,
                    "the analysis needs {expected} entries per activity list but has {found}"
                )
            }
            Self::EarlyStartBeforeZero { activity } => {
                write!(
                    formatter,
                    "activity {} has an earliest start before 0",
                    activity.index()
                )
            }
            Self::FinishAfterDuration { activity } => write!(
                formatter,
                "activity {} finishes after the duration at its earliest start",
                activity.index()
            ),
            Self::EarlyLagBroken { precedence } => {
                write!(formatter, "the earliest starts break precedence {}", precedence.index())
            }
            Self::MissingCriticalPath => write!(formatter, "the project has activities but no critical path"),
            Self::ChainStart { first } => write!(
                formatter,
                "the critical path starts with activity {}, which does not start at 0",
                first.index()
            ),
            Self::ChainBroken { position } => {
                write!(
                    formatter,
                    "step {position} of the critical path is not a tight lag that continues it"
                )
            }
            Self::ChainLength { length } => {
                write!(formatter, "the critical path ends at {length}, not at the duration")
            }
            Self::EarlyStartNotTight { activity } => write!(
                formatter,
                "no tight lags join activity {} to time 0, so its earliest start is too late",
                activity.index()
            ),
            Self::DeadlineBelowDuration { deadline, duration } => {
                write!(formatter, "the deadline {deadline} is below the duration {duration}")
            }
            Self::LateFinishAfterHorizon { activity } => write!(
                formatter,
                "activity {} finishes after the horizon at its latest start",
                activity.index()
            ),
            Self::LateLagBroken { precedence } => {
                write!(formatter, "the latest starts break precedence {}", precedence.index())
            }
            Self::LateStartNotTight { activity } => write!(
                formatter,
                "no tight lags join activity {} to the horizon, so its latest start is too early",
                activity.index()
            ),
            Self::WrongSlack { activity } => write!(
                formatter,
                "the slack of activity {} is not its latest start minus its earliest start",
                activity.index()
            ),
        }
    }
}

impl Error for Violation {}
