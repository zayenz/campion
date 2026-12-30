//! LLVM `.pbqpgraph` dumps, which `-pbqp-dump-graphs` writes in debug builds of
//! LLVM. Each file holds one PBQP graph of the register allocator:
//!
//! ```
//! use campion_pbqp::Instance;
//! use campion_pbqp::formats::pbqpgraph;
//!
//! let file = b"0 (GR32:%0): [ 0.000000e+00, 1.500000e+00 ]
//! 1 (GR32:%1): [ 2.500000e-01, INF ]
//!
//! 0 (GR32:%0) 2 rows / 1 (GR32:%1) 2 cols:
//! [ INF, 0.000000e+00 ]
//! [ 0.000000e+00, INF ]
//!
//! ";
//! let instance: Instance<i64> = pbqpgraph::read(file)?;
//! assert_eq!(instance.digits(), 6);
//! assert_eq!(instance.node(campion_pbqp::NodeId::new(0)).label(), Some("GR32:%0"));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! Every node becomes a model node in file order, with the register class and
//! virtual register of its line as its label. Node ids need not be dense, and
//! a node must come before its edges.
//!
//! # Cost types
//!
//! The dump's costs are floats, and `INF` is infinite. LLVM can also write
//! `-INF` and `nan`, which no PBQP cost can represent, so they are errors.
//!
//! - An `f64` target keeps the values of the file, and its instance has zero
//!   digits. [`read_with_digits`] ignores its argument for this target.
//! - An `i64` target stores each cost times 10 to the power of
//!   [`Instance::digits`], rounded to the nearest integer. That power is
//!   [`DEFAULT_DIGITS`](super::DEFAULT_DIGITS) with [`read`], and
//!   [`read_with_digits`] chooses it instead. LLVM gives a spill of a value
//!   with no weight the smallest normal float as its cost, and that rounds to
//!   zero at any scale.

use gecode_iris::{Data, Params, iris};

use super::cost::{CostFormat, check_target};
use super::{
    FileCost, FileNodes, ReadError, ReadErrorKind, SEPARATORS, data_lines, int_at, layout_error, whole_file_error, word,
};
use crate::{Instance, InstanceBuilder};

/// The name Iris gives the input in its messages.
const ORIGIN: &str = "pbqpgraph";

const INFINITY_TOKEN: &str = "INF";
const COST_SEPARATOR: char = ',';
const COSTS_START: char = '[';
const COSTS_END: char = ']';

/// The size from which [`pieces`] ends a piece at the next record. While Iris
/// reads, it holds about 1.5 times the bytes of its input.
const PIECE_BYTES: usize = 1 << 18;

/// Reads an instance. An `i64` target gets the default scale, as the
/// [module documentation](self#cost-types) describes.
///
/// `input` holds the file's bytes, already decompressed.
pub fn read<C: FileCost>(input: &[u8]) -> Result<Instance<C>, ReadError> {
    read_at_scale(input, None)
}

/// Reads an instance, with `digits` as the scale of an `i64` target.
///
/// Returns [`BuildError::Digits`](crate::BuildError::Digits) inside a
/// [`ReadError`] if `digits` is above 18 and the target is `i64`.
pub fn read_with_digits<C: FileCost>(input: &[u8], digits: u32) -> Result<Instance<C>, ReadError> {
    read_at_scale(input, Some(digits))
}

/// Reads the file piece by piece, because Iris keeps the text of every cost
/// until it returns, and a dump writes out every matrix in full.
///
/// Iris reports an error in the layout, wherever it is, before this module
/// reports any other. So Iris checks the remaining pieces after a record that
/// the model refuses, and an error in the layout is the one Iris finds in the
/// whole file. To find it, Iris reads that file again in one piece, so a
/// refused layout costs up to twice the time and the memory of a whole read.
fn read_at_scale<C: FileCost>(input: &[u8], requested_digits: Option<u32>) -> Result<Instance<C>, ReadError> {
    let spec = iris!(file = "formats/pbqpgraph.iris");
    let read_layout = |input: &[u8]| spec.read(input, ORIGIN, &Params::new());
    let file_layout_error =
        || layout_error(read_layout(input).expect_err("Iris accepts each piece of a file that it accepts"));

    let text = str::from_utf8(input).map_err(|_| file_layout_error())?;
    let mut records = Records::new(text, requested_digits);
    for piece in pieces(text) {
        let data = read_layout(piece.as_bytes()).map_err(|_| file_layout_error())?;
        records = records.and_then(|records| records.read_piece(&data));
    }
    records?.builder.build().map_err(whole_file_error)
}

/// Cuts a dump into pieces that hold whole records. The first line of a record
/// is the only one that does not start with [`COSTS_START`], so each cut comes
/// before such a line.
fn pieces(text: &str) -> impl Iterator<Item = &str> {
    let mut rest = text;
    std::iter::from_fn(move || {
        let (piece, after) = rest.split_at(first_piece_len(rest));
        rest = after;
        (!piece.is_empty()).then_some(piece)
    })
}

fn first_piece_len(text: &str) -> usize {
    let starts_record = |line: &str| {
        line.trim_start_matches(SEPARATORS)
            .starts_with(|first| first != COSTS_START)
    };
    let from = text.floor_char_boundary(PIECE_BYTES);
    text[from..]
        .match_indices('\n')
        .map(|(offset, _)| from + offset + 1)
        .find(|&end| text[end..].lines().next().is_some_and(starts_record))
        .unwrap_or(text.len())
}

/// Adds the records of a file to the model, in file order.
struct Records<'a, C> {
    /// The line numbers of the lines still to read. Iris has checked that each
    /// record has its lines, so this runs out only in step with the data.
    lines: Box<dyn Iterator<Item = usize> + 'a>,
    digits: u32,
    builder: InstanceBuilder<C>,
    nodes: FileNodes,
}

impl<'a, C: FileCost> Records<'a, C> {
    fn new(text: &'a str, requested_digits: Option<u32>) -> Result<Self, ReadError> {
        check_target::<C>(CostFormat::Float)?;
        let digits = C::target_digits(CostFormat::Float, requested_digits);
        Ok(Self {
            lines: Box::new(data_lines(text, None)),
            digits,
            builder: C::builder(digits).map_err(whole_file_error)?,
            nodes: FileNodes::default(),
        })
    }

    /// Adds the records that Iris read from the next piece of the file.
    fn read_piece(mut self, data: &Data) -> Result<Self, ReadError> {
        let records = data
            .value("source", &[])
            .and_then(|value| value.size())
            .expect("the spec defines a source for every record");
        for index in 0..records {
            let line = self.lines.next();
            match int_at(data, "rows", index) {
                0 => self.read_node(data, index).map_err(|kind| ReadError { line, kind })?,
                rows => self.read_edge(data, index, rows, line)?,
            }
        }
        Ok(self)
    }

    fn read_node(&mut self, data: &Data, index: usize) -> Result<(), ReadErrorKind> {
        let costs = parse_costs(word(data, "costs", &[index]), self.digits)?;
        let node = self.builder.add_node(costs).map_err(ReadErrorKind::Build)?;
        let label = word(data, "label", &[index]).to_owned();
        self.builder.label_node(node, label).map_err(ReadErrorKind::Build)?;
        self.nodes.insert(int_at(data, "source", index) as u64, node)
    }

    fn read_edge(
        &mut self,
        data: &Data,
        index: usize,
        rows: usize,
        header_line: Option<usize>,
    ) -> Result<(), ReadError> {
        let cols = int_at(data, "cols", index);
        let costs = self.read_rows(data, index, rows, cols)?;
        self.add_edge(data, index, rows, cols, costs).map_err(|kind| ReadError {
            line: header_line,
            kind,
        })
    }

    /// Reads the rows of an edge in row-major order, each on its own line.
    fn read_rows(&mut self, data: &Data, index: usize, rows: usize, cols: usize) -> Result<Vec<C>, ReadError> {
        let mut costs = Vec::new();
        for row in 0..rows {
            let line = self.lines.next();
            let text = word(data, "edge_row", &[index, row]);
            costs.extend(parse_row::<C>(text, cols, self.digits).map_err(|kind| ReadError { line, kind })?);
        }
        Ok(costs)
    }

    fn add_edge(
        &mut self,
        data: &Data,
        index: usize,
        rows: usize,
        cols: usize,
        costs: Vec<C>,
    ) -> Result<(), ReadErrorKind> {
        let source = self.nodes.get(int_at(data, "source", index) as u64)?;
        let target = self.nodes.get(int_at(data, "target", index) as u64)?;
        let matrix = self
            .builder
            .add_matrix(rows, cols, costs)
            .map_err(ReadErrorKind::Build)?;
        self.builder
            .add_edge(source, target, matrix)
            .map_err(ReadErrorKind::Build)?;
        Ok(())
    }
}

fn parse_row<C: FileCost>(text: &str, cols: usize, digits: u32) -> Result<Vec<C>, ReadErrorKind> {
    let costs = parse_costs(text, digits)?;
    if costs.len() != cols {
        return Err(ReadErrorKind::Layout {
            message: format!("a matrix row has {} costs but the edge has {cols} columns", costs.len()),
        });
    }
    Ok(costs)
}

/// Parses what follows the opening bracket of a cost list: `c0, c1, ... ]`.
fn parse_costs<C: FileCost>(text: &str, digits: u32) -> Result<Vec<C>, ReadErrorKind> {
    let list = text.strip_suffix(COSTS_END).ok_or_else(|| ReadErrorKind::Layout {
        message: format!("the cost list '{text}' has no closing bracket"),
    })?;
    list.split(COST_SEPARATOR)
        .map(|token| parse_cost(token.trim(), digits))
        .collect()
}

fn parse_cost<C: FileCost>(token: &str, digits: u32) -> Result<C, ReadErrorKind> {
    if token == INFINITY_TOKEN {
        return Ok(C::INFINITY);
    }
    C::parse_finite(token, CostFormat::Float, digits)
}
