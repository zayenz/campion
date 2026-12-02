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
use super::{FileCost, FileNodes, ReadError, ReadErrorKind, data_lines, int_at, layout_error, whole_file_error, word};
use crate::{Instance, InstanceBuilder};

/// The name Iris gives the input in its messages.
const ORIGIN: &str = "pbqpgraph";

const INFINITY_TOKEN: &str = "INF";
const COST_SEPARATOR: char = ',';
const COSTS_END: char = ']';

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

fn read_at_scale<C: FileCost>(input: &[u8], requested_digits: Option<u32>) -> Result<Instance<C>, ReadError> {
    let spec = iris!(file = "formats/pbqpgraph.iris");
    let data = spec.read(input, ORIGIN, &Params::new()).map_err(layout_error)?;

    check_target::<C>(CostFormat::Float)?;
    let digits = C::target_digits(CostFormat::Float, requested_digits);
    let mut records = Records {
        data: &data,
        lines: data_lines(input, None).into_iter(),
        digits,
        builder: C::builder(digits).map_err(whole_file_error)?,
        nodes: FileNodes::default(),
    };
    records.read_all()?;
    records.builder.build().map_err(whole_file_error)
}

/// Walks the records of a file that Iris has accepted, in file order.
struct Records<'a, C> {
    data: &'a Data,
    /// The line numbers of the lines still to read. Iris has checked that each
    /// record has its lines, so this runs out only in step with the data.
    lines: std::vec::IntoIter<usize>,
    digits: u32,
    builder: InstanceBuilder<C>,
    nodes: FileNodes,
}

impl<C: FileCost> Records<'_, C> {
    fn read_all(&mut self) -> Result<(), ReadError> {
        let records = self
            .data
            .value("source", &[])
            .and_then(|value| value.size())
            .expect("the spec defines a source for every record");
        for index in 0..records {
            let line = self.lines.next();
            match int_at(self.data, "rows", index) {
                0 => self.read_node(index).map_err(|kind| ReadError { line, kind })?,
                rows => self.read_edge(index, rows, line)?,
            }
        }
        Ok(())
    }

    fn read_node(&mut self, index: usize) -> Result<(), ReadErrorKind> {
        let costs = parse_costs(word(self.data, "costs", &[index]), self.digits)?;
        let node = self.builder.add_node(costs).map_err(ReadErrorKind::Build)?;
        let label = word(self.data, "label", &[index]).to_owned();
        self.builder.label_node(node, label).map_err(ReadErrorKind::Build)?;
        self.nodes.insert(int_at(self.data, "source", index) as u64, node)
    }

    fn read_edge(&mut self, index: usize, rows: usize, header_line: Option<usize>) -> Result<(), ReadError> {
        let cols = int_at(self.data, "cols", index);
        let costs = self.read_rows(index, rows, cols)?;
        self.add_edge(index, rows, cols, costs).map_err(|kind| ReadError {
            line: header_line,
            kind,
        })
    }

    /// Reads the rows of an edge in row-major order, each on its own line.
    fn read_rows(&mut self, index: usize, rows: usize, cols: usize) -> Result<Vec<C>, ReadError> {
        let mut costs = Vec::new();
        for row in 0..rows {
            let line = self.lines.next();
            let text = word(self.data, "edge_row", &[index, row]);
            costs.extend(parse_row::<C>(text, cols, self.digits).map_err(|kind| ReadError { line, kind })?);
        }
        Ok(costs)
    }

    fn add_edge(&mut self, index: usize, rows: usize, cols: usize, costs: Vec<C>) -> Result<(), ReadErrorKind> {
        let source = self.nodes.get(int_at(self.data, "source", index) as u64)?;
        let target = self.nodes.get(int_at(self.data, "target", index) as u64)?;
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
