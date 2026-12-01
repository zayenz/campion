//! The public behaviour of cut trees and their checks.

use campion_core::{CheckError, Solution, SolutionChecker};
use campion_graph::cut::{self, CutOutcome};
use campion_graph::cut_tree::{CutTree, CutTreeError, Instance, TreeEdge, Violation, minimum_cut_tree};
use campion_graph::flow::{self, FlowOutcome};
use campion_graph::{EdgeId, Graph, NodeId};
use campion_testkit::{property_config, shuffled};
use proptest::prelude::*;

/// The largest total of weights that `i64` accepts.
const LARGEST_TOTAL: i64 = (1 << 61) - 1;

fn node(id: u32) -> NodeId {
    NodeId::new(id)
}

fn tree_edge<C>(child: u32, parent: u32, value: C) -> TreeEdge<C> {
    TreeEdge {
        child: node(child),
        parent: node(parent),
        value,
    }
}

fn graph(node_count: u32, ends: &[(u32, u32)]) -> Graph {
    let (sources, targets): (Vec<u32>, Vec<u32>) = ends.iter().copied().unzip();
    Graph::from_edges(node_count, &sources, &targets).unwrap()
}

fn solve(graph: &Graph, weights: &[i64]) -> CutTree<i64> {
    minimum_cut_tree(&Instance::new(graph, weights).unwrap())
}

fn dinic_value(graph: &Graph, weights: &[i64], source: NodeId, sink: NodeId) -> i64 {
    let instance = flow::Instance::undirected(graph, weights, source, sink).unwrap();
    match flow::maximum_flow(&instance) {
        FlowOutcome::Optimal(found) => found.value,
        FlowOutcome::Infeasible { .. } => panic!("every weight is finite"),
    }
}

/// Adds up the edges that cross `side` straight from the input.
fn recomputed_value(graph: &Graph, weights: &[i64], side: &[bool]) -> i64 {
    let crossing = graph
        .edges()
        .iter()
        .zip(weights)
        .filter(|(ends, _)| side[ends[0].index()] != side[ends[1].index()]);
    crossing.map(|(_, weight)| weight).sum()
}

/// Returns the value of every pair of nodes according to `tree`.
fn pair_values(tree: &CutTree<i64>, nodes: u32) -> Vec<Option<i64>> {
    let pairs = (0..nodes).flat_map(|first| (0..nodes).map(move |second| (first, second)));
    pairs
        .map(|(first, second)| tree.minimum_cut(node(first), node(second)))
        .collect()
}

/// A small multigraph with self-loops and zero weights.
#[derive(Debug, Clone)]
struct Case {
    graph: Graph,
    weights: Vec<i64>,
}

impl Case {
    fn permuted(&self, salt: u64) -> Self {
        let order = shuffled(self.weights.len(), salt);
        let ends: Vec<(u32, u32)> = order
            .iter()
            .map(|&position| {
                let [first, second] = self.graph.edges()[position];
                (first.index() as u32, second.index() as u32)
            })
            .collect();
        Self {
            graph: graph(self.graph.node_count(), &ends),
            weights: order.iter().map(|&position| self.weights[position]).collect(),
        }
    }
}

fn cases() -> impl Strategy<Value = Case> {
    (2u32..=8).prop_flat_map(|nodes| {
        prop::collection::vec((0..nodes, 0..nodes, 0..=9i64), 0..=20).prop_map(move |edges| {
            let ends: Vec<(u32, u32)> = edges.iter().map(|&(first, second, _)| (first, second)).collect();
            Case {
                graph: graph(nodes, &ends),
                weights: edges.iter().map(|&(_, _, weight)| weight).collect(),
            }
        })
    })
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn every_pair_has_the_value_dinic_finds(case in cases()) {
        let tree = solve(&case.graph, &case.weights);

        for first in (0..case.graph.node_count()).map(node) {
            for second in (0..case.graph.node_count()).map(node).filter(|&second| second != first) {
                prop_assert_eq!(
                    tree.minimum_cut(first, second),
                    Some(dinic_value(&case.graph, &case.weights, first, second))
                );
            }
        }
    }

    #[test]
    fn each_tree_edge_induces_a_cut_of_its_value(case in cases()) {
        let tree = solve(&case.graph, &case.weights);

        for edge in &tree.edges {
            let side = tree.side(edge.child).unwrap();
            prop_assert!(side[edge.child.index()] && !side[edge.parent.index()]);
            prop_assert_eq!(recomputed_value(&case.graph, &case.weights, &side), edge.value);
        }
    }

    #[test]
    fn the_lightest_tree_edge_is_the_stoer_wagner_value(case in cases()) {
        let tree = solve(&case.graph, &case.weights);
        let instance = cut::Instance::new(&case.graph, &case.weights).unwrap();
        let CutOutcome::Optimal(global) = cut::global_minimum_cut(&instance) else {
            panic!("every weight is finite");
        };

        prop_assert_eq!(tree.edges.iter().map(|edge| edge.value).min(), Some(global.value));
    }

    #[test]
    fn both_checks_accept_what_the_search_returns(case in cases()) {
        let instance = Instance::new(&case.graph, &case.weights).unwrap();
        let tree = minimum_cut_tree(&instance);

        prop_assert_eq!(instance.check_minimum(&tree.edges), Ok(()));
        let claimed = Solution::new(tree.edges, tree.total).unwrap();
        prop_assert_eq!(instance.check(&claimed), Ok(()));
    }

    #[test]
    fn the_check_refuses_a_raised_value(case in cases(), position in any::<prop::sample::Index>()) {
        let instance = Instance::new(&case.graph, &case.weights).unwrap();
        let mut edges = minimum_cut_tree(&instance).edges;
        let chosen = position.index(edges.len());
        let child = edges[chosen].child;
        edges[chosen].value += 1;

        prop_assert_eq!(instance.check_minimum(&edges), Err(Violation::WrongValue { child }));
    }

    #[test]
    fn permuting_the_edges_keeps_the_total_and_every_pair(case in cases(), salt in any::<u64>()) {
        let permuted = case.permuted(salt);
        let nodes = case.graph.node_count();
        let tree = solve(&case.graph, &case.weights);
        let other = solve(&permuted.graph, &permuted.weights);

        prop_assert_eq!(tree.total, other.total);
        prop_assert_eq!(pair_values(&tree, nodes), pair_values(&other, nodes));
    }

    #[test]
    fn a_repeated_solve_returns_the_same_tree(case in cases()) {
        prop_assert_eq!(solve(&case.graph, &case.weights), solve(&case.graph, &case.weights));
    }
}

#[test]
fn a_path_is_its_own_tree() {
    let path = graph(3, &[(0, 1), (1, 2)]);

    let tree = solve(&path, &[4, 1]);

    assert_eq!(tree.edges, [tree_edge(1, 0, 4), tree_edge(2, 1, 1)]);
    assert_eq!(tree.total, 5);
}

#[test]
fn the_tree_can_differ_from_the_order_of_the_search() {
    // Node 2 is strongly tied to node 0 through the heavy edges, so a cut from node 1
    // moves it, and its own cut then takes the place of its parent.
    let graph = graph(4, &[(0, 2), (2, 1), (1, 3)]);

    let tree = solve(&graph, &[9, 2, 1]);

    assert_eq!(tree.edges, [tree_edge(1, 2, 2), tree_edge(2, 0, 9), tree_edge(3, 1, 1)]);
}

#[test]
fn a_graph_of_fewer_than_two_nodes_has_an_empty_tree() {
    for nodes in 0..2 {
        let tree = solve(&graph(nodes, &[]), &[]);

        assert_eq!(tree.edges, []);
        assert_eq!(tree.total, 0);
    }
}

#[test]
fn a_self_loop_is_inert_and_parallel_edges_add_up() {
    let graph = graph(2, &[(0, 0), (0, 1), (1, 0)]);

    let tree = solve(&graph, &[100, 2, 3]);

    assert_eq!(tree.edges, [tree_edge(1, 0, 5)]);
}

#[test]
fn zero_edges_join_the_components_of_a_disconnected_graph() {
    let graph = graph(4, &[(0, 1), (2, 3)]);

    let tree = solve(&graph, &[3, 5]);

    assert_eq!(tree.total, 8);
    assert_eq!(tree.minimum_cut(node(0), node(1)), Some(3));
    assert_eq!(tree.minimum_cut(node(1), node(2)), Some(0));
}

#[test]
fn a_pair_needs_two_known_nodes() {
    let tree = solve(&graph(2, &[(0, 1)]), &[1]);

    assert_eq!(tree.minimum_cut(node(1), node(1)), None);
    assert_eq!(tree.minimum_cut(node(0), node(2)), None);
    assert_eq!(tree.minimum_cut(node(2), node(0)), None);
    assert_eq!(tree.side(node(0)), None);
    assert_eq!(tree.side(node(2)), None);
}

#[test]
fn a_tree_can_total_twice_the_weights() {
    let triangle = graph(3, &[(0, 1), (1, 2), (2, 0)]);
    let weight = LARGEST_TOTAL / 3;
    let weights = [weight, weight, weight + 1];
    let instance = Instance::new(&triangle, &weights).unwrap();

    let tree = minimum_cut_tree(&instance);

    assert!(tree.total > LARGEST_TOTAL);
    assert_eq!(instance.check_minimum(&tree.edges), Ok(()));
}

#[test]
fn the_range_ends_where_the_module_says() {
    let pair = graph(2, &[(0, 1), (0, 0)]);

    assert!(Instance::new(&pair, &[LARGEST_TOTAL, i64::MAX - 1]).is_ok());
    assert_eq!(
        Instance::new(&pair, &[LARGEST_TOTAL + 1, 0]).unwrap_err(),
        CutTreeError::Overflow
    );
}

#[test]
fn a_negative_or_infinite_weight_is_refused() {
    let pair = graph(2, &[(0, 1), (0, 0)]);
    let invalid = CutTreeError::InvalidWeight { edge: EdgeId::new(1) };

    assert_eq!(Instance::new(&pair, &[1_i64, -1]).unwrap_err(), invalid);
    assert_eq!(Instance::new(&pair, &[1, i64::MAX]).unwrap_err(), invalid);
    assert_eq!(Instance::new(&pair, &[1.0, f64::NAN]).unwrap_err(), invalid);
    assert_eq!(Instance::new(&pair, &[1.0, f64::INFINITY]).unwrap_err(), invalid);
}

#[test]
fn weights_must_match_the_edges() {
    assert_eq!(
        Instance::new(&graph(2, &[(0, 1)]), &[1_i64, 2]).unwrap_err(),
        CutTreeError::WeightCount {
            expected: 1,
            weights: 2,
        }
    );
}

#[test]
fn f64_weights_that_are_integers_solve_exactly() {
    let path = graph(3, &[(0, 1), (1, 2)]);
    let weights = [4.0, 1.0];
    let instance = Instance::new(&path, &weights).unwrap();

    let tree = minimum_cut_tree(&instance);

    assert_eq!(tree.total, 5.0);
    assert_eq!(instance.check_minimum(&tree.edges), Ok(()));
}

#[test]
fn an_equivalent_flow_tree_is_not_a_cut_tree() {
    let path = graph(3, &[(0, 1), (1, 2)]);
    let weights = [4_i64, 1];
    let instance = Instance::new(&path, &weights).unwrap();

    // These values are right for every pair, but node 1 alone is a cut of 5.
    let star = [tree_edge(1, 0, 4), tree_edge(2, 0, 1)];

    assert_eq!(
        instance.check_minimum(&star),
        Err(Violation::WrongValue { child: node(1) })
    );
}

#[test]
fn only_the_minimum_check_refuses_a_tree_of_heavier_cuts() {
    let path = graph(3, &[(0, 1), (1, 2)]);
    let weights = [4, 1];
    let instance = Instance::new(&path, &weights).unwrap();

    // Each value is the cut its edge induces, but nodes 0 and 1 have a cut of 4.
    let star = vec![tree_edge(1, 0, 5), tree_edge(2, 0, 1)];

    assert_eq!(instance.check(&Solution::new(star.clone(), 6_i64).unwrap()), Ok(()));
    assert_eq!(
        instance.check_minimum(&star),
        Err(Violation::NotMinimum { child: node(1) })
    );
}

#[test]
fn the_check_refuses_what_is_not_a_spanning_tree() {
    let triangle = graph(3, &[(0, 1), (1, 2), (2, 0)]);
    let weights = [1_i64, 1, 1];
    let instance = Instance::new(&triangle, &weights).unwrap();

    assert_eq!(
        instance.check_minimum(&[tree_edge(1, 0, 2)]),
        Err(Violation::EdgeCount { expected: 2, edges: 1 })
    );
    assert_eq!(
        instance.check_minimum(&[tree_edge(1, 0, 2), tree_edge(2, 3, 2)]),
        Err(Violation::UnknownNode { node: node(3) })
    );
    assert_eq!(
        instance.check_minimum(&[tree_edge(1, 0, 2), tree_edge(0, 1, 2)]),
        Err(Violation::NotATree)
    );
    assert_eq!(
        instance.check_minimum(&[tree_edge(1, 1, 2), tree_edge(2, 0, 2)]),
        Err(Violation::NotATree)
    );
}

#[test]
fn the_check_refuses_a_wrong_total() {
    let path = graph(2, &[(0, 1)]);
    let weights = [3];
    let instance = Instance::new(&path, &weights).unwrap();

    let claimed = Solution::new(vec![tree_edge(1, 0, 3)], 4_i64).unwrap();

    assert_eq!(
        instance.check(&claimed),
        Err(CheckError::WrongCost {
            claimed: 4,
            recomputed: 3
        })
    );
}
