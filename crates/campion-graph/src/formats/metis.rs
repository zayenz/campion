//! The METIS graph format:
//!
//! ```
//! use campion_graph::formats::metis;
//! use campion_graph::{EdgeId, NodeId};
//!
//! let file = b"% A path, with weights, and an isolated node.
//! 4 2 1
//! 2 5
//! 1 5 3 7
//! 2 7
//!
//! ";
//! let read = metis::read(file)?;
//! assert_eq!(read.graph.node_count(), 4);
//! assert_eq!(read.graph.ends(EdgeId::new(1)), [NodeId::new(1), NodeId::new(2)]);
//! assert_eq!(read.weights, [5, 7]);
//!
//! let mut written = Vec::new();
//! metis::write(&read.graph, &read.weights, &mut written)?;
//! assert_eq!(metis::read(&written)?, read);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! A file has a `NODES EDGES [FORMAT]` header, then one line per node, in order,
//! that lists the node's neighbours. A blank line is a node without neighbours,
//! and blank lines after the last node are ignored. `FORMAT` is `0`, the default,
//! for a file without weights, and `1`, or `001`, for a file that follows each
//! neighbour with the weight of that edge. Vertex sizes and weights are refused.
//! Ids count from one in a file and from zero in a [`Graph`], so file id 1 is
//! node 0.
//!
//! Each edge is listed from both of its ends, with the same weight, and is one
//! edge of the graph. An edge listed twice from both ends is two parallel edges.
//! METIS has no self-loops, so a node that lists itself is an error.
//!
//! # Reading
//!
//! [`read`] numbers edges in the order of their lower ends, and an edge's lower
//! end lists it, and makes that end its first. Weights are `i64` integers, and
//! an edge in a file without weights has weight 1.
//!
//! Lines that start with `%` are comments, and they may come anywhere. A comment
//! cannot follow data on a line.
//!
//! A file whose edges differ in number from its header is
//! [`EdgeCount`](super::ReadErrorKind::EdgeCount), at the header. An edge that
//! one end lists and the other does not, or lists with another weight, is a
//! [`Layout`](super::ReadErrorKind::Layout) error at the line of a node that
//! lists it. Other mistakes are layout errors at the line that holds them. As
//! in the [DIMACS reader](super::edge#reading), a file may declare at most 2^28
//! nodes.
//!
//! # Writing
//!
//! [`write()`] puts a weight on every edge, and [`write_unweighted`] on none.
//! Both list each node's edges in edge order, and refuse a graph with a
//! self-loop. Reading the output returns an equal graph when its edges are in
//! the order that reading gives, as in the example. Otherwise it returns the
//! same edges in that order.

use std::collections::HashMap;
use std::io;

use gecode_iris::{Data, Params, iris};

use super::edge::WeightedGraph;
use super::{ReadError, ReadErrorKind, SEPARATORS, WriteError, check_weight_count, header_line, int, layout_error};
use crate::{EdgeId, Graph, NodeId};

/// The name Iris gives the input in its messages.
const ORIGIN: &str = "metis";

/// What starts a comment line.
const COMMENTS: [char; 1] = ['%'];

/// What [`mark_line_ends`] puts at the end of each line, and the spec expects.
const LINE_END: &[u8] = b" ~";

/// Reads a graph, as the [module documentation](self#reading) describes.
///
/// `input` holds the file's bytes, already decompressed.
pub fn read(input: &[u8]) -> Result<WeightedGraph, ReadError> {
    let spec = iris!(file = "formats/metis.iris");
    let data = spec
        .read(&mark_line_ends(input), ORIGIN, &Params::new())
        .map_err(layout_error)?;

    let node_count = int(&data, "node_count") as u32;
    let neighbours = read_neighbours(input, &data, node_count)?;
    let edges = pair_listings(input, &neighbours)?;
    let at_header = |kind| ReadError {
        line: header_line(input, &COMMENTS),
        kind,
    };
    let declared = int(&data, "edge_count") as usize;
    let found = edges.weights.len();
    if found != declared {
        return Err(at_header(ReadErrorKind::EdgeCount { declared, found }));
    }
    let graph = Graph::from_edges(node_count, &edges.firsts, &edges.seconds)
        .map_err(|error| at_header(ReadErrorKind::Build(error)))?;
    Ok(WeightedGraph {
        graph,
        weights: edges.weights,
    })
}

/// Returns `input` with [`LINE_END`] at the end of each line after the header,
/// so that the spec can tell the lines of nodes without neighbours. Line
/// numbers are unchanged.
fn mark_line_ends(input: &[u8]) -> Vec<u8> {
    let Some(header) = header_line(input, &COMMENTS) else {
        return input.to_vec();
    };
    let mut marked = Vec::with_capacity(input.len() + input.len() / 4);
    let mut lines = input.split(|&byte| byte == b'\n').enumerate().peekable();
    while let Some((index, line)) = lines.next() {
        let is_last = lines.peek().is_none();
        marked.extend_from_slice(line);
        // Indices count from zero, so `header` is the first line after it. The
        // empty text after a final line break is not a line.
        if index >= header && !(is_last && line.is_empty()) {
            marked.extend_from_slice(LINE_END);
        }
        if !is_last {
            marked.push(b'\n');
        }
    }
    marked
}

/// A node that another lists, with the weight of their edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Neighbour {
    node: u32,
    weight: i64,
}

/// Returns each node's neighbours as the file lists them, numbered from zero.
fn read_neighbours(input: &[u8], data: &Data, node_count: u32) -> Result<Vec<Vec<Neighbour>>, ReadError> {
    const LIST_PER_NODE: &str = "the spec reads a list per node";
    let has_weights = int(data, "format_code") == 1;
    (0..node_count as usize)
        .map(|node| {
            if has_weights {
                let entries = data.ints("weighted_neighbours", &[node]).expect(LIST_PER_NODE);
                return weighted_neighbours(entries, node_count).map_err(|message| node_error(input, node, message));
            }
            let ids = data.ints("neighbours", &[node]).expect(LIST_PER_NODE);
            let neighbour = |&id: &i64| Neighbour {
                node: (id - 1) as u32,
                weight: 1,
            };
            Ok(ids.iter().map(neighbour).collect())
        })
        .collect()
}

/// Pairs each id of a weighted list with the weight that follows it. An id that
/// is not a node is an error, whose message this returns.
fn weighted_neighbours(entries: &[i64], node_count: u32) -> Result<Vec<Neighbour>, String> {
    let (pairs, _) = entries.as_chunks::<2>();
    pairs
        .iter()
        .map(|&[id, weight]| {
            if !(1..=i64::from(node_count)).contains(&id) {
                return Err(format!("expected a neighbour in 1..{node_count}, found {id}"));
            }
            Ok(Neighbour {
                node: (id - 1) as u32,
                weight,
            })
        })
        .collect()
}

/// The edges of a file, with each edge's lower end first.
#[derive(Debug, Default)]
struct PairedEdges {
    firsts: Vec<u32>,
    seconds: Vec<u32>,
    weights: Vec<i64>,
}

/// Pairs the two listings of each edge, and returns the edges in the order of
/// their lower ends.
fn pair_listings(input: &[u8], neighbours: &[Vec<Neighbour>]) -> Result<PairedEdges, ReadError> {
    let mut edges = PairedEdges::default();
    // The weights of the edges that a lower end has listed and the higher end
    // has not yet listed back, by their ends.
    let mut unpaired: HashMap<(u32, u32), Vec<i64>> = HashMap::new();
    for (node, listed) in (0_u32..).zip(neighbours) {
        for &Neighbour { node: other, weight } in listed {
            if other == node {
                let message = format!("node {} lists itself, but METIS has no self-loops", node + 1);
                return Err(node_error(input, node as usize, message));
            }
            if other > node {
                edges.firsts.push(node);
                edges.seconds.push(other);
                edges.weights.push(weight);
                unpaired.entry((node, other)).or_default().push(weight);
                continue;
            }
            let key = (other, node);
            let position = unpaired
                .get(&key)
                .and_then(|waiting| waiting.iter().position(|&listed| listed == weight));
            let Some(position) = position else {
                let message = format!(
                    "node {} lists {} with weight {weight}, but {} does not list it back",
                    node + 1,
                    other + 1,
                    other + 1
                );
                return Err(node_error(input, node as usize, message));
            };
            let waiting = unpaired.get_mut(&key).expect("the lower end listed this edge");
            waiting.swap_remove(position);
            if waiting.is_empty() {
                unpaired.remove(&key);
            }
        }
    }
    if let Some(&(lower, higher)) = unpaired.keys().min() {
        let message = format!(
            "node {} lists {}, but {} does not list it back",
            lower + 1,
            higher + 1,
            higher + 1
        );
        return Err(node_error(input, lower as usize, message));
    }
    Ok(edges)
}

/// Builds a layout error at the line of `node`, counted from zero.
fn node_error(input: &[u8], node: usize, message: String) -> ReadError {
    ReadError {
        line: node_line(input, node),
        kind: ReadErrorKind::Layout { message },
    }
}

/// Returns the number of the line of `node`, counted from zero, in a file that
/// the spec has accepted: the lines after the header that are not comments,
/// including blank ones, hold the nodes in order.
fn node_line(input: &[u8], node: usize) -> Option<usize> {
    let header = header_line(input, &COMMENTS)?;
    let text = str::from_utf8(input).expect("Iris accepted the input, so it is UTF-8");
    let is_comment = |line: &str| line.trim_start_matches(SEPARATORS).starts_with(COMMENTS);
    let numbered = text.split('\n').enumerate().skip(header);
    let mut node_lines = numbered.filter(|(_, line)| !is_comment(line));
    node_lines.nth(node).map(|(index, _)| index + 1)
}

/// Writes `graph` with a weight on each edge. `weights` has one weight per edge,
/// indexed by [`EdgeId`]. A refused graph writes nothing.
pub fn write(graph: &Graph, weights: &[i64], out: &mut impl io::Write) -> Result<(), WriteError> {
    check_weight_count(graph.edges(), weights)?;
    let incident = incident_edges(graph)?;
    writeln!(out, "{} {} 1", graph.node_count(), graph.edge_count())?;
    for edges in incident {
        let entries: Vec<String> = edges
            .iter()
            .map(|&(other, edge)| format!("{} {}", other.index() + 1, weights[edge.index()]))
            .collect();
        writeln!(out, "{}", entries.join(" "))?;
    }
    Ok(())
}

/// Writes `graph` with no weights, so that its edges read back with weight 1. A
/// refused graph writes nothing.
pub fn write_unweighted(graph: &Graph, out: &mut impl io::Write) -> Result<(), WriteError> {
    let incident = incident_edges(graph)?;
    writeln!(out, "{} {}", graph.node_count(), graph.edge_count())?;
    for edges in incident {
        let entries: Vec<String> = edges.iter().map(|(other, _)| (other.index() + 1).to_string()).collect();
        writeln!(out, "{}", entries.join(" "))?;
    }
    Ok(())
}

/// Returns, per node, the other end of each of its edges, with the edge, in edge
/// order. A self-loop is an error.
fn incident_edges(graph: &Graph) -> Result<Vec<Vec<(NodeId, EdgeId)>>, WriteError> {
    let mut incident = vec![Vec::new(); graph.node_count() as usize];
    for (index, &[first, second]) in (0_u32..).zip(graph.edges()) {
        let edge = EdgeId::new(index);
        if first == second {
            return Err(WriteError::SelfLoop { edge });
        }
        incident[first.index()].push((second, edge));
        incident[second.index()].push((first, edge));
    }
    Ok(incident)
}
