//! Dijkstra's algorithm stopped at the target, the baseline that the benches time the
//! point-to-point searches against.

use campion_graph::{Digraph, FourAryHeap, NodeId};

/// Dijkstra's algorithm from a source that stops when it settles the target, reusing its
/// buffers as the library's `DijkstraWorkspace` does. The library has no such search,
/// so the baseline lives here.
pub struct DijkstraToTarget<'a> {
    graph: &'a Digraph,
    weights: &'a [i64],
    distances: Vec<i64>,
    touched: Vec<NodeId>,
    heap: FourAryHeap<(i64, NodeId)>,
}

impl<'a> DijkstraToTarget<'a> {
    pub fn new(graph: &'a Digraph, weights: &'a [i64]) -> Self {
        Self {
            graph,
            weights,
            distances: vec![i64::MAX; graph.node_count() as usize],
            touched: Vec::new(),
            heap: FourAryHeap::new(),
        }
    }

    /// Returns the distance from `source` to `target`, or `None` if `target` is unreachable.
    pub fn distance(&mut self, source: NodeId, target: NodeId) -> Option<i64> {
        self.search(source, |node| node == target).map(|(distance, _)| distance)
    }

    /// Returns the first `count` nodes the search from `source` settles, in the order it
    /// settles them, starting with `source`. There are fewer if fewer are reachable.
    #[allow(dead_code, reason = "only the road network bench picks local targets")]
    pub fn settled(&mut self, source: NodeId, count: usize) -> Vec<NodeId> {
        let mut settled = Vec::with_capacity(count);
        self.search(source, |node| {
            settled.push(node);
            settled.len() == count
        });
        settled
    }

    /// Runs the search from `source` and settles nodes until `stop` returns true for one,
    /// whose distance and id it then returns. Returns `None` if no settled node stops it.
    fn search(&mut self, source: NodeId, mut stop: impl FnMut(NodeId) -> bool) -> Option<(i64, NodeId)> {
        for node in self.touched.drain(..) {
            self.distances[node.index()] = i64::MAX;
        }
        self.heap.clear();
        self.distances[source.index()] = 0;
        self.touched.push(source);
        self.heap.push((0, source));
        while let Some((distance, node)) = self.heap.pop() {
            if distance > self.distances[node.index()] {
                continue;
            }
            if stop(node) {
                return Some((distance, node));
            }
            for &arc in self.graph.out_arcs(node) {
                let head = self.graph.head(arc);
                let candidate = distance + self.weights[arc.edge().index()];
                if candidate < self.distances[head.index()] {
                    if self.distances[head.index()] == i64::MAX {
                        self.touched.push(head);
                    }
                    self.distances[head.index()] = candidate;
                    self.heap.push((candidate, head));
                }
            }
        }
        None
    }
}
