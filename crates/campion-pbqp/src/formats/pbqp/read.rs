//! Reading: Iris checks the layout, and this module maps its data to the model.
//!
//! Iris data has no positions, so errors found here take their line numbers
//! from [`data_lines`]. Every record and matrix row is one line, in file order.

use std::collections::HashMap;
use std::iter::Skip;
use std::vec;

use gecode_iris::{Data, Failure, Params, iris};

use super::cost::{CostFormat, parse_cost};
use super::{FileCost, ReadError, ReadErrorKind, needs_escape};
use crate::{BuildError, Instance, InstanceBuilder, MatrixId, NodeId};

/// The name Iris gives the input in its messages.
const ORIGIN: &str = "pbqp";

/// The lines before the first node: version, cost and the three counts.
const HEADER_LINES: usize = 5;

/// The bytes that separate tokens in Iris.
const SEPARATORS: [char; 6] = [' ', '\t', '\n', '\r', '\x0b', '\x0c'];

/// The bytes that may indent a comment in Iris.
const LINE_BLANKS: [char; 3] = [' ', '\t', '\r'];

const COMMENT: char = '#';
const QUOTE: char = '"';
const ESCAPE: char = '\\';
const INLINE: &str = "inline";

/// Reads an instance. An `i64` target gets the default scale of the file's cost
/// line, as the [module documentation](super#cost-types) describes.
///
/// `input` holds the file's bytes, already decompressed.
pub fn read<C: FileCost>(input: &[u8]) -> Result<Instance<C>, ReadError> {
    read_at_scale(input, None)
}

/// Reads an instance, with `digits` as the scale of an `i64` target.
///
/// Returns [`BuildError::Digits`] inside a [`ReadError`] if `digits` is above
/// 18 and the target is `i64`.
pub fn read_with_digits<C: FileCost>(input: &[u8], digits: u32) -> Result<Instance<C>, ReadError> {
    read_at_scale(input, Some(digits))
}

fn read_at_scale<C: FileCost>(input: &[u8], requested_digits: Option<u32>) -> Result<Instance<C>, ReadError> {
    let spec = iris!(file = "formats/pbqp.iris");
    let data = spec.read(input, ORIGIN, &Params::new()).map_err(layout_error)?;

    let format = cost_format(&data);
    let digits = C::target_digits(format, requested_digits);
    let builder = C::builder(digits).map_err(whole_file_error)?;
    let mut records = Records {
        data: &data,
        lines: data_lines(input).into_iter().skip(HEADER_LINES),
        format,
        digits,
        builder,
    };
    records.read_nodes()?;
    let matrices = records.read_matrices()?;
    records.read_edges(&matrices)?;
    records.builder.build().map_err(whole_file_error)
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

fn whole_file_error(error: BuildError) -> ReadError {
    ReadError {
        line: None,
        kind: ReadErrorKind::Build(error),
    }
}

fn cost_format(data: &Data) -> CostFormat {
    match word(data, "cost_type", &[]) {
        "int" => CostFormat::Int,
        "float" => CostFormat::Float,
        _ => CostFormat::Decimal {
            digits: int(data, "digits") as u32,
        },
    }
}

/// Returns the line number, counted from one, of each line that Iris reads
/// rather than skips. Iris has checked that the input is UTF-8.
fn data_lines(input: &[u8]) -> Vec<usize> {
    let text = str::from_utf8(input).expect("Iris accepted the input, so it is UTF-8");
    let is_data = |line: &str| {
        let is_blank = line.chars().all(|character| SEPARATORS.contains(&character));
        !is_blank && !line.trim_start_matches(LINE_BLANKS).starts_with(COMMENT)
    };
    text.split('\n')
        .enumerate()
        .filter(|(_, line)| is_data(line))
        .map(|(index, _)| index + 1)
        .collect()
}

/// Walks the records of a file that Iris has accepted, in file order.
struct Records<'a, C> {
    data: &'a Data,
    /// The line numbers of the records still to read. Iris has checked that
    /// each record has its line, so this runs out only in step with the data.
    lines: Skip<vec::IntoIter<usize>>,
    format: CostFormat,
    digits: u32,
    builder: InstanceBuilder<C>,
}

impl<'a, C: FileCost> Records<'a, C> {
    fn read_nodes(&mut self) -> Result<(), ReadError> {
        for index in 0..count(self.data, "node_count") {
            let line = self.lines.next();
            self.read_node(index).map_err(|kind| ReadError { line, kind })?;
        }
        Ok(())
    }

    fn read_node(&mut self, index: usize) -> Result<(), ReadErrorKind> {
        let found = int_at(self.data, "node_id", index);
        if found != index {
            return Err(ReadErrorKind::NodeOrder { expected: index, found });
        }
        let tail = parse_node_tail::<C>(word(self.data, "node_tail", &[index]), self.format, self.digits)?;
        let node = self.builder.add_node(tail.costs).map_err(ReadErrorKind::Build)?;
        if let Some(label) = tail.label {
            self.builder.label_node(node, label).map_err(ReadErrorKind::Build)?;
        }
        if !tail.option_labels.is_empty() {
            self.builder
                .label_options(node, tail.option_labels)
                .map_err(ReadErrorKind::Build)?;
        }
        Ok(())
    }

    /// Reads the shared matrices and returns their ids by name.
    fn read_matrices(&mut self) -> Result<HashMap<&'a str, MatrixId>, ReadError> {
        let mut matrices = HashMap::new();
        for index in 0..count(self.data, "matrix_count") {
            let header_line = self.lines.next();
            let name = word(self.data, "matrix_name", &[index]);
            if matrices.contains_key(name) {
                return Err(ReadError {
                    line: header_line,
                    kind: ReadErrorKind::DuplicateMatrix { name: name.into() },
                });
            }
            let matrix = self.read_matrix(index, header_line)?;
            matrices.insert(name, matrix);
        }
        Ok(matrices)
    }

    fn read_matrix(&mut self, index: usize, header_line: Option<usize>) -> Result<MatrixId, ReadError> {
        let rows = int_at(self.data, "matrix_rows", index);
        let cols = int_at(self.data, "matrix_cols", index);
        let mut costs = Vec::with_capacity(rows * cols);
        for row in 0..rows {
            let line = self.lines.next();
            for col in 0..cols {
                let token = word(self.data, "matrix_row", &[index, row, col]);
                let cost = parse_cost(token, self.format, self.digits).map_err(|kind| ReadError { line, kind })?;
                costs.push(cost);
            }
        }
        self.builder.add_matrix(rows, cols, costs).map_err(|error| ReadError {
            line: header_line,
            kind: ReadErrorKind::Build(error),
        })
    }

    fn read_edges(&mut self, matrices: &HashMap<&str, MatrixId>) -> Result<(), ReadError> {
        for index in 0..count(self.data, "edge_count") {
            let line = self.lines.next();
            self.read_edge(index, matrices)
                .map_err(|kind| ReadError { line, kind })?;
        }
        Ok(())
    }

    fn read_edge(&mut self, index: usize, matrices: &HashMap<&str, MatrixId>) -> Result<(), ReadErrorKind> {
        let first = NodeId::new(int_at(self.data, "edge_first", index));
        let second = NodeId::new(int_at(self.data, "edge_second", index));
        let tail = word(self.data, "edge_tail", &[index]);
        let mut tokens = tokens_of(tail);
        let matrix = if tokens.next() == Some(INLINE) {
            self.add_inline_matrix(first, second, tokens)?
        } else {
            *matrices
                .get(tail)
                .ok_or_else(|| ReadErrorKind::UnknownMatrix { name: tail.into() })?
        };
        self.builder
            .add_edge(first, second, matrix)
            .map_err(ReadErrorKind::Build)?;
        Ok(())
    }

    /// Adds the matrix of an inline edge, whose endpoints give its shape.
    fn add_inline_matrix<'t>(
        &mut self,
        first: NodeId,
        second: NodeId,
        tokens: impl Iterator<Item = &'t str>,
    ) -> Result<MatrixId, ReadErrorKind> {
        let costs = tokens
            .map(|token| parse_cost(token, self.format, self.digits))
            .collect::<Result<Vec<C>, _>>()?;
        let rows = self.builder.domain_size(first).map_err(ReadErrorKind::Build)?;
        let cols = self.builder.domain_size(second).map_err(ReadErrorKind::Build)?;
        self.builder.add_matrix(rows, cols, costs).map_err(ReadErrorKind::Build)
    }
}

/// The parts of a node line after its id.
struct NodeTail<C> {
    label: Option<String>,
    costs: Vec<C>,
    option_labels: Vec<String>,
}

/// Parses `[label] cost+ [option-label+]`. Labels are quoted and costs are not,
/// so the quotes tell the three parts apart.
fn parse_node_tail<C: FileCost>(tail: &str, format: CostFormat, digits: u32) -> Result<NodeTail<C>, ReadErrorKind> {
    let is_label = |token: &&str| token.starts_with(QUOTE);
    let mut tokens = tokens_of(tail).peekable();
    let label = tokens.next_if(is_label).map(parse_label).transpose()?;
    let mut costs = Vec::new();
    while let Some(token) = tokens.next_if(|token| !is_label(token)) {
        costs.push(parse_cost(token, format, digits)?);
    }
    let option_labels = tokens.map(parse_label).collect::<Result<_, _>>()?;
    Ok(NodeTail {
        label,
        costs,
        option_labels,
    })
}

fn tokens_of(text: &str) -> impl Iterator<Item = &str> {
    text.split(SEPARATORS).filter(|token| !token.is_empty())
}

/// Decodes a quoted label. Only ASCII can be escaped, so the result stays UTF-8.
fn parse_label(token: &str) -> Result<String, ReadErrorKind> {
    let invalid = || ReadErrorKind::InvalidLabel { token: token.into() };
    let body = token
        .strip_prefix(QUOTE)
        .and_then(|rest| rest.strip_suffix(QUOTE))
        .ok_or_else(invalid)?;
    let mut label = String::with_capacity(body.len());
    let mut characters = body.chars();
    while let Some(character) = characters.next() {
        if character == ESCAPE {
            let high = characters.next().and_then(|digit| digit.to_digit(16));
            let low = characters.next().and_then(|digit| digit.to_digit(16));
            let (Some(high), Some(low)) = (high, low) else {
                return Err(invalid());
            };
            let code = high * 16 + low;
            if code > 0x7f {
                return Err(invalid());
            }
            label.push(char::from(code as u8));
        } else if needs_escape(character) {
            return Err(invalid());
        } else {
            label.push(character);
        }
    }
    Ok(label)
}

fn int(data: &Data, name: &str) -> i64 {
    data.int(name).expect("the spec defines this integer")
}

fn count(data: &Data, name: &str) -> usize {
    int(data, name) as usize
}

fn int_at(data: &Data, name: &str, index: usize) -> usize {
    data.value(name, &[index])
        .and_then(|value| value.as_int())
        .expect("the spec defines this integer for every record") as usize
}

fn word<'a>(data: &'a Data, name: &str, path: &[usize]) -> &'a str {
    data.value(name, path)
        .and_then(|value| value.as_str())
        .expect("the spec defines this word")
}
