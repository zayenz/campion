//! Precedences grouped by one of their activities, which the
//! schedule-generation schemes keep in their workspaces.

use crate::model::{ActivityId, Precedence, PrecedenceId, Project};

/// The precedences of a project grouped by the activity at one end, in id
/// order within each group. Refilling it for a project no larger than before
/// allocates nothing.
#[derive(Debug, Clone, Default)]
pub(crate) struct PrecedenceGroups {
    /// The group of activity j is `members[offsets[j]..offsets[j + 1]]`.
    offsets: Vec<usize>,
    members: Vec<PrecedenceId>,
}

impl PrecedenceGroups {
    /// Groups the precedences of `project` by the activity that `end` picks,
    /// such as the one they enter.
    pub(crate) fn fill(&mut self, project: &Project, end: fn(&Precedence) -> ActivityId) {
        let activities = project.activity_count();
        let precedences = project.precedences();
        // A counting sort by the end activity. After the running sum,
        // `offsets[j]` is the end of j's group, and filling the group from its
        // end moves it back to the group's start.
        self.offsets.clear();
        self.offsets.resize(activities + 1, 0);
        for precedence in precedences {
            self.offsets[end(precedence).0] += 1;
        }
        for index in 1..activities {
            self.offsets[index] += self.offsets[index - 1];
        }
        self.offsets[activities] = precedences.len();
        self.members.clear();
        self.members.resize(precedences.len(), PrecedenceId(0));
        for (index, precedence) in precedences.iter().enumerate().rev() {
            let slot = &mut self.offsets[end(precedence).0];
            *slot -= 1;
            self.members[*slot] = PrecedenceId(index);
        }
    }

    /// Returns the precedences in the group of `activity`.
    pub(crate) fn of(&self, activity: ActivityId) -> &[PrecedenceId] {
        &self.members[self.offsets[activity.0]..self.offsets[activity.0 + 1]]
    }
}
