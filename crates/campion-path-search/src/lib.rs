//! Shortest paths on the graphs of `campion-graph`.
//!
//! [`single_source`] holds the single-source shortest path problem: an [`Instance`] of a
//! [`Digraph`](campion_graph::Digraph) or a [`Graph`](campion_graph::Graph), a weight per
//! edge and a source, with the checks that confirm a result without trusting the search.
//! [`dijkstra::shortest_paths`] solves it when no weight is negative, and
//! [`bellman_ford::shortest_paths`] solves it with negative weights too, or finds a cycle
//! of negative total weight that the source reaches:
//!
//! ```
//! use campion_graph::{Digraph, NodeId};
//! use campion_path_search::single_source::Instance;
//! use campion_path_search::{bellman_ford, dijkstra};
//!
//! let graph = Digraph::from_edges(3, &[0, 1], &[1, 2])?;
//! let instance = Instance::directed(&graph, &[2, 3], NodeId::new(0))?;
//!
//! let paths = dijkstra::shortest_paths(&instance)?;
//! assert_eq!(paths.distances, [0, 2, 5]);
//! assert_eq!(instance.check_shortest_paths(&paths.distances, &paths.parents), Ok(()));
//! assert_eq!(bellman_ford::shortest_paths(&instance)?, bellman_ford::ShortestPathsOutcome::Optimal(paths));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! - [`single_source`] holds the instance, the result, the range rule and the checks.
//! - [`dijkstra`] holds Dijkstra's algorithm and its reusable workspace.
//! - [`bellman_ford`] holds the Bellman-Ford algorithm.
//! - [`brute_force`] holds the oracle that tests compare the algorithms with.
//!
//! An infinite weight makes its edge absent, and a node the source cannot reach has an
//! infinite distance. The `runner` feature adds the `campion-runner` adapters, which read
//! DIMACS `p sp` files through `campion-graph`.
//!
//! [`Instance`]: single_source::Instance

pub mod bellman_ford;
pub mod brute_force;
pub mod dijkstra;
#[cfg(feature = "runner")]
pub mod runner;
pub mod single_source;
