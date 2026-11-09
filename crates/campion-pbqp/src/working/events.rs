//! The typed events that the EPT kernel of a [`WorkingGraph`](super::WorkingGraph)
//! emits, and the observer that receives them (D19).
//!
//! The observer is a type parameter of the working graph, so calls to it are
//! statically dispatched. The default, [`NoObserver`], is zero-sized and does
//! nothing, so an unobserved solve pays nothing for events. An event borrows
//! the data it does not copy cheaply, such as a domain, from the graph; an
//! observer that keeps it copies that data.

use std::sync::Arc;

use super::{CreatedEdge, Elimination, GraphEdge, Side};
use crate::bitset::Bitset;
use crate::model::{Matrix, NodeId};

/// Identifies the worker whose working graph emitted an event (D12).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct WorkerId(pub(crate) usize);

/// Receives every event of a working graph's kernel.
pub(crate) trait Observer<C> {
    fn observe(&mut self, event: Event<'_, C>);
}

/// The observer of an unobserved working graph, which ignores every event.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct NoObserver;

impl<C> Observer<C> for NoObserver {
    #[inline]
    fn observe(&mut self, _event: Event<'_, C>) {}
}

/// One write of the kernel, tagged with the worker that made it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Event<'e, C> {
    pub(crate) worker: WorkerId,
    /// Whether the write recomputes a state that search reached before, as
    /// replaying a path does, so that statistics and proofs do not count it
    /// as new exploration (state-restoration.md §5.4).
    pub(crate) is_recomputation: bool,
    pub(crate) kind: EventKind<'e, C>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum EventKind<'e, C> {
    CostMoved(CostMove<C>),
    /// `option` left the live options of `node`. `constant` is c₀ and `unary`
    /// the reparametrised unary cost of the option when it was removed, which
    /// together with a [`Reason::Bound`] justify a prune by cost.
    OptionRemoved {
        node: NodeId,
        option: usize,
        reason: Reason<C>,
        constant: C,
        unary: C,
    },
    EdgeDisconnected {
        edge: GraphEdge,
    },
    /// A reduction created `edge`, which is live and has no cost moved.
    EdgeCreated {
        edge: GraphEdge,
    },
    /// A reduction or an RN step eliminated a node. `domain` is its live
    /// options then, from which backpropagation chooses, and the elimination
    /// names the rule, the node, the disconnected edges and neighbours that
    /// the choice reads, and the edges it produced. `produced` gives those edges' endpoints and
    /// normalised matrices, which name the neighbours that the produced
    /// edges join, such as the other neighbours of a node that RM merged.
    NodeEliminated {
        elimination: &'e Elimination,
        domain: &'e Bitset,
        produced: ProducedEdges<'e, C>,
    },
}

/// The edges that one elimination created, oldest first, borrowed from the
/// graph's arena.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ProducedEdges<'e, C>(pub(super) &'e [Arc<CreatedEdge<C>>]);

impl<'e, C> ProducedEdges<'e, C> {
    pub(crate) fn iter(self) -> impl Iterator<Item = ProducedEdge<'e, C>> {
        self.0.iter().map(|edge| ProducedEdge {
            first: edge.first,
            second: edge.second,
            matrix: &edge.matrix.matrix,
        })
    }
}

/// An edge that an elimination created: its endpoints, the lower first, and
/// its normalised matrix, whose rows are options of `first`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ProducedEdge<'e, C> {
    pub(crate) first: NodeId,
    pub(crate) second: NodeId,
    pub(crate) matrix: &'e Matrix<C>,
}

/// An equivalence-preserving move of a finite, non-negative `amount` of cost.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum CostMove<C> {
    /// Moved `amount` from `edge` into the unary cost of `option` at its
    /// `side` endpoint, raising that endpoint's Δ entry by `amount`.
    EdgeProjected {
        edge: GraphEdge,
        side: Side,
        option: usize,
        amount: C,
    },
    /// Moved `amount` from the unary cost of `option` at the `side` endpoint
    /// of `edge` into the edge, lowering that endpoint's Δ entry by `amount`.
    EdgeExtended {
        edge: GraphEdge,
        side: Side,
        option: usize,
        amount: C,
    },
    /// Moved `amount` from every unary cost of `node` into c₀.
    UnaryProjected { node: NodeId, amount: C },
}

/// Why an option was removed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Reason<C> {
    /// The option's unary cost is ∞.
    InfiniteUnary,
    /// Every live option at the other endpoint of `edge` costs ∞ with it.
    InfiniteSupport { edge: GraphEdge },
    /// c₀ plus the option's reparametrised unary cost reached `top`, the
    /// upper bound in force.
    Bound { top: C },
    /// A branching decision or an assumption removed it. Every option that
    /// one decision removes directly carries its id.
    Decision { id: DecisionId },
}

/// Names one decision that search applied, so that the removals it made
/// directly can be told apart from those of other decisions (D17).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct DecisionId(u64);

impl DecisionId {
    pub(crate) fn new(id: u64) -> Self {
        Self(id)
    }
}

#[cfg(test)]
impl<C> Reason<C> {
    /// The reason of a removal by a test's decision, whose id does not
    /// matter.
    pub(crate) const ANY_DECISION: Self = Self::Decision { id: DecisionId(0) };
}

/// Keeps every event it receives, with the borrowed data copied.
#[cfg(test)]
#[derive(Debug, Default)]
pub(crate) struct Recorder<C: 'static>(pub(crate) Vec<Recorded<C>>);

/// An event that a [`Recorder`] kept.
#[cfg(test)]
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Recorded<C: 'static> {
    /// An event that borrows nothing, as it was emitted.
    Kernel(Event<'static, C>),
    /// A [`EventKind::NodeEliminated`] event with its domain and produced
    /// edges copied, each as its endpoints and matrix.
    NodeEliminated {
        worker: WorkerId,
        is_recomputation: bool,
        elimination: Elimination,
        domain: Bitset,
        produced: Vec<(NodeId, NodeId, Matrix<C>)>,
    },
}

#[cfg(test)]
impl<C: Clone + 'static> Observer<C> for Recorder<C> {
    fn observe(&mut self, event: Event<'_, C>) {
        let Event {
            worker,
            is_recomputation,
            ..
        } = event;
        let kernel = |kind| {
            Recorded::Kernel(Event {
                worker,
                is_recomputation,
                kind,
            })
        };
        self.0.push(match event.kind {
            EventKind::CostMoved(cost_move) => kernel(EventKind::CostMoved(cost_move)),
            EventKind::OptionRemoved {
                node,
                option,
                reason,
                constant,
                unary,
            } => kernel(EventKind::OptionRemoved {
                node,
                option,
                reason,
                constant,
                unary,
            }),
            EventKind::EdgeDisconnected { edge } => kernel(EventKind::EdgeDisconnected { edge }),
            EventKind::EdgeCreated { edge } => kernel(EventKind::EdgeCreated { edge }),
            EventKind::NodeEliminated {
                elimination,
                domain,
                produced,
            } => Recorded::NodeEliminated {
                worker,
                is_recomputation,
                elimination: elimination.clone(),
                domain: domain.clone(),
                produced: produced
                    .iter()
                    .map(|edge| (edge.first, edge.second, edge.matrix.clone()))
                    .collect(),
            },
        });
    }
}
