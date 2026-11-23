//! Dominator trees, 2-SAT and Euler trails, the `campion::graph` part of the bridge for
//! these classic problems.
//!
//! Rust gives these as free functions with no workspace, so each returns an opaque result
//! that owns its arrays. Node and arc ids cross as `uint32_t` values. 2-SAT literals cross
//! as `int32_t` values over variables counted from one, as a DIMACS `p cnf` file writes
//! them, so `-v` is the negation of variable `v`. Every result is the one Rust computes,
//! so it matches Rust's exactly.

use campion_graph::euler::{EulerOutcome, Obstruction};
use campion_graph::formats::{self, ReadErrorKind};
use campion_graph::two_sat::{self, Formula, Literal, Satisfiability};
use campion_graph::{ArcId, dominators};

use super::node_ids;

impl From<two_sat::FormulaError> for ffi::FormulaError {
    fn from(error: two_sat::FormulaError) -> Self {
        use two_sat::FormulaError as Refusal;

        match error {
            Refusal::UnknownVariable { .. } => Self::UnknownVariable,
            Refusal::TooManyVariables { .. } => Self::TooManyVariables,
            Refusal::TooManyClauses { .. } => Self::TooManyClauses,
        }
    }
}

impl From<formats::ReadError> for ffi::FormulaError {
    fn from(error: formats::ReadError) -> Self {
        match error.kind {
            ReadErrorKind::Layout { .. } => Self::Layout,
            ReadErrorKind::ClauseLength { .. } => Self::ClauseLength,
            ReadErrorKind::Formula(error) => error.into(),
            ReadErrorKind::EdgeCount { .. } | ReadErrorKind::Build(_) | ReadErrorKind::AmbiguousLayout { .. } => {
                unreachable!("a `p cnf` file has no edges and a known layout")
            }
        }
    }
}

/// Builds a formula whose clause `i` is `firsts[i] ∨ seconds[i]`.
fn formula(variable_count: u32, firsts: &[i32], seconds: &[i32]) -> Result<Formula, ffi::FormulaError> {
    if firsts.len() != seconds.len() {
        return Err(ffi::FormulaError::LiteralCounts);
    }
    // Checked first, because a `Literal` of a variable beyond the limit panics.
    if variable_count > two_sat::MAX_VARIABLES {
        return Err(ffi::FormulaError::TooManyVariables);
    }
    let literal = |signed: i32| {
        let variable = signed.unsigned_abs();
        if variable == 0 || variable > variable_count {
            return Err(ffi::FormulaError::UnknownVariable);
        }
        Ok(if signed > 0 {
            Literal::positive(variable - 1)
        } else {
            Literal::negative(variable - 1)
        })
    };
    let clauses = firsts
        .iter()
        .zip(seconds)
        .map(|(&first, &second)| Ok([literal(first)?, literal(second)?]))
        .collect::<Result<_, ffi::FormulaError>>()?;
    Ok(Formula::new(variable_count, clauses)?)
}

/// Returns `literal` signed, over variables counted from one.
fn signed_literal(literal: Literal) -> i32 {
    // A variable is below `MAX_VARIABLES`, so it and its successor fit in an `i32`.
    let variable = literal.variable() as i32 + 1;
    if literal.is_negative() { -variable } else { variable }
}

impl From<Satisfiability> for ffi::TwoSatOutcome {
    fn from(found: Satisfiability) -> Self {
        match found {
            Satisfiability::Satisfiable(assignment) => Self {
                assignment: Some(assignment),
                cycle_literals: Vec::new(),
                cycle_clauses: Vec::new(),
            },
            Satisfiability::Unsatisfiable(cycle) => Self {
                assignment: None,
                cycle_literals: cycle.steps.iter().map(|step| signed_literal(step.literal)).collect(),
                // A formula has at most `MAX_CLAUSES` clauses, so a position fits in a `u32`.
                cycle_clauses: cycle.steps.iter().map(|step| step.clause as u32).collect(),
            },
        }
    }
}

/// Returns arc ids as the `uint32_t` values C++ reads.
fn arc_ids(arcs: &[ArcId]) -> Vec<u32> {
    arcs.iter().map(|arc| arc.index() as u32).collect()
}

impl From<EulerOutcome> for ffi::EulerTrail {
    fn from(found: EulerOutcome) -> Self {
        use ffi::EulerStatus as Status;

        let (status, arcs, nodes) = match found {
            EulerOutcome::Circuit(arcs) => (Status::Circuit, arc_ids(&arcs), Vec::new()),
            EulerOutcome::Trail(arcs) => (Status::Trail, arc_ids(&arcs), Vec::new()),
            EulerOutcome::Obstruction(Obstruction::Unbalanced(nodes)) => {
                (Status::Unbalanced, Vec::new(), node_ids(&nodes))
            }
            EulerOutcome::Obstruction(Obstruction::Disconnected(nodes)) => {
                (Status::Disconnected, Vec::new(), node_ids(&nodes))
            }
        };
        Self { status, arcs, nodes }
    }
}

impl From<dominators::DominatorTree> for ffi::DominatorTree {
    fn from(found: dominators::DominatorTree) -> Self {
        Self {
            immediate_dominators: found
                .immediate_dominators
                .iter()
                .map(|dominator| dominator.map_or(-1, |node| node.index() as i64))
                .collect(),
            low_high_order: node_ids(&found.low_high_order),
            depth_sum: found.depth_sum,
        }
    }
}

#[diplomat::bridge]
#[allow(
    clippy::needless_lifetimes,
    reason = "Diplomat requires named lifetimes on borrowed returns"
)]
#[diplomat::abi_rename = "campion_graph_{0}"]
#[diplomat::attr(auto, namespace = "graph")]
pub mod ffi {
    use campion_graph::formats::cnf;
    use campion_graph::two_sat::{Formula, solve as decide};
    use campion_graph::{NodeId, dominators, euler};

    use super::formula;
    use crate::graph::ffi::{Digraph, Graph};
    use crate::guarded;

    /// Why `dominator_tree` returned no tree.
    pub enum DominatorError {
        /// The root is not below the node count.
        UnknownRoot,
        /// Campion panicked, which is a bug.
        Panic,
    }

    /// Each node's immediate dominator, a low-high order of the nodes the root reaches,
    /// and the sum of their depths in the tree.
    #[diplomat::opaque]
    pub struct DominatorTree {
        pub(super) immediate_dominators: Vec<i64>,
        pub(super) low_high_order: Vec<u32>,
        pub(super) depth_sum: u64,
    }

    impl DominatorTree {
        /// Per node, its immediate dominator, or -1 for the root and for each node the
        /// root cannot reach.
        pub fn immediate_dominators<'a>(&'a self) -> &'a [i64] {
            &self.immediate_dominators
        }

        /// The nodes the root reaches, root first, in a low-high order of the tree,
        /// which certifies it.
        pub fn low_high_order<'a>(&'a self) -> &'a [u32] {
            &self.low_high_order
        }

        /// The sum over the reachable nodes of their depth in the tree, where the root
        /// has depth zero.
        pub fn depth_sum(&self) -> u64 {
            self.depth_sum
        }
    }

    /// Finds the immediate dominator of every node that `root` reaches in `graph` with
    /// Lengauer and Tarjan's algorithm, and a low-high order of their tree with Georgiadis
    /// and Tarjan's.
    pub fn dominator_tree(graph: &Digraph, root: u32) -> Result<Box<DominatorTree>, DominatorError> {
        guarded(DominatorError::Panic, || {
            let instance =
                dominators::Instance::new(&graph.0, NodeId::new(root)).map_err(|_| DominatorError::UnknownRoot)?;
            Ok(Box::new(dominators::dominator_tree(&instance).into()))
        })
    }

    /// Why `TwoSatFormula::create`, `TwoSatFormula::read` or `two_sat` returned no result.
    pub enum FormulaError {
        /// A literal is 0 or names a variable beyond the variable count.
        UnknownVariable,
        /// `firsts` and `seconds` have different lengths.
        LiteralCounts,
        /// There are more than 2^31 - 1 variables.
        TooManyVariables,
        /// There are more than 2^30 - 1 clauses.
        TooManyClauses,
        /// The file does not have the layout of a DIMACS `p cnf` file.
        Layout,
        /// A clause of the file has no literal or more than two.
        ClauseLength,
        /// Campion panicked, which is a bug.
        Panic,
    }

    /// A 2-SAT formula, a conjunction of clauses that each hold one or two literals,
    /// which never changes once it is built.
    #[diplomat::opaque]
    pub struct TwoSatFormula(Formula);

    impl TwoSatFormula {
        /// Builds the formula whose clause `i` is `firsts[i] ∨ seconds[i]`, over variables
        /// 1 to `variable_count`. Literal `v` is variable `v` and `-v` its negation, and a
        /// clause of one literal `l` repeats it, as `l ∨ l`.
        pub fn create(
            variable_count: u32,
            firsts: &[i32],
            seconds: &[i32],
        ) -> Result<Box<TwoSatFormula>, FormulaError> {
            guarded(FormulaError::Panic, || {
                Ok(Box::new(TwoSatFormula(formula(variable_count, firsts, seconds)?)))
            })
        }

        /// Reads a DIMACS `p cnf` file whose clauses each hold one or two literals.
        /// `input` holds the file's bytes, already decompressed.
        pub fn read(input: &[u8]) -> Result<Box<TwoSatFormula>, FormulaError> {
            guarded(FormulaError::Panic, || Ok(Box::new(TwoSatFormula(cnf::read(input)?))))
        }

        pub fn variable_count(&self) -> u32 {
            self.0.variable_count()
        }

        pub fn clause_count(&self) -> u32 {
            // A formula has at most 2^30 - 1 clauses.
            self.0.clauses().len() as u32
        }
    }

    /// A satisfying assignment, or a closed walk of implications through a literal and
    /// its negation, which proves the formula unsatisfiable.
    #[diplomat::opaque]
    pub struct TwoSatOutcome {
        pub(super) assignment: Option<Vec<bool>>,
        pub(super) cycle_literals: Vec<i32>,
        pub(super) cycle_clauses: Vec<u32>,
    }

    impl TwoSatOutcome {
        pub fn is_satisfiable(&self) -> bool {
            self.assignment.is_some()
        }

        /// Per variable, its value in an assignment that satisfies every clause, so entry
        /// `i` is the value of variable `i + 1`. It is empty if the formula is
        /// unsatisfiable.
        pub fn assignment<'a>(&'a self) -> &'a [bool] {
            self.assignment.as_deref().unwrap_or_default()
        }

        /// The literals of the implication cycle, signed, or empty if the formula is
        /// satisfiable. Clause `cycle_clauses()[i]` holds the negation of literal `i` and
        /// literal `i + 1`, wrapping round at the end.
        pub fn cycle_literals<'a>(&'a self) -> &'a [i32] {
            &self.cycle_literals
        }

        /// The position of each step's clause in the formula, counted from zero.
        pub fn cycle_clauses<'a>(&'a self) -> &'a [u32] {
            &self.cycle_clauses
        }
    }

    /// Decides whether `formula` is satisfiable with Aspvall, Plass and Tarjan's algorithm.
    pub fn two_sat(formula: &TwoSatFormula) -> Result<Box<TwoSatOutcome>, FormulaError> {
        guarded(FormulaError::Panic, || Ok(Box::new(decide(&formula.0).into())))
    }

    /// Why `euler_trail` returned no result. Every graph has one, so only a bug can cause
    /// this.
    pub enum EulerError {
        /// Campion panicked, which is a bug.
        Panic,
    }

    /// What `euler_trail` found.
    pub enum EulerStatus {
        /// A trail that uses every edge once and ends where it starts.
        Circuit,
        /// A trail that uses every edge once and ends elsewhere, because no circuit
        /// exists.
        Trail,
        /// The unbalanced nodes, whose imbalance adds up to more than two, so no trail
        /// exists.
        Unbalanced,
        /// Two nodes that both have an edge but lie in different weakly connected
        /// components, so no trail exists.
        Disconnected,
    }

    /// An Euler trail as its arcs in order, or the obstruction that proves none exists.
    #[diplomat::opaque]
    pub struct EulerTrail {
        pub(super) status: EulerStatus,
        pub(super) arcs: Vec<u32>,
        pub(super) nodes: Vec<u32>,
    }

    impl EulerTrail {
        pub fn status(&self) -> EulerStatus {
            self.status
        }

        /// The arcs of a circuit or trail, in order, or empty for an obstruction. Arc
        /// `2e` traverses edge `e` from its first end to its second, and `2e + 1` back.
        pub fn arcs<'a>(&'a self) -> &'a [u32] {
            &self.arcs
        }

        /// The nodes of an obstruction: the unbalanced nodes in ascending order, or the
        /// two disconnected nodes. It is empty for a circuit or trail.
        pub fn nodes<'a>(&'a self) -> &'a [u32] {
            &self.nodes
        }
    }

    /// Finds an Euler circuit of `graph` if one exists, otherwise an Euler trail,
    /// otherwise an obstruction, with Hierholzer's algorithm. The graph is copied,
    /// because a Rust Euler instance owns its graph.
    #[diplomat::attr(cpp, rename = "euler_trail")]
    pub fn euler_trail_undirected(graph: &Graph) -> Result<Box<EulerTrail>, EulerError> {
        guarded(EulerError::Panic, || {
            let instance = euler::Instance::Undirected(graph.0.clone());
            Ok(Box::new(euler::solve(&instance).into()))
        })
    }

    /// Finds an Euler circuit of `graph`, which traverses each edge forward only, if one
    /// exists, otherwise an Euler trail, otherwise an obstruction.
    #[diplomat::attr(cpp, rename = "euler_trail")]
    pub fn euler_trail_directed(graph: &Digraph) -> Result<Box<EulerTrail>, EulerError> {
        guarded(EulerError::Panic, || {
            let instance = euler::Instance::Directed(graph.0.clone());
            Ok(Box::new(euler::solve(&instance).into()))
        })
    }
}
