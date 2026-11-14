//! The exact diameter of a graph, the largest distance between two nodes, by iFUB from a
//! 4-Sweep start.
//!
//! [`solve`] takes a [`SimpleGraph`] and returns the diameter with a witness pair and a
//! certificate that [`check`] confirms without trusting the search:
//!
//! ```
//! use campion_graph::{Graph, NodeId, SimpleGraph};
//! use campion_network::diameter::{self, check};
//!
//! // A path of four nodes with a triangle hanging off node 2.
//! let graph = Graph::from_edges(5, &[0, 1, 2, 2, 3], &[1, 2, 3, 4, 4])?;
//! let simple = SimpleGraph::new(&graph);
//!
//! let found = diameter::solve(&simple)?;
//! assert_eq!(found.length, 3);
//! assert_eq!(found.witness, [NodeId::new(0), NodeId::new(3)]);
//! assert_eq!(check(&simple, &found), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! A distance is the number of edges on a shortest path. The search runs over the
//! simple graph that [`SimpleGraph::new`] builds from a [`Graph`](campion_graph::Graph),
//! as in NetworkX, so a self-loop is ignored and parallel edges count once.
//!
//! - An empty graph has no diameter, which [`DiameterError::Empty`] reports.
//! - A graph must be connected, or [`DiameterError::Disconnected`], because some
//!   distance is infinite otherwise.
//! - A single node has diameter 0, with itself twice as the witness.
//!
//! [`DiameterWorkspace`] repeats a solve without allocating. The solve runs to
//! completion, so it takes no limits.
//!
//! # The algorithm
//!
//! iFUB (iterative fringe upper bound), as Crescenzi, Grossi, Habib, Lanzi and Marino
//! describe it (On computing the diameter of real-world undirected graphs, Theoretical
//! Computer Science 514, 2013, <https://doi.org/10.1016/j.tcs.2012.09.018>). Every search
//! is a breadth-first search by [`BfsWorkspace`], which takes each node's neighbours in
//! ascending order.
//!
//! 1. 4-Sweep picks a centre. It searches from r1, the node of most distinct
//!    neighbours, and of those the lowest id. From a1, the node farthest from r1, it
//!    searches to b1, the node farthest from a1, and r2 is the middle of that path. From
//!    a2, the node farthest from r2, it searches to b2, the node farthest from a2, and the
//!    centre u is the middle of that path. The middle of a path from a to b is the node
//!    on it whose distance from a is the largest not above half the distance from a to b.
//!    Each eccentricity found on the way raises the lower bound.
//! 2. iFUB searches from u and takes the distinct distances from u, the levels, from the
//!    largest down. While the lower bound is below twice the level, it searches from
//!    every node of that level, in ascending id order, logs its eccentricity and raises
//!    the lower bound. When the lower bound is at least twice the level, that level is
//!    the threshold and the bound is the diameter: two nodes no farther than the
//!    threshold from u are at most twice the threshold apart, through u, and every node
//!    farther away has its eccentricity in the log.
//!
//! A tie between farthest nodes goes to the lowest id, and the witness changes only when
//! a search finds a strictly larger eccentricity, so the result is a function of the
//! input. The worst case is a search from every node, O(nm) time, but on real-world
//! graphs iFUB usually needs a few searches.
//!
//! # Certificates
//!
//! The certificate, a [`BoundLog`], says why no two nodes are farther apart than the
//! witness pair: it holds the centre, the threshold, and the eccentricity of every node
//! farther from the centre than the threshold. [`check`] confirms the witness pair's
//! distance by one search, and replays the log by one search from the centre and one
//! from each logged node. It shares only the searches with [`solve`].

use std::cmp::Reverse;
use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_graph::{BfsWorkspace, NodeId, SimpleGraph};

mod check;

pub use check::{DiameterViolation, check};

/// Finds the diameter of `graph`, with a witness pair and a certificate, or returns why
/// it has none.
pub fn solve(graph: &SimpleGraph) -> Result<Diameter, DiameterError> {
    let mut workspace = DiameterWorkspace::new();
    workspace.solve(graph)?;
    Ok(workspace.diameter)
}

/// The diameter of a graph and why it holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diameter {
    /// The largest distance between two nodes.
    pub length: u64,
    /// Two nodes whose distance is `length`.
    pub witness: [NodeId; 2],
    /// Why no two nodes are farther apart.
    pub certificate: BoundLog,
}

/// The bounds that end iFUB: a centre, and a threshold such that every node farther from
/// the centre than the threshold has a logged eccentricity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoundLog {
    /// The node that iFUB searched its levels from.
    pub centre: NodeId,
    /// The level at which iFUB stopped, at most half the diameter. Two nodes no farther
    /// than this from the centre are at most twice this apart.
    pub threshold: u64,
    /// The eccentricity of every node farther than `threshold` from the centre, in the
    /// order iFUB searched them: by distance from the centre, largest first, then by id.
    pub eccentricities: Vec<NodeEccentricity>,
}

/// A node's eccentricity: its largest distance to another node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NodeEccentricity {
    pub node: NodeId,
    pub eccentricity: u64,
}

/// The buffers of [`solve`] and its last result, reused between calls.
///
/// Once it has solved a graph, a solve of a graph with no more nodes allocates nothing.
/// A result replaces the one before it.
#[derive(Debug, Clone)]
pub struct DiameterWorkspace {
    search: BfsWorkspace,
    /// Every node with its distance from the centre, farthest first, then by id.
    levels: Vec<LevelNode>,
    diameter: Diameter,
}

/// A node and its distance from the centre, ordered as iFUB scans them.
#[derive(Debug, Clone, Copy)]
struct LevelNode {
    distance: u64,
    node: NodeId,
}

/// The largest eccentricity found so far, and the pair that has it.
#[derive(Debug, Clone, Copy)]
struct LowerBound {
    length: u64,
    witness: [NodeId; 2],
}

impl LowerBound {
    /// Starts at zero, with `node` twice as the witness.
    fn at(node: NodeId) -> Self {
        Self {
            length: 0,
            witness: [node, node],
        }
    }

    /// Takes the eccentricity of `source` if it is strictly larger.
    fn raise(&mut self, source: NodeId, reach: Reach) {
        if reach.eccentricity > self.length {
            self.length = reach.eccentricity;
            self.witness = [source, reach.farthest];
        }
    }
}

impl Default for DiameterWorkspace {
    fn default() -> Self {
        Self {
            search: BfsWorkspace::new(),
            levels: Vec::new(),
            diameter: Diameter {
                length: 0,
                witness: [NodeId::new(0); 2],
                certificate: BoundLog {
                    centre: NodeId::new(0),
                    threshold: 0,
                    eccentricities: Vec::new(),
                },
            },
        }
    }
}

impl DiameterWorkspace {
    /// Creates a workspace with no buffers yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Solves `graph`, as [`solve`] does, and returns the result, which replaces the
    /// previous one.
    pub fn solve(&mut self, graph: &SimpleGraph) -> Result<&Diameter, DiameterError> {
        let start = start_node(graph).ok_or(DiameterError::Empty)?;
        let mut bound = LowerBound::at(start);
        let centre = self.four_sweep(graph, start, &mut bound)?;
        self.sweep(graph, centre, &mut bound);
        self.rank_levels(graph.node_count());

        // Refill the last log's buffer, which has room for a log of every node, so that
        // a warm solve allocates nothing.
        let mut eccentricities = std::mem::take(&mut self.diameter.certificate.eccentricities);
        eccentricities.clear();
        eccentricities.reserve(graph.node_count() as usize);
        let threshold = self.scan_levels(graph, &mut bound, &mut eccentricities);
        self.diameter = Diameter {
            length: bound.length,
            witness: bound.witness,
            certificate: BoundLog {
                centre,
                threshold,
                eccentricities,
            },
        };
        Ok(&self.diameter)
    }

    /// Runs 4-Sweep from `start`, raising `bound` with each eccentricity, and returns the
    /// centre, or [`DiameterError::Disconnected`] if `start` does not reach every node.
    fn four_sweep(
        &mut self,
        graph: &SimpleGraph,
        start: NodeId,
        bound: &mut LowerBound,
    ) -> Result<NodeId, DiameterError> {
        let reach = self.sweep(graph, start, bound);
        if reach.reached < graph.node_count() {
            return Err(DiameterError::Disconnected);
        }
        let second_start = self.sweep_to_middle(graph, reach.farthest, bound);
        let reach = self.sweep(graph, second_start, bound);
        Ok(self.sweep_to_middle(graph, reach.farthest, bound))
    }

    /// Orders the `nodes` by their distance from the last source, the centre, farthest
    /// first, then by id.
    fn rank_levels(&mut self, nodes: u32) {
        self.levels.clear();
        self.levels.extend((0..nodes).map(|node| {
            let node = NodeId::new(node);
            let distance = self.search.level(node).expect("the graph is connected");
            LevelNode {
                distance: u64::from(distance),
                node,
            }
        }));
        // Each node appears once, so no two keys are equal and the order is total.
        self.levels
            .sort_unstable_by_key(|level| (Reverse(level.distance), level.node));
    }

    /// Scans the ranked levels from the farthest, searching from each node of a level
    /// until `bound` is at least twice the level, and returns that level, the threshold.
    /// It logs each eccentricity in `eccentricities`.
    fn scan_levels(
        &mut self,
        graph: &SimpleGraph,
        bound: &mut LowerBound,
        eccentricities: &mut Vec<NodeEccentricity>,
    ) -> u64 {
        let mut position = 0;
        // Level 0 holds the centre alone and always stops the scan.
        loop {
            let level = self.levels[position].distance;
            if bound.length >= level.saturating_mul(2) {
                return level;
            }
            while self.levels.get(position).is_some_and(|next| next.distance == level) {
                let node = self.levels[position].node;
                let reach = self.sweep(graph, node, bound);
                eccentricities.push(NodeEccentricity {
                    node,
                    eccentricity: reach.eccentricity,
                });
                position += 1;
            }
        }
    }

    /// Searches from `source` and raises `bound` with its eccentricity.
    fn sweep(&mut self, graph: &SimpleGraph, source: NodeId, bound: &mut LowerBound) -> Reach {
        let reach = search(&mut self.search, graph, source);
        bound.raise(source, reach);
        reach
    }

    /// Searches from `source`, raises `bound` with its eccentricity, and returns the
    /// middle of the path from `source` to the node farthest from it.
    fn sweep_to_middle(&mut self, graph: &SimpleGraph, source: NodeId, bound: &mut LowerBound) -> NodeId {
        let reach = self.sweep(graph, source, bound);
        self.middle_of_path_to(reach.farthest)
    }

    /// Returns the node on the last search's shortest path to `end` whose distance from
    /// the source is the largest not above half that of `end`.
    fn middle_of_path_to(&self, end: NodeId) -> NodeId {
        let half = self.search.level(end).expect("the graph is connected") / 2;
        let mut node = end;
        while self.search.level(node).expect("a path node is reached") > half {
            node = self.search.parent(node).expect("a node beyond the source has a parent");
        }
        node
    }
}

/// Returns the node that the search starts from: the one with the most distinct
/// neighbours, and of those the lowest id, or `None` if there is no node.
fn start_node(graph: &SimpleGraph) -> Option<NodeId> {
    (0..graph.node_count())
        .map(NodeId::new)
        .max_by_key(|&node| (graph.degree(node), Reverse(node)))
}

/// What a search from one source found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Reach {
    /// The node the source reaches farthest away, and of those the lowest id.
    farthest: NodeId,
    /// The distance to [`farthest`](Self::farthest), the largest finite distance from
    /// the source.
    eccentricity: u64,
    /// How many nodes the source reaches, itself included.
    reached: u32,
}

/// Searches `graph` from `source` with `workspace`, and returns what it reached.
fn search(workspace: &mut BfsWorkspace, graph: &SimpleGraph, source: NodeId) -> Reach {
    workspace.search(graph, source);
    // The search discovers nodes by level, so the farthest ones end its order.
    let order = workspace.order();
    let level = |node: NodeId| workspace.level(node).expect("an ordered node is reached");
    let eccentricity = level(*order.last().expect("a search reaches its source"));
    let farthest = (order.iter().rev().copied())
        .take_while(|&node| level(node) == eccentricity)
        .min()
        .expect("the last node is farthest");
    Reach {
        farthest,
        eccentricity: u64::from(eccentricity),
        reached: order.len() as u32,
    }
}

/// The reason a graph has no diameter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiameterError {
    /// The graph has no node.
    Empty,
    /// Some node cannot reach another.
    Disconnected,
}

impl Display for DiameterError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(formatter, "the graph has no node, so it has no diameter"),
            Self::Disconnected => write!(formatter, "the graph is not connected, so its diameter is infinite"),
        }
    }
}

impl Error for DiameterError {}
