//! The girth of graphs and digraphs against the enumerating oracle, its witness checked
//! from the input, the multigraph rules, and graphs without a cycle.

use campion_graph::generators::{random_dag, random_tree};
use campion_graph::{Digraph, EdgeId, Graph, NodeId};
use campion_path_search::brute_force;
use campion_path_search::girth::{shortest_cycle, shortest_directed_cycle};
use campion_path_search::single_source::Cycle;
use campion_testkit::{property_config, shuffled};
use proptest::prelude::*;

/// The node count and the ends of each edge of a small multigraph of a property test,
/// with self-loops and parallel edges.
#[derive(Debug, Clone)]
struct Case {
    nodes: u32,
    edges: Vec<(u32, u32)>,
}

impl Case {
    fn graph(&self) -> Graph {
        let (sources, targets): (Vec<u32>, Vec<u32>) = self.edges.iter().copied().unzip();
        Graph::from_edges(self.nodes, &sources, &targets).unwrap()
    }

    fn digraph(&self) -> Digraph {
        let (sources, targets): (Vec<u32>, Vec<u32>) = self.edges.iter().copied().unzip();
        Digraph::from_edges(self.nodes, &sources, &targets).unwrap()
    }

    /// Returns the case with its edges in the order that `salt` gives.
    fn permuted(&self, salt: u64) -> Self {
        let order = shuffled(self.edges.len(), salt);
        let edges = order.iter().map(|&position| self.edges[position]).collect();
        Self {
            nodes: self.nodes,
            edges,
        }
    }
}

/// A multigraph of up to `max_nodes` nodes and `max_edges` edges with arbitrary ends.
fn case(max_nodes: u32, max_edges: usize) -> impl Strategy<Value = Case> {
    (1..=max_nodes).prop_flat_map(move |nodes| {
        prop::collection::vec((0..nodes, 0..nodes), 0..=max_edges).prop_map(move |edges| Case { nodes, edges })
    })
}

/// Confirms from the input alone that `cycle` is a closed walk from its start that
/// reuses no edge, each edge leaving the node where the one before it ends: in its
/// direction only when `is_directed`, in either otherwise.
fn assert_cycle(edges: &[[NodeId; 2]], is_directed: bool, cycle: &Cycle) {
    assert!(!cycle.edges.is_empty());
    let mut used = vec![false; edges.len()];
    let mut node = cycle.start;
    for edge in &cycle.edges {
        assert!(!used[edge.index()], "edge {edge:?} is reused");
        used[edge.index()] = true;
        node = match edges[edge.index()] {
            [from, to] if from == node => to,
            [from, to] if to == node && !is_directed => from,
            _ => panic!("edge {edge:?} does not continue the cycle"),
        };
    }
    assert_eq!(node, cycle.start);
}

/// Returns the girth of `graph` after checking the witness from the input.
fn checked_girth(graph: &Graph) -> Option<usize> {
    let cycle = shortest_cycle(graph)?;
    assert_cycle(graph.edges(), false, &cycle);
    Some(cycle.edges.len())
}

/// Returns the girth of `graph` after checking the witness from the input.
fn checked_directed_girth(graph: &Digraph) -> Option<usize> {
    let cycle = shortest_directed_cycle(graph)?;
    assert_cycle(graph.edges(), true, &cycle);
    Some(cycle.edges.len())
}

fn edges(ids: &[u32]) -> Vec<EdgeId> {
    ids.iter().copied().map(EdgeId::new).collect()
}

#[test]
fn a_self_loop_is_a_cycle_of_one_edge() {
    let graph = Graph::from_edges(2, &[0, 1], &[1, 1]).unwrap();
    let digraph = Digraph::from_edges(2, &[0, 1], &[1, 1]).unwrap();

    let expected = Cycle {
        start: NodeId::new(1),
        edges: edges(&[1]),
    };
    assert_eq!(shortest_cycle(&graph), Some(expected.clone()));
    assert_eq!(shortest_directed_cycle(&digraph), Some(expected));
}

#[test]
fn parallel_edges_make_a_cycle_of_two_but_one_edge_does_not() {
    let single = Graph::from_edges(2, &[0], &[1]).unwrap();
    let parallel = Graph::from_edges(3, &[1, 0, 1], &[2, 1, 0]).unwrap();

    assert_eq!(shortest_cycle(&single), None);
    assert_eq!(checked_girth(&parallel), Some(2));
}

#[test]
fn opposite_arcs_make_a_cycle_of_two_but_parallel_arcs_do_not() {
    let parallel = Digraph::from_edges(2, &[0, 0], &[1, 1]).unwrap();
    let opposite = Digraph::from_edges(2, &[0, 1], &[1, 0]).unwrap();

    assert_eq!(shortest_directed_cycle(&parallel), None);
    assert_eq!(checked_directed_girth(&opposite), Some(2));
}

#[test]
fn an_empty_graph_has_no_cycle() {
    assert_eq!(shortest_cycle(&Graph::from_edges(0, &[], &[]).unwrap()), None);
    assert_eq!(
        shortest_directed_cycle(&Digraph::from_edges(0, &[], &[]).unwrap()),
        None
    );
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn a_small_graph_agrees_with_the_oracle(case in case(6, 9)) {
        let graph = case.graph();

        prop_assert_eq!(checked_girth(&graph), brute_force::girth(&graph));
    }

    #[test]
    fn a_small_digraph_agrees_with_the_oracle(case in case(6, 10)) {
        let digraph = case.digraph();

        prop_assert_eq!(checked_directed_girth(&digraph), brute_force::directed_girth(&digraph));
    }

    /// A forest is a random tree with some edges left out.
    #[test]
    fn a_forest_has_no_cycle(nodes in 1_u32..40, seed: u64, salt: u64) {
        let tree = random_tree(nodes, seed).unwrap();
        let kept = shuffled(tree.edges().len(), salt);
        let kept = &kept[..salt as usize % (kept.len() + 1)];
        let (sources, targets): (Vec<u32>, Vec<u32>) = kept
            .iter()
            .map(|&position| {
                let [first, second] = tree.edges()[position];
                (first.index() as u32, second.index() as u32)
            })
            .unzip();
        let forest = Graph::from_edges(nodes, &sources, &targets).unwrap();

        prop_assert_eq!(shortest_cycle(&tree), None);
        prop_assert_eq!(shortest_cycle(&forest), None);
    }

    #[test]
    fn a_dag_has_no_cycle(nodes in 1_u32..30, seed: u64, fraction in 0.0..=1.0_f64) {
        let edge_count = (fraction * f64::from(nodes * (nodes - 1) / 2)) as u32;
        let dag = random_dag(nodes, edge_count, seed).unwrap();

        prop_assert_eq!(shortest_directed_cycle(&dag), None);
    }

    #[test]
    fn permuting_the_edges_leaves_the_girth_unchanged(case in case(12, 24), salt: u64) {
        let permuted = case.permuted(salt);

        prop_assert_eq!(checked_girth(&permuted.graph()), checked_girth(&case.graph()));
        prop_assert_eq!(
            checked_directed_girth(&permuted.digraph()),
            checked_directed_girth(&case.digraph())
        );
    }
}
