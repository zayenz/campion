//! 2-SAT: satisfying a conjunction of clauses of at most two literals.
//!
//! A [`Formula`] holds clauses of two [`Literal`]s over variables numbered from zero. A
//! clause of one literal `l` is the clause `l ∨ l`. [`solve`] returns a satisfying
//! assignment, or an [`ImplicationCycle`] that proves there is none:
//!
//! ```
//! use campion_graph::two_sat::{Formula, Literal, Satisfiability, solve};
//!
//! let (x, y) = (Literal::positive(0), Literal::positive(1));
//! // x ∨ y, ¬x ∨ y and x ∨ ¬y hold only when x and y are both true.
//! let formula = Formula::new(2, vec![[x, y], [!x, y], [x, !y]])?;
//! let Satisfiability::Satisfiable(assignment) = solve(&formula) else {
//!     panic!("x = y = true satisfies it");
//! };
//! assert_eq!(assignment, [true, true]);
//! assert_eq!(formula.check_assignment(&assignment), Ok(()));
//!
//! // Adding ¬x ∨ ¬y leaves no assignment.
//! let formula = Formula::new(2, vec![[x, y], [!x, y], [x, !y], [!x, !y]])?;
//! let Satisfiability::Unsatisfiable(cycle) = solve(&formula) else {
//!     panic!("every assignment breaks a clause");
//! };
//! assert_eq!(formula.check_cycle(&cycle), Ok(()));
//! # Ok::<(), campion_graph::two_sat::FormulaError>(())
//! ```
//!
//! This solve runs to completion, so it takes no limits. Permuting the clauses can change
//! which assignment or cycle it returns, but never whether the formula is satisfiable.
//!
//! # The algorithm
//!
//! Aspvall, Plass and Tarjan's, in O(n + m) time for n variables and m clauses. The
//! clause `a ∨ b` says that `¬a` implies `b` and that `¬b` implies `a`, so the formula is
//! a [`Digraph`] with a node per literal and those two arcs per clause. A literal implies
//! every literal it reaches. The formula is unsatisfiable exactly when some variable's two
//! literals share a strongly connected component, because then `x` implies `¬x` and
//! `¬x` implies `x`. Otherwise setting each variable so that its true literal's component
//! comes after its false literal's, in a topological order of the condensation, satisfies
//! every clause. [`strongly_connected_components`] numbers the components in such an
//! order.
//!
//! The witness of an unsatisfiable formula takes the first variable `x` whose literals
//! share a component and joins a shortest path from `x` to `¬x` with one from `¬x` back
//! to `x`, each found by a breadth-first search inside that component.
//!
//! - B. Aspvall, M. F. Plass and R. E. Tarjan, A linear-time algorithm for testing the
//!   truth of certain quantified boolean formulas, Information Processing Letters 8(3),
//!   1979.
//!
//! # Checking
//!
//! [`Formula::check_assignment`] confirms that an assignment makes a literal of every
//! clause true. [`Formula::check_cycle`] confirms an [`ImplicationCycle`]: each step's
//! clause holds the negation of the step's literal and the next step's literal, so that
//! literal implies the next one, and the cycle passes through the negation of its first
//! literal. Following it from `x` to `¬x` shows that `x` must be false, and on from `¬x`
//! back to `x` that it must be true. Both checks read the clauses alone and share nothing
//! with the search.

use std::collections::VecDeque;
use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::ops::Not;

use crate::scc::strongly_connected_components;
use crate::{Digraph, EdgeId, NodeId};

mod check;

pub use check::Violation;

/// The most variables a [`Formula`] can have, so that a node per literal fits in a `u32`.
pub const MAX_VARIABLES: u32 = u32::MAX / 2;

/// The most clauses a [`Formula`] can have, so that two arcs per clause fit in a
/// [`Digraph`].
pub const MAX_CLAUSES: usize = (u32::MAX / 4) as usize;

/// A variable or its negation. The variable is numbered from zero, below
/// [`MAX_VARIABLES`], and `!literal` negates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Literal {
    /// Twice the variable, plus one for a negation. It is the literal's node in the
    /// implication graph.
    code: u32,
}

impl Literal {
    /// Returns the literal that is true when `variable` is. Panics if `variable` is not
    /// below [`MAX_VARIABLES`].
    pub const fn positive(variable: u32) -> Self {
        assert!(variable < MAX_VARIABLES, "a variable is below MAX_VARIABLES");
        Self { code: 2 * variable }
    }

    /// Returns the literal that is true when `variable` is false. Panics if `variable` is
    /// not below [`MAX_VARIABLES`].
    pub const fn negative(variable: u32) -> Self {
        assert!(variable < MAX_VARIABLES, "a variable is below MAX_VARIABLES");
        Self { code: 2 * variable + 1 }
    }

    pub const fn variable(self) -> u32 {
        self.code / 2
    }

    pub const fn is_negative(self) -> bool {
        self.code % 2 == 1
    }

    /// Returns whether `assignment`, a value per variable, makes this literal true. Panics
    /// if the assignment has no value for the variable.
    pub fn is_true(self, assignment: &[bool]) -> bool {
        assignment[self.variable() as usize] != self.is_negative()
    }

    fn node(self) -> NodeId {
        NodeId::new(self.code)
    }

    fn of_node(node: NodeId) -> Self {
        Self {
            code: node.index() as u32,
        }
    }
}

impl Not for Literal {
    type Output = Self;

    fn not(self) -> Self {
        Self { code: self.code ^ 1 }
    }
}

/// A conjunction of clauses, each the disjunction of two literals over variables numbered
/// from zero. The clauses keep their order, and a clause of one literal `l` is `[l, l]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Formula {
    variable_count: u32,
    clauses: Vec<[Literal; 2]>,
}

impl Formula {
    /// Checks that every literal's variable is below `variable_count`, and that the counts
    /// are within [`MAX_VARIABLES`] and [`MAX_CLAUSES`].
    pub fn new(variable_count: u32, clauses: Vec<[Literal; 2]>) -> Result<Self, FormulaError> {
        check_size(variable_count, clauses.len())?;
        for (clause, literals) in clauses.iter().enumerate() {
            if let Some(literal) = literals.iter().find(|literal| literal.variable() >= variable_count) {
                return Err(FormulaError::UnknownVariable {
                    clause,
                    variable: literal.variable(),
                    variable_count,
                });
            }
        }
        Ok(Self {
            variable_count,
            clauses,
        })
    }

    pub fn variable_count(&self) -> u32 {
        self.variable_count
    }

    pub fn clauses(&self) -> &[[Literal; 2]] {
        &self.clauses
    }
}

/// Checks the counts of a formula that is yet to be built, so that a generator can refuse
/// them before it draws any clause.
pub(crate) fn check_size(variable_count: u32, clause_count: usize) -> Result<(), FormulaError> {
    if variable_count > MAX_VARIABLES {
        return Err(FormulaError::TooManyVariables { variable_count });
    }
    if clause_count > MAX_CLAUSES {
        return Err(FormulaError::TooManyClauses { clause_count });
    }
    Ok(())
}

/// Whether a [`Formula`] is satisfiable, from [`solve`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Satisfiability {
    /// An assignment that satisfies every clause, a value per variable.
    Satisfiable(Vec<bool>),
    /// A cycle of implications that proves no assignment does.
    Unsatisfiable(ImplicationCycle),
}

/// A closed walk of implications through a literal and its negation, which proves a
/// formula unsatisfiable, as [the module](self#checking) explains.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImplicationCycle {
    /// The walk. Each step's clause makes its literal imply the next step's, and the last
    /// step's the first step's. The negation of the first literal is the literal of a
    /// later step.
    pub steps: Vec<Step>,
}

/// One step of an [`ImplicationCycle`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Step {
    pub literal: Literal,
    /// The position in [`Formula::clauses`] of a clause that holds `!literal` and the next
    /// step's literal. Once `literal` is true, the clause forces that one.
    pub clause: usize,
}

/// Decides whether `formula` is satisfiable, by the algorithm of
/// [the module](self#the-algorithm).
pub fn solve(formula: &Formula) -> Satisfiability {
    let graph = implication_graph(formula);
    let labels = strongly_connected_components(&graph).labels;
    let label = |literal: Literal| labels[literal.node().index()];
    let conflict = (0..formula.variable_count)
        .map(Literal::positive)
        .find(|&literal| label(literal) == label(!literal));
    match conflict {
        Some(literal) => Satisfiability::Unsatisfiable(implication_cycle(&graph, &labels, literal)),
        None => Satisfiability::Satisfiable(
            (0..formula.variable_count)
                .map(|variable| label(Literal::positive(variable)) > label(Literal::negative(variable)))
                .collect(),
        ),
    }
}

/// Builds the graph with a node per literal, numbered by its code, in which clause `c`,
/// `a ∨ b`, gives edge `2c` from `¬a` to `b` and edge `2c + 1` from `¬b` to `a`.
fn implication_graph(formula: &Formula) -> Digraph {
    let ends = formula
        .clauses
        .iter()
        .flat_map(|&[first, second]| [[(!first).node(), second.node()], [(!second).node(), first.node()]])
        .collect();
    Digraph::from_ends(2 * formula.variable_count, ends)
}

/// Returns the cycle from `literal` to its negation and back, which share a component of
/// `labels`.
fn implication_cycle(graph: &Digraph, labels: &[u32], literal: Literal) -> ImplicationCycle {
    let mut steps = shortest_path(graph, labels, literal, !literal);
    steps.extend(shortest_path(graph, labels, !literal, literal));
    ImplicationCycle { steps }
}

/// Returns the steps of a shortest path from `start` to `goal`, without a step for
/// `goal`, by a breadth-first search through the component of `start`, which holds
/// `goal`.
fn shortest_path(graph: &Digraph, labels: &[u32], start: Literal, goal: Literal) -> Vec<Step> {
    let component = labels[start.node().index()];
    // The edge by which the search first entered each node.
    let mut entered_by: Vec<Option<EdgeId>> = vec![None; labels.len()];
    let mut pending = VecDeque::from([start.node()]);
    while let Some(node) = pending.pop_front() {
        if node == goal.node() {
            break;
        }
        for &arc in graph.out_arcs(node) {
            let head = graph.head(arc);
            if labels[head.index()] == component && head != start.node() && entered_by[head.index()].is_none() {
                entered_by[head.index()] = Some(arc.edge());
                pending.push_back(head);
            }
        }
    }
    let mut steps = Vec::new();
    let mut node = goal.node();
    while node != start.node() {
        let edge = entered_by[node.index()].expect("the goal shares the start's component, so the search reached it");
        let [tail, _] = graph.ends(edge);
        steps.push(Step {
            literal: Literal::of_node(tail),
            clause: edge.index() / 2,
        });
        node = tail;
    }
    steps.reverse();
    steps
}

/// The reason a [`Formula`] could not be built.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormulaError {
    /// Clause `clause`, counted from zero, has a literal of `variable`, which is not below
    /// `variable_count`.
    UnknownVariable {
        clause: usize,
        variable: u32,
        variable_count: u32,
    },
    /// `variable_count` exceeds [`MAX_VARIABLES`].
    TooManyVariables { variable_count: u32 },
    /// `clause_count` exceeds [`MAX_CLAUSES`].
    TooManyClauses { clause_count: usize },
}

impl Display for FormulaError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownVariable {
                clause,
                variable,
                variable_count,
            } => write!(
                formatter,
                "clause {clause} has variable {variable}, but the formula has {variable_count} variables"
            ),
            Self::TooManyVariables { variable_count } => {
                write!(
                    formatter,
                    "{variable_count} variables exceed the limit of {MAX_VARIABLES}"
                )
            }
            Self::TooManyClauses { clause_count } => {
                write!(formatter, "{clause_count} clauses exceed the limit of {MAX_CLAUSES}")
            }
        }
    }
}

impl Error for FormulaError {}
