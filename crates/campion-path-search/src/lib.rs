//! Shortest paths on the graphs of `campion-graph`.
//!
//! [`dijkstra::shortest_paths`] finds the shortest paths from a source to every node of a
//! [`Digraph`](campion_graph::Digraph) or a [`Graph`](campion_graph::Graph) whose weights
//! are not negative, and the instance checks the result without trusting the search:
//!
//! ```
//! use campion_graph::{Digraph, NodeId};
//! use campion_path_search::dijkstra::{Instance, shortest_paths};
//!
//! let graph = Digraph::from_edges(3, &[0, 1], &[1, 2])?;
//! let weights = [2, 3];
//! let instance = Instance::directed(&graph, &weights, NodeId::new(0))?;
//!
//! let paths = shortest_paths(&instance);
//! assert_eq!(paths.distances, [0, 2, 5]);
//! assert_eq!(instance.check_shortest_paths(&paths.distances, &paths.parents), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! - [`dijkstra`] holds the algorithm, its reusable workspace and its checker.
//! - [`brute_force`] holds the oracle that tests compare the algorithm with.
//!
//! An infinite weight makes its edge absent, and a node the source cannot reach has an
//! infinite distance. The `runner` feature adds the `campion-runner` adapters, which read
//! DIMACS `p sp` files through `campion-graph`.

pub mod brute_force;
pub mod dijkstra;
#[cfg(feature = "runner")]
pub mod runner;
