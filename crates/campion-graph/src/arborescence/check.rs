use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::mem;

use campion_core::{Cost, Direction, SolutionChecker};

use super::{DualSet, Duals, Instance};
use crate::assignment::magnitude;
use crate::spanning::checked_total;
use crate::{EdgeId, NodeId, UnionFind};

/// Confirms that a list of edges is an arborescence of the instance and returns its
/// weight, summed in the list's order. This says nothing about minimality, which
/// [`Instance::check_optimal`] tests.
impl<C: Cost + Copy> SolutionChecker for Instance<'_, C> {
    type Cost = C;
    type Assignment = Vec<EdgeId>;
    type Violation = Violation;

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn recompute_cost(&self, edges: &Vec<EdgeId>) -> Result<C, Violation> {
        self.arborescence_weight(edges)
    }
}

impl<C: Cost + Copy> Instance<'_, C> {
    /// Checks that `edges` is a minimum arborescence, with `duals` as the certificate.
    /// The [module documentation](super#checking) gives the conditions and says why they
    /// suffice. On `i64` this is a proof, and on `f64` only when the weights and the duals
    /// are integers in the range [its section](super#f64) gives.
    pub fn check_optimal(&self, edges: &[EdgeId], duals: &Duals<C>) -> Result<(), Violation> {
        let weight = self.arborescence_weight(edges)?;
        self.confirm_forest(duals)?;
        self.confirm_values(duals)?;
        self.confirm_none_overpaid(duals)?;
        let values = duals.sets.iter().map(|set| set.value);
        let total = checked_total(values).expect("confirmed values stay within 4nW, inside the range rule");
        if total != weight {
            return Err(Violation::DualTotal);
        }
        Ok(())
    }

    /// Checks that `nodes` proves that no arborescence exists: it is a set of known nodes
    /// without the root, and no usable arc enters it. The set need not hold every node
    /// the root cannot reach. This adds nothing, so it is a proof on every cost type.
    pub fn check_unreachable(&self, nodes: &[NodeId]) -> Result<(), Violation> {
        if nodes.is_empty() {
            return Err(Violation::EmptyWitness);
        }
        let mut is_inside = vec![false; self.graph.node_count() as usize];
        for &node in nodes {
            let slot = is_inside.get_mut(node.index()).ok_or(Violation::UnknownNode { node })?;
            if mem::replace(slot, true) {
                return Err(Violation::RepeatedNode { node });
            }
        }
        if is_inside[self.root.index()] {
            return Err(Violation::WitnessHoldsRoot);
        }
        let enters = |edge: &EdgeId| {
            let [tail, head] = self.graph.ends(*edge);
            is_inside[head.index()] && !is_inside[tail.index()]
        };
        match self.usable_edges().find(enters) {
            Some(edge) => Err(Violation::EnteringEdge { edge }),
            None => Ok(()),
        }
    }

    /// Returns the weight of `edges` if they are an arborescence from the root. A spanning
    /// tree in which no node has two entering arcs and the root has none is one.
    fn arborescence_weight(&self, edges: &[EdgeId]) -> Result<C, Violation> {
        let nodes = self.graph.node_count();
        let expected = nodes as usize - 1;
        if edges.len() != expected {
            return Err(Violation::EdgeCount {
                expected,
                edges: edges.len(),
            });
        }
        let mut is_entered = vec![false; nodes as usize];
        let mut joined = UnionFind::new(nodes);
        for &edge in edges {
            if edge.index() >= self.graph.edge_count() as usize {
                return Err(Violation::UnknownEdge { edge });
            }
            if !self.is_usable(edge) {
                return Err(Violation::UnusableEdge { edge });
            }
            let [tail, head] = self.graph.ends(edge);
            if mem::replace(&mut is_entered[head.index()], true) {
                return Err(Violation::RepeatedHead { node: head });
            }
            if !joined.union(tail, head) {
                return Err(Violation::Cycle { edge });
            }
        }
        let weights = edges.iter().map(|edge| self.weights[edge.index()]);
        Ok(checked_total(weights).expect("the range rule keeps an arborescence's weight within nW"))
    }

    /// Confirms that the sets form a forest whose contracted sets are nonempty and avoid
    /// the root, which the root's own entry having no parent ensures. A parent above its
    /// child leaves no room for a cycle, and two members per set leave no empty set.
    fn confirm_forest(&self, duals: &Duals<C>) -> Result<(), Violation> {
        let nodes = self.graph.node_count() as usize;
        let sets = duals.sets.len();
        if sets < nodes {
            return Err(Violation::TooFewSets { nodes, sets });
        }
        let mut member_counts = vec![0_usize; sets];
        for (set, entry) in duals.sets.iter().enumerate() {
            if let Some(parent) = entry.parent {
                if parent < nodes || parent <= set || parent >= sets {
                    return Err(Violation::InvalidParent { set });
                }
                member_counts[parent] += 1;
            }
        }
        if let Some(position) = member_counts[nodes..].iter().position(|&members| members < 2) {
            return Err(Violation::TooFewMembers { set: nodes + position });
        }
        let root = &duals.sets[self.root.index()];
        if root.parent.is_some() {
            return Err(Violation::RootInSet);
        }
        if root.value != C::ZERO {
            return Err(Violation::RootValue);
        }
        Ok(())
    }

    /// Confirms that each value is finite, within the limit that keeps the sums of a check
    /// safe, and not negative on a contracted set.
    fn confirm_values(&self, duals: &Duals<C>) -> Result<(), Violation> {
        let nodes = self.graph.node_count() as usize;
        for (set, entry) in duals.sets.iter().enumerate() {
            let value = entry.value;
            if !value.is_valid() || value.is_infinite() {
                return Err(Violation::InvalidValue { set });
            }
            if magnitude(value) > self.dual_limit {
                return Err(Violation::ValueBeyondLimit { set });
            }
            if set >= nodes && value < C::ZERO {
                return Err(Violation::NegativeValue { set });
            }
        }
        Ok(())
    }

    fn confirm_none_overpaid(&self, duals: &Duals<C>) -> Result<(), Violation> {
        let is_overpaid = |edge: &EdgeId| {
            let [tail, head] = self.graph.ends(*edge);
            paid(&duals.sets, tail, head) > self.weights[edge.index()]
        };
        match self.usable_edges().find(is_overpaid) {
            Some(edge) => Err(Violation::Overpaid { edge }),
            None => Ok(()),
        }
    }
}

/// Returns the total value of the sets that hold `head` and not `tail`, in a forest whose
/// parents have higher ids than their children.
///
/// Two walks start at the two nodes. The one at the lower id cannot be at an ancestor of
/// the other, so it moves up, and a walk leaving a top set goes past the end. They meet at
/// the lowest set holding both, or past the end if there is none, and everything the
/// walk from `head` left on the way holds `head` and not `tail`.
fn paid<C: Cost + Copy>(sets: &[DualSet<C>], tail: NodeId, head: NodeId) -> C {
    let parent = |set: usize| sets[set].parent.unwrap_or(sets.len());
    let (mut from, mut to) = (tail.index(), head.index());
    let mut total = C::ZERO;
    while from != to {
        if from < to {
            from = parent(from);
        } else {
            total = total.plus(sets[to].value);
            to = parent(to);
        }
    }
    total
}

/// The reason a claimed result does not hold for an [`Instance`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Violation {
    /// An arborescence has `expected` edges, one per node but the root.
    EdgeCount { expected: usize, edges: usize },
    /// The graph has no such edge.
    UnknownEdge { edge: EdgeId },
    /// This edge is infinite, a self-loop or enters the root.
    UnusableEdge { edge: EdgeId },
    /// Two edges enter this node.
    RepeatedHead { node: NodeId },
    /// This edge closes a cycle.
    Cycle { edge: EdgeId },
    /// The duals need an entry per node.
    TooFewSets { nodes: usize, sets: usize },
    /// The parent of this set is no contracted set above it.
    InvalidParent { set: usize },
    /// This contracted set has fewer than two members, so it could be empty, and a
    /// value on an empty set would pad the total.
    TooFewMembers { set: usize },
    /// The root is in a contracted set, which no arborescence must enter.
    RootInSet,
    /// The root has a value, which no arc pays for.
    RootValue,
    /// This set's value is infinite or NaN.
    InvalidValue { set: usize },
    /// This set's value is beyond 2W, the limit the
    /// [module documentation](super#range) gives.
    ValueBeyondLimit { set: usize },
    /// This contracted set's value is negative.
    NegativeValue { set: usize },
    /// The sets this edge enters are worth more than its weight.
    Overpaid { edge: EdgeId },
    /// The values do not add up to the weight of the edges, so these duals prove nothing
    /// about them.
    DualTotal,
    /// A set of no nodes proves nothing.
    EmptyWitness,
    /// The graph has no such node.
    UnknownNode { node: NodeId },
    /// This node appears twice in a witness.
    RepeatedNode { node: NodeId },
    /// A witness must leave out the root, which needs no arc.
    WitnessHoldsRoot,
    /// This usable edge enters the witness from outside.
    EnteringEdge { edge: EdgeId },
}

impl Display for Violation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::EdgeCount { expected, edges } => {
                write!(formatter, "an arborescence has {expected} edges, not {edges}")
            }
            Self::UnknownEdge { edge } => write!(formatter, "the graph has no edge {}", edge.index()),
            Self::UnusableEdge { edge } => write!(formatter, "edge {} is not usable", edge.index()),
            Self::RepeatedHead { node } => write!(formatter, "two edges enter node {}", node.index()),
            Self::Cycle { edge } => write!(formatter, "edge {} closes a cycle", edge.index()),
            Self::TooFewSets { nodes, sets } => write!(formatter, "{sets} sets do not cover {nodes} nodes"),
            Self::InvalidParent { set } => write!(formatter, "set {set} has an invalid parent"),
            Self::TooFewMembers { set } => write!(formatter, "set {set} has fewer than two members"),
            Self::RootInSet => write!(formatter, "the root is in a contracted set"),
            Self::RootValue => write!(formatter, "the root has a value"),
            Self::InvalidValue { set } => write!(formatter, "set {set} has no finite value"),
            Self::ValueBeyondLimit { set } => write!(formatter, "the value of set {set} is too large"),
            Self::NegativeValue { set } => write!(formatter, "contracted set {set} has a negative value"),
            Self::Overpaid { edge } => write!(formatter, "edge {} is overpaid", edge.index()),
            Self::DualTotal => write!(formatter, "the values do not add up to the weight of the edges"),
            Self::EmptyWitness => write!(formatter, "the witness holds no nodes"),
            Self::UnknownNode { node } => write!(formatter, "the graph has no node {}", node.index()),
            Self::RepeatedNode { node } => write!(formatter, "node {} appears twice", node.index()),
            Self::WitnessHoldsRoot => write!(formatter, "the witness holds the root"),
            Self::EnteringEdge { edge } => write!(formatter, "edge {} enters the witness", edge.index()),
        }
    }
}

impl Error for Violation {}
