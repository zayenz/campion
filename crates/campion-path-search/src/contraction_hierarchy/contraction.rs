//! The build of a [`ContractionHierarchy`]: the overlay, the order of contraction, the
//! witness search and the conversion to search lists.

use campion_graph::{Digraph, FourAryHeap, NodeId};

use super::{ContractionHierarchy, HierarchyArc, HierarchyError, Origin, SearchArc, SearchGraph};

/// The most nodes a witness search settles before it gives up, which adds the shortcut.
/// It is the default of `fast_paths` for contraction.
const WITNESS_SETTLED_LIMIT: usize = 500;

/// The rank of a node not yet contracted.
const UNRANKED: u32 = u32::MAX;

/// Contracts every node of `graph` and returns the hierarchy. The weights must have passed
/// the build's checks, and `distance_limit` is their L.
pub(super) fn contract(
    graph: &Digraph,
    weights: &[i64],
    distance_limit: i64,
) -> Result<ContractionHierarchy, HierarchyError> {
    let mut contraction = Contraction::new(Overlay::new(graph, weights), distance_limit);
    let ranks = contraction.contract_all()?;
    let arcs = contraction.overlay.arcs;
    Ok(ContractionHierarchy {
        distance_limit,
        upward: search_graph(&arcs, &ranks, Direction::Upward),
        downward: search_graph(&arcs, &ranks, Direction::Downward),
        arcs,
    })
}

/// The graph of the nodes not yet contracted, with every arc ever created.
///
/// Arcs are never removed from `arcs`: an arc leaves the lists of the overlay when one of
/// its ends is contracted, and stays as an arc of the hierarchy. An arc between two nodes
/// not yet contracted can be lowered in place by a shortcut, because no shortcut refers to
/// it yet.
struct Overlay {
    arcs: Vec<HierarchyArc>,
    /// The ids of each node's arcs to nodes not yet contracted, in order of insertion.
    outgoing: Vec<Vec<u32>>,
    /// The ids of each node's arcs from nodes not yet contracted, in order of insertion.
    incoming: Vec<Vec<u32>>,
}

impl Overlay {
    /// Builds the overlay of `graph` with no self-loops and no edges of infinite weight,
    /// and one arc per pair of nodes: the lightest of their parallel edges, the lower edge
    /// id on ties. It walks the nodes in id order and each node's arcs by head, then edge
    /// id, as [`Digraph::out_arcs`] gives them, so parallel edges are next to each other.
    fn new(graph: &Digraph, weights: &[i64]) -> Self {
        let nodes = graph.node_count() as usize;
        let mut overlay = Self {
            arcs: Vec::new(),
            outgoing: vec![Vec::new(); nodes],
            incoming: vec![Vec::new(); nodes],
        };
        for tail in (0..graph.node_count()).map(NodeId::new) {
            let mut last: Option<u32> = None;
            for &graph_arc in graph.out_arcs(tail) {
                let head = graph.head(graph_arc);
                let edge = graph_arc.edge();
                let weight = weights[edge.index()];
                if head == tail || weight == i64::MAX {
                    continue;
                }
                let parallel = last.filter(|&id| overlay.arcs[id as usize].head == head);
                match parallel {
                    Some(id) => {
                        let arc = &mut overlay.arcs[id as usize];
                        if weight < arc.weight {
                            arc.weight = weight;
                            arc.origin = Origin::Edge(edge);
                        }
                    }
                    None => {
                        let id = overlay.arcs.len() as u32;
                        overlay.add_arc(HierarchyArc {
                            tail,
                            head,
                            weight,
                            origin: Origin::Edge(edge),
                        });
                        last = Some(id);
                    }
                }
            }
        }
        overlay
    }

    /// Adds `arc` under the next id, which the caller has confirmed is below `u32::MAX`.
    fn add_arc(&mut self, arc: HierarchyArc) {
        let id = self.arcs.len() as u32;
        self.outgoing[arc.tail.index()].push(id);
        self.incoming[arc.head.index()].push(id);
        self.arcs.push(arc);
    }

    fn arc(&self, id: u32) -> &HierarchyArc {
        &self.arcs[id as usize]
    }

    /// Adds `shortcut`, or lowers the arc from its tail to its head to it if that arc is
    /// heavier, keeping its id.
    fn add_or_lower(&mut self, shortcut: &Shortcut) -> Result<(), HierarchyError> {
        let origin = Origin::Shortcut {
            first: shortcut.first,
            second: shortcut.second,
        };
        let existing = self.outgoing[shortcut.tail.index()]
            .iter()
            .copied()
            .find(|&id| self.arc(id).head == shortcut.head);
        match existing {
            Some(id) => {
                let arc = &mut self.arcs[id as usize];
                if shortcut.weight < arc.weight {
                    arc.weight = shortcut.weight;
                    arc.origin = origin;
                }
            }
            None if self.arcs.len() >= u32::MAX as usize => return Err(HierarchyError::TooManyArcs),
            None => self.add_arc(HierarchyArc {
                tail: shortcut.tail,
                head: shortcut.head,
                weight: shortcut.weight,
                origin,
            }),
        }
        Ok(())
    }
}

/// A shortcut that contracting a node would add: arc `first` into the node, then arc
/// `second` out of it.
#[derive(Debug, Clone, Copy)]
struct Shortcut {
    tail: NodeId,
    head: NodeId,
    weight: i64,
    first: u32,
    second: u32,
}

/// The state of the contraction: the overlay, the reused buffers and the priorities.
struct Contraction {
    overlay: Overlay,
    distance_limit: i64,
    witness: WitnessSearch,
    /// The shortcuts of the node last priced.
    shortcuts: Vec<Shortcut>,
    /// The shortcuts through the node being priced from one arc into it, before the
    /// witness search.
    candidates: Vec<Shortcut>,
    /// The distinct neighbours of the node being contracted.
    neighbours: Vec<NodeId>,
    /// How many neighbours of each node have been contracted.
    contracted_neighbours: Vec<i64>,
}

impl Contraction {
    fn new(overlay: Overlay, distance_limit: i64) -> Self {
        let nodes = overlay.outgoing.len();
        Self {
            overlay,
            distance_limit,
            witness: WitnessSearch::new(nodes),
            shortcuts: Vec::new(),
            candidates: Vec::new(),
            neighbours: Vec::new(),
            contracted_neighbours: vec![0; nodes],
        }
    }

    /// Contracts every node, least priority first with ties to the lower node id, and
    /// returns each node's rank. A priority can grow stale when a neighbour of a neighbour
    /// is contracted, so a node is priced again when it comes out of the heap, and it goes
    /// back if it no longer has the least priority. Between two contractions the overlay
    /// does not change, so each node goes back at most once, and the loop ends.
    fn contract_all(&mut self) -> Result<Vec<u32>, HierarchyError> {
        let nodes = self.overlay.outgoing.len();
        let mut priorities = vec![0; nodes];
        let mut heap = FourAryHeap::new();
        for node in (0..nodes as u32).map(NodeId::new) {
            priorities[node.index()] = self.price(node);
            heap.push((priorities[node.index()], node));
        }

        let mut ranks = vec![UNRANKED; nodes];
        let mut next_rank = 0;
        while let Some((priority, node)) = heap.pop() {
            if ranks[node.index()] != UNRANKED || priority != priorities[node.index()] {
                continue;
            }
            let current = self.price(node);
            if let Some(&(least, _)) = heap.peek()
                && current > least
            {
                priorities[node.index()] = current;
                heap.push((current, node));
                continue;
            }
            // Pricing the node left its shortcuts in the buffer.
            self.contract(node)?;
            ranks[node.index()] = next_rank;
            next_rank += 1;
            for position in 0..self.neighbours.len() {
                let neighbour = self.neighbours[position];
                self.contracted_neighbours[neighbour.index()] += 1;
                priorities[neighbour.index()] = self.price(neighbour);
                heap.push((priorities[neighbour.index()], neighbour));
            }
        }
        Ok(ranks)
    }

    /// Returns the priority of `node`: the shortcuts its contraction would add, less its
    /// arcs, plus its contracted neighbours. It leaves those shortcuts in the buffer.
    fn price(&mut self, node: NodeId) -> i64 {
        self.find_shortcuts(node);
        let arcs = self.overlay.incoming[node.index()].len() + self.overlay.outgoing[node.index()].len();
        self.shortcuts.len() as i64 - arcs as i64 + self.contracted_neighbours[node.index()]
    }

    /// Puts the shortcuts that contracting `centre` needs in the buffer: one for each arc
    /// u → centre and arc centre → v with u ≠ v whose summed weight is at most L, unless a
    /// witness search from u finds a path to v that avoids the centre and is no longer.
    /// A tentative distance of the search is the weight of a real path, so it serves as a
    /// witness even if the search stopped early.
    fn find_shortcuts(&mut self, centre: NodeId) {
        let overlay = &self.overlay;
        self.shortcuts.clear();
        for &first in &overlay.incoming[centre.index()] {
            let into = overlay.arc(first);
            self.candidates.clear();
            for &second in &overlay.outgoing[centre.index()] {
                let out_of = overlay.arc(second);
                let weight = into.weight + out_of.weight;
                if out_of.head != into.tail && weight <= self.distance_limit {
                    self.candidates.push(Shortcut {
                        tail: into.tail,
                        head: out_of.head,
                        weight,
                        first,
                        second,
                    });
                }
            }
            let Some(bound) = self.candidates.iter().map(|candidate| candidate.weight).max() else {
                continue;
            };
            self.witness.search(overlay, into.tail, centre, bound, &self.candidates);
            let witness = &self.witness;
            let needed = self
                .candidates
                .iter()
                .filter(|candidate| witness.distance(candidate.head) > candidate.weight);
            self.shortcuts.extend(needed);
        }
    }

    /// Removes `node` from the overlay and adds the shortcuts in the buffer, which must be
    /// those of `node`. It leaves the node's distinct neighbours in their buffer, sorted.
    fn contract(&mut self, node: NodeId) -> Result<(), HierarchyError> {
        let overlay = &mut self.overlay;
        let incoming = std::mem::take(&mut overlay.incoming[node.index()]);
        let outgoing = std::mem::take(&mut overlay.outgoing[node.index()]);
        self.neighbours.clear();
        for &id in &incoming {
            let tail = overlay.arc(id).tail;
            overlay.outgoing[tail.index()].retain(|&other| other != id);
            self.neighbours.push(tail);
        }
        for &id in &outgoing {
            let head = overlay.arc(id).head;
            overlay.incoming[head.index()].retain(|&other| other != id);
            self.neighbours.push(head);
        }
        self.neighbours.sort_unstable();
        self.neighbours.dedup();
        for shortcut in &self.shortcuts {
            overlay.add_or_lower(shortcut)?;
        }
        Ok(())
    }
}

/// Dijkstra's algorithm on the overlay with a bound, reused for every witness search.
struct WitnessSearch {
    /// Each node's tentative distance, infinite unless the last search reached it.
    distances: Vec<i64>,
    /// The nodes the last search reached, so that the next one resets only those.
    touched: Vec<NodeId>,
    heap: FourAryHeap<(i64, NodeId)>,
    /// Whether each node is the head of a candidate the search has not yet settled.
    is_pending: Vec<bool>,
}

impl WitnessSearch {
    fn new(nodes: usize) -> Self {
        Self {
            distances: vec![i64::MAX; nodes],
            touched: Vec::new(),
            heap: FourAryHeap::new(),
            is_pending: vec![false; nodes],
        }
    }

    /// Searches from `source` without entering `excluded`, keeping no distance above
    /// `bound`, until it has settled the head of every candidate, no node is left within
    /// the bound, or `WITNESS_SETTLED_LIMIT` nodes have settled. Nodes settle in order of
    /// (distance, node id), so the result does not depend on the order of the overlay's
    /// lists.
    fn search(&mut self, overlay: &Overlay, source: NodeId, excluded: NodeId, bound: i64, candidates: &[Shortcut]) {
        for node in self.touched.drain(..) {
            self.distances[node.index()] = i64::MAX;
        }
        self.heap.clear();
        let mut pending = 0;
        for candidate in candidates {
            let is_pending = &mut self.is_pending[candidate.head.index()];
            pending += usize::from(!*is_pending);
            *is_pending = true;
        }
        self.distances[source.index()] = 0;
        self.touched.push(source);
        self.heap.push((0, source));
        let mut settled = 0;
        while let Some((distance, node)) = self.heap.pop() {
            if distance > self.distances[node.index()] {
                continue;
            }
            if distance > bound || settled == WITNESS_SETTLED_LIMIT || pending == 0 {
                break;
            }
            settled += 1;
            if self.is_pending[node.index()] {
                self.is_pending[node.index()] = false;
                pending -= 1;
            }
            for &id in &overlay.outgoing[node.index()] {
                let arc = overlay.arc(id);
                let candidate = distance + arc.weight;
                if arc.head == excluded || candidate > bound || candidate >= self.distances[arc.head.index()] {
                    continue;
                }
                if self.distances[arc.head.index()] == i64::MAX {
                    self.touched.push(arc.head);
                }
                self.distances[arc.head.index()] = candidate;
                self.heap.push((candidate, arc.head));
            }
        }
        for candidate in candidates {
            self.is_pending[candidate.head.index()] = false;
        }
    }

    /// Returns the weight of the lightest path the last search found to `node`, or
    /// infinity.
    fn distance(&self, node: NodeId) -> i64 {
        self.distances[node.index()]
    }
}

/// The search list an arc of the hierarchy belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Direction {
    /// Arcs to a node of higher rank, listed at their tail.
    Upward,
    /// Arcs from a node of higher rank, listed at their head and pointing to their tail.
    Downward,
}

/// Lists each arc of `arcs` that belongs to `direction` at its end of lower rank, in arc
/// id order within each node.
fn search_graph(arcs: &[HierarchyArc], ranks: &[u32], direction: Direction) -> SearchGraph {
    let entry = |id: usize, arc: &HierarchyArc| {
        let is_upward = ranks[arc.head.index()] > ranks[arc.tail.index()];
        let (at, node) = match direction {
            Direction::Upward if is_upward => (arc.tail, arc.head),
            Direction::Downward if !is_upward => (arc.head, arc.tail),
            _ => return None,
        };
        let search_arc = SearchArc {
            node,
            weight: arc.weight,
            arc: id as u32,
        };
        Some((at, search_arc))
    };
    let entries = || arcs.iter().enumerate().filter_map(|(id, arc)| entry(id, arc));

    let mut starts = vec![0_u32; ranks.len() + 1];
    for (at, _) in entries() {
        starts[at.index() + 1] += 1;
    }
    for position in 1..starts.len() {
        starts[position] += starts[position - 1];
    }
    let placeholder = SearchArc {
        node: NodeId::new(0),
        weight: 0,
        arc: 0,
    };
    let mut search_arcs = vec![placeholder; starts[ranks.len()] as usize];
    let mut next = starts.clone();
    for (at, search_arc) in entries() {
        search_arcs[next[at.index()] as usize] = search_arc;
        next[at.index()] += 1;
    }
    SearchGraph {
        starts,
        arcs: search_arcs,
    }
}
