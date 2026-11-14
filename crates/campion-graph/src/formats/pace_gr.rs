//! The graph format of the PACE treewidth and vertex cover challenges, a `.gr`
//! file:
//!
//! ```
//! use campion_graph::formats::pace_gr;
//! use campion_graph::{EdgeId, NodeId};
//!
//! let file = b"c A path and an isolated node.
//! p tw 4 2
//! 1 2
//! 3 2
//! ";
//! let graph = pace_gr::read(file)?;
//! assert_eq!(graph.node_count(), 4);
//! assert_eq!(graph.ends(EdgeId::new(1)), [NodeId::new(2), NodeId::new(1)]);
//!
//! let mut written = Vec::new();
//! pace_gr::write(&graph, &mut written)?;
//! assert_eq!(pace_gr::read(&written)?, graph);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! A file has a `p tw NODES EDGES` line, then one `FIRST SECOND` line per edge.
//! The `i`-th edge line becomes edge `i`, with its ends in the file's order.
//! Parallel edges and self-loops are kept. Ids, comments, the edge count and the
//! limit on declared nodes are as in [`edge`](super::edge#reading).
//!
//! [`read`] also reads the graphs of the PACE 2019 vertex cover challenge, whose
//! line says `p td` and which have the same edge lines. Another problem on the
//! `p` line is a [`Layout`](super::ReadErrorKind::Layout) error at that line.
//! [`write()`] writes `p tw`, and reading its output returns an equal graph.

use std::io;

use gecode_iris::{Params, iris};

use super::{ReadError, ReadErrorKind, at_problem_line, check_edge_count, column, int, layout_error, node_indices};
use crate::Graph;

/// The name Iris gives the input in its messages.
const ORIGIN: &str = "pace-gr";

/// Reads a graph, as the [module documentation](self) describes.
///
/// `input` holds the file's bytes, already decompressed.
pub fn read(input: &[u8]) -> Result<Graph, ReadError> {
    let spec = iris!(file = "formats/pace_gr.iris");
    let data = spec.read(input, ORIGIN, &Params::new()).map_err(layout_error)?;

    let sources = node_indices(column(&data, "first"));
    check_edge_count(input, &data, sources.len())?;
    let targets = node_indices(column(&data, "second"));
    Graph::from_edges(int(&data, "node_count") as u32, &sources, &targets)
        .map_err(|error| at_problem_line(input, ReadErrorKind::Build(error)))
}

/// Writes `graph` with a `p tw` line and one line per edge, in edge order.
pub fn write(graph: &Graph, out: &mut impl io::Write) -> io::Result<()> {
    writeln!(out, "p tw {} {}", graph.node_count(), graph.edge_count())?;
    for [first, second] in graph.edges() {
        writeln!(out, "{} {}", first.index() + 1, second.index() + 1)?;
    }
    Ok(())
}
