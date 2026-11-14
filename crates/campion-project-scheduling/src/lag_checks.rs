//! Checks of start times against a project's lags, shared by the checkers of
//! the solvers and by nothing else, so that a mistake in a solver cannot hide
//! here too. The arithmetic is in `i128`, so no claimed start can overflow it.

use crate::model::{ActivityId, Precedence, PrecedenceId, Project};

/// Returns how far `starts` exceed the precedence's lag: below zero if they
/// break it, and zero if it is tight.
pub(crate) fn lag_excess(precedence: &Precedence, starts: &[i64]) -> i128 {
    i128::from(starts[precedence.to.0]) - i128::from(starts[precedence.from.0]) - i128::from(precedence.lag)
}

/// Returns the first precedence that `starts` break.
pub(crate) fn first_broken_lag(project: &Project, starts: &[i64]) -> Option<PrecedenceId> {
    let is_broken = |precedence: &Precedence| lag_excess(precedence, starts) < 0;
    project.precedences().iter().position(is_broken).map(PrecedenceId)
}

/// Returns the (from, to) activities of each precedence that `starts` meet
/// with equality.
pub(crate) fn tight_lags<'a>(
    project: &'a Project,
    starts: &'a [i64],
) -> impl Iterator<Item = (ActivityId, ActivityId)> + 'a {
    project
        .precedences()
        .iter()
        .filter(|precedence| lag_excess(precedence, starts) == 0)
        .map(|precedence| (precedence.from, precedence.to))
}

/// Returns the activity of lowest id that no sequence of `steps`, each from an
/// activity index to another, reaches from an activity marked in `roots`.
pub(crate) fn first_unanchored(roots: Vec<bool>, steps: impl Iterator<Item = (usize, usize)>) -> Option<ActivityId> {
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
