//! The DIMACS `p asn` format of the network flow challenge:
//!
//! ```
//! use campion_graph::formats::asn;
//! use campion_graph::NodeId;
//!
//! let file = b"c Two workers and two jobs.
//! p asn 4 3
//! n 1
//! n 2
//! a 1 3 5
//! a 1 4 -1
//! a 2 3 2
//! ";
//! let read = asn::read(file)?;
//! assert!(read.sides.is_right(NodeId::new(2)));
//! assert_eq!(read.costs, [5, -1, 2]);
//!
//! let mut written = Vec::new();
//! asn::write(&read.graph, &read.sides, &read.costs, &mut written)?;
//! assert_eq!(asn::read(&written)?, read);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! A file has a `p asn NODES ARCS` line, one `n ID` line per node of the left
//! side, then one `a LEFT RIGHT COST` line per arc. Nodes with no `n` line are on
//! the right. The `i`-th `a` line becomes edge `i` of a [`Graph`], with its left
//! end first. Costs are `i64` integers and may be negative. Ids, comments,
//! parallel arcs and the limits on declared counts are as in
//! [`edge`](super::edge#reading).
//!
//! # Reading
//!
//! [`read`] also takes `n` lines that follow arcs. An `n` line that repeats a
//! node, and an arc that does not run from the left side to the right, are
//! [`Layout`](super::ReadErrorKind::Layout) errors at their line.
//!
//! # Writing
//!
//! [`write()`] keeps the ends of each edge in order, so that reading returns an
//! equal graph. It therefore refuses an edge whose right end comes first, and a
//! self-loop, which [`Sides`] allows, since neither has an `a` line.

use std::io;

use gecode_iris::{Data, Params, iris};

use super::{
    ReadError, ReadErrorKind, WriteError, at_problem_line, check_edge_count, check_weight_count, column, data_line,
    int, layout_error, write_arcs,
};
use crate::{EdgeId, Graph, NodeId, Sides};

/// The name Iris gives the input in its messages.
const ORIGIN: &str = "dimacs-asn";

/// A bipartite graph, its sides and its edge costs, indexed by [`EdgeId`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Assignment {
    pub graph: Graph,
    pub sides: Sides,
    pub costs: Vec<i64>,
}

/// Reads an instance, as the [module documentation](self#reading) describes.
///
/// `input` holds the file's bytes, already decompressed.
pub fn read(input: &[u8]) -> Result<Assignment, ReadError> {
    let spec = iris!(file = "formats/asn.iris");
    let data = spec.read(input, ORIGIN, &Params::new()).map_err(layout_error)?;

    let lefts = column(&data, "left");
    let arc_rows: Vec<usize> = (0..lefts.len()).filter(|&row| lefts[row] == 0).collect();
    check_edge_count(input, &data, arc_rows.len())?;

    let is_right = right_side_flags(input, lefts, int(&data, "node_count") as usize)?;
    let [sources, targets] = arc_ends(input, &data, &arc_rows, &is_right)?;
    let graph = Graph::from_edges(is_right.len() as u32, &sources, &targets)
        .map_err(|error| at_problem_line(input, ReadErrorKind::Build(error)))?;
    let sides = Sides::new(&graph, is_right).expect("every edge runs from the left side to the right");

    let costs = column(&data, "cost");
    Ok(Assignment {
        graph,
        sides,
        costs: arc_rows.iter().map(|&row| costs[row]).collect(),
    })
}

/// Returns one flag per node, `true` for the right side, from the `left` column,
/// where 0 marks an arc's row.
fn right_side_flags(input: &[u8], lefts: &[i64], node_count: usize) -> Result<Vec<bool>, ReadError> {
    let mut is_right = vec![true; node_count];
    for (row, &id) in lefts.iter().enumerate().filter(|&(_, &id)| id != 0) {
        let flag = &mut is_right[id as usize - 1];
        if !*flag {
            return Err(row_error(input, row, format!("node {id} already has an `n` line")));
        }
        *flag = false;
    }
    Ok(is_right)
}

/// Returns the zero-based sources and targets of the arcs at `arc_rows`, after
/// checking that each runs from the left side to the right.
fn arc_ends(input: &[u8], data: &Data, arc_rows: &[usize], is_right: &[bool]) -> Result<[Vec<u32>; 2], ReadError> {
    let (firsts, seconds) = (column(data, "first"), column(data, "second"));
    let mut sources = Vec::with_capacity(arc_rows.len());
    let mut targets = Vec::with_capacity(arc_rows.len());
    for &row in arc_rows {
        let (first, second) = (firsts[row], seconds[row]);
        let (source, target) = (first as usize - 1, second as usize - 1);
        if is_right[source] || !is_right[target] {
            let message = format!("arc {first} {second} does not run from the left side to the right");
            return Err(row_error(input, row, message));
        }
        sources.push(source as u32);
        targets.push(target as u32);
    }
    Ok([sources, targets])
}

/// Builds a layout error at the line of `row`, which follows the `p` line.
fn row_error(input: &[u8], row: usize, message: String) -> ReadError {
    ReadError {
        line: data_line(input, row + 1),
        kind: ReadErrorKind::Layout { message },
    }
}

/// Writes an instance. `costs` has one cost per edge, indexed by [`EdgeId`]. A
/// refused graph writes nothing.
///
/// Panics if `sides` has no flag for a node of `graph`.
pub fn write(graph: &Graph, sides: &Sides, costs: &[i64], out: &mut impl io::Write) -> Result<(), WriteError> {
    let edges = graph.edges();
    check_weight_count(edges, costs)?;
    let runs_left_to_right = |&[first, second]: &[NodeId; 2]| !sides.is_right(first) && sides.is_right(second);
    if let Some(position) = edges.iter().position(|ends| !runs_left_to_right(ends)) {
        let edge = EdgeId::new(position as u32);
        return Err(WriteError::EdgeDirection { edge });
    }
    writeln!(out, "p asn {} {}", graph.node_count(), graph.edge_count())?;
    for node in (0..graph.node_count()).map(NodeId::new) {
        if !sides.is_right(node) {
            writeln!(out, "n {}", node.index() + 1)?;
        }
    }
    write_arcs(edges, costs, out)?;
    Ok(())
}
