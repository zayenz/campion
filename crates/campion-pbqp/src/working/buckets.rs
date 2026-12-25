//! The bucket index of a working graph, which unary projection reads.
//!
//! Each node is filed in the bucket of its largest live reparametrised unary
//! cost, or in a higher one. When c₀ rises or the upper bound falls, unary projection can
//! prune only at nodes whose largest cost reaches the new gap between them,
//! so it reads those nodes from the buckets instead of visiting every node.
//! toulbar2 keeps the same index (tb2wcsp.cpp:5557–5594).
//!
//! The index summarises the costs of the graph, so it must be restored with
//! them by whatever restores the graph; an index kept outside the graph would
//! go stale after a restoration, miss prunes and make results depend on what
//! ran before. The working graph therefore owns it, and its changes go
//! on the graph's trail like every other change, so `undo_to` restores it and
//! `Clone` copies it. The index follows the graph's restoration mechanism
//! rather than choosing one, following the graph's trail.

use campion_core::Cost;

use crate::bitset::Bitset;
use crate::builder::COMPONENT_LIMIT;
use crate::model::{Instance, NodeId};

/// At most this many bucket bounds, which on i64 covers every finite cost.
const MAX_BOUNDS: usize = 64;

/// The largest magnitude of a component of a lexicographic bound that may
/// still double: 2⁴⁸, the builder's range rule's bound on a normalised
/// entry.
const DOUBLING_LIMIT: u64 = 2 * COMPONENT_LIMIT as u64;

/// The nodes filed by bucket.
///
/// Bucket 0 holds the costs below the first bound, bucket k the costs from
/// bound k − 1 up to bound k, and the last bucket every cost from the last
/// bound up, ∞ included. The bounds double from the least positive finite
/// cost of the instance, so they need nothing of a cost but addition.
///
/// A [`Lex`](campion_core::Lex) bound doubles in every component, and its
/// leading component may never reach infinity, so the bounds stop once a
/// component passes [`DOUBLING_LIMIT`]; no trailing component can then leave
/// `i64`. Higher costs share the last bucket, which can cost visits but
/// never a prune.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Buckets<C> {
    bounds: Vec<C>,
    /// The bucket of each node.
    bucket_of_node: Vec<usize>,
    /// The nodes in each bucket.
    members: Vec<Bitset>,
}

impl<C: Cost> Buckets<C> {
    /// Files each node by `largest`, its largest cost, with bounds from the
    /// least positive finite normalised cost of `instance`.
    pub(super) fn new(instance: &Instance<C>, largest: impl ExactSizeIterator<Item = C>) -> Self {
        let mut bounds = Vec::new();
        if let Some(least) = least_positive_cost(instance) {
            let mut bound = least;
            while !bound.is_infinite() && bounds.len() < MAX_BOUNDS {
                bounds.push(bound.clone());
                if !may_double(&bound) {
                    break;
                }
                bound = bound.clone().plus(bound);
            }
        }
        let mut buckets = Self {
            members: vec![Bitset::new(largest.len()); bounds.len() + 1],
            bucket_of_node: Vec::with_capacity(largest.len()),
            bounds,
        };
        for (index, cost) in largest.enumerate() {
            let bucket = buckets.bucket_holding(&cost);
            buckets.bucket_of_node.push(bucket);
            buckets.members[bucket].insert(index);
        }
        buckets
    }

    /// Returns the bucket that holds `cost`.
    pub(super) fn bucket_holding(&self, cost: &C) -> usize {
        self.bounds.partition_point(|bound| bound <= cost)
    }

    pub(super) fn bucket(&self, node: NodeId) -> usize {
        self.bucket_of_node[node.index()]
    }

    /// Moves `node` into `bucket`.
    pub(super) fn file(&mut self, node: NodeId, bucket: usize) {
        let previous = std::mem::replace(&mut self.bucket_of_node[node.index()], bucket);
        self.members[previous].remove(node.index());
        self.members[bucket].insert(node.index());
    }

    /// Returns the nodes filed where a largest cost of at least `gap` can
    /// be: every node whose largest cost reaches `gap`, and perhaps others.
    pub(super) fn reaching(&self, gap: C) -> Bitset {
        let mut nodes = Bitset::new(self.bucket_of_node.len());
        for members in &self.members[self.bucket_holding(&gap)..] {
            nodes.union_with(members);
        }
        nodes
    }
}

/// Returns whether doubling `bound` keeps a lexicographic bound's components
/// in range. Scalar bounds always may: infinity stops them.
fn may_double<C: Cost>(bound: &C) -> bool {
    bound.components().is_none_or(|components| {
        components
            .iter()
            .all(|component| component.unsigned_abs() <= DOUBLING_LIMIT)
    })
}

/// Returns the least positive finite cost in the normalised tables of
/// `instance`, if it has one.
fn least_positive_cost<C: Cost>(instance: &Instance<C>) -> Option<C> {
    let vectors = instance.nodes().iter().map(|node| instance.vector(node.costs()));
    let matrices = instance
        .edges()
        .iter()
        .map(|edge| instance.matrix(edge.matrix()).costs());
    vectors
        .chain(matrices)
        .flatten()
        .filter(|cost| **cost > C::ZERO && !cost.is_infinite())
        .fold(None, |least, cost| match least {
            Some(least) if least <= cost => Some(least),
            _ => Some(cost),
        })
        .cloned()
}
