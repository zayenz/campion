use campion_core::Cost;

use super::{Forest, ForestError, Instance, forest_of};
use crate::{EdgeId, Graph, UnionFind};

/// The size at which a part of the edges is sorted rather than split.
const SORT_LIMIT: usize = 64;

/// Finds the minimum spanning forest of `graph` with Filter-Kruskal, as the
/// [module documentation](super) describes. `weights` has one weight per edge,
/// indexed by [`EdgeId`].
///
/// It returns exactly what
/// [`minimum_spanning_forest`](super::minimum_spanning_forest) returns, without
/// sorting every edge. It splits the edges at their median and finishes the light
/// half first. By then many heavy edges join nodes that are already connected, so
/// it drops them unsorted. See [Osipov, Sanders and Singler, 2009][paper].
///
/// This takes O(m log m) time for m edges at worst, and less when many edges are
/// dropped.
///
/// [paper]: https://ae.iti.kit.edu/documents/teaching/algorithm-engineering/ss22/fkruskal.pdf
///
/// ```
/// use campion_graph::spanning::filter_kruskal;
/// use campion_graph::{EdgeId, Graph};
///
/// let triangle = Graph::from_edges(3, &[0, 1, 2], &[1, 2, 0])?;
///
/// let forest = filter_kruskal(&triangle, &[4_i64, 1, 2])?;
///
/// assert_eq!(forest.edges, [EdgeId::new(1), EdgeId::new(2)]);
/// assert_eq!(forest.weight, 3);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn filter_kruskal<C: Cost + Copy>(graph: &Graph, weights: &[C]) -> Result<Forest<C>, ForestError> {
    let instance = Instance::new(graph, weights)?;
    let order = |first: &EdgeId, second: &EdgeId| instance.edge_order(*first, *second);
    let mut candidates = instance.candidates();
    let mut sets = UnionFind::new(graph.node_count());
    let mut forest = Vec::new();

    // An explicit stack, with the lightest part on top, so that adversarial input
    // cannot deepen the call stack. Median splits bound it by log m parts.
    let mut parts = vec![candidates.as_mut_slice()];
    while let Some(part) = parts.pop() {
        let mut lightest = retain_separated(part, graph, &mut sets);
        while lightest.len() > SORT_LIMIT {
            let middle = lightest.len() / 2;
            lightest.select_nth_unstable_by(middle, order);
            let (light, heavy) = lightest.split_at_mut(middle);
            parts.push(heavy);
            lightest = light;
        }
        lightest.sort_unstable_by(order);
        forest.extend(lightest.iter().filter(|edge| {
            let [first, second] = graph.ends(**edge);
            sets.union(first, second)
        }));
    }
    forest_of(forest, weights)
}

/// Moves the edges whose ends are still in separate sets to the front of `edges`,
/// and returns them.
fn retain_separated<'e>(edges: &'e mut [EdgeId], graph: &Graph, sets: &mut UnionFind) -> &'e mut [EdgeId] {
    let mut kept = 0;
    for position in 0..edges.len() {
        let edge = edges[position];
        let [first, second] = graph.ends(edge);
        if sets.find(first) != sets.find(second) {
            edges[kept] = edge;
            kept += 1;
        }
    }
    &mut edges[..kept]
}
