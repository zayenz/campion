//! The DIMACS `p sp` format of the shortest-path challenge:
//!
//! ```
//! use campion_graph::formats::sp;
//! use campion_graph::{EdgeId, NodeId};
//!
//! let file = b"c Two arcs out of the first node.
//! p sp 3 2
//! a 1 2 5
//! a 1 3 -2
//! ";
//! let read = sp::read(file)?;
//! assert_eq!(read.graph.ends(EdgeId::new(1)), [NodeId::new(0), NodeId::new(2)]);
//! assert_eq!(read.weights, [5, -2]);
//!
//! let mut written = Vec::new();
//! sp::write(&read.graph, &read.weights, &mut written)?;
//! assert_eq!(sp::read(&written)?, read);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! A file has a `p sp NODES ARCS` line, then one `a SOURCE TARGET WEIGHT` line
//! per arc. The `i`-th `a` line becomes edge `i` of a [`Digraph`], and weights
//! are `i64` integers that may be negative. Ids, comments, parallel arcs and the
//! limits on declared counts are as in [`edge`](super::edge#reading).

use std::io;

use gecode_iris::{Params, iris};

use super::{ReadError, WriteError, check_weight_count, layout_error, read_arcs, write_arcs};
use crate::Digraph;

/// The name Iris gives the input in its messages.
const ORIGIN: &str = "dimacs-sp";

/// A directed graph and its edge weights, indexed by [`EdgeId`](crate::EdgeId).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeightedDigraph {
    pub graph: Digraph,
    pub weights: Vec<i64>,
}

/// Reads a graph, as the [module documentation](self) describes.
///
/// `input` holds the file's bytes, already decompressed.
pub fn read(input: &[u8]) -> Result<WeightedDigraph, ReadError> {
    let spec = iris!(file = "formats/sp.iris");
    let data = spec.read(input, ORIGIN, &Params::new()).map_err(layout_error)?;
    let (graph, weights) = read_arcs(input, &data, "weight")?;
    Ok(WeightedDigraph { graph, weights })
}

/// Writes `graph` with a weight on each edge. `weights` has one weight per edge,
/// indexed by [`EdgeId`](crate::EdgeId). A refused graph writes nothing.
pub fn write(graph: &Digraph, weights: &[i64], out: &mut impl io::Write) -> Result<(), WriteError> {
    check_weight_count(graph.edges(), weights)?;
    writeln!(out, "p sp {} {}", graph.node_count(), graph.edge_count())?;
    write_arcs(graph.edges(), weights, out)?;
    Ok(())
}
