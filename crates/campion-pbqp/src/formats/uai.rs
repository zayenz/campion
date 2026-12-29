//! The pairwise part of the
//! [UAI format](https://uaicompetition.github.io/uci-2022/file-formats/model-format/),
//! which holds a Markov network or a Bayesian network as tables of probabilities:
//!
//! ```
//! use campion_core::SolutionChecker;
//! use campion_pbqp::Instance;
//! use campion_pbqp::formats::uai;
//!
//! // Two variables, a factor on the first and a factor on both.
//! let file = b"MARKOV
//! 2
//! 2 2
//! 2
//! 1 0
//! 2 0 1
//!
//! 2
//! 1 0.5
//!
//! 4
//! 0.5 0
//! 1 1
//! ";
//! let instance: Instance<i64> = uai::read(file)?;
//! assert_eq!(instance.digits(), 6);
//! assert_eq!(instance.recompute_cost(&vec![0, 0]), Ok(693_147));
//! assert_eq!(instance.recompute_cost(&vec![1, 0]), Ok(693_147));
//! assert!(instance.recompute_cost(&vec![0, 1]).is_err());
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! A file is a stream of tokens, and line breaks mean nothing. Variable `i`
//! becomes node `i`. An evidence file is separate from a model file and has no
//! reader here.
//!
//! The probability of an assignment is the product of its factors, and both
//! kinds of network mean the same thing by that, so `MARKOV` and `BAYES` files
//! read alike. The lowest cost is then the most probable assignment.
//!
//! # Costs
//!
//! A table entry `p` becomes the cost `-ln p`, with the natural logarithm.
//!
//! - **Zero.** An entry of zero is an infinite cost, so a table can forbid an
//!   assignment.
//! - **Above one.** Markov network tables need not be probabilities. An entry
//!   above 1 gives a negative cost, which the model allows.
//! - **Scale.** An `f64` target keeps `-ln p`, and has zero digits. An `i64`
//!   target multiplies it by 10 to the power of `digits`, rounds each entry to
//!   the nearest integer, and records `digits` on the instance. [`read`] uses
//!   [`DEFAULT_DIGITS`](super::DEFAULT_DIGITS) and [`read_with_digits`] lets the
//!   caller choose. A logarithm is rarely exact, so rounding is expected here,
//!   unlike in [`cfn`](super::cfn). Each entry rounds on its own, so an
//!   assignment's cost can differ from its rounded total by half a unit per
//!   factor, and assignments closer than that can swap places.
//!
//! These entries are refused, because no cost keeps their meaning:
//!
//! - A negative entry, or a word such as `nan` or `inf`, is
//!   [`InvalidCost`](super::ReadErrorKind::InvalidCost).
//! - [`CostOutOfRange`](super::ReadErrorKind::CostOutOfRange) reports an entry
//!   too large for `f64`, an entry above zero too small for `f64`, which would
//!   otherwise forbid its assignment, and a cost too large for the scale. A
//!   finite cost is never read as infinity. A large cost may need a smaller
//!   `digits`.
//!
//! # Factors
//!
//! - **Constants.** A factor with an empty scope is a constant. The model has no
//!   constant cost, so as in [`wcsp`](super::wcsp) the constants add up and join
//!   every option of node 0, or form a node with one option in a file without
//!   variables.
//! - **Several factors on one scope.** Factors multiply, so their costs add.
//!   Unary factors on a variable add up into its node, and binary factors on a
//!   pair become parallel edges.
//!   [`BuildError::CostRange`](crate::BuildError::CostRange) reports unary costs
//!   whose sum, at any step, leaves the finite costs of the target, even if a
//!   later factor would bring it back, and any instance whose costs could reach
//!   infinity. Neither can happen at the default scale without a very long file.
//! - **Scopes.** A scope lists its variables in any order, the last changing
//!   fastest in the table. A binary factor keeps that order as the rows and
//!   columns of its edge.
//!
//! These are refused:
//!
//! - factors of arity three or more, with
//!   [`NonPairwise`](super::ReadErrorKind::NonPairwise);
//! - a binary factor with the same variable twice, with
//!   [`BuildError::SelfEdge`](crate::BuildError::SelfEdge);
//! - a table whose size is not the product of its scope's domains.

use std::vec;

use gecode_iris::{Data, Params, iris};

use super::bound::CostSums;
use super::cost::{CostFormat, check_target, parse_float};
use super::{FileCost, ReadError, ReadErrorKind, at, int_at, layout_error, token_lines, whole_file_error, word};
use crate::{Instance, InstanceBuilder, MatrixId, NodeId};

/// The name Iris gives the input in its messages.
const ORIGIN: &str = "uai";

/// The tokens around the domain sizes: the network, and the counts of variables
/// and factors.
const HEADER_TOKENS: usize = 3;

/// Reads an instance with [`DEFAULT_DIGITS`](super::DEFAULT_DIGITS) as the scale
/// of an `i64` target, as the [module documentation](self#costs) describes.
///
/// `input` holds the file's bytes, already decompressed.
pub fn read<C: FileCost>(input: &[u8]) -> Result<Instance<C>, ReadError> {
    read_at_scale(input, None)
}

/// Reads an instance, with `digits` as the scale of an `i64` target. An `f64`
/// target ignores it.
///
/// Returns [`BuildError::Digits`](crate::BuildError::Digits) inside a
/// [`ReadError`] if `digits` is above 18 and the target is `i64`.
pub fn read_with_digits<C: FileCost>(input: &[u8], digits: u32) -> Result<Instance<C>, ReadError> {
    read_at_scale(input, Some(digits))
}

fn read_at_scale<C: FileCost>(input: &[u8], requested_digits: Option<u32>) -> Result<Instance<C>, ReadError> {
    let spec = iris!(file = "formats/uai.iris");
    let data = spec.read(input, ORIGIN, &Params::new()).map_err(layout_error)?;

    check_target::<C>(CostFormat::Float)?;
    let digits = C::target_digits(CostFormat::Float, requested_digits);
    let domains = domain_sizes(&data);
    let mut lines = token_lines(input).into_iter();
    lines.nth(HEADER_TOKENS + domains.len() - 1);
    let mut factors = Factors {
        data: &data,
        lines,
        digits,
        sums: CostSums::new(&domains).map_err(at(None))?,
        domains,
        builder: C::builder(digits).map_err(whole_file_error)?,
        edges: Vec::new(),
    };
    let scopes = factors.read_scopes()?;
    for (index, scope) in scopes.iter().enumerate() {
        factors.add_table(index, scope)?;
    }
    factors.build()
}

fn domain_sizes(data: &Data) -> Vec<usize> {
    let count = data.int("var_count").expect("the spec defines this integer") as usize;
    (0..count).map(|index| int_at(data, "domains", index)).collect()
}

/// Converts a table entry to a cost at the scale `digits`.
fn entry_cost<C: FileCost>(token: &str, digits: u32) -> Result<C, ReadErrorKind> {
    let probability = parse_float(token)?;
    if probability < 0.0 {
        return Err(ReadErrorKind::InvalidCost { token: token.into() });
    }
    if probability == 0.0 {
        if underflowed(token) {
            return Err(ReadErrorKind::CostOutOfRange { token: token.into() });
        }
        return Ok(C::INFINITY);
    }
    // Subtracting from zero gives a probability of 1 the cost 0 and not -0.
    C::from_float(0.0 - probability.ln(), token, digits)
}

/// Returns whether a float token that parsed to zero wrote a value above zero.
fn underflowed(token: &str) -> bool {
    let (significand, _exponent) = token.split_once(['e', 'E']).unwrap_or((token, ""));
    significand.bytes().any(|byte| matches!(byte, b'1'..=b'9'))
}

/// The variables of a factor, and the line that lists them.
struct Scope {
    variables: Vec<usize>,
    line: Option<usize>,
}

/// An edge to add once the nodes exist, which needs every unary factor.
struct FileEdge {
    first: usize,
    second: usize,
    matrix: MatrixId,
    line: Option<usize>,
}

/// Walks the factors of a file that Iris has accepted, in file order.
struct Factors<'a, C> {
    data: &'a Data,
    /// The line numbers of the tokens still to read. Iris has checked that each
    /// factor has its tokens, so this runs out only in step with the data.
    lines: vec::IntoIter<usize>,
    digits: u32,
    domains: Vec<usize>,
    builder: InstanceBuilder<C>,
    sums: CostSums<C>,
    edges: Vec<FileEdge>,
}

impl<C: FileCost> Factors<'_, C> {
    /// Returns the scope of each factor, or an error for one that is not pairwise.
    fn read_scopes(&mut self) -> Result<Vec<Scope>, ReadError> {
        let count = self.data.int("factor_count").expect("the spec defines this integer") as usize;
        (0..count).map(|index| self.read_scope(index)).collect()
    }

    fn read_scope(&mut self, index: usize) -> Result<Scope, ReadError> {
        let arity = int_at(self.data, "arity", index);
        // Moves past the arity and the variables.
        let line = self.lines.nth(arity);
        if arity > 2 {
            return Err(at(line)(ReadErrorKind::NonPairwise { arity }));
        }
        let variable_at = |position| {
            self.data
                .value("scope", &[index, position])
                .and_then(|value| value.as_int())
                .expect("the spec defines this integer") as usize
        };
        let variables = (0..arity).map(variable_at).collect();
        Ok(Scope { variables, line })
    }

    /// Adds the table of the factor at `index`. A constant is a table with one
    /// cell, the empty tuple.
    fn add_table(&mut self, index: usize, scope: &Scope) -> Result<(), ReadError> {
        let line = self.lines.next();
        let expected: usize = scope.variables.iter().map(|&variable| self.domains[variable]).product();
        let found = int_at(self.data, "entry_count", index);
        if found != expected {
            return Err(at(line)(ReadErrorKind::Layout {
                message: format!("a table needs {expected} entries for its scope but has {found}"),
            }));
        }
        let costs = self.table_costs(index, found)?;
        let added = match *scope.variables {
            [] => self.sums.add_constant(costs[0].clone()),
            [node] => self.sums.add_unary(node, &costs),
            [first, second] => self.add_binary(first, second, costs, scope.line),
            _ => unreachable!("read_scope refuses every larger scope"),
        };
        added.map_err(at(line))
    }

    fn add_binary(
        &mut self,
        first: usize,
        second: usize,
        costs: Vec<C>,
        line: Option<usize>,
    ) -> Result<(), ReadErrorKind> {
        let (rows, cols) = (self.domains[first], self.domains[second]);
        let matrix = self
            .builder
            .add_matrix(rows, cols, costs)
            .map_err(ReadErrorKind::Build)?;
        self.edges.push(FileEdge {
            first,
            second,
            matrix,
            line,
        });
        Ok(())
    }

    fn table_costs(&mut self, index: usize, entries: usize) -> Result<Vec<C>, ReadError> {
        let mut costs = Vec::with_capacity(entries);
        for entry in 0..entries {
            let line = self.lines.next();
            let token = word(self.data, "entries", &[index, entry]);
            costs.push(entry_cost(token, self.digits).map_err(at(line))?);
        }
        Ok(costs)
    }

    fn build(mut self) -> Result<Instance<C>, ReadError> {
        for costs in self.sums.into_vectors().map_err(at(None))? {
            self.builder.add_node(costs).map_err(whole_file_error)?;
        }
        for edge in &self.edges {
            let (first, second) = (NodeId::new(edge.first), NodeId::new(edge.second));
            self.builder
                .add_edge(first, second, edge.matrix)
                .map_err(|error| at(edge.line)(ReadErrorKind::Build(error)))?;
        }
        self.builder.build().map_err(whole_file_error)
    }
}
