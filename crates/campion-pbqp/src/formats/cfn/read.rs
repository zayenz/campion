//! Reading: Iris splits the file into tokens, [`parse`] finds its structure, and
//! this module maps the costs to the model.

use std::iter::repeat_n;

use gecode_iris::{Data, Params, iris};

use super::parse::{File, Function, Token, parse};
use crate::formats::bound::{ExactCost, NodeCosts, Table, check_total, highest_finite};
use crate::formats::cost::{CostFormat, INFINITY_TOKEN, check_target, exact_value, fraction_digits};
use crate::formats::{
    FileCost, LINE_BLANKS, ReadError, ReadErrorKind, SEPARATORS, layout_error, whole_file_error, word,
};
use crate::{BuildError, Instance, InstanceBuilder, MatrixId, NodeId};

/// The name Iris gives the input in its messages.
const ORIGIN: &str = "cfn";

/// How a file writes its costs. The format does not limit their fractions.
const FORMAT: CostFormat = CostFormat::Decimal { digits: u32::MAX };

/// The prefixes of a comment line, as in the spec.
const COMMENTS: [&str; 2] = ["#", "//"];

/// The bytes that the spec adds to the separators of Iris.
const ADDED_SEPARATORS: [char; 3] = [':', ',', '"'];

/// The bytes that are tokens of their own, as in the spec.
const BRACKETS: [char; 4] = ['{', '}', '[', ']'];

/// Reads an instance with [`DEFAULT_DIGITS`](crate::formats::DEFAULT_DIGITS) as
/// the scale of an `i64` target, as the [module documentation](super#reading)
/// describes.
///
/// `input` holds the file's bytes, already decompressed.
pub fn read<C: FileCost>(input: &[u8]) -> Result<Instance<C>, ReadError> {
    read_at_scale(input, None)
}

/// Reads an instance, with `digits` as the scale of an `i64` target. An `f64`
/// target ignores it.
///
/// Returns [`BuildError::Digits`] inside a [`ReadError`] if `digits` is above 18
/// and the target is `i64`.
pub fn read_with_digits<C: FileCost>(input: &[u8], digits: u32) -> Result<Instance<C>, ReadError> {
    read_at_scale(input, Some(digits))
}

fn read_at_scale<C: FileCost>(input: &[u8], requested_digits: Option<u32>) -> Result<Instance<C>, ReadError> {
    let spec = iris!(file = "formats/cfn.iris");
    let data = spec.read(input, ORIGIN, &Params::new()).map_err(layout_error)?;
    let tokens = tokens(&data, input);
    let file = parse(&tokens)?;

    check_target::<C>(FORMAT)?;
    let digits = C::target_digits(FORMAT, requested_digits);
    let builder = C::builder(digits).map_err(whole_file_error)?;
    let tables = file
        .functions
        .iter()
        .map(|function| file.table(function))
        .collect::<Result<Vec<_>, _>>()?;
    let exact_digits = exact_digits(&file, &tables)?;
    let bound = exact_value(file.bound.text, exact_digits).map_err(at(file.bound))?;
    let domains: Vec<usize> = file.variables.iter().map(|variable| variable.size).collect();
    let mut conversion = FileConversion {
        digits,
        exact_digits,
        bound,
        totals: NodeCosts::new(&domains).map_err(whole_file_kind)?,
        domains,
        builder,
        edges: Vec::new(),
    };
    conversion.add_functions(&file, &tables)?;
    conversion.build(&file)
}

/// Returns the tokens of a file that Iris has read, with their lines. Iris data
/// has no positions, so the lines come from counting tokens as Iris does. Iris
/// has checked that the input is UTF-8.
fn tokens<'a>(data: &'a Data, input: &[u8]) -> Vec<Token<'a>> {
    let text = str::from_utf8(input).expect("Iris accepted the input, so it is UTF-8");
    let lines = text
        .split('\n')
        .enumerate()
        .flat_map(|(index, line)| repeat_n(index + 1, tokens_on_line(line)));
    lines
        .enumerate()
        .map(|(index, line)| Token {
            text: word(data, "token", &[index]),
            line,
        })
        .collect()
}

fn tokens_on_line(line: &str) -> usize {
    let indented = line.trim_start_matches(LINE_BLANKS);
    if COMMENTS.iter().any(|prefix| indented.starts_with(prefix)) {
        return 0;
    }
    let is_boundary =
        |byte: char| SEPARATORS.contains(&byte) || ADDED_SEPARATORS.contains(&byte) || BRACKETS.contains(&byte);
    let words = line.split(is_boundary).filter(|word| !word.is_empty()).count();
    words + line.matches(BRACKETS).count()
}

fn at(token: Token) -> impl Fn(ReadErrorKind) -> ReadError {
    move |kind| ReadError {
        line: Some(token.line),
        kind,
    }
}

fn whole_file_kind(kind: ReadErrorKind) -> ReadError {
    ReadError { line: None, kind }
}

/// Returns the finest decimal place of the file's bound and finite costs.
fn exact_digits(file: &File, tables: &[&[Token]]) -> Result<u32, ReadError> {
    let costs = tables.iter().flat_map(|table| table.iter());
    let finite = costs.filter(|token| token.text != INFINITY_TOKEN);
    let mut digits = 0;
    for &token in finite.chain([&file.bound]) {
        digits = digits.max(fraction_digits(token.text).map_err(at(token))?);
    }
    Ok(digits)
}

/// Returns the exact value of a cost, or `None` if it is `inf`.
fn literal(token: Token, exact_digits: u32) -> Result<ExactCost, ReadError> {
    if token.text == INFINITY_TOKEN {
        return Ok(None);
    }
    exact_value(token.text, exact_digits).map(Some).map_err(at(token))
}

/// Returns the lowest finite cost of a table, or zero if it has none.
fn lowest_finite(table: &[Token], exact_digits: u32) -> Result<i128, ReadError> {
    let mut lowest = None;
    for &token in table {
        if let Some(cost) = literal(token, exact_digits)? {
            lowest = Some(lowest.map_or(cost, |lowest: i128| lowest.min(cost)));
        }
    }
    Ok(lowest.unwrap_or(0))
}

/// An edge to add once the nodes exist, which needs every unary function.
struct FileEdge {
    first: usize,
    second: usize,
    matrix: MatrixId,
    line: usize,
}

/// Maps the functions of a parsed file to the model.
struct FileConversion<C> {
    digits: u32,
    exact_digits: u32,
    bound: i128,
    totals: NodeCosts<C>,
    domains: Vec<usize>,
    builder: InstanceBuilder<C>,
    edges: Vec<FileEdge>,
}

impl<C: FileCost> FileConversion<C> {
    /// Adds the functions and checks the total. A sum too large for `C` waits,
    /// because the bound check comes first.
    fn add_functions(&mut self, file: &File, tables: &[&[Token]]) -> Result<(), ReadError> {
        let lowest: Vec<i128> = tables
            .iter()
            .map(|table| lowest_finite(table, self.exact_digits))
            .collect::<Result<_, _>>()?;
        let lowest_total = lowest.iter().try_fold(0_i128, |total, &cost| total.checked_add(cost));
        let lowest_total = lowest_total.ok_or_else(|| {
            at(file.bound)(ReadErrorKind::CostOutOfRange {
                token: file.bound.text.into(),
            })
        })?;

        let beyond_exact = || whole_file_kind(ReadErrorKind::Build(BuildError::CostRange));
        let mut too_large = None;
        for ((function, table), lowest) in file.functions.iter().zip(tables).zip(lowest) {
            let lowest_rest = lowest_total.checked_sub(lowest).ok_or_else(beyond_exact)?;
            let table = self.table(table, lowest_rest)?;
            match self.add_function(function, table) {
                Err(error) if error.kind == ReadErrorKind::Build(BuildError::CostRange) => {
                    too_large.get_or_insert(error);
                }
                result => result?,
            }
        }
        let total = self.totals.highest_total().ok_or_else(beyond_exact)?;
        check_total(total, self.bound).map_err(whole_file_kind)?;
        too_large.map_or(Ok(()), Err)
    }

    /// Converts a table. `lowest_rest` is the lowest total that the other
    /// functions can add to any of its costs.
    fn table(&self, tokens: &[Token], lowest_rest: i128) -> Result<Table<C>, ReadError> {
        let mut table = Table {
            costs: Vec::with_capacity(tokens.len()),
            exact: Vec::with_capacity(tokens.len()),
        };
        for &token in tokens {
            let exact = literal(token, self.exact_digits)?.filter(|&cost| !self.reaches_bound(cost, lowest_rest));
            let cost = match exact {
                Some(_) => C::parse_finite(token.text, FORMAT, self.digits).map_err(at(token))?,
                None => C::INFINITY,
            };
            table.costs.push(cost);
            table.exact.push(exact);
        }
        Ok(table)
    }

    /// Returns whether every assignment with `cost` reaches the bound. The test
    /// of the cost alone keeps a cost below the bound finite, as in `.wcsp`.
    /// The sum is at least the lowest total, so it can only saturate at the top,
    /// which is above every bound.
    fn reaches_bound(&self, cost: i128, lowest_rest: i128) -> bool {
        cost >= self.bound && cost.saturating_add(lowest_rest) >= self.bound
    }

    fn add_function(&mut self, function: &Function, table: Table<C>) -> Result<(), ReadError> {
        let located = |kind| ReadError {
            line: Some(function.line),
            kind,
        };
        match *function.scope {
            [] => self.totals.add_constant(&table).map_err(located),
            [node] => self.totals.add_unary(node, &table).map_err(located),
            [first, second] => {
                let (rows, cols) = (self.domains[first], self.domains[second]);
                self.totals.count_highest(highest_finite(&table.exact));
                let matrix = self
                    .builder
                    .add_matrix(rows, cols, table.costs)
                    .map_err(|error| located(ReadErrorKind::Build(error)))?;
                self.edges.push(FileEdge {
                    first,
                    second,
                    matrix,
                    line: function.line,
                });
                Ok(())
            }
            _ => unreachable!("parse refuses every larger scope"),
        }
    }

    fn build(mut self, file: &File) -> Result<Instance<C>, ReadError> {
        for costs in self.totals.into_vectors().map_err(whole_file_kind)? {
            self.builder.add_node(costs).map_err(whole_file_error)?;
        }
        for (index, variable) in file.variables.iter().enumerate() {
            let node = NodeId::new(index);
            if let Some(name) = variable.name {
                self.builder.label_node(node, name.into()).map_err(whole_file_error)?;
            }
            if let Some(values) = &variable.values {
                let labels = values.iter().map(|&value| value.into()).collect();
                self.builder.label_options(node, labels).map_err(whole_file_error)?;
            }
        }
        for edge in &self.edges {
            let (first, second) = (NodeId::new(edge.first), NodeId::new(edge.second));
            self.builder
                .add_edge(first, second, edge.matrix)
                .map_err(|error| ReadError {
                    line: Some(edge.line),
                    kind: ReadErrorKind::Build(error),
                })?;
        }
        self.builder.build().map_err(whole_file_error)
    }
}
