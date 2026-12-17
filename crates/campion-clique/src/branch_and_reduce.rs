//! An experimental exact minimum vertex cover solver: branch and reduce on the sparse
//! graph, with clique covers as bounds.
//!
//! ```
//! use campion_clique::branch_and_reduce::solve;
//! use campion_clique::{Instance, Problem};
//! use campion_core::{Limits, Outcome, SolutionChecker};
//! use campion_graph::Graph;
//!
//! // A cycle 0 to 4.
//! let graph = Graph::from_edges(5, &[0, 1, 2, 3, 4], &[1, 2, 3, 4, 0])?;
//! let report = solve(&graph, Limits::default())?;
//!
//! let Outcome::Optimal { solution: cover, .. } = report.outcome else { unreachable!() };
//! assert_eq!(cover.cost(), 3);
//! assert_eq!(Instance::new(&graph, Problem::MinVertexCover).check(&cover), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! [`vertex_cover::solve`] reduces the graph once and searches the dense complement of what
//! remains. This solver reduces again at every search node and never builds a complement of
//! a large or sparse graph.
//!
//! # The algorithm
//!
//! The search looks for a maximum independent set, and the solution is the nodes outside
//! it. Each call has a graph and a target, the least size of a set worth finding. It works
//! on a residual graph, which starts as a copy of its graph, and repeats these steps:
//!
//! 1. **Reduce** the residual graph with the [`kernel`] rules. The Nemhauser-Trotter rule
//!    takes a matching of the whole graph, so it runs first on the input and then only
//!    where the residual graph has lost a quarter of the nodes that its last run left.
//! 2. **Bound** each connected component by the smallest of the bounds
//!    [below](#the-bounds-of-the-search). If their sum falls short of the target, the
//!    call is done.
//! 3. **Split** a graph of several components, or none. Another call solves each, the
//!    smallest first. Its target is what the others leave to find, so the split ends at the
//!    first component that cannot reach its own.
//! 4. **Find a set greedily** in a single component, by ascending degree. If it reaches the
//!    target, it is the best set so far, and the target becomes one more than its size.
//! 5. **Hand over** a component that is small and dense to [`max_clique::solve`], on its
//!    complement.
//! 6. **Branch** on a node of largest degree, on a tie the one with fewest edges among its
//!    neighbours. First another call takes the node into the independent set, which puts
//!    its neighbours in the cover. Then this call puts the node itself in the cover,
//!    removes it and repeats.
//!
//! Putting a node of a large graph in the cover removes one node, and taking it removes
//! its whole neighbourhood. The first kind of branch can therefore follow itself thousands
//! of times, so it is a loop that keeps only the steps of the [lift](kernel#steps-and-the-lift),
//! and the second kind is a recursive call.
//!
//! ## The bounds of the search
//!
//! Each bound is an upper bound on the size of an independent set of a component:
//!
//! - half its nodes, rounded down, if the Nemhauser-Trotter rule has just run. The rule
//!   then leaves a graph whose relaxation has an optimum of 1/2 at every node. After the
//!   other rules alone this is no bound: the complete bipartite graph of 4 and 10 nodes has
//!   an independent set of 10;
//! - the number of cliques in the partition of
//!   [`clique_cover`](crate::clique_cover#the-bound-of-the-solvers);
//! - the bound of the [greedy double clique cover](crate::clique_cover#the-greedy-cover),
//!   unless the average degree is above 40.
//!
//! # Limits
//!
//! `limits` cover the whole solve. The search checks them before each branch and each
//! clique search, after the greedy set, so a stopped solve always has a solution: it is
//! [`Outcome::Feasible`], never unknown. The statistics count each branch and each search
//! node of the clique solver. The solver is deterministic, so a node limit stops it at the
//! same point on every run, and a graph that the reductions, bounds and greedy sets decide
//! is optimal under any limit.
//!
//! The bound of a stopped solve is the better of two on the input graph itself, not on a
//! reduced one: that of [`vertex_cover::bound`], and that of the greedy double clique cover
//! of the input, unless its average degree is above 40. Its witness is the
//! [`DoubleCliqueCover`] that proves it. The solver computes both after the search stops, so
//! a stopped solve runs past its time limit by that long. A finished solve has no witness.
//!
//! Before any search, the solver returns [`ComponentTooLarge`] if a component of the input's
//! kernel has more than [`MAX_COMPONENT_NODES`] nodes, so the error never depends on the
//! limits.
//!
//! # Sources
//!
//! - T. Akiba and Y. Iwata, Branch-and-reduce exponential/FPT algorithms in practice: a
//!   case study of vertex cover, Theoretical Computer Science 609, 2016,
//!   <https://arxiv.org/abs/1411.2680>: the reductions, the branching and the bound by
//!   cliques.
//! - D. Hespe, S. Lamm, C. Schulz and D. Strash, WeGotYouCovered: the winning solver from
//!   the PACE 2019 challenge, vertex cover track, <https://arxiv.org/abs/1908.06795>: a
//!   portfolio of branch and reduce and maximum clique search on the complement.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_core::{Bound, Limits, Outcome};
use campion_graph::{Graph, NodeId, SimpleGraph};

use crate::clique_cover::{self, DoubleCliqueCover};
use crate::independent_set::{self, Budget, Component, Found, SetReport};
use crate::kernel::{self, Kernel, Lift, Rule};
use crate::{max_clique, vertex_cover};

/// The most nodes that a component of the input's kernel may have.
///
/// The depth and the memory of the search were measured up to this size. On a random cubic
/// graph of 4096 nodes, 3000 search nodes reached 139 nested calls, of about 1.2 kB of stack
/// each in an optimised build.
pub const MAX_COMPONENT_NODES: u32 = 4096;

/// The largest average degree of a graph whose greedy double clique cover the solver builds.
/// On `vc-exact_175` of PACE 2019, of average degree 286, that cover took 4.7 s to prove 260,
/// and the clique partition 4 ms to prove 100.
const MAX_COVER_DEGREE: u64 = 40;

/// The most nodes of a component that the solver hands to the clique search. The search was
/// compared with branching on random graphs of 60 to 120 nodes.
const MAX_COMPLEMENT_NODES: u32 = 128;

/// The least density, in percent of all pairs of nodes, of a component that the solver
/// hands to the clique search. On random graphs of 120 nodes, that search was 18 times as
/// fast as branching at 25 percent. At 10 percent it did not finish any of three graphs in 3 s
/// each, and branching solved them in 2.2 s together.
const MIN_COMPLEMENT_DENSITY_PERCENT: u64 = 20;

/// Every rule but Nemhauser-Trotter.
const LOCAL_RULES: [Rule; 4] = [Rule::Degree, Rule::Fold, Rule::Domination, Rule::Twin];

/// Finds a minimum vertex cover of `graph`, whose self-loops and parallel edges are inert.
///
/// The solution's nodes are in ascending order and its cost is their number. A finished
/// solve is optimal. A solve that `limits` stop is feasible, with a lower bound on the size
/// of a vertex cover of `graph` and its witness, as the [module](self#limits) describes. A
/// component of the kernel of more than [`MAX_COMPONENT_NODES`] nodes is
/// [`ComponentTooLarge`].
pub fn solve(graph: &Graph, limits: Limits) -> Result<SetReport, ComponentTooLarge> {
    let mut search = Search {
        budget: Budget::new(limits),
        is_stopped: false,
    };
    let (kernel_graph, lift) = kernel::reduce(graph).into_parts();
    check_component_sizes(&kernel_graph)?;
    let kernel_set = search
        .search(kernel_graph, None, 0)
        .expect("the greedy sets reach a target of no nodes");
    let found = Found {
        set: lift.apply(&kernel_set),
        bound: search.is_stopped.then(|| input_bound(graph)),
        statistics: search.budget.spent(),
    };
    Ok(vertex_cover::cover_report(graph, found))
}

fn check_component_sizes(kernel_graph: &Graph) -> Result<(), ComponentTooLarge> {
    let components = campion_graph::components(kernel_graph);
    let mut sizes = vec![0_u32; components.count as usize];
    for &label in &components.labels {
        sizes[label as usize] += 1;
    }
    match sizes.into_iter().find(|&nodes| nodes > MAX_COMPONENT_NODES) {
        Some(nodes) => Err(ComponentTooLarge { nodes }),
        None => Ok(()),
    }
}

/// Returns the upper bound on the size of an independent set of the input `graph` that a
/// stopped solve reports.
fn input_bound(graph: &Graph) -> Bound<i64, DoubleCliqueCover> {
    let bound = independent_set::bound(graph);
    match greedy_cover_bound(&SimpleGraph::new(graph)) {
        Some(greedy) if greedy.value < bound.value => greedy,
        _ => bound,
    }
}

/// Returns the bound of the greedy double clique cover of `graph`, or `None` if its average
/// degree is above [`MAX_COVER_DEGREE`].
fn greedy_cover_bound(graph: &SimpleGraph) -> Option<Bound<i64, DoubleCliqueCover>> {
    let degree_sum = 2 * u64::from(graph.edge_count());
    if degree_sum > MAX_COVER_DEGREE * u64::from(graph.node_count()) {
        return None;
    }
    let cover = clique_cover::greedy_cover(graph);
    Some(Bound {
        value: i64::from(cover.proven_bound(graph.node_count())),
        witness: cover,
    })
}

/// The state that the calls of one solve share.
struct Search {
    budget: Budget,
    /// Whether a limit has stopped the search, which makes its sets lower bounds only.
    is_stopped: bool,
}

impl Search {
    /// Returns an independent set of `graph` of at least `target` nodes, or `None` if it
    /// found none. Unless a limit stopped the search, the set is maximum, and `None` proves
    /// that `graph` has no independent set of `target` nodes. A stopped search still reaches
    /// a target of 0.
    ///
    /// `relaxed_node_count` is the number of nodes that the last run of the
    /// Nemhauser-Trotter rule left on the way to `graph`, or `None` before the first.
    fn search(&mut self, graph: Graph, mut relaxed_node_count: Option<u32>, target: usize) -> Option<Vec<NodeId>> {
        let mut path = CoverPath::new(target);
        let mut residual = Subgraph {
            nodes: nodes(&graph).collect(),
            graph,
        };
        loop {
            let is_relaxed = has_shrunk(residual.graph.node_count(), relaxed_node_count);
            let (kernel_graph, lift) = reduce(&residual.graph, is_relaxed).into_parts();
            path.push(residual.nodes, lift);
            if is_relaxed {
                relaxed_node_count = Some(kernel_graph.node_count());
            }

            let mut components = bounded_components(&kernel_graph, is_relaxed);
            let bound = components.iter().map(|bounded| bounded.bound).sum::<usize>();
            if bound < path.missing() {
                return path.best;
            }
            if components.len() != 1 {
                components.sort_by_key(|bounded| bounded.component.graph.node_count());
                if let Some(set) = self.search_components(components, relaxed_node_count, path.missing()) {
                    path.offer(set);
                }
                return path.best;
            }

            let simple = SimpleGraph::new(&kernel_graph);
            path.offer(greedy_set(&simple));
            if bound < path.missing() {
                return path.best;
            }
            if self.budget.is_exhausted() {
                self.is_stopped = true;
                return path.best;
            }
            if is_small_and_dense(&simple) {
                path.offer(self.search_complement(&kernel_graph));
                return path.best;
            }

            self.budget.nodes += 1;
            let pivot = pivot(&simple);
            if let Some(set) = self.search_taking(pivot, &kernel_graph, relaxed_node_count, path.missing()) {
                path.offer(set);
            }
            if self.is_stopped {
                return path.best;
            }
            residual = induced(&kernel_graph, |node| node != pivot);
        }
    }

    /// Returns an independent set of at least `target` nodes of the graph that `components`
    /// make up, under the contract of [`search`](Self::search).
    fn search_components(
        &mut self,
        components: Vec<BoundedComponent>,
        relaxed_node_count: Option<u32>,
        target: usize,
    ) -> Option<Vec<NodeId>> {
        let mut bound_to_come = components.iter().map(|bounded| bounded.bound).sum::<usize>();
        let mut set = Vec::new();
        for BoundedComponent { component, bound } in components {
            bound_to_come -= bound;
            let component_target = target.saturating_sub(set.len() + bound_to_come);
            let component_set = self.search(component.graph, relaxed_node_count, component_target)?;
            set.extend(component_set.iter().map(|node| component.kernel_nodes[node.index()]));
        }
        Some(set)
    }

    /// Returns an independent set of `graph` that holds `taken` and has at least `target`
    /// nodes, or `None`, as [`search`](Self::search) does over the sets that hold `taken`.
    fn search_taking(
        &mut self,
        taken: NodeId,
        graph: &Graph,
        relaxed_node_count: Option<u32>,
        target: usize,
    ) -> Option<Vec<NodeId>> {
        let neighbours = graph.neighbours(taken);
        let Subgraph { graph, nodes } =
            induced(graph, |node| node != taken && neighbours.binary_search(&node).is_err());
        let set = self.search(graph, relaxed_node_count, target.saturating_sub(1))?;
        Some(set.iter().map(|node| nodes[node.index()]).chain([taken]).collect())
    }

    /// Returns an independent set of `graph` from the clique search on its complement, which
    /// is maximum unless a limit stops that search.
    fn search_complement(&mut self, graph: &Graph) -> Vec<NodeId> {
        let complement = independent_set::complement(graph);
        let report = max_clique::solve(&complement, self.budget.remaining());
        self.budget.nodes += report.statistics.nodes;
        self.is_stopped |= !matches!(report.outcome, Outcome::Optimal { .. });
        let clique = report
            .outcome
            .solution()
            .expect("the clique solver always keeps its greedy clique");
        clique.assignment().clone()
    }
}

/// The path of cover branches that one call of [`Search::search`] follows from its graph to
/// the current residual graph, with the best independent set found on the way.
struct CoverPath {
    steps: Vec<PathStep>,
    /// The number of nodes that lifting a set of the current residual graph along the path
    /// adds.
    gain: usize,
    /// The least size of an independent set of the call's graph worth finding: the target of
    /// the call, then one more than the size of `best`.
    target: usize,
    /// The best independent set of the call's graph so far.
    best: Option<Vec<NodeId>>,
}

/// A step along a [`CoverPath`]: some nodes of the graph before it go to the cover, and the
/// graph induced by the others is reduced.
struct PathStep {
    /// Per node of the induced graph, its node in the graph before the step.
    nodes: Vec<NodeId>,
    lift: Lift,
}

impl CoverPath {
    fn new(target: usize) -> Self {
        Self {
            steps: Vec::new(),
            gain: 0,
            target,
            best: None,
        }
    }

    fn push(&mut self, nodes: Vec<NodeId>, lift: Lift) {
        self.gain += lift.gain();
        self.steps.push(PathStep { nodes, lift });
    }

    /// Returns the least size of an independent set of the current residual graph whose lift
    /// reaches the target.
    fn missing(&self) -> usize {
        self.target.saturating_sub(self.gain)
    }

    /// Makes the lift of `set`, an independent set of the current residual graph, the best
    /// set if it reaches the target.
    fn offer(&mut self, set: Vec<NodeId>) {
        if set.len() < self.missing() {
            return;
        }
        let lifted = self.steps.iter().rev().fold(set, |set, step| {
            let induced_set = step.lift.apply(&set);
            induced_set.iter().map(|node| step.nodes[node.index()]).collect()
        });
        self.target = lifted.len() + 1;
        self.best = Some(lifted);
    }
}

/// A graph induced by some nodes of another.
struct Subgraph {
    graph: Graph,
    /// Per node of `graph`, its node in the other graph.
    nodes: Vec<NodeId>,
}

/// Returns the graph induced by the nodes of `graph` that `is_kept` accepts.
fn induced(graph: &Graph, is_kept: impl Fn(NodeId) -> bool) -> Subgraph {
    let kept: Vec<NodeId> = nodes(graph).filter(|&node| is_kept(node)).collect();
    let mut positions: Vec<Option<u32>> = vec![None; graph.node_count() as usize];
    for (position, node) in (0..).zip(&kept) {
        positions[node.index()] = Some(position);
    }
    let (sources, targets): (Vec<u32>, Vec<u32>) = graph
        .edges()
        .iter()
        .filter_map(|&[first, second]| positions[first.index()].zip(positions[second.index()]))
        .unzip();
    Subgraph {
        graph: Graph::from_edges(kept.len() as u32, &sources, &targets)
            .expect("an induced graph has no more edges than its graph"),
        nodes: kept,
    }
}

fn nodes(graph: &Graph) -> impl Iterator<Item = NodeId> + use<> {
    (0..graph.node_count()).map(NodeId::new)
}

/// Returns whether a graph of `node_count` nodes has lost at least a quarter of the
/// `relaxed_node_count` nodes that the last run of the Nemhauser-Trotter rule left, or there
/// was no run.
fn has_shrunk(node_count: u32, relaxed_node_count: Option<u32>) -> bool {
    relaxed_node_count.is_none_or(|relaxed| 4 * u64::from(node_count) <= 3 * u64::from(relaxed))
}

/// Reduces `graph` with every rule if `is_relaxed`, and otherwise with all but the
/// Nemhauser-Trotter rule.
fn reduce(graph: &Graph, is_relaxed: bool) -> Kernel {
    if is_relaxed {
        kernel::reduce(graph)
    } else {
        kernel::reduce_with(graph, &LOCAL_RULES)
    }
}

/// A connected component of a kernel graph with an upper bound on the size of its
/// independent sets.
struct BoundedComponent {
    component: Component,
    bound: usize,
}

/// Returns the connected components of `kernel_graph` with their bounds. `is_relaxed` says
/// that the Nemhauser-Trotter rule settles nothing in it.
fn bounded_components(kernel_graph: &Graph, is_relaxed: bool) -> Vec<BoundedComponent> {
    independent_set::components(kernel_graph)
        .into_iter()
        .map(|component| BoundedComponent {
            bound: independence_bound(&component.graph, is_relaxed),
            component,
        })
        .collect()
}

/// Returns the smallest of the [bounds of the search](self#the-bounds-of-the-search) on the
/// size of an independent set of `component`.
fn independence_bound(component: &Graph, is_relaxed: bool) -> usize {
    let simple = SimpleGraph::new(component);
    let relaxation = is_relaxed.then(|| component.node_count() as usize / 2);
    let cover = greedy_cover_bound(&simple).map(|bound| bound.value as usize);
    let partition = clique_cover::clique_partition(&simple).len();
    [relaxation, cover].into_iter().flatten().fold(partition, usize::min)
}

/// Returns a maximal independent set of `graph` that takes nodes by ascending degree, then
/// id.
fn greedy_set(graph: &SimpleGraph) -> Vec<NodeId> {
    let mut by_degree: Vec<NodeId> = (0..graph.node_count()).map(NodeId::new).collect();
    by_degree.sort_by_key(|&node| graph.degree(node));
    let mut is_blocked = vec![false; graph.node_count() as usize];
    let mut set = Vec::new();
    for node in by_degree {
        if !is_blocked[node.index()] {
            set.push(node);
            for neighbour in graph.neighbours(node) {
                is_blocked[neighbour.index()] = true;
            }
        }
    }
    set
}

/// Returns whether the clique search on its complement suits `component`.
fn is_small_and_dense(component: &SimpleGraph) -> bool {
    let nodes = u64::from(component.node_count());
    let pairs = nodes * nodes.saturating_sub(1) / 2;
    component.node_count() <= MAX_COMPLEMENT_NODES
        && 100 * u64::from(component.edge_count()) >= MIN_COMPLEMENT_DENSITY_PERCENT * pairs
}

/// Returns the node of the non-empty `graph` to branch on: one of largest degree, on a tie
/// the one with fewest edges among its neighbours, then the lowest.
fn pivot(graph: &SimpleGraph) -> NodeId {
    let nodes = || (0..graph.node_count()).map(NodeId::new);
    let max_degree = nodes().map(|node| graph.degree(node)).max();
    nodes()
        .filter(|&node| Some(graph.degree(node)) == max_degree)
        .min_by_key(|&node| neighbourhood_edge_count(graph, node))
        .expect("a component has a node")
}

/// Returns the number of edges that join two neighbours of `node`.
fn neighbourhood_edge_count(graph: &SimpleGraph, node: NodeId) -> usize {
    let mut is_neighbour = vec![false; graph.node_count() as usize];
    for neighbour in graph.neighbours(node) {
        is_neighbour[neighbour.index()] = true;
    }
    graph
        .neighbours(node)
        .iter()
        .flat_map(|&neighbour| graph.neighbours(neighbour))
        .filter(|other| is_neighbour[other.index()])
        .count()
        / 2
}

/// A component of the input's kernel has more nodes than the solver takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ComponentTooLarge {
    /// The component's number of nodes, more than [`MAX_COMPONENT_NODES`].
    pub nodes: u32,
}

impl Display for ComponentTooLarge {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "the kernel leaves a component of {} nodes, more than the {MAX_COMPONENT_NODES} that the solver searches",
            self.nodes
        )
    }
}

impl Error for ComponentTooLarge {}
