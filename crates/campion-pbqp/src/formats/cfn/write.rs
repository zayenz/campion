//! Writing: the file is laid out by hand, as ADR 0005 decides.

use std::collections::HashSet;
use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::io;

use crate::formats::FileCost;
use crate::formats::cost::{exact_value, fraction_digits, write_scaled};
use crate::{Instance, Node};

/// The name of a written problem, which the format requires and nothing reads.
const PROBLEM_NAME: &str = "campion";

/// The bytes that a name cannot start with, because numbers start with them.
const NUMBER_STARTS: &str = "0123456789-.+";

/// The bytes that a name cannot contain, apart from white space.
const RESERVED: &str = "/#[]{}:,\"";

/// The reason [`write()`] refused an instance or could not finish.
#[derive(Debug)]
pub enum WriteError {
    /// The costs are lexicographic, and the format holds one number per
    /// cost.
    LexicographicCosts,
    /// A node or option label is not a name that the format can hold.
    Label { label: String },
    /// Two nodes, or two options of a node, have the same label.
    DuplicateLabel { label: String },
    /// The costs do not fit `i128` at their finest decimal place.
    CostRange,
    /// The output failed.
    Io(io::Error),
}

impl Display for WriteError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::LexicographicCosts => write!(formatter, "a .cfn file cannot hold lexicographic costs"),
            Self::Label { label } => write!(formatter, "a .cfn file cannot hold the name '{label}'"),
            Self::DuplicateLabel { label } => write!(formatter, "a .cfn file needs '{label}' to be unique"),
            Self::CostRange => write!(formatter, "the costs are too wide for a .cfn upper bound"),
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

/// A node or edge as the file writes it. A cost is `None` if it is infinite.
struct FileFunction {
    scope: Vec<usize>,
    costs: Vec<Option<String>>,
}

/// Writes `instance` with its original costs, one function for each node and
/// edge, as the [module documentation](super#writing) describes. A refused
/// instance writes nothing.
pub fn write<C: FileCost>(instance: &Instance<C>, out: &mut impl io::Write) -> Result<(), WriteError> {
    if C::ZERO.components().is_some() {
        return Err(WriteError::LexicographicCosts);
    }
    let variables = variables(instance)?;
    let functions = functions(instance);
    let upper_bound = upper_bound(&functions)?;

    writeln!(out, "{{")?;
    writeln!(
        out,
        "  \"problem\": {{\"name\": \"{PROBLEM_NAME}\", \"mustbe\": \"<{upper_bound}\"}},"
    )?;
    writeln!(out, "  \"variables\": {variables},")?;
    writeln!(out, "  \"functions\": {{")?;
    for (index, function) in functions.iter().enumerate() {
        let separator = if index + 1 < functions.len() { "," } else { "" };
        writeln!(
            out,
            "    \"f{index}\": {{\"scope\": {:?}, \"costs\": [{}]}}{separator}",
            function.scope,
            cost_list(&function.costs)
        )?;
    }
    writeln!(out, "  }}")?;
    writeln!(out, "}}")?;
    Ok(())
}

/// Returns the value of the `variables` tag, after checking every label: an
/// array without labels on the nodes, and otherwise an object.
fn variables<C: FileCost>(instance: &Instance<C>) -> Result<String, WriteError> {
    let domains = instance
        .nodes()
        .iter()
        .map(|node| domain(instance, node))
        .collect::<Result<Vec<_>, _>>()?;
    if instance.nodes().iter().all(|node| node.label().is_none()) {
        return Ok(format!("[{}]", domains.join(", ")));
    }

    let mut seen = HashSet::new();
    let mut entries = Vec::new();
    for (index, (node, domain)) in instance.nodes().iter().zip(&domains).enumerate() {
        let name = node.label().map_or_else(|| format!("x{index}"), str::to_owned);
        check_name(&name, &mut seen)?;
        entries.push(format!("\"{name}\": {domain}"));
    }
    Ok(format!("{{{}}}", entries.join(", ")))
}

/// Returns the domain of `node`: its option labels, or else its size.
fn domain<C: FileCost>(instance: &Instance<C>, node: &Node) -> Result<String, WriteError> {
    let Some(labels) = node.option_labels() else {
        return Ok(instance.vector(node.original_costs()).len().to_string());
    };
    let mut seen = HashSet::new();
    let mut names = Vec::new();
    for label in labels {
        check_name(label, &mut seen)?;
        names.push(format!("\"{label}\""));
    }
    Ok(format!("[{}]", names.join(", ")))
}

/// Checks that the format can hold `name` and that `seen` does not hold it yet.
fn check_name(name: &str, seen: &mut HashSet<String>) -> Result<(), WriteError> {
    let is_reserved = |character: char| character.is_whitespace() || RESERVED.contains(character);
    if name.is_empty() || name.starts_with(|first| NUMBER_STARTS.contains(first)) || name.contains(is_reserved) {
        return Err(WriteError::Label { label: name.into() });
    }
    if !seen.insert(name.into()) {
        return Err(WriteError::DuplicateLabel { label: name.into() });
    }
    Ok(())
}

fn functions<C: FileCost>(instance: &Instance<C>) -> Vec<FileFunction> {
    let digits = instance.digits();
    let nodes = instance.nodes().iter().enumerate().map(|(index, node)| FileFunction {
        scope: vec![index],
        costs: cost_tokens(instance.vector(node.original_costs()), digits),
    });
    let edges = instance.edges().iter().map(|edge| FileFunction {
        scope: vec![edge.first().index(), edge.second().index()],
        costs: cost_tokens(instance.matrix(edge.original_matrix()).costs(), digits),
    });
    nodes.chain(edges).collect()
}

fn cost_tokens<C: FileCost>(costs: &[C], digits: u32) -> Vec<Option<String>> {
    let token = |cost: &C| {
        if cost.is_infinite() {
            return None;
        }
        let mut token = Vec::new();
        cost.write_finite(digits, &mut token)
            .expect("a Vec accepts every write");
        Some(String::from_utf8(token).expect("a written cost is ASCII"))
    };
    costs.iter().map(token).collect()
}

fn cost_list(costs: &[Option<String>]) -> String {
    let tokens: Vec<&str> = costs.iter().map(|cost| cost.as_deref().unwrap_or("\"inf\"")).collect();
    tokens.join(", ")
}

/// Returns the bound of the file. It adds the highest finite cost of each table
/// that has a positive one, and one unit of the finest decimal place, so that it
/// is above every finite total and above every single finite cost.
fn upper_bound(functions: &[FileFunction]) -> Result<String, WriteError> {
    let mut digits = 0;
    for cost in functions.iter().flat_map(|function| function.costs.iter().flatten()) {
        digits = digits.max(fraction_digits(cost).map_err(|_| WriteError::CostRange)?);
    }

    let mut total = 1_i128;
    for function in functions {
        let mut highest = 0;
        for cost in function.costs.iter().flatten() {
            highest = highest.max(exact_value(cost, digits).map_err(|_| WriteError::CostRange)?);
        }
        total = total.checked_add(highest).ok_or(WriteError::CostRange)?;
    }

    let mut bound = Vec::new();
    write_scaled(total, digits, &mut bound).expect("a Vec accepts every write");
    Ok(String::from_utf8(bound).expect("a written cost is ASCII"))
}
