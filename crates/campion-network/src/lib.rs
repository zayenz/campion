//! Network analysis on the graphs of `campion-graph`.
//!
//! [`diameter::solve`] finds the exact diameter of a graph, the largest distance between
//! two nodes, by iFUB, with a witness pair and a certificate that [`diameter::check`]
//! confirms. Like the measures of `campion-graph`, it takes the simple graph underneath
//! a [`Graph`](campion_graph::Graph), so self-loops and parallel edges change nothing:
//!
//! ```
//! use campion_graph::{Graph, SimpleGraph};
//! use campion_network::diameter;
//!
//! // A cycle of six nodes, with a parallel edge and a self-loop that change nothing.
//! let graph = Graph::from_edges(6, &[0, 1, 2, 3, 4, 5, 0, 3], &[1, 2, 3, 4, 5, 0, 1, 3])?;
//! let simple = SimpleGraph::new(&graph);
//!
//! let found = diameter::solve(&simple)?;
//! assert_eq!(found.length, 3);
//! assert_eq!(diameter::check(&simple, &found), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! [`pagerank::solve`] finds PageRank and personalised PageRank scores by power
//! iteration, with a residual that [`pagerank::check`] recomputes. It counts every link,
//! self-loops and parallel edges included, as NetworkX's `pagerank` does on a multigraph.
//!
//! [`eigenvector::solve`] finds the eigenvector centrality of a connected graph by power
//! iteration on A + I, which converges on bipartite graphs too, with its residual
//! ‖Ax − λx‖₂. Its adjacency matrix counts links as PageRank does.
//!
//! [`katz::solve`] finds the unnormalised Katz centrality x = αAᵀx + β1 by fixed-point
//! iteration, with an affine residual that [`katz::check`] recomputes, and an error bound
//! when α times the largest in-degree is below one. It counts links as PageRank does.
//!
//! [`hits::solve`] finds HITS hubs and authorities by power iteration on AᵀA, each
//! normalised to sum 1, with the residuals of both eigen-equations that [`hits::check`]
//! recomputes, and refuses a graph on which they are not unique. It counts links as
//! PageRank does.
//!
//! - [`diameter`] holds iFUB, its reusable workspace and the checker.
//! - [`pagerank`] holds power iteration, its reusable workspace and the checker.
//! - [`eigenvector`] holds power iteration on A + I and its reusable workspace.
//! - [`katz`] holds fixed-point iteration, its reusable workspace and the checker.
//! - [`hits`] holds power iteration on AᵀA, its reusable workspace and the checker.
//! - [`brute_force`] holds the oracles that tests compare the measures with.
//!
//! The `runner` feature adds the `campion-runner` adapters, which read the graph layouts
//! of `campion-graph`.

pub mod brute_force;
pub mod diameter;
pub mod eigenvector;
pub mod hits;
pub mod katz;
pub mod pagerank;
#[cfg(feature = "runner")]
pub mod runner;
