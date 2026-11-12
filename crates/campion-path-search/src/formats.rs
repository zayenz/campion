//! Campion's `p ratio` file form: a directed graph with a weight and a transit time per
//! arc, which [`min_ratio_cycle`](crate::min_ratio_cycle) takes.
//!
//! ```
//! use campion_graph::{EdgeId, NodeId};
//! use campion_path_search::formats;
//! use campion_path_search::min_ratio_cycle::Instance;
//!
//! let file = b"c A cycle of weight 3 over time 4.
//! p ratio 2 2
//! a 1 2 1 3
//! a 2 1 2 1
//! ";
//! let read = formats::read(file)?;
//! assert_eq!(read.graph.ends(EdgeId::new(1)), [NodeId::new(1), NodeId::new(0)]);
//! assert_eq!((read.weights.as_slice(), read.times.as_slice()), ([1, 2].as_slice(), [3, 1].as_slice()));
//!
//! let mut written = Vec::new();
//! formats::write(&Instance::new(&read.graph, &read.weights, &read.times)?, &mut written)?;
//! assert_eq!(formats::read(&written)?, read);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! DIMACS has no form with two numbers per arc, so Campion defines this one after the
//! DIMACS `p sp` form, and `formats/ratio.iris` in the crate is the reader spec for its
//! layout. A file has a `p ratio NODES ARCS` line, then one `a SOURCE TARGET WEIGHT TIME`
//! line per arc. The `i`-th `a` line becomes edge `i` of a [`Digraph`]. Weights are `i64`
//! integers that may be negative, and times `i64` integers that may not. Ids count from 1,
//! lines that start with `c` are comments, and parallel arcs and self-loops are kept, as
//! in [`campion_graph::formats::sp`]. The node count is at most 2²⁸ and the arc count at
//! most 2³¹ − 1.
//!
//! A [`ReadError`] has the line at fault: Iris reports a line that breaks the layout, and a
//! wrong arc count is reported at the `p` line. A file may hold weights and times that
//! [`Instance::new`](crate::min_ratio_cycle::Instance::new) refuses, such as a cycle of
//! zero total time, because that is a matter of the problem rather than the form.

use std::io;

use campion_graph::Digraph;
use campion_graph::formats::{ReadError, ReadErrorKind};
use gecode_iris::{Data, Failure, Params, iris};

use crate::min_ratio_cycle::Instance;

/// The name Iris gives the input in its messages.
const ORIGIN: &str = "campion-ratio";

/// The bytes that separate tokens in Iris.
const SEPARATORS: [char; 6] = [' ', '\t', '\n', '\r', '\x0b', '\x0c'];

/// A directed graph with a weight and a time per edge, each indexed by
/// [`EdgeId`](campion_graph::EdgeId).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimedDigraph {
    pub graph: Digraph,
    pub weights: Vec<i64>,
    pub times: Vec<i64>,
}

/// Reads a graph, as the [module documentation](self) describes.
///
/// `input` holds the file's bytes, already decompressed.
pub fn read(input: &[u8]) -> Result<TimedDigraph, ReadError> {
    let spec = iris!(file = "formats/ratio.iris");
    let data = spec.read(input, ORIGIN, &Params::new()).map_err(layout_error)?;
    let weights = column(&data, "weight").to_vec();
    let declared = data.int("edge_count").expect("the spec defines the edge count") as usize;
    if weights.len() != declared {
        let kind = ReadErrorKind::EdgeCount {
            declared,
            found: weights.len(),
        };
        return Err(at_problem_line(input, kind));
    }
    let node_count = data.int("node_count").expect("the spec defines the node count") as u32;
    let graph = Digraph::from_edges(node_count, &node_indices(&data, "tail"), &node_indices(&data, "head"))
        .map_err(|error| at_problem_line(input, ReadErrorKind::Build(error)))?;
    let times = column(&data, "time").to_vec();
    Ok(TimedDigraph { graph, weights, times })
}

/// Writes the digraph, weights and times of `instance`, which has validated them.
pub fn write(instance: &Instance<'_>, out: &mut impl io::Write) -> io::Result<()> {
    let graph = instance.graph();
    writeln!(out, "p ratio {} {}", graph.node_count(), graph.edge_count())?;
    let arcs = graph.edges().iter().zip(instance.weights()).zip(instance.times());
    for ((&[tail, head], weight), time) in arcs {
        writeln!(out, "a {} {} {weight} {time}", tail.index() + 1, head.index() + 1)?;
    }
    Ok(())
}

/// Maps an Iris failure to an error. Only language errors have a position.
fn layout_error(failure: Failure) -> ReadError {
    let (line, message) = match &failure {
        Failure::Language(error) => (
            error.input_location().and_then(|location| location.line),
            error.message().to_owned(),
        ),
        other => (None, other.to_string()),
    };
    ReadError {
        line,
        kind: ReadErrorKind::Layout { message },
    }
}

/// Places `kind` at the `p` line of a file that Iris has accepted: its first line that is
/// neither blank nor a comment. Iris data has no positions, so this finds the line.
fn at_problem_line(input: &[u8], kind: ReadErrorKind) -> ReadError {
    let text = str::from_utf8(input).expect("Iris accepted the input, so it is UTF-8");
    let line = text.split('\n').position(|line| {
        let line = line.trim_start_matches(SEPARATORS);
        !line.is_empty() && !line.starts_with('c')
    });
    ReadError {
        line: line.map(|index| index + 1),
        kind,
    }
}

fn column<'a>(data: &'a Data, name: &str) -> &'a [i64] {
    data.ints(name, &[])
        .expect("the spec defines this integer for every arc")
}

/// Converts the file ids of the column `name`, which the spec has checked, to zero-based
/// node indices.
fn node_indices(data: &Data, name: &str) -> Vec<u32> {
    column(data, name).iter().map(|&id| (id - 1) as u32).collect()
}
