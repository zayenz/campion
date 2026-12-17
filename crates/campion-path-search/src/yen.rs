//! The k shortest simple paths between two nodes by Yen's algorithm, on a
//! [`Digraph`](campion_graph::Digraph) or a [`Graph`](campion_graph::Graph) with `i64`
//! weights that are not negative.
//!
//! [`shortest_simple_paths`] takes an [`Instance`] of
//! [`single_source`](crate::single_source), which holds the graph, the weights and the
//! source, a target and a count k, and returns up to k [`SimplePath`]s in the
//! [order](self#order) below:
//!
//! ```
//! use campion_graph::{Digraph, EdgeId, NodeId};
//! use campion_path_search::single_source::Instance;
//! use campion_path_search::yen::shortest_simple_paths;
//!
//! // Node 0 reaches node 2 directly, or through node 1.
//! let graph = Digraph::from_edges(3, &[0, 0, 1], &[2, 1, 2])?;
//! let instance = Instance::directed(&graph, &[5, 1, 1], NodeId::new(0))?;
//!
//! let paths = shortest_simple_paths(&instance, NodeId::new(2), 3)?;
//! let lengths: Vec<i64> = paths.iter().map(|path| path.length).collect();
//! assert_eq!(lengths, [2, 5]);
//! assert_eq!(paths[0].edges, [EdgeId::new(1), EdgeId::new(2)]);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! A path is a sequence of edges, so parallel edges give different paths. A simple path
//! visits no node twice, so it never takes a self-loop, nor an undirected edge there and
//! back. Fewer than k simple paths is a normal result, and gives them all. A target the
//! source cannot reach gives none, and a target that is the source gives the one path with
//! no edge. An infinite weight makes its edge absent, as everywhere in this crate.
//!
//! # Order
//!
//! The paths come by length, then by the fewest edges, then by their edge ids compared in
//! path order, as [`SimplePath`]'s [`Ord`] compares them. The result is the first k simple
//! paths from the source to the target in that order, so it is a function of the input,
//! and a repeated call returns the same paths. Permuting the edges leaves the lengths
//! unchanged, though it can change which of several paths of equal length and edge count
//! come first.
//!
//! The fewest edges come before the edge ids because, with edges of zero weight, the
//! first path by edge ids alone can be out of reach of a shortest path search: from each
//! node it would follow the lowest edge that keeps the path shortest, which can lead round
//! a cycle of zero weight. Among paths of one length, the one with fewest edges has no
//! such cycle.
//!
//! # The algorithm
//!
//! Yen's algorithm keeps the paths found so far and a set of candidates. The first path is
//! a shortest one. Once it takes a path, it searches from each node of it but the target,
//! the spur node. The path up to the spur node is the root. The search hides the root's
//! nodes but the spur node, so the path stays simple, and the edge after the root of each
//! path found so far that shares the root, so the candidate is new. Each spur search that
//! reaches the target gives a candidate: the root and then the shortest path from the spur
//! node. The next path is the least candidate in the [order](self#order).
//!
//! Every spur search finds the least path in that order. It runs Dijkstra's algorithm
//! back from the target over the shown nodes and edges, on labels of a length and then an
//! edge count, until the spur node settles. Then it walks forward from the spur node, each
//! time along the lowest edge whose label is tight. A tight edge brings the edge count
//! down by one, so the walk never returns to a node. The root and the spur path compare as
//! the spur path alone does among candidates with one root, so the argument of Yen for
//! lengths carries over to the whole order: for any path not yet taken, the set holds a
//! candidate no later than it.
//!
//! The nodes and edges are hidden with two [`Mask`]s, flipped back after each spur search,
//! so the graph is never copied. With n nodes and m edges, each path brings at most n spur
//! searches of O((n + m) log m) time. For each spur, comparing the root with up
//! to k earlier paths takes another O(kn) time. Over k paths these searches
//! and prefix comparisons take O(kn(n + m) log m + k²n²) time.
//!
//! The range rule of the [instance](crate::single_source#range) keeps every length of a
//! simple path below L, and every label of a search below L plus the largest weight, so no
//! sum overflows. The sum of k lengths can, and this module does not compute it.
//!
//! - J. Y. Yen, Finding the k shortest loopless paths in a network, Management Science
//!   17(11), 1971.

use std::cmp::Ordering;
use std::collections::BTreeSet;
use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_graph::{EdgeId, FourAryHeap, Mask, NodeId};

use crate::dijkstra::NegativeWeight;
use crate::single_source::{Instance, Network};

/// A simple path from the source to the target, with its length.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SimplePath {
    /// The sum of the weights of the edges.
    pub length: i64,
    /// The edges, from the source to the target.
    pub edges: Vec<EdgeId>,
}

impl Ord for SimplePath {
    /// Orders paths by length, then by the fewest edges, then by their edge ids compared
    /// in path order.
    fn cmp(&self, other: &Self) -> Ordering {
        self.length
            .cmp(&other.length)
            .then(self.edges.len().cmp(&other.edges.len()))
            .then_with(|| self.edges.cmp(&other.edges))
    }
}

impl PartialOrd for SimplePath {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Finds the first `count` simple paths from the instance's source to `target` in the
/// [order](self#order) of the module, or all of them if there are fewer. It checks first
/// that no weight is negative and then that `target` is a node.
pub fn shortest_simple_paths(
    instance: &Instance<'_, i64>,
    target: NodeId,
    count: usize,
) -> Result<Vec<SimplePath>, YenError> {
    confirm_query(instance, target)?;
    let mut search = SpurSearch::new(instance, target);
    let mut paths: Vec<SimplePath> = Vec::new();
    let mut candidates: BTreeSet<SimplePath> = search.shortest_path(instance.source()).into_iter().collect();
    while paths.len() < count {
        let Some(path) = candidates.pop_first() else {
            break;
        };
        paths.push(path);
        // No path follows the last one, so it needs no spur searches.
        if paths.len() < count {
            let newest = paths.last().expect("a path was just taken");
            candidates.extend(search.spur_paths(newest, &paths));
        }
    }
    Ok(paths)
}

/// Confirms that the instance and `target` make a query Yen's algorithm can answer, in the
/// order that [`shortest_simple_paths`] gives.
fn confirm_query(instance: &Instance<'_, i64>, target: NodeId) -> Result<(), YenError> {
    if let Some(edge) = instance.first_negative_edge() {
        return Err(NegativeWeight { edge }.into());
    }
    let nodes = instance.network().node_count();
    if target.index() >= nodes as usize {
        return Err(YenError::UnknownTarget { target, nodes });
    }
    Ok(())
}

/// The length and then the edge count of a shortest path from a node to the target, by
/// which the spur searches order nodes.
type Label = (i64, u32);

/// The spur searches of one query: the nodes and edges they may use, and the labels and
/// heap of the last one.
struct SpurSearch<'a> {
    network: Network<'a>,
    weights: &'a [i64],
    source: NodeId,
    target: NodeId,
    shown_nodes: Mask,
    shown_edges: Mask,
    /// Each node's tentative label, `None` if the last search has not reached it.
    labels: Vec<Option<Label>>,
    heap: FourAryHeap<(Label, NodeId)>,
}

impl<'a> SpurSearch<'a> {
    /// Prepares the spur searches of a query to `target`, with every node and edge shown.
    fn new(instance: &Instance<'a, i64>, target: NodeId) -> Self {
        let network = instance.network();
        let nodes = network.node_count();
        Self {
            network,
            weights: instance.weights(),
            source: instance.source(),
            target,
            shown_nodes: Mask::showing_all(nodes),
            shown_edges: Mask::showing_all(network.edges().len() as u32),
            labels: vec![None; nodes as usize],
            heap: FourAryHeap::new(),
        }
    }

    /// Returns a candidate for each node of `newest` but the target from which a spur
    /// search reaches the target: the root up to that node and then the spur path. The
    /// spur path avoids the root's nodes and the edge after the root of every path in
    /// `paths`, which holds `newest`.
    fn spur_paths(&mut self, newest: &SimplePath, paths: &[SimplePath]) -> Vec<SimplePath> {
        let mut candidates = Vec::new();
        let mut spur_node = self.source;
        let mut root_length = 0;
        for (spur_index, &next_edge) in newest.edges.iter().enumerate() {
            let root = &newest.edges[..spur_index];
            let banned_edges: Vec<EdgeId> = paths
                .iter()
                .filter(|path| path.edges.len() > spur_index && path.edges[..spur_index] == *root)
                .map(|path| path.edges[spur_index])
                .collect();
            for edge in &banned_edges {
                self.shown_edges.hide(edge.index());
            }
            if let Some(spur) = self.shortest_path(spur_node) {
                candidates.push(SimplePath {
                    length: root_length + spur.length,
                    edges: [root, &spur.edges].concat(),
                });
            }
            for edge in &banned_edges {
                self.shown_edges.show(edge.index());
            }
            // The spur node joins the root of the next spur search.
            self.shown_nodes.hide(spur_node.index());
            root_length += self.weights[next_edge.index()];
            spur_node = self
                .network
                .head_leaving(next_edge, spur_node)
                .expect("each edge of a path leaves the node that the one before it reached");
        }
        self.show_root_nodes(newest);
        candidates
    }

    /// Shows again the nodes of `path` but its last, which [`spur_paths`](Self::spur_paths)
    /// hid as it went.
    fn show_root_nodes(&mut self, path: &SimplePath) {
        let mut node = self.source;
        for &edge in &path.edges {
            self.shown_nodes.show(node.index());
            node = self
                .network
                .head_leaving(edge, node)
                .expect("each edge of a path leaves the node that the one before it reached");
        }
    }

    /// Returns the least path from `start` to the target over the shown nodes and edges in
    /// the [order](self#order) of the module, or `None` if there is none.
    fn shortest_path(&mut self, start: NodeId) -> Option<SimplePath> {
        let (length, _) = self.label_back_to(start)?;
        let mut edges = Vec::new();
        let mut node = start;
        while node != self.target {
            let (edge, head) = self
                .tight_edges(node)
                .min_by_key(|&(edge, _)| edge)
                .expect("a node with a final label has a tight edge towards the target");
            edges.push(edge);
            node = head;
        }
        Some(SimplePath { length, edges })
    }

    /// Runs Dijkstra's algorithm back from the target over the shown nodes and edges until
    /// `start` settles, and returns its label, or `None` if it cannot reach the target.
    /// Only the settled labels are final, and those of the nodes a tight edge leads to
    /// from a settled node are among them.
    fn label_back_to(&mut self, start: NodeId) -> Option<Label> {
        self.labels.fill(None);
        self.heap.clear();
        self.labels[self.target.index()] = Some((0, 0));
        self.heap.push(((0, 0), self.target));
        while let Some((label, node)) = self.heap.pop() {
            if self.labels[node.index()] != Some(label) {
                continue;
            }
            if node == start {
                return Some(label);
            }
            let (length, edge_count) = label;
            for &arc in self.network.reverse_search_arcs(node) {
                let edge = arc.edge().index();
                let weight = self.weights[edge];
                let tail = self.network.head(arc);
                if weight == i64::MAX || !self.shown_edges.shows(edge) || !self.shown_nodes.shows(tail.index()) {
                    continue;
                }
                let candidate = (length + weight, edge_count + 1);
                if self.labels[tail.index()].is_none_or(|current| candidate < current) {
                    self.labels[tail.index()] = Some(candidate);
                    self.heap.push((candidate, tail));
                }
            }
        }
        None
    }

    /// Returns the shown edges out of `node`, with the node each leads to, along which its
    /// label is tight: the label of that node plus the edge's weight and one edge.
    fn tight_edges(&self, node: NodeId) -> impl Iterator<Item = (EdgeId, NodeId)> + '_ {
        let label = self.labels[node.index()];
        self.network.search_arcs(node).iter().filter_map(move |&arc| {
            let edge = arc.edge();
            let weight = self.weights[edge.index()];
            let head = self.network.head(arc);
            let shown =
                weight != i64::MAX && self.shown_edges.shows(edge.index()) && self.shown_nodes.shows(head.index());
            let (length, edge_count) = self.labels[head.index()]?;
            (shown && label == Some((length + weight, edge_count + 1))).then_some((edge, head))
        })
    }
}

/// The reason a query for simple paths was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum YenError {
    /// A weight is below zero.
    NegativeWeight(NegativeWeight),
    /// The graph has no node `target`, only `nodes` nodes.
    UnknownTarget { target: NodeId, nodes: u32 },
}

impl From<NegativeWeight> for YenError {
    fn from(error: NegativeWeight) -> Self {
        Self::NegativeWeight(error)
    }
}

impl Display for YenError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::NegativeWeight(error) => error.fmt(formatter),
            Self::UnknownTarget { target, nodes } => {
                write!(
                    formatter,
                    "the graph has {nodes} nodes and no target {}",
                    target.index()
                )
            }
        }
    }
}

impl Error for YenError {}
