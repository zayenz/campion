//! The certificate check of an optimal stable marriage, which confirms a result
//! from the preferences alone.
//!
//! It shares the pair costs and the network's layout with the solve, which define
//! what is minimised, but none of its search. It confirms the rotations and their
//! arcs with its own replay of the eliminations rather than the
//! [`rotations`](crate::rotations) search, so that a fault there cannot pass
//! unnoticed.

use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::iter::zip;

use campion_core::SolutionChecker;
use campion_graph::flow;

use super::{Certificate, Objective, OptimalError, OptimalMatching, PairCosts, RotationNetwork, elimination_costs};
use crate::check::{Pair, Violation, position_in};
use crate::rotations::{RotationId, confirm_marriage};
use crate::{AgentId, TwoSided};

impl TwoSided {
    /// Checks that `result` is a stable marriage of least cost under `objective`,
    /// by confirming its certificate in three parts:
    ///
    /// 1. The rotation network. The proposer-optimal matching is stable, and no
    ///    rotation of the instance with its sides swapped is exposed in it, so it is
    ///    proposer-optimal. Each rotation in turn is exposed in the matching that
    ///    the ones before it reach, and its predecessors are exactly the sparse
    ///    arcs of Gusfield and Irving to it. No rotation is exposed in the
    ///    matching that they all reach, so it is receiver-optimal.
    /// 2. The cut. The flows and flags pass [`check_cut`](flow::Instance::check_cut)
    ///    on the network that the rotations and their elimination costs give.
    /// 3. The matching. Eliminating the rotations on the source side from the
    ///    proposer-optimal matching, in id order, gives the reported matching, which
    ///    passes the [stability checker](crate::check) and costs the reported cost.
    ///
    /// A chain of exposed rotations from the proposer-optimal matching to the
    /// receiver-optimal one holds every rotation of the instance exactly once
    /// (Gusfield and Irving 1989), so the network is the instance's own, and the
    /// minimum cut is a closed set of least total elimination cost, which gives the
    /// cheapest stable matching.
    ///
    /// The check takes O(n + m log m) time for n agents and lists of total length
    /// m, besides the cut check, and it never panics, whatever the certificate
    /// holds. An instance or objective that [`stable_matching`](super::stable_matching)
    /// refuses gives [`CertificateViolation::Refused`].
    pub fn check_optimal(&self, objective: Objective, result: &OptimalMatching) -> Result<(), CertificateViolation> {
        confirm_marriage(self).map_err(|error| CertificateViolation::Refused(error.into()))?;
        let pair_costs = PairCosts::new(self, objective).map_err(CertificateViolation::Refused)?;
        let certificate = &result.certificate;
        confirm_rotation_network(self, certificate)?;

        let costs = elimination_costs(&pair_costs, &certificate.proposer_optimal, &certificate.rotations);
        let network = RotationNetwork::new(&certificate.predecessors, &costs);
        let instance = network.instance().map_err(CertificateViolation::Refused)?;
        instance
            .check_cut(&certificate.flows, &certificate.source_side)
            .map_err(CertificateViolation::Cut)?;

        let closed_set = network.closed_set(&certificate.source_side);
        if matching_of_closed_set(self, certificate, &closed_set) != result.matching {
            return Err(CertificateViolation::MatchingMismatch);
        }
        self.recompute_cost(&result.matching)
            .map_err(CertificateViolation::Unstable)?;
        let expected = pair_costs.matching_cost(&result.matching);
        if expected != result.cost {
            return Err(CertificateViolation::Cost {
                expected,
                claimed: result.cost,
            });
        }
        Ok(())
    }
}

/// The reason [`TwoSided::check_optimal`] refused a result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CertificateViolation {
    /// The instance or the objective has no optimal stable marriage to check, for
    /// the reason that [`stable_matching`](super::stable_matching) gives.
    Refused(OptimalError),
    /// The proposer-optimal matching is not a stable matching.
    UnstableStart(Violation),
    /// The proposer-optimal matching is stable, but another stable matching is
    /// better for some proposer.
    NotProposerOptimal,
    /// There is not one list of predecessors per rotation.
    PredecessorCount { rotations: usize, lists: usize },
    /// This rotation is not exposed in the matching that the rotations before it
    /// reach.
    NotExposed { rotation: RotationId },
    /// This rotation's predecessors are not the sparse arcs to it.
    Precedence { rotation: RotationId },
    /// A rotation is exposed in the matching that all the rotations reach, so some
    /// rotation is missing.
    NotReceiverOptimal,
    /// The flows and flags are not a maximum flow and a minimum cut of the
    /// network.
    Cut(flow::Violation),
    /// Eliminating the rotations on the source side does not give the reported
    /// matching.
    MatchingMismatch,
    /// The reported matching is not stable.
    Unstable(Violation),
    /// The reported cost is not the matching's cost.
    Cost { expected: i64, claimed: i64 },
}

impl Display for CertificateViolation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused(error) => write!(formatter, "the instance is refused: {error}"),
            Self::UnstableStart(violation) => {
                write!(formatter, "the proposer-optimal matching is not stable: {violation}")
            }
            Self::NotProposerOptimal => write!(formatter, "the proposer-optimal matching is not proposer-optimal"),
            Self::PredecessorCount { rotations, lists } => {
                write!(
                    formatter,
                    "{lists} lists of predecessors do not pair up with {rotations} rotations"
                )
            }
            Self::NotExposed { rotation } => write!(formatter, "rotation {} is not exposed", rotation.index()),
            Self::Precedence { rotation } => {
                write!(formatter, "the predecessors of rotation {} are wrong", rotation.index())
            }
            Self::NotReceiverOptimal => write!(formatter, "the rotations do not reach the receiver-optimal matching"),
            Self::Cut(violation) => write!(formatter, "the cut does not prove optimality: {violation}"),
            Self::MatchingMismatch => write!(formatter, "the cut's closed set does not give the reported matching"),
            Self::Unstable(violation) => write!(formatter, "the reported matching is not stable: {violation}"),
            Self::Cost { expected, claimed } => {
                write!(formatter, "the matching costs {expected}, not the reported {claimed}")
            }
        }
    }
}

impl Error for CertificateViolation {}

/// Confirms the first part of the certificate, as [`TwoSided::check_optimal`]
/// describes.
fn confirm_rotation_network(instance: &TwoSided, certificate: &Certificate) -> Result<(), CertificateViolation> {
    let proposer_optimal = &certificate.proposer_optimal;
    instance
        .recompute_cost(proposer_optimal)
        .map_err(CertificateViolation::UnstableStart)?;
    let swapped_pairs: Vec<Pair> = proposer_optimal
        .iter()
        .map(|pair| Pair {
            proposer: pair.receiver,
            receiver: pair.proposer,
        })
        .collect();
    if exposes_rotation(&instance.swapped(), &swapped_pairs) {
        return Err(CertificateViolation::NotProposerOptimal);
    }

    let (rotations, predecessors) = (&certificate.rotations, &certificate.predecessors);
    if predecessors.len() != rotations.len() {
        return Err(CertificateViolation::PredecessorCount {
            rotations: rotations.len(),
            lists: predecessors.len(),
        });
    }
    let mut replay = ChainReplay::new(instance, proposer_optimal);
    for (index, (pairs, claimed)) in zip(rotations, predecessors).enumerate() {
        // A replayed rotation moves a proposer down its list, so an id that
        // reaches past u32 has already failed.
        let rotation = RotationId::new(index as u32);
        let derived = replay
            .eliminate(rotation, pairs)
            .ok_or(CertificateViolation::NotExposed { rotation })?;
        if derived != *claimed {
            return Err(CertificateViolation::Precedence { rotation });
        }
    }
    if exposes_rotation(instance, &replay.matching()) {
        return Err(CertificateViolation::NotReceiverOptimal);
    }
    Ok(())
}

/// Returns whether a rotation is exposed in `matching`, a stable matching of the
/// marriage instance `instance`.
///
/// One is exactly when next_M has a cycle, where next_M(m) is the partner of
/// s_M(m), the first receiver after m's partner in m's list that prefers m to its
/// own partner, being unmatched ranking below everyone. A proposer that is
/// unmatched, or whose s_M is missing or unmatched, has no next. A stable matching
/// with no exposed rotation is the receiver-optimal one (Gusfield and Irving
/// 1989). This takes time linear in the total list length.
fn exposes_rotation(instance: &TwoSided, matching: &[Pair]) -> bool {
    // Per receiver, its partner and its rank of it.
    let mut partners: Vec<Option<(AgentId, u32)>> = vec![None; instance.receiver_count() as usize];
    let mut positions = vec![None; instance.proposer_count() as usize];
    for pair in matching {
        let list = instance.proposer_list(pair.proposer);
        let position = position_in(list, pair.receiver).expect("the pairs of a matching are acceptable");
        positions[pair.proposer.index()] = Some(position);
        partners[pair.receiver.index()] = Some((pair.proposer, instance.receiver_rank(pair.proposer, position)));
    }
    let partner_rank = |receiver: AgentId| partners[receiver.index()].map_or(UNMATCHED, |(_, rank)| rank);

    let proposers = (0..instance.proposer_count()).map(AgentId::new);
    let next: Vec<Option<usize>> = zip(proposers, positions)
        .map(|(proposer, position)| {
            let list = instance.proposer_list(proposer);
            let next_position = (position? + 1..list.len())
                .find(|&at| instance.receiver_rank(proposer, at) < partner_rank(list[at]))?;
            let (next_proposer, _) = partners[list[next_position].index()]?;
            Some(next_proposer.index())
        })
        .collect();
    has_cycle(&next)
}

/// Returns whether following `next` from some node leads back to it.
fn has_cycle(next: &[Option<usize>]) -> bool {
    // Per node, one more than the start of the walk that reached it first, or 0.
    let mut walk_marks = vec![0; next.len()];
    for start in 0..next.len() {
        let mut current = Some(start);
        while let Some(node) = current {
            if walk_marks[node] != 0 {
                if walk_marks[node] == start + 1 {
                    return true;
                }
                break;
            }
            walk_marks[node] = start + 1;
            current = next[node];
        }
    }
    false
}

/// A receiver's rank of its partner when it has none, below every proposer.
const UNMATCHED: u32 = u32::MAX;

/// A replay of the certificate's eliminations from the proposer-optimal
/// matching, which confirms that each rotation is exposed when its turn comes and
/// derives the sparse arcs to it from the same walk down the lists.
///
/// The positions and the partner ranks describe one matching, the one that the
/// eliminations so far reach. Partners only move down a proposer's list and up a
/// receiver's, so each list is walked once over a chain that passes.
///
/// This is a separate implementation from the solve's precedence record in
/// [`rotations`](crate::rotations), because the checker shares no search with
/// the solve.
struct ChainReplay<'a> {
    instance: &'a TwoSided,
    /// Per proposer, the position of its partner in its list, or `None` when it
    /// is unmatched.
    positions: Vec<Option<usize>>,
    /// Per receiver, its rank of its partner, or [`UNMATCHED`].
    partner_ranks: Vec<u32>,
    /// Per proposer, the rotation that last moved it.
    last_movers: Vec<Option<RotationId>>,
    /// Per receiver and rank, the rotation that moved the receiver from a partner
    /// it ranks below that rank to one it ranks above. Partners only improve, so
    /// at most one does.
    crossings: Vec<Vec<Option<RotationId>>>,
    /// Per proposer, one more than the id of the last rotation that lists it, to
    /// catch a rotation that lists a proposer twice.
    listing_marks: Vec<usize>,
}

/// One proposer's step in eliminating a rotation, between positions of its list.
#[derive(Debug, Clone, Copy)]
struct Move {
    proposer: AgentId,
    from: usize,
    to: usize,
}

impl<'a> ChainReplay<'a> {
    /// Starts the replay at `proposer_optimal`, which must be a matching of
    /// `instance`.
    fn new(instance: &'a TwoSided, proposer_optimal: &[Pair]) -> Self {
        let mut positions = vec![None; instance.proposer_count() as usize];
        let mut partner_ranks = vec![UNMATCHED; instance.receiver_count() as usize];
        for pair in proposer_optimal {
            let list = instance.proposer_list(pair.proposer);
            let position = position_in(list, pair.receiver).expect("the pairs of a matching are acceptable");
            positions[pair.proposer.index()] = Some(position);
            partner_ranks[pair.receiver.index()] = instance.receiver_rank(pair.proposer, position);
        }
        let receivers = (0..instance.receiver_count()).map(AgentId::new);
        Self {
            instance,
            positions,
            partner_ranks,
            last_movers: vec![None; instance.proposer_count() as usize],
            crossings: receivers
                .map(|receiver| vec![None; instance.receiver_list(receiver).len()])
                .collect(),
            listing_marks: vec![0; instance.proposer_count() as usize],
        }
    }

    /// Confirms that `pairs` is a rotation exposed in the current matching,
    /// eliminates it as `rotation`, and returns the rotations with a sparse arc to
    /// it, sorted and each once. Returns `None` if it is not exposed, after which
    /// the replay has no further use.
    fn eliminate(&mut self, rotation: RotationId, pairs: &[Pair]) -> Option<Vec<RotationId>> {
        let moves = self.exposed_moves(rotation, pairs)?;
        let predecessors = self.predecessors_of(&moves);
        self.record(rotation, &moves);
        Some(predecessors)
    }

    /// Returns the current matching, in order of proposer.
    fn matching(&self) -> Vec<Pair> {
        let proposers = (0..self.instance.proposer_count()).map(AgentId::new);
        zip(proposers, &self.positions)
            .filter_map(|(proposer, &position)| {
                Some(Pair {
                    proposer,
                    receiver: self.instance.proposer_list(proposer)[position?],
                })
            })
            .collect()
    }

    /// Returns the moves that eliminate `pairs`, if they are a rotation exposed in
    /// the current matching: two or more of its pairs, with distinct proposers, in
    /// which each next receiver is s_M of the proposer before it.
    fn exposed_moves(&mut self, rotation: RotationId, pairs: &[Pair]) -> Option<Vec<Move>> {
        if pairs.len() < 2 {
            return None;
        }
        let mut froms = Vec::with_capacity(pairs.len());
        for &pair in pairs {
            froms.push(self.matched_position(pair)?);
            let mark = &mut self.listing_marks[pair.proposer.index()];
            if *mark == rotation.index() + 1 {
                return None;
            }
            *mark = rotation.index() + 1;
        }
        let next_receivers = pairs.iter().cycle().skip(1).map(|pair| pair.receiver);
        zip(zip(pairs, froms), next_receivers)
            .map(|((pair, from), next_receiver)| {
                let to = self.next_position(pair.proposer, from)?;
                let is_next = self.instance.proposer_list(pair.proposer)[to] == next_receiver;
                is_next.then_some(Move {
                    proposer: pair.proposer,
                    from,
                    to,
                })
            })
            .collect()
    }

    /// Returns the position of the receiver in the proposer's list, if `pair` is
    /// in the current matching.
    fn matched_position(&self, pair: Pair) -> Option<usize> {
        let position = (*self.positions.get(pair.proposer.index())?)?;
        let is_matched = self.instance.proposer_list(pair.proposer)[position] == pair.receiver;
        is_matched.then_some(position)
    }

    /// Returns the position of s_M(`proposer`), the first receiver after its
    /// partner at `from` that prefers it to its own partner, if there is one.
    fn next_position(&self, proposer: AgentId, from: usize) -> Option<usize> {
        let list = self.instance.proposer_list(proposer);
        (from + 1..list.len())
            .find(|&at| self.instance.receiver_rank(proposer, at) < self.partner_ranks[list[at].index()])
    }

    /// Returns the sparse arcs to the rotation that `moves` eliminate, sorted and
    /// each once: from the rotation that last moved each of its proposers, and from
    /// the rotation that moved each receiver that a proposer skips past it.
    fn predecessors_of(&self, moves: &[Move]) -> Vec<RotationId> {
        let mut predecessors = Vec::new();
        for step in moves {
            predecessors.extend(self.last_movers[step.proposer.index()]);
            let skipped = step.from + 1..step.to;
            let receivers = &self.instance.proposer_list(step.proposer)[skipped.clone()];
            for (receiver, position) in zip(receivers, skipped) {
                let rank = self.instance.receiver_rank(step.proposer, position) as usize;
                predecessors.extend(self.crossings[receiver.index()][rank]);
            }
        }
        predecessors.sort_unstable();
        predecessors.dedup();
        predecessors
    }

    /// Records that `rotation` makes `moves` and applies them.
    fn record(&mut self, rotation: RotationId, moves: &[Move]) {
        for step in moves {
            // Each receiver gains one proposer and loses its partner, which it
            // ranks below the new one.
            let receiver = self.instance.proposer_list(step.proposer)[step.to];
            let new_rank = self.instance.receiver_rank(step.proposer, step.to);
            let old_rank = self.partner_ranks[receiver.index()];
            for crossing in &mut self.crossings[receiver.index()][new_rank as usize + 1..old_rank as usize] {
                *crossing = Some(rotation);
            }
            self.partner_ranks[receiver.index()] = new_rank;
            self.positions[step.proposer.index()] = Some(step.to);
            self.last_movers[step.proposer.index()] = Some(rotation);
        }
    }
}

/// Returns the matching that eliminating `closed_set`, in id order, from the
/// certificate's proposer-optimal matching gives, in order of proposer. The
/// certificate's rotations must have been confirmed.
fn matching_of_closed_set(instance: &TwoSided, certificate: &Certificate, closed_set: &[RotationId]) -> Vec<Pair> {
    let mut receivers: Vec<Option<AgentId>> = vec![None; instance.proposer_count() as usize];
    for pair in &certificate.proposer_optimal {
        receivers[pair.proposer.index()] = Some(pair.receiver);
    }
    for rotation in closed_set {
        let pairs = &certificate.rotations[rotation.index()];
        let next_receivers = pairs.iter().cycle().skip(1).map(|pair| pair.receiver);
        for (pair, next_receiver) in zip(pairs, next_receivers) {
            receivers[pair.proposer.index()] = Some(next_receiver);
        }
    }
    let proposers = (0..instance.proposer_count()).map(AgentId::new);
    zip(proposers, receivers)
        .filter_map(|(proposer, receiver)| {
            Some(Pair {
                proposer,
                receiver: receiver?,
            })
        })
        .collect()
}
