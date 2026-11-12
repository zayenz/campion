//! The oracle of the crate (solver `stable.brute_force`), which enumerates every
//! stable matching of a small instance.
//!
//! It tries every matching that respects the lists and the capacities, and keeps
//! those that the [checker](crate::check) accepts, so it shares nothing with the
//! algorithms but the checker. An empty result means that no stable matching
//! exists, which only a roommates instance allows:
//!
//! ```
//! use campion_stable_matching::brute_force::roommates_stable_matchings;
//! use campion_stable_matching::{AgentId, Roommates};
//!
//! // Gale and Shapley's roommates without a stable matching: the first three
//! // agents rank each other in a cycle, and everyone ranks the fourth last.
//! let ids = |ids: [u32; 3]| ids.map(AgentId::new).to_vec();
//! let instance = Roommates::new(vec![ids([1, 2, 3]), ids([2, 0, 3]), ids([0, 1, 3]), ids([0, 1, 2])])?;
//!
//! assert_eq!(roommates_stable_matchings(&instance)?, Vec::<Vec<[AgentId; 2]>>::new());
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_core::SolutionChecker;

use crate::check::Pair;
use crate::{AgentId, Roommates, TwoSided};

/// The largest candidate bound that the oracle accepts. The functions define the
/// bound of an instance, which is at least the number of matchings they try.
pub const MAX_CANDIDATES: u64 = 1 << 24;

/// Returns every stable matching of a two-sided instance.
///
/// Each matching lists its pairs by proposer. The matchings come in
/// lexicographic order of the proposers' ranks of their receivers, where being
/// unmatched ranks last. The proposer-optimal matching, which gives every
/// proposer its best partner in any stable matching, is therefore the first.
///
/// The candidate bound is the product over the proposers of one more than the
/// length of their lists. Above [`MAX_CANDIDATES`] it returns
/// [`BruteForceError::TooManyCandidates`].
pub fn two_sided_stable_matchings(instance: &TwoSided) -> Result<Vec<Vec<Pair>>, BruteForceError> {
    let proposers = (0..instance.proposer_count()).map(AgentId::new);
    confirm_candidate_bound(proposers.map(|proposer| instance.proposer_list(proposer).len()))?;
    let mut search = TwoSidedSearch {
        instance,
        loads: vec![0; instance.receiver_count() as usize],
        pairs: Vec::new(),
        stable: Vec::new(),
    };
    search.extend(0);
    Ok(search.stable)
}

/// Returns every stable matching of a roommates instance, which is empty when
/// none exists.
///
/// Each matching lists its pairs as the lower id and then the higher, in order
/// of the lower id. The matchings come in lexicographic order of the partners of
/// the agents, in id order, where an agent tries the agents it lists with higher
/// ids in its order of preference, and then staying unmatched.
///
/// The candidate bound is the product over the agents of one more than the
/// number of agents with higher ids in their lists. Above [`MAX_CANDIDATES`] it
/// returns [`BruteForceError::TooManyCandidates`].
pub fn roommates_stable_matchings(instance: &Roommates) -> Result<Vec<Vec<[AgentId; 2]>>, BruteForceError> {
    let agents = (0..instance.agent_count()).map(AgentId::new);
    confirm_candidate_bound(agents.map(|agent| later_partners(instance, agent).count()))?;
    let mut search = RoommatesSearch {
        instance,
        is_matched: vec![false; instance.agent_count() as usize],
        pairs: Vec::new(),
        stable: Vec::new(),
    };
    search.extend(0);
    Ok(search.stable)
}

/// Confirms that the product of one more than each of the `options` counts is
/// at most [`MAX_CANDIDATES`].
///
/// The searches branch only on agents with an option, so the bound also keeps
/// their recursion shallower than the logarithm of [`MAX_CANDIDATES`].
fn confirm_candidate_bound(options: impl Iterator<Item = usize>) -> Result<(), BruteForceError> {
    let mut bound = 1_u64;
    for count in options {
        bound = bound.saturating_mul(count as u64 + 1);
        if bound > MAX_CANDIDATES {
            return Err(BruteForceError::TooManyCandidates);
        }
    }
    Ok(())
}

/// Returns the agents that `agent` lists with higher ids, best first.
fn later_partners(instance: &Roommates, agent: AgentId) -> impl Iterator<Item = AgentId> {
    instance.list(agent).iter().copied().filter(move |&other| other > agent)
}

/// The state of the two-sided enumeration, which gives the proposers partners
/// in id order.
struct TwoSidedSearch<'a> {
    instance: &'a TwoSided,
    /// Per receiver, its number of pairs so far.
    loads: Vec<u32>,
    pairs: Vec<Pair>,
    stable: Vec<Vec<Pair>>,
}

impl TwoSidedSearch<'_> {
    /// Tries every way to match the proposers from `next` on, given the pairs of
    /// the proposers before.
    fn extend(&mut self, next: u32) {
        let instance = self.instance;
        let branching = (next..instance.proposer_count())
            .map(AgentId::new)
            .find(|&proposer| !instance.proposer_list(proposer).is_empty());
        let Some(proposer) = branching else {
            self.keep_if_stable();
            return;
        };
        for &receiver in instance.proposer_list(proposer) {
            if self.loads[receiver.index()] < instance.capacity(receiver) {
                self.loads[receiver.index()] += 1;
                self.pairs.push(Pair { proposer, receiver });
                self.extend(proposer.index() as u32 + 1);
                self.pairs.pop();
                self.loads[receiver.index()] -= 1;
            }
        }
        self.extend(proposer.index() as u32 + 1);
    }

    fn keep_if_stable(&mut self) {
        if self.instance.recompute_cost(&self.pairs).is_ok() {
            self.stable.push(self.pairs.clone());
        }
    }
}

/// The state of the roommates enumeration, which gives the agents partners in
/// id order.
struct RoommatesSearch<'a> {
    instance: &'a Roommates,
    is_matched: Vec<bool>,
    pairs: Vec<[AgentId; 2]>,
    stable: Vec<Vec<[AgentId; 2]>>,
}

impl RoommatesSearch<'_> {
    /// Tries every way to match the unmatched agents from `next` on with agents
    /// they list with higher ids, given the pairs so far.
    fn extend(&mut self, next: u32) {
        let instance = self.instance;
        let branching = (next..instance.agent_count()).map(AgentId::new).find(|&agent| {
            !self.is_matched[agent.index()]
                && later_partners(instance, agent).any(|other| !self.is_matched[other.index()])
        });
        let Some(agent) = branching else {
            self.keep_if_stable();
            return;
        };
        for other in later_partners(instance, agent) {
            if !self.is_matched[other.index()] {
                self.is_matched[agent.index()] = true;
                self.is_matched[other.index()] = true;
                self.pairs.push([agent, other]);
                self.extend(agent.index() as u32 + 1);
                self.pairs.pop();
                self.is_matched[other.index()] = false;
                self.is_matched[agent.index()] = false;
            }
        }
        self.extend(agent.index() as u32 + 1);
    }

    fn keep_if_stable(&mut self) {
        if self.instance.recompute_cost(&self.pairs).is_ok() {
            self.stable.push(self.pairs.clone());
        }
    }
}

/// The reason the oracle gave no answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BruteForceError {
    /// The instance's candidate bound is above [`MAX_CANDIDATES`].
    TooManyCandidates,
}

impl Display for BruteForceError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooManyCandidates => write!(
                formatter,
                "the instance may have more than the {MAX_CANDIDATES} candidate matchings that brute force takes"
            ),
        }
    }
}

impl Error for BruteForceError {}
