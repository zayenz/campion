//! Minimum-cost flow on the directed graphs of `campion-graph`.
//!
//! [`network`] holds the problem: a [`Network`] of supplies, and of lower bounds,
//! capacities and costs per edge, built by [`Network::new`], its range contract, and
//! the checks that confirm each outcome from its certificate without trusting a
//! solver. An optimal flow comes with node potentials, an infeasible network with a
//! cut, and an unbounded one with a feasible flow and a negative cycle of infinite
//! edges.
//!
//! - [`network`] holds the network, its range rule, the certificates and the checks, and
//!   [`NetworkView`], the same problem over borrowed data.
//! - [`FlowCost`] is the checked arithmetic of costs, on `i64` and `f64`.
//! - [`ssp`] solves by successive shortest paths, with a workspace that repeats a solve
//!   without allocating, starts warm from earlier potentials, and re-solves a changed
//!   [`NetworkView`] from its previous flow.
//! - [`network_simplex`] solves by the primal network simplex method with Block Search
//!   pivoting, on `i64` costs.
//! - [`bipartite`] builds transportation, b-matching and semi-assignment problems as
//!   networks, solves them with [`ssp`], and reads the flow back in their own terms.
//! - [`chinese_postman`] finds a shortest closed walk over every edge of a graph or
//!   digraph, by [`ssp`] on a digraph and by shortest paths and a matching on a graph.
//! - [`brute_force`] holds the oracle that tests compare the solvers with.
//!
//! The default `formats` feature converts a network to and from the DIMACS `p min`
//! files that [`campion_graph::formats::min`] reads and writes. The `generators` feature
//! adds seeded network generators, and the `runner` feature the `campion-runner`
//! adapters.

pub mod bipartite;
pub mod brute_force;
pub mod chinese_postman;
mod cost;
#[cfg(feature = "generators")]
pub mod generators;
pub mod network;
pub mod network_simplex;
#[cfg(feature = "runner")]
pub mod runner;
pub mod ssp;

pub use cost::FlowCost;
pub use network::{
    Arc, FlowOutcome, INFINITE_CAPACITY, InfeasibleCut, Network, NetworkError, NetworkView, OptimalFlow,
    UnboundedCycle, Violation,
};
