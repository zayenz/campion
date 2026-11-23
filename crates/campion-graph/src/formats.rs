//! Reading and writing instance files.
//!
//! Each submodule is one file format, and all of them share [`ReadError`] and
//! [`WriteError`]. Readers take the bytes of a file, already decompressed.
//!
//! The DIMACS forms differ in what their arcs carry, so the `p` line says what a
//! file holds, whatever its extension. [`read`] follows it for the graph forms, and
//! [`cnf`] reads the 2-SAT formulas of `p cnf` files:
//!
//! ```
//! use campion_graph::formats::{self, Instance};
//!
//! let file = b"p sp 2 1\na 1 2 7\n";
//! let Instance::ShortestPath(read) = formats::read(file)? else {
//!     panic!("the p line says sp");
//! };
//! assert_eq!(read.weights, [7]);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # Graph layouts
//!
//! [`read_graph`] reads an undirected graph from a `p edge` or `p col` file, a
//! PACE `.gr` file or the layouts that public graph collections use, and
//! [`read_weighted_graph`] reads its edge weights too. Content decides first,
//! and the file's suffix, as the runner passes it, decides otherwise, because a
//! METIS file and an edge list can look alike:
//!
//! | The file                                | Its layout              | Its weights                  |
//! |-----------------------------------------|-------------------------|------------------------------|
//! | has a `p tw` or `p td` line first       | PACE, by [`pace_gr`]    | none                         |
//! | has another `p` line first              | DIMACS, by [`edge`]     | each edge's cost, or 1       |
//! | starts with a `%%MatrixMarket` banner   | [`matrix_market`]       | the `integer` field's values |
//! | ends in `.txt`, `.edges`, `.el`, `.tsv` | [`edge_list`]           | none                         |
//! | ends in `.graph` or `.metis`            | [`metis`]               | each edge's weight, or 1     |
//! | ends in `.mtx`                          | [`matrix_market`]       | the `integer` field's values |
//!
//! Any other file is an [`AmbiguousLayout`](ReadErrorKind::AmbiguousLayout)
//! error. [`read_weighted_graph`] refuses a layout without weights as a
//! [`Layout`](ReadErrorKind::Layout) error with no line, rather than give each
//! edge weight 1, and a Matrix Market file of another field as its reader does:
//!
//! ```
//! use campion_graph::formats;
//!
//! let graph = formats::read_graph("txt", b"# SNAP style\n10 20\n20 30\n")?;
//! assert_eq!((graph.node_count(), graph.edge_count()), (3, 2));
//!
//! let banner = b"%%MatrixMarket matrix coordinate pattern general\n2 2 1\n2 1\n";
//! assert_eq!(formats::read_graph("txt", banner)?.edge_count(), 1);
//!
//! assert!(formats::read_graph("dat", b"10 20\n").is_err());
//!
//! let weighted = formats::read_weighted_graph("dimacs", b"p edge 2 1\ne 1 2 7\n")?;
//! assert_eq!(weighted.weights, [7]);
//! assert!(formats::read_weighted_graph("txt", b"10 20\n").is_err());
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::io;

use gecode_iris::{Data, Failure};

use crate::two_sat::FormulaError;
use crate::{Digraph, EdgeId, Graph, GraphError, NodeId};

pub mod asn;
pub mod cnf;
pub mod edge;
pub mod edge_list;
pub mod matrix_market;
pub mod max;
pub mod metis;
pub mod min;
pub mod pace_gr;
pub mod pace_td;
pub mod sp;

/// The bytes that separate tokens in Iris.
const SEPARATORS: [char; 6] = [' ', '\t', '\n', '\r', '\x0b', '\x0c'];

/// What starts a comment line in the DIMACS formats.
const DIMACS_COMMENTS: [char; 1] = ['c'];

/// What starts a Matrix Market file.
const MATRIX_MARKET_BANNER: &[u8] = b"%%MatrixMarket";

/// An instance in any of the DIMACS forms, from [`read`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Instance {
    /// A `p edge` or `p col` file.
    Edge(edge::WeightedGraph),
    /// A `p asn` file.
    Assignment(asn::Assignment),
    /// A `p max` file.
    MaxFlow(max::FlowNetwork),
    /// A `p min` file.
    MinCostFlow(min::CostNetwork),
    /// A `p sp` file.
    ShortestPath(sp::WeightedDigraph),
}

/// Reads a DIMACS file with the reader its `p` line names.
///
/// `input` holds the file's bytes, already decompressed. A file that does not
/// start with a `p` line naming one of the forms is a
/// [`Layout`](ReadErrorKind::Layout) error at the line that should have it.
pub fn read(input: &[u8]) -> Result<Instance, ReadError> {
    let text = String::from_utf8_lossy(input);
    let first_line = data_lines(&text, &DIMACS_COMMENTS).next();
    match first_line.and_then(|(_, line)| problem_of(line)) {
        Some("edge" | "col") => edge::read(input).map(Instance::Edge),
        Some("asn") => asn::read(input).map(Instance::Assignment),
        Some("max") => max::read(input).map(Instance::MaxFlow),
        Some("min") => min::read(input).map(Instance::MinCostFlow),
        Some("sp") => sp::read(input).map(Instance::ShortestPath),
        _ => Err(ReadError {
            line: Some(first_line.map_or(text.split('\n').count(), |(line, _)| line)),
            kind: ReadErrorKind::Layout {
                message: "expected a `p` line for edge, col, asn, max, min or sp".to_owned(),
            },
        }),
    }
}

/// Reads an undirected graph in the layout that the [table](self#graph-layouts)
/// gives for its content and `suffix`, the file's extension without the dot.
///
/// `input` holds the file's bytes, already decompressed. Any weights are
/// ignored.
pub fn read_graph(suffix: &str, input: &[u8]) -> Result<Graph, ReadError> {
    match graph_layout(suffix, input)? {
        GraphLayout::Pace => pace_gr::read(input),
        GraphLayout::Dimacs => Ok(edge::read(input)?.graph),
        GraphLayout::MatrixMarket => matrix_market::read(input),
        GraphLayout::EdgeList => Ok(edge_list::read(input)?.graph),
        GraphLayout::Metis => Ok(metis::read(input)?.graph),
    }
}

/// Reads an undirected graph and its edge weights in the layout that the
/// [table](self#graph-layouts) gives for its content and `suffix`, the file's
/// extension without the dot.
///
/// `input` holds the file's bytes, already decompressed. A PACE file or an edge
/// list has no weights, so it is a [`Layout`](ReadErrorKind::Layout) error with
/// no line.
pub fn read_weighted_graph(suffix: &str, input: &[u8]) -> Result<edge::WeightedGraph, ReadError> {
    let unweighted = |layout: &str| ReadError {
        line: None,
        kind: ReadErrorKind::Layout {
            message: format!("{layout} files carry no weights"),
        },
    };
    match graph_layout(suffix, input)? {
        GraphLayout::Pace => Err(unweighted("PACE")),
        GraphLayout::Dimacs => edge::read(input),
        GraphLayout::MatrixMarket => matrix_market::read_weighted(input),
        GraphLayout::EdgeList => Err(unweighted("edge list")),
        GraphLayout::Metis => metis::read(input),
    }
}

/// A row of the [table](self#graph-layouts) of graph layouts.
enum GraphLayout {
    Pace,
    Dimacs,
    MatrixMarket,
    EdgeList,
    Metis,
}

/// Tells the layout of a graph file by the [table](self#graph-layouts).
fn graph_layout(suffix: &str, input: &[u8]) -> Result<GraphLayout, ReadError> {
    let text = String::from_utf8_lossy(input);
    let first_line = data_lines(&text, &DIMACS_COMMENTS).next();
    match first_line.and_then(|(_, line)| problem_of(line)) {
        Some("tw" | "td") => return Ok(GraphLayout::Pace),
        Some(_) => return Ok(GraphLayout::Dimacs),
        None => {}
    }
    if input.starts_with(MATRIX_MARKET_BANNER) {
        return Ok(GraphLayout::MatrixMarket);
    }
    match suffix {
        "txt" | "edges" | "el" | "tsv" => Ok(GraphLayout::EdgeList),
        "graph" | "metis" => Ok(GraphLayout::Metis),
        "mtx" => Ok(GraphLayout::MatrixMarket),
        _ => Err(ReadError {
            line: None,
            kind: ReadErrorKind::AmbiguousLayout {
                suffix: suffix.to_owned(),
            },
        }),
    }
}

/// Returns the problem that a DIMACS file's `p` line names, such as `edge` or `sp`, or
/// `None` if the file's first line that is neither blank nor a comment is not a `p` line.
///
/// `input` holds the file's bytes, already decompressed. It lets a reader that takes
/// several DIMACS forms and other layouts choose one without reading the file twice:
///
/// ```
/// use campion_graph::formats;
///
/// assert_eq!(formats::dimacs_problem(b"c arcs\np sp 2 1\na 1 2 0\n").as_deref(), Some("sp"));
/// assert_eq!(formats::dimacs_problem(b"# an edge list\n1 2\n"), None);
/// ```
pub fn dimacs_problem(input: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(input);
    let (_, line) = data_lines(&text, &DIMACS_COMMENTS).next()?;
    problem_of(line).map(str::to_owned)
}

/// Returns the problem that a `p` line names, or `None` for any other line.
fn problem_of(line: &str) -> Option<&str> {
    let mut tokens = line.split(SEPARATORS).filter(|token| !token.is_empty());
    tokens.next().filter(|&token| token == "p")?;
    tokens.next()
}

/// The reason a file could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadError {
    /// The line of the file, counted from one. It is `None` for a problem with
    /// the file as a whole.
    pub line: Option<usize>,
    /// What went wrong.
    pub kind: ReadErrorKind,
}

/// What went wrong while reading a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadErrorKind {
    /// The file does not have the layout of the format.
    Layout { message: String },
    /// The file does not have the number of edges its `p` line declares.
    EdgeCount { declared: usize, found: usize },
    /// The graph refused the file's edges.
    Build(GraphError),
    /// Clause `clause` of a `p cnf` file, counted from one, has `literals`, as the file
    /// writes them, but a 2-SAT formula takes one or two.
    ClauseLength { clause: usize, literals: Vec<i64> },
    /// The formula refused the file's clauses.
    Formula(FormulaError),
    /// [`read_graph`] or [`read_weighted_graph`] cannot tell the layout of a
    /// file with this suffix and neither a `p` line nor a Matrix Market banner.
    AmbiguousLayout { suffix: String },
}

impl Display for ReadError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        if let Some(line) = self.line {
            write!(formatter, "line {line}: ")?;
        }
        write!(formatter, "{}", self.kind)
    }
}

impl Display for ReadErrorKind {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Layout { message } => write!(formatter, "{message}"),
            Self::EdgeCount { declared, found } => {
                write!(formatter, "the file declares {declared} edges but has {found}")
            }
            Self::Build(error) => write!(formatter, "{error}"),
            Self::ClauseLength { clause, literals } => {
                let written: Vec<String> = literals.iter().map(i64::to_string).chain(["0".to_owned()]).collect();
                write!(
                    formatter,
                    "clause {clause}, `{}`, has {} literals, but 2-SAT takes one or two",
                    written.join(" "),
                    literals.len()
                )
            }
            Self::Formula(error) => write!(formatter, "{error}"),
            Self::AmbiguousLayout { suffix } => write!(
                formatter,
                "cannot tell the layout of a `.{suffix}` file without a `p` line or a Matrix Market banner"
            ),
        }
    }
}

impl Error for ReadError {}

/// The reason a writer refused a graph or could not finish.
#[derive(Debug)]
pub enum WriteError {
    /// The weights do not pair up with the edges.
    WeightCount { edges: usize, weights: usize },
    /// The supplies do not pair up with the nodes.
    SupplyCount { nodes: usize, supplies: usize },
    /// The source and sink are not two different nodes of the graph.
    Terminals { source: NodeId, sink: NodeId },
    /// `edge` has a capacity below zero.
    NegativeCapacity { edge: EdgeId },
    /// `edge` has a lower bound below zero.
    NegativeLowerBound { edge: EdgeId },
    /// `edge` does not run from the left side to the right.
    EdgeDirection { edge: EdgeId },
    /// `edge` is a self-loop, which the format cannot hold.
    SelfLoop { edge: EdgeId },
    /// The output failed.
    Io(io::Error),
}

impl Display for WriteError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::WeightCount { edges, weights } => {
                write!(formatter, "{weights} weights do not pair up with {edges} edges")
            }
            Self::SupplyCount { nodes, supplies } => {
                write!(formatter, "{supplies} supplies do not pair up with {nodes} nodes")
            }
            Self::Terminals { source, sink } => {
                let (source, sink) = (source.index(), sink.index());
                write!(
                    formatter,
                    "source {source} and sink {sink} are not two nodes of the graph"
                )
            }
            Self::NegativeCapacity { edge } => write!(formatter, "edge {} has a negative capacity", edge.index()),
            Self::NegativeLowerBound { edge } => {
                write!(formatter, "edge {} has a negative lower bound", edge.index())
            }
            Self::EdgeDirection { edge } => {
                write!(
                    formatter,
                    "edge {} does not run from the left side to the right",
                    edge.index()
                )
            }
            Self::SelfLoop { edge } => write!(formatter, "edge {} is a self-loop", edge.index()),
            Self::Io(error) => write!(formatter, "{error}"),
        }
    }
}

impl Error for WriteError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            _ => None,
        }
    }
}

impl From<io::Error> for WriteError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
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

/// Returns the lines that are neither blank nor a comment, which starts with
/// one of `comments`, each with its number, counted from one, and without its
/// indent.
fn data_lines<'a>(text: &'a str, comments: &'a [char]) -> impl Iterator<Item = (usize, &'a str)> {
    let numbered = text.split('\n').enumerate();
    numbered
        .map(|(index, line)| (index + 1, line.trim_start_matches(SEPARATORS)))
        .filter(move |(_, line)| !line.is_empty() && !line.starts_with(comments))
}

/// Returns the number of the first line that is neither blank nor a comment,
/// which starts with one of `comments`.
fn header_line(input: &[u8], comments: &[char]) -> Option<usize> {
    let text = String::from_utf8_lossy(input);
    data_lines(&text, comments).next().map(|(line, _)| line)
}

/// Returns the number of the data line at `index`, where the `p` line has index
/// 0. Iris data has no positions, so this finds a line of a file that Iris has
/// accepted, where each statement of a spec reads one line.
fn data_line(input: &[u8], index: usize) -> Option<usize> {
    let text = str::from_utf8(input).expect("Iris accepted the input, so it is UTF-8");
    data_lines(text, &DIMACS_COMMENTS).nth(index).map(|(line, _)| line)
}

fn at_problem_line(input: &[u8], kind: ReadErrorKind) -> ReadError {
    ReadError {
        line: data_line(input, 0),
        kind,
    }
}

/// Builds a layout error at the line of `row`, which follows the `p` line.
fn row_error(input: &[u8], row: usize, message: String) -> ReadError {
    ReadError {
        line: data_line(input, row + 1),
        kind: ReadErrorKind::Layout { message },
    }
}

/// Compares the edges found in a file with the count on its `p` line.
fn check_edge_count(input: &[u8], data: &Data, found: usize) -> Result<(), ReadError> {
    let declared = int(data, "edge_count") as usize;
    if found == declared {
        return Ok(());
    }
    Err(at_problem_line(input, ReadErrorKind::EdgeCount { declared, found }))
}

/// Builds the directed graph of a file whose arcs are in the `tail` and `head`
/// columns, and returns it with the arcs' `values` column.
fn read_arcs(input: &[u8], data: &Data, values: &str) -> Result<(Digraph, Vec<i64>), ReadError> {
    let values = column(data, values);
    check_edge_count(input, data, values.len())?;
    let tails = node_indices(column(data, "tail"));
    let heads = node_indices(column(data, "head"));
    let graph = Digraph::from_edges(int(data, "node_count") as u32, &tails, &heads)
        .map_err(|error| at_problem_line(input, ReadErrorKind::Build(error)))?;
    Ok((graph, values.to_vec()))
}

fn int(data: &Data, name: &str) -> i64 {
    data.int(name).expect("the spec defines this integer")
}

fn column<'a>(data: &'a Data, name: &str) -> &'a [i64] {
    data.ints(name, &[])
        .expect("the spec defines this integer for every line")
}

/// Converts file ids, which the spec has checked, to zero-based node indices.
fn node_indices(ids: &[i64]) -> Vec<u32> {
    ids.iter().map(|&id| (id - 1) as u32).collect()
}

/// Reads the node that the spec's integer `name` holds as a file id.
fn node(data: &Data, name: &str) -> NodeId {
    NodeId::new((int(data, name) - 1) as u32)
}

fn check_weight_count(edges: &[[NodeId; 2]], weights: &[i64]) -> Result<(), WriteError> {
    if weights.len() == edges.len() {
        return Ok(());
    }
    Err(WriteError::WeightCount {
        edges: edges.len(),
        weights: weights.len(),
    })
}

/// Writes one `a FIRST SECOND VALUE` line per edge.
fn write_arcs(edges: &[[NodeId; 2]], values: &[i64], out: &mut impl io::Write) -> io::Result<()> {
    for ([first, second], value) in edges.iter().zip(values) {
        writeln!(out, "a {} {} {value}", first.index() + 1, second.index() + 1)?;
    }
    Ok(())
}
