//! Writing: the file is laid out by hand, as ADR 0005 decides.

use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::io;

use crate::Instance;
use crate::formats::FileCost;

/// The name of a written problem, which the format requires and nothing reads.
const PROBLEM_NAME: &str = "campion";

/// The default cost of a written function. Only other costs become tuples.
const DEFAULT_COST: i64 = 0;

/// The reason [`write()`] refused an instance or could not finish.
#[derive(Debug)]
pub enum WriteError {
    /// The costs are lexicographic, and the format holds one number per
    /// cost.
    LexicographicCosts,
    /// The instance has a decimal scale, which the format cannot record.
    Scaled { digits: u32 },
    /// A finite cost is negative.
    NegativeCost,
    /// A finite `f64` cost is not an integer in the range of `i64`.
    NotAnInteger,
    /// The upper bound of the file does not fit `i64`.
    CostRange,
    /// The output failed.
    Io(io::Error),
}

impl Display for WriteError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::LexicographicCosts => write!(formatter, "a .wcsp file cannot hold lexicographic costs"),
            Self::Scaled { digits } => write!(formatter, "a .wcsp file cannot record a scale of {digits} digits"),
            Self::NegativeCost => write!(formatter, "a .wcsp file cannot hold a negative cost"),
            Self::NotAnInteger => write!(formatter, "a .wcsp file can only hold costs that are 64-bit integers"),
            Self::CostRange => write!(formatter, "the costs are too large for a .wcsp upper bound"),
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

/// Writes `instance` with its original costs, one function for each node and
/// edge, as the [module documentation](super#writing) describes. A refused
/// instance writes nothing.
pub fn write<C: FileCost>(instance: &Instance<C>, out: &mut impl io::Write) -> Result<(), WriteError> {
    if C::ZERO.components().is_some() {
        return Err(WriteError::LexicographicCosts);
    }
    if instance.digits() != 0 {
        return Err(WriteError::Scaled {
            digits: instance.digits(),
        });
    }
    let upper_bound = upper_bound(instance)?;

    let sizes: Vec<usize> = instance
        .nodes()
        .iter()
        .map(|node| instance.vector(node.original_costs()).len())
        .collect();
    let max_domain = sizes.iter().max().unwrap_or(&0);
    let function_count = instance.node_count() + instance.edge_count();
    writeln!(
        out,
        "{PROBLEM_NAME} {} {max_domain} {function_count} {upper_bound}",
        instance.node_count()
    )?;
    let size_tokens: Vec<String> = sizes.iter().map(usize::to_string).collect();
    writeln!(out, "{}", size_tokens.join(" "))?;

    for (index, node) in instance.nodes().iter().enumerate() {
        let costs = instance.vector(node.original_costs());
        write_function(&[index], costs.len(), costs, upper_bound, out)?;
    }
    for edge in instance.edges() {
        let matrix = instance.matrix(edge.original_matrix());
        let scope = [edge.first().index(), edge.second().index()];
        write_function(&scope, matrix.cols(), matrix.costs(), upper_bound, out)?;
    }
    Ok(())
}

/// Returns one more than the highest sum of finite costs, after checking that
/// the format can hold every cost.
fn upper_bound<C: FileCost>(instance: &Instance<C>) -> Result<i64, WriteError> {
    let vectors = instance
        .nodes()
        .iter()
        .map(|node| instance.vector(node.original_costs()));
    let matrices = instance
        .edges()
        .iter()
        .map(|edge| instance.matrix(edge.original_matrix()).costs());
    // toulbar2 reads 64-bit costs, so the bound must fit i64 whatever the
    // instance's cost type.
    let mut highest_sum = 0_i128;
    for table in vectors.chain(matrices) {
        highest_sum = highest_sum
            .checked_add(highest_finite(table)?)
            .ok_or(WriteError::CostRange)?;
    }
    i64::try_from(highest_sum + 1).map_err(|_| WriteError::CostRange)
}

/// Returns the highest finite cost of `table`, or zero if it has none.
fn highest_finite<C: FileCost>(table: &[C]) -> Result<i128, WriteError> {
    let mut highest = 0;
    for cost in table.iter().filter(|cost| !cost.is_infinite()) {
        let cost = cost.to_integer().ok_or(WriteError::NotAnInteger)?;
        if cost < 0 {
            return Err(WriteError::NegativeCost);
        }
        highest = highest.max(cost);
    }
    Ok(highest)
}

/// Writes a function on `scope` with the row-major table `costs`, whose rows
/// have `cols` cells. A unary table is a single row.
fn write_function<C: FileCost>(
    scope: &[usize],
    cols: usize,
    costs: &[C],
    upper_bound: i64,
    out: &mut impl io::Write,
) -> io::Result<()> {
    let file_costs = costs.iter().map(|&cost| file_cost(cost, upper_bound));
    let tuples: Vec<(usize, i64)> = file_costs
        .enumerate()
        .filter(|&(_, cost)| cost != DEFAULT_COST)
        .collect();

    write!(out, "{}", scope.len())?;
    for node in scope {
        write!(out, " {node}")?;
    }
    writeln!(out, " {DEFAULT_COST} {}", tuples.len())?;
    for (cell, cost) in tuples {
        if scope.len() == 2 {
            write!(out, "{} ", cell / cols)?;
        }
        writeln!(out, "{} {cost}", cell % cols)?;
    }
    Ok(())
}

fn file_cost<C: FileCost>(cost: C, upper_bound: i64) -> i64 {
    if cost.is_infinite() {
        return upper_bound;
    }
    cost.to_integer()
        .and_then(|cost| i64::try_from(cost).ok())
        .expect("upper_bound has checked every cost")
}
