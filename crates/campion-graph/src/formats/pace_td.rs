//! The tree decomposition format of the PACE treewidth challenge, a `.td` file:
//!
//! ```
//! use campion_graph::NodeId;
//! use campion_graph::formats::pace_td;
//!
//! let file = b"c A path of three nodes, in two bags.
//! s td 2 2 3
//! b 1 1 2
//! b 2 2 3
//! 1 2
//! ";
//! let read = pace_td::read(file)?;
//! assert_eq!(read.node_count, 3);
//! assert_eq!(read.decomposition.bags[1], [NodeId::new(1), NodeId::new(2)]);
//! assert_eq!(read.decomposition.edges, [[0, 1]]);
//!
//! let mut written = Vec::new();
//! pace_td::write(&read, &mut written)?;
//! assert_eq!(pace_td::read(&written)?, read);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! A file has an `s td BAGS LARGEST NODES` line, where `LARGEST` is the size of
//! the largest bag and `NODES` the graph's node count. One `b BAG NODE...` line
//! per bag follows, in any order, and then one `FIRST SECOND` line per edge of
//! the tree. Bags and nodes count from one in a file and from zero in a
//! [`TreeDecomposition`], so file bag 1 is bag 0. A bag keeps its nodes in the
//! file's order, and the `i`-th tree line becomes edge `i`.
//!
//! # Reading
//!
//! [`read`] checks the layout: a bag line for every bag and no bag twice, and a
//! largest bag of the declared size. Whether the result is a tree decomposition
//! of some graph is for [`Instance::check_tree_decomposition`] to decide.
//! Comments are as in [`edge`](super::edge#reading). A file whose largest bag
//! differs from its `s` line is a [`Layout`](super::ReadErrorKind::Layout) error
//! at that line, and other mistakes are layout errors at the line that holds
//! them. Each declared count may be at most 2^28.
//!
//! [`Instance::check_tree_decomposition`]: crate::tree_decomposition::Instance::check_tree_decomposition
//!
//! # Writing
//!
//! [`write()`] writes the bags in order and then the tree's edges, as they are,
//! so reading its output returns an equal decomposition when every bag holds
//! nodes below the node count and every edge joins two bags.

use std::io;

use gecode_iris::{Data, Params, iris};

use super::{
    ReadError, ReadErrorKind, SEPARATORS, at_problem_line, column, int, layout_error, node_indices, row_error,
};
use crate::NodeId;
use crate::tree_decomposition::TreeDecomposition;

/// The name Iris gives the input in its messages.
const ORIGIN: &str = "pace-td";

/// What [`mark_bag_ends`] puts at the end of each bag line, and the spec expects.
const BAG_END: &[u8] = b" ~";

/// A tree decomposition and the node count of its graph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphDecomposition {
    pub node_count: u32,
    pub decomposition: TreeDecomposition,
}

/// Reads a decomposition, as the [module documentation](self#reading) describes.
///
/// `input` holds the file's bytes, already decompressed.
pub fn read(input: &[u8]) -> Result<GraphDecomposition, ReadError> {
    let spec = iris!(file = "formats/pace_td.iris");
    let data = spec
        .read(&mark_bag_ends(input), ORIGIN, &Params::new())
        .map_err(layout_error)?;

    let bags = read_bags(input, &data)?;
    check_largest_bag(input, &data, &bags)?;
    let firsts = column(&data, "first").iter();
    let edges = firsts
        .zip(column(&data, "second"))
        .map(|(&first, &second)| [first as usize - 1, second as usize - 1]);
    Ok(GraphDecomposition {
        node_count: int(&data, "node_count") as u32,
        decomposition: TreeDecomposition {
            bags,
            edges: edges.collect(),
        },
    })
}

/// Returns `input` with [`BAG_END`] at the end of each `b` line, so that the spec
/// can tell where an empty bag ends. Line numbers are unchanged.
fn mark_bag_ends(input: &[u8]) -> Vec<u8> {
    let mut marked = Vec::with_capacity(input.len() + input.len() / 4);
    for (index, line) in input.split(|&byte| byte == b'\n').enumerate() {
        if index > 0 {
            marked.push(b'\n');
        }
        marked.extend_from_slice(line);
        if is_bag_line(line) {
            marked.extend_from_slice(BAG_END);
        }
    }
    marked
}

/// Returns whether the first token of `line` is `b`.
fn is_bag_line(line: &[u8]) -> bool {
    let is_separator = |byte: &u8| SEPARATORS.contains(&char::from(*byte));
    let mut tokens = line.split(is_separator).filter(|token| !token.is_empty());
    tokens.next() == Some(b"b")
}

/// Returns the bags in the order of their ids. The spec reads one line per bag,
/// so a bag without a line has another bag's id on a second line.
fn read_bags(input: &[u8], data: &Data) -> Result<Vec<Vec<NodeId>>, ReadError> {
    let mut bags: Vec<Option<Vec<NodeId>>> = vec![None; int(data, "bag_count") as usize];
    for (row, &id) in column(data, "bag").iter().enumerate() {
        let bag = &mut bags[id as usize - 1];
        if bag.is_some() {
            return Err(row_error(input, row, format!("bag {id} has a second line")));
        }
        let members = data.ints("members", &[row]).expect("the spec reads a list per bag");
        *bag = Some(node_indices(members).into_iter().map(NodeId::new).collect());
    }
    let bags = bags.into_iter();
    Ok(bags.map(|bag| bag.expect("every bag has a line")).collect())
}

/// Compares the size of the largest bag with the size the `s` line declares.
fn check_largest_bag(input: &[u8], data: &Data, bags: &[Vec<NodeId>]) -> Result<(), ReadError> {
    let declared = int(data, "largest_bag") as usize;
    let found = bags.iter().map(Vec::len).max().unwrap_or(0);
    if found == declared {
        return Ok(());
    }
    let message = format!("the file declares a largest bag of {declared} nodes but its largest has {found}");
    Err(at_problem_line(input, ReadErrorKind::Layout { message }))
}

/// Writes `file` with an `s td` line, a line per bag and a line per tree edge.
pub fn write(file: &GraphDecomposition, out: &mut impl io::Write) -> io::Result<()> {
    let TreeDecomposition { bags, edges } = &file.decomposition;
    let largest = bags.iter().map(Vec::len).max().unwrap_or(0);
    writeln!(out, "s td {} {largest} {}", bags.len(), file.node_count)?;
    for (bag, members) in bags.iter().enumerate() {
        write!(out, "b {}", bag + 1)?;
        for node in members {
            write!(out, " {}", node.index() + 1)?;
        }
        writeln!(out)?;
    }
    for [first, second] in edges {
        writeln!(out, "{} {}", first + 1, second + 1)?;
    }
    Ok(())
}
