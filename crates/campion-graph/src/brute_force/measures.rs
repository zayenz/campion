//! The oracles of network measures, computed from the definition.

use std::collections::{BTreeMap, BTreeSet};
use std::iter::zip;

use crate::degree::{DegreeStatistics, DegreeSummary};
use crate::triangles::TriangleCounts;
use crate::{Digraph, EdgeId, Graph, NodeId, Ratio};

/// Each node's neighbours in the simple graph underneath `graph`, with the meaning of
/// [`SimpleGraph`](crate::SimpleGraph): a map from each neighbour other than the node
/// itself to the ascending ids of the edges that join them. It looks at every edge.
pub fn simple_adjacency(graph: &Graph) -> Vec<BTreeMap<NodeId, Vec<EdgeId>>> {
    let both_ways = graph
        .edges()
        .iter()
        .flat_map(|&[first, second]| [[first, second], [second, first]]);
    let edges = (0..graph.edge_count()).flat_map(|edge| [EdgeId::new(edge); 2]);
    adjacency_of(graph.node_count(), zip(both_ways, edges))
}

/// Each node's successors in the simple digraph underneath `graph`, as
/// [`simple_adjacency`] gives neighbours, with the meaning of
/// [`SimpleDigraph`](crate::SimpleDigraph).
pub fn simple_out_adjacency(graph: &Digraph) -> Vec<BTreeMap<NodeId, Vec<EdgeId>>> {
    let edges = (0..graph.edge_count()).map(EdgeId::new);
    adjacency_of(graph.node_count(), zip(graph.edges().iter().copied(), edges))
}

/// Each node's predecessors in the simple digraph underneath `graph`, as
/// [`simple_adjacency`] gives neighbours.
pub fn simple_in_adjacency(graph: &Digraph) -> Vec<BTreeMap<NodeId, Vec<EdgeId>>> {
    let reversed = graph.edges().iter().map(|&[source, target]| [target, source]);
    let edges = (0..graph.edge_count()).map(EdgeId::new);
    adjacency_of(graph.node_count(), zip(reversed, edges))
}

/// Gathers the ids of the links from each node to each other node. A link is the ordered
/// ends of an edge, and its id; links come in ascending id order.
fn adjacency_of(
    node_count: u32,
    links: impl Iterator<Item = ([NodeId; 2], EdgeId)>,
) -> Vec<BTreeMap<NodeId, Vec<EdgeId>>> {
    let mut adjacency = vec![BTreeMap::new(); node_count as usize];
    for ([from, to], edge) in links.filter(|([from, to], _)| from != to) {
        adjacency[from.index()].entry(to).or_insert_with(Vec::new).push(edge);
    }
    adjacency
}

/// Finds the degree statistics of `graph`, with the meaning of
/// [`degree::statistics`](crate::degree::statistics), from [`simple_adjacency`], counting
/// the nodes of each degree one degree at a time.
pub fn degree_statistics(graph: &Graph) -> DegreeStatistics {
    statistics_of_degrees(simple_adjacency(graph).iter().map(BTreeMap::len).collect())
}

/// Finds the statistics of the out-degrees of `graph`, as [`degree_statistics`] does.
pub fn out_degree_statistics(graph: &Digraph) -> DegreeStatistics {
    statistics_of_degrees(simple_out_adjacency(graph).iter().map(BTreeMap::len).collect())
}

/// Finds the statistics of the in-degrees of `graph`, as [`degree_statistics`] does.
pub fn in_degree_statistics(graph: &Digraph) -> DegreeStatistics {
    statistics_of_degrees(simple_in_adjacency(graph).iter().map(BTreeMap::len).collect())
}

fn statistics_of_degrees(degrees: Vec<usize>) -> DegreeStatistics {
    let (minimum, maximum) = (degrees.iter().min().copied(), degrees.iter().max().copied());
    let histogram = maximum.map_or(Vec::new(), |maximum| {
        let count_of = |degree| degrees.iter().filter(|&&other| other == degree).count() as u32;
        (0..=maximum).map(count_of).collect()
    });
    let summary = minimum.zip(maximum).map(|(minimum, maximum)| DegreeSummary {
        minimum: minimum as u32,
        maximum: maximum as u32,
        mean: Ratio::new(degrees.iter().sum::<usize>() as i128, degrees.len() as i128).expect("there is a node"),
    });
    DegreeStatistics {
        degrees: degrees.iter().map(|&degree| degree as u32).collect(),
        histogram,
        summary,
    }
}

/// Finds the degree assortativity of `graph`, with the meaning of
/// [`degree::assortativity`](crate::degree::assortativity), as the Pearson correlation
/// `(N·Σxy − Σx·Σy) / √((N·Σx² − (Σx)²)(N·Σy² − (Σy)²))` of the `N` pairs `(x, y)` of
/// degrees at the tail and the head of each orientation of each edge of
/// [`simple_adjacency`]. The pairs are symmetric, so the two factors under the root are
/// equal and the root is exact. Returns `None` where the correlation divides by zero.
///
/// It computes in plain `i128`, which no graph small enough for an oracle overflows.
pub fn degree_assortativity(graph: &Graph) -> Option<Ratio> {
    let adjacency = simple_adjacency(graph);
    let degree = |node: usize| adjacency[node].len() as i128;
    let pairs: Vec<(i128, i128)> = (adjacency.iter().enumerate())
        .flat_map(|(tail, heads)| heads.keys().map(move |head| (tail, head.index())))
        .map(|(tail, head)| (degree(tail), degree(head)))
        .collect();
    let count = pairs.len() as i128;
    let sum_x: i128 = pairs.iter().map(|&(x, _)| x).sum();
    let sum_y: i128 = pairs.iter().map(|&(_, y)| y).sum();
    let sum_xy: i128 = pairs.iter().map(|&(x, y)| x * y).sum();
    let sum_xx: i128 = pairs.iter().map(|&(x, _)| x * x).sum();
    Ratio::new(count * sum_xy - sum_x * sum_y, count * sum_xx - sum_x * sum_x)
}

/// Counts the triangles of `graph`, with the meaning of
/// [`triangles::count`](crate::triangles::count), by trying every triple of nodes in
/// [`simple_adjacency`]. It takes O(n³) time.
pub fn triangle_counts(graph: &Graph) -> TriangleCounts {
    let adjacency = simple_adjacency(graph);
    let adjacent = |first: usize, second: usize| adjacency[first].contains_key(&NodeId::new(second as u32));
    let nodes = graph.node_count() as usize;
    let mut per_node = vec![0; nodes];
    let mut total = 0;
    for first in 0..nodes {
        for second in first + 1..nodes {
            for third in second + 1..nodes {
                if adjacent(first, second) && adjacent(second, third) && adjacent(first, third) {
                    for node in [first, second, third] {
                        per_node[node] += 1;
                    }
                    total += 1;
                }
            }
        }
    }
    TriangleCounts { per_node, total }
}

/// Finds each node's local clustering coefficient, with the meaning of
/// [`triangles::clustering`](crate::triangles::clustering): of every pair of distinct
/// neighbours in [`simple_adjacency`], the fraction that are adjacent, or zero for a
/// node with fewer than two neighbours.
pub fn local_clustering(graph: &Graph) -> Vec<Ratio> {
    let adjacency = simple_adjacency(graph);
    let clustering_of = |neighbours: &BTreeMap<NodeId, Vec<EdgeId>>| {
        let neighbours: Vec<NodeId> = neighbours.keys().copied().collect();
        let (mut pairs, mut adjacent_pairs) = (0, 0);
        for (index, first) in neighbours.iter().enumerate() {
            for second in &neighbours[index + 1..] {
                pairs += 1;
                adjacent_pairs += i128::from(adjacency[first.index()].contains_key(second));
            }
        }
        Ratio::new(adjacent_pairs, pairs).unwrap_or(Ratio::from_integer(0))
    };
    adjacency.iter().map(clustering_of).collect()
}

/// Finds the transitivity of `graph`, with the meaning of
/// [`triangles::clustering`](crate::triangles::clustering): three times the
/// [`triangle_counts`] total over the number of connected triples, each a node with a
/// pair of its distinct neighbours in [`simple_adjacency`], counted one by one. It is
/// zero for a graph with no connected triple.
pub fn transitivity(graph: &Graph) -> Ratio {
    let triples: i128 = simple_adjacency(graph)
        .iter()
        .map(|neighbours| {
            let degree = neighbours.len();
            (0..degree)
                .flat_map(|first| (first + 1..degree).map(move |second| (first, second)))
                .count() as i128
        })
        .sum();
    let triangles = i128::from(triangle_counts(graph).total);
    Ratio::new(3 * triangles, triples).unwrap_or(Ratio::from_integer(0))
}

/// Finds each edge's truss number, with the meaning of
/// [`truss::truss_decomposition`](crate::truss::truss_decomposition), from the
/// definition. Every pair of [`simple_adjacency`] has truss number 2 or more. For each k
/// from 3 up, it deletes the pairs in fewer than k − 2 triangles among those left, again
/// and again until none is, and the pairs left have truss number k or more. A self-loop
/// has none. It takes O(n³) time per deletion round.
pub fn truss_numbers(graph: &Graph) -> Vec<Option<u32>> {
    let adjacency = simple_adjacency(graph);
    let pair_of = |first: NodeId, second: NodeId| (first.min(second), first.max(second));
    let mut truss_numbers: BTreeMap<(NodeId, NodeId), u32> = adjacency
        .iter()
        .enumerate()
        .flat_map(|(node, neighbours)| {
            neighbours
                .keys()
                .map(move |&neighbour| (NodeId::new(node as u32), neighbour))
        })
        .map(|(node, neighbour)| (pair_of(node, neighbour), 2))
        .collect();
    let mut left: Vec<(NodeId, NodeId)> = truss_numbers.keys().copied().collect();
    let mut k = 3;
    while !left.is_empty() {
        loop {
            let present: BTreeSet<(NodeId, NodeId)> = left.iter().copied().collect();
            let support = |&(first, second): &(NodeId, NodeId)| {
                let nodes = (0..graph.node_count()).map(NodeId::new);
                nodes
                    .filter(|&other| {
                        present.contains(&pair_of(first, other)) && present.contains(&pair_of(second, other))
                    })
                    .count()
            };
            let before = left.len();
            left.retain(|pair| support(pair) + 2 >= k as usize);
            if left.len() == before {
                break;
            }
        }
        for pair in &left {
            truss_numbers.insert(*pair, k);
        }
        k += 1;
    }
    graph
        .edges()
        .iter()
        .map(|&[first, second]| (first != second).then(|| truss_numbers[&pair_of(first, second)]))
        .collect()
}
