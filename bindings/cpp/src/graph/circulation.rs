//! Feasible circulations and b-flows, the `campion::graph` part of the bridge for them.
//!
//! Rust gives the solve as a free function with no workspace, so it returns an opaque
//! outcome that owns its arrays. Supplies and bounds are `int64_t` only, as in Rust, and
//! node ids cross as `uint32_t` values. Every outcome is the one Rust computes, so it
//! matches Rust's exactly.

use campion_graph::circulation::{self, CirculationError};

use super::node_ids;

impl From<CirculationError> for ffi::CirculationError {
    fn from(error: CirculationError) -> Self {
        match error {
            CirculationError::SupplyCount { .. } => Self::SupplyCount,
            CirculationError::BoundCount { .. } => Self::BoundCount,
            CirculationError::TooLarge => Self::TooLarge,
            CirculationError::InvalidBounds { .. } => Self::InvalidBounds,
            CirculationError::Overflow => Self::Overflow,
            CirculationError::Unbalanced { .. } => Self::Unbalanced,
        }
    }
}

impl From<circulation::CirculationOutcome> for ffi::CirculationOutcome {
    fn from(outcome: circulation::CirculationOutcome) -> Self {
        use circulation::CirculationOutcome as Found;

        match outcome {
            Found::Feasible { flows } => Self {
                status: ffi::CirculationStatus::Feasible,
                flows,
                barrier: Vec::new(),
            },
            Found::Infeasible { barrier } => Self {
                status: ffi::CirculationStatus::Infeasible,
                flows: Vec::new(),
                barrier: node_ids(&barrier),
            },
        }
    }
}

#[diplomat::bridge]
#[allow(
    clippy::needless_lifetimes,
    reason = "Diplomat requires named lifetimes on borrowed returns"
)]
#[diplomat::abi_rename = "campion_graph_{0}"]
#[diplomat::attr(auto, namespace = "graph")]
pub mod ffi {
    use campion_graph::circulation::{Instance, solve};

    use crate::graph::ffi::Digraph;
    use crate::guarded;

    /// Why `feasible_circulation` returned no outcome. The checks run in this order.
    pub enum CirculationError {
        /// The supply span does not have one supply per node.
        SupplyCount,
        /// The capacity span or the lower bound span does not have one value per edge.
        BoundCount,
        /// The graph has 2^32 - 2 nodes or more, or its edges and nodes together number
        /// more than 2^31 - 1, so the super source, the super sink and an arc per node
        /// do not fit.
        TooLarge,
        /// A lower bound is negative, `INF` or above its capacity.
        InvalidBounds,
        /// With T the magnitudes of the supplies, plus twice the lower bounds, plus the
        /// finite capacities, 4T is not below `INF`.
        Overflow,
        /// The supplies do not sum to zero.
        Unbalanced,
        /// Campion panicked, which is a bug.
        Panic,
    }

    /// What `feasible_circulation` found.
    pub enum CirculationStatus {
        /// A flow that meets every bound and every supply.
        Feasible,
        /// A barrier, a set of nodes that proves that no such flow exists.
        Infeasible,
    }

    /// A feasible flow, or a barrier that proves that none exists.
    #[diplomat::opaque]
    pub struct CirculationOutcome {
        pub(super) status: CirculationStatus,
        pub(super) flows: Vec<i64>,
        pub(super) barrier: Vec<u32>,
    }

    impl CirculationOutcome {
        pub fn status(&self) -> CirculationStatus {
            self.status
        }

        /// Per edge, the flow along it, which lies between its lower bound and its
        /// capacity, or empty for a barrier.
        pub fn flows<'a>(&'a self) -> &'a [i64] {
            &self.flows
        }

        /// The barrier's nodes, in ascending order, or empty for a flow. Their
        /// requirement, the negative of their total supply, exceeds the capacities of
        /// the edges entering them less the lower bounds of the edges leaving them.
        pub fn barrier<'a>(&'a self) -> &'a [u32] {
            &self.barrier
        }
    }

    /// Finds a flow on `graph` that keeps every edge between its lower bound and its
    /// capacity and leaves each node's outflow less its inflow at its supply, or a
    /// barrier, by one maximum flow. `supplies` has one supply per node, positive for
    /// what a node sends and negative for what it demands, and `capacities` and
    /// `lower_bounds` one value per edge, where a capacity of `INF` is infinite. With
    /// every supply zero the flow is a circulation. The graph is copied, because a
    /// Rust circulation instance owns its graph.
    pub fn feasible_circulation(
        graph: &Digraph,
        supplies: &[i64],
        capacities: &[i64],
        lower_bounds: &[i64],
    ) -> Result<Box<CirculationOutcome>, CirculationError> {
        guarded(CirculationError::Panic, || {
            let instance = Instance::new(
                graph.0.clone(),
                supplies.to_vec(),
                lower_bounds.to_vec(),
                capacities.to_vec(),
            )?;
            Ok(Box::new(solve(&instance).into()))
        })
    }
}
