use std::error::Error;
use std::fmt::{self, Display, Formatter};

use super::{Analysis, Consistency, MinimalNetwork};
use crate::lag_checks::{first_broken_lag, first_unanchored, tight_lags};
use crate::model::{ActivityId, PrecedenceId, Project};

impl Project {
    /// Confirms `consistency` from the project alone, sharing no code with
    /// [`solve`](super::solve), and reports the first problem it finds.
    ///
    /// For [`Consistency::Consistent`] it requires, in this order:
    ///
    /// 1. A start per activity.
    /// 2. Earliest starts that form a schedule: each at 0 or later and meeting
    ///    every lag.
    /// 3. Earliest starts that are the earliest: tight lags join each activity to
    ///    one that starts at 0.
    /// 4. Earliest finishes by the deadline, if there is one.
    /// 5. A start sum equal to the sum of the earliest starts.
    /// 6. If there is a minimal network, n × n lags, and for each activity i the
    ///    row of i: lag 0 from i to itself; for every precedence (a, b, l) whose
    ///    a has a lag from i, a lag from i to b of at least that lag plus l; and
    ///    tight lags joining each activity with a lag from i back to i.
    ///
    /// Steps 2 and 3 prove each earliest start the least: step 3 makes it the
    /// length of a path of lags from time 0, which every schedule must allow, and
    /// step 2 makes the starts a schedule. Step 6 proves each lag from i the
    /// length of a longest path from i the same way, and a missing lag one that no
    /// path gives, since every activity that i reaches must have one.
    ///
    /// For [`Consistency::Inconsistent`] it requires a cycle of at least one
    /// precedence, each existing and leaving the activity where the one before it
    /// ends, the last ending where the first starts, with a positive total lag.
    ///
    /// The arithmetic is in `i128`, so no claimed value can overflow.
    pub fn check_stn(&self, consistency: &Consistency) -> Result<(), Violation> {
        match consistency {
            Consistency::Consistent(analysis) => check_analysis(self, analysis),
            Consistency::Inconsistent { cycle } => check_cycle(self, cycle),
        }
    }
}

/// Checks steps 1 to 6 of [`Project::check_stn`].
fn check_analysis(project: &Project, analysis: &Analysis) -> Result<(), Violation> {
    let activities = project.activity_count();
    let starts = &analysis.earliest_starts;
    if starts.len() != activities {
        return Err(Violation::WrongLength {
            expected: activities,
            found: starts.len(),
        });
    }
    if let Some(index) = starts.iter().position(|&start| start < 0) {
        return Err(Violation::StartBeforeZero {
            activity: ActivityId(index),
        });
    }
    if let Some(precedence) = first_broken_lag(project, starts) {
        return Err(Violation::LagBroken { precedence });
    }
    let roots = starts.iter().map(|&start| start == 0).collect();
    let steps = tight_lags(project, starts).map(|(from, to)| (from.0, to.0));
    if let Some(activity) = first_unanchored(roots, steps) {
        return Err(Violation::StartNotTight { activity });
    }

    if let Some(deadline) = project.deadline() {
        let finish = |index: usize| i128::from(starts[index]) + i128::from(project.duration(ActivityId(index)));
        if let Some(index) = (0..activities).find(|&index| finish(index) > i128::from(deadline)) {
            return Err(Violation::DeadlineMissed {
                activity: ActivityId(index),
            });
        }
    }
    let start_sum: i128 = starts.iter().map(|&start| i128::from(start)).sum();
    if start_sum != i128::from(analysis.start_sum) {
        return Err(Violation::WrongStartSum { start_sum });
    }

    match &analysis.minimal_network {
        Some(network) => check_minimal_network(project, network),
        None => Ok(()),
    }
}

/// Checks step 6 of [`Project::check_stn`].
fn check_minimal_network(project: &Project, network: &MinimalNetwork) -> Result<(), Violation> {
    let activities = project.activity_count();
    if network.lags.len() as u128 != (activities as u128).pow(2) {
        return Err(Violation::WrongMinimalNetworkSize {
            activities,
            lags: network.lags.len(),
        });
    }
    if activities == 0 {
        return Ok(());
    }
    for (index, row) in network.lags.chunks_exact(activities).enumerate() {
        check_minimal_row(project, ActivityId(index), row)?;
    }
    Ok(())
}

/// Checks the row of the minimal network that holds the lags from `from`.
fn check_minimal_row(project: &Project, from: ActivityId, row: &[Option<i64>]) -> Result<(), Violation> {
    if row[from.0] != Some(0) {
        return Err(Violation::SelfLagNotZero { activity: from });
    }
    let mut tight_steps = Vec::new();
    for (index, precedence) in project.precedences().iter().enumerate() {
        let Some(tail_lag) = row[precedence.from.0] else {
            continue;
        };
        let implied = i128::from(tail_lag) + i128::from(precedence.lag);
        match row[precedence.to.0].map(i128::from) {
            Some(head_lag) if head_lag == implied => tight_steps.push((precedence.from.0, precedence.to.0)),
            Some(head_lag) if head_lag > implied => {}
            _ => {
                return Err(Violation::MinimalLagBroken {
                    from,
                    precedence: PrecedenceId(index),
                });
            }
        }
    }
    // An activity without a lag from `from` needs no chain.
    let roots = row
        .iter()
        .enumerate()
        .map(|(index, lag)| index == from.0 || lag.is_none())
        .collect();
    match first_unanchored(roots, tight_steps.into_iter()) {
        Some(to) => Err(Violation::MinimalLagNotTight { from, to }),
        None => Ok(()),
    }
}

/// Checks a claimed cycle of lags with a positive total.
fn check_cycle(project: &Project, cycle: &[PrecedenceId]) -> Result<(), Violation> {
    let precedences = project.precedences();
    let Some(first) = cycle.first().and_then(|id| precedences.get(id.0)) else {
        return Err(Violation::CycleBroken { position: 0 });
    };
    let mut reached = first.from;
    let mut total = 0_i128;
    for (position, &id) in cycle.iter().enumerate() {
        let continues = precedences.get(id.0).filter(|precedence| precedence.from == reached);
        let Some(precedence) = continues else {
            return Err(Violation::CycleBroken { position });
        };
        reached = precedence.to;
        total += i128::from(precedence.lag);
    }
    if reached != first.from {
        return Err(Violation::CycleNotClosed);
    }
    if total <= 0 {
        return Err(Violation::CycleNotPositive { total });
    }
    Ok(())
}

/// The reason a [`Consistency`] is not the answer for a [`Project`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Violation {
    /// The earliest starts do not have one entry per activity.
    WrongLength { expected: usize, found: usize },
    /// The activity's earliest start is before 0.
    StartBeforeZero { activity: ActivityId },
    /// The earliest starts break the precedence's lag.
    LagBroken { precedence: PrecedenceId },
    /// No chain of tight lags joins the activity to one that starts at 0, so
    /// its earliest start is too late.
    StartNotTight { activity: ActivityId },
    /// The activity's earliest finish is after the deadline.
    DeadlineMissed { activity: ActivityId },
    /// The start sum is not the sum of the earliest starts, `start_sum`.
    WrongStartSum { start_sum: i128 },
    /// The minimal network does not have n × n lags.
    WrongMinimalNetworkSize { activities: usize, lags: usize },
    /// The minimal network's lag from the activity to itself is not 0.
    SelfLagNotZero { activity: ActivityId },
    /// The minimal network's lags from `from` break the precedence: its first
    /// activity has a lag from `from`, and its second has none or a smaller
    /// one than the precedence implies.
    MinimalLagBroken { from: ActivityId, precedence: PrecedenceId },
    /// No chain of tight lags joins `to` back to `from`, so the minimal
    /// network's lag between them is too large.
    MinimalLagNotTight { from: ActivityId, to: ActivityId },
    /// The precedence at `position` of the cycle does not exist or does not
    /// leave the activity where the one before it ends, or the cycle is empty.
    CycleBroken { position: usize },
    /// The cycle does not end where it starts.
    CycleNotClosed,
    /// The cycle's lags total `total`, which is not positive.
    CycleNotPositive { total: i128 },
}

impl Display for Violation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::WrongLength { expected, found } => {
                write!(
                    formatter,
                    "the analysis needs {expected} earliest starts but has {found}"
                )
            }
            Self::StartBeforeZero { activity } => {
                write!(
                    formatter,
                    "activity {} has an earliest start before 0",
                    activity.index()
                )
            }
            Self::LagBroken { precedence } => {
                write!(formatter, "the earliest starts break precedence {}", precedence.index())
            }
            Self::StartNotTight { activity } => write!(
                formatter,
                "no tight lags join activity {} to time 0, so its earliest start is too late",
                activity.index()
            ),
            Self::DeadlineMissed { activity } => write!(
                formatter,
                "activity {} finishes after the deadline at its earliest start",
                activity.index()
            ),
            Self::WrongStartSum { start_sum } => {
                write!(
                    formatter,
                    "the earliest starts add up to {start_sum}, not to the start sum"
                )
            }
            Self::WrongMinimalNetworkSize { activities, lags } => write!(
                formatter,
                "the minimal network of {activities} activities needs {activities} × {activities} lags but has {lags}"
            ),
            Self::SelfLagNotZero { activity } => write!(
                formatter,
                "the minimal network's lag from activity {} to itself is not 0",
                activity.index()
            ),
            Self::MinimalLagBroken { from, precedence } => write!(
                formatter,
                "the minimal network's lags from activity {} break precedence {}",
                from.index(),
                precedence.index()
            ),
            Self::MinimalLagNotTight { from, to } => write!(
                formatter,
                "no tight lags join activity {} to activity {}, so the minimal network's lag is too large",
                to.index(),
                from.index()
            ),
            Self::CycleBroken { position } => {
                write!(
                    formatter,
                    "step {position} of the cycle is not a precedence that continues it"
                )
            }
            Self::CycleNotClosed => write!(formatter, "the cycle does not end where it starts"),
            Self::CycleNotPositive { total } => {
                write!(formatter, "the cycle's lags total {total}, which is not positive")
            }
        }
    }
}

impl Error for Violation {}
