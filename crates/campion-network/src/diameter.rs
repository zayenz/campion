//! The exact diameter of a graph, the largest distance between two nodes, by iFUB from a
//! 4-Sweep start on a [`Graph`](campion_graph::Graph), and by a search from every node
//! on a [`Digraph`](campion_graph::Digraph).
//!
//! [`solve`] takes a [`distance::Instance`](crate::distance::Instance), with or without
//! weights, and returns the diameter with a witness pair and a certificate that
//! [`Instance::check_diameter`] confirms without trusting the search:
//!
//! ```
//! use campion_graph::{Graph, NodeId};
//! use campion_network::diameter;
//! use campion_network::distance::Instance;
//!
//! // A path of four nodes with a triangle hanging off node 2.
//! let graph = Graph::from_edges(5, &[0, 1, 2, 2, 3], &[1, 2, 3, 4, 4])?;
//! let instance = Instance::undirected(&graph);
//!
//! let found = diameter::solve(&instance)?;
//! assert_eq!(found.length, 3);
//! assert_eq!(found.witness, [NodeId::new(0), NodeId::new(3)]);
//! assert_eq!(instance.check_diameter(&found), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! Distances are those of [the distance module](crate::distance#multigraphs): self-loops
//! never help, and parallel edges count once without weights and by the lightest with
//! weights.
//!
//! - An empty graph has no diameter, which [`DiameterError::Empty`] reports.
//! - A graph must be connected, or [`DiameterError::Disconnected`], and a digraph
//!   strongly connected, or [`DiameterError::NotStronglyConnected`], because some
//!   distance is infinite otherwise.
//! - A single node has diameter 0, with itself twice as the witness.
//!
//! [`DiameterWorkspace`] repeats a solve without allocating. The solve runs to
//! completion, so it takes no limits.
//!
//! # The algorithms
//!
//! On a [`Graph`](campion_graph::Graph), iFUB (iterative fringe upper bound), as
//! Crescenzi, Grossi, Habib, Lanzi and Marino describe it (On computing the diameter of
//! real-world undirected graphs, Theoretical Computer Science 514, 2013,
//! <https://doi.org/10.1016/j.tcs.2012.09.018>). Every search is a breadth-first search,
//! or Dijkstra's algorithm with weights.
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
//!    farther away has its eccentricity in the log. The triangle inequality behind this
//!    holds with weights too.
//!
//! A tie between farthest nodes goes to the lowest id, and the witness changes only when
//! a search finds a strictly larger eccentricity, so the result is a function of the
//! input. The worst case is a search from every node, O(nm) time without weights, but
//! on real-world graphs iFUB usually needs a few searches.
//!
//! On a [`Digraph`](campion_graph::Digraph) the triangle inequality bounds distances
//! from u but not to it, so the solve searches from every node in ascending id order and
//! keeps the largest eccentricity, in O(nm) time without weights.
//!
//! # Certificates
//!
//! The [`Certificate`] says why no two nodes are farther apart than the witness pair:
//!
//! - [`Certificate::Fringe`] on a graph: a [`BoundLog`] with the centre, the threshold,
//!   and the eccentricity of every node farther from the centre than the threshold.
//! - [`Certificate::Exhaustive`] on a digraph: every node was searched.
//!
//! [`Instance::check_diameter`] confirms the witness pair's distance by one search, and
//! replays the certificate: for a [`BoundLog`] one search from the centre and one from
//! each logged node, and for [`Certificate::Exhaustive`] one search from every node. It
//! shares only the searches with [`solve`].

use std::cmp::Reverse;
use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_graph::NodeId;

use crate::distance::{Instance, Reach, SearchWorkspace, Topology, start_node};

mod check;

pub use check::DiameterViolation;

/// Finds the diameter of `instance`, with a witness pair and a certificate, or returns
/// why it has none.
pub fn solve(instance: &Instance<'_>) -> Result<Diameter, DiameterError> {
    let mut workspace = DiameterWorkspace::new();
    workspace.solve(instance)?;
    Ok(workspace.diameter)
}

/// The diameter of a graph and why it holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diameter {
    /// The largest distance from one node to another.
    pub length: u64,
    /// Two nodes whose distance, from the first to the second, is `length`.
    pub witness: [NodeId; 2],
    /// Why no two nodes are farther apart.
    pub certificate: Certificate,
}

/// Why no two nodes are farther apart than a [`Diameter`]'s witness pair.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Certificate {
    /// iFUB's bound log, on a [`Graph`](campion_graph::Graph).
    Fringe(BoundLog),
    /// Every node was searched, on a [`Digraph`](campion_graph::Digraph).
    Exhaustive,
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

impl BoundLog {
    /// Returns how many searches iFUB ran to reach this log: four for 4-Sweep, one from
    /// the centre and one from each logged node.
    pub fn searches(&self) -> u64 {
        5 + self.eccentricities.len() as u64
    }
}

/// A node's eccentricity: its largest distance to another node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NodeEccentricity {
    pub node: NodeId,
    pub eccentricity: u64,
}

/// The buffers of [`solve`] and its last result, reused between calls.
///
/// Once it has solved an instance, a solve of an instance of the same kind, graph or
/// digraph, unweighted or weighted, with no more nodes and no more edges, allocates
/// nothing. A result replaces the one before it.
#[derive(Debug, Clone)]
pub struct DiameterWorkspace {
    search: SearchWorkspace,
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
            search: SearchWorkspace::new(),
            levels: Vec::new(),
            diameter: Diameter {
                length: 0,
                witness: [NodeId::new(0); 2],
                certificate: Certificate::Exhaustive,
            },
        }
    }
}

impl DiameterWorkspace {
    /// Creates a workspace with no buffers yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Solves `instance`, as [`solve`] does, and returns the result, which replaces the
    /// previous one.
    pub fn solve(&mut self, instance: &Instance<'_>) -> Result<&Diameter, DiameterError> {
        match instance.topology() {
            Topology::Undirected { simple, .. } => {
                let start = start_node(simple).ok_or(DiameterError::Empty)?;
                self.fringe_upper_bound(instance, start)?;
            }
            Topology::Directed { .. } => self.search_every_node(instance)?,
        }
        Ok(&self.diameter)
    }

    /// Runs iFUB from a 4-Sweep centre, starting at `start`, on a graph.
    fn fringe_upper_bound(&mut self, instance: &Instance<'_>, start: NodeId) -> Result<(), DiameterError> {
        let mut bound = LowerBound::at(start);
        let centre = self.four_sweep(instance, start, &mut bound)?;
        self.sweep(instance, centre, &mut bound);
        self.rank_levels(instance.node_count());

        let mut eccentricities = self.reclaim_log(instance.node_count());
        let threshold = self.scan_levels(instance, &mut bound, &mut eccentricities);
        self.diameter = Diameter {
            length: bound.length,
            witness: bound.witness,
            certificate: Certificate::Fringe(BoundLog {
                centre,
                threshold,
                eccentricities,
            }),
        };
        Ok(())
    }

    /// Runs 4-Sweep from `start`, raising `bound` with each eccentricity, and returns the
    /// centre, or [`DiameterError::Disconnected`] if `start` does not reach every node.
    fn four_sweep(
        &mut self,
        instance: &Instance<'_>,
        start: NodeId,
        bound: &mut LowerBound,
    ) -> Result<NodeId, DiameterError> {
        let reach = self.sweep(instance, start, bound);
        if reach.reached < instance.node_count() {
            return Err(DiameterError::Disconnected);
        }
        let second_start = self.sweep_to_middle(instance, reach.farthest, bound);
        let reach = self.sweep(instance, second_start, bound);
        Ok(self.sweep_to_middle(instance, reach.farthest, bound))
    }

    /// Orders the `nodes` by their distance from the last source, the centre, farthest
    /// first, then by id.
    fn rank_levels(&mut self, nodes: u32) {
        self.levels.clear();
        self.levels.extend((0..nodes).map(|node| {
            let node = NodeId::new(node);
            let distance = self.search.distance(node).expect("the graph is connected");
            LevelNode { distance, node }
        }));
        // Each node appears once, so no two keys are equal and the order is total.
        self.levels
            .sort_unstable_by_key(|level| (Reverse(level.distance), level.node));
    }

    /// Returns the last bound log's buffer, emptied, with room for a log of all `nodes`,
    /// so that a warm solve fills it without allocating.
    fn reclaim_log(&mut self, nodes: u32) -> Vec<NodeEccentricity> {
        let mut log = match std::mem::replace(&mut self.diameter.certificate, Certificate::Exhaustive) {
            Certificate::Fringe(log) => log.eccentricities,
            Certificate::Exhaustive => Vec::new(),
        };
        log.clear();
        log.reserve(nodes as usize);
        log
    }

    /// Scans the ranked levels from the farthest, searching from each node of a level
    /// until `bound` is at least twice the level, and returns that level, the threshold.
    /// It logs each eccentricity in `eccentricities`.
    fn scan_levels(
        &mut self,
        instance: &Instance<'_>,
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
                let reach = self.sweep(instance, node, bound);
                eccentricities.push(NodeEccentricity {
                    node,
                    eccentricity: reach.eccentricity,
                });
                position += 1;
            }
        }
    }

    /// Searches from `source` and raises `bound` with its eccentricity.
    fn sweep(&mut self, instance: &Instance<'_>, source: NodeId, bound: &mut LowerBound) -> Reach {
        let reach = self.search.search(instance, source);
        bound.raise(source, reach);
        reach
    }

    /// Searches from `source`, raises `bound` with its eccentricity, and returns the
    /// middle of the path from `source` to the node farthest from it.
    fn sweep_to_middle(&mut self, instance: &Instance<'_>, source: NodeId, bound: &mut LowerBound) -> NodeId {
        let reach = self.sweep(instance, source, bound);
        self.middle_of_path_to(reach.farthest)
    }

    /// Returns the node on the last search's shortest path to `end` whose distance from
    /// the source is the largest not above half that of `end`.
    fn middle_of_path_to(&self, end: NodeId) -> NodeId {
        let half = self.search.distance(end).expect("the graph is connected") / 2;
        let mut node = end;
        while self.search.distance(node).expect("a path node is reached") > half {
            node = self
                .search
                .predecessor(node)
                .expect("a node beyond the source has a predecessor");
        }
        node
    }

    /// Searches from every node of a digraph and keeps the largest eccentricity.
    fn search_every_node(&mut self, instance: &Instance<'_>) -> Result<(), DiameterError> {
        let nodes = instance.node_count();
        if nodes == 0 {
            return Err(DiameterError::Empty);
        }
        let mut bound = LowerBound::at(NodeId::new(0));
        for source in (0..nodes).map(NodeId::new) {
            let reach = self.search.search(instance, source);
            if reach.reached < nodes {
                return Err(DiameterError::NotStronglyConnected);
            }
            bound.raise(source, reach);
        }
        self.diameter = Diameter {
            length: bound.length,
            witness: bound.witness,
            certificate: Certificate::Exhaustive,
        };
        Ok(())
    }
}

/// The reason a graph has no diameter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiameterError {
    /// The graph has no node.
    Empty,
    /// Some node of a [`Graph`](campion_graph::Graph) cannot reach another.
    Disconnected,
    /// Some node of a [`Digraph`](campion_graph::Digraph) cannot reach another.
    NotStronglyConnected,
}

impl Display for DiameterError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(formatter, "the graph has no node, so it has no diameter"),
            Self::Disconnected => write!(formatter, "the graph is not connected, so its diameter is infinite"),
            Self::NotStronglyConnected => write!(
                formatter,
                "the digraph is not strongly connected, so its diameter is infinite"
            ),
        }
    }
}

impl Error for DiameterError {}
