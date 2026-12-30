//! The `campion-runner` adapters of this crate, behind the `runner` feature.
//!
//! ```no_run
//! use std::path::Path;
//!
//! use campion_core::Limits;
//! use campion_graph::runner::Kruskal;
//!
//! let record = campion_runner::run(&Kruskal, Path::new("instance.dimacs"), Limits::default())?;
//! println!("{:?}", record.status);
//! # Ok::<(), campion_runner::RunError>(())
//! ```
//!
//! The adapters read DIMACS files, whatever the file's extension: `p edge` for the
//! forests, the matchings, [`StoerWagner`], [`Gusfield`], [`BatageljZaversnik`] and
//! [`GreedyColouring`], [`EdgeIterator`], [`MaximumCardinalitySearch`] and [`LeftRight`], `p asn` for
//! [`ShortestAugmentingPath`], [`BottleneckThreshold`] and [`Murty`], `p max` for [`Dinic`] and [`PushRelabel`] and `p sp` for [`Tarjan`],
//! [`MinimumArborescence`] and [`LengauerTarjan`], [`Hierholzer`] reads `p edge` files as
//! graphs and `p sp` files as digraphs, ignoring their weights, [`HaoOrlin`] reads `p sp`
//! files as digraphs whose weights are capacities and `p edge` files as graphs, and
//! [`AspvallPlassTarjan`] reads `p cnf` files of clauses of one or two literals, and
//! [`Circulation`] reads `p min` files, ignoring their costs. The
//! runner still needs an extension to exist, so generated instances use `.dimacs`.
//! [`EdgeIterator`], [`WangCheng`], [`BronKerbosch`], [`MisraGries`] and [`GreedyElimination`] read `p edge` files, PACE `.gr` files, edge
//! lists, Matrix Market and METIS files, choosing the layout by the
//! [table](crate::formats#graph-layouts) of [`read_graph`](crate::formats::read_graph),
//! which goes by the extension where the content does not decide. Each certificate is the
//! chosen edge ids in ascending order, as the file numbers them, except for [`Dinic`]
//! and [`PushRelabel`], whose certificate is the flow on each edge, [`StoerWagner`], whose certificate is a
//! flag per node that is true on the side of the cut without the file's first node,
//! [`HaoOrlin`], whose certificate is a flag per node that is true on the side that the
//! cut's arcs enter, which on a `p edge` file is the side without the first node, and
//! [`Gusfield`], whose certificate holds two numbers for each node after the first, in
//! order: its parent in the tree, counting nodes from zero, and the value of the tree
//! edge to that parent, [`Tarjan`], whose certificate is each node's component,
//! [`LengauerTarjan`], whose certificate holds each node's immediate dominator, -1 for
//! the root and for each node the root cannot reach, and then the low-high order of the
//! reachable nodes, root first, counting nodes from zero,
//! [`BatageljZaversnik`], whose certificate holds each node's core number and then the
//! degeneracy order, counting nodes from zero, [`GreedyColouring`], whose certificate
//! holds each node's colour and then the nodes of a clique, counting nodes from zero,
//! [`EdgeIterator`], whose certificate is the number of triangles that hold each
//! node, taking an edge list's nodes in ascending order of their ids, [`WangCheng`],
//! whose certificate holds each edge's truss number, 0 for a self-loop, and then the
//! peeling order as two numbers for each pair, its lower and its higher node, counting
//! nodes from zero, [`BronKerbosch`], whose certificate is the number of maximal cliques
//! of each size, from size zero, so the cliques 0 1 2, 0 3 and 4 give 0 1 1 1,
//! [`MisraGries`], whose certificate is each edge's colour, -1 for a self-loop,
//! [`AspvallPlassTarjan`], whose certificate is each variable's value, counting variables
//! from zero, [`Hierholzer`], whose certificate is the trail's arcs in order, arc `2e`
//! traversing edge `e` from its first end to its second and arc `2e + 1` back, counting
//! edges from zero, [`Circulation`], whose certificate is the flow on each edge,
//! [`MaximumCardinalitySearch`], whose certificate holds a perfect elimination
//! order and then the nodes of a maximum clique, counting nodes from zero, [`LeftRight`],
//! whose certificate holds the arcs that leave each node in clockwise order, node after
//! node, as [`Embedding::rotation`](crate::planarity::Embedding::rotation) does, and
//! [`GreedyElimination`], whose certificate is the elimination order, counting nodes from
//! zero, and [`Murty`], whose certificate lists each assignment in order of cost, as its
//! number of edges and then its edge ids, so the assignments 0 2 and 1 2 give 2 0 2 2 1 2.
//!
//! The forest adapters report the forest's weight as the cost. [`HopcroftKarp`] and
//! [`Edmonds`] report the matching's size, the problem's objective value, although
//! the problem maximises. An edge with an infinite cost is absent from a matching and
//! other finite costs have no effect, so a file can be bipartite only once its
//! infinite edges are gone. For [`HopcroftKarp`], a graph with an odd cycle is an
//! error, which the runner reports as a failed solve. [`Edmonds`] solves any graph, so
//! an odd cycle is no error there. [`WeightedBlossom`] reports the matching's weight,
//! which the problem also maximises, except in [`WeightedBlossom::MinimumPerfect`], which
//! minimises it. An infinite cost makes its edge absent there too, and weights out of [range](crate::matching#range) are an error, which the runner
//! reports as a failed solve. Costs are `i64`, so its results are exact. Its mode is in
//! the record's solver configuration. [`ShortestAugmentingPath`] reports the
//! assignment's cost, [`BottleneckThreshold`] its largest pair cost, and [`Murty`] the
//! sum of the costs of its k assignments, a summary, whose overflow is an error, which
//! the runner reports as a failed solve. For all three an arc with an infinite cost is
//! absent. Murty's k is 10 by default, since a manifest has no solver parameters, and is
//! in the record's solver configuration. Fewer than k assignments are a complete result too. [`Dinic`] and
//! [`PushRelabel`] report the flow's value, and an arc with an infinite capacity may not
//! be cut. The selection rule of [`PushRelabel`] is in the record's solver configuration. [`StoerWagner`]
//! and [`HaoOrlin`] report the cut's value, and an edge with an infinite cost may not be
//! cut. A file of fewer than two nodes has no cut, which the runner reports as a failed
//! solve, as it does a negative weight and weights out of [range](crate::cut#range).
//! [`Gusfield`] reports the sum of the tree's values, because the problem has no single
//! objective. An infinite cost is an error, which the runner reports as a failed solve,
//! because a cut tree needs a finite value for every pair. [`Tarjan`] reports the number
//! of components, which is a summary, because the problem has no objective. It ignores
//! each arc's weight, so an arc with an infinite cost is an arc like any other.
//! [`BatageljZaversnik`] reports the degeneracy, the largest core number, as a summary,
//! and ignores each edge's weight in the same way. [`GreedyColouring`] reports the number
//! of colours, which the problem minimises, and ignores weights too. Its heuristic is in
//! the record's solver configuration. [`EdgeIterator`] reports the number of triangles
//! of the simple graph, as a summary, and ignores weights too. A count too large for a
//! finite `i64` cost is an error, which the runner reports as a failed solve, and the
//! library result keeps the full `u64` counts. [`WangCheng`] reports the largest truss
//! number as a summary, which a `u32` holds, so it always fits the cost, and ignores
//! weights too. [`BronKerbosch`] reports the number of maximal cliques, as a summary,
//! and ignores weights too. A count too large for a finite `i64` cost is an error, which
//! the runner reports as a failed solve. [`MisraGries`] reports the number of colours,
//! which the problem minimises, and ignores weights too. A graph with parallel edges that
//! is not bipartite is an error, which the runner reports as a failed solve.
//! [`MaximumCardinalitySearch`] reports the
//! size of the largest clique of a chordal graph, which the problem maximises, and
//! ignores weights too. [`LeftRight`] reports the number of faces of a planar graph's
//! drawing, as a summary, and ignores weights too. [`GreedyElimination`] reports the width of its tree
//! decomposition, which the problem minimises, and ignores weights too.
//! [`MinimumArborescence`] reports the arborescence's weight, and an arc with an infinite
//! cost is absent. Weights out of [range](crate::arborescence#range) and a root the file
//! does not have are errors, which the runner reports as failed solves. Costs are `i64`,
//! so its results are exact. Its root is in the record's solver configuration, numbered
//! from one as in the file, although its certificate counts edges from zero.
//! [`LengauerTarjan`] reports the sum of the depths of the reachable nodes in the
//! dominator tree, the root at depth zero, as a summary, because the problem has no
//! objective. It ignores weights, and a root the file does not have is an error, which
//! the runner reports as a failed solve. Its root is in the record's solver
//! configuration, numbered from one as in the file, although its certificate counts
//! nodes from zero. [`AspvallPlassTarjan`] reports cost 0 for a satisfying assignment,
//! because the problem has no objective. [`Hierholzer`] reports the number of edges in its
//! trail, as a summary, because every trail uses them all, and ignores weights.
//! [`Circulation`] reports cost 0 for a feasible flow, because different feasible flows
//! have different totals. Supplies that do not sum to zero, bounds that cross and totals
//! out of [range](crate::circulation#range) are errors, which the runner reports as failed
//! reads.
//!
//! These algorithms run to completion: a time limit does not stop them, and the runner
//! refuses a node limit. Their outcome is optimal or infeasible, except for [`GreedyColouring`], [`MisraGries`] and [`GreedyElimination`].
//! Their results need not be optimal, so [`GreedyColouring`] reports feasible with the
//! clique's size as the bound, a lower bound because the problem minimises, or optimal when the colouring uses no more colours
//! than the clique has nodes, [`MisraGries`] reports feasible with the maximum degree as
//! the lower bound, or optimal when the colours are no more, as they are on every bipartite
//! graph, and [`GreedyElimination`] reports feasible with the
//! larger of the degeneracy and the minor-min-width bound as the lower bound on the
//! treewidth, or optimal when the width meets it. A
//! spanning forest, an empty matching, a cut tree, strongly connected components, core
//! numbers, node colourings, triangle counts, truss numbers, maximal cliques, tree
//! decompositions and dominator trees always exist, so they
//! never report infeasible. [`ShortestAugmentingPath`], [`BottleneckThreshold`] and
//! [`Murty`] do when no assignment covers the smaller side, [`WeightedBlossom::MinimumPerfect`] when no perfect matching
//! exists, [`Dinic`] and [`PushRelabel`] when a path of infinite arcs joins the terminals, and [`StoerWagner`]
//! when infinite edges connect all the nodes, [`HaoOrlin`] when infinite arcs lead from
//! every node to every other, [`MinimumArborescence`] when the root
//! cannot reach a node, [`MaximumCardinalitySearch`] when the graph is not chordal,
//! [`LeftRight`] when the graph is not planar, and
//! [`AspvallPlassTarjan`] when the formula is unsatisfiable, [`Hierholzer`] when no
//! Euler trail exists, and [`Circulation`] when no flow meets the bounds and supplies.
//! [`LeftRight`] keeps its proof, a subdivision of K5 or K3,3, in the record's `evidence`,
//! with the kind [`KURATOWSKI_SUBDIVISION`]. The other adapters leave out the Hall violator, the barrier, the path, the infinite
//! edges, the unreachable nodes, the duals, the chordless cycle, the cycle of
//! implications, the Euler obstruction and the circulation's barrier, which the library
//! returns. None counts search nodes, so `statistics.nodes` is zero.
//!
//! The adapters whose cost is a summary or the constant 0 declare the
//! [`CostRole::Summary`](campion_runner::CostRole::Summary) role: [`Murty`], [`Gusfield`],
//! [`Tarjan`], [`LengauerTarjan`], [`BatageljZaversnik`], [`EdgeIterator`], [`WangCheng`],
//! [`BronKerbosch`], [`AspvallPlassTarjan`], [`Hierholzer`], [`Circulation`] and
//! [`LeftRight`]. Their
//! records show an optimal outcome as feasible, without a bound, and an infeasible one as
//! infeasible.

use std::collections::BTreeMap;
use std::error::Error;
use std::time::{Duration, Instant};

use campion_core::{Bound, Cost, Outcome, Report, Solution, Statistics};
use campion_runner::{FamilyError, SolverInfo};

use crate::spanning::Forest;

mod assignments;
mod circulations;
mod connectivity;
mod forests;
mod matchings;
mod measures;
mod parameters;
mod planarity;
mod satisfiability;
mod trails;

pub use assignments::*;
pub use circulations::*;
pub use connectivity::*;
pub use forests::*;
pub use matchings::*;
pub use measures::*;
pub use parameters::*;
pub use planarity::*;
pub use satisfiability::*;
pub use trails::*;

/// Every solver id that the adapters of this module report. Each one needs an
/// entry in `algorithms.toml`, which `crates/campion/tests/registry.rs` checks.
pub const SOLVER_IDS: &[&str] = &[
    "graph.kruskal",
    "graph.filter_kruskal",
    "graph.prim",
    "graph.brute_force",
    "graph.hopcroft_karp",
    "graph.edmonds",
    "graph.weighted_blossom",
    "graph.assignment",
    "graph.bottleneck_assignment",
    "graph.k_best_assignment",
    "graph.dinic",
    "graph.push_relabel",
    "graph.stoer_wagner",
    "graph.hao_orlin",
    "graph.cut_tree",
    "graph.scc",
    "graph.degeneracy",
    "graph.dsatur",
    "graph.triangles",
    "graph.k_truss",
    "graph.maximal_cliques",
    "graph.edge_colouring",
    "graph.chordal",
    "graph.planarity",
    "graph.min_fill",
    "graph.min_degree",
    "graph.arborescence",
    "graph.dominators",
    "graph.two_sat",
    "graph.euler",
    "graph.circulation",
];

fn solver_info(id: &str) -> SolverInfo {
    SolverInfo {
        id: id.to_owned(),
        configuration: BTreeMap::new(),
        seed: None,
    }
}

/// Times `solve` and reports its forest as a proven optimum.
fn timed_report<E: Error + Send + Sync + 'static>(
    solve: impl FnOnce() -> Result<Forest<i64>, E>,
) -> Result<Report<i64, Vec<usize>>, FamilyError> {
    let start = Instant::now();
    let forest = solve()?;
    let elapsed = start.elapsed();
    let ids = forest.edges.iter().map(|edge| edge.index()).collect();
    Ok(optimal_report(ids, forest.weight, elapsed))
}

/// Reports a proof of infeasibility from an algorithm that counts no search nodes.
fn infeasible_report<A>(elapsed: Duration) -> Report<i64, A> {
    Report {
        outcome: Outcome::Infeasible,
        statistics: Statistics { nodes: 0, elapsed },
    }
}

/// Narrows a count to a finite `i64` cost. `i64::MAX` means infinity, so a count of it
/// or more is an error, never a wrapped or infinite cost.
fn finite_cost(count: u64) -> Result<i64, FamilyError> {
    i64::try_from(count)
        .ok()
        .filter(|cost| !cost.is_infinite())
        .ok_or_else(|| format!("the count {count} does not fit in a finite 64-bit cost").into())
}

/// Reports `certificate` as a proven optimum of the finite `cost`, from an algorithm
/// that counts no search nodes.
fn optimal_report<A>(certificate: A, cost: i64, elapsed: Duration) -> Report<i64, A> {
    let solution = Solution::new(certificate, cost).expect("a checked total or a count is finite");
    Report {
        outcome: Outcome::Optimal { solution, witness: () },
        statistics: Statistics { nodes: 0, elapsed },
    }
}

/// Reports a heuristic's `certificate` of the finite `cost` as a proven optimum if it
/// meets `bound`, the proven bound in the problem's direction, or as feasible with that
/// bound otherwise. A cost that meets its bound is optimal whichever way the problem runs.
fn bounded_report<A>(certificate: A, cost: i64, bound: i64, elapsed: Duration) -> Report<i64, A> {
    if cost == bound {
        return optimal_report(certificate, cost, elapsed);
    }
    let solution = Solution::new(certificate, cost).expect("a count is finite");
    Report {
        outcome: Outcome::Feasible {
            solution,
            bound: Some(Bound::from(bound)),
        },
        statistics: Statistics { nodes: 0, elapsed },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// No graph that a test can build has this many triangles, so this narrows the
    /// counts directly.
    #[test]
    fn a_count_beyond_a_finite_cost_is_an_error() {
        assert_eq!(finite_cost(i64::MAX as u64 - 1).unwrap(), i64::MAX - 1);
        assert!(finite_cost(i64::MAX as u64).is_err());
        assert!(finite_cost(u64::MAX).is_err());
    }
}
