//! Gale and Shapley's deferred acceptance (solver `stable.gale_shapley`), which
//! finds the proposer-optimal stable matching of a two-sided instance.
//!
//! Each free proposer proposes to the best receiver it has not yet proposed to.
//! A receiver holds the best proposers it has been offered, up to its capacity,
//! and rejects the rest, which then propose again. A proposer whose list runs out
//! stays unmatched. The result gives every proposer the best partner it has in
//! any stable matching, whatever order the proposals come in:
//!
//! ```
//! use campion_stable_matching::check::Pair;
//! use campion_stable_matching::gale_shapley::stable_matching;
//! use campion_stable_matching::{AgentId, TwoSided};
//!
//! let [first, second] = [AgentId::new(0), AgentId::new(1)];
//! // Each proposer ranks a different receiver first, and each receiver prefers
//! // the proposer that ranks it second.
//! let instance = TwoSided::new(
//!     vec![vec![first, second], vec![second, first]],
//!     vec![vec![second, first], vec![first, second]],
//!     vec![1, 1],
//! )?;
//!
//! assert_eq!(
//!     stable_matching(&instance),
//!     [Pair { proposer: first, receiver: first }, Pair { proposer: second, receiver: second }]
//! );
//! # Ok::<(), campion_stable_matching::ModelError>(())
//! ```
//!
//! Stable marriage is the case where every capacity is one. The solve takes time
//! linear in the total length of the lists: each proposer proposes at most once
//! to each receiver it lists, and each receiver finds its worst held proposer
//! by a scan down its own list that never moves back up.

use crate::check::Pair;
use crate::{AgentId, TwoSided};

/// Returns the proposer-optimal stable matching of `instance`, with its pairs in
/// order of proposer, as the [module documentation](self) describes.
pub fn stable_matching(instance: &TwoSided) -> Vec<Pair> {
    let receivers = (0..instance.receiver_count()).map(AgentId::new);
    let mut holdings: Vec<Holding> = receivers.map(|receiver| Holding::new(instance, receiver)).collect();
    // Per proposer, the position in its list of its next proposal.
    let mut next_positions = vec![0_usize; instance.proposer_count() as usize];
    let mut free: Vec<AgentId> = (0..instance.proposer_count()).rev().map(AgentId::new).collect();

    while let Some(proposer) = free.pop() {
        let position = next_positions[proposer.index()];
        let Some(&receiver) = instance.proposer_list(proposer).get(position) else {
            continue;
        };
        next_positions[proposer.index()] += 1;
        let rank = instance.receiver_rank(proposer, position) as usize;
        if let Some(rejected) = holdings[receiver.index()].offer(rank) {
            free.push(instance.receiver_list(receiver)[rejected]);
        }
    }
    pairs_by_proposer(instance, &holdings)
}

/// The proposers that one receiver holds, by its rank of them.
struct Holding {
    capacity: u32,
    load: u32,
    /// Per position of the receiver's list, whether it holds that proposer.
    is_held: Vec<bool>,
    /// A bound above the ranks of the held proposers. It falls only when the
    /// receiver is full, so a proposer ranked at or below it is rejected at once.
    cutoff: usize,
}

impl Holding {
    fn new(instance: &TwoSided, receiver: AgentId) -> Self {
        let listed = instance.receiver_list(receiver).len();
        Self {
            capacity: instance.capacity(receiver),
            load: 0,
            is_held: vec![false; listed],
            cutoff: listed,
        }
    }

    /// Offers the proposer at `rank` of the receiver's list, and returns the rank
    /// of the proposer that the receiver rejects, which may be the one offered.
    fn offer(&mut self, rank: usize) -> Option<usize> {
        if rank >= self.cutoff {
            return Some(rank);
        }
        self.is_held[rank] = true;
        if self.load < self.capacity {
            self.load += 1;
            return None;
        }
        // Full: drop the worst held proposer, the first held one below the cutoff.
        loop {
            self.cutoff -= 1;
            if self.is_held[self.cutoff] {
                break;
            }
        }
        self.is_held[self.cutoff] = false;
        Some(self.cutoff)
    }
}

/// Returns the pairs that `holdings` hold, in order of proposer.
fn pairs_by_proposer(instance: &TwoSided, holdings: &[Holding]) -> Vec<Pair> {
    let mut receivers: Vec<Option<AgentId>> = vec![None; instance.proposer_count() as usize];
    for (receiver, holding) in holdings.iter().enumerate() {
        let receiver = AgentId::new(receiver as u32);
        let list = instance.receiver_list(receiver);
        for (&proposer, _) in list.iter().zip(&holding.is_held).filter(|(_, is_held)| **is_held) {
            receivers[proposer.index()] = Some(receiver);
        }
    }
    let proposers = (0..instance.proposer_count()).map(AgentId::new);
    proposers
        .zip(receivers)
        .filter_map(|(proposer, receiver)| {
            Some(Pair {
                proposer,
                receiver: receiver?,
            })
        })
        .collect()
}
