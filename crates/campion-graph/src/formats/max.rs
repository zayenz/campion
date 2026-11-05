//! The DIMACS `p max` format of the network flow challenge:
//!
//! ```
//! use campion_graph::NodeId;
//! use campion_graph::formats::max;
//!
//! let file = b"c Two paths from the source to the sink.
//! p max 3 3
//! n 1 s
//! n 3 t
//! a 1 2 4
//! a 2 3 2
//! a 1 3 1
//! ";
//! let read = max::read(file)?;
//! assert_eq!((read.source, read.sink), (NodeId::new(0), NodeId::new(2)));
//! assert_eq!(read.capacities, [4, 2, 1]);
//!
//! let mut written = Vec::new();
//! max::write(&read.graph, &read.capacities, read.source, read.sink, &mut written)?;
//! assert_eq!(max::read(&written)?, read);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! A file has a `p max NODES ARCS` line, an `n ID s` and an `n ID t` line in
//! either order, then one `a SOURCE TARGET CAPACITY` line per arc. The `i`-th `a`
//! line becomes edge `i` of a [`Digraph`]. Capacities are `i64` integers and may
//! not be negative. Ids, comments, parallel arcs and the limits on declared
//! counts are as in [`edge`](super::edge#reading).
//!
//! The source and sink must be two different nodes. A missing, repeated or equal
//! terminal is [`Layout`](super::ReadErrorKind::Layout), at the line where the
//! file goes wrong.

use std::io;

use gecode_iris::{Params, iris};

use super::{ReadError, WriteError, check_weight_count, layout_error, node, read_arcs, write_arcs};
use crate::{Digraph, EdgeId, NodeId};

/// The name Iris gives the input in its messages.
const ORIGIN: &str = "dimacs-max";

/// A directed graph with edge capacities, indexed by [`EdgeId`], and the two
/// nodes a flow runs between.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlowNetwork {
    pub graph: Digraph,
    pub capacities: Vec<i64>,
    pub source: NodeId,
    pub sink: NodeId,
}

/// Reads a network, as the [module documentation](self) describes.
///
/// `input` holds the file's bytes, already decompressed.
pub fn read(input: &[u8]) -> Result<FlowNetwork, ReadError> {
    let spec = iris!(file = "formats/max.iris");
    let data = spec.read(input, ORIGIN, &Params::new()).map_err(layout_error)?;
    let (graph, capacities) = read_arcs(input, &data, "capacity")?;
    Ok(FlowNetwork {
        graph,
        capacities,
        source: node(&data, "source"),
        sink: node(&data, "sink"),
    })
}

/// Writes a network. `capacities` has one capacity per edge, indexed by
/// [`EdgeId`]. A network that [`read`] would refuse writes nothing.
pub fn write(
    graph: &Digraph,
    capacities: &[i64],
    source: NodeId,
    sink: NodeId,
    out: &mut impl io::Write,
) -> Result<(), WriteError> {
    check_weight_count(graph.edges(), capacities)?;
    let is_node = |node: NodeId| node.index() < graph.node_count() as usize;
    if source == sink || !is_node(source) || !is_node(sink) {
        return Err(WriteError::Terminals { source, sink });
    }
    if let Some(position) = capacities.iter().position(|&capacity| capacity < 0) {
        let edge = EdgeId::new(position as u32);
        return Err(WriteError::NegativeCapacity { edge });
    }
    writeln!(out, "p max {} {}", graph.node_count(), graph.edge_count())?;
    writeln!(out, "n {} s", source.index() + 1)?;
    writeln!(out, "n {} t", sink.index() + 1)?;
    write_arcs(graph.edges(), capacities, out)?;
    Ok(())
}
