//! The public behaviour of maximum-weight closures and densest subgraphs.

use campion_graph::closure::{ClosureError, densest_subgraph, maximum_weight_closure};
use campion_graph::{Digraph, EdgeId, Graph, NodeId};
use campion_testkit::property_config;
use proptest::prelude::*;

/// Small multigraphs with self-loops, as edge ends.
#[derive(Debug, Clone)]
struct Case {
    nodes: u32,
    ends: Vec<(u32, u32)>,
}

impl Case {
    fn sources_and_targets(&self) -> (Vec<u32>, Vec<u32>) {
        self.ends.iter().copied().unzip()
    }

    fn graph(&self) -> Graph {
        let (sources, targets) = self.sources_and_targets();
        Graph::from_edges(self.nodes, &sources, &targets).unwrap()
    }

    fn digraph(&self) -> Digraph {
        let (sources, targets) = self.sources_and_targets();
        Digraph::from_edges(self.nodes, &sources, &targets).unwrap()
    }

    /// Returns whether no edge leaves the nodes of `set`, which has a bit per node.
    fn is_closed(&self, set: u32) -> bool {
        self.ends
            .iter()
            .all(|&(tail, head)| set >> tail & 1 == 0 || set >> head & 1 == 1)
    }

    /// Returns the number of edges with both ends in `set`, which has a bit per node.
    fn edges_inside(&self, set: u32) -> u32 {
        let is_inside = |&&(first, second): &&(u32, u32)| set >> first & 1 == 1 && set >> second & 1 == 1;
        self.ends.iter().filter(is_inside).count() as u32
    }
}

fn cases(nodes: std::ops::RangeInclusive<u32>) -> impl Strategy<Value = Case> {
    nodes.prop_flat_map(|nodes| {
        let ends = prop::collection::vec((0..nodes, 0..nodes), 0..=16);
        ends.prop_map(move |ends| Case { nodes, ends })
    })
}

fn weighted_cases() -> impl Strategy<Value = (Case, Vec<i64>)> {
    cases(1..=8).prop_flat_map(|case| {
        let weights = prop::collection::vec(-10_i64..=10, case.nodes as usize);
        (Just(case), weights)
    })
}

/// Returns the weight of a heaviest closure, by trying every set of nodes.
fn heaviest_closure_weight(case: &Case, weights: &[i64]) -> i64 {
    let weight = |set: u32| -> i64 {
        (0..case.nodes)
            .filter(|node| set >> node & 1 == 1)
            .map(|node| weights[node as usize])
            .sum()
    };
    (0..1_u32 << case.nodes)
        .filter(|&set| case.is_closed(set))
        .map(weight)
        .max()
        .unwrap()
}

/// Returns the highest density of a nonempty set of nodes, as edges over nodes, by trying
/// every such set.
fn highest_density(case: &Case) -> (u32, u32) {
    (1..1_u32 << case.nodes)
        .map(|set| (case.edges_inside(set), set.count_ones()))
        .reduce(|best, candidate| if is_denser(candidate, best) { candidate } else { best })
        .unwrap()
}

fn is_denser((edges, nodes): (u32, u32), (other_edges, other_nodes): (u32, u32)) -> bool {
    u64::from(edges) * u64::from(other_nodes) > u64::from(other_edges) * u64::from(nodes)
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn a_maximum_weight_closure_matches_every_closed_set((case, weights) in weighted_cases()) {
        let found = maximum_weight_closure(&case.digraph(), &weights).unwrap();

        let set = (0..case.nodes).filter(|&node| found.members[node as usize]).fold(0, |set, node| set | 1 << node);
        prop_assert!(case.is_closed(set));
        let member_weight: i64 = (0..case.nodes as usize).filter(|&node| found.members[node]).map(|node| weights[node]).sum();
        prop_assert_eq!(found.weight, member_weight);
        let positive_total: i64 = weights.iter().map(|&weight| weight.max(0)).sum();
        prop_assert_eq!(found.weight, positive_total - found.cut_value);
        prop_assert_eq!(found.weight, heaviest_closure_weight(&case, &weights));
    }

    #[test]
    fn a_densest_subgraph_matches_every_set_of_nodes(case in cases(1..=8)) {
        let graph = case.graph();

        let found = densest_subgraph(&graph).unwrap();

        let set = found.nodes.iter().fold(0, |set, node| set | 1 << node.index());
        let inside = (0..graph.edge_count()).map(EdgeId::new).filter(|&edge| {
            graph.ends(edge).iter().all(|node| set >> node.index() & 1 == 1)
        });
        prop_assert_eq!(&found.edges, &inside.collect::<Vec<_>>());
        let density = (found.edges.len() as u32, found.nodes.len() as u32);
        let best = highest_density(&case);
        prop_assert!(!is_denser(best, density) && !is_denser(density, best));
        prop_assert_eq!(found.cut_value, found.nodes.len() as i64 * i64::from(graph.edge_count()));
    }
}

#[test]
fn a_closure_needs_one_weight_per_node() {
    let dependencies = Digraph::from_edges(2, &[0], &[1]).unwrap();

    let refused = maximum_weight_closure(&dependencies, &[1]);

    assert_eq!(
        refused,
        Err(ClosureError::WeightCount {
            expected: 2,
            weights: 1
        })
    );
}

#[test]
fn closure_weights_that_could_overflow_are_refused() {
    let dependencies = Digraph::from_edges(2, &[0], &[1]).unwrap();
    let largest_total = (1_i64 << 61) - 1;

    assert!(maximum_weight_closure(&dependencies, &[largest_total - 1, -1]).is_ok());
    assert_eq!(
        maximum_weight_closure(&dependencies, &[largest_total, -1]),
        Err(ClosureError::Overflow)
    );
    assert_eq!(
        maximum_weight_closure(&dependencies, &[i64::MAX, 0]),
        Err(ClosureError::Overflow)
    );
    assert_eq!(
        maximum_weight_closure(&dependencies, &[0, i64::MIN]),
        Err(ClosureError::Overflow)
    );
}

#[test]
fn a_graph_with_no_nodes_has_no_densest_subgraph() {
    let empty = Graph::from_edges(0, &[], &[]).unwrap();

    assert_eq!(densest_subgraph(&empty), None);
}

#[test]
fn a_graph_with_no_edges_is_its_own_densest_subgraph() {
    let isolated = Graph::from_edges(3, &[], &[]).unwrap();

    let found = densest_subgraph(&isolated).unwrap();

    assert_eq!(found.nodes, [NodeId::new(0), NodeId::new(1), NodeId::new(2)]);
    assert_eq!(found.edges, []);
    assert_eq!(found.cut_value, 0);
}
