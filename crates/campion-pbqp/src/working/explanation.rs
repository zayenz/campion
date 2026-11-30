//! Why an option was removed: the [`Reason`] that a propagator passes to
//! [`WorkingGraph::remove_option`](super::WorkingGraph::remove_option), and
//! the [`Explanation`] that the removal's event carries (D17,
//! state-restoration.md §5.6).
//!
//! An explanation names what a removal rests on, so that a levelled
//! implication log can attach later; nothing here learns. Each removal gets
//! an [`InferenceId`], which orders it after every earlier removal of the
//! graph's history. An explanation's evidence outlives the graph state it was
//! read from: a setup edge index means the same in every graph of the
//! instance, and the record of a created edge is immutable and shared, so a
//! kept explanation reads the same matrix and eliminated domain after undo,
//! after the edge's index is reused, and after the graph is dropped.

use std::borrow::Cow;
use std::sync::Arc;

#[cfg(test)]
use campion_core::Cost;

use super::{CreatedEdge, GraphEdge};
use crate::bitset::Bitset;
use crate::model::NodeId;

/// Why a propagator, search or the heuristic removes an option, as it passes
/// it to [`WorkingGraph::remove_option`](super::WorkingGraph::remove_option).
/// An edge it names is a graph-local index, valid only during the call.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Reason<C> {
    /// The option's unary cost is ∞.
    InfiniteUnary,
    /// Every live option at the other endpoint of `edge` costs ∞ with it.
    InfiniteSupport { edge: GraphEdge },
    /// c₀ plus the option's reparametrised unary cost reached `top`, the
    /// pruning top in force.
    Bound { top: C },
    /// A branching decision removed it. Every option that one decision
    /// removes directly carries its id.
    Decision { id: DecisionId },
    /// An assumption of the search removed it, as a decision does.
    Assumption { id: DecisionId },
    /// Option `witness` of the same node is no worse in every completion
    /// whose cost with the option stays below `top`, the pruning top in
    /// force: dead-end elimination.
    Dominance { witness: usize, top: C },
    /// c₀ plus the LAP clique slot, with the option's node restricted to the
    /// option's column of its clique's assignment, reached `top`, the
    /// pruning top in force: a forced-pair prune of the slot
    /// ([`clique_slot`](crate::search::clique_slot)).
    CliqueBound { top: C },
    /// A strictly improving substitution maps the option to `target`, its
    /// node's option in the test labelling, so no assignment of least cost
    /// within the current domains uses it: improving-substitution pruning
    /// at the root ([`substitution`](crate::search::substitution)).
    Substitution { target: usize },
    /// Another worker of the solve closed the region of the option's
    /// assignment, so no solution with the option costs less than `guard`'s
    /// cutoff: a restriction adopted from a portfolio peer
    /// ([`SearchState::adopt`](crate::search::SearchState::adopt)).
    Shared { guard: Scope<C> },
}

/// Names one decision or assumption that search applied, so that the removals
/// it made directly can be told apart from those of others (D17).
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

/// Orders the removals of one graph's history: each removal gets the next id.
///
/// Ids only increase. Undo never hands an id out again, and a fork continues
/// its parent's numbering, so ids increase along every history of a graph and
/// its forks, though sibling forks can share ids. An id is not a trail
/// position, so changes to the trail's layout leave it valid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct InferenceId(u64);

impl InferenceId {
    /// The id of the first removal of a new graph.
    pub(super) const FIRST: Self = Self(0);

    /// The id of a test's removal, which does not matter.
    #[cfg(test)]
    pub(crate) const ANY: Self = Self(0);

    /// Returns the id that follows this one.
    pub(super) fn next(self) -> Self {
        Self(self.0 + 1)
    }
}

/// What one removal rests on: its antecedents and the guard of its step.
///
/// An event borrows the explanation's evidence from the graph; an observer
/// that keeps the explanation takes owned handles to that evidence. The
/// antecedents of each variant:
///
/// - [`Decision`](Self::Decision) and [`Assumption`](Self::Assumption) rest
///   on the decision itself.
/// - [`InfiniteUnary`](Self::InfiniteUnary) rests on nothing: Δ is finite, so
///   only the instance makes a unary cost ∞.
/// - [`InfiniteSupport`](Self::InfiniteSupport) rests on the removal of every
///   option of the partner at finite cost with the removed option, each of
///   which came earlier. Across a created edge it also rests on every removal
///   before the edge was derived, the edge origin's `derived_at`, since its
///   matrix stores ∞ at every option that was dead then.
/// - [`Bound`](Self::Bound) rests on every earlier removal of the history,
///   every removal before its own [`InferenceId`], because c₀ + c̃ bounds the
///   cost only given the current domains.
/// - [`CliqueBound`](Self::CliqueBound) rests on every earlier removal too,
///   for the same reason.
/// - [`Substitution`](Self::Substitution) rests on every earlier removal too,
///   because the substitution improves only within the current domains, and
///   on its target staying live. It keeps every assignment of least cost
///   within those domains, but it is not a logical consequence either: a
///   later decision that removes the target does not restore the option.
/// - [`Dominance`](Self::Dominance) rests on every earlier removal too, for
///   the same reason, and on its witness staying live. It is not a logical
///   consequence: it keeps an assignment of least cost below `top`, not
///   every one, and a later decision that removes the witness does not
///   restore the option. A nogood or a removal shared between workers must
///   not adopt it as an implied fact, since two workers that pick tied
///   witnesses differently could together remove both options.
/// - [`Shared`](Self::Shared) rests on another worker's search, outside this
///   graph's history. It holds only up to its guard: at pruning tops at or
///   below the guard's cutoff, and under the assumptions that the solve's
///   workers share.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Explanation<'e, C> {
    Decision {
        id: DecisionId,
    },
    Assumption {
        id: DecisionId,
    },
    InfiniteUnary,
    InfiniteSupport(Support<'e, C>),
    /// `top` is the pruning top in force, in the normalised scale.
    Bound {
        top: C,
    },
    /// `witness` is the option of the same node that replaces the removed
    /// one, and `top` the pruning top in force, in the normalised scale.
    Dominance {
        witness: usize,
        top: C,
    },
    /// `top` is the pruning top in force, in the normalised scale.
    CliqueBound {
        top: C,
    },
    /// `target` is the option of the same node that the substitution maps
    /// the removed one to.
    Substitution {
        target: usize,
    },
    /// `guard` is the guard of the closure that another worker shared, in
    /// this graph's normalised, possibly scaled, scale.
    Shared {
        guard: Scope<C>,
    },
}

#[cfg(test)]
impl<C: Cost> Explanation<'_, C> {
    /// Returns the guard of this step alone.
    pub(crate) fn scope(&self) -> Scope<C> {
        match self {
            Explanation::Bound { top } | Explanation::Dominance { top, .. } | Explanation::CliqueBound { top } => {
                Scope {
                    cutoff: *top,
                    is_assumed: false,
                }
            }
            Explanation::Assumption { .. } => Scope {
                cutoff: C::INFINITY,
                is_assumed: true,
            },
            Explanation::Shared { guard } => *guard,
            Explanation::Decision { .. }
            | Explanation::InfiniteUnary
            | Explanation::InfiniteSupport(_)
            | Explanation::Substitution { .. } => Scope {
                cutoff: C::INFINITY,
                is_assumed: false,
            },
        }
    }
}

#[cfg(test)]
impl<C: Clone + 'static> Explanation<'_, C> {
    /// Returns the explanation with its evidence owned: a handle to a created
    /// edge's record and a copy of the ∞ row or column.
    pub(crate) fn into_owned(self) -> Explanation<'static, C> {
        match self {
            Explanation::Decision { id } => Explanation::Decision { id },
            Explanation::Assumption { id } => Explanation::Assumption { id },
            Explanation::InfiniteUnary => Explanation::InfiniteUnary,
            Explanation::InfiniteSupport(support) => Explanation::InfiniteSupport(support.into_owned()),
            Explanation::Bound { top } => Explanation::Bound { top },
            Explanation::Dominance { witness, top } => Explanation::Dominance { witness, top },
            Explanation::CliqueBound { top } => Explanation::CliqueBound { top },
            Explanation::Substitution { target } => Explanation::Substitution { target },
            Explanation::Shared { guard } => Explanation::Shared { guard },
        }
    }
}

/// The guard of one step: it holds only at pruning tops at or below
/// `cutoff`, in the normalised scale, and, if `is_assumed`, only under the
/// search's assumptions. A step derived under top t holds at every top ≤ t
/// (D12).
///
/// A removal's full guard joins the guards of its own step and of the steps
/// of all its antecedents, transitively: the lowest cutoff, and assumed if
/// any step is. A future full-path nogood carries that guard.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Scope<C> {
    pub(crate) cutoff: C,
    pub(crate) is_assumed: bool,
}

/// Why an option has no support across an edge: the partner's options at
/// finite cost with it are all removed.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Support<'e, C> {
    /// The other endpoint of the edge.
    pub(crate) partner: NodeId,
    pub(crate) edge: EdgeEvidence<'e, C>,
    /// The options of the partner that cost ∞ with the removed option: the
    /// edge's ∞ row or column read from the removed option's side.
    pub(crate) infinite: Cow<'e, Bitset>,
}

#[cfg(test)]
impl<C> Support<'_, C> {
    /// Returns the antecedents: the options of the partner at finite cost
    /// with the removed option, each removed earlier.
    pub(crate) fn antecedents(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.infinite.len()).filter(|&option| !self.infinite.contains(option))
    }

    /// Returns, for a created edge, the id of the first removal after its
    /// derivation. Its matrix stores ∞ for every option that was dead then,
    /// so the support also rests on every removal before that id.
    pub(crate) fn derived_at(&self) -> Option<InferenceId> {
        match &self.edge {
            EdgeEvidence::Setup(_) => None,
            EdgeEvidence::Created(edge) => Some(edge.origin().derived_at),
        }
    }
}

#[cfg(test)]
impl<C: Clone + 'static> Support<'_, C> {
    fn into_owned(self) -> Support<'static, C> {
        Support {
            partner: self.partner,
            edge: self.edge.into_owned(),
            infinite: Cow::Owned(self.infinite.into_owned()),
        }
    }
}

/// The edge that a support runs across, in a form that outlives the graph's
/// state.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum EdgeEvidence<'e, C> {
    /// An edge built at setup. Setup indices are never reused and mean the
    /// same in every graph of the instance, forks included.
    Setup(GraphEdge),
    /// An edge that a reduction created, whose index undo can hand to another
    /// edge, so the evidence holds its immutable record.
    Created(Cow<'e, Arc<CreatedEdge<C>>>),
}

#[cfg(test)]
impl<C: Clone + 'static> EdgeEvidence<'_, C> {
    fn into_owned(self) -> EdgeEvidence<'static, C> {
        match self {
            EdgeEvidence::Setup(edge) => EdgeEvidence::Setup(edge),
            EdgeEvidence::Created(edge) => EdgeEvidence::Created(Cow::Owned(edge.into_owned())),
        }
    }
}
