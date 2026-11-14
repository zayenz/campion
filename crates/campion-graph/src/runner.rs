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
//! [`GreedyColouring`], [`EdgeIterator`] and [`MaximumCardinalitySearch`], `p asn` for
//! [`ShortestAugmentingPath`], `p max` for [`Dinic`] and `p sp` for [`Tarjan`] and
//! [`MinimumArborescence`]. The runner still needs an
//! extension to exist, so generated instances use `.dimacs`. [`EdgeIterator`],
//! [`WangCheng`] and [`GreedyElimination`] read `p edge` files, PACE `.gr` files, edge
//! lists, Matrix Market and METIS files, choosing the layout by the
//! [table](crate::formats#graph-layouts) of [`read_graph`](crate::formats::read_graph),
//! which goes by the extension where the content does not decide. Each certificate is the
//! chosen edge ids in ascending order, as the file numbers them, except for [`Dinic`],
//! whose certificate is the flow on each edge, [`StoerWagner`], whose certificate is a
//! flag per node that is true on the side of the cut without the file's first node, and
//! [`Gusfield`], whose certificate holds two numbers for each node after the first, in
//! order: its parent in the tree, counting nodes from zero, and the value of the tree
//! edge to that parent, [`Tarjan`], whose certificate is each node's component,
//! [`BatageljZaversnik`], whose certificate holds each node's core number and then the
//! degeneracy order, counting nodes from zero, [`GreedyColouring`], whose certificate
//! holds each node's colour and then the nodes of a clique, counting nodes from zero,
//! [`EdgeIterator`], whose certificate is the number of triangles that hold each
//! node, taking an edge list's nodes in ascending order of their ids, [`WangCheng`],
//! whose certificate holds each edge's truss number, 0 for a self-loop, and then the
//! peeling order as two numbers for each pair, its lower and its higher node, counting
//! nodes from zero,
//! [`MaximumCardinalitySearch`], whose certificate holds a perfect elimination
//! order and then the nodes of a maximum clique, counting nodes from zero, and
//! [`GreedyElimination`], whose certificate is the elimination order, counting nodes from
//! zero.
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
//! assignment's cost, and an arc with an infinite cost is absent. [`Dinic`] reports the
//! flow's value, and an arc with an infinite capacity may not be cut. [`StoerWagner`]
//! reports the cut's value, and an edge with an infinite cost may not be cut. A file of
//! fewer than two nodes has no cut, which the runner reports as a failed solve.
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
//! weights too. [`MaximumCardinalitySearch`] reports the
//! size of the largest clique of a chordal graph, which the problem maximises, and
//! ignores weights too. [`GreedyElimination`] reports the width of its tree
//! decomposition, which the problem minimises, and ignores weights too.
//! [`MinimumArborescence`] reports the arborescence's weight, and an arc with an infinite
//! cost is absent. Weights out of [range](crate::arborescence#range) and a root the file
//! does not have are errors, which the runner reports as failed solves. Costs are `i64`,
//! so its results are exact. Its root is in the record's solver configuration, numbered
//! from one as in the file, although its certificate counts edges from zero.
//!
//! These algorithms run to completion, so they ignore [`Limits`], and their outcome
//! is optimal or infeasible, except for [`GreedyColouring`] and [`GreedyElimination`].
//! Their results are a heuristic's, so [`GreedyColouring`] reports feasible with the
//! clique's size as the lower bound, or optimal when the colouring uses no more colours
//! than the clique has nodes, and [`GreedyElimination`] reports feasible with the
//! degeneracy as the lower bound on the treewidth, or optimal when the width meets it. A
//! spanning forest, an empty matching, a cut tree, strongly connected components, core
//! numbers, colourings, triangle counts, truss numbers and tree decompositions always exist, so they
//! never report infeasible. [`ShortestAugmentingPath`] does when no assignment
//! covers the smaller side, [`WeightedBlossom::MinimumPerfect`] when no perfect matching
//! exists, [`Dinic`] when a path of infinite arcs joins the terminals, and [`StoerWagner`]
//! when infinite edges connect all the nodes, [`MinimumArborescence`] when the root
//! cannot reach a node, and [`MaximumCardinalitySearch`] when the graph is not chordal.
//! The run record has no place for the Hall violator, the barrier, the path, the infinite
//! edges, the unreachable nodes, the duals or the chordless cycle, which the library
//! returns. None counts search nodes, so `statistics.nodes` is zero.

use std::collections::BTreeMap;
use std::error::Error;
use std::time::{Duration, Instant};

use campion_core::{Cost, Limits, Outcome, Report, Solution, Statistics};
use campion_runner::{Adapter, FamilyError, SolverInfo};

use crate::arborescence::{self, ArborescenceOutcome};
use crate::assignment::{self, AssignmentOutcome};
use crate::chordal;
use crate::cut::{self, CutOutcome};
use crate::cut_tree;
use crate::flow::{self, FlowOutcome};
use crate::formats::edge::{self, WeightedGraph};
use crate::formats::{self, asn, max, sp};
use crate::matching::PerfectMatchingOutcome;
use crate::spanning::{self, Forest};
use crate::{
    Digraph, EdgeId, Graph, NodeId, SimpleGraph, brute_force, colouring, degeneracy, matching, scc, tree_decomposition,
    triangles, truss, two_colour,
};

/// Defines an adapter that reads `p edge` files and solves them with `$solve`.
macro_rules! forest_adapter {
    ($(#[$documentation:meta])* $name:ident, $id:literal, $solve:path) => {
        $(#[$documentation])*
        #[derive(Debug, Clone, Copy, Default)]
        pub struct $name;

        impl Adapter for $name {
            type Instance = WeightedGraph;
            type Cost = i64;
            type Assignment = Vec<usize>;

            fn solver(&self) -> SolverInfo {
                solver_info($id)
            }

            fn read(&self, _format: &str, bytes: &[u8]) -> Result<WeightedGraph, FamilyError> {
                Ok(edge::read(bytes)?)
            }

            fn digits(&self, _instance: &WeightedGraph) -> u32 {
                0
            }

            fn solve(&self, instance: &WeightedGraph, _limits: Limits) -> Result<Report<i64, Vec<usize>>, FamilyError> {
                timed_report(|| $solve(&instance.graph, &instance.weights))
            }
        }
    };
}

forest_adapter!(
    /// Runs [`spanning::minimum_spanning_forest`] on `p edge` files.
    Kruskal,
    "graph.kruskal",
    spanning::minimum_spanning_forest
);

forest_adapter!(
    /// Runs [`spanning::filter_kruskal`] on `p edge` files.
    FilterKruskal,
    "graph.filter_kruskal",
    spanning::filter_kruskal
);

forest_adapter!(
    /// Runs [`spanning::prim`] on `p edge` files.
    Prim,
    "graph.prim",
    spanning::prim
);

forest_adapter!(
    /// Runs [`brute_force::minimum_spanning_forest`] on `p edge` files.
    BruteForce,
    "graph.brute_force",
    brute_force::minimum_spanning_forest
);

/// The edges of a `p edge` file with a finite cost, which are the ones a matching
/// may use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FiniteGraph {
    /// The file's nodes and its finite edges.
    pub graph: Graph,
    /// Per edge of `graph`, the file's id for it, in ascending order.
    pub file_edges: Vec<EdgeId>,
}

impl FiniteGraph {
    fn new(file: &WeightedGraph) -> Self {
        let file_edges: Vec<EdgeId> = (0..file.graph.edge_count())
            .map(EdgeId::new)
            .filter(|edge| !file.weights[edge.index()].is_infinite())
            .collect();
        let ends = file_edges.iter().map(|&edge| file.graph.ends(edge)).collect();
        Self {
            graph: Graph::from_ends(file.graph.node_count(), ends),
            file_edges,
        }
    }
}

/// Runs [`matching::maximum_bipartite_matching`] on `p edge` files, with sides from
/// [`two_colour`]. Colouring counts towards the solve's time.
#[derive(Debug, Clone, Copy, Default)]
pub struct HopcroftKarp;

impl Adapter for HopcroftKarp {
    type Instance = FiniteGraph;
    type Cost = i64;
    type Assignment = Vec<usize>;

    fn solver(&self) -> SolverInfo {
        solver_info("graph.hopcroft_karp")
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<FiniteGraph, FamilyError> {
        Ok(FiniteGraph::new(&edge::read(bytes)?))
    }

    fn digits(&self, _instance: &FiniteGraph) -> u32 {
        0
    }

    fn solve(&self, instance: &FiniteGraph, _limits: Limits) -> Result<Report<i64, Vec<usize>>, FamilyError> {
        let start = Instant::now();
        let sides = two_colour(&instance.graph)?;
        let matching = matching::maximum_bipartite_matching(&instance.graph, &sides)?;
        let elapsed = start.elapsed();
        Ok(matching_report(instance, &matching.edges, elapsed))
    }
}

/// Reports the matched `edges` by the file's ids, with their number as the cost.
fn matching_report(instance: &FiniteGraph, edges: &[EdgeId], elapsed: Duration) -> Report<i64, Vec<usize>> {
    let ids: Vec<usize> = edges
        .iter()
        .map(|edge| instance.file_edges[edge.index()].index())
        .collect();
    let size = ids.len() as i64;
    optimal_report(ids, size, elapsed)
}

/// Runs [`matching::maximum_matching`] on `p edge` files.
#[derive(Debug, Clone, Copy, Default)]
pub struct Edmonds;

impl Adapter for Edmonds {
    type Instance = FiniteGraph;
    type Cost = i64;
    type Assignment = Vec<usize>;

    fn solver(&self) -> SolverInfo {
        solver_info("graph.edmonds")
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<FiniteGraph, FamilyError> {
        Ok(FiniteGraph::new(&edge::read(bytes)?))
    }

    fn digits(&self, _instance: &FiniteGraph) -> u32 {
        0
    }

    fn solve(&self, instance: &FiniteGraph, _limits: Limits) -> Result<Report<i64, Vec<usize>>, FamilyError> {
        let start = Instant::now();
        let matching = matching::maximum_matching(&instance.graph);
        let elapsed = start.elapsed();
        Ok(matching_report(instance, &matching.edges, elapsed))
    }
}

/// Runs the weighted blossom on `p edge` files, in one of its three modes. Its id is the
/// same in all, and the record's solver configuration holds the mode.
#[derive(Debug, Clone, Copy, Default)]
pub enum WeightedBlossom {
    /// Runs [`matching::maximum_weight_matching`].
    #[default]
    MaximumWeight,
    /// Runs [`matching::maximum_cardinality_matching`]. Finding the barrier that its
    /// result carries counts towards the solve's time.
    MaximumCardinality,
    /// Runs [`matching::minimum_weight_perfect_matching`].
    MinimumPerfect,
}

impl Adapter for WeightedBlossom {
    type Instance = WeightedGraph;
    type Cost = i64;
    type Assignment = Vec<usize>;

    fn solver(&self) -> SolverInfo {
        let mode = match self {
            Self::MaximumWeight => "maximum_weight",
            Self::MaximumCardinality => "maximum_cardinality",
            Self::MinimumPerfect => "minimum_perfect",
        };
        SolverInfo {
            configuration: BTreeMap::from([("mode".to_owned(), mode.to_owned())]),
            ..solver_info("graph.weighted_blossom")
        }
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<WeightedGraph, FamilyError> {
        Ok(edge::read(bytes)?)
    }

    fn digits(&self, _instance: &WeightedGraph) -> u32 {
        0
    }

    fn solve(&self, file: &WeightedGraph, _limits: Limits) -> Result<Report<i64, Vec<usize>>, FamilyError> {
        let start = Instant::now();
        let found = match self {
            Self::MaximumWeight => Some(matching::maximum_weight_matching(&file.graph, &file.weights)?),
            Self::MaximumCardinality => {
                Some(matching::maximum_cardinality_matching(&file.graph, &file.weights)?.matching)
            }
            Self::MinimumPerfect => match matching::minimum_weight_perfect_matching(&file.graph, &file.weights)? {
                PerfectMatchingOutcome::Optimal(matching) => Some(matching),
                PerfectMatchingOutcome::Infeasible { .. } => None,
            },
        };
        let elapsed = start.elapsed();
        Ok(match found {
            Some(matching) => {
                let ids = matching.edges.iter().map(|edge| edge.index()).collect();
                optimal_report(ids, matching.weight, elapsed)
            }
            None => infeasible_report(elapsed),
        })
    }
}

/// Runs [`assignment::minimum_assignment`] on `p asn` files.
#[derive(Debug, Clone, Copy, Default)]
pub struct ShortestAugmentingPath;

impl Adapter for ShortestAugmentingPath {
    type Instance = asn::Assignment;
    type Cost = i64;
    type Assignment = Vec<usize>;

    fn solver(&self) -> SolverInfo {
        solver_info("graph.assignment")
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<asn::Assignment, FamilyError> {
        Ok(asn::read(bytes)?)
    }

    fn digits(&self, _instance: &asn::Assignment) -> u32 {
        0
    }

    fn solve(&self, instance: &asn::Assignment, _limits: Limits) -> Result<Report<i64, Vec<usize>>, FamilyError> {
        let start = Instant::now();
        let outcome = assignment::minimum_assignment(&instance.graph, &instance.sides, &instance.costs)?;
        let elapsed = start.elapsed();
        Ok(match outcome {
            AssignmentOutcome::Optimal(found) => {
                let ids = found.edges.iter().map(|edge| edge.index()).collect();
                optimal_report(ids, found.cost, elapsed)
            }
            AssignmentOutcome::Infeasible { .. } => infeasible_report(elapsed),
        })
    }
}

/// Runs [`flow::maximum_flow`] on `p max` files. Validating the capacities counts
/// towards the solve's time.
#[derive(Debug, Clone, Copy, Default)]
pub struct Dinic;

impl Adapter for Dinic {
    type Instance = max::FlowNetwork;
    type Cost = i64;
    type Assignment = Vec<i64>;

    fn solver(&self) -> SolverInfo {
        solver_info("graph.dinic")
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<max::FlowNetwork, FamilyError> {
        Ok(max::read(bytes)?)
    }

    fn digits(&self, _instance: &max::FlowNetwork) -> u32 {
        0
    }

    fn solve(&self, network: &max::FlowNetwork, _limits: Limits) -> Result<Report<i64, Vec<i64>>, FamilyError> {
        let start = Instant::now();
        let instance = flow::Instance::directed(&network.graph, &network.capacities, network.source, network.sink)?;
        let outcome = flow::maximum_flow(&instance);
        let elapsed = start.elapsed();
        Ok(match outcome {
            FlowOutcome::Optimal(found) => optimal_report(found.flows, found.value, elapsed),
            FlowOutcome::Infeasible { .. } => infeasible_report(elapsed),
        })
    }
}

/// Runs [`cut::global_minimum_cut`] on `p edge` files. Validating the weights counts
/// towards the solve's time.
#[derive(Debug, Clone, Copy, Default)]
pub struct StoerWagner;

impl Adapter for StoerWagner {
    type Instance = WeightedGraph;
    type Cost = i64;
    type Assignment = Vec<bool>;

    fn solver(&self) -> SolverInfo {
        solver_info("graph.stoer_wagner")
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<WeightedGraph, FamilyError> {
        Ok(edge::read(bytes)?)
    }

    fn digits(&self, _instance: &WeightedGraph) -> u32 {
        0
    }

    fn solve(&self, file: &WeightedGraph, _limits: Limits) -> Result<Report<i64, Vec<bool>>, FamilyError> {
        let start = Instant::now();
        let instance = cut::Instance::new(&file.graph, &file.weights)?;
        let outcome = cut::global_minimum_cut(&instance);
        let elapsed = start.elapsed();
        Ok(match outcome {
            CutOutcome::Optimal(found) => optimal_report(found.side, found.value, elapsed),
            CutOutcome::Infeasible { .. } => infeasible_report(elapsed),
        })
    }
}

/// Runs [`cut_tree::minimum_cut_tree`] on `p edge` files. Validating the weights counts
/// towards the solve's time.
#[derive(Debug, Clone, Copy, Default)]
pub struct Gusfield;

impl Adapter for Gusfield {
    type Instance = WeightedGraph;
    type Cost = i64;
    type Assignment = Vec<i64>;

    fn solver(&self) -> SolverInfo {
        solver_info("graph.cut_tree")
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<WeightedGraph, FamilyError> {
        Ok(edge::read(bytes)?)
    }

    fn digits(&self, _instance: &WeightedGraph) -> u32 {
        0
    }

    fn solve(&self, file: &WeightedGraph, _limits: Limits) -> Result<Report<i64, Vec<i64>>, FamilyError> {
        let start = Instant::now();
        let instance = cut_tree::Instance::new(&file.graph, &file.weights)?;
        let tree = cut_tree::minimum_cut_tree(&instance);
        let elapsed = start.elapsed();
        let certificate = tree
            .edges
            .iter()
            .flat_map(|edge| [edge.parent.index() as i64, edge.value])
            .collect();
        Ok(optimal_report(certificate, tree.total, elapsed))
    }
}

/// Runs [`scc::strongly_connected_components`] on `p sp` files.
#[derive(Debug, Clone, Copy, Default)]
pub struct Tarjan;

impl Adapter for Tarjan {
    type Instance = Digraph;
    type Cost = i64;
    type Assignment = Vec<u32>;

    fn solver(&self) -> SolverInfo {
        solver_info("graph.scc")
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<Digraph, FamilyError> {
        Ok(sp::read(bytes)?.graph)
    }

    fn digits(&self, _instance: &Digraph) -> u32 {
        0
    }

    fn solve(&self, graph: &Digraph, _limits: Limits) -> Result<Report<i64, Vec<u32>>, FamilyError> {
        let start = Instant::now();
        let components = scc::strongly_connected_components(graph);
        let elapsed = start.elapsed();
        Ok(optimal_report(components.labels, i64::from(components.count), elapsed))
    }
}

/// Runs [`degeneracy::core_decomposition`] on `p edge` files.
#[derive(Debug, Clone, Copy, Default)]
pub struct BatageljZaversnik;

impl Adapter for BatageljZaversnik {
    type Instance = Graph;
    type Cost = i64;
    type Assignment = Vec<u32>;

    fn solver(&self) -> SolverInfo {
        solver_info("graph.degeneracy")
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<Graph, FamilyError> {
        Ok(edge::read(bytes)?.graph)
    }

    fn digits(&self, _instance: &Graph) -> u32 {
        0
    }

    fn solve(&self, graph: &Graph, _limits: Limits) -> Result<Report<i64, Vec<u32>>, FamilyError> {
        let start = Instant::now();
        let cores = degeneracy::core_decomposition(graph);
        let elapsed = start.elapsed();
        let order = cores.order.iter().map(|node| node.index() as u32);
        let certificate = cores.core_numbers.iter().copied().chain(order).collect();
        Ok(optimal_report(certificate, i64::from(cores.degeneracy), elapsed))
    }
}

/// Runs a greedy [`colouring`] heuristic on `p edge` files, and [`colouring::greedy_clique`]
/// for a lower bound. Its id is `graph.dsatur` whatever the heuristic, and the record's
/// solver configuration holds the heuristic. Finding the clique counts towards the
/// solve's time.
#[derive(Debug, Clone, Copy, Default)]
pub enum GreedyColouring {
    /// Runs [`colouring::dsatur`].
    #[default]
    Dsatur,
    /// Runs [`colouring::largest_first`].
    LargestFirst,
    /// Runs [`colouring::smallest_last`].
    SmallestLast,
    /// Runs [`colouring::rlf`].
    Rlf,
}

impl Adapter for GreedyColouring {
    type Instance = Graph;
    type Cost = i64;
    type Assignment = Vec<u32>;

    fn solver(&self) -> SolverInfo {
        let heuristic = match self {
            Self::Dsatur => "dsatur",
            Self::LargestFirst => "largest_first",
            Self::SmallestLast => "smallest_last",
            Self::Rlf => "rlf",
        };
        SolverInfo {
            configuration: BTreeMap::from([("algorithm".to_owned(), heuristic.to_owned())]),
            ..solver_info("graph.dsatur")
        }
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<Graph, FamilyError> {
        Ok(edge::read(bytes)?.graph)
    }

    fn digits(&self, _instance: &Graph) -> u32 {
        0
    }

    fn solve(&self, graph: &Graph, _limits: Limits) -> Result<Report<i64, Vec<u32>>, FamilyError> {
        let start = Instant::now();
        let found = match self {
            Self::Dsatur => colouring::dsatur(graph),
            Self::LargestFirst => colouring::largest_first(graph),
            Self::SmallestLast => colouring::smallest_last(graph),
            Self::Rlf => colouring::rlf(graph),
        };
        let clique = colouring::greedy_clique(graph);
        let elapsed = start.elapsed();

        let lower_bound = clique.len() as i64;
        let colour_count = i64::from(found.colour_count);
        let clique_nodes = clique.iter().map(|node| node.index() as u32);
        let certificate = found.colours.into_iter().chain(clique_nodes).collect();
        Ok(bounded_report(certificate, colour_count, lower_bound, elapsed))
    }
}

/// Runs [`triangles::count`], the edge iterator, on the graph layouts that
/// [`formats::read_graph`] reads.
#[derive(Debug, Clone, Copy, Default)]
pub struct EdgeIterator;

impl Adapter for EdgeIterator {
    type Instance = Graph;
    type Cost = i64;
    type Assignment = Vec<u64>;

    fn solver(&self) -> SolverInfo {
        solver_info("graph.triangles")
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<Graph, FamilyError> {
        Ok(formats::read_graph(format, bytes)?)
    }

    fn digits(&self, _instance: &Graph) -> u32 {
        0
    }

    fn solve(&self, graph: &Graph, _limits: Limits) -> Result<Report<i64, Vec<u64>>, FamilyError> {
        let start = Instant::now();
        let counts = triangles::count(&SimpleGraph::new(graph));
        let elapsed = start.elapsed();
        Ok(optimal_report(counts.per_node, finite_cost(counts.total)?, elapsed))
    }
}

/// Runs [`truss::truss_decomposition`], Wang and Cheng's peeling, on the graph layouts
/// that [`formats::read_graph`] reads.
#[derive(Debug, Clone, Copy, Default)]
pub struct WangCheng;

impl Adapter for WangCheng {
    type Instance = Graph;
    type Cost = i64;
    type Assignment = Vec<u32>;

    fn solver(&self) -> SolverInfo {
        solver_info("graph.k_truss")
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<Graph, FamilyError> {
        Ok(formats::read_graph(format, bytes)?)
    }

    fn digits(&self, _instance: &Graph) -> u32 {
        0
    }

    fn solve(&self, graph: &Graph, _limits: Limits) -> Result<Report<i64, Vec<u32>>, FamilyError> {
        let start = Instant::now();
        let decomposition = truss::truss_decomposition(&SimpleGraph::new(graph));
        let elapsed = start.elapsed();
        let truss_numbers = decomposition.truss_numbers.iter().map(|number| number.unwrap_or(0));
        let order = decomposition.order.iter().flatten().map(|node| node.index() as u32);
        let certificate = truss_numbers.chain(order).collect();
        Ok(optimal_report(certificate, i64::from(decomposition.max_truss), elapsed))
    }
}

/// Runs [`chordal::recognise`], maximum cardinality search, on `p edge` files, and finds
/// a maximum clique of a chordal graph. Finding the clique counts towards the solve's
/// time.
#[derive(Debug, Clone, Copy, Default)]
pub struct MaximumCardinalitySearch;

impl Adapter for MaximumCardinalitySearch {
    type Instance = Graph;
    type Cost = i64;
    type Assignment = Vec<u32>;

    fn solver(&self) -> SolverInfo {
        solver_info("graph.chordal")
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<Graph, FamilyError> {
        Ok(edge::read(bytes)?.graph)
    }

    fn digits(&self, _instance: &Graph) -> u32 {
        0
    }

    fn solve(&self, graph: &Graph, _limits: Limits) -> Result<Report<i64, Vec<u32>>, FamilyError> {
        let start = Instant::now();
        let found = chordal::recognise(graph).map(|order| (order.maximum_clique(), order));
        let elapsed = start.elapsed();
        let Ok((clique, order)) = found else {
            return Ok(infeasible_report(elapsed));
        };
        let clique_size = clique.len() as i64;
        let certificate = order
            .order()
            .iter()
            .chain(&clique)
            .map(|node| node.index() as u32)
            .collect();
        Ok(optimal_report(certificate, clique_size, elapsed))
    }
}

/// Runs a greedy elimination heuristic of [`tree_decomposition`] on the graph layouts that
/// [`formats::read_graph`] reads, such as `p edge` and PACE `.gr` files, and
/// [`degeneracy::core_decomposition`] for a lower bound on the treewidth. Each heuristic
/// has its own id. Finding the degeneracy counts towards the solve's time.
#[derive(Debug, Clone, Copy, Default)]
pub enum GreedyElimination {
    /// Runs [`tree_decomposition::min_fill`], with the id `graph.min_fill`.
    #[default]
    MinFill,
    /// Runs [`tree_decomposition::min_degree`], with the id `graph.min_degree`.
    MinDegree,
}

impl GreedyElimination {
    /// Runs the heuristic on `graph`, as [`solve`](Adapter::solve) does.
    pub fn eliminate(self, graph: &Graph) -> tree_decomposition::Elimination {
        match self {
            Self::MinFill => tree_decomposition::min_fill(graph),
            Self::MinDegree => tree_decomposition::min_degree(graph),
        }
    }
}

impl Adapter for GreedyElimination {
    type Instance = Graph;
    type Cost = i64;
    type Assignment = Vec<u32>;

    fn solver(&self) -> SolverInfo {
        solver_info(match self {
            Self::MinFill => "graph.min_fill",
            Self::MinDegree => "graph.min_degree",
        })
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<Graph, FamilyError> {
        Ok(formats::read_graph(format, bytes)?)
    }

    fn digits(&self, _instance: &Graph) -> u32 {
        0
    }

    fn solve(&self, graph: &Graph, _limits: Limits) -> Result<Report<i64, Vec<u32>>, FamilyError> {
        let start = Instant::now();
        let elimination = self.eliminate(graph);
        let degeneracy = degeneracy::core_decomposition(graph).degeneracy;
        let elapsed = start.elapsed();

        let width = i64::from(elimination.decomposition.width());
        let certificate = elimination.order.iter().map(|node| node.index() as u32).collect();
        Ok(bounded_report(certificate, width, i64::from(degeneracy), elapsed))
    }
}

/// Runs [`arborescence::minimum_arborescence`] on `p sp` files, from `root`. Validating
/// the weights counts towards the solve's time.
#[derive(Debug, Clone, Copy)]
pub struct MinimumArborescence {
    /// The root, counting nodes from zero. The default is the file's first node.
    pub root: NodeId,
}

impl Default for MinimumArborescence {
    fn default() -> Self {
        Self { root: NodeId::new(0) }
    }
}

impl Adapter for MinimumArborescence {
    type Instance = sp::WeightedDigraph;
    type Cost = i64;
    type Assignment = Vec<usize>;

    fn solver(&self) -> SolverInfo {
        let root = (self.root.index() + 1).to_string();
        SolverInfo {
            configuration: BTreeMap::from([("root".to_owned(), root)]),
            ..solver_info("graph.arborescence")
        }
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<sp::WeightedDigraph, FamilyError> {
        Ok(sp::read(bytes)?)
    }

    fn digits(&self, _instance: &sp::WeightedDigraph) -> u32 {
        0
    }

    fn solve(&self, file: &sp::WeightedDigraph, _limits: Limits) -> Result<Report<i64, Vec<usize>>, FamilyError> {
        let start = Instant::now();
        let instance = arborescence::Instance::new(&file.graph, &file.weights, self.root)?;
        let outcome = arborescence::minimum_arborescence(&instance);
        let elapsed = start.elapsed();
        Ok(match outcome {
            ArborescenceOutcome::Optimal(found) => {
                let ids = found.edges.iter().map(|edge| edge.index()).collect();
                optimal_report(ids, found.weight, elapsed)
            }
            ArborescenceOutcome::Infeasible { .. } => infeasible_report(elapsed),
        })
    }
}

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
        outcome: Outcome::Optimal(solution),
        statistics: Statistics { nodes: 0, elapsed },
    }
}

/// Reports a heuristic's `certificate` of the finite `cost`, which minimises, as a proven
/// optimum if it meets `lower_bound`, or as feasible with that bound otherwise.
fn bounded_report<A>(certificate: A, cost: i64, lower_bound: i64, elapsed: Duration) -> Report<i64, A> {
    if cost == lower_bound {
        return optimal_report(certificate, cost, elapsed);
    }
    let solution = Solution::new(certificate, cost).expect("a count is finite");
    Report {
        outcome: Outcome::Feasible {
            solution,
            lower_bound: Some(lower_bound),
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
