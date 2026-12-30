//! Proofs of exact solves, checked with VeriPB, and the local-polytope
//! encoding of an instance as the OPB model that they refer to.
//!
//! [`write_opb`] writes an `i64`, `i128` or [`Lex`] instance from the
//! caller's original tables, a `Lex` one through the proof's fold
//! ([Lexicographic costs](#lexicographic-costs)).
//! [`solve_exact`] runs [`exact::solve`] and also writes the model, under the
//! solve's assumptions, and a VeriPB proof of the result's bounds, and
//! [`solve_exact_observed`] also reports the solve's progress as
//! [`exact::solve_observed`] does. [`solve_lns`] runs [`lns::solve`] and
//! writes the model and a proof of the bounds its solutions give, and
//! [`solve_fusion`] does the same for [`fusion::solve`]. The
//! encoding shares nothing with the solvers, like the solution checker, so
//! that a mistake in one cannot hide behind a mistake in the other. `f64`
//! costs are not exact and are refused.
//!
//! # Coefficient range
//!
//! A proof's numbers are `i128` and its `pol` factors `u128`, for every cost
//! type; VeriPB's integers are unbounded. Integer costs widen to `i128`, so
//! an `i64` proof writes the same numbers as before, and lexicographic costs
//! fold into it ([Lexicographic costs](#lexicographic-costs)). The builder
//! keeps the sums of an instance's option widths and shifts finite, so every
//! number of the model fits the cost type. The log's own sums, products and negations are
//! checked: a step whose number would leave `i128`, or whose factor would
//! leave `u128`, ends the search with [`ProofError::CoefficientRange`]. With
//! `i64` costs that cannot happen. With `i128` costs it can, for instance
//! when the guard of a stopped HBFS solve sums the positive costs of a large
//! instance. An infinite cost, `i64::MAX` or `i128::MAX`, is never a
//! coefficient: the encoding writes no variable for a forbidden option or
//! entry, and the log tests for ∞ before it widens a cost.
//!
//! # Variables
//!
//! Every name uses the original ids, so later proof steps can name any option
//! or option pair:
//!
//! - `x{node}_{option}` is true when the node takes the option. Every option
//!   has one, forbidden options too.
//! - `y{edge}_{a}_{b}` is true when the endpoints of a node pair take options
//!   `a` and `b`. The encoding sums the parallel edges between two nodes into
//!   one table, and `edge` is the lowest id among them. Options `a` belong to
//!   [`Edge::first`](crate::Edge::first) and `b` to
//!   [`Edge::second`](crate::Edge::second), the stored orientation, which the
//!   parallel edges share. Only finite entries of the summed table have a
//!   `y`: an option pair that any of the edges forbids has none. Only tuple
//!   pairs, below, have `y` variables in the model; a proof introduces a
//!   clause pair's when it needs them.
//!
//! These names follow VeriPB's OPB dialect. Tools that accept only the strict
//! OPB of the pseudo-Boolean competition, with names `x1`, `x2` and so on,
//! cannot read them.
//!
//! A node pair maps to its edges as follows: the pair named `e` holds edge `e`
//! and every later edge with the same endpoints. Pairs are numbered in order
//! of their lowest edge id, which is also the order of the exact solver's
//! graph edges, so a proof step can name a solver edge's marginals.
//!
//! A pair whose summed table has finite entries that all cost the same, its
//! common cost, is a *clause pair*, and the model writes it as clauses.
//! A pair without finite entries is a clause pair with common cost 0. Every
//! other pair is a *tuple pair*, with `y` variables and marginals. On the
//! compiler track every pair costs 0 or ∞, so every pair is a clause pair.
//!
//! # Objective
//!
//! `min:` sums each node's option costs times its `x` variables, in node order,
//! then each tuple pair's summed entries times its `y` variables, in pair
//! order and row-major, and ends with a constant, the sum of the clause
//! pairs' common costs, unless that is 0. Zero and infinite costs are left
//! out. On every solution the objective equals the cost over the original
//! tables, which is what solvers report. When the instance has a decimal
//! scale, a comment line `* costs are scaled by 10^{digits}` follows the
//! objective, and the objective holds the stored, scaled integers.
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
//! 3. For each node pair `e` in order, with endpoints `i` (first) and `j`
//!    (second):
//!    - for a tuple pair, the marginals as pairs of constraints: for each
//!      option `a` of `i`, `Σ_b 1 y{e}_{a}_{b} -1 x{i}_{a} >= 0 ;` then
//!      `Σ_b -1 y{e}_{a}_{b} 1 x{i}_{a} >= 0 ;`, over the finite entries of
//!      row `a`; then, for each option `b` of `j`, the same pair over the
//!      finite entries of column `b`, with `x{j}_{b}`. A row or column
//!      without finite entries still gets its pair, which forces the `x`
//!      false, so a tuple pair has `2·(dᵢ + dⱼ)` constraints;
//!    - for a clause pair, `1 ~x{i}_{a} 1 ~x{j}_{b} >= 1 ;` for each forbidden
//!      entry `(a, b)`, row-major.
//! 4. For [`solve_exact`] only, each assumption in order as a unit: `1 x >= 1 ;`
//!    for an assignment and `1 ~x >= 1 ;` for a removal. [`write_opb`] writes
//!    none.
//!
//! The header counts the variables and constraints.
//!
//! # Proofs
//!
//! A proof of [`solve_exact`] logs, in VeriPB's format 3.0:
//!
//! - every improving solution, as `soli`, from the warm start or the RN seed
//!   to the last one the search found, with its cost in the caller's scale.
//!   It lists every variable that the proof knows by then, `y`, `z` and `t`
//!   included, each true exactly where the solution puts it, so that VeriPB
//!   finds every constraint satisfied without propagating the solution;
//! - the introduction of a clause pair's `y` variables and marginals, by
//!   `red` steps that define each `y` as the conjunction of its two `x`, and
//!   a `core` step that moves those definitions to the core set, when a step
//!   first needs them: before the normalisation step for a pair whose
//!   common cost exceeds its normalisation shift, which that step subtracts,
//!   and otherwise at the first cost move on the pair. They hold for the
//!   rest of the proof;
//! - the root's reasoning: one step that subtracts the normalisation shifts,
//!   a unit for each option that the root removes, and a step that sums the
//!   root's cost moves, its Δ-certificate, into the root's lower bound;
//! - the search below the root, under each search node's decisions P: a
//!   `pol` that takes the node's cost moves into its bound, with the
//!   cancellations that keep its reparametrised costs over unassigned
//!   literals non-negative, and adds the last solution when a step uses the
//!   bound; the RUP clause ¬P ∨ ¬x for each option it removes by the bound
//!   or an ∞ support; and the RUP clause ¬P when it fails, completes to a
//!   leaf, or has closed every branch. Every such RUP lists hints, the
//!   constraints that propagate it, which keeps it cheap to check. The
//!   root's clause is the empty one;
//! - `conclusion BOUNDS`: the last solution's cost twice, or `INF` twice, if
//!   the search finished without cutting a branch by the discrepancy limit,
//!   which proves optimality or infeasibility, and
//!   otherwise the root's lower bound, or the offset if the search stopped
//!   before the root, or under HBFS the larger bound it reported, and the
//!   last solution's cost, or `INF` if there is none.
//!
//! Each node's steps are deleted once its parent holds its clause. Which node
//! the search branches on and in which order it tries the values are not
//! logged, since the clauses hold whatever the order. The steps rely on
//! propagation reaching its fixpoint at every node, which [`solve_exact`]
//! asks for. A stopped solve reports a lower bound of at least the root's, so
//! its proof claims no more than the solver.
//!
//! A proof covers RN seeds, warm starts, assumptions, negative costs,
//! forbidden entries, both branching modes, RII and RM. For each elimination
//! of a node i between j and k, it introduces the literals of {j, k} if no edge
//! of the instance gave them, defines a triple literal t ⇔ y_ij ∧ x_k for
//! each option triple, and derives the facts that sum the triples to each
//! `y` and `z` of the triangle. D takes in multiples of these facts that
//! carry the created edge's costs, and an entry the created edge forbids
//! gets the clause ¬P ∨ ¬z. Unlike the steps above, the facts are kept for
//! the whole proof. RM, which merges i into a neighbour j that determines
//! it, is logged as one such elimination of i between j and each other
//! neighbour k: the missing ∞ tuples leave each option of j one option of i,
//! so the created edge's costs are the least cost through i. Bounds and
//! costs are in the caller's scale: the objective's.
//!
//! Proofs also cover dead-end elimination ([`Config::dee`]) in depth-first
//! search without restarts, RII or RM. The proof turns on
//! `strengthening_to_core` after its header, and logs each dominance
//! removal of option b of node i, with witness a, as the clause ¬P ∨ ¬x_ib
//! by redundance-based strengthening: the witness moves i to a and every
//! node that RI folded into i to its best response, and swaps i's rows on
//! its other pairs. When it changes the objective, a subproof refutes the
//! objective goal and each solution's goal with one `pol` of marginals and
//! exactly-ones and a RUP. If b has no partner below the top on some pair,
//! a RUP derives the clause without `red`. The clauses stay in the core for
//! the whole proof.
//!
//! Proofs also cover virtual arc consistency ([`Config::vac`]) without RII
//! or RM. The search then runs on the instance with every cost multiplied
//! by K, and the proof follows it in that scale. The root's first step
//! after the normalisation multiplies it by K, so every D bounds K times
//! the objective, and each step that uses the bound adds K times the last
//! solution's objective ≤ cost − 1, so that it prunes at the scaled cutoff
//! that the search uses. Solutions stay in the caller's scale. Only the
//! root's bound needs a division: a step adds to the root's D each literal
//! axiom times the literal's reparametrised cost modulo K, which leaves
//! every coefficient a multiple of K, and divides by K, which rounds the
//! scaled c₀ up to the bound that the solve reports. VeriPB's integers have
//! no size limit, so it checks the proof for every K that the solve
//! accepts.
//!
//! Proofs also cover hybrid best-first search
//! ([`Strategy::Hbfs`](exact::Strategy::Hbfs)). A node that a suspended dive
//! leaves open keeps its clauses, and its ¬P follows once every branch below
//! it is closed, whichever dive closes it. A branch that HBFS prunes by its
//! region's bound gets its clause from the node's C or from the clause of
//! the dive's restored node. Nodes still open when the solve ends are
//! refuted under the last solution's bound by a final walk over them.
//!
//! Proofs also cover depth-first search with Luby restarts
//! ([`Strategy::LubyDfs`](exact::Strategy::LubyDfs)). The search keeps no
//! clause across a restart, so at each restart the proof deletes the steps
//! of the abandoned run's open nodes and their children's clauses, and
//! keeps its solutions. Each run is logged as DFS, and the last, which
//! exhausts the tree, alone derives the root's empty clause. A stopped solve
//! proves the root's bound, as under DFS.
//!
//! Proofs also cover the LAP clique slot ([`Config::lap`]) under DFS and
//! Luby restarts, without dead-end elimination, VAC, RII or RM. Each
//! resource's at-most-one follows from its pairwise clauses by `pol` steps,
//! once for the whole proof; a tuple pair's clause comes first by RUP from
//! its marginals. A node that the slot fails, or a branch that only the
//! slot's floor prunes, is refuted by one `pol` that adds to D each clique
//! node's exactly-one times its dual and each resource's at-most-one times
//! the negated dual, with the cancellations that keep D clean, and the last
//! solution. A clique without an assignment is refuted by a Hall set: the
//! exactly-ones of its rows plus the at-most-ones of the resources they
//! reach. A forced-pair removal of option a of node i gets the clause
//! ¬P ∨ ¬x_ia by the same `pol` over the duals of i's clique with i held to
//! a's column, without i's exactly-one, or by that matrix's Hall set. Each
//! such step is deleted after its RUP. A stopped solve proves the root's D,
//! without the slot.
//!
//! Proofs also cover solves under a discrepancy limit
//! ([`Inputs::discrepancy_limit`](exact::Inputs::discrepancy_limit)), under
//! DFS and Luby restarts. A node with a cut branch, or with a child that has
//! one, derives no clause when it closes and deletes its steps, so the
//! root's empty clause never follows, and the proof concludes the root's
//! lower bound, as for a stopped solve. The solver reports a lower bound of
//! at least that, from the bounds of the cut regions.
//!
//! Proofs also cover large neighbourhood search ([`solve_lns`]). Its repairs
//! search under assumptions that fix every node outside a neighbourhood, so
//! what they derive holds only under those assumptions, and none of their
//! steps is logged. The model has no assumptions. The proof logs the start
//! solution and each improving solution as `soli`, and concludes `BOUNDS`
//! with the offset, from the normalisation step, and the last solution's
//! cost, or `INF` if there is none. Like the result of LNS, it never proves
//! optimality or infeasibility.
//!
//! A stopped HBFS solve can report a lower bound L above the root's: the
//! highest of the lower bounds it reported while it ran, each the least of
//! the incumbent's cost and the bounds of the regions not yet closed. Its
//! proof introduces the guard `lb` by two `red` steps, one implying that
//! the objective reaches L when `lb` is false, the other that it stays
//! below L when `lb` is true. Refuting every open node under the second
//! gives the unit `~lb`, which with the first proves that the objective
//! reaches L, the conclusion's lower bound.
//!
//! # Lexicographic costs
//!
//! A [`Lex`] instance is proved through one linear fold of its costs into
//! integers, F(v) = Σ w_k·v_k, with the weights of
//! [`Fold::covering`](crate::lex::Fold::covering); ∞ stays ∞. The model is
//! the model of the folded instance: [`write_opb`] writes the bytes it
//! writes for `Fold::covering(&instance)?.instance(&instance)?`, every
//! objective coefficient is the fold of its entry, and every number of the
//! proof, its solutions' costs and its conclusion included, is a folded
//! one. Those weights count each table's range together with 0, so they can
//! be larger than those of [`lex::fold`](crate::lex::fold) and of
//! `campion pbqp convert --fold`, and the two folds of a cost can differ:
//! read a proof's numbers back with `Fold::covering`.
//!
//! The search runs on the lexicographic costs, and the proof logs it as it
//! logs an integer search, in folded numbers. Most of its steps hold for
//! the fold because F is linear: the log's residuals, cost moves and c₀ are
//! the folds of the kernel's, so every equality holds as it does for
//! integers. F also keeps the order of complete assignments: two complete
//! totals differ in each component by at most its spread, so their folds
//! order and tie as the totals do ([`Fold`]). Spreads that
//! count 0 also keep the order of each entry against 0, so every normalised
//! cost, an entry less its table's shift, folds to at least 0, and the
//! folded optimum is the fold of the lexicographic one. A leaf, whose cost
//! is a complete total, needs nothing more.
//!
//! The other steps rest on an order fact about working costs: that a
//! residual stays non-negative, or that c₀ plus some residuals reaches the
//! top. The fold need not keep those: the residual [1, −10] is above 0, but
//! folds to −7 under the weights 3 and 1. The log checks each such fact in
//! folded numbers before it writes the step, and a fact that fails stops
//! the solve with [`ProofError::FoldReach`], so that no step it writes is
//! wrong:
//!
//! | Step | Fact checked under the fold |
//! |---|---|
//! | Cancellations after cost moves | Each literal whose residual a move lowered, but an option that P sets false, has a residual of at least 0. |
//! | Removal by the bound | c₀ plus the option's residual reaches the top. |
//! | Failure, at the root or below | c₀ reaches the top, or a node has no option left. |
//! | Branch that DFS or HBFS prunes | c₀ plus the residual of the option it assigns, or the least over the other live options for a removal, reaches the top. |
//! | HBFS branch pruned by the floor | The dive base's c₀ reaches the top, or the c₀ of the ancestor that justifies the floor, or the bound of its child on the path. |
//! | HBFS closing walk | Each walked node's C at the top, its children's clauses and the clauses of the children it walked refute every live option of the node it branches on. |
//! | RII and RM | Each surplus of the created edge over a `z` is at least 0, and each raise of a live option at most its residual. |
//! | Dead-end elimination | An open partner of the removed option is finite with the witness, and the certificate leaves no literal unbounded and stays below its degree. |
//!
//! A step's equalities need no check, and neither do steps about complete
//! assignments: the leaves and the solutions. Under integer costs the same
//! facts are debug assertions.
//!
//! A stopped solve's proof concludes the fold of the root's lexicographic
//! bound B, under every strategy: the log checks nothing at the finish.
//! Under HBFS the reported bound is a lexicographic one, which the closing
//! walk's facts could not rest on, so the proof keeps the root's. The folded
//! bound bounds the folded objective of every solution. It also proves B
//! itself, every solution x reaching x ≥ B lexicographically, when each
//! component k of B after the first, in the scale of the instance's costs
//! with its offset included, lies between the sum over the table uses of
//! the least of the table's smallest finite component k and 0, and the sum
//! of the largest of its largest and 0. Every complete total x lies there
//! too, so x and B differ in each later component by at most its spread
//! under `Fold::covering`, and F orders them as it orders two complete
//! totals.
//!
//! The components follow the range rule of every
//! lexicographic instance: for each component k, the sum over the table
//! uses of the table's largest finite |component k| is at most 2⁴⁷, which
//! the instance builder enforces with
//! [`BuildError::ComponentRange`](crate::BuildError::ComponentRange).
//! [`ProofError::FoldRange`], or [`EncodeError::FoldRange`] from
//! [`write_opb`], refuses an instance before anything is written when a
//! weight, a folded cost or a sum of folded costs leaves `i128`, and
//! [`ProofError::CoefficientRange`] stops a solve whose fold of a working
//! cost leaves it. VAC needs integer costs with or without a proof.
//!
//! # Example
//!
//! ```
//! use campion_pbqp::Instance;
//! use campion_pbqp::proof::write_opb;
//!
//! const FORBIDDEN: i64 = i64::MAX;
//!
//! // A clause pair: every finite entry costs 3.
//! let mut builder = Instance::<i64>::builder();
//! let first = builder.add_node(vec![1, FORBIDDEN])?;
//! let second = builder.add_node(vec![0, 2])?;
//! let matrix = builder.add_matrix(2, 2, vec![FORBIDDEN, 3, 3, 3])?;
//! builder.add_edge(first, second, matrix)?;
//! let instance = builder.build()?;
//!
//! let mut opb = Vec::new();
//! write_opb(&instance, &mut opb).unwrap();
//! assert_eq!(
//!     String::from_utf8(opb).unwrap(),
//!     "* #variable= 4 #constraint= 6\n\
//!      min: 1 x0_0 2 x1_1 3 ;\n\
//!      1 x0_0 1 x0_1 >= 1 ;\n\
//!      -1 x0_0 -1 x0_1 >= -1 ;\n\
//!      1 x1_0 1 x1_1 >= 1 ;\n\
//!      -1 x1_0 -1 x1_1 >= -1 ;\n\
//!      1 ~x0_1 >= 1 ;\n\
//!      1 ~x0_0 1 ~x1_0 >= 1 ;\n"
//! );
//! # Ok::<(), campion_pbqp::BuildError>(())
//! ```

mod encoding;
mod log;

use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::io::{self, Write};
use std::num::{NonZeroU32, NonZeroUsize};
use std::ops::ControlFlow;

use campion_core::{Lex, Limits, Outcome, SolutionChecker};

use crate::exact::{self, Config, Inputs, SolveError, Solved};
use crate::lex::Fold;
use crate::model::{Assignment, EdgeId, Instance, NodeId};
use crate::propagation::Stop;
use crate::search::Incumbent;
use crate::{fusion, lns};
use encoding::Encoding;
use log::ProofLog;

/// A variable of the encoding, named by original ids.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Variable {
    /// True when the node takes the option. Displayed as `x{node}_{option}`.
    Node { node: NodeId, option: usize },
    /// True when the endpoints of the node pair whose lowest edge id is
    /// `edge` take this pair of options, with the options of
    /// [`Edge::first`](crate::Edge::first) and
    /// [`Edge::second`](crate::Edge::second). Displayed as
    /// `y{edge}_{first_option}_{second_option}`.
    Edge {
        edge: EdgeId,
        first_option: usize,
        second_option: usize,
    },
    /// True when nodes `first` < `second`, which no edge of the instance
    /// joins, take this pair of options. A proof introduces these when RII
    /// joins the two nodes. Displayed as
    /// `z{first}_{second}_{first_option}_{second_option}`.
    Product {
        first: NodeId,
        second: NodeId,
        first_option: usize,
        second_option: usize,
    },
    /// True when the entry `options[0]`, `options[1]` of the node pair of
    /// `eliminated` and `first` is true and `second` takes `options[2]`: the
    /// three nodes take these options. A proof introduces these when RII
    /// eliminates `eliminated` between `first` < `second`. Displayed as
    /// `t{eliminated}_{first}_{second}_{a}_{b}_{c}`.
    Triple {
        eliminated: NodeId,
        first: NodeId,
        second: NodeId,
        options: [usize; 3],
    },
    /// The guard of the conclusion of a stopped HBFS solve: true unless the
    /// objective reaches the reported lower bound. Displayed as `lb`.
    Bound,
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
            Self::Product {
                first,
                second,
                first_option,
                second_option,
            } => write!(
                formatter,
                "z{}_{}_{first_option}_{second_option}",
                first.index(),
                second.index()
            ),
            Self::Triple {
                eliminated,
                first,
                second,
                options: [a, b, c],
            } => write!(
                formatter,
                "t{}_{}_{}_{a}_{b}_{c}",
                eliminated.index(),
                first.index(),
                second.index()
            ),
            Self::Bound => write!(formatter, "lb"),
        }
    }
}

/// A cost type that [`write_opb`] and [`solve_exact`] accept: `i64`,
/// `i128` and [`Lex`], which they encode and whose solves they log, `Lex`
/// through the proof's fold (see [Lexicographic
/// costs](self#lexicographic-costs)); and `f64`, which they refuse because
/// its costs are not exact.
///
/// The trait is sealed; other crates cannot implement it.
pub trait ProofCost: exact::ExactCost + Copy + sealed::Sealed {}

impl ProofCost for i64 {}
impl ProofCost for i128 {}
impl<const K: usize> ProofCost for Lex<K> {}
impl ProofCost for f64 {}

/// An exact cost type whose solves the proof logs. Each cost maps to an
/// `i128`, the proof's number for it, and the log computes in `i128` with
/// checked arithmetic (see the [module documentation](self)).
pub(crate) trait LoggedCost: exact::ExactCost + Copy + Ord {
    /// What maps a cost to the proof's number: nothing for `i64` and `i128`,
    /// which widen, and the proof's weights for [`Lex`], which folds.
    type Weights;

    /// Whether the log checks, as it writes each step, the order facts about
    /// working costs that the step rests on (see [Lexicographic
    /// costs](self#lexicographic-costs)). A widened cost orders as the
    /// kernel's does, so without the checks those facts are debug
    /// assertions.
    const CHECKS_ORDER: bool;

    /// Returns the weights of `instance`'s proof.
    ///
    /// # Errors
    ///
    /// Returns [`FoldRange`] if a weight, a folded cost or a sum of folded
    /// costs leaves `i128`.
    fn weights(instance: &Instance<Self>) -> Result<Self::Weights, FoldRange>;

    /// Returns the proof's number for this finite cost, or `None` if it
    /// leaves `i128`.
    fn scalar(self, weights: &Self::Weights) -> Option<i128>;
}

impl LoggedCost for i64 {
    type Weights = ();
    const CHECKS_ORDER: bool = false;

    fn weights(_instance: &Instance<Self>) -> Result<(), FoldRange> {
        Ok(())
    }

    fn scalar(self, _weights: &()) -> Option<i128> {
        Some(self.into())
    }
}

impl LoggedCost for i128 {
    type Weights = ();
    const CHECKS_ORDER: bool = false;

    fn weights(_instance: &Instance<Self>) -> Result<(), FoldRange> {
        Ok(())
    }

    fn scalar(self, _weights: &()) -> Option<i128> {
        Some(self)
    }
}

impl<const K: usize> LoggedCost for Lex<K> {
    type Weights = Fold<K>;
    const CHECKS_ORDER: bool = true;

    /// Returns the zero-inclusive fold of [`Fold::covering`], after building
    /// the folded instance, whose builder bounds every sum of folded costs
    /// that the model and a complete assignment reach.
    fn weights(instance: &Instance<Self>) -> Result<Fold<K>, FoldRange> {
        let fold = Fold::covering(instance).map_err(|_| FoldRange)?;
        fold.instance(instance).map_err(|_| FoldRange)?;
        Ok(fold)
    }

    fn scalar(self, weights: &Fold<K>) -> Option<i128> {
        weights.cost(self).ok()
    }
}

/// The proof's fold of an instance's lexicographic costs leaves `i128`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FoldRange;

mod sealed {
    use std::io::Write;

    use campion_core::Limits;

    use super::{EncodeError, Encoding, LoggedCost, ProofError};
    use crate::exact::{Config, Inputs, Observer, Solved};
    use crate::model::Instance;
    use crate::{fusion, lns};

    pub trait Sealed: Sized {
        /// Returns the error that refuses `instance`, for this cost type or
        /// for its fold, or `None` if its solves are logged.
        fn refusal(instance: &Instance<Self>) -> Option<ProofError>;

        /// Runs [`super::write_opb`] on exact costs, or refuses other ones
        /// before writing anything.
        fn write_opb(instance: &Instance<Self>, out: impl Write) -> Result<(), EncodeError>;

        /// Runs [`super::solve_exact_observed`] on exact costs, or refuses
        /// other ones before writing anything.
        fn solve_exact(
            instance: &Instance<Self>,
            config: Config,
            inputs: &Inputs,
            opb: impl Write,
            proof: impl Write,
            observer: &mut (impl Observer<Self> + ?Sized),
        ) -> Result<Solved<Self>, ProofError>;

        /// Runs [`super::solve_lns`] on exact costs, or refuses other ones
        /// before writing anything.
        fn solve_lns(
            instance: &Instance<Self>,
            config: lns::Config,
            limits: Limits,
            opb: impl Write,
            proof: impl Write,
        ) -> Result<lns::Solved<Self>, ProofError>;

        /// Runs [`super::solve_fusion`] on exact costs, or refuses other
        /// ones before writing anything.
        fn solve_fusion(
            instance: &Instance<Self>,
            config: fusion::Config,
            limits: Limits,
            opb: impl Write,
            proof: impl Write,
        ) -> Result<fusion::Solved<Self>, ProofError>;
    }

    impl<C: LoggedCost> Sealed for C {
        fn refusal(instance: &Instance<Self>) -> Option<ProofError> {
            C::weights(instance).err().map(ProofError::from)
        }

        fn write_opb(instance: &Instance<Self>, out: impl Write) -> Result<(), EncodeError> {
            Encoding::new(instance, &[])?.write(out)?;
            Ok(())
        }

        fn solve_exact(
            instance: &Instance<Self>,
            config: Config,
            inputs: &Inputs,
            opb: impl Write,
            proof: impl Write,
            observer: &mut (impl Observer<Self> + ?Sized),
        ) -> Result<Solved<Self>, ProofError> {
            super::solve_with_proof(instance, config, inputs, opb, proof, observer)
        }

        fn solve_lns(
            instance: &Instance<Self>,
            config: lns::Config,
            limits: Limits,
            opb: impl Write,
            proof: impl Write,
        ) -> Result<lns::Solved<Self>, ProofError> {
            super::log_solutions(instance, opb, proof, |observer| {
                let solved = lns::solve_observed(instance, config, limits, observer);
                (solved.report.outcome.clone(), solved)
            })
        }

        fn solve_fusion(
            instance: &Instance<Self>,
            config: fusion::Config,
            limits: Limits,
            opb: impl Write,
            proof: impl Write,
        ) -> Result<fusion::Solved<Self>, ProofError> {
            super::log_solutions(instance, opb, proof, |observer| {
                let solved = fusion::solve_observed(instance, config, limits, observer);
                (solved.report.outcome.clone(), solved)
            })
        }
    }

    impl Sealed for f64 {
        fn refusal(_instance: &Instance<Self>) -> Option<ProofError> {
            Some(ProofError::InexactCosts)
        }

        fn write_opb(_instance: &Instance<Self>, _out: impl Write) -> Result<(), EncodeError> {
            Err(EncodeError::InexactCosts)
        }

        fn solve_exact(
            _instance: &Instance<Self>,
            _config: Config,
            _inputs: &Inputs,
            _opb: impl Write,
            _proof: impl Write,
            _observer: &mut (impl Observer<Self> + ?Sized),
        ) -> Result<Solved<Self>, ProofError> {
            Err(ProofError::InexactCosts)
        }

        fn solve_lns(
            _instance: &Instance<Self>,
            _config: lns::Config,
            _limits: Limits,
            _opb: impl Write,
            _proof: impl Write,
        ) -> Result<lns::Solved<Self>, ProofError> {
            Err(ProofError::InexactCosts)
        }

        fn solve_fusion(
            _instance: &Instance<Self>,
            _config: fusion::Config,
            _limits: Limits,
            _opb: impl Write,
            _proof: impl Write,
        ) -> Result<fusion::Solved<Self>, ProofError> {
            Err(ProofError::InexactCosts)
        }
    }
}

/// Why [`write_opb`] wrote no model.
#[derive(Debug)]
pub enum EncodeError {
    /// The instance has `f64` costs, which are not exact, so it has no proof
    /// encoding. Nothing was written.
    InexactCosts,
    /// The proof's fold of the instance's [`Lex`] costs leaves `i128` (see
    /// [Lexicographic costs](self#lexicographic-costs)). Nothing was
    /// written.
    FoldRange,
    /// Writing failed.
    Io(io::Error),
}

impl Display for EncodeError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::InexactCosts => write!(formatter, "{INEXACT_COSTS}"),
            Self::FoldRange => write!(formatter, "{FOLD_RANGE}"),
            Self::Io(error) => write!(formatter, "{error}"),
        }
    }
}

impl Error for EncodeError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::InexactCosts | Self::FoldRange => None,
            Self::Io(error) => Some(error),
        }
    }
}

impl From<io::Error> for EncodeError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<FoldRange> for EncodeError {
    fn from(FoldRange: FoldRange) -> Self {
        Self::FoldRange
    }
}

const INEXACT_COSTS: &str = "f64 costs are not exact, so they have no proof encoding";
const FOLD_RANGE: &str = "the proof's fold of the lexicographic costs into one integer leaves i128";

/// Writes `instance` to `out` as an OPB model in the local-polytope encoding
/// that the [module documentation](self) describes.
///
/// # Errors
///
/// Returns [`EncodeError::InexactCosts`] for `f64` costs and
/// [`EncodeError::FoldRange`] for [`Lex`] costs whose fold leaves `i128`,
/// before writing anything, and [`EncodeError::Io`] if writing fails.
pub fn write_opb<C: ProofCost>(instance: &Instance<C>, out: impl Write) -> Result<(), EncodeError> {
    C::write_opb(instance, out)
}

/// Why [`solve_exact`] returned no result.
///
/// After an error, what the writers hold is no proof: the caller discards
/// both.
#[derive(Debug)]
pub enum ProofError {
    /// The instance has `f64` costs, which are not exact. Nothing was
    /// written.
    InexactCosts,
    /// The proof's fold of the instance's [`Lex`] costs leaves `i128` (see
    /// [Lexicographic costs](self#lexicographic-costs)). Nothing was
    /// written.
    FoldRange,
    /// The inputs allow more than one thread, while a proof logs the search
    /// of one. Nothing was written.
    Parallel { threads: NonZeroUsize },
    /// The configuration searches in parallel
    /// ([`Strategy::ParallelHbfs`](exact::Strategy::ParallelHbfs) or
    /// [`Strategy::DeterministicHbfs`](exact::Strategy::DeterministicHbfs)),
    /// even on one thread, while a proof logs a sequential search. Nothing
    /// was written.
    ParallelSearch,
    /// The configuration removes options by dead-end elimination
    /// ([`Config::dee`]) in a search that the proof of a removal does not
    /// cover: with restarts, under HBFS, or with RII or RM. Nothing was
    /// written.
    DeadEndElimination,
    /// The configuration enforces VAC ([`Config::vac`]) together with RII
    /// or RM, whose triple literals the division of the root's bound by the
    /// scale does not cover. Nothing was written.
    VirtualArcConsistency,
    /// The configuration evaluates the LAP clique slot ([`Config::lap`])
    /// outside DFS and Luby restarts, or with dead-end elimination, VAC, RII
    /// or RM, which its proof steps do not cover. Nothing was written.
    CliqueBound,
    /// The configuration runs improving-substitution pruning
    /// ([`Config::subst`]), whose removals keep every optimum but are not
    /// logical consequences, and which the proof does not derive. Nothing
    /// was written.
    Substitution,
    /// The configuration runs bucket elimination at the root
    /// ([`Config::bucket_elimination`]), whose optimum the proof does not
    /// derive: logging each bucket would generalise RII's certified dynamic
    /// programming from a triangle to a bag, which no derivation covers yet.
    /// Nothing was written.
    BucketElimination,
    /// The configuration breaks register symmetry ([`Config::symmetry`]),
    /// whose removals no VeriPB step derives: they rest on an automorphism
    /// of the costs and on the closure of a sibling branch. Nothing was
    /// written.
    Symmetry,
    /// [`exact::solve`] refused the inputs. Nothing was written.
    Solve(SolveError),
    /// A proof step needs a number outside the supported range: an `i128`
    /// coefficient, degree or bound, or a `u128` factor (see the [module
    /// documentation](self)). The search stopped there.
    CoefficientRange,
    /// A step of a [`Lex`] solve rests on an order between working costs
    /// that the proof's fold does not keep (see [Lexicographic
    /// costs](self#lexicographic-costs)). The search stopped there.
    FoldReach,
    /// Writing failed.
    Io(io::Error),
}

impl Display for ProofError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::InexactCosts => write!(formatter, "{INEXACT_COSTS}"),
            Self::FoldRange => write!(formatter, "{FOLD_RANGE}"),
            Self::Parallel { threads } => write!(formatter, "a proof logs one thread, not {threads}"),
            Self::ParallelSearch => write!(formatter, "a proof logs a sequential search, not a parallel one"),
            Self::DeadEndElimination => write!(
                formatter,
                "proofs cover dead-end elimination only in depth-first search without restarts, RII or RM"
            ),
            Self::VirtualArcConsistency => {
                write!(formatter, "proofs cover virtual arc consistency only without RII or RM")
            }
            Self::CliqueBound => write!(
                formatter,
                "proofs cover the LAP clique bound only under DFS or Luby restarts, without dead-end elimination, VAC, RII or RM"
            ),
            Self::Substitution => write!(formatter, "proofs do not cover improving-substitution pruning"),
            Self::BucketElimination => write!(formatter, "proofs do not cover bucket elimination"),
            Self::Symmetry => write!(formatter, "proofs do not cover register symmetry"),
            Self::Solve(error) => write!(formatter, "{error}"),
            Self::CoefficientRange => write!(
                formatter,
                "a proof step needs a number outside i128, or a factor outside u128"
            ),
            Self::FoldReach => write!(
                formatter,
                "a lexicographic search step rests on an order of costs that the proof's fold does not keep"
            ),
            Self::Io(error) => write!(formatter, "{error}"),
        }
    }
}

impl Error for ProofError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Solve(error) => Some(error),
            Self::Io(error) => Some(error),
            Self::InexactCosts
            | Self::FoldRange
            | Self::Parallel { .. }
            | Self::ParallelSearch
            | Self::DeadEndElimination
            | Self::VirtualArcConsistency
            | Self::CliqueBound
            | Self::Substitution
            | Self::BucketElimination
            | Self::Symmetry
            | Self::CoefficientRange
            | Self::FoldReach => None,
        }
    }
}

impl From<io::Error> for ProofError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<FoldRange> for ProofError {
    fn from(FoldRange: FoldRange) -> Self {
        Self::FoldRange
    }
}

/// [`exact::solve`] that also writes the OPB model of `instance` under the
/// assumptions to `opb`, and a VeriPB proof of the result's bounds to
/// `proof`, as the [module documentation](self) describes.
///
/// The solve is the one [`exact::solve`] runs, with the same nodes and
/// result, unless that one splits its root into
/// [components](exact#components). A proof follows one search tree, so this
/// solve then searches the instance whole: it proves the same optimum, but
/// takes another number of nodes, usually more.
///
/// # Errors
///
/// Returns [`ProofError::InexactCosts`] for `f64` costs,
/// [`ProofError::Parallel`] when [`Inputs::threads`] is more than one,
/// [`ProofError::ParallelSearch`] for a configuration that searches in
/// parallel, [`ProofError::DeadEndElimination`] for one with dead-end
/// elimination but restarts, HBFS, RII or RM, [`ProofError::VirtualArcConsistency`] for one with
/// VAC and RII or RM, [`ProofError::CliqueBound`] for one with the LAP clique
/// slot outside DFS and Luby restarts, or with dead-end elimination, VAC, RII
/// or RM, [`ProofError::Substitution`] for one with improving substitutions,
/// [`ProofError::BucketElimination`] for one with bucket elimination,
/// and [`ProofError::Solve`] for inputs that [`exact::solve`]
/// refuses, VAC that it cannot scale included, and
/// [`ProofError::FoldRange`] for [`Lex`] costs whose fold leaves `i128`,
/// all before writing anything, in that order. Returns
/// [`ProofError::CoefficientRange`] if a step needs a number outside the
/// supported range, and [`ProofError::FoldReach`] if a step of a `Lex`
/// solve rests on an order that the fold does not keep, either of which
/// stops the search, and [`ProofError::Io`] if writing fails.
/// After an error, discard what the writers hold.
pub fn solve_exact<C: ProofCost>(
    instance: &Instance<C>,
    config: Config,
    inputs: &Inputs,
    opb: impl Write,
    proof: impl Write,
) -> Result<Solved<C>, ProofError> {
    C::solve_exact(instance, config, inputs, opb, proof, &mut exact::Unobserved)
}

/// Runs [`solve_exact`] with two distinct output paths. The old files stay
/// in place until the solve and both writes have succeeded.
pub fn solve_exact_to_files<C: ProofCost>(
    instance: &Instance<C>,
    config: Config,
    inputs: &Inputs,
    model: &std::path::Path,
    proof: &std::path::Path,
) -> Result<Solved<C>, ProofError> {
    solve_exact_to_files_observed(instance, config, inputs, model, proof, &mut exact::Unobserved)
}

pub(crate) fn solve_exact_to_files_observed<C: ProofCost>(
    instance: &Instance<C>,
    config: Config,
    inputs: &Inputs,
    model: &std::path::Path,
    proof: &std::path::Path,
    observer: &mut (impl exact::Observer<C> + ?Sized),
) -> Result<Solved<C>, ProofError> {
    if let Some(error) = C::refusal(instance) {
        return Err(error);
    }
    check_proof_config(config, inputs)?;
    campion_proof::write_files(model, proof, |opb, pbp| {
        solve_exact_observed(instance, config, inputs, opb, pbp, observer)
    })
}

/// Check support before creating even temporary files. Stream callers use the same checks.
fn check_proof_config(config: Config, inputs: &Inputs) -> Result<(), ProofError> {
    if inputs.threads > NonZeroUsize::MIN {
        return Err(ProofError::Parallel {
            threads: inputs.threads,
        });
    }
    if config.strategy.is_parallel() {
        return Err(ProofError::ParallelSearch);
    }
    let is_dee = config.dee != exact::Dee::Off;
    let has_rii = config.rii != exact::Rii::Off;
    if is_dee && (config.strategy != exact::Strategy::Dfs || has_rii || config.rm) {
        return Err(ProofError::DeadEndElimination);
    }
    if config.vac.is_some() && (has_rii || config.rm) {
        return Err(ProofError::VirtualArcConsistency);
    }
    let is_depth_first = matches!(config.strategy, exact::Strategy::Dfs | exact::Strategy::LubyDfs { .. });
    if config.lap && (!is_depth_first || is_dee || config.vac.is_some() || has_rii || config.rm) {
        return Err(ProofError::CliqueBound);
    }
    if config.subst {
        return Err(ProofError::Substitution);
    }
    if config.bucket_elimination {
        return Err(ProofError::BucketElimination);
    }
    if config.symmetry {
        return Err(ProofError::Symmetry);
    }
    Ok(())
}

/// [`solve_exact`] that reports its progress to `observer`, as
/// [`exact::solve_observed`] does: the solutions and lower bounds of the
/// search that the proof logs, as it finds them. An observer that stops the
/// solve stops it as a limit would, and the proof then proves what a stopped
/// solve reports.
///
/// # Errors
///
/// As for [`solve_exact`].
pub fn solve_exact_observed<C: ProofCost, O: exact::Observer<C> + ?Sized>(
    instance: &Instance<C>,
    config: Config,
    inputs: &Inputs,
    opb: impl Write,
    proof: impl Write,
    observer: &mut O,
) -> Result<Solved<C>, ProofError> {
    C::solve_exact(instance, config, inputs, opb, proof, observer)
}

fn solve_with_proof<C: LoggedCost>(
    instance: &Instance<C>,
    config: Config,
    inputs: &Inputs,
    opb: impl Write,
    proof: impl Write,
    observer: &mut (impl exact::Observer<C> + ?Sized),
) -> Result<Solved<C>, ProofError> {
    check_proof_config(config, inputs)?;
    let is_dee = config.dee != exact::Dee::Off;
    exact::validate(instance, inputs, [config.strategy]).map_err(ProofError::Solve)?;
    // The solve scales the instance again; this refuses what it would refuse
    // before anything is written.
    exact::scaled_instance(instance, config).map_err(ProofError::Solve)?;
    let encoding = Encoding::new(instance, &inputs.assumptions)?;
    encoding.write(opb)?;
    let scale = config.vac.map_or(NonZeroU32::MIN, |vac| vac.scale);
    let log = ProofLog::start(&encoding, proof, config.strategy, is_dee, scale)?;
    // The incumbent takes a warm start without a solution event.
    if let Some(warm_start) = &inputs.warm_start {
        let cost = instance
            .recompute_cost(warm_start)
            .expect("the warm start passed validation");
        log.log_solution(warm_start, cost);
    }
    let incumbent = Incumbent::new();
    let solved = exact::solve_shared(
        instance,
        config,
        Stop::AtFixpoint,
        inputs,
        &incumbent,
        &mut &log,
        observer,
        &log,
    )
    .map_err(ProofError::Solve)?;
    log.finish(&solved.report.outcome)?;
    Ok(solved)
}

/// [`lns::solve`] that also writes the OPB model of `instance`, without
/// assumptions, to `opb`, and to `proof` a VeriPB proof that logs each
/// solution the search reports and concludes the bounds they give, as the
/// [module documentation](self) describes. The search itself is the one
/// [`lns::solve`] runs.
///
/// # Errors
///
/// Returns [`ProofError::InexactCosts`] for `f64` costs and
/// [`ProofError::FoldRange`] for [`Lex`] costs whose fold leaves `i128`,
/// before writing anything, [`ProofError::CoefficientRange`] if a step needs
/// a number outside the supported range, and [`ProofError::Io`] if writing
/// fails.
/// After an error, discard what the writers hold.
pub fn solve_lns<C: ProofCost>(
    instance: &Instance<C>,
    config: lns::Config,
    limits: Limits,
    opb: impl Write,
    proof: impl Write,
) -> Result<lns::Solved<C>, ProofError> {
    C::solve_lns(instance, config, limits, opb, proof)
}

/// [`fusion::solve`] that also writes the OPB model of `instance`, without
/// assumptions, to `opb`, and to `proof` a VeriPB proof that logs each
/// solution the search reports and concludes the bounds they give, as
/// [`solve_lns`] does for LNS. The search itself is the one
/// [`fusion::solve`] runs.
///
/// # Errors
///
/// Returns [`ProofError::InexactCosts`] for `f64` costs and
/// [`ProofError::FoldRange`] for [`Lex`] costs whose fold leaves `i128`,
/// before writing anything, [`ProofError::CoefficientRange`] if a step needs
/// a number outside the supported range, and [`ProofError::Io`] if writing
/// fails.
/// After an error, discard what the writers hold.
pub fn solve_fusion<C: ProofCost>(
    instance: &Instance<C>,
    config: fusion::Config,
    limits: Limits,
    opb: impl Write,
    proof: impl Write,
) -> Result<fusion::Solved<C>, ProofError> {
    C::solve_fusion(instance, config, limits, opb, proof)
}

/// Writes the OPB model of `instance` to `opb`, runs `search` with an
/// observer that logs to `proof` each solution it reports, and concludes the
/// bounds of the outcome that `search` returns beside its result.
fn log_solutions<C: LoggedCost, R>(
    instance: &Instance<C>,
    opb: impl Write,
    proof: impl Write,
    search: impl FnOnce(&mut dyn exact::Observer<C>) -> (Outcome<C, Assignment>, R),
) -> Result<R, ProofError> {
    let encoding = Encoding::new(instance, &[])?;
    encoding.write(opb)?;
    let log = ProofLog::start(&encoding, proof, exact::Strategy::Dfs, false, NonZeroU32::MIN)?;
    let (outcome, result) = search(&mut LoggedSolutions(&log));
    log.finish(&outcome)?;
    Ok(result)
}

/// Logs each solution that an LNS or fusion solve reports.
struct LoggedSolutions<'l, 'a, W: Write, C: LoggedCost>(&'l ProofLog<'a, W, C>);

impl<W: Write, C: LoggedCost> exact::Observer<C> for LoggedSolutions<'_, '_, W, C> {
    fn on_solution(&mut self, cost: C, assignment: &[usize]) -> ControlFlow<()> {
        self.0.log_solution(assignment, cost);
        ControlFlow::Continue(())
    }
}
