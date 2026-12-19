//! Irving's stable roommates algorithm (solver `stable.roommates`), which finds a
//! stable matching of a roommates instance or proves that none exists.
//!
//! Phase one is a proposal sequence that shortens the lists. Phase two finds and
//! eliminates rotations until each agent has at most one entry left. Lists may be
//! incomplete, following Gusfield and Irving, section 4.5: an agent whose list
//! empties in phase one is unmatched in every stable matching, and phase two still
//! runs on the others. A rotation whose agents form an odd party, in Tan's sense,
//! cannot be eliminated without emptying a list, so it is set aside and the search
//! continues. Any odd party means that no stable matching exists, and the
//! [stable partition](RoommatesOutcome::Infeasible) that the algorithm then returns
//! proves it:
//!
//! ```
//! use campion_stable_matching::roommates::{RoommatesOutcome, stable_matching};
//! use campion_stable_matching::{AgentId, Roommates};
//!
//! let ids = |ids: [u32; 3]| ids.map(AgentId::new).to_vec();
//! let [a, b, c] = [0, 1, 2].map(AgentId::new);
//! // a, b and c rank each other in a cycle, and everyone ranks d last.
//! let instance = Roommates::new(vec![ids([1, 2, 3]), ids([2, 0, 3]), ids([0, 1, 3]), ids([0, 1, 2])])?;
//!
//! let RoommatesOutcome::Infeasible { parties } = stable_matching(&instance) else {
//!     panic!("Gale and Shapley's example has no stable matching");
//! };
//! assert_eq!(parties, [vec![a, b, c]]);
//! assert_eq!(instance.check_no_stable_matching(&parties), Ok(()));
//! # Ok::<(), campion_stable_matching::ModelError>(())
//! ```
//!
//! Phase one takes time linear in the total length of the lists. Phase two keeps
//! Irving's search sequence between rotations, and compares the agents of each
//! rotation by sorting them, so a solve takes O(m log n) time for n agents and lists
//! of total length m, against the O(m) of the source.

use std::collections::BTreeSet;

use crate::{AgentId, Roommates};

#[cfg(test)]
mod timing;

/// The result of [`stable_matching`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RoommatesOutcome {
    /// A stable matching, with each pair as the lower id and then the higher, in
    /// order of the lower id. Agents in no pair are unmatched.
    Stable(Vec<[AgentId; 2]>),
    /// No stable matching exists, and `parties` is a stable partition that proves
    /// it, which [`Roommates::check_no_stable_matching`] confirms.
    ///
    /// Each party lists its agents in cyclic order, each agent followed by its
    /// successor, the first agent of its remaining list. At least one party is odd
    /// with three or more agents, and the others are pairs. Parties start at their
    /// lowest id and come in order of it. Agents in no party are alone.
    Infeasible { parties: Vec<Vec<AgentId>> },
}

/// Returns a stable matching of `instance`, or a stable partition that proves that
/// none exists, as the [module documentation](self) describes.
pub fn stable_matching(instance: &Roommates) -> RoommatesOutcome {
    let mut table = Table::new(instance);
    table.propose();
    let mut parties = table.eliminate_rotations();
    let pairs = table.pairs();
    if parties.is_empty() {
        return RoommatesOutcome::Stable(pairs);
    }
    parties.extend(pairs.into_iter().map(Vec::from));
    parties.sort_unstable_by_key(|party| party[0]);
    RoommatesOutcome::Infeasible { parties }
}

/// The reduced lists of one solve. An entry is deleted from both agents' lists at
/// once, so acceptability stays mutual.
///
/// After phase one the table is stable: x's first entry is y exactly when y's last
/// entry is x. Phase two keeps that, until each list has at most one entry.
struct Table<'a> {
    instance: &'a Roommates,
    lists: Vec<ReducedList>,
}

impl<'a> Table<'a> {
    fn new(instance: &'a Roommates) -> Self {
        let agents = (0..instance.agent_count()).map(AgentId::new);
        let lists = agents
            .map(|agent| ReducedList::new(instance.list(agent).len()))
            .collect();
        Self { instance, lists }
    }

    /// Phase one. A free agent proposes to the first entry of its list, which holds
    /// it and deletes every entry it ranks below the proposer. That frees the agent
    /// it held before. An agent whose list empties stays out.
    fn propose(&mut self) {
        let agent_count = self.instance.agent_count();
        let mut holders: Vec<Option<AgentId>> = vec![None; agent_count as usize];
        let mut free: Vec<AgentId> = (0..agent_count).rev().map(AgentId::new).collect();
        while let Some(proposer) = free.pop() {
            let Some(position) = self.lists[proposer.index()].first() else {
                continue;
            };
            let receiver = self.instance.list(proposer)[position];
            // The proposer is still on the receiver's list, so the receiver prefers
            // it to the agent it holds, whose entry the truncation deletes.
            if let Some(rejected) = holders[receiver.index()].replace(proposer) {
                free.push(rejected);
            }
            self.truncate(receiver, self.instance.reverse_rank(proposer, position) as usize + 1);
        }
    }

    /// Phase two. Eliminates rotations until each list has at most one entry, sets
    /// aside those whose agents form an odd party, and returns the odd parties.
    fn eliminate_rotations(&mut self) -> Vec<Vec<AgentId>> {
        let mut odd_parties = Vec::new();
        let mut search = RotationSearch::new(self.instance.agent_count());
        while let Some(rotation) = search.next_rotation(self) {
            if self.forms_odd_party(&rotation) {
                odd_parties.extend(self.set_aside(&rotation));
            } else {
                self.eliminate(&rotation);
            }
        }
        odd_parties
    }

    /// Returns the pairs of agents whose lists hold just each other, as the lower id
    /// and then the higher, in order of the lower id.
    fn pairs(&self) -> Vec<[AgentId; 2]> {
        let agents = (0..self.instance.agent_count()).map(AgentId::new);
        agents
            .filter_map(|agent| {
                let partner = self.first(agent)?;
                (agent < partner).then_some([agent, partner])
            })
            .collect()
    }

    /// Returns whether `rotation` is singular, its own dual in Gusfield and Irving's
    /// terms: each of its x-agents has just two entries left, and its y-agents, the
    /// first entries of its x-agents, are its x-agents. Eliminating it would empty
    /// a list, and its agents form an odd party of every stable partition (Tan
    /// 1991).
    fn forms_odd_party(&self, rotation: &[AgentId]) -> bool {
        let has_exactly_two_entries = |&agent: &AgentId| self.second(agent) == self.last(agent);
        if !rotation.iter().all(has_exactly_two_entries) {
            return false;
        }
        let mut x_agents = rotation.to_vec();
        let mut y_agents: Vec<AgentId> = rotation
            .iter()
            .map(|&agent| self.first(agent).expect("a rotation's agents have two entries"))
            .collect();
        x_agents.sort_unstable();
        y_agents.sort_unstable();
        x_agents == y_agents
    }

    /// Removes the agents of an odd-party `rotation` from the table, and returns
    /// their parties, each from its lowest agent along first entries.
    ///
    /// Their lists hold only each other, so the rest of the table stays as it was.
    fn set_aside(&mut self, rotation: &[AgentId]) -> Vec<Vec<AgentId>> {
        let mut parties = Vec::new();
        let mut unvisited: BTreeSet<AgentId> = rotation.iter().copied().collect();
        while let Some(start) = unvisited.pop_first() {
            let mut party = vec![start];
            let mut agent = self.successor(start);
            while agent != start {
                unvisited.remove(&agent);
                party.push(agent);
                agent = self.successor(agent);
            }
            parties.push(party);
        }
        for &agent in rotation {
            self.truncate(agent, 0);
        }
        parties
    }

    /// Eliminates `rotation`: the second entry of each x-agent deletes every entry
    /// it ranks below that agent, which becomes its last.
    fn eliminate(&mut self, rotation: &[AgentId]) {
        let seconds: Vec<usize> = rotation
            .iter()
            .map(|&agent| {
                self.lists[agent.index()]
                    .second()
                    .expect("a rotation's agents have two entries")
            })
            .collect();
        for (&agent, position) in rotation.iter().zip(seconds) {
            let second = self.instance.list(agent)[position];
            self.truncate(second, self.instance.reverse_rank(agent, position) as usize + 1);
        }
        for &agent in rotation {
            assert!(
                self.first(agent).is_some(),
                "only a rotation that forms an odd party empties a list"
            );
        }
    }

    /// Deletes every entry of `agent`'s list from position `len` on, as
    /// [`Vec::truncate`] does.
    fn truncate(&mut self, agent: AgentId, len: usize) {
        let end = self.lists[agent.index()].end;
        for position in len..end {
            if !self.lists[agent.index()].is_deleted[position] {
                self.delete(agent, position);
            }
        }
    }

    /// Deletes the entry at `position` of `agent`'s list, and the matching entry of
    /// the other agent's list.
    fn delete(&mut self, agent: AgentId, position: usize) {
        let other = self.instance.list(agent)[position];
        let reverse = self.instance.reverse_rank(agent, position) as usize;
        self.lists[agent.index()].delete(position);
        self.lists[other.index()].delete(reverse);
    }

    fn first(&self, agent: AgentId) -> Option<AgentId> {
        let position = self.lists[agent.index()].first()?;
        Some(self.instance.list(agent)[position])
    }

    fn second(&self, agent: AgentId) -> Option<AgentId> {
        let position = self.lists[agent.index()].second()?;
        Some(self.instance.list(agent)[position])
    }

    fn last(&self, agent: AgentId) -> Option<AgentId> {
        let position = self.lists[agent.index()].last()?;
        Some(self.instance.list(agent)[position])
    }

    /// Returns the successor of an agent of an odd party: its first entry.
    fn successor(&self, agent: AgentId) -> AgentId {
        self.first(agent).expect("an odd party's agents have two entries")
    }

    fn has_second_entry(&self, agent: AgentId) -> bool {
        self.lists[agent.index()].second().is_some()
    }
}

/// What remains of one agent's list, as deletion flags over its positions in the
/// instance. The cursors only move inwards, so keeping them up to date takes time
/// linear in the list's length over a whole solve.
struct ReducedList {
    is_deleted: Vec<bool>,
    /// The position of the first remaining entry, or `end` if none remains.
    first: usize,
    /// The position of the second remaining entry, or at least `end` if fewer than
    /// two remain.
    second: usize,
    /// One past the position of the last remaining entry, or `first` if none
    /// remains.
    end: usize,
}

impl ReducedList {
    fn new(len: usize) -> Self {
        Self {
            is_deleted: vec![false; len],
            first: 0,
            second: 1,
            end: len,
        }
    }

    fn first(&self) -> Option<usize> {
        (self.first < self.end).then_some(self.first)
    }

    fn second(&self) -> Option<usize> {
        (self.second < self.end).then_some(self.second)
    }

    fn last(&self) -> Option<usize> {
        (self.first < self.end).then(|| self.end - 1)
    }

    fn delete(&mut self, position: usize) {
        self.is_deleted[position] = true;
        while self.first < self.end && self.is_deleted[self.end - 1] {
            self.end -= 1;
        }
        while self.first < self.end && self.is_deleted[self.first] {
            self.first += 1;
        }
        self.second = self.second.max(self.first + 1);
        while self.second < self.end && self.is_deleted[self.second] {
            self.second += 1;
        }
    }
}

/// Irving's search for rotations. Its sequence of agents p_0, p_1, ... has
/// p_(i+1) = last(second(p_i)), and the first agent to repeat closes a rotation,
/// whose x-agents run from that agent to the end of the sequence.
///
/// Eliminating a rotation, or setting it aside, leaves the links of the sequence
/// before it intact, so the next search continues from what is left, after
/// dropping an agent that no longer has two entries from its end.
struct RotationSearch {
    sequence: Vec<AgentId>,
    is_in_sequence: Vec<bool>,
    /// Every agent below this has fewer than two entries. Lists only shrink, so it
    /// only moves up.
    next_start: u32,
}

impl RotationSearch {
    fn new(agent_count: u32) -> Self {
        Self {
            sequence: Vec::new(),
            is_in_sequence: vec![false; agent_count as usize],
            next_start: 0,
        }
    }

    /// Returns the x-agents of a rotation of `table` in order, or `None` when every
    /// list has at most one entry.
    fn next_rotation(&mut self, table: &Table) -> Option<Vec<AgentId>> {
        while let Some(&end) = self.sequence.last() {
            if table.has_second_entry(end) {
                break;
            }
            self.pop();
        }
        if self.sequence.is_empty() {
            let start = self.find_start(table)?;
            self.push(start);
        }
        loop {
            let end = *self.sequence.last().expect("the sequence is not empty");
            let second = table.second(end).expect("the sequence holds agents with two entries");
            let next = table.last(second).expect("the second entry lists the agent");
            if self.is_in_sequence[next.index()] {
                return Some(self.split_off_rotation(next));
            }
            self.push(next);
        }
    }

    /// Returns the first agent from `next_start` on with two entries.
    fn find_start(&mut self, table: &Table) -> Option<AgentId> {
        let agent_count = self.is_in_sequence.len() as u32;
        while self.next_start < agent_count {
            let agent = AgentId::new(self.next_start);
            if table.has_second_entry(agent) {
                return Some(agent);
            }
            self.next_start += 1;
        }
        None
    }

    /// Removes the agents from `first` to the end of the sequence, and returns them
    /// in order.
    fn split_off_rotation(&mut self, first: AgentId) -> Vec<AgentId> {
        let mut rotation = Vec::new();
        loop {
            let agent = self.pop();
            rotation.push(agent);
            if agent == first {
                break;
            }
        }
        rotation.reverse();
        rotation
    }

    fn push(&mut self, agent: AgentId) {
        self.sequence.push(agent);
        self.is_in_sequence[agent.index()] = true;
    }

    fn pop(&mut self) -> AgentId {
        let agent = self.sequence.pop().expect("the sequence is not empty");
        self.is_in_sequence[agent.index()] = false;
        agent
    }
}
