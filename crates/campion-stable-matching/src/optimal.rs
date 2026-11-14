//! Egalitarian and minimum-weight stable marriages (solver `stable.optimal`),
//! found as a minimum-weight closed set of the [rotation poset](crate::rotations)
//! by a minimum cut.
//!
//! Every acceptable pair has a cost, and a matching costs the sum over its pairs.
//! Unmatched agents add nothing, which compares like with like, because the same
//! agents are unmatched in every stable matching.
//!
//! - [`Objective::Egalitarian`], the default, gives a pair the proposer's rank of
//!   the receiver plus the receiver's rank of the proposer. Ranks count from one,
//!   as in Irving, Leather and Gusfield, so a matching's cost is the sum of every
//!   matched agent's rank of its partner.
//! - [`Objective::Weight`] gives a pair its weight, from
//!   [`TwoSided::with_weights`] or the weight lines of a file.
//!
//! ```
//! use campion_stable_matching::check::Pair;
//! use campion_stable_matching::optimal::{Objective, stable_matching};
//! use campion_stable_matching::{AgentId, TwoSided};
//!
//! let [first, second] = [AgentId::new(0), AgentId::new(1)];
//! let pair = |proposer, receiver| Pair { proposer: AgentId::new(proposer), receiver: AgentId::new(receiver) };
//! // Each proposer ranks a different receiver first, and each receiver ranks
//! // first the proposer that ranks it second. Both matchings are stable, and
//! // their ranks tie.
//! let instance = TwoSided::new(
//!     vec![vec![first, second], vec![second, first]],
//!     vec![vec![second, first], vec![first, second]],
//!     vec![1, 1],
//! )?
//! .with_weights(vec![vec![4, 1], vec![3, 1]])?;
//!
//! let egalitarian = stable_matching(&instance, Objective::Egalitarian)?;
//! assert_eq!(egalitarian.matching, [pair(0, 0), pair(1, 1)]);
//! assert_eq!(egalitarian.cost, 6);
//!
//! let lightest = stable_matching(&instance, Objective::Weight)?;
//! assert_eq!(lightest.matching, [pair(0, 1), pair(1, 0)]);
//! assert_eq!(lightest.cost, 2);
//! assert_eq!(instance.check_optimal(Objective::Weight, &lightest), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! Optimal stable matchings cover stable marriage only. Lists may be incomplete,
//! and a receiver with a capacity above one is refused.
//!
//! # The algorithm
//!
//! Every stable matching comes from eliminating the rotations of exactly one
//! closed set from the proposer-optimal matching. Eliminating a rotation
//! (m_0, w_0), ..., (m_(r-1), w_(r-1)) changes the cost by its *elimination
//! cost* δ, the sum of cost(m_i, w_(i+1)) − cost(m_i, w_i), whatever was
//! eliminated before it. So the cheapest stable matching is the one of a closed
//! set of least total δ (Irving, Leather and Gusfield 1987).
//!
//! Picard's reduction (1976) turns that into a minimum s-t cut, which Dinitz's
//! algorithm finds through [`FlowWorkspace`]. The network has a node per
//! rotation, a source and a sink:
//!
//! - an arc of infinite capacity from each rotation to each of its predecessors,
//!   because a closed set that holds a rotation holds its predecessors;
//! - an arc from the source to each rotation ρ, of capacity max(−δ(ρ), 0);
//! - an arc from each rotation ρ to the sink, of capacity max(δ(ρ), 0).
//!
//! No minimum cut crosses an infinite arc, so the rotations on the source side of
//! one form a closed set S. The cut's value is N + Σ_(ρ∈S) δ(ρ), where N is the
//! sum of max(−δ, 0) over all rotations, so a minimum cut is a closed set of
//! least total δ. The result comes from the minimum cut closest to the source,
//! which gives the smallest optimal closed set, so it is a function of the
//! instance.
//!
//! [`Certificate`] gives the network's layout, so that its flows and flags can be
//! read, and [`TwoSided::check_optimal`] confirms a result from the preferences
//! alone.
//!
//! # Range
//!
//! The magnitudes of the costs of all acceptable pairs must sum to at most
//! `i64::MAX / 8`, which is 2⁶⁰ − 1, or the result is [`OptimalError::Overflow`].
//! That keeps every sum in range: a matching costs at most that total in
//! magnitude, and since each pair is gained and lost at most once along a chain of
//! eliminations, the elimination costs total at most twice it, which keeps within
//! the range of [`flow`](campion_graph::flow#range).
//!
//! # Sources
//!
//! - R. W. Irving, P. Leather and D. Gusfield, An efficient algorithm for the
//!   "optimal" stable marriage, Journal of the ACM 34(3), 1987.
//! - D. Gusfield and R. W. Irving, The Stable Marriage Problem: Structure and
//!   Algorithms, MIT Press, 1989.
//! - J.-C. Picard, Maximal closure of a graph and applications to combinatorial
//!   problems, Management Science 22(11), 1976.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_core::Cost;
use campion_graph::flow::{self, FlowError, FlowStatus, FlowWorkspace};
use campion_graph::{Digraph, NodeId};

use crate::check::{Pair, position_in};
use crate::rotations::{CapacityAboveOne, RotationId, rotation_poset};
use crate::{AgentId, TwoSided};

mod check;

pub use check::CertificateViolation;

/// What an optimal stable marriage minimises, as the [module documentation](self)
/// describes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Objective {
    /// The sum of every matched agent's rank of its partner, counting from one.
    #[default]
    Egalitarian,
    /// The total weight of the pairs.
    Weight,
}

/// A stable marriage of least cost, with the certificate that proves it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptimalMatching {
    /// The pairs, in order of proposer. Proposers in no pair are unmatched.
    pub matching: Vec<Pair>,
    /// The matching's cost under the objective.
    pub cost: i64,
    pub certificate: Certificate,
}

/// The certificate of an [`OptimalMatching`], which
/// [`TwoSided::check_optimal`] confirms from the preferences alone.
///
/// It is plain data, so a checker trusts none of it. The network that
/// [`flows`](Self::flows) and [`source_side`](Self::source_side) belong to
/// follows from the rotations, with k of them:
///
/// - Nodes 0 to k − 1 are the rotations, by [`RotationId`], node k is the source
///   and node k + 1 the sink.
/// - The edges come in this order: for each rotation in id order, an arc to each
///   of its predecessors in their order, of infinite capacity; then an arc from
///   the source to each rotation, of capacity max(−δ, 0); then an arc from each
///   rotation to the sink, of capacity max(δ, 0), where δ is the rotation's
///   elimination cost.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Certificate {
    /// The proposer-optimal stable matching, in order of proposer.
    pub proposer_optimal: Vec<Pair>,
    /// The rotations, indexed by [`RotationId`], each as its pairs in cyclic
    /// order, as [`Rotation::pairs`](crate::rotations::Rotation::pairs) gives
    /// them. They can be eliminated one after the other in id order.
    pub rotations: Vec<Vec<Pair>>,
    /// Per rotation, the rotations with a sparse arc to it, sorted and each once,
    /// as [`RotationPoset::predecessors`](crate::rotations::RotationPoset::predecessors)
    /// gives them.
    pub predecessors: Vec<Vec<RotationId>>,
    /// Per edge of the network, its flow in a maximum flow.
    pub flows: Vec<i64>,
    /// Per node of the network, whether it is on the source side of a minimum
    /// cut. The rotations there are the closed set of the matching.
    pub source_side: Vec<bool>,
}

/// Returns a stable marriage of least cost under `objective`, as the [module
/// documentation](self) describes.
///
/// Returns [`OptimalError::CapacityAboveOne`] for an instance other than stable
/// marriage, [`OptimalError::NoWeights`] for [`Objective::Weight`] on an instance
/// without weights, and [`OptimalError::Overflow`] for costs past the
/// [range](self#range).
pub fn stable_matching(instance: &TwoSided, objective: Objective) -> Result<OptimalMatching, OptimalError> {
    let poset = rotation_poset(instance)?;
    let pair_costs = PairCosts::new(instance, objective)?;
    let rotations: Vec<Vec<Pair>> = poset
        .rotations()
        .iter()
        .map(|rotation| rotation.pairs().to_vec())
        .collect();
    let predecessors: Vec<Vec<RotationId>> = (0..rotations.len() as u32)
        .map(|rotation| poset.predecessors(RotationId::new(rotation)).to_vec())
        .collect();

    let costs = elimination_costs(&pair_costs, poset.proposer_optimal(), &rotations);
    let network = RotationNetwork::new(&predecessors, &costs);
    let mut workspace = FlowWorkspace::new();
    let status = workspace.maximum_flow(&network.instance()?);
    assert_eq!(status, FlowStatus::Optimal, "the arcs at the terminals are finite");
    let source_side = workspace.closest_to_source().to_vec();

    let matching = poset
        .matching(&network.closed_set(&source_side))
        .expect("no infinite arc crosses a minimum cut, so its source side is closed");
    Ok(OptimalMatching {
        cost: pair_costs.matching_cost(&matching),
        matching,
        certificate: Certificate {
            proposer_optimal: poset.proposer_optimal().to_vec(),
            rotations,
            predecessors,
            flows: workspace.flows().to_vec(),
            source_side,
        },
    })
}

/// The reason [`stable_matching`] refused an instance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OptimalError {
    /// A receiver has a capacity above one, so the instance is not stable
    /// marriage.
    CapacityAboveOne(CapacityAboveOne),
    /// [`Objective::Weight`] needs an instance with weights.
    NoWeights,
    /// The pair costs are past the [range](self#range).
    Overflow,
}

impl Display for OptimalError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::CapacityAboveOne(error) => error.fmt(formatter),
            Self::NoWeights => write!(formatter, "the weight objective needs an instance with weights"),
            Self::Overflow => write!(
                formatter,
                "the magnitudes of the pair costs total more than 2^60 - 1, which could overflow"
            ),
        }
    }
}

impl Error for OptimalError {}

impl From<CapacityAboveOne> for OptimalError {
    fn from(error: CapacityAboveOne) -> Self {
        Self::CapacityAboveOne(error)
    }
}

/// The bound on the total magnitude of the pair costs, as the [module
/// documentation](self#range) gives it.
const COST_LIMIT: u64 = (i64::MAX / 8) as u64;

/// The cost of every acceptable pair under an objective, aligned with the
/// proposers' lists.
struct PairCosts<'a> {
    instance: &'a TwoSided,
    costs: Vec<Vec<i64>>,
}

impl<'a> PairCosts<'a> {
    /// Returns the pair costs of `instance` under `objective`, once they are known
    /// to be within the [range](self#range).
    fn new(instance: &'a TwoSided, objective: Objective) -> Result<Self, OptimalError> {
        let costs: Vec<Vec<i64>> = match objective {
            Objective::Egalitarian => {
                let proposers = (0..instance.proposer_count()).map(AgentId::new);
                proposers.map(|proposer| rank_sums(instance, proposer)).collect()
            }
            Objective::Weight => instance.weights().ok_or(OptimalError::NoWeights)?.to_vec(),
        };
        let total = costs.iter().flatten().try_fold(0_u64, |total, cost: &i64| {
            total
                .checked_add(cost.unsigned_abs())
                .filter(|&total| total <= COST_LIMIT)
        });
        if total.is_none() {
            return Err(OptimalError::Overflow);
        }
        Ok(Self { instance, costs })
    }

    /// Returns the cost of pairing `proposer` with the receiver at `position` of
    /// its list.
    fn cost(&self, proposer: AgentId, position: usize) -> i64 {
        self.costs[proposer.index()][position]
    }

    /// Returns the cost of `matching`, whose pairs must be acceptable.
    fn matching_cost(&self, matching: &[Pair]) -> i64 {
        matching
            .iter()
            .map(|pair| {
                let list = self.instance.proposer_list(pair.proposer);
                let position = position_in(list, pair.receiver).expect("the pairs of a matching are acceptable");
                self.cost(pair.proposer, position)
            })
            .sum()
    }
}

/// Returns, per entry of `proposer`'s list, the proposer's rank of that receiver
/// plus the receiver's rank of the proposer, both counting from one.
fn rank_sums(instance: &TwoSided, proposer: AgentId) -> Vec<i64> {
    let positions = 0..instance.proposer_list(proposer).len();
    positions
        .map(|position| position as i64 + i64::from(instance.receiver_rank(proposer, position)) + 2)
        .collect()
}

/// Returns the elimination cost of each of `rotations`, which must be a chain from
/// `proposer_optimal` in which each rotation is exposed when its turn comes.
///
/// It replays the eliminations. A proposer's partner only moves down its list, so
/// each search for its next partner resumes where the last one stopped, and the
/// replay takes time linear in the total list length.
fn elimination_costs(pair_costs: &PairCosts, proposer_optimal: &[Pair], rotations: &[Vec<Pair>]) -> Vec<i64> {
    let instance = pair_costs.instance;
    // Per proposer, the position of its partner in its list. Proposers that no
    // rotation moves keep their first value.
    let mut positions = vec![0; instance.proposer_count() as usize];
    for pair in proposer_optimal {
        let list = instance.proposer_list(pair.proposer);
        positions[pair.proposer.index()] =
            position_in(list, pair.receiver).expect("the pairs of a matching are acceptable");
    }

    let mut costs = Vec::with_capacity(rotations.len());
    for pairs in rotations {
        let next_receivers = pairs.iter().cycle().skip(1).map(|pair| pair.receiver);
        let mut cost = 0;
        for (pair, next_receiver) in pairs.iter().zip(next_receivers) {
            let list = instance.proposer_list(pair.proposer);
            let from = positions[pair.proposer.index()];
            let to = from
                + 1
                + position_in(&list[from + 1..], next_receiver)
                    .expect("a rotation moves its proposers down their lists");
            positions[pair.proposer.index()] = to;
            cost += pair_costs.cost(pair.proposer, to) - pair_costs.cost(pair.proposer, from);
        }
        costs.push(cost);
    }
    costs
}

const TOO_LARGE: &str = "the ids of a rotation network must fit in a u32";

/// Picard's network over the rotations, laid out as [`Certificate`] documents.
struct RotationNetwork {
    graph: Digraph,
    /// Per edge, its capacity.
    capacities: Vec<i64>,
    rotation_count: u32,
}

impl RotationNetwork {
    /// Builds the network of rotations with these predecessors and elimination
    /// costs, which must be in the [range](self#range).
    fn new(predecessors: &[Vec<RotationId>], costs: &[i64]) -> Self {
        let rotation_count = u32::try_from(costs.len())
            .ok()
            .filter(|&count| count < u32::MAX - 1)
            .expect(TOO_LARGE);
        let [source, sink] = [rotation_count, rotation_count + 1];
        let mut tails = Vec::new();
        let mut heads = Vec::new();
        let mut capacities = Vec::new();
        let mut push = |tail: u32, head: u32, capacity: i64| {
            tails.push(tail);
            heads.push(head);
            capacities.push(capacity);
        };
        for (rotation, rotation_predecessors) in (0..rotation_count).zip(predecessors) {
            for predecessor in rotation_predecessors {
                push(rotation, predecessor.index() as u32, i64::INFINITY);
            }
        }
        for (rotation, &cost) in (0..rotation_count).zip(costs) {
            push(source, rotation, (-cost).max(0));
        }
        for (rotation, &cost) in (0..rotation_count).zip(costs) {
            push(rotation, sink, cost.max(0));
        }
        Self {
            graph: Digraph::from_edges(sink + 1, &tails, &heads).expect(TOO_LARGE),
            capacities,
            rotation_count,
        }
    }

    /// Returns the network as a flow instance, or [`OptimalError::Overflow`] if
    /// its capacities are past the range of [`flow`].
    fn instance(&self) -> Result<flow::Instance<'_, i64>, OptimalError> {
        let [source, sink] = [self.rotation_count, self.rotation_count + 1].map(NodeId::new);
        flow::Instance::directed(&self.graph, &self.capacities, source, sink).map_err(|error| {
            assert_eq!(
                error,
                FlowError::Overflow,
                "the network has a capacity per edge, none negative, and two distinct terminals"
            );
            OptimalError::Overflow
        })
    }

    /// Returns the rotations on the source side of a cut, in id order. They form a
    /// closed set when no infinite arc crosses the cut.
    fn closed_set(&self, source_side: &[bool]) -> Vec<RotationId> {
        let rotations = (0..self.rotation_count).map(RotationId::new);
        rotations
            .zip(source_side)
            .filter_map(|(rotation, &is_inside)| is_inside.then_some(rotation))
            .collect()
    }
}
