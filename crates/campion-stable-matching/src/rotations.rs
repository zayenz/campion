//! The rotation poset of a stable marriage instance, whose closed sets give its
//! stable matchings. It is the building block of optimal stable matchings and
//! needs no solver.
//!
//! A *rotation* is a cycle of pairs (m_0, w_0), ..., (m_(r-1), w_(r-1)) of a
//! stable matching in which each w_(i+1) is the first receiver after w_i in m_i's
//! list that prefers m_i to its own partner. Eliminating the rotation matches
//! each m_i to w_(i+1) instead, which gives another stable matching that no
//! proposer likes better. Eliminating rotations from the proposer-optimal
//! matching until none is left reaches the receiver-optimal matching, and every
//! rotation of the instance is eliminated exactly once on the way, in whatever
//! order (Irving, Leather and Gusfield 1987).
//!
//! A rotation precedes another when every such sequence eliminates it first. A
//! set of rotations is *closed* when it holds the predecessors of its members.
//! Eliminating the rotations of a closed set gives a stable matching, and every
//! stable matching comes from exactly one closed set, so a question about stable
//! matchings becomes one about closed sets (Siala and O'Sullivan 2017 build their
//! encoding on this). The precedence relation is the transitive closure of the
//! sparse arcs of Gusfield and Irving (1989), each of which follows from the
//! preferences of a single pair:
//!
//! ```
//! use campion_stable_matching::check::Pair;
//! use campion_stable_matching::rotations::{RotationId, rotation_poset};
//! use campion_stable_matching::{AgentId, TwoSided};
//!
//! let ids = |ids: [u32; 3]| ids.map(AgentId::new).to_vec();
//! let pair = |proposer, receiver| Pair { proposer: AgentId::new(proposer), receiver: AgentId::new(receiver) };
//! // Each proposer ranks the receivers in a cyclic order, and each receiver ranks
//! // last the proposer that ranks it first.
//! let instance = TwoSided::new(
//!     vec![ids([0, 1, 2]), ids([1, 2, 0]), ids([2, 0, 1])],
//!     vec![ids([1, 2, 0]), ids([2, 0, 1]), ids([0, 1, 2])],
//!     vec![1, 1, 1],
//! )?;
//!
//! let poset = rotation_poset(&instance)?;
//! let [first, second] = [0, 1].map(RotationId::new);
//! assert_eq!(poset.rotations()[first.index()].pairs(), [pair(0, 0), pair(1, 1), pair(2, 2)]);
//! assert_eq!(poset.predecessors(second), [first]);
//! // The closed sets are {}, {first} and {first, second}.
//! assert_eq!(poset.matching(&[first])?, [pair(0, 1), pair(1, 2), pair(2, 0)]);
//! assert_eq!(poset.matching(&[first, second])?, [pair(0, 2), pair(1, 0), pair(2, 1)]);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! Lists may be incomplete. The agents that one stable matching leaves unmatched
//! are unmatched in all of them, so no rotation involves them.
//!
//! The search takes O(n + m log m) time for n agents and lists of total length
//! m. Each proposer moves down its list only once over the whole search: its
//! partner and its search position only move forward, and the receivers it
//! passes only improve, so they never need another look. The walk that finds
//! rotations keeps its prefix between rotations, as Irving's does. Every arc
//! comes from one step down a list, so there are at most m, and sorting each
//! rotation's predecessors adds the logarithm.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use crate::check::Pair;
use crate::gale_shapley;
use crate::{Agent, AgentId, TwoSided};

/// Identifies a rotation of a [`RotationPoset`]. Ids are dense, from zero up to
/// the number of rotations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RotationId(u32);

impl RotationId {
    /// Creates the id `id`, whether or not that rotation exists.
    pub const fn new(id: u32) -> Self {
        Self(id)
    }

    /// Returns the id as an index into per-rotation arrays.
    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

/// A rotation, as the pairs of a stable matching in which it is exposed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rotation {
    pairs: Vec<Pair>,
}

impl Rotation {
    /// Returns the pairs in cyclic order, starting with the lowest proposer.
    /// Eliminating the rotation matches each proposer to the receiver of the next
    /// pair, and the last proposer to the receiver of the first.
    pub fn pairs(&self) -> &[Pair] {
        &self.pairs
    }

    fn from_moves(instance: &TwoSided, moves: &[Move]) -> Self {
        let mut pairs: Vec<Pair> = moves
            .iter()
            .map(|step| Pair {
                proposer: step.proposer,
                receiver: instance.proposer_list(step.proposer)[step.from],
            })
            .collect();
        let lowest = (0..pairs.len())
            .min_by_key(|&index| pairs[index].proposer)
            .expect("a rotation has pairs");
        pairs.rotate_left(lowest);
        Self { pairs }
    }

    /// Eliminates the rotation from `pairs`, a matching by proposer in which it
    /// is exposed.
    fn eliminate_from(&self, pairs: &mut [Pair]) {
        let next_receivers = self.pairs.iter().cycle().skip(1).map(|pair| pair.receiver);
        for (pair, receiver) in self.pairs.iter().zip(next_receivers) {
            let index = pairs
                .binary_search_by_key(&pair.proposer, |pair| pair.proposer)
                .expect("the proposers of a rotation are matched");
            pairs[index].receiver = receiver;
        }
    }
}

/// The rotations of a stable marriage instance and the precedence between them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RotationPoset {
    proposer_optimal: Vec<Pair>,
    rotations: Vec<Rotation>,
    predecessors: Vec<Vec<RotationId>>,
}

impl RotationPoset {
    /// Returns the proposer-optimal stable matching, from which the rotations are
    /// eliminated, with its pairs in order of proposer.
    pub fn proposer_optimal(&self) -> &[Pair] {
        &self.proposer_optimal
    }

    /// Returns the rotations, indexed by [`RotationId`], in an order in which
    /// they can be eliminated one after the other.
    pub fn rotations(&self) -> &[Rotation] {
        &self.rotations
    }

    /// Returns the rotations with an arc to `rotation`, sorted and each once.
    /// Each has a lower id than `rotation`.
    ///
    /// The precedence relation is the transitive closure of these arcs, which
    /// may include arcs that others imply. An arc runs from ρ' to ρ when ρ' last
    /// moved a proposer of ρ, matching it to its receiver in ρ, or when ρ moves a
    /// proposer m past a receiver that ρ' moved from a partner it ranks below m
    /// to one it ranks above m.
    pub fn predecessors(&self, rotation: RotationId) -> &[RotationId] {
        &self.predecessors[rotation.index()]
    }

    /// Returns the stable matching of `closed_set`, with its pairs in order of
    /// proposer. Proposers in no pair are unmatched.
    ///
    /// The ids may come in any order. It confirms that each exists and that the
    /// set holds the predecessors of its members, and otherwise reports the
    /// first id in `closed_set` that fails.
    pub fn matching(&self, closed_set: &[RotationId]) -> Result<Vec<Pair>, ClosedSetError> {
        let is_member = self.membership(closed_set)?;
        let mut pairs = self.proposer_optimal.clone();
        // Elimination in id order respects the precedence within a closed set.
        let members = self.rotations.iter().zip(is_member).filter(|(_, is_member)| *is_member);
        for (rotation, _) in members {
            rotation.eliminate_from(&mut pairs);
        }
        Ok(pairs)
    }

    /// Returns per rotation whether `closed_set` holds it, once the set is known
    /// to be closed.
    fn membership(&self, closed_set: &[RotationId]) -> Result<Vec<bool>, ClosedSetError> {
        let mut is_member = vec![false; self.rotations.len()];
        for &rotation in closed_set {
            let Some(mark) = is_member.get_mut(rotation.index()) else {
                return Err(ClosedSetError::UnknownRotation { rotation });
            };
            *mark = true;
        }
        for &rotation in closed_set {
            let missing = self
                .predecessors(rotation)
                .iter()
                .find(|predecessor| !is_member[predecessor.index()]);
            if let Some(&predecessor) = missing {
                return Err(ClosedSetError::MissingPredecessor { rotation, predecessor });
            }
        }
        Ok(is_member)
    }
}

/// Returns the rotation poset of a stable marriage instance, as the [module
/// documentation](self) describes, or the first receiver with a capacity above
/// one.
pub fn rotation_poset(instance: &TwoSided) -> Result<RotationPoset, CapacityAboveOne> {
    confirm_marriage(instance)?;
    let proposer_optimal = gale_shapley::stable_matching(instance);
    let mut matching = CurrentMatching::new(instance, &proposer_optimal, &receiver_optimal(instance));
    let mut search = RotationSearch::new(instance.proposer_count());
    let mut precedence = Precedence::new(instance);
    let mut rotations = Vec::new();
    let mut predecessors = Vec::new();

    while let Some(proposers) = search.next_rotation(&mut matching) {
        let moves = matching.moves(&proposers);
        let rotation = RotationId::new(rotations.len() as u32);
        predecessors.push(precedence.predecessors_of(&moves));
        precedence.record(&moves, rotation);
        matching.eliminate(&moves);
        rotations.push(Rotation::from_moves(instance, &moves));
    }
    Ok(RotationPoset {
        proposer_optimal,
        rotations,
        predecessors,
    })
}

fn confirm_marriage(instance: &TwoSided) -> Result<(), CapacityAboveOne> {
    let mut receivers = (0..instance.receiver_count()).map(AgentId::new);
    match receivers.find(|&receiver| instance.capacity(receiver) > 1) {
        Some(receiver) => Err(CapacityAboveOne {
            receiver,
            capacity: instance.capacity(receiver),
        }),
        None => Ok(()),
    }
}

/// Returns the receiver-optimal stable matching of a marriage instance, found by
/// letting the receivers propose.
fn receiver_optimal(instance: &TwoSided) -> Vec<Pair> {
    let proposers = (0..instance.proposer_count()).map(AgentId::new);
    let receivers = (0..instance.receiver_count()).map(AgentId::new);
    let swapped = TwoSided::new(
        receivers
            .map(|receiver| instance.receiver_list(receiver).to_vec())
            .collect(),
        proposers
            .map(|proposer| instance.proposer_list(proposer).to_vec())
            .collect(),
        vec![1; instance.proposer_count() as usize],
    )
    .expect("a marriage instance with its sides swapped is valid");
    let pairs = gale_shapley::stable_matching(&swapped).into_iter();
    pairs
        .map(|pair| Pair {
            proposer: pair.receiver,
            receiver: pair.proposer,
        })
        .collect()
}

/// One proposer's step in eliminating a rotation, between positions of its list.
#[derive(Debug, Clone, Copy)]
struct Move {
    proposer: AgentId,
    /// The position of its partner in the rotation.
    from: usize,
    /// The position of its partner after the elimination.
    to: usize,
}

/// A receiver's rank of its partner when it has none, below every proposer.
const UNMATCHED: u32 = u32::MAX;

/// The stable matching that the search has reached, on its way from the
/// proposer-optimal matching to the receiver-optimal one.
///
/// A proposer whose partner is not yet its receiver-optimal one is *movable*.
/// Only the proposers of an eliminated rotation change partner, so a proposer
/// stays movable until a rotation moves it.
struct CurrentMatching<'a> {
    instance: &'a TwoSided,
    /// Per proposer, the position of its partner in its list, or `None` when it
    /// is unmatched, which it then is in every stable matching.
    positions: Vec<Option<usize>>,
    /// Per proposer, the position of its partner in the receiver-optimal
    /// matching.
    final_positions: Vec<Option<usize>>,
    /// Per matched proposer, a position after its partner's. Every receiver
    /// between them prefers its own partner to the proposer, and receivers only
    /// improve, so the cursor only moves forward.
    cursors: Vec<usize>,
    /// Per receiver, its rank of its partner, or [`UNMATCHED`].
    partner_ranks: Vec<u32>,
}

impl<'a> CurrentMatching<'a> {
    fn new(instance: &'a TwoSided, proposer_optimal: &[Pair], receiver_optimal: &[Pair]) -> Self {
        let positions = positions_of(instance, proposer_optimal);
        let cursors = positions
            .iter()
            .map(|position| position.map_or(0, |position| position + 1))
            .collect();
        let mut partner_ranks = vec![UNMATCHED; instance.receiver_count() as usize];
        for (proposer, position) in positions.iter().enumerate() {
            if let Some(position) = *position {
                let proposer = AgentId::new(proposer as u32);
                let receiver = instance.proposer_list(proposer)[position];
                partner_ranks[receiver.index()] = instance.receiver_rank(proposer, position);
            }
        }
        Self {
            instance,
            positions,
            final_positions: positions_of(instance, receiver_optimal),
            cursors,
            partner_ranks,
        }
    }

    fn is_movable(&self, proposer: AgentId) -> bool {
        self.positions[proposer.index()] != self.final_positions[proposer.index()]
    }

    /// Returns the partner of the receiver at `proposer`'s next position, which
    /// follows `proposer` in a rotation if one contains it.
    fn next_proposer(&mut self, proposer: AgentId) -> AgentId {
        let position = self.next_position(proposer);
        let receiver = self.instance.proposer_list(proposer)[position];
        let rank = self.partner_ranks[receiver.index()];
        self.instance.receiver_list(receiver)[rank as usize]
    }

    /// Returns the position of the first receiver after a movable `proposer`'s
    /// partner that prefers `proposer` to its own partner, s_M(m) in Gusfield and
    /// Irving's terms, and moves the cursor up to it.
    ///
    /// The receiver-optimal partner always qualifies: it prefers `proposer`, its
    /// best stable partner, to any other. A receiver that stays unmatched never
    /// comes before it, since it would block the receiver-optimal matching.
    fn next_position(&mut self, proposer: AgentId) -> usize {
        let final_position = self.final_positions[proposer.index()].expect("a movable proposer is matched");
        let cursor = &mut self.cursors[proposer.index()];
        while *cursor < final_position {
            let receiver = self.instance.proposer_list(proposer)[*cursor];
            if self.instance.receiver_rank(proposer, *cursor) < self.partner_ranks[receiver.index()] {
                break;
            }
            *cursor += 1;
        }
        *cursor
    }

    /// Returns the moves that eliminate the rotation whose proposers, in cyclic
    /// order, are `proposers`.
    fn moves(&mut self, proposers: &[AgentId]) -> Vec<Move> {
        proposers
            .iter()
            .map(|&proposer| Move {
                proposer,
                from: self.positions[proposer.index()].expect("the proposers of a rotation are matched"),
                to: self.next_position(proposer),
            })
            .collect()
    }

    fn eliminate(&mut self, moves: &[Move]) {
        for step in moves {
            let receiver = self.instance.proposer_list(step.proposer)[step.to];
            self.positions[step.proposer.index()] = Some(step.to);
            self.cursors[step.proposer.index()] = step.to + 1;
            self.partner_ranks[receiver.index()] = self.instance.receiver_rank(step.proposer, step.to);
        }
    }
}

/// Returns per proposer the position of its partner in `pairs` in its list.
fn positions_of(instance: &TwoSided, pairs: &[Pair]) -> Vec<Option<usize>> {
    let mut positions = vec![None; instance.proposer_count() as usize];
    for pair in pairs {
        let list = instance.proposer_list(pair.proposer);
        positions[pair.proposer.index()] = list.iter().position(|&receiver| receiver == pair.receiver);
    }
    positions
}

/// Irving's search for rotations, adapted to marriage. Its sequence of movable
/// proposers p_0, p_1, ... has p_(i+1) = `next_proposer(p_i)`, and the first
/// proposer to repeat closes a rotation, whose proposers run from that one to
/// the end of the sequence.
///
/// Eliminating a rotation moves only its own proposers, and the receivers it
/// moves only improve, so the links of the sequence before it stay intact. The
/// next search continues from what is left.
struct RotationSearch {
    sequence: Vec<AgentId>,
    is_in_sequence: Vec<bool>,
    /// Every proposer below this is not movable. A proposer that stops being
    /// movable stays so, so it only moves up.
    next_start: u32,
}

impl RotationSearch {
    fn new(proposer_count: u32) -> Self {
        Self {
            sequence: Vec::new(),
            is_in_sequence: vec![false; proposer_count as usize],
            next_start: 0,
        }
    }

    /// Returns the proposers of a rotation exposed in `matching`, in cyclic
    /// order, or `None` when no proposer is movable and `matching` is
    /// receiver-optimal.
    fn next_rotation(&mut self, matching: &mut CurrentMatching) -> Option<Vec<AgentId>> {
        if self.sequence.is_empty() {
            let start = self.find_start(matching)?;
            self.push(start);
        }
        loop {
            let end = *self.sequence.last().expect("the sequence is not empty");
            let next = matching.next_proposer(end);
            debug_assert!(matching.is_movable(next), "the sequence holds movable proposers");
            if self.is_in_sequence[next.index()] {
                return Some(self.split_off_rotation(next));
            }
            self.push(next);
        }
    }

    /// Returns the first movable proposer from `next_start` on.
    fn find_start(&mut self, matching: &CurrentMatching) -> Option<AgentId> {
        let proposer_count = self.is_in_sequence.len() as u32;
        while self.next_start < proposer_count {
            let proposer = AgentId::new(self.next_start);
            if matching.is_movable(proposer) {
                return Some(proposer);
            }
            self.next_start += 1;
        }
        None
    }

    /// Removes the proposers from `first` to the end of the sequence, and returns
    /// them in order.
    fn split_off_rotation(&mut self, first: AgentId) -> Vec<AgentId> {
        let mut rotation = Vec::new();
        loop {
            let proposer = self.sequence.pop().expect("the sequence holds the first proposer");
            self.is_in_sequence[proposer.index()] = false;
            rotation.push(proposer);
            if proposer == first {
                break;
            }
        }
        rotation.reverse();
        rotation
    }

    fn push(&mut self, proposer: AgentId) {
        self.sequence.push(proposer);
        self.is_in_sequence[proposer.index()] = true;
    }
}

/// The record from which Gusfield and Irving's sparse precedence arcs follow, as
/// the rotations are eliminated in order.
struct Precedence<'a> {
    instance: &'a TwoSided,
    /// Per proposer, the rotation that last moved it.
    last_movers: Vec<Option<RotationId>>,
    /// Per receiver and rank, the rotation that moved the receiver past the
    /// proposer at that rank: from a partner it ranks below that proposer to one
    /// it ranks above. Partners only improve, so this happens at most once.
    crossings: Vec<Vec<Option<RotationId>>>,
}

impl<'a> Precedence<'a> {
    fn new(instance: &'a TwoSided) -> Self {
        let receivers = (0..instance.receiver_count()).map(AgentId::new);
        Self {
            instance,
            last_movers: vec![None; instance.proposer_count() as usize],
            crossings: receivers
                .map(|receiver| vec![None; instance.receiver_list(receiver).len()])
                .collect(),
        }
    }

    /// Returns the predecessors of the rotation that `moves` eliminate, sorted
    /// and each once: the rotation that last moved each of its proposers, and
    /// the rotation that moved each receiver that a proposer skips past it.
    fn predecessors_of(&self, moves: &[Move]) -> Vec<RotationId> {
        let mut predecessors = Vec::new();
        for step in moves {
            predecessors.extend(self.last_movers[step.proposer.index()]);
            let skipped = step.from + 1..step.to;
            let receivers = self.instance.proposer_list(step.proposer)[skipped.clone()].iter();
            for (receiver, position) in receivers.zip(skipped) {
                let rank = self.instance.receiver_rank(step.proposer, position);
                // `None`: the receiver preferred its first partner to the proposer.
                predecessors.extend(self.crossings[receiver.index()][rank as usize]);
            }
        }
        predecessors.sort_unstable();
        predecessors.dedup();
        predecessors
    }

    /// Records that `rotation` makes `moves`.
    fn record(&mut self, moves: &[Move], rotation: RotationId) {
        let next_moves = moves.iter().cycle().skip(1);
        for (step, next) in moves.iter().zip(next_moves) {
            self.last_movers[step.proposer.index()] = Some(rotation);
            // The receiver leaves the next proposer for this one.
            let receiver = self.instance.proposer_list(step.proposer)[step.to];
            let new_rank = self.instance.receiver_rank(step.proposer, step.to) as usize;
            let old_rank = self.instance.receiver_rank(next.proposer, next.from) as usize;
            for crossing in &mut self.crossings[receiver.index()][new_rank + 1..old_rank] {
                *crossing = Some(rotation);
            }
        }
    }
}

/// The receiver that makes an instance other than stable marriage, which
/// [`rotation_poset`] refuses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapacityAboveOne {
    pub receiver: AgentId,
    pub capacity: u32,
}

impl Display for CapacityAboveOne {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{} has capacity {}, but stable marriage needs capacity one",
            Agent::Receiver(self.receiver),
            self.capacity
        )
    }
}

impl Error for CapacityAboveOne {}

/// The reason [`RotationPoset::matching`] refused a set of rotations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClosedSetError {
    /// The poset has no rotation `rotation`.
    UnknownRotation { rotation: RotationId },
    /// The set holds `rotation` but not its predecessor `predecessor`.
    MissingPredecessor {
        rotation: RotationId,
        predecessor: RotationId,
    },
}

impl Display for ClosedSetError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownRotation { rotation } => write!(formatter, "rotation {} does not exist", rotation.0),
            Self::MissingPredecessor { rotation, predecessor } => {
                write!(
                    formatter,
                    "the set holds rotation {} but not its predecessor {}",
                    rotation.0, predecessor.0
                )
            }
        }
    }
}

impl Error for ClosedSetError {}
