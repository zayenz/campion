//! Δ-certificates of i64 lower bounds, and their check (D9).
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
//! [`Certificate::check`] reads only the instance and the certificate and
//! sums in i128, so a solver mistake cannot hide in it and no sum can
//! overflow. Certificates are i64 only (D2).
//!
//! **Scale.** A certificate of a search on the instance scaled by K for root
//! VAC (D15) reparametrises K times the normalised tables, and its raw bound
//! is in that scale. Every assignment's normalised cost x is an integer
//! with K·x at least the raw bound, so x is at least the raw bound over K,
//! rounded up, which [`Certificate::bound`] returns.

use std::collections::BTreeMap;
use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::num::NonZeroU32;

use campion_core::Cost;

use crate::bitset::Bitset;
use crate::model::{Instance, NodeId};

/// A claimed lower bound and the reparametrisation that proves it over the
/// live options (D9).
///
/// [`check`](Self::check) confirms it from the instance alone, so it needs no
/// trust in the solver that produced it.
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
    /// reparametrises: 1, or the [`RootVac`](crate::exact::RootVac) scale.
    pub fn scale(&self) -> NonZeroU32 {
        self.scale
    }

    /// Returns the certificate as one of the tables scaled by `scale`, if it
    /// is given.
    pub(crate) fn scaled_by(self, scale: Option<NonZeroU32>) -> Self {
        Self {
            scale: scale.unwrap_or(self.scale),
            ..self
        }
    }

    /// Checks that the certificate proves its bound for `instance`: that it
    /// matches the instance, that its amounts sum to the bound, and that every
    /// reparametrised unary cost of a live option and every reparametrised
    /// cost of a pair of live options is non-negative. ∞ costs count as
    /// non-negative. The normalised tables are multiplied by the
    /// [`scale`](Self::scale) first.
    pub fn check(&self, instance: &Instance<i64>) -> Result<(), Rejection> {
        let matrices = summed_matrices(instance, self.scale);
        let deltas = self.deltas_by_pair(instance, &matrices)?;
        if self.projected.iter().map(|&amount| i128::from(amount)).sum::<i128>() != i128::from(self.bound) {
            return Err(Rejection::Bound);
        }
        self.check_unary(instance, &deltas)?;
        self.check_edges(&matrices, &deltas)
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

    /// Checks that cᵢ(a) + Σ Δ(a) − uᵢ ≥ 0 for every live option a of every
    /// node i, summing Δ over the node's pairs.
    fn check_unary(&self, instance: &Instance<i64>, deltas: &BTreeMap<Pair, &[Vec<i64>; 2]>) -> Result<(), Rejection> {
        // `None` stands for ∞.
        let mut unary: Vec<Vec<Option<i128>>> = (0..instance.node_count())
            .map(|index| {
                let node = NodeId::new(index);
                let costs = instance.vector(instance.node(node).costs());
                costs.iter().map(|&cost| finite(cost, self.scale)).collect()
            })
            .collect();
        for (&(first, second), [at_first, at_second]) in deltas {
            for (node, delta) in [(first, at_first), (second, at_second)] {
                for (cost, &delta) in unary[node.index()].iter_mut().zip(delta) {
                    *cost = cost.map(|cost| cost + i128::from(delta));
                }
            }
        }
        for (index, costs) in unary.iter().enumerate() {
            let projected = i128::from(self.projected[index]);
            for option in self.domains[index].iter() {
                if let Some(cost) = costs[option]
                    && cost - projected < 0
                {
                    let node = NodeId::new(index);
                    return Err(Rejection::NegativeUnary { node, option });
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
        }
    }
}

impl Error for Rejection {}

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
