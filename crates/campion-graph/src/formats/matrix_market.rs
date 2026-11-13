//! The Matrix Market coordinate format, read as the adjacency matrix of a graph:
//!
//! ```
//! use campion_graph::formats::matrix_market;
//! use campion_graph::{EdgeId, NodeId};
//!
//! let file = b"%%MatrixMarket matrix coordinate integer symmetric
//! % A triangle, stored as its lower triangle.
//! 3 3 3
//! 2 1 5
//! 3 1 -2
//! 3 2 4
//! ";
//! let read = matrix_market::read_weighted(file)?;
//! assert_eq!(read.graph.ends(EdgeId::new(1)), [NodeId::new(2), NodeId::new(0)]);
//! assert_eq!(read.weights, [5, -2, 4]);
//! assert_eq!(matrix_market::read(file)?, read.graph);
//!
//! let mut written = Vec::new();
//! matrix_market::write(&read.graph, &read.weights, &mut written)?;
//! assert_eq!(matrix_market::read_weighted(&written)?, read);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! A file starts with a `%%MatrixMarket matrix coordinate FIELD SYMMETRY`
//! banner, whose words may be in any case, then a `ROWS COLUMNS ENTRIES` line,
//! then one `ROW COLUMN [VALUE]` line per entry. The matrix must be square, and
//! each entry becomes one edge between its row and its column. Ids count from
//! one in a file and from zero in a [`Graph`], so row 1 is node 0.
//! The `i`-th entry becomes edge `i`, with the row as its first end. Diagonal
//! entries are self-loops, and an entry that repeats is a parallel edge.
//!
//! # Banner
//!
//! The field says what an entry holds: nothing for `pattern`, an `i64` for
//! `integer`, a number for `real` and two for `complex`. The symmetry is
//! `general`, where each entry is an edge, or `symmetric`, where the file stores
//! only the lower triangle, so that a row below its column is an error. Other
//! symmetries and the dense `array` layout are errors at the banner.
//!
//! # Reading
//!
//! [`read`] ignores the values, so it takes any field. [`read_weighted`] takes
//! the `integer` field only, and an edge weighs its entry's value.
//!
//! Lines after the banner that start with `%` are comments, and they and blank
//! lines may come anywhere after it. A comment cannot follow data on a line.
//!
//! A file whose entries differ in number from its size line is
//! [`EdgeCount`](super::ReadErrorKind::EdgeCount), at that line. Other mistakes
//! are [`Layout`](super::ReadErrorKind::Layout), at the line that holds them. As
//! in the [DIMACS reader](super::edge#reading), a file may declare at most 2^28
//! nodes.
//!
//! # Writing
//!
//! [`write()`] writes an `integer` field, and [`write_unweighted`] a `pattern`
//! field. Both write a `general` matrix with one entry per edge, keeping edge
//! order and the order of each edge's ends, so reading returns an equal graph.

use std::io;

use gecode_iris::{Data, Params, iris};

use super::edge::WeightedGraph;
use super::{ReadError, ReadErrorKind, WriteError, check_weight_count, column, int, layout_error, node_indices};
use crate::Graph;

/// The name Iris gives the input in its messages.
const ORIGIN: &str = "matrix-market";

/// What starts a comment line, after the banner.
const COMMENTS: [char; 1] = ['%'];

/// The fields that the reader takes, in lower case.
const FIELDS: [&str; 4] = ["pattern", "integer", "real", "complex"];

/// The symmetries that the reader takes, in lower case.
const SYMMETRIES: [&str; 2] = ["general", "symmetric"];

/// Reads a graph, ignoring any values, as the [module
/// documentation](self#reading) describes.
///
/// `input` holds the file's bytes, already decompressed.
pub fn read(input: &[u8]) -> Result<Graph, ReadError> {
    let banner = read_banner(input)?;
    Ok(read_entries(input, &banner)?.graph)
}

/// Reads a graph with an `integer` field, and its edge weights, as the [module
/// documentation](self#reading) describes.
///
/// `input` holds the file's bytes, already decompressed.
pub fn read_weighted(input: &[u8]) -> Result<WeightedGraph, ReadError> {
    let banner = read_banner(input)?;
    if banner.field != "integer" {
        let message = format!("weights need an `integer` field, not `{}`", banner.field);
        return Err(banner_error(message));
    }
    read_entries(input, &banner)
}

/// The words of a banner that the reader takes, in lower case.
struct Banner {
    field: &'static str,
    symmetry: &'static str,
}

/// Reads the banner on the first line of `input`.
fn read_banner(input: &[u8]) -> Result<Banner, ReadError> {
    let first_line = input.split(|&byte| byte == b'\n').next().unwrap_or_default();
    let words: Vec<String> = String::from_utf8_lossy(first_line)
        .split_whitespace()
        .map(str::to_ascii_lowercase)
        .collect();
    let [banner, object, layout, field, symmetry] = words.as_slice() else {
        return Err(banner_error(
            "expected a `%%MatrixMarket matrix coordinate FIELD SYMMETRY` banner".to_owned(),
        ));
    };
    if banner != "%%matrixmarket" || object != "matrix" {
        return Err(banner_error("expected a `%%MatrixMarket matrix` banner".to_owned()));
    }
    if layout != "coordinate" {
        return Err(banner_error(format!(
            "expected the `coordinate` layout, not `{layout}`"
        )));
    }
    let field = FIELDS
        .into_iter()
        .find(|&known| known == field)
        .ok_or_else(|| banner_error(format!("expected a field of {}, not `{field}`", FIELDS.join(", "))))?;
    let symmetry = SYMMETRIES.into_iter().find(|&known| known == symmetry).ok_or_else(|| {
        banner_error(format!(
            "expected a symmetry of {}, not `{symmetry}`",
            SYMMETRIES.join(", ")
        ))
    })?;
    Ok(Banner { field, symmetry })
}

fn banner_error(message: String) -> ReadError {
    ReadError {
        line: Some(1),
        kind: ReadErrorKind::Layout { message },
    }
}

/// Reads the entries that follow `banner`. Fields other than `integer` give
/// each edge weight 1.
fn read_entries(input: &[u8], banner: &Banner) -> Result<WeightedGraph, ReadError> {
    let spec = iris!(file = "formats/matrix_market.iris");
    let mut params = Params::new();
    params.set("field", banner.field);
    params.set("symmetry", banner.symmetry);
    let data = spec.read(input, ORIGIN, &params).map_err(layout_error)?;

    let weights = column(&data, "value");
    check_entry_count(input, &data, weights.len())?;
    let rows = node_indices(column(&data, "row"));
    let columns = node_indices(column(&data, "column"));
    let graph = Graph::from_edges(int(&data, "row_count") as u32, &rows, &columns)
        .map_err(|error| at_size_line(input, ReadErrorKind::Build(error)))?;
    Ok(WeightedGraph {
        graph,
        weights: weights.to_vec(),
    })
}

/// Compares the entries found in a file with the count on its size line.
fn check_entry_count(input: &[u8], data: &Data, found: usize) -> Result<(), ReadError> {
    let declared = int(data, "entry_count") as usize;
    if found == declared {
        return Ok(());
    }
    Err(at_size_line(input, ReadErrorKind::EdgeCount { declared, found }))
}

fn at_size_line(input: &[u8], kind: ReadErrorKind) -> ReadError {
    ReadError {
        line: super::header_line(input, &COMMENTS),
        kind,
    }
}

/// Writes `graph` as an `integer` matrix with one entry per edge. `weights` has
/// one weight per edge, indexed by [`EdgeId`](crate::EdgeId). A refused graph
/// writes nothing.
pub fn write(graph: &Graph, weights: &[i64], out: &mut impl io::Write) -> Result<(), WriteError> {
    let edges = graph.edges();
    check_weight_count(edges, weights)?;
    write_header(graph, "integer", out)?;
    for ([row, column], weight) in edges.iter().zip(weights) {
        writeln!(out, "{} {} {weight}", row.index() + 1, column.index() + 1)?;
    }
    Ok(())
}

/// Writes `graph` as a `pattern` matrix with one entry per edge.
pub fn write_unweighted(graph: &Graph, out: &mut impl io::Write) -> io::Result<()> {
    write_header(graph, "pattern", out)?;
    for [row, column] in graph.edges() {
        writeln!(out, "{} {}", row.index() + 1, column.index() + 1)?;
    }
    Ok(())
}

fn write_header(graph: &Graph, field: &str, out: &mut impl io::Write) -> io::Result<()> {
    let nodes = graph.node_count();
    writeln!(out, "%%MatrixMarket matrix coordinate {field} general")?;
    writeln!(out, "{nodes} {nodes} {}", graph.edge_count())
}
