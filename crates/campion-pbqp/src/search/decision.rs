//! Decisions, the constraints that search paths hold (D17).

use campion_core::Cost;

use crate::model::NodeId;
use crate::working::{DecisionId, Observer, Reason, WorkingGraph};

/// A constraint on one node's option, which search applies as a branching
/// decision or an assumption.
///
/// A path holds decisions rather than branch indices, because replay may
/// reach a different state from the one that search reached, where "the
/// first alternative" could mean another node or option.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Decision {
    /// The node takes `option`.
    Assign { node: NodeId, option: usize },
    /// The node does not take `option`.
    Remove { node: NodeId, option: usize },
}

impl Decision {
    /// Returns the node that the decision constrains.
    pub(crate) fn node(self) -> NodeId {
        match self {
            Decision::Assign { node, .. } | Decision::Remove { node, .. } => node,
        }
    }

    /// Returns whether choosing `option` at the decision's node satisfies the
    /// decision.
    pub(crate) fn permits(self, option: usize) -> bool {
        match self {
            Decision::Assign { option: assigned, .. } => option == assigned,
            Decision::Remove { option: removed, .. } => option != removed,
        }
    }

    /// Removes every live option of the decision's node that the decision
    /// does not permit, each with the reason of decision `id`, and returns
    /// whether the node has no live option left. Imposing a decision twice
    /// removes nothing the second time.
    ///
    /// # Panics
    ///
    /// Panics if the node has no option with the decision's index.
    pub(super) fn impose<C: Cost, Obs: Observer<C>>(
        self,
        graph: &mut WorkingGraph<'_, C, Obs>,
        id: DecisionId,
    ) -> bool {
        let (Decision::Assign { node, option } | Decision::Remove { node, option }) = self;
        let options = graph.domain(node).len();
        assert!(option < options, "{node:?} has no option {option}");
        for other in 0..options {
            if !self.permits(other) {
                graph.remove_option(node, other, Reason::Decision { id });
            }
        }
        graph.domain(node).count() == 0
    }
}
