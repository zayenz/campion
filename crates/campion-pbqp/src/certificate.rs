//! Δ-certificates of i64 lower bounds, and their check.
//!
//! A certificate is a reparametrisation of an instance's normalised tables:
//! Δ for each edge endpoint and the amount uᵢ moved from each node into c₀.
//! If every reparametrised cost over the live options is non-negative, every
//! assignment within those options costs at least Σ uᵢ in the normalised
//! scale, because its cost is Σ uᵢ plus its reparametrised costs. It is a
//! feasible point of the dual of the local-polytope LP. The certificate
//! covers only the live options; the reasons recorded when options were
//! removed justify the removals.
//!
//! **Cliques.** A certificate of a search with the LAP clique slot also
//! holds, per clique of the slot, its nodes, its resources and its integral
//! LAP duals: a potential u′ᵢ per node, which may be negative, and a
//! potential v_r ≤ 0 per resource. A resource is a set of options at distinct
//! clique nodes, every two of which are an ∞ pair, so an assignment of
//! finite cost uses at most one of them. If every live option a of a clique
//! node i has a reparametrised unary cost of at least u′ᵢ plus the potential
//! of a's resource, or 0 if it has none, the clique's nodes cost at least
//! Σ u′ᵢ + Σ v_r: an assignment pays each used resource's potential at most
//! once and the unused ones are non-positive. The cliques are node-disjoint,
//! so the bound is Σ uᵢ plus every clique's Σ u′ᵢ + Σ v_r.
//!
//! [`Certificate::check`] recomputes the bound in i128 over the declared
//! domains. It cannot verify the reasons for removing options. Certificates
//! are i64 only.
//!
//! **Scale.** A certificate of a search on the instance scaled by K for root
//! VAC reparametrises K times the normalised tables, and its raw bound
//! is in that scale. Every assignment's normalised cost x is an integer
//! with K·x at least the raw bound, so x is at least the raw bound over K,
//! rounded up, which [`Certificate::bound`] returns.

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::num::NonZeroU32;

use campion_core::Cost;

use crate::bitset::Bitset;
use crate::model::{Instance, NodeId};
use crate::search::clique_slot::CliqueDuals;

#[cfg(feature = "runner")]
mod stored;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the substitution certificate stays crate-internal, and tests check it"
    )
)]
mod substitution;

#[cfg(test)]
pub(crate) use substitution::SubstitutionRejection;
pub(crate) use substitution::{SubstitutionCertificate, zero_closure};

/// A claimed lower bound and the reparametrisation that proves it over the
/// live options.
///
/// [`check`](Self::check) takes the live domains as given. To infer a bound
/// for the full instance, the caller must also justify the excluded options.
/// For example, keeping only the second choice of a node with costs 0 and 5
/// permits a bound of 5 on that domain even though the full optimum is 0.
///
/// With the `runner` feature it
/// serializes to the self-describing JSON form that a run record keeps when
/// the run asks for the certificate, and reads back from it:
///
/// ```json
/// {
///   "bound": 125,
///   "scale": 1,
///   "domains": [[true, true], [true, false]],
///   "projected": [100, 25],
///   "edges": [{ "first": 0, "second": 1, "first_deltas": [0, -50], "second_deltas": [0, 0] }],
///   "cliques": []
/// }
/// ```
///
/// `bound` is in the normalised scale times `scale`; `domains` holds, per
/// node, whether each option is live; `projected` is the amount moved from
/// each node into the bound; `edges` holds Δ at both ends of each node pair
/// that has any; and `cliques` holds each clique's `nodes`, `resources` (lists
/// of `{ "node", "option" }`), `node_potentials` and `resource_potentials`.
/// Reading it back checks only its JSON types, so call `check` on the result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Certificate {
    /// The lower bound in the normalised scale times `scale`.
    pub(crate) bound: i64,
    /// K, the factor of the instance's normalised tables that the
    /// reparametrisation is of, 1 unless the search ran root VAC.
    pub(crate) scale: NonZeroU32,
    /// The live options of each node.
    pub(crate) domains: Vec<Bitset>,
    /// The amount moved from each node's unary costs into the bound.
    pub(crate) projected: Vec<i64>,
    /// Δ of the node pairs that have any; a pair it leaves out has zero Δ.
    pub(crate) edges: Vec<CertifiedEdge>,
    /// The clique slot's cliques and their duals, if the search had one.
    pub(crate) cliques: Vec<CertifiedClique>,
}

/// Δ of the edges between two nodes of an instance, which are summed into one
/// edge, at each of its endpoints.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CertifiedEdge {
    pub(crate) first: NodeId,
    pub(crate) second: NodeId,
    /// Δ at `first` and at `second`, one entry per option of that node.
    pub(crate) deltas: [Vec<i64>; 2],
}

/// One clique of the LAP clique slot and the integral duals that prove its
/// value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CertifiedClique {
    pub(crate) nodes: Vec<NodeId>,
    /// Per resource, its options, at most one per clique node.
    pub(crate) resources: Vec<Vec<(NodeId, usize)>>,
    /// u′, one per node of `nodes`.
    pub(crate) node_potentials: Vec<i64>,
    /// v, one per resource, each at most 0.
    pub(crate) resource_potentials: Vec<i64>,
}

/// Why a certificate does not prove its bound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rejection {
    /// It does not match the instance's nodes, options or node pairs.
    Shape,
    /// The amounts moved into the bound do not sum to it.
    Bound,
    /// A live option's reparametrised unary cost is negative.
    NegativeUnary { node: NodeId, option: usize },
    /// The reparametrised cost of a pair of live options across the edges
    /// between two nodes is negative.
    NegativeEdge {
        first: NodeId,
        second: NodeId,
        first_option: usize,
        second_option: usize,
    },
    /// A node lies in two cliques, or twice in one.
    CliqueOverlap { node: NodeId },
    /// A clique names a node or an option that the instance does not have,
    /// or its potentials do not match its nodes and resources.
    CliqueShape,
    /// A clique's resource has two options at one node or at a node outside
    /// the clique, shares an option with another resource, has two options
    /// that are not an ∞ pair, or has a positive potential.
    CliqueResource { clique: usize, resource: usize },
    /// A live option of a clique node has a reparametrised unary cost below
    /// its node's potential plus its resource's.
    CliqueDual { node: NodeId, option: usize },
}

impl Certificate {
    /// Returns the lower bound that the certificate claims, in the normalised
    /// scale: add [`Instance::offset`] for the caller's scale. It bounds every
    /// assignment within the live options. With a [`scale`](Self::scale) K
    /// above 1 it is the bound of the scaled tables over K, rounded up.
    pub fn bound(&self) -> i64 {
        // Division truncates towards zero, so it already rounds a negative
        // quotient up.
        let scale = i64::from(self.scale.get());
        self.bound / scale + i64::from(self.bound % scale > 0)
    }

    /// Returns K, the factor of the normalised tables that the certificate
    /// reparametrises: 1, or the [`Vac`](crate::exact::Vac) scale.
    pub fn scale(&self) -> NonZeroU32 {
        self.scale
    }

    /// Returns the certificate with the clique slot's duals added, and its
    /// bound raised by their values, or `None` if the bound overflows.
    pub(crate) fn with_cliques<'d>(mut self, cliques: impl Iterator<Item = CliqueDuals<'d, i64>>) -> Option<Self> {
        for clique in cliques {
            // A partial sum of potentials can leave the range where the whole
            // does not, so the clique's value is summed wide.
            let value: i128 = clique
                .node_potentials
                .iter()
                .chain(clique.resource_potentials)
                .map(|&potential| i128::from(potential))
                .sum();
            self.bound = i64::try_from(i128::from(self.bound) + value).ok()?;
            self.cliques.push(CertifiedClique {
                nodes: clique.nodes.to_vec(),
                resources: clique.resources.to_vec(),
                node_potentials: clique.node_potentials.to_vec(),
                resource_potentials: clique.resource_potentials.to_vec(),
            });
        }
        Some(self)
    }

    /// Returns the certificate as one of the tables scaled by `scale`, if it
    /// is given.
    pub(crate) fn scaled_by(self, scale: Option<NonZeroU32>) -> Self {
        Self {
            scale: scale.unwrap_or(self.scale),
            ..self
        }
    }

    /// Checks the bound for assignments within the certificate's domains.
    /// The caller must separately justify every domain restriction before
    /// using the bound for the original instance. A checked VeriPB proof can
    /// establish a global bound independently.
    ///
    /// Checks that the certificate matches the instance, its amounts sum to the bound, and every
    /// reparametrised unary cost of a live option and every reparametrised
    /// cost of a pair of live options is non-negative. ∞ costs count as
    /// non-negative. With cliques, it also checks that they are disjoint,
    /// that their resources are at-most-one sets of the instance's ∞ entries,
    /// and that a clique node's live options cost at least their node's
    /// potential plus their resource's (or their spill column's 0) rather
    /// than 0. The normalised tables are multiplied by the [`scale`](Self::scale) first.
    pub fn check(&self, instance: &Instance<i64>) -> Result<(), Rejection> {
        let matrices = summed_matrices(instance, self.scale);
        let deltas = self.deltas_by_pair(instance, &matrices)?;
        let floors = self.clique_floors(instance, &matrices)?;
        let cliques = self
            .cliques
            .iter()
            .flat_map(|clique| clique.node_potentials.iter().chain(&clique.resource_potentials));
        let total: i128 = self
            .projected
            .iter()
            .chain(cliques)
            .map(|&amount| i128::from(amount))
            .sum();
        if total != i128::from(self.bound) {
            return Err(Rejection::Bound);
        }
        self.check_unary(instance, &deltas, &floors)?;
        self.check_edges(&matrices, &deltas)
    }

    /// Returns, per node in a clique, the least reparametrised unary cost
    /// each of its options must have: u′ᵢ plus the option's resource
    /// potential. It first checks that the cliques are disjoint and match
    /// the instance and that every resource is an at-most-one set of ∞ pairs
    /// with a non-positive potential.
    fn clique_floors(
        &self,
        instance: &Instance<i64>,
        matrices: &BTreeMap<Pair, SummedMatrix>,
    ) -> Result<Vec<Option<Vec<i128>>>, Rejection> {
        let mut floors: Vec<Option<Vec<i128>>> = vec![None; instance.node_count()];
        for (index, clique) in self.cliques.iter().enumerate() {
            if clique.node_potentials.len() != clique.nodes.len()
                || clique.resource_potentials.len() != clique.resources.len()
            {
                return Err(Rejection::CliqueShape);
            }
            for (&node, &potential) in clique.nodes.iter().zip(&clique.node_potentials) {
                let floor = floors.get_mut(node.index()).ok_or(Rejection::CliqueShape)?;
                if floor.is_some() {
                    return Err(Rejection::CliqueOverlap { node });
                }
                *floor = Some(vec![i128::from(potential); instance.domain_size(node)]);
            }
            let rows: BTreeMap<NodeId, i64> = clique
                .nodes
                .iter()
                .copied()
                .zip(clique.node_potentials.iter().copied())
                .collect();
            let mut is_taken = BTreeSet::new();
            for (resource, (options, &potential)) in
                clique.resources.iter().zip(&clique.resource_potentials).enumerate()
            {
                let rejection = Rejection::CliqueResource {
                    clique: index,
                    resource,
                };
                if potential > 0 {
                    return Err(rejection);
                }
                let is_in_range = |&(node, option): &(NodeId, usize)| {
                    node.index() < instance.node_count() && option < instance.domain_size(node)
                };
                if !options.iter().all(is_in_range) {
                    return Err(Rejection::CliqueShape);
                }
                for (position, &(node, option)) in options.iter().enumerate() {
                    let is_pairwise_infinite = options[position + 1..].iter().all(|&(other, other_option)| {
                        node != other && is_infinite(matrices, (node, option), (other, other_option))
                    });
                    if !rows.contains_key(&node) || !is_pairwise_infinite || !is_taken.insert((node, option)) {
                        return Err(rejection);
                    }
                    let floor = floors[node.index()].as_mut().expect("every clique node has floors");
                    floor[option] += i128::from(potential);
                }
            }
        }
        Ok(floors)
    }

    /// Returns the Δ of each node pair, after checking that the certificate
    /// has the instance's shape and lists each pair at most once, and only
    /// pairs that `matrices` has.
    fn deltas_by_pair<'c>(
        &'c self,
        instance: &Instance<i64>,
        matrices: &BTreeMap<Pair, SummedMatrix>,
    ) -> Result<BTreeMap<Pair, &'c [Vec<i64>; 2]>, Rejection> {
        let nodes = instance.node_count();
        let sizes_match = self.domains.len() == nodes
            && self.projected.len() == nodes
            && (0..nodes).all(|index| self.domains[index].len() == instance.domain_size(NodeId::new(index)));
        if !sizes_match {
            return Err(Rejection::Shape);
        }
        let mut deltas = BTreeMap::new();
        for edge in &self.edges {
            let pair = (edge.first, edge.second);
            let fits = matrices.contains_key(&pair)
                && edge.deltas[0].len() == instance.domain_size(edge.first)
                && edge.deltas[1].len() == instance.domain_size(edge.second);
            if !fits || deltas.insert(pair, &edge.deltas).is_some() {
                return Err(Rejection::Shape);
            }
        }
        Ok(deltas)
    }

    /// Returns the reparametrised unary cost cᵢ(a) + Σ Δ(a) − uᵢ of every
    /// option a, live or not, of every node i, summing Δ over the node's
    /// pairs, with `None` for ∞. The certificate must have the instance's
    /// shape.
    fn reparametrised_unary(
        &self,
        instance: &Instance<i64>,
        deltas: &BTreeMap<Pair, &[Vec<i64>; 2]>,
    ) -> Vec<Vec<Option<i128>>> {
        let mut unary: Vec<Vec<Option<i128>>> = (0..instance.node_count())
            .map(|index| {
                let node = NodeId::new(index);
                let costs = instance.vector(instance.node(node).costs());
                let projected = i128::from(self.projected[index]);
                costs
                    .iter()
                    .map(|&cost| finite(cost, self.scale).map(|cost| cost - projected))
                    .collect()
            })
            .collect();
        for (&(first, second), [at_first, at_second]) in deltas {
            for (node, delta) in [(first, at_first), (second, at_second)] {
                for (cost, &delta) in unary[node.index()].iter_mut().zip(delta) {
                    *cost = cost.map(|cost| cost + i128::from(delta));
                }
            }
        }
        unary
    }

    /// Checks that cᵢ(a) + Σ Δ(a) − uᵢ is at least the option's clique floor,
    /// or 0 outside the cliques, for every live option a of every node i.
    fn check_unary(
        &self,
        instance: &Instance<i64>,
        deltas: &BTreeMap<Pair, &[Vec<i64>; 2]>,
        floors: &[Option<Vec<i128>>],
    ) -> Result<(), Rejection> {
        let unary = self.reparametrised_unary(instance, deltas);
        for (index, costs) in unary.iter().enumerate() {
            let node = NodeId::new(index);
            for option in self.domains[index].iter() {
                let Some(residual) = costs[option] else {
                    continue;
                };
                match &floors[index] {
                    None if residual < 0 => return Err(Rejection::NegativeUnary { node, option }),
                    Some(floor) if residual < floor[option] => return Err(Rejection::CliqueDual { node, option }),
                    _ => {}
                }
            }
        }
        Ok(())
    }

    /// Checks that ΣC(a,b) − Δᵢ(a) − Δⱼ(b) ≥ 0 for every pair of live options
    /// a and b across the edges between every two nodes i and j.
    fn check_edges(
        &self,
        matrices: &BTreeMap<Pair, SummedMatrix>,
        deltas: &BTreeMap<Pair, &[Vec<i64>; 2]>,
    ) -> Result<(), Rejection> {
        for (pair, matrix) in matrices {
            let (first, second) = *pair;
            let delta =
                |side: usize, option: usize| deltas.get(pair).map_or(0, |deltas| i128::from(deltas[side][option]));
            for first_option in self.domains[first.index()].iter() {
                for second_option in self.domains[second.index()].iter() {
                    let Some(cost) = matrix.costs[first_option * matrix.cols + second_option] else {
                        continue;
                    };
                    if cost - delta(0, first_option) - delta(1, second_option) < 0 {
                        return Err(Rejection::NegativeEdge {
                            first,
                            second,
                            first_option,
                            second_option,
                        });
                    }
                }
            }
        }
        Ok(())
    }
}

impl Display for Rejection {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Shape => write!(formatter, "the certificate does not match the instance"),
            Self::Bound => write!(formatter, "the certificate's amounts do not sum to its bound"),
            Self::NegativeUnary { node, option } => write!(
                formatter,
                "option {option} of node {} has a negative reparametrised cost",
                node.index()
            ),
            Self::NegativeEdge {
                first,
                second,
                first_option,
                second_option,
            } => write!(
                formatter,
                "options {first_option} of node {} and {second_option} of node {} have a negative reparametrised cost",
                first.index(),
                second.index()
            ),
            Self::CliqueOverlap { node } => write!(formatter, "node {} lies in two cliques", node.index()),
            Self::CliqueShape => write!(formatter, "a clique does not match the instance"),
            Self::CliqueResource { clique, resource } => write!(
                formatter,
                "resource {resource} of clique {clique} is not an at-most-one set of ∞ pairs with a non-positive potential"
            ),
            Self::CliqueDual { node, option } => write!(
                formatter,
                "option {option} of node {} costs less than its clique potentials",
                node.index()
            ),
        }
    }
}

impl Error for Rejection {}

/// Returns whether options `first` and `second` of two distinct nodes are an
/// ∞ pair of the sum of the edges between them; with no edge, they are not.
fn is_infinite(matrices: &BTreeMap<Pair, SummedMatrix>, first: (NodeId, usize), second: (NodeId, usize)) -> bool {
    let (low, high) = if first.0 < second.0 {
        (first, second)
    } else {
        (second, first)
    };
    matrices
        .get(&(low.0, high.0))
        .is_some_and(|matrix| matrix.costs[low.1 * matrix.cols + high.1].is_none())
}

/// Two nodes, the lower first.
type Pair = (NodeId, NodeId);

/// The sum of the normalised matrices of the edges between two nodes, with
/// `None` for ∞.
struct SummedMatrix {
    cols: usize,
    costs: Vec<Option<i128>>,
}

/// Returns the sum of the normalised matrices of each node pair's edges,
/// times `scale`.
fn summed_matrices(instance: &Instance<i64>, scale: NonZeroU32) -> BTreeMap<Pair, SummedMatrix> {
    let mut sums: BTreeMap<Pair, SummedMatrix> = BTreeMap::new();
    for edge in instance.edges() {
        let matrix = instance.matrix(edge.matrix());
        let sum = sums
            .entry((edge.first(), edge.second()))
            .or_insert_with(|| SummedMatrix {
                cols: matrix.cols(),
                costs: vec![Some(0); matrix.costs().len()],
            });
        for (sum, &cost) in sum.costs.iter_mut().zip(matrix.costs()) {
            *sum = sum.zip(finite(cost, scale)).map(|(sum, cost)| sum + cost);
        }
    }
    sums
}

/// Returns `cost` widened and times `scale`, or `None` if it is ∞. The
/// product of two 64-bit values fits in i128.
fn finite(cost: i64, scale: NonZeroU32) -> Option<i128> {
    (!cost.is_infinite()).then_some(i128::from(cost) * i128::from(scale.get()))
}
