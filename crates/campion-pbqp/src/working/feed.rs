//! The change feed of a working graph, from which the propagation engine
//! learns what changed (D17; state-restoration.md §5.1).
//!
//! Each kernel write that changes domains, edges or edge costs also appends a
//! [`GraphChange`] to the feed. The engine reads the pending changes oldest
//! first and then marks them delivered. Undo writes nothing to the feed. It
//! drops the pending changes it undoes, and when it also undoes changes that
//! were already delivered, it starts a new history: the [`HistoryToken`]
//! changes, which tells the engine that its cached data may describe a graph
//! that no longer exists. Dropping the graph's history also starts a new one.
//! Equal trail lengths never establish continuity.
//!
//! The feed also gives each created edge an [`EdgeGeneration`] that undo never
//! hands out again, so the engine can tell a created edge from an earlier one
//! that undo released at the same index.
//!
//! None of this is graph state: two equal graphs can have different feeds.

use super::{GraphEdge, Side};
use crate::model::NodeId;

/// A change to the domains, edges or edge costs of a working graph, as the
/// change feed delivers it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GraphChange {
    OptionRemoved {
        node: NodeId,
        option: usize,
    },
    EdgeDisconnected {
        edge: GraphEdge,
    },
    EdgeCreated {
        edge: GraphEdge,
    },
    /// Cost moved from `edge` into the unary cost of `option` at its `side`
    /// endpoint, which lowered the edge's costs with that option.
    EdgeProjected {
        edge: GraphEdge,
        side: Side,
        option: usize,
    },
    /// Cost moved from the unary cost of `option` at the `side` endpoint of
    /// `edge` into the edge, which raised the edge's costs with that option.
    EdgeExtended {
        edge: GraphEdge,
        side: Side,
        option: usize,
    },
}

/// Names the history of a working graph since its changes were last
/// delivered. It changes whenever undo takes back a delivered change and
/// whenever the graph drops its history.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct HistoryToken(u64);

/// Tells apart the edges that have held one edge index. Setup edges keep
/// their index for the graph's lifetime and share [`EdgeGeneration::SETUP`];
/// each created edge gets a generation that no other edge of the graph had.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct EdgeGeneration(u64);

impl EdgeGeneration {
    pub(crate) const SETUP: Self = Self(0);
}

/// The change feed, history token and created-edge generations of a working
/// graph.
#[derive(Debug, Clone, Default)]
pub(super) struct ChangeFeed {
    /// The undelivered changes, oldest first.
    pending: Vec<PendingChange>,
    /// The trail length when the changes were last delivered.
    delivered: usize,
    history: u64,
    /// The generation of each created edge, oldest first.
    generations: Vec<EdgeGeneration>,
    /// The latest generation handed out, which undo never takes back.
    latest_generation: u64,
}

/// An undelivered change and the trail position of the write that made it.
#[derive(Debug, Clone, Copy)]
struct PendingChange {
    position: usize,
    change: GraphChange,
}

impl ChangeFeed {
    /// Appends `change`, made by the write recorded at `position` on the
    /// trail.
    pub(super) fn record(&mut self, position: usize, change: GraphChange) {
        self.pending.push(PendingChange { position, change });
    }

    /// Returns the undelivered changes, oldest first.
    pub(super) fn pending(&self) -> impl Iterator<Item = GraphChange> + '_ {
        self.pending.iter().map(|pending| pending.change)
    }

    /// Drops the pending changes, which the trail now holds up to `length`.
    pub(super) fn mark_delivered(&mut self, length: usize) {
        self.pending.clear();
        self.delivered = length;
    }

    /// Forgets the changes that undo to trail length `length` takes back. If
    /// any of them was delivered, starts a new history and drops every pending
    /// change, since the engine is to trust nothing it learned before.
    pub(super) fn undo_to(&mut self, length: usize) {
        if length < self.delivered {
            self.history += 1;
            self.pending.clear();
            self.delivered = length;
        } else {
            let kept = self.pending.partition_point(|pending| pending.position < length);
            self.pending.truncate(kept);
        }
    }

    /// Returns the feed of a fork of the graph, whose trail starts empty: no
    /// pending changes and a history of its own. The fork keeps the
    /// generations, so that each inherited created edge matches the endpoint
    /// records its engine copies, and a later creation never reuses a
    /// generation that a copied record of a released edge still holds.
    pub(super) fn fork(&self) -> Self {
        Self {
            pending: Vec::new(),
            delivered: 0,
            history: 0,
            generations: self.generations.clone(),
            latest_generation: self.latest_generation,
        }
    }

    /// Starts a new history after the graph dropped its trail, which is
    /// empty again. The created edges keep their generations, since they stay.
    ///
    /// # Panics
    ///
    /// Panics if changes are pending, since the engine would never learn
    /// them.
    pub(super) fn drop_history(&mut self) {
        assert!(
            self.pending.is_empty(),
            "history dropped before its changes were delivered"
        );
        self.history += 1;
        self.delivered = 0;
    }

    pub(super) fn history(&self) -> HistoryToken {
        HistoryToken(self.history)
    }

    /// Hands a fresh generation to a newly created edge.
    pub(super) fn add_created_edge(&mut self) {
        self.latest_generation += 1;
        self.generations.push(EdgeGeneration(self.latest_generation));
    }

    /// Forgets the generation of the latest created edge, which undo released.
    pub(super) fn remove_created_edge(&mut self) {
        self.generations.pop();
    }

    /// Returns the generation of the created edge at `index` among the
    /// created edges, oldest first.
    pub(super) fn created_edge_generation(&self, index: usize) -> EdgeGeneration {
        self.generations[index]
    }
}
