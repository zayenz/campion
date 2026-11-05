//! Graph data structures for Campion.
//!
//! [`Graph`] is an undirected multigraph and [`Digraph`] a directed one. Both
//! are immutable and carry no payload: weights and other per-edge data live in
//! the caller's slices, indexed by [`EdgeId`]. Parallel edges and self-loops are
//! kept, each with its own id.
//!
//! Nodes and edges have dense ids, and edge ids follow input order. Each edge
//! `e` has two arcs, one per direction: `2e` runs from `ends(e)[0]` to
//! `ends(e)[1]`, and `2e + 1` runs the other way. So `a ^ 1` is the reverse of
//! arc `a` and `a >> 1` is its edge, which [`ArcId::rev`] and [`ArcId::edge`]
//! compute. Arc ids are not storage positions, so sorting a node's arcs changes
//! no id.
//!
//! Build a graph from endpoint arrays, or edge by edge with [`GraphBuilder`]:
//!
//! ```
//! use campion_graph::{ArcId, EdgeId, Graph, NodeId};
//!
//! let graph = Graph::from_edges(3, &[2, 0], &[0, 1])?;
//!
//! assert_eq!(graph.ends(EdgeId::new(0)), [NodeId::new(2), NodeId::new(0)]);
//! assert_eq!(graph.neighbours(NodeId::new(0)), [NodeId::new(1), NodeId::new(2)]);
//! assert_eq!(graph.arcs(NodeId::new(0)), [ArcId::new(2), ArcId::new(1)]);
//! # Ok::<(), campion_graph::GraphError>(())
//! ```

mod builder;
mod digraph;
mod graph;
mod ids;
mod layout;

pub use builder::{GraphBuilder, GraphError};
pub use digraph::Digraph;
pub use graph::Graph;
pub use ids::{ArcId, EdgeId, NodeId};
