//! The typed events that the EPT kernel of a [`WorkingGraph`](super::WorkingGraph)
//! emits, and the observer that receives them (D19).
//!
//! The observer is a type parameter of the working graph, so calls to it are
//! statically dispatched. The default, [`NoObserver`], is zero-sized and does
//! nothing, so an unobserved solve pays nothing for events.

use super::{GraphEdge, Side};
use crate::model::NodeId;

/// Identifies the worker whose working graph emitted an event (D12).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct WorkerId(pub(crate) usize);

/// Receives every event of a working graph's kernel.
pub(crate) trait Observer<C> {
    fn observe(&mut self, event: Event<C>);
}

/// The observer of an unobserved working graph, which ignores every event.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct NoObserver;

impl<C> Observer<C> for NoObserver {
    #[inline]
    fn observe(&mut self, _event: Event<C>) {}
}

/// One write of the kernel, tagged with the worker that made it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Event<C> {
    pub(crate) worker: WorkerId,
    pub(crate) kind: EventKind<C>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum EventKind<C> {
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
    /// A branching decision or an assumption removed it.
    Decision,
}
