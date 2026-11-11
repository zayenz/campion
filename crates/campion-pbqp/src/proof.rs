//! The local-polytope encoding of an instance as an OPB model, for checking
//! proofs with VeriPB.
//!
//! [`write_opb`] writes an `i64` instance from the caller's original tables.
//! The code shares nothing with the solvers, like the solution checker, so that
//! a mistake in one cannot hide behind a mistake in the other. `f64` costs are
//! not exact and are refused.
//!
//! # Variables
//!
//! Every name uses the original ids, so later proof steps can name any option
//! or option pair:
//!
//! - `x{node}_{option}` is true when the node takes the option. Every option
//!   has one, forbidden options too.
//! - `y{edge}_{a}_{b}` is true when the edge's endpoints take options `a` and
//!   `b`. Options `a` belong to [`Edge::first`](crate::Edge::first) and `b` to
//!   [`Edge::second`](crate::Edge::second), the stored orientation. Only finite
//!   entries have a `y`: a forbidden pair has none.
//!
//! These names follow VeriPB's OPB dialect. Tools that accept only the strict
//! OPB of the pseudo-Boolean competition, with names `x1`, `x2` and so on,
//! cannot read them.
//!
//! Parallel edges keep separate `y` variables and constraints, one set per edge
//! id. An edge whose original matrix is all zeros is left out completely: it can
//! neither forbid nor cost anything.
//!
//! # Objective
//!
//! `min:` sums each node's option costs times its `x` variables, in node order,
//! then each encoded edge's entries times its `y` variables, in edge order and
//! row-major. Zero and infinite costs are left out. There is no constant: on
//! every solution the objective equals the cost over the original tables, which
//! is what solvers report. When the instance has a decimal scale, a comment
//! line `* costs are scaled by 10^{digits}` follows the objective, and the
//! objective holds the stored, scaled integers.
//!
//! # Constraints
//!
//! VeriPB numbers the constraints from 1 in this order, which is fixed so that
//! proof steps can compute each number:
//!
//! 1. For each node `i` in id order, exactly one option, as constraints `2i+1`
//!    and `2i+2`: `Σₐ 1 x{i}_{a} >= 1 ;` then `Σₐ -1 x{i}_{a} >= -1 ;`.
//! 2. For each node in id order, and each of its forbidden options `a` in
//!    order, the unit `1 ~x{i}_{a} >= 1 ;`.
//! 3. For each encoded edge `e` in id order, with endpoints `i` (first) and `j`
//!    (second), the marginals as pairs of constraints:
//!    - for each option `a` of `i`, `Σ_b 1 y{e}_{a}_{b} -1 x{i}_{a} >= 0 ;` then
//!      `Σ_b -1 y{e}_{a}_{b} 1 x{i}_{a} >= 0 ;`, over the finite entries of row
//!      `a`;
//!    - then, for each option `b` of `j`, the same pair over the finite
//!      entries of column `b`, with `x{j}_{b}`.
//!
//!    A row or column without finite entries still gets its pair, which forces
//!    the `x` false, so an edge has `2·(dᵢ + dⱼ)` constraints.
//!
//! The header counts the variables and constraints.
//!
//! # Example
//!
//! ```
//! use campion_pbqp::Instance;
//! use campion_pbqp::proof::write_opb;
//!
//! const FORBIDDEN: i64 = i64::MAX;
//!
//! let mut builder = Instance::<i64>::builder();
//! let first = builder.add_node(vec![1, FORBIDDEN])?;
//! let second = builder.add_node(vec![0, 2])?;
//! let matrix = builder.add_matrix(2, 2, vec![FORBIDDEN, 3, 0, 0])?;
//! builder.add_edge(first, second, matrix)?;
//! let instance = builder.build()?;
//!
//! let mut opb = Vec::new();
//! write_opb(&instance, &mut opb).unwrap();
//! assert_eq!(
//!     String::from_utf8(opb).unwrap(),
//!     "* #variable= 7 #constraint= 13\n\
//!      min: 1 x0_0 2 x1_1 3 y0_0_1 ;\n\
//!      1 x0_0 1 x0_1 >= 1 ;\n\
//!      -1 x0_0 -1 x0_1 >= -1 ;\n\
//!      1 x1_0 1 x1_1 >= 1 ;\n\
//!      -1 x1_0 -1 x1_1 >= -1 ;\n\
//!      1 ~x0_1 >= 1 ;\n\
//!      1 y0_0_1 -1 x0_0 >= 0 ;\n\
//!      -1 y0_0_1 1 x0_0 >= 0 ;\n\
//!      1 y0_1_0 1 y0_1_1 -1 x0_1 >= 0 ;\n\
//!      -1 y0_1_0 -1 y0_1_1 1 x0_1 >= 0 ;\n\
//!      1 y0_1_0 -1 x1_0 >= 0 ;\n\
//!      -1 y0_1_0 1 x1_0 >= 0 ;\n\
//!      1 y0_0_1 1 y0_1_1 -1 x1_1 >= 0 ;\n\
//!      -1 y0_0_1 -1 y0_1_1 1 x1_1 >= 0 ;\n"
//! );
//! # Ok::<(), campion_pbqp::BuildError>(())
//! ```

use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::io::{self, Write};

use campion_core::Cost;
use campion_proof::{Literal, OpbWriter};

use crate::model::{EdgeId, Instance, Matrix, NodeId};

/// A variable of the encoding, named by original ids.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variable {
    /// True when the node takes the option. Displayed as `x{node}_{option}`.
    Node { node: NodeId, option: usize },
    /// True when the edge's endpoints take this pair, with the options of
    /// [`Edge::first`](crate::Edge::first) and
    /// [`Edge::second`](crate::Edge::second). Displayed as
    /// `y{edge}_{first_option}_{second_option}`.
    Edge {
        edge: EdgeId,
        first_option: usize,
        second_option: usize,
    },
}

impl Display for Variable {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Node { node, option } => write!(formatter, "x{}_{option}", node.index()),
            Self::Edge {
                edge,
                first_option,
                second_option,
            } => write!(formatter, "y{}_{first_option}_{second_option}", edge.index()),
        }
    }
}

/// A cost type that [`write_opb`] accepts: `i64`, which it encodes, and `f64`,
/// which it refuses because the costs are not exact (D2).
///
/// The trait is sealed; other crates cannot implement it.
pub trait ProofCost: Cost + sealed::Sealed {}

impl ProofCost for i64 {}
impl ProofCost for f64 {}

mod sealed {
    use crate::model::Instance;

    pub trait Sealed: Sized {
        /// Returns the instance with exact costs, or `None` if its costs are
        /// not exact.
        fn exact(instance: &Instance<Self>) -> Option<&Instance<i64>>;
    }

    impl Sealed for i64 {
        fn exact(instance: &Instance<Self>) -> Option<&Instance<i64>> {
            Some(instance)
        }
    }

    impl Sealed for f64 {
        fn exact(_instance: &Instance<Self>) -> Option<&Instance<i64>> {
            None
        }
    }
}

/// Why [`write_opb`] wrote no model.
#[derive(Debug)]
pub enum EncodeError {
    /// The instance has `f64` costs, which are not exact, so it has no proof
    /// encoding. Nothing was written.
    InexactCosts,
    /// Writing failed.
    Io(io::Error),
}

impl Display for EncodeError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::InexactCosts => write!(formatter, "f64 costs are not exact, so they have no proof encoding"),
            Self::Io(error) => write!(formatter, "{error}"),
        }
    }
}

impl Error for EncodeError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::InexactCosts => None,
            Self::Io(error) => Some(error),
        }
    }
}

impl From<io::Error> for EncodeError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// Writes `instance` to `out` as an OPB model in the local-polytope encoding
/// that the [module documentation](self) describes.
///
/// # Errors
///
/// Returns [`EncodeError::InexactCosts`] for `f64` costs, before writing
/// anything, and [`EncodeError::Io`] if writing fails.
pub fn write_opb<C: ProofCost>(instance: &Instance<C>, out: impl Write) -> Result<(), EncodeError> {
    let instance = C::exact(instance).ok_or(EncodeError::InexactCosts)?;
    let edges = encoded_edges(instance);
    let mut opb = OpbWriter::new(
        out,
        variable_count(instance, &edges),
        constraint_count(instance, &edges),
        objective(instance, &edges),
    )?;
    if instance.digits() > 0 {
        opb.comment(&format!("costs are scaled by 10^{}", instance.digits()))?;
    }
    write_exactly_one(&mut opb, instance)?;
    write_forbidden_options(&mut opb, instance)?;
    for edge in &edges {
        write_marginals(&mut opb, edge)?;
    }
    opb.finish()?;
    Ok(())
}

/// An edge that the encoding keeps, with its endpoints and original matrix
/// in the stored orientation.
struct EncodedEdge<'a> {
    id: EdgeId,
    first: NodeId,
    second: NodeId,
    matrix: &'a Matrix<i64>,
}

impl EncodedEdge<'_> {
    /// Returns the `y` variable of the pair, or `None` if the pair is
    /// forbidden.
    fn finite_entry(&self, first_option: usize, second_option: usize) -> Option<Variable> {
        let finite = !self.matrix.cost(first_option, second_option).is_infinite();
        finite.then_some(Variable::Edge {
            edge: self.id,
            first_option,
            second_option,
        })
    }

    /// Returns the `y` variables of row `first_option`.
    fn row(&self, first_option: usize) -> impl Iterator<Item = Variable> + Clone {
        (0..self.matrix.cols()).filter_map(move |second_option| self.finite_entry(first_option, second_option))
    }

    /// Returns the `y` variables of column `second_option`.
    fn column(&self, second_option: usize) -> impl Iterator<Item = Variable> + Clone {
        (0..self.matrix.rows()).filter_map(move |first_option| self.finite_entry(first_option, second_option))
    }

    /// Returns the `y` variables with their costs, row-major.
    fn entries(&self) -> impl Iterator<Item = (Variable, i64)> {
        (0..self.matrix.rows()).flat_map(move |first_option| {
            (0..self.matrix.cols()).filter_map(move |second_option| {
                let variable = self.finite_entry(first_option, second_option)?;
                Some((variable, self.matrix.cost(first_option, second_option)))
            })
        })
    }
}

/// Returns the edges whose original matrix is not all zeros, in id order.
fn encoded_edges(instance: &Instance<i64>) -> Vec<EncodedEdge<'_>> {
    instance
        .edges()
        .iter()
        .enumerate()
        .map(|(index, edge)| EncodedEdge {
            id: EdgeId(index),
            first: edge.first(),
            second: edge.second(),
            matrix: instance.matrix(edge.original_matrix()),
        })
        .filter(|edge| edge.matrix.costs().iter().any(|&cost| cost != 0))
        .collect()
}

/// Returns each node's option costs as (node, option, cost), in order.
fn option_costs(instance: &Instance<i64>) -> impl Iterator<Item = (NodeId, usize, i64)> {
    instance.nodes().iter().enumerate().flat_map(move |(index, node)| {
        let costs = instance.vector(node.original_costs());
        costs
            .iter()
            .enumerate()
            .map(move |(option, &cost)| (NodeId::new(index), option, cost))
    })
}

fn variable_count(instance: &Instance<i64>, edges: &[EncodedEdge<'_>]) -> usize {
    let node_variables = option_costs(instance).count();
    let edge_variables: usize = edges.iter().map(|edge| edge.entries().count()).sum();
    node_variables + edge_variables
}

fn constraint_count(instance: &Instance<i64>, edges: &[EncodedEdge<'_>]) -> usize {
    let exactly_one = 2 * instance.node_count();
    let forbidden_options = option_costs(instance)
        .filter(|&(_, _, cost)| cost.is_infinite())
        .count();
    let marginals: usize = edges
        .iter()
        .map(|edge| 2 * (edge.matrix.rows() + edge.matrix.cols()))
        .sum();
    exactly_one + forbidden_options + marginals
}

/// Returns the objective's terms: the finite, non-zero costs of every option
/// and then of every encoded edge entry.
fn objective<'a>(
    instance: &'a Instance<i64>,
    edges: &'a [EncodedEdge<'a>],
) -> impl Iterator<Item = (i64, Literal<Variable>)> + 'a {
    let options = option_costs(instance).map(|(node, option, cost)| (Variable::Node { node, option }, cost));
    let entries = edges.iter().flat_map(EncodedEdge::entries);
    options
        .chain(entries)
        .filter(|&(_, cost)| cost != 0 && !cost.is_infinite())
        .map(|(variable, cost)| (cost, Literal::positive(variable)))
}

fn write_exactly_one(opb: &mut OpbWriter<impl Write>, instance: &Instance<i64>) -> io::Result<()> {
    for index in 0..instance.node_count() {
        let node = NodeId::new(index);
        let options =
            || (0..instance.domain_size(node)).map(|option| Literal::positive(Variable::Node { node, option }));
        opb.at_least(options().map(|literal| (1, literal)), 1)?;
        opb.at_least(options().map(|literal| (-1, literal)), -1)?;
    }
    Ok(())
}

fn write_forbidden_options(opb: &mut OpbWriter<impl Write>, instance: &Instance<i64>) -> io::Result<()> {
    for (node, option, cost) in option_costs(instance) {
        if cost.is_infinite() {
            opb.at_least([(1, Literal::negative(Variable::Node { node, option }))], 1)?;
        }
    }
    Ok(())
}

fn write_marginals(opb: &mut OpbWriter<impl Write>, edge: &EncodedEdge<'_>) -> io::Result<()> {
    for option in 0..edge.matrix.rows() {
        let node_option = Variable::Node {
            node: edge.first,
            option,
        };
        write_marginal(opb, edge.row(option), node_option)?;
    }
    for option in 0..edge.matrix.cols() {
        let node_option = Variable::Node {
            node: edge.second,
            option,
        };
        write_marginal(opb, edge.column(option), node_option)?;
    }
    Ok(())
}

/// Writes that the `entries` sum to `node_option`, as two constraints.
fn write_marginal(
    opb: &mut OpbWriter<impl Write>,
    entries: impl Iterator<Item = Variable> + Clone,
    node_option: Variable,
) -> io::Result<()> {
    let terms = |sign: i64| {
        entries
            .clone()
            .map(move |entry| (sign, Literal::positive(entry)))
            .chain([(-sign, Literal::positive(node_option))])
    };
    opb.at_least(terms(1), 0)?;
    opb.at_least(terms(-1), 0)
}
