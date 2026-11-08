//! Campion's algorithm families, each behind a Cargo feature of the same name.
//!
//! `pbqp` and `graph` are default features. `path-search` is off by default until its
//! algorithms have recorded results.

/// Partitioned Boolean Quadratic Programming, from `campion-pbqp`.
///
/// ```
/// use campion::pbqp::Instance;
///
/// let mut builder = Instance::<i64>::builder();
/// builder.add_node(vec![1, 2])?;
/// let instance = builder.build()?;
///
/// assert_eq!(instance.offset(), 0);
/// # Ok::<(), campion::pbqp::BuildError>(())
/// ```
#[cfg(feature = "pbqp")]
pub use campion_pbqp as pbqp;

/// Graph data structures and graph algorithms, from `campion-graph`.
///
/// ```
/// use campion::graph::Graph;
/// use campion::graph::spanning::minimum_spanning_forest;
///
/// let path = Graph::from_edges(3, &[0, 1], &[1, 2])?;
/// let forest = minimum_spanning_forest(&path, &[2, -1])?;
///
/// assert_eq!(forest.weight, 1);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[cfg(feature = "graph")]
pub use campion_graph as graph;

/// Shortest and longest paths on `campion-graph` graphs, from `campion-path-search`.
///
/// ```
/// use campion::graph::{Digraph, NodeId};
/// use campion::path_search::dijkstra::shortest_paths;
/// use campion::path_search::single_source::Instance;
///
/// let graph = Digraph::from_edges(3, &[0, 1], &[1, 2])?;
/// let weights = [2, 3];
/// let instance = Instance::directed(&graph, &weights, NodeId::new(0))?;
///
/// assert_eq!(shortest_paths(&instance)?.distances, [0, 2, 5]);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[cfg(feature = "path-search")]
pub use campion_path_search as path_search;
