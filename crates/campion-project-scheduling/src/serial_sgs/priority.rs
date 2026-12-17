//! The priority rules that order activities for the schedule-generation
//! schemes.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use crate::cpm::Analysis;
use crate::model::{ActivityId, Project};

/// A priority rule, which picks the next activity among the eligible ones,
/// those whose predecessors are all scheduled. Ties go to the activity of
/// lowest id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Rule {
    /// Latest finish time: the smallest latest start plus duration first.
    Lft,
    /// Latest start time: the smallest latest start first.
    Lst,
    /// Most total successors: the activity that precedes the most others,
    /// directly or through other activities, first.
    Mts,
    /// Greatest rank positional weight: the largest sum of the activity's own
    /// duration and its immediate successors' durations first.
    Grpw,
}

impl Rule {
    /// Every rule, in declaration order.
    pub const ALL: [Rule; 4] = [Rule::Lft, Rule::Lst, Rule::Mts, Rule::Grpw];

    /// Returns the rule's lower-case name, such as `lft`, which run records use.
    pub fn name(self) -> &'static str {
        match self {
            Rule::Lft => "lft",
            Rule::Lst => "lst",
            Rule::Mts => "mts",
            Rule::Grpw => "grpw",
        }
    }
}

/// Returns the activities in the order the serial scheme picks them under
/// `rule`. `analysis` is the critical path analysis of `project`, which proves
/// its precedences acyclic and gives the latest starts.
pub(crate) fn ordered_activities(project: &Project, rule: Rule, analysis: &Analysis) -> Vec<ActivityId> {
    let successors = successor_lists(project);
    let keys = priority_keys(project, rule, analysis, &successors);
    let order = eligible_order(&successors, &keys);
    debug_assert_eq!(order.len(), successors.len(), "the precedences form no cycle");
    order
}

/// Returns every activity from the highest priority under `rule` to the
/// lowest, ties to the lowest id, whatever the precedences. `analysis` is the
/// critical path analysis of `project`, which gives the latest starts.
pub(crate) fn priority_order(project: &Project, rule: Rule, analysis: &Analysis) -> Vec<ActivityId> {
    let successors = successor_lists(project);
    let keys = priority_keys(project, rule, analysis, &successors);
    by_priority(&keys)
}

pub(crate) fn by_priority(keys: &[i64]) -> Vec<ActivityId> {
    let mut order: Vec<ActivityId> = (0..keys.len()).map(ActivityId).collect();
    order.sort_by_key(|activity| (keys[activity.0], activity.0));
    order
}

/// Returns each activity's immediate successors, each once, in increasing id
/// order.
pub(crate) fn successor_lists(project: &Project) -> Vec<Vec<usize>> {
    let mut successors = vec![Vec::new(); project.activity_count()];
    for precedence in project.precedences() {
        successors[precedence.from.index()].push(precedence.to.index());
    }
    for list in &mut successors {
        list.sort_unstable();
        list.dedup();
    }
    successors
}

/// Returns each activity's key under `rule`, where a smaller key has a higher
/// priority.
pub(crate) fn priority_keys(project: &Project, rule: Rule, analysis: &Analysis, successors: &[Vec<usize>]) -> Vec<i64> {
    let durations = (0..project.activity_count()).map(|index| project.duration(ActivityId(index)));
    match rule {
        Rule::Lft => analysis
            .latest_starts
            .iter()
            .zip(durations)
            .map(|(latest_start, duration)| latest_start + duration)
            .collect(),
        Rule::Lst => analysis.latest_starts.clone(),
        Rule::Mts => total_successor_counts(successors)
            .into_iter()
            .map(|count| -(count as i64))
            .collect(),
        Rule::Grpw => durations
            .zip(successors)
            .map(|(duration, next)| {
                let weight: i64 = next.iter().map(|&to| project.duration(ActivityId(to))).sum();
                -(duration + weight)
            })
            .collect(),
    }
}

/// Returns how many activities each activity precedes, directly or through
/// others. A search from each activity takes O(n (n + m)) time in all for n
/// activities and m distinct successor pairs, and O(n) extra memory.
fn total_successor_counts(successors: &[Vec<usize>]) -> Vec<usize> {
    let mut reached_from = vec![usize::MAX; successors.len()];
    let mut pending = Vec::new();
    (0..successors.len())
        .map(|root| {
            let mut count = 0;
            pending.push(root);
            while let Some(activity) = pending.pop() {
                for &next in &successors[activity] {
                    if reached_from[next] != root {
                        reached_from[next] = root;
                        count += 1;
                        pending.push(next);
                    }
                }
            }
            count
        })
        .collect()
}

/// Repeatedly takes the eligible activity of smallest key, ties to the lowest
/// id, and returns them in that order. The activities on a cycle of successors
/// never become eligible, so the order leaves them and their successors out.
pub(crate) fn eligible_order(successors: &[Vec<usize>], keys: &[i64]) -> Vec<ActivityId> {
    let mut unscheduled_predecessors = vec![0_usize; successors.len()];
    for &next in successors.iter().flatten() {
        unscheduled_predecessors[next] += 1;
    }
    let mut eligible: BinaryHeap<Reverse<(i64, usize)>> = (0..successors.len())
        .filter(|&activity| unscheduled_predecessors[activity] == 0)
        .map(|activity| Reverse((keys[activity], activity)))
        .collect();
    let mut order = Vec::with_capacity(successors.len());
    while let Some(Reverse((_, activity))) = eligible.pop() {
        order.push(ActivityId(activity));
        for &next in &successors[activity] {
            unscheduled_predecessors[next] -= 1;
            if unscheduled_predecessors[next] == 0 {
                eligible.push(Reverse((keys[next], next)));
            }
        }
    }
    order
}
