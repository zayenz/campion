//! The stability checker, which confirms a claimed matching without trusting the
//! solver that found it.
//!
//! Being unmatched ranks below every acceptable partner. A mutually acceptable
//! pair that is not matched blocks when each agent is unmatched or prefers the
//! other to its partner. A receiver with a capacity takes the place of "unmatched
//! or prefers" with "under capacity or prefers the proposer to its worst
//! assignee". A matching is stable when no pair blocks.
//!
//! The checks take time linear in the total list length, using the ranks that
//! each model keeps from its construction.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_core::SolutionChecker;

use crate::{Agent, AgentId, Roommates, TwoSided};

/// A matched pair of a [`TwoSided`] instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Pair {
    pub proposer: AgentId,
    pub receiver: AgentId,
}

/// Decides whether a set of pairs is a stable matching, and returns the number
/// of matched agents as its cost, counting a receiver once per pair.
impl SolutionChecker for TwoSided {
    type Cost = i64;
    type Assignment = Vec<Pair>;
    type Violation = Violation;

    fn recompute_cost(&self, matching: &Vec<Pair>) -> Result<i64, Violation> {
        let assignment = self.assignment_of(matching)?;
        self.confirm_no_blocking_pair(&assignment)?;
        Ok(2 * matching.len() as i64)
    }
}

/// Decides whether a set of pairs is a stable matching, and returns the number
/// of matched agents as its cost.
impl SolutionChecker for Roommates {
    type Cost = i64;
    type Assignment = Vec<[AgentId; 2]>;
    type Violation = Violation;

    fn recompute_cost(&self, matching: &Vec<[AgentId; 2]>) -> Result<i64, Violation> {
        let partner_ranks = self.partner_ranks_of(matching)?;
        self.confirm_no_blocking_pair(&partner_ranks)?;
        Ok(2 * matching.len() as i64)
    }
}

/// The reason a set of pairs is not a stable matching.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Violation {
    /// The instance has no such agent.
    UnknownAgent { agent: Agent },
    /// `first` does not list `second`, so the pair is not acceptable.
    Unacceptable { first: Agent, second: Agent },
    /// The agent is in more than one pair, or in one pair twice.
    MatchedTwice { agent: Agent },
    /// The receiver has more pairs than its capacity.
    OverCapacity { receiver: AgentId },
    /// Both agents would rather be matched to each other.
    BlockingPair { first: Agent, second: Agent },
}

impl Display for Violation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownAgent { agent } => write!(formatter, "{agent} does not exist"),
            Self::Unacceptable { first, second } => write!(formatter, "{first} does not accept {second}"),
            Self::MatchedTwice { agent } => write!(formatter, "{agent} is matched twice"),
            Self::OverCapacity { receiver } => {
                write!(formatter, "receiver {} is over its capacity", receiver.index())
            }
            Self::BlockingPair { first, second } => write!(formatter, "{first} and {second} block the matching"),
        }
    }
}

impl Error for Violation {}

/// The rank of the partner of an unmatched agent, below every list position.
const UNMATCHED: u32 = u32::MAX;

/// What a two-sided matching gives each agent, as ranks in its own list.
struct Assignment {
    /// Per proposer, its rank of its receiver, or [`UNMATCHED`].
    proposer_ranks: Vec<u32>,
    /// Per receiver, its number of proposers.
    loads: Vec<u32>,
    /// Per receiver, its rank of its worst proposer, meaningful when it has one.
    worst_ranks: Vec<u32>,
}

impl TwoSided {
    /// Confirms that `matching` pairs mutually acceptable agents within the
    /// capacities, and returns what it gives each agent.
    fn assignment_of(&self, matching: &[Pair]) -> Result<Assignment, Violation> {
        let mut assignment = Assignment {
            proposer_ranks: vec![UNMATCHED; self.proposer_count() as usize],
            loads: vec![0; self.receiver_count() as usize],
            worst_ranks: vec![0; self.receiver_count() as usize],
        };
        for &Pair { proposer, receiver } in matching {
            let (first, second) = (Agent::Proposer(proposer), Agent::Receiver(receiver));
            if proposer.index() >= assignment.proposer_ranks.len() {
                return Err(Violation::UnknownAgent { agent: first });
            }
            if receiver.index() >= assignment.loads.len() {
                return Err(Violation::UnknownAgent { agent: second });
            }
            let position =
                position_in(self.proposer_list(proposer), receiver).ok_or(Violation::Unacceptable { first, second })?;

            let proposer_rank = &mut assignment.proposer_ranks[proposer.index()];
            if *proposer_rank != UNMATCHED {
                return Err(Violation::MatchedTwice { agent: first });
            }
            *proposer_rank = position as u32;

            let load = &mut assignment.loads[receiver.index()];
            *load += 1;
            if *load > self.capacity(receiver) {
                return Err(Violation::OverCapacity { receiver });
            }
            let worst_rank = &mut assignment.worst_ranks[receiver.index()];
            *worst_rank = (*worst_rank).max(self.receiver_rank(proposer, position));
        }
        Ok(assignment)
    }

    fn confirm_no_blocking_pair(&self, assignment: &Assignment) -> Result<(), Violation> {
        for (proposer, &proposer_rank) in assignment.proposer_ranks.iter().enumerate() {
            let proposer = AgentId::new(proposer as u32);
            let list = self.proposer_list(proposer);
            let preferred = &list[..list.len().min(proposer_rank as usize)];
            for (position, &receiver) in preferred.iter().enumerate() {
                let is_under_capacity = assignment.loads[receiver.index()] < self.capacity(receiver);
                let prefers_proposer =
                    self.receiver_rank(proposer, position) < assignment.worst_ranks[receiver.index()];
                if is_under_capacity || prefers_proposer {
                    return Err(Violation::BlockingPair {
                        first: Agent::Proposer(proposer),
                        second: Agent::Receiver(receiver),
                    });
                }
            }
        }
        Ok(())
    }
}

impl Roommates {
    /// Confirms that `matching` pairs mutually acceptable agents, each at most
    /// once, and returns per agent its rank of its partner, or [`UNMATCHED`].
    fn partner_ranks_of(&self, matching: &[[AgentId; 2]]) -> Result<Vec<u32>, Violation> {
        let mut partner_ranks = vec![UNMATCHED; self.agent_count() as usize];
        for &[first, second] in matching {
            for agent in [first, second] {
                if agent.index() >= partner_ranks.len() {
                    return Err(Violation::UnknownAgent {
                        agent: Agent::Roommate(agent),
                    });
                }
            }
            let position = position_in(self.list(first), second).ok_or(Violation::Unacceptable {
                first: Agent::Roommate(first),
                second: Agent::Roommate(second),
            })?;
            let ranks = [position as u32, self.reverse_rank(first, position)];
            for (agent, rank) in [first, second].into_iter().zip(ranks) {
                let partner_rank = &mut partner_ranks[agent.index()];
                if *partner_rank != UNMATCHED {
                    return Err(Violation::MatchedTwice {
                        agent: Agent::Roommate(agent),
                    });
                }
                *partner_rank = rank;
            }
        }
        Ok(partner_ranks)
    }

    fn confirm_no_blocking_pair(&self, partner_ranks: &[u32]) -> Result<(), Violation> {
        for (agent, &partner_rank) in partner_ranks.iter().enumerate() {
            let agent = AgentId::new(agent as u32);
            let list = self.list(agent);
            let preferred = &list[..list.len().min(partner_rank as usize)];
            for (position, &other) in preferred.iter().enumerate() {
                if self.reverse_rank(agent, position) < partner_ranks[other.index()] {
                    return Err(Violation::BlockingPair {
                        first: Agent::Roommate(agent),
                        second: Agent::Roommate(other),
                    });
                }
            }
        }
        Ok(())
    }
}

/// Returns the position of `agent` in `list`.
fn position_in(list: &[AgentId], agent: AgentId) -> Option<usize> {
    list.iter().position(|&listed| listed == agent)
}
