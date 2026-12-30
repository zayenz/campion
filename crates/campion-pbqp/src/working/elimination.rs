//! The entries of the working graph's elimination stack, and backpropagation,
//! which reads them to choose an option for every eliminated node.
//!
//! An entry copies no costs. Once a node is eliminated nothing writes its
//! unary costs, its domain or the edges it used, so backpropagation reads them
//! from the graph.

use std::slice;

use campion_core::Cost;

use super::{Adjacent, GraphEdge, Observer, WorkingGraph};
use crate::model::NodeId;

/// A node that a reduction or an RN step eliminated, and how.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Elimination {
    pub(crate) node: NodeId,
    pub(crate) rule: EliminationRule,
}

/// The reduction or RN step that eliminated a node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum EliminationRule {
    /// R0: the node had no live edges.
    DegreeZero,
    /// RI: the node had one live edge, `used`, which the rule folded into the
    /// neighbour and disconnected.
    DegreeOne { used: Adjacent },
    /// RII: the node had two live edges, `used`, with the lower neighbour
    /// first. The rule disconnected them and the live edge between the
    /// neighbours, `replaced`, if there was one, and joined the neighbours by
    /// `produced`, whose matrix adds the least cost through the node to the
    /// costs of `replaced`.
    DegreeTwo {
        used: [Adjacent; 2],
        produced: GraphEdge,
        replaced: Option<GraphEdge>,
    },
    /// RM: the neighbour across `used` determined the node's option, because
    /// each of the neighbour's live options had at most one live option of the
    /// node at finite cost. The rule folded `used` into the neighbour and
    /// disconnected it. It replaced each other live edge of the node, together
    /// with the live edge from the neighbour to the same node if there was
    /// one, by an edge from the neighbour in `produced`, whose matrix adds the
    /// edge's costs at the node's determined option to the costs of the
    /// replaced edge.
    Merge { used: Adjacent, produced: CreatedEdges },
    /// Late-decision RN: the step disconnected the node's live edges, `used`,
    /// without moving their costs, which stay on the disconnected edges until
    /// backpropagation chooses the node's option from them. This is not a
    /// reduction: the graph no longer charges those costs, so it relaxes the
    /// problem.
    LateDecision { used: Box<[Adjacent]> },
    /// Early-decision RN: the step removed every live option of the node but
    /// one, then folded each live edge, `used`, into its neighbour as RI does.
    /// This is not a reduction: it restricts the problem to the chosen option.
    EarlyDecision { used: Box<[Adjacent]> },
}

/// The `count` consecutive edges from `first` that one elimination created.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CreatedEdges {
    pub(crate) first: GraphEdge,
    pub(crate) count: usize,
}

impl CreatedEdges {
    pub(crate) fn iter(self) -> impl Iterator<Item = GraphEdge> {
        (self.first.0..self.first.0 + self.count).map(GraphEdge)
    }
}

impl Elimination {
    /// Returns the disconnected edges whose costs the node's choice depends
    /// on, each with its neighbour and the node's side.
    pub(crate) fn used(&self) -> &[Adjacent] {
        match &self.rule {
            EliminationRule::DegreeZero => &[],
            EliminationRule::DegreeOne { used } | EliminationRule::Merge { used, .. } => slice::from_ref(used),
            EliminationRule::DegreeTwo { used, .. } => used,
            EliminationRule::LateDecision { used } | EliminationRule::EarlyDecision { used } => used,
        }
    }

    /// Returns the edges that the elimination created.
    pub(crate) fn produced(&self) -> Option<CreatedEdges> {
        match self.rule {
            EliminationRule::DegreeZero
            | EliminationRule::DegreeOne { .. }
            | EliminationRule::LateDecision { .. }
            | EliminationRule::EarlyDecision { .. } => None,
            EliminationRule::DegreeTwo { produced, .. } => Some(CreatedEdges {
                first: produced,
                count: 1,
            }),
            EliminationRule::Merge { produced, .. } => Some(produced),
        }
    }
}

impl<C: Cost, Obs: Observer<C>> WorkingGraph<'_, C, Obs> {
    /// Completes `assignment` by choosing an option for every eliminated
    /// node, latest elimination first.
    ///
    /// The entries of the other nodes must be live options; those of
    /// eliminated nodes are overwritten. Each eliminated node takes the live
    /// option with the lowest reparametrised unary cost plus the
    /// reparametrised costs of the edges it used, given the options of their
    /// neighbours, and the lowest such option on a tie. The result stays
    /// within the domains, and costs c₀ plus the cost of the other nodes'
    /// options under the live edges, so it is optimal when they are. That
    /// holds only while every elimination is a reduction: a late-decision RN
    /// step disconnects edges without moving their costs, and for it
    /// backpropagation is only LLVM's heuristic recovery, whose result may
    /// cost more, even ∞.
    ///
    /// # Panics
    ///
    /// Panics if `assignment` does not have one entry per node.
    pub(crate) fn backpropagate(&self, assignment: &mut [usize]) {
        self.backpropagate_since(0, assignment);
    }

    /// Chooses an option for every node eliminated at position `first` or
    /// later of the elimination stack, latest first, as
    /// [`backpropagate`](Self::backpropagate) does, and leaves the other
    /// entries of `assignment` as they are.
    ///
    /// An elimination reads only nodes that were live when it ran, so each
    /// such node's entry must be a live option or one that this replay
    /// chooses. With `first` the length of the stack at a checkpoint, the
    /// nodes eliminated since then thus take the options that full
    /// backpropagation would give them.
    ///
    /// # Panics
    ///
    /// Panics if `assignment` does not have one entry per node, or if
    /// `first` is beyond the stack.
    pub(crate) fn backpropagate_since(&self, first: usize, assignment: &mut [usize]) {
        assert_eq!(assignment.len(), self.node_count(), "one option per node");
        for elimination in self.eliminations[first..].iter().rev() {
            assignment[elimination.node.index()] = self.best_option(elimination, assignment);
        }
    }

    /// Returns the option that [`backpropagate`](Self::backpropagate) chooses
    /// for an eliminated node, given the options of its neighbours.
    fn best_option(&self, elimination: &Elimination, assignment: &[usize]) -> usize {
        let node = elimination.node;
        let used: Vec<_> = elimination
            .used()
            .iter()
            .map(|&used| (self.entry_matrix(used), assignment[used.neighbour.index()]))
            .collect();
        let cost = |option| {
            used.iter().fold(self.unary_cost(node, option), |sum, (matrix, other)| {
                sum.plus(matrix.cost(option, *other))
            })
        };
        let mut options = self.domain(node).iter();
        let first = options.next().expect("an eliminated node has a live option");
        let (best, _) = options.fold((first, cost(first)), |(best, lowest), option| {
            let cost = cost(option);
            if cost < lowest { (option, cost) } else { (best, lowest) }
        });
        best
    }
}
