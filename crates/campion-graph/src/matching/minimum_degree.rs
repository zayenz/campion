use super::is_matchable;
use crate::{ArcId, Graph, NodeId, View};

/// Ends a list. A graph has at most `u32::MAX` nodes, so no node has this id.
const NONE: NodeId = NodeId::new(u32::MAX);

/// The free nodes that still have a free neighbour, in one doubly linked list per
/// degree. This is the two-sided minimum-degree start of Duff, Kaya and Uçar
/// (section 4.3, Algorithm 3), which needs no sides. It takes O(n + m) time.
#[derive(Debug, Clone, Default)]
pub(super) struct DegreeBuckets {
    /// Per node, its visible arcs to free nodes other than itself, parallel arcs
    /// included.
    degrees: Vec<u32>,
    /// Per degree, the first node of its list. Nodes of degree zero are in none.
    heads: Vec<NodeId>,
    next: Vec<NodeId>,
    previous: Vec<NodeId>,
    /// No list below this degree holds a node.
    lowest: usize,
}

impl DegreeBuckets {
    /// Sizes the buffers for `graph`, so that a solve with no start of this kind warms
    /// up a workspace for a later one with it.
    pub(super) fn reserve(&mut self, graph: &Graph) {
        let nodes = graph.node_count() as usize;
        self.degrees.clear();
        self.degrees.reserve(nodes);
        self.next.clear();
        self.next.reserve(nodes);
        self.previous.clear();
        self.previous.reserve(nodes);
        self.heads.clear();
        self.heads.reserve(graph.edge_count() as usize + 1);
    }

    /// Matches a node of least degree to its free neighbour of least degree, until
    /// no two free nodes are adjacent in `view`. Every entry of `mates` starts as
    /// `None`.
    pub(super) fn match_greedily(&mut self, graph: &Graph, view: View<'_>, mates: &mut [Option<ArcId>]) {
        self.reset(graph, view);
        while let Some(node) = self.lowest_node() {
            let arc = self.arc_to_lowest_neighbour(graph, view, node, mates);
            let neighbour = graph.head(arc);
            mates[node.index()] = Some(arc);
            mates[neighbour.index()] = Some(arc.rev());
            self.remove(node);
            self.remove(neighbour);
            self.lower_free_neighbours(graph, view, node, mates);
            self.lower_free_neighbours(graph, view, neighbour, mates);
        }
    }

    fn reset(&mut self, graph: &Graph, view: View<'_>) {
        let nodes = graph.node_count() as usize;
        self.lowest = 0;
        self.degrees.clear();
        self.next.clear();
        self.next.resize(nodes, NONE);
        self.previous.clear();
        self.previous.resize(nodes, NONE);
        // No degree exceeds the edge count. Sizing by that bound rather than by this
        // graph's highest degree keeps a warm workspace from growing on a smaller
        // graph with one busier node.
        self.heads.clear();
        self.heads.resize(graph.edge_count() as usize + 1, NONE);
        for node in (0..graph.node_count()).map(NodeId::new) {
            let matchable = graph
                .arcs(node)
                .iter()
                .filter(|&&arc| is_matchable(graph, view, node, arc));
            self.degrees.push(matchable.count() as u32);
            self.insert(node);
        }
    }

    /// Returns a node of least degree, and moves `lowest` to its list.
    fn lowest_node(&mut self) -> Option<NodeId> {
        let offset = self.heads[self.lowest..].iter().position(|&head| head != NONE)?;
        self.lowest += offset;
        Some(self.heads[self.lowest])
    }

    /// Returns the arc from `node` to its free neighbour of least degree. The first
    /// of equal degrees wins, so ties go by head, then arc id. `node` is in a list,
    /// so it has a free neighbour.
    fn arc_to_lowest_neighbour(&self, graph: &Graph, view: View<'_>, node: NodeId, mates: &[Option<ArcId>]) -> ArcId {
        graph
            .arcs(node)
            .iter()
            .copied()
            .filter(|&arc| is_matchable(graph, view, node, arc) && mates[graph.head(arc).index()].is_none())
            .min_by_key(|&arc| self.degrees[graph.head(arc).index()])
            .expect("a node in a list has a free neighbour")
    }

    /// Accounts for `matched` leaving the free nodes.
    fn lower_free_neighbours(&mut self, graph: &Graph, view: View<'_>, matched: NodeId, mates: &[Option<ArcId>]) {
        for &arc in graph.arcs(matched) {
            let head = graph.head(arc);
            if is_matchable(graph, view, matched, arc) && mates[head.index()].is_none() {
                self.remove(head);
                self.degrees[head.index()] -= 1;
                self.insert(head);
                self.lowest = self.lowest.min(self.degrees[head.index()] as usize);
            }
        }
    }

    /// Puts `node` at the front of the list of its degree, if it has any free
    /// neighbour left.
    fn insert(&mut self, node: NodeId) {
        let degree = self.degrees[node.index()] as usize;
        if degree == 0 {
            return;
        }
        let first = self.heads[degree];
        self.next[node.index()] = first;
        self.previous[node.index()] = NONE;
        if first != NONE {
            self.previous[first.index()] = node;
        }
        self.heads[degree] = node;
    }

    fn remove(&mut self, node: NodeId) {
        let (previous, next) = (self.previous[node.index()], self.next[node.index()]);
        if previous == NONE {
            self.heads[self.degrees[node.index()] as usize] = next;
        } else {
            self.next[previous.index()] = next;
        }
        if next != NONE {
            self.previous[next.index()] = previous;
        }
    }
}
