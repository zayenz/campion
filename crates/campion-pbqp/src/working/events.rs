//! The typed events that the EPT kernel of a [`WorkingGraph`](super::WorkingGraph)
//! emits, and the observer that receives them.
//!
//! The observer is a type parameter of the working graph, so calls to it are
//! statically dispatched. The default, [`NoObserver`], is zero-sized, does
//! nothing and is not [active](Observer::is_active), so an unobserved solve
//! pays nothing for events or their explanations. An event borrows the data
//! it does not copy cheaply, such as a domain or a removal's evidence, from
//! the graph; an observer that keeps it copies that data, or takes an owned
//! handle to it.

use std::sync::Arc;

use super::{CreatedEdge, Elimination, Explanation, GraphEdge, InferenceId, Side};
use crate::bitset::Bitset;
#[cfg(any(test, feature = "proof"))]
use crate::model::Matrix;
use crate::model::NodeId;
use crate::search::clique_slot::SlotEvidence;

/// Identifies the worker whose working graph emitted an event.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct WorkerId(pub(crate) usize);

/// Receives every event of a working graph's kernel.
pub(crate) trait Observer<C> {
    fn observe(&mut self, event: Event<'_, C>);

    /// Returns whether the observer reads events. The kernel builds an
    /// event's explanation only for an active observer.
    fn is_active(&self) -> bool {
        true
    }
}

/// The observer of an unobserved working graph, which ignores every event.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct NoObserver;

impl<C> Observer<C> for NoObserver {
    #[inline]
    fn observe(&mut self, _event: Event<'_, C>) {}

    #[inline]
    fn is_active(&self) -> bool {
        false
    }
}

/// One write of the kernel, tagged with the worker that made it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Event<'e, C> {
    pub(crate) worker: WorkerId,
    /// Whether the write recomputes a state that search reached before, as
    /// replaying a path does, so that statistics and proofs do not count it
    /// as new exploration.
    pub(crate) is_recomputation: bool,
    pub(crate) kind: EventKind<'e, C>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum EventKind<'e, C> {
    CostMoved(CostMove<C>),
    /// `option` left the live options of `node` as the removal `inference`,
    /// for the reason that `explanation` gives. `constant` is c₀ and `unary`
    /// the reparametrised unary cost of the option when it was removed, which
    /// together with an [`Explanation::Bound`] justify a prune by cost.
    OptionRemoved {
        node: NodeId,
        option: usize,
        inference: InferenceId,
        explanation: Explanation<'e, C>,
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
    /// Not a write: the graph dropped its undo history, at c₀ = `constant`.
    /// Every earlier event is the baseline that later moves, and the moves
    /// that the move journal lists from now on, build on.
    HistoryDropped {
        constant: C,
    },
    /// Not a write: what an evaluation of the LAP clique slot, or a removal
    /// that its forced-pair costs are about to make, rests on, for an active
    /// observer such as a proof log.
    CliqueSlot(SlotEvidence<'e, C>),
}

/// The edges that one elimination created, oldest first, borrowed from the
/// graph's arena.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ProducedEdges<'e, C>(pub(super) &'e [Arc<CreatedEdge<C>>]);

#[cfg(any(test, feature = "proof"))]
impl<'e, C> ProducedEdges<'e, C> {
    pub(crate) fn iter(self) -> impl Iterator<Item = ProducedEdge<'e, C>> {
        self.0.iter().map(|edge| {
            let (first, second) = edge.endpoints();
            ProducedEdge {
                first,
                second,
                matrix: edge.matrix(),
            }
        })
    }
}

/// An edge that an elimination created: its endpoints, the lower first, and
/// its normalised matrix, whose rows are options of `first`.
#[cfg(any(test, feature = "proof"))]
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

/// Keeps every event it receives, with the borrowed data copied.
#[cfg(test)]
#[derive(Debug, Default)]
pub(crate) struct Recorder<C: 'static>(pub(crate) Vec<Recorded<C>>);

/// An event that a [`Recorder`] kept.
#[cfg(test)]
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Recorded<C: 'static> {
    /// An event that borrows nothing, or only a removal's explanation, which
    /// it owns.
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
                inference,
                explanation,
                constant,
                unary,
            } => kernel(EventKind::OptionRemoved {
                node,
                option,
                inference,
                explanation: explanation.into_owned(),
                constant,
                unary,
            }),
            EventKind::EdgeDisconnected { edge } => kernel(EventKind::EdgeDisconnected { edge }),
            EventKind::EdgeCreated { edge } => kernel(EventKind::EdgeCreated { edge }),
            EventKind::HistoryDropped { constant } => kernel(EventKind::HistoryDropped { constant }),
            // The evidence borrows the slot, and no test reads it back.
            EventKind::CliqueSlot(_) => return,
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
