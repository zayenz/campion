//! An exact maximum independent set solver: the [`kernel`] reductions, then the
//! [`max_clique`] solver on the complement of each component that remains.
//!
//! ```
//! use campion_clique::independent_set::solve;
//! use campion_clique::{Instance, Problem};
//! use campion_core::{Limits, Outcome, SolutionChecker};
//! use campion_graph::{Graph, NodeId};
//!
//! // A cycle 0 to 4, which the kernel leaves open.
//! let graph = Graph::from_edges(5, &[0, 1, 2, 3, 4], &[1, 2, 3, 4, 0])?;
//! let report = solve(&graph, Limits::default())?;
//!
//! let Outcome::Optimal(set) = report.outcome else { unreachable!() };
//! assert_eq!(set.cost(), 2);
//! assert_eq!(Instance::new(&graph, Problem::MaxIndependentSet).check(&set), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # The algorithm
//!
//! [`kernel::reduce`] fixes some nodes into the independent set and others out of it.
//! The open nodes that remain split into connected components, and a maximum independent
//! set of the kernel is one of each component. An independent set of a graph is a clique
//! of its complement, so [`max_clique::solve`] finds each component's set on the
//! component's complement. Components are solved one at a time because the complement of
//! a disconnected graph is connected, and one search over it would be far larger. The
//! solution is the fixed nodes and the nodes of each component's clique.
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
//! contributes no nodes. The fixed nodes are an independent set, so a stopped solve is
//! [`Outcome::Feasible`] with no bound, never [`Outcome::Unknown`]. Like the clique
//! solver, the solve is deterministic, so a node limit stops it at the same point on every
//! run, and a graph that the kernel decides completely is optimal under any limit.

use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::time::Instant;

use campion_core::{Limits, Outcome, Report, Solution, Statistics};
use campion_graph::{BitGraph, Components, Graph, GraphBuilder, NodeId};

use crate::{kernel, max_clique};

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
/// solve is optimal. A solve that `limits` stop is feasible with no bound, as the
/// [module](self#limits) describes. A component of the kernel of more than
/// [`MAX_COMPONENT_NODES`] nodes is [`ComponentTooLarge`].
pub fn solve(graph: &Graph, limits: Limits) -> Result<Report<i64, Vec<NodeId>>, ComponentTooLarge> {
    let found = find(graph, limits)?;
    Ok(report(found.set, found.is_maximum, found.statistics))
}

/// An independent set from [`find`].
pub(crate) struct Found {
    /// The set's nodes, in ascending order.
    pub(crate) set: Vec<NodeId>,
    /// Whether the solve finished, which proves the set maximum.
    pub(crate) is_maximum: bool,
    pub(crate) statistics: Statistics,
}

/// Finds an independent set of `graph` as [`solve`] does.
pub(crate) fn find(graph: &Graph, limits: Limits) -> Result<Found, ComponentTooLarge> {
    let mut budget = Budget {
        limits,
        start: Instant::now(),
        nodes: 0,
    };
    let reduction = kernel::reduce(graph);
    let components = components(graph, &reduction.remaining);
    if let Some(component) = components
        .iter()
        .find(|component| component.graph.node_count() > MAX_COMPONENT_NODES)
    {
        return Err(ComponentTooLarge {
            nodes: component.graph.node_count(),
        });
    }

    let mut set = reduction.independent;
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
            Outcome::Optimal(clique) => (clique, true),
            Outcome::Feasible { solution, .. } => (solution, false),
            Outcome::Infeasible | Outcome::Unknown { .. } => {
                unreachable!("the clique solver always keeps its greedy clique")
            }
        };
        is_maximum &= is_finished;
        set.extend(clique.assignment().iter().map(|node| component.originals[node.index()]));
    }
    set.sort_unstable();
    Ok(Found {
        set,
        is_maximum,
        statistics: budget.spent(),
    })
}

/// Returns the report of a solution of `nodes`, optimal if `is_optimal` and feasible with
/// no bound otherwise.
pub(crate) fn report(nodes: Vec<NodeId>, is_optimal: bool, statistics: Statistics) -> Report<i64, Vec<NodeId>> {
    let size = nodes.len() as i64;
    let solution = Solution::new(nodes, size).expect("a set size is finite");
    let outcome = if is_optimal {
        Outcome::Optimal(solution)
    } else {
        Outcome::Feasible {
            solution,
            lower_bound: None,
        }
    };
    Report { outcome, statistics }
}

/// The limits of a whole solve and what it has spent of them, which the component
/// searches share.
struct Budget {
    limits: Limits,
    start: Instant,
    /// The search nodes of the component searches so far.
    nodes: u64,
}

impl Budget {
    fn spent(&self) -> Statistics {
        Statistics {
            nodes: self.nodes,
            elapsed: self.start.elapsed(),
        }
    }

    fn is_exhausted(&self) -> bool {
        self.limits.is_reached_by(&self.spent())
    }

    /// Returns the limits left for the next step.
    fn remaining(&self) -> Limits {
        let spent = self.spent();
        Limits {
            time: self.limits.time.map(|time| time.saturating_sub(spent.elapsed)),
            nodes: self.limits.nodes.map(|nodes| nodes.saturating_sub(spent.nodes)),
        }
    }
}

/// A connected component of the subgraph that some nodes of a graph induce.
struct Component {
    /// The component, in which node `i` is `originals[i]`.
    graph: Graph,
    /// The component's nodes in the graph, in ascending order.
    originals: Vec<NodeId>,
}

/// Returns the connected components of the subgraph of `graph` induced by `nodes`, which
/// are in ascending order, ordered by their smallest node.
fn components(graph: &Graph, nodes: &[NodeId]) -> Vec<Component> {
    let kernel = induced_subgraph(graph, nodes);
    let Components { count, labels } = campion_graph::components(&kernel);
    let mut originals = vec![Vec::new(); count as usize];
    // Each kernel node's id in its component.
    let positions: Vec<NodeId> = nodes
        .iter()
        .zip(&labels)
        .map(|(&node, &label)| {
            let members = &mut originals[label as usize];
            members.push(node);
            NodeId::new(members.len() as u32 - 1)
        })
        .collect();
    let mut builders: Vec<GraphBuilder> = originals
        .iter()
        .map(|members| {
            let mut builder = GraphBuilder::new();
            builder
                .add_nodes(members.len() as u32)
                .expect("a component has no more nodes than its graph");
            builder
        })
        .collect();
    for &[first, second] in kernel.edges() {
        builders[labels[first.index()] as usize]
            .add_edge(positions[first.index()], positions[second.index()])
            .expect("a component has no more edges than its graph");
    }
    builders
        .into_iter()
        .zip(originals)
        .map(|(builder, originals)| Component {
            graph: builder.build(),
            originals,
        })
        .collect()
}

/// Returns the subgraph of `graph` induced by the distinct `nodes`, in which node `i` is
/// `nodes[i]`.
fn induced_subgraph(graph: &Graph, nodes: &[NodeId]) -> Graph {
    let mut positions = vec![None; graph.node_count() as usize];
    for (position, &node) in (0_u32..).zip(nodes) {
        positions[node.index()] = Some(position);
    }
    let (sources, targets): (Vec<u32>, Vec<u32>) = graph
        .edges()
        .iter()
        .filter_map(|&[first, second]| positions[first.index()].zip(positions[second.index()]))
        .unzip();
    let node_count = u32::try_from(nodes.len()).expect("distinct nodes number no more than the graph's");
    Graph::from_edges(node_count, &sources, &targets).expect("an induced subgraph has no more edges than its graph")
}

/// Returns the complement of `graph`, in which two different nodes are adjacent exactly
/// when they are not adjacent in `graph`.
fn complement(graph: &Graph) -> Graph {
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
