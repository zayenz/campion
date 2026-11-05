//! The DIMACS `p edge` format, which the matching and colouring challenges
//! share:
//!
//! ```
//! use campion_graph::formats::edge;
//! use campion_graph::{EdgeId, NodeId};
//!
//! let file = b"c A triangle whose last edge has the default cost.
//! p edge 3 3
//! e 1 2 5
//! e 2 3 -2
//! e 3 1
//! ";
//! let read = edge::read(file)?;
//! assert_eq!(read.graph.ends(EdgeId::new(2)), [NodeId::new(2), NodeId::new(0)]);
//! assert_eq!(read.weights, [5, -2, 1]);
//!
//! let mut written = Vec::new();
//! edge::write(&read.graph, &read.weights, &mut written)?;
//! assert_eq!(edge::read(&written)?, read);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! A file has a `p edge NODES EDGES` line, then one `e FIRST SECOND [COST]` line
//! per edge. Ids count from one in a file and from zero in a [`Graph`], so file
//! id 1 is node 0, and id 0 is an error. The `i`-th `e` line becomes edge `i`,
//! with its ends in the file's order. Parallel edges and self-loops are kept.
//!
//! # Reading
//!
//! The matching form has a cost on each edge, and the colouring form has none.
//! [`read`] takes both, even in one file, and an edge with no cost has cost 1.
//! Costs are `i64` integers and may be negative.
//!
//! Lines that start with `c` as a word are comments, and they and blank lines
//! may come anywhere. A comment cannot follow data on a line.
//!
//! A file whose edges differ in number from its `p` line is
//! [`EdgeCount`](super::ReadErrorKind::EdgeCount), at the `p` line. Other
//! mistakes are [`Layout`](super::ReadErrorKind::Layout), at the line that holds
//! them. A declared edge count is only compared, so a file cannot ask for memory
//! by declaring many edges. Nodes need no line of their own, and a graph has
//! storage for all of them, so a file may declare at most 2^28 nodes. A larger
//! count is a layout error rather than an allocation that could abort.
//!
//! # Writing
//!
//! [`write()`] puts a cost on every edge, and [`write_unweighted`] on none. The
//! second gives the colouring form, so its weights read back as 1. Both keep
//! edge order and the order of each edge's ends, so reading returns an equal
//! graph.

use std::io;

use gecode_iris::{Data, Params, iris};

use super::{ReadError, ReadErrorKind, WriteError, layout_error, problem_line};
use crate::Graph;

/// The name Iris gives the input in its messages.
const ORIGIN: &str = "dimacs-edge";

/// A graph and its edge weights, indexed by [`EdgeId`](crate::EdgeId).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeightedGraph {
    pub graph: Graph,
    pub weights: Vec<i64>,
}

/// Reads a graph, as the [module documentation](self#reading) describes.
///
/// `input` holds the file's bytes, already decompressed.
pub fn read(input: &[u8]) -> Result<WeightedGraph, ReadError> {
    let spec = iris!(file = "formats/edge.iris");
    let data = spec.read(input, ORIGIN, &Params::new()).map_err(layout_error)?;

    let at_problem_line = |kind| ReadError {
        line: problem_line(input),
        kind,
    };
    let weights = column(&data, "cost");
    let declared = int(&data, "edge_count") as usize;
    let found = weights.len();
    if found != declared {
        return Err(at_problem_line(ReadErrorKind::EdgeCount { declared, found }));
    }
    let sources = node_indices(column(&data, "first"));
    let targets = node_indices(column(&data, "second"));
    let graph = Graph::from_edges(int(&data, "node_count") as u32, &sources, &targets)
        .map_err(|error| at_problem_line(ReadErrorKind::Build(error)))?;
    Ok(WeightedGraph {
        graph,
        weights: weights.to_vec(),
    })
}

fn int(data: &Data, name: &str) -> i64 {
    data.int(name).expect("the spec defines this integer")
}

fn column<'a>(data: &'a Data, name: &str) -> &'a [i64] {
    data.ints(name, &[])
        .expect("the spec defines this integer for every edge")
}

/// Converts file ids, which the spec has checked, to zero-based node indices.
fn node_indices(ids: &[i64]) -> Vec<u32> {
    ids.iter().map(|&id| (id - 1) as u32).collect()
}

/// Writes `graph` with a cost on each edge. `weights` has one weight per edge,
/// indexed by [`EdgeId`](crate::EdgeId). A refused graph writes nothing.
pub fn write(graph: &Graph, weights: &[i64], out: &mut impl io::Write) -> Result<(), WriteError> {
    let edges = graph.edges();
    if weights.len() != edges.len() {
        return Err(WriteError::WeightCount {
            edges: edges.len(),
            weights: weights.len(),
        });
    }
    write_problem_line(graph, out)?;
    for ([first, second], weight) in edges.iter().zip(weights) {
        writeln!(out, "e {} {} {weight}", first.index() + 1, second.index() + 1)?;
    }
    Ok(())
}

/// Writes `graph` with no costs, so that its edges read back with cost 1.
pub fn write_unweighted(graph: &Graph, out: &mut impl io::Write) -> io::Result<()> {
    write_problem_line(graph, out)?;
    for [first, second] in graph.edges() {
        writeln!(out, "e {} {}", first.index() + 1, second.index() + 1)?;
    }
    Ok(())
}

fn write_problem_line(graph: &Graph, out: &mut impl io::Write) -> io::Result<()> {
    writeln!(out, "p edge {} {}", graph.node_count(), graph.edge_count())
}
