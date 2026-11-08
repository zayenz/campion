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

/// A node that a reduction eliminated, and how.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Elimination {
    pub(crate) node: NodeId,
    pub(crate) rule: EliminationRule,
}

/// The reduction that eliminated a node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(
    clippy::enum_variant_names,
    reason = "each rule is named by the degree of the node it eliminates"
)]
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
}

impl Elimination {
    /// Returns the disconnected edges whose costs the node's choice depends
    /// on, each with its neighbour and the node's side.
    pub(crate) fn used(&self) -> &[Adjacent] {
        match &self.rule {
            EliminationRule::DegreeZero => &[],
            EliminationRule::DegreeOne { used } => slice::from_ref(used),
            EliminationRule::DegreeTwo { used, .. } => used,
        }
    }

    /// Returns the edge that the elimination created, if it created one.
    pub(crate) fn produced(&self) -> Option<GraphEdge> {
        match self.rule {
            EliminationRule::DegreeZero | EliminationRule::DegreeOne { .. } => None,
            EliminationRule::DegreeTwo { produced, .. } => Some(produced),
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
    /// neighbours, and the lowest such option on a tie (D18). The result stays
    /// within the domains, and costs c₀ plus the cost of the other nodes'
    /// options under the live edges, so it is optimal when they are.
    ///
    /// # Panics
    ///
    /// Panics if `assignment` does not have one entry per node.
    pub(crate) fn backpropagate(&self, assignment: &mut [usize]) {
        assert_eq!(assignment.len(), self.node_count(), "one option per node");
        for elimination in self.eliminations.iter().rev() {
            assignment[elimination.node.index()] = self.best_option(elimination, assignment);
        }
    }

    /// Returns the option that [`backpropagate`](Self::backpropagate) chooses
    /// for an eliminated node, given the options of its neighbours.
    fn best_option(&self, elimination: &Elimination, assignment: &[usize]) -> usize {
        let node = elimination.node;
        let cost = |option| {
            elimination
                .used()
                .iter()
                .fold(self.unary_cost(node, option), |sum, &used| {
                    let other = assignment[used.neighbour.index()];
                    sum.plus(self.reparametrised_cost(used, option, other))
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
