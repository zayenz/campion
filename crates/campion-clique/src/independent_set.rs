//! An exact maximum independent set solver: the [`kernel`] reductions, then the
//! [`max_clique`] solver on the complement of each component that remains.
//!
//! ```
//! use campion_clique::independent_set::solve;
//! use campion_clique::{Instance, Problem};
//! use campion_core::{Limits, Outcome, SolutionChecker};
//! use campion_graph::{Graph, NodeId};
//!
//! // A cycle 0 to 4.
//! let graph = Graph::from_edges(5, &[0, 1, 2, 3, 4], &[1, 2, 3, 4, 0])?;
//! let report = solve(&graph, Limits::default())?;
//!
//! let Outcome::Optimal { solution: set, .. } = report.outcome else { unreachable!() };
//! assert_eq!(set.cost(), 2);
//! assert_eq!(Instance::new(&graph, Problem::MaxIndependentSet).check(&set), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # The algorithm
//!
//! [`kernel::reduce`] settles part of the solution and leaves a smaller kernel graph,
//! with a lift that turns any independent set of the kernel graph into one of the input,
//! larger by a fixed amount. The kernel graph splits into connected components, and a
//! maximum independent set of it is one of each component. An independent set of a graph
//! is a clique of its complement, so [`max_clique::solve`] finds each component's set on
//! the component's complement. Components are solved one at a time because the
//! complement of a disconnected graph is connected, and one search over it would be far
//! larger. The solution is the lift of the nodes of each component's clique.
//!
//! The complement of a sparse component is dense, so each component must have at most
//! [`MAX_COMPONENT_NODES`] nodes. Before it builds any complement, the solver returns
//! [`ComponentTooLarge`] for the first component above that limit, so the error never
//! depends on the limits.
//!
//! # Limits
//!
//! `limits` cover the whole solve: the kernel and every component's search draw on one
//! budget of time and search nodes. The kernel always runs to completion and visits no
//! search node. Before each component, the solver stops if the time and nodes spent so far
//! reach `limits`, and otherwise searches the component with what is left of them. The
//! search nodes in the statistics are those of all the component searches.
//!
//! A stopped solve keeps what it has: a component whose search a limit stopped
//! contributes the best clique of that search, and a component not yet searched
//! contributes no nodes. The lift of those nodes is an independent set, so a stopped solve
//! is [`Outcome::Feasible`], never [`Outcome::Unknown`]. Its bound is an upper bound on
//! the size of an independent set of the input, from the linear relaxation or a clique
//! partition, with a [`DoubleCliqueCover`] of the input as its witness, as
//! [`clique_cover`](crate::clique_cover#the-bound-of-the-solvers) describes. The bound
//! takes a maximum matching after the search stops, so a stopped solve can run that long
//! past a time limit. A finished solve has no witness. Like the clique solver, the solve
//! is deterministic, so a node limit stops it at the same point on every run, and a graph
//! that the kernel decides completely is optimal under any limit.
//!
//! [`bound`] returns the same bound and witness without a search, for a caller that prunes
//! an outer search or screens instances by it.

use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::time::Instant;

use campion_core::{Bound, Limits, Outcome, Report, Solution, Statistics};
use campion_graph::{BitGraph, Components, Graph, GraphBuilder, NodeId};

use crate::clique_cover::{self, DoubleCliqueCover};
use crate::{kernel, max_clique};

/// The report of an independent set or vertex cover solve. A stopped solve's bound has a
/// [`DoubleCliqueCover`] as its witness, and a finished solve has none.
pub type SetReport = Report<i64, Vec<NodeId>, Option<DoubleCliqueCover>>;

/// The most nodes that a component of the kernel may have.
///
/// The solver builds a component's complement as a [`Graph`] for the clique solver,
/// which takes up to n²/2 edges for n nodes, some 50 MB at this limit. A clique search
/// of that size on a dense graph is beyond practical reach in any case.
pub const MAX_COMPONENT_NODES: u32 = 2048;

/// Finds a maximum independent set of `graph`, whose self-loops and parallel edges are
/// inert.
///
/// The solution's nodes are in ascending order and its cost is their number. A finished
/// solve is optimal. A solve that `limits` stop is feasible, with an upper bound on the
/// size of an independent set and its witness, as the [module](self#limits) describes. A
/// component of the kernel of more than [`MAX_COMPONENT_NODES`] nodes is
/// [`ComponentTooLarge`].
pub fn solve(graph: &Graph, limits: Limits) -> Result<SetReport, ComponentTooLarge> {
    let found = find(graph, limits)?;
    Ok(report(found.set, found.bound, found.statistics))
}

/// Returns an upper bound on the size of an independent set of `graph` without searching,
/// with the [`DoubleCliqueCover`] that proves it, as
/// [`clique_cover`](crate::clique_cover#the-bound-of-the-solvers) describes. Its cost is
/// dominated by one maximum matching of the bipartite double cover of `graph` by
/// Hopcroft-Karp; the greedy clique partition and the rest take O(n + m log n), so it runs
/// in O(n + m√n) time for n nodes and m edges. Unlike [`solve`], it takes graphs of any
/// size.
pub fn bound(graph: &Graph) -> Bound<i64, DoubleCliqueCover> {
    clique_cover::independence_bound(graph)
}

/// The independent set of a solve, before it becomes a report.
pub(crate) struct Found {
    /// The set's nodes, in ascending order.
    pub(crate) set: Vec<NodeId>,
    /// An upper bound on the size of an independent set, if a limit stopped the solve.
    /// A finished solve has none, as it proves the set maximum.
    pub(crate) bound: Option<Bound<i64, DoubleCliqueCover>>,
    pub(crate) statistics: Statistics,
}

/// Finds an independent set of `graph` as [`solve`] does.
pub(crate) fn find(graph: &Graph, limits: Limits) -> Result<Found, ComponentTooLarge> {
    let mut budget = Budget::new(limits);
    let kernel = kernel::reduce(graph);
    let components = components(kernel.graph());
    if let Some(component) = components
        .iter()
        .find(|component| component.graph.node_count() > MAX_COMPONENT_NODES)
    {
        return Err(ComponentTooLarge {
            nodes: component.graph.node_count(),
        });
    }

    let mut kernel_set = Vec::new();
    let mut is_maximum = true;
    for component in &components {
        if budget.is_exhausted() {
            is_maximum = false;
            break;
        }
        let complement = complement(&component.graph);
        let report = max_clique::solve(&complement, budget.remaining());
        budget.nodes += report.statistics.nodes;
        let (clique, is_finished) = match report.outcome {
            Outcome::Optimal { solution: clique, .. } => (clique, true),
            Outcome::Feasible { solution, .. } => (solution, false),
            Outcome::Infeasible | Outcome::Unknown { .. } => {
                unreachable!("the clique solver always keeps its greedy clique")
            }
        };
        is_maximum &= is_finished;
        kernel_set.extend(
            clique
                .assignment()
                .iter()
                .map(|node| component.kernel_nodes[node.index()]),
        );
    }
    let set = kernel.lift(&kernel_set);
    let bound = (!is_maximum).then(|| bound(graph));
    Ok(Found {
        set,
        bound,
        statistics: budget.spent(),
    })
}

/// Returns the report of a solution of `nodes`: optimal without a `bound`, and feasible
/// with it otherwise.
pub(crate) fn report(
    nodes: Vec<NodeId>,
    bound: Option<Bound<i64, DoubleCliqueCover>>,
    statistics: Statistics,
) -> SetReport {
    let size = nodes.len() as i64;
    let solution = Solution::new(nodes, size).expect("a set size is finite");
    let outcome = match bound {
        None => Outcome::Optimal {
            solution,
            witness: None,
        },
        Some(Bound { value, witness }) => Outcome::Feasible {
            solution,
            bound: Some(Bound {
                value,
                witness: Some(witness),
            }),
        },
    };
    Report { outcome, statistics }
}

/// The limits of a whole solve and what it has spent of them, which its searches share.
pub(crate) struct Budget {
    limits: Limits,
    start: Instant,
    /// The search nodes of the solve so far.
    pub(crate) nodes: u64,
}

impl Budget {
    /// Starts the clock of a solve under `limits`.
    pub(crate) fn new(limits: Limits) -> Self {
        Self {
            limits,
            start: Instant::now(),
            nodes: 0,
        }
    }

    pub(crate) fn spent(&self) -> Statistics {
        Statistics {
            nodes: self.nodes,
            elapsed: self.start.elapsed(),
        }
    }

    pub(crate) fn is_exhausted(&self) -> bool {
        self.limits.is_reached_by(&self.spent())
    }

    /// Returns the limits left for the next step.
    pub(crate) fn remaining(&self) -> Limits {
        let spent = self.spent();
        Limits {
            time: self.limits.time.map(|time| time.saturating_sub(spent.elapsed)),
            nodes: self.limits.nodes.map(|nodes| nodes.saturating_sub(spent.nodes)),
        }
    }
}

/// A connected component of a kernel graph.
pub(crate) struct Component {
    /// The component, in which node `i` is `kernel_nodes[i]`.
    pub(crate) graph: Graph,
    /// The component's nodes in the kernel graph, in ascending order.
    pub(crate) kernel_nodes: Vec<NodeId>,
}

/// Returns the connected components of `graph`, ordered by their smallest node.
pub(crate) fn components(graph: &Graph) -> Vec<Component> {
    let Components { count, labels } = campion_graph::components(graph);
    let mut kernel_nodes = vec![Vec::new(); count as usize];
    // Each node's id in its component.
    let positions: Vec<NodeId> = (0..graph.node_count())
        .map(NodeId::new)
        .zip(&labels)
        .map(|(node, &label)| {
            let members = &mut kernel_nodes[label as usize];
            members.push(node);
            NodeId::new(members.len() as u32 - 1)
        })
        .collect();
    let mut builders: Vec<GraphBuilder> = kernel_nodes
        .iter()
        .map(|members| {
            let mut builder = GraphBuilder::new();
            builder
                .add_nodes(members.len() as u32)
                .expect("a component has no more nodes than its graph");
            builder
        })
        .collect();
    for &[first, second] in graph.edges() {
        builders[labels[first.index()] as usize]
            .add_edge(positions[first.index()], positions[second.index()])
            .expect("a component has no more edges than its graph");
    }
    builders
        .into_iter()
        .zip(kernel_nodes)
        .map(|(builder, kernel_nodes)| Component {
            graph: builder.build(),
            kernel_nodes,
        })
        .collect()
}

/// Returns the complement of `graph`, in which two different nodes are adjacent exactly
/// when they are not adjacent in `graph`.
pub(crate) fn complement(graph: &Graph) -> Graph {
    let complement = BitGraph::from(graph).complement();
    let (sources, targets): (Vec<u32>, Vec<u32>) = (0..graph.node_count())
        .flat_map(|first| (first + 1..graph.node_count()).map(move |second| (first, second)))
        .filter(|&(first, second)| complement.is_adjacent(NodeId::new(first), NodeId::new(second)))
        .unzip();
    Graph::from_edges(graph.node_count(), &sources, &targets)
        .expect("a component of at most MAX_COMPONENT_NODES nodes has a complement within a Graph's limits")
}

/// A component of the kernel has more nodes than the solver takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ComponentTooLarge {
    /// The component's number of nodes, more than [`MAX_COMPONENT_NODES`].
    pub nodes: u32,
}

impl Display for ComponentTooLarge {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "the kernel leaves a component of {} nodes, more than the {MAX_COMPONENT_NODES} whose complement the \
             solver builds",
            self.nodes
        )
    }
}

impl Error for ComponentTooLarge {}
