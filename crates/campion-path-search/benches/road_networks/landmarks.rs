//! The landmark heuristic of A. V. Goldberg and C. Harrelson, "Computing the shortest path:
//! A* search meets graph theory", SODA 2005, which A* with landmarks (ALT) uses.
//!
//! For a landmark L, the triangle inequality gives two lower bounds on the distance from a
//! node v to the target t: d(L, t) − d(L, v) and d(v, L) − d(t, L). The heuristic is the
//! largest bound over all landmarks, and zero if none is positive. Each bound is consistent,
//! and so is their maximum.
//!
//! On a graph that is not strongly connected some distances are infinite. A bound is skipped
//! when the distance it subtracts, d(L, v) or d(t, L), is infinite. When that distance is
//! finite but the other is infinite, v cannot reach t, and its value is the library's largest
//! heuristic value. Every successor of such a v has the same witness, so the values stay
//! consistent. Skipping every bound with an infinite distance instead would not: with arcs
//! u → v and u → L, t → L, and no arc out of v, it gives h(u) = d(u, L) − d(t, L) but h(v) = 0.

use campion_graph::{Digraph, NodeId};
use campion_path_search::dijkstra::DijkstraWorkspace;
use campion_path_search::single_source::Instance;

/// How many landmarks to choose, the setting Goldberg and Harrelson use on road networks.
const LANDMARKS: usize = 16;
/// The library's largest heuristic value, 2⁶² − 1, which `AStarWorkspace` accepts.
const HEURISTIC_LIMIT: i64 = i64::MAX / 2;
const INFINITE: i64 = i64::MAX;

/// The distances from and to each landmark, stored node by node.
pub struct LandmarkHeuristic {
    count: usize,
    /// `from_landmarks[v * count + i]` is d(Lᵢ, v), infinite if Lᵢ cannot reach v.
    from_landmarks: Vec<i64>,
    /// `to_landmarks[v * count + i]` is d(v, Lᵢ), infinite if v cannot reach Lᵢ.
    to_landmarks: Vec<i64>,
}

impl LandmarkHeuristic {
    /// Chooses up to [`LANDMARKS`] landmarks farthest first and solves Dijkstra from and to
    /// each. The first landmark is the node farthest from node 0. Each next one is the node
    /// farthest from its nearest landmark, among the nodes that every landmark reaches. Ties
    /// go to the lower id. The choice stops early when every such node is a landmark.
    pub fn new(graph: &Digraph, reverse: &Digraph, weights: &[i64]) -> Self {
        let first = NodeId::new(0);
        let forward = Instance::directed(graph, weights, first).expect("the road weights are valid");
        let backward = Instance::directed(reverse, weights, first).expect("the road weights are valid");
        let mut workspace = DijkstraWorkspace::new();
        let mut distances_from = |instance: &Instance<'_, i64>, source: NodeId| {
            workspace
                .solve(&instance.with_source(source))
                .expect("road weights are not negative");
            workspace.distances().to_vec()
        };

        let mut from_columns: Vec<Vec<i64>> = Vec::with_capacity(LANDMARKS);
        let mut to_columns: Vec<Vec<i64>> = Vec::with_capacity(LANDMARKS);
        // The distance from each node's nearest landmark, or -1 once a landmark misses it.
        let mut nearest = vec![INFINITE; graph.node_count() as usize];
        let mut next = Some(farthest(&distances_from(&forward, first)).0);
        while let Some(landmark) = next {
            let from = distances_from(&forward, landmark);
            for (nearest, &distance) in nearest.iter_mut().zip(&from) {
                *nearest = if distance == INFINITE {
                    -1
                } else {
                    (*nearest).min(distance)
                };
            }
            from_columns.push(from);
            to_columns.push(distances_from(&backward, landmark));
            let (candidate, distance) = farthest(&nearest);
            next = (distance > 0 && from_columns.len() < LANDMARKS).then_some(candidate);
        }
        Self {
            count: from_columns.len(),
            from_landmarks: node_major(&from_columns),
            to_landmarks: node_major(&to_columns),
        }
    }

    /// Returns how many landmarks were chosen.
    pub fn count(&self) -> usize {
        self.count
    }

    /// Returns the bytes the distance tables take.
    pub fn bytes(&self) -> usize {
        (self.from_landmarks.len() + self.to_landmarks.len()) * size_of::<i64>()
    }

    /// Writes into `heuristic` each node's lower bound on its distance to `target`.
    pub fn fill_toward(&self, target: NodeId, heuristic: &mut [i64]) {
        let target = self.distances(target.index());
        for (node, value) in heuristic.iter_mut().enumerate() {
            *value = bound(self.distances(node), target);
        }
    }

    /// Returns a node's distances from and to each landmark.
    fn distances(&self, node: usize) -> LandmarkDistances<'_> {
        let row = node * self.count..(node + 1) * self.count;
        LandmarkDistances {
            from: &self.from_landmarks[row.clone()],
            to: &self.to_landmarks[row],
        }
    }
}

/// A node's distances from and to each landmark, in the order of the landmarks.
#[derive(Clone, Copy)]
struct LandmarkDistances<'a> {
    from: &'a [i64],
    to: &'a [i64],
}

/// Returns the heuristic value of `node` toward `target`, by the rule of the
/// [module documentation](self).
fn bound(node: LandmarkDistances<'_>, target: LandmarkDistances<'_>) -> i64 {
    let mut best = 0;
    for landmark in 0..node.from.len() {
        if node.from[landmark] != INFINITE {
            if target.from[landmark] == INFINITE {
                return HEURISTIC_LIMIT;
            }
            best = best.max(target.from[landmark] - node.from[landmark]);
        }
        if target.to[landmark] != INFINITE {
            if node.to[landmark] == INFINITE {
                return HEURISTIC_LIMIT;
            }
            best = best.max(node.to[landmark] - target.to[landmark]);
        }
    }
    best.min(HEURISTIC_LIMIT)
}

/// Returns the node with the greatest value that is neither negative nor infinite, the
/// lower id on ties, and its value. Some node qualifies in every call this module makes:
/// node 0 at distance zero from itself, and each landmark at distance zero from itself.
fn farthest(values: &[i64]) -> (NodeId, i64) {
    let mut best = (NodeId::new(0), -1);
    for (node, &value) in values.iter().enumerate() {
        if value != INFINITE && value > best.1 {
            best = (NodeId::new(node as u32), value);
        }
    }
    best
}

/// Interleaves one column per landmark into rows of one node's distances.
fn node_major(columns: &[Vec<i64>]) -> Vec<i64> {
    let nodes = columns.first().map_or(0, Vec::len);
    (0..nodes)
        .flat_map(|node| columns.iter().map(move |column| column[node]))
        .collect()
}
