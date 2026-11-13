//! The whitespace edge list of SNAP and KONECT:
//!
//! ```
//! use campion_graph::formats::edge_list;
//! use campion_graph::{EdgeId, NodeId};
//!
//! let file = b"# A path whose ids are sparse.
//! 30\t7
//! 7\t1000 1 1351234
//! ";
//! let read = edge_list::read(file)?;
//! assert_eq!(read.file_ids, [7, 30, 1000]);
//! assert_eq!(read.graph.ends(EdgeId::new(0)), [NodeId::new(1), NodeId::new(0)]);
//!
//! let mut written = Vec::new();
//! edge_list::write(&read.graph, &mut written)?;
//! assert_eq!(written, b"1 0\n0 2\n");
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! Each line holds one edge as two node ids, separated by spaces or tabs. Ids
//! are integers from 0 to `i64::MAX` and need not be dense. Any further columns,
//! such as KONECT's weights and timestamps, are ignored. The `i`-th edge line
//! becomes edge `i`, with its ends in the file's order. Parallel edges and
//! self-loops are kept, so a file that lists each edge from both ends, as many
//! SNAP files do, reads to a graph with each edge twice.
//!
//! Lines that start with `#` or `%` are comments, and they and blank lines may
//! come anywhere. A comment cannot follow data on a line.
//!
//! # Ids
//!
//! [`read`] numbers the ids that the file mentions densely, in ascending order,
//! so the smallest id is node 0, and returns each node's id in
//! [`IdentifiedGraph::file_ids`]. A node exists only through its edges, so an edge
//! list cannot carry an isolated node.
//!
//! # Writing
//!
//! [`write()`] puts one line per edge, in edge order, with each node's index as
//! its id. Reading the output returns an equal graph whose ids are its indices,
//! provided every node has an edge: isolated nodes are lost.

use std::io;

use gecode_iris::{Params, iris};

use super::{ReadError, ReadErrorKind, column, layout_error};
use crate::{Graph, GraphError};

/// The name Iris gives the input in its messages.
const ORIGIN: &str = "edge-list";

/// A graph whose nodes had other ids in its file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdentifiedGraph {
    pub graph: Graph,
    /// The file's id for each node, indexed by [`NodeId`](crate::NodeId). They
    /// ascend.
    pub file_ids: Vec<u64>,
}

/// Reads a graph, as the [module documentation](self) describes.
///
/// `input` holds the file's bytes, already decompressed. Mistakes are
/// [`Layout`](ReadErrorKind::Layout) errors at the line that holds them.
pub fn read(input: &[u8]) -> Result<IdentifiedGraph, ReadError> {
    let spec = iris!(file = "formats/edge_list.iris");
    let data = spec.read(input, ORIGIN, &Params::new()).map_err(layout_error)?;

    let sources = column(&data, "source");
    let targets = column(&data, "target");
    let file_ids = distinct_ids(sources, targets);
    let node_of = |id: &i64| file_ids.binary_search(&(*id as u64)).expect("the id is in the file") as u32;
    let node_count = u32::try_from(file_ids.len()).map_err(|_| build_error(GraphError::TooManyNodes))?;
    let sources: Vec<u32> = sources.iter().map(node_of).collect();
    let targets: Vec<u32> = targets.iter().map(node_of).collect();
    let graph = Graph::from_edges(node_count, &sources, &targets).map_err(build_error)?;
    Ok(IdentifiedGraph { graph, file_ids })
}

/// Returns the ids that the spec has checked, in ascending order and once each.
fn distinct_ids(sources: &[i64], targets: &[i64]) -> Vec<u64> {
    let mut ids: Vec<u64> = sources.iter().chain(targets).map(|&id| id as u64).collect();
    ids.sort_unstable();
    ids.dedup();
    ids
}

fn build_error(error: GraphError) -> ReadError {
    ReadError {
        line: None,
        kind: ReadErrorKind::Build(error),
    }
}

/// Writes one `FIRST SECOND` line per edge of `graph`, with node indices as ids.
pub fn write(graph: &Graph, out: &mut impl io::Write) -> io::Result<()> {
    for [first, second] in graph.edges() {
        writeln!(out, "{} {}", first.index(), second.index())?;
    }
    Ok(())
}
