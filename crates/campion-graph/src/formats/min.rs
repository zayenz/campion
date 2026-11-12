//! The DIMACS `p min` format of the network flow challenge:
//!
//! ```
//! use campion_graph::formats::min;
//!
//! let file = b"c Two units from node 1 to node 3, one of them through node 2.
//! p min 3 3
//! n 1 2
//! n 3 -2
//! a 1 2 0 1 4
//! a 2 3 1 9223372036854775807 -1
//! a 1 3 0 5 6
//! ";
//! let read = min::read(file)?;
//! assert_eq!(read.supplies, [2, 0, -2]);
//! assert_eq!(read.lower_bounds, [0, 1, 0]);
//! assert_eq!(read.capacities, [1, i64::MAX, 5]);
//! assert_eq!(read.costs, [4, -1, 6]);
//!
//! let mut written = Vec::new();
//! min::write(&read, &mut written)?;
//! assert_eq!(min::read(&written)?, read);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! A file has a `p min NODES ARCS` line, an `n ID SUPPLY` line for each node with a
//! supply, then one `a SOURCE TARGET LOW CAP COST` line per arc. The `i`-th `a` line
//! becomes edge `i` of a [`Digraph`]. A positive supply is what a node sends and a
//! negative one what it demands, and a node with no `n` line has supply zero. Ids,
//! comments, parallel arcs and the limits on declared counts are as in
//! [`edge`](super::edge#reading).
//!
//! All numbers are `i64` integers. Supplies and costs may be negative, and lower
//! bounds and capacities may not. The format has no symbol for an infinite capacity,
//! so a capacity of `9223372036854775807`, which is `i64::MAX`, stands for one, as
//! infinity is `i64::MAX` in [`Cost`](campion_core::Cost). Reading and writing pass
//! every number through unchanged, so a network keeps its infinite capacities. The
//! reader checks the layout only: whether the supplies balance and each lower bound
//! is within its capacity is for the model that takes the network.
//!
//! # Reading
//!
//! [`read`] also takes `n` lines that follow arcs. An `n` line that repeats a node is
//! a [`Layout`](super::ReadErrorKind::Layout) error at its line.
//!
//! # Writing
//!
//! [`write()`] writes an `n` line for each node whose supply is not zero, in node
//! order, so that reading returns an equal network.

use std::io;

use gecode_iris::{Params, iris};

use super::{
    ReadError, ReadErrorKind, WriteError, at_problem_line, check_edge_count, check_weight_count, column, int,
    layout_error, node_indices, row_error,
};
use crate::{Digraph, EdgeId};

/// The name Iris gives the input in its messages.
const ORIGIN: &str = "dimacs-min";

/// A directed graph with a lower bound, a capacity and a cost per edge, indexed by
/// [`EdgeId`], and a supply per node, indexed by [`NodeId`](crate::NodeId). A
/// capacity of `i64::MAX` is infinite.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CostNetwork {
    pub graph: Digraph,
    pub supplies: Vec<i64>,
    pub lower_bounds: Vec<i64>,
    pub capacities: Vec<i64>,
    pub costs: Vec<i64>,
}

/// Reads a network, as the [module documentation](self#reading) describes.
///
/// `input` holds the file's bytes, already decompressed.
pub fn read(input: &[u8]) -> Result<CostNetwork, ReadError> {
    let spec = iris!(file = "formats/min.iris");
    let data = spec.read(input, ORIGIN, &Params::new()).map_err(layout_error)?;

    let tails = column(&data, "tail");
    let arc_rows: Vec<usize> = (0..tails.len()).filter(|&row| tails[row] != 0).collect();
    check_edge_count(input, &data, arc_rows.len())?;
    let supplies = supplies(
        input,
        column(&data, "node"),
        column(&data, "supply"),
        int(&data, "node_count"),
    )?;

    let arc_column = |name: &str| -> Vec<i64> {
        let values = column(&data, name);
        arc_rows.iter().map(|&row| values[row]).collect()
    };
    let graph = Digraph::from_edges(
        supplies.len() as u32,
        &node_indices(&arc_column("tail")),
        &node_indices(&arc_column("head")),
    )
    .map_err(|error| at_problem_line(input, ReadErrorKind::Build(error)))?;
    Ok(CostNetwork {
        graph,
        supplies,
        lower_bounds: arc_column("lower"),
        capacities: arc_column("capacity"),
        costs: arc_column("cost"),
    })
}

/// Returns one supply per node from the `node` and `supply` columns, where node 0
/// marks an arc's row.
fn supplies(input: &[u8], nodes: &[i64], amounts: &[i64], node_count: i64) -> Result<Vec<i64>, ReadError> {
    let mut supplies = vec![0; node_count as usize];
    let mut has_line = vec![false; node_count as usize];
    for (row, &id) in nodes.iter().enumerate().filter(|&(_, &id)| id != 0) {
        let index = id as usize - 1;
        if has_line[index] {
            return Err(row_error(input, row, format!("node {id} already has an `n` line")));
        }
        has_line[index] = true;
        supplies[index] = amounts[row];
    }
    Ok(supplies)
}

/// Writes a network, as the [module documentation](self#writing) describes. A
/// network that [`read`] would refuse writes nothing.
pub fn write(network: &CostNetwork, out: &mut impl io::Write) -> Result<(), WriteError> {
    let graph = &network.graph;
    let nodes = graph.node_count() as usize;
    if network.supplies.len() != nodes {
        let supplies = network.supplies.len();
        return Err(WriteError::SupplyCount { nodes, supplies });
    }
    for column in [&network.lower_bounds, &network.capacities, &network.costs] {
        check_weight_count(graph.edges(), column)?;
    }
    let edge_at = |position: usize| EdgeId::new(position as u32);
    if let Some(position) = network.lower_bounds.iter().position(|&lower| lower < 0) {
        return Err(WriteError::NegativeLowerBound {
            edge: edge_at(position),
        });
    }
    if let Some(position) = network.capacities.iter().position(|&capacity| capacity < 0) {
        return Err(WriteError::NegativeCapacity {
            edge: edge_at(position),
        });
    }

    writeln!(out, "p min {} {}", graph.node_count(), graph.edge_count())?;
    for (index, supply) in network.supplies.iter().enumerate().filter(|&(_, &supply)| supply != 0) {
        writeln!(out, "n {} {supply}", index + 1)?;
    }
    for (index, [tail, head]) in graph.edges().iter().enumerate() {
        let (lower, capacity, cost) = (
            network.lower_bounds[index],
            network.capacities[index],
            network.costs[index],
        );
        writeln!(
            out,
            "a {} {} {lower} {capacity} {cost}",
            tail.index() + 1,
            head.index() + 1
        )?;
    }
    Ok(())
}
