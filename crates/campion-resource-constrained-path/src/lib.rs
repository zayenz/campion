//! Elementary resource-constrained shortest paths on the directed graphs of
//! `campion-graph`.
//!
//! An [`Instance`] asks for the cheapest path from a source to a sink that visits each
//! node at most once and keeps its consumption of each resource within that resource's
//! budget. Costs are signed, as reduced costs in a column-generation pricing problem
//! are, and the instance takes new costs without being rebuilt.
//!
//! - [`Instance`] holds the graph, the source, the sink, the resources and the costs,
//!   states the range rule, and checks a path through
//!   [`SolutionChecker`](campion_core::SolutionChecker).
//! - [`labelling`] solves by forward labelling with dominance between paths that end at
//!   the same node.
//! - [`bidirectional`] solves by labelling from both ends and joining the labels where
//!   they meet. Its workspace can screen comparisons with resource buckets.
//! - [`brute_force`] holds the oracle that tests compare the solvers with.
//!
//! Both solvers have a workspace that reuses its storage between solves and reports the
//! [`LabelCounts`] of its last solve.
//!
//! This example solves, reprices and solves again, and checks each path:
//!
//! ```
//! use campion_core::{Limits, SolutionChecker};
//! use campion_graph::{Digraph, EdgeId, NodeId};
//! use campion_resource_constrained_path::{Instance, labelling};
//!
//! // Three ways from node 0 to node 3: the direct edge 0, edges 1 and 2 through node 1,
//! // and edges 3 and 4 through node 2.
//! let graph = Digraph::from_edges(4, &[0, 0, 1, 0, 2], &[3, 1, 3, 2, 3])?;
//! // One resource with a budget of 5. The way through node 1 consumes 6.
//! let consumption = vec![1, 3, 3, 2, 2];
//! let costs = vec![10, 1, 1, 3, 3];
//! let mut instance = Instance::new(graph, NodeId::new(0), NodeId::new(3), consumption, vec![5], costs)?;
//!
//! // The way through node 1 is cheaper but over budget.
//! let mut workspace = labelling::LabellingWorkspace::default();
//! let report = workspace.solve(&instance, Limits::default());
//! let solution = report.outcome.solution().unwrap();
//! assert_eq!(solution.assignment(), &[EdgeId::new(3), EdgeId::new(4)]);
//! assert_eq!(solution.cost(), 6);
//! assert_eq!(instance.check(solution), Ok(()));
//!
//! // New costs make the direct edge the cheapest, at -3 against -2 through node 2.
//! instance.set_costs(&[-3, 1, 1, 3, -5])?;
//! let report = workspace.solve(&instance, Limits::default());
//! let solution = report.outcome.solution().unwrap();
//! assert_eq!(solution.assignment(), &[EdgeId::new(0)]);
//! assert_eq!(solution.cost(), -3);
//! assert_eq!(instance.check(solution), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # Numbers
//!
//! Costs are `i64`, and the [range rule](Instance#range) keeps the cost of every
//! elementary path and of each of its prefixes exact. Consumptions and budgets are
//! `u64`, so no consumption is negative and a consumption of zero is allowed. Every sum
//! is checked: none saturates or clamps, and a resource sum that overflows exceeds its
//! budget. A graph has at most [`MAX_NODES`] nodes.
//!
//! # Outcomes
//!
//! A solver takes [`Limits`](campion_core::Limits) and returns a [`PathReport`]. A solve
//! that completes returns an optimal path or proves the instance infeasible. A solve
//! that a limit stopped returns the cheapest path it found, if any, as
//! [`Feasible`](campion_core::Outcome::Feasible), or
//! [`Unknown`](campion_core::Outcome::Unknown), with no bound in either case.

pub mod bidirectional;
pub mod brute_force;
mod instance;
pub mod labelling;
mod search;

pub use instance::{CostError, Instance, InstanceError, MAX_NODES, PathReport, Violation};
pub use search::LabelCounts;
