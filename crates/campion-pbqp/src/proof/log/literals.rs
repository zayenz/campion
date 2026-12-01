//! The literal sets of the proof: for each node pair that a step names, the
//! literals of its option pairs.
//!
//! A node pair with edges in the instance has the encoding's pair as its set,
//! with the same id: a tuple pair's `y` literals are in the model, and a
//! clause pair's are introduced when a step first needs them. A node pair
//! without edges that RII joins gets a z-set, with one `z` literal for every
//! option pair, which the proof introduces like a clause pair. Its id follows
//! the pairs'. Sets are never dropped, so every later step between the same
//! two nodes reuses them.
//!
//! A created edge maps to the set of its endpoints. The kernel hands a
//! released edge's index to the next edge it creates, and creates it, with
//! its elimination, before any move on it, so the mapping of an index is
//! always that of its live edge and needs no undo.

use std::collections::BTreeMap;
use std::ops::Range;

use crate::model::NodeId;
use crate::proof::encoding::{Encoding, NodePair};
use crate::proof::{LoggedCost, Variable};
use crate::working::GraphEdge;

/// Every literal set of the proof, by id.
pub(super) struct LiteralSets {
    /// The set of each node pair, by its endpoints, the lower first.
    by_nodes: BTreeMap<(NodeId, NodeId), usize>,
    /// The endpoints of each z-set, in id order after the pairs.
    products: Vec<(NodeId, NodeId)>,
    pair_count: usize,
    /// The set of each created edge, by its graph index.
    created: BTreeMap<usize, usize>,
}

impl LiteralSets {
    /// Returns the sets of the encoding's pairs, whose ids are the pairs'.
    pub(super) fn new<C: LoggedCost>(encoding: &Encoding<'_, C>) -> Self {
        let by_nodes = encoding
            .pairs
            .iter()
            .enumerate()
            .map(|(index, pair)| ((pair.first, pair.second), index))
            .collect();
        Self {
            by_nodes,
            products: Vec::new(),
            pair_count: encoding.pairs.len(),
            created: BTreeMap::new(),
        }
    }

    /// Returns the set of the nodes `first` < `second`, adding a z-set if
    /// they have none, and whether it was added.
    pub(super) fn between(&mut self, first: NodeId, second: NodeId) -> (usize, bool) {
        debug_assert!(first < second, "a set's endpoints come in id order");
        if let Some(&set) = self.by_nodes.get(&(first, second)) {
            return (set, false);
        }
        let set = self.pair_count + self.products.len();
        self.products.push((first, second));
        self.by_nodes.insert((first, second), set);
        (set, true)
    }

    /// Returns the set of the nodes `first` < `second`, which a step between
    /// them added.
    pub(super) fn of_nodes(&self, first: NodeId, second: NodeId) -> usize {
        self.by_nodes[&(first, second)]
    }

    /// Returns the set of the kernel's live `edge`. The kernel numbers its
    /// setup edges by node pair in the encoding's order, so a setup edge's
    /// index is its pair's.
    pub(super) fn of_edge(&self, edge: GraphEdge) -> usize {
        if edge.index() < self.pair_count {
            return edge.index();
        }
        *self
            .created
            .get(&edge.index())
            .expect("a created edge is mapped at its elimination, before any step names it")
    }

    /// Maps the created `edge` to `set`, replacing the mapping of a released
    /// edge with the same index.
    pub(super) fn map_created(&mut self, edge: GraphEdge, set: usize) {
        self.created.insert(edge.index(), set);
    }

    /// Returns the id of every set, the pairs' and then the z-sets'.
    pub(super) fn ids(&self) -> Range<usize> {
        0..self.pair_count + self.products.len()
    }

    /// Returns the set `set`.
    pub(super) fn get<'e, C: LoggedCost>(&self, encoding: &'e Encoding<'e, C>, set: usize) -> LiteralSet<'e, C> {
        if let Some(pair) = encoding.pairs.get(set) {
            return LiteralSet {
                first: pair.first,
                second: pair.second,
                rows: pair.rows(),
                cols: pair.cols(),
                pair: Some(pair),
            };
        }
        let (first, second) = self.products[set - self.pair_count];
        let instance = encoding.instance;
        LiteralSet {
            first,
            second,
            rows: instance.domain_size(first),
            cols: instance.domain_size(second),
            pair: None,
        }
    }
}

/// The literals of one node pair: options of `first` index its rows and those
/// of `second` its columns.
#[derive(Clone, Copy)]
pub(super) struct LiteralSet<'e, C> {
    pub(super) first: NodeId,
    pub(super) second: NodeId,
    pub(super) rows: usize,
    pub(super) cols: usize,
    /// The encoding's pair, or `None` for a z-set.
    pub(super) pair: Option<&'e NodePair<'e, C>>,
}

impl<C: LoggedCost> LiteralSet<'_, C> {
    /// Returns the literal of the entry, or `None` if the entry is forbidden
    /// and has none. A z-set forbids no entry.
    pub(super) fn entry(&self, row: usize, col: usize) -> Option<Variable> {
        match self.pair {
            Some(pair) => pair.finite_entry(row, col),
            None => Some(Variable::Product {
                first: self.first,
                second: self.second,
                first_option: row,
                second_option: col,
            }),
        }
    }

    /// Returns whether the model has the set's literals and marginals.
    pub(super) fn is_in_model(&self) -> bool {
        self.pair.is_some_and(|pair| !pair.is_clause_pair())
    }

    /// Returns the node at `side`, 0 for the rows and 1 for the columns.
    pub(super) fn node(&self, side: usize) -> NodeId {
        if side == 0 { self.first } else { self.second }
    }
}

/// A literal set seen from one of its nodes, the *own* node, which may be its
/// second: a triangle of RII reads each set with the eliminated node, or the
/// lower neighbour, as its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Oriented {
    pub(super) set: usize,
    /// Whether the own node is the set's second.
    pub(super) is_swapped: bool,
}

impl Oriented {
    /// Returns the set's (row, column) of the entry with option `own` of the
    /// own node and `other` of the other node.
    pub(super) fn entry(self, own: usize, other: usize) -> (usize, usize) {
        if self.is_swapped { (other, own) } else { (own, other) }
    }

    /// Returns the side of the own node in the set.
    pub(super) fn own_side(self) -> usize {
        usize::from(self.is_swapped)
    }
}
