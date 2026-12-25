//! Bellman-Ford against the enumerating oracle and Dijkstra, and the checks against wrong
//! claims, negative cycles among them.

use campion_core::{Cost, Solution, SolutionChecker};
use campion_graph::{Digraph, EdgeId, Graph, NodeId};
use campion_path_search::bellman_ford::{self, Rounding, ShortestPathsOutcome};
use campion_path_search::brute_force::{self, BruteForceError};
use campion_path_search::dijkstra;
use campion_path_search::single_source::{
    CycleViolation, Instance, NegativeCycle, PathError, ShortestPaths, Violation, distance_sum,
};
use campion_testkit::{property_config, scrambled, shuffled};
use proptest::prelude::*;

const INFINITE: i64 = i64::MAX;

/// An edge of a test graph: its first end, its second end and its weight.
type Edge = (u32, u32, i64);

fn digraph(nodes: u32, edges: &[Edge]) -> (Digraph, Vec<i64>) {
    let (sources, targets): (Vec<u32>, Vec<u32>) = edges.iter().map(|edge| (edge.0, edge.1)).unzip();
    let weights = edges.iter().map(|edge| edge.2).collect();
    (Digraph::from_edges(nodes, &sources, &targets).unwrap(), weights)
}

fn graph(nodes: u32, edges: &[Edge]) -> (Graph, Vec<i64>) {
    let (sources, targets): (Vec<u32>, Vec<u32>) = edges.iter().map(|edge| (edge.0, edge.1)).unzip();
    let weights = edges.iter().map(|edge| edge.2).collect();
    (Graph::from_edges(nodes, &sources, &targets).unwrap(), weights)
}

fn edges(ids: &[u32]) -> Vec<EdgeId> {
    ids.iter().copied().map(EdgeId::new).collect()
}

/// Converts `i64` weights or distances to `f64`, infinity included.
fn as_f64(values: &[i64]) -> Vec<f64> {
    let convert = |&value: &i64| if value == INFINITE { f64::INFINITY } else { value as f64 };
    values.iter().map(convert).collect()
}

/// A case of the property tests: edges that can be self-loops, parallel, negative and
/// infinite, with a source.
#[derive(Debug, Clone)]
struct Case {
    nodes: u32,
    edges: Vec<Edge>,
    source: u32,
}

impl Case {
    fn digraph(&self) -> (Digraph, Vec<i64>) {
        digraph(self.nodes, &self.edges)
    }

    fn graph(&self) -> (Graph, Vec<i64>) {
        graph(self.nodes, &self.edges)
    }

    fn source(&self) -> NodeId {
        NodeId::new(self.source)
    }
}

/// A case of up to six nodes and twelve edges, with any source and weights from
/// `weight`.
fn case(weight: impl Strategy<Value = i64> + Clone) -> impl Strategy<Value = Case> {
    (1..=6_u32).prop_flat_map(move |nodes| {
        let edge = (0..nodes, 0..nodes, weight.clone());
        (prop::collection::vec(edge, 0..=12), 0..nodes).prop_map(move |(edges, source)| Case { nodes, edges, source })
    })
}

/// A weight from −2 to 3, which ties often, and one time in eight infinite. About half
/// of the cases have a negative cycle that the source reaches.
fn signed_weight() -> impl Strategy<Value = i64> + Clone {
    prop_oneof![7 => -2_i64..=3, 1 => Just(INFINITE)]
}

/// A weight that is often zero and ties often, and one time in eight infinite.
fn non_negative_weight() -> impl Strategy<Value = i64> + Clone {
    prop_oneof![7 => 0_i64..=3, 1 => Just(INFINITE)]
}

/// Solves `instance` where rounding cannot break the result: on `i64`, or on `f64` with
/// integer weights or weights that are not negative.
fn shortest_paths<C: Cost + Copy>(instance: &Instance<'_, C>) -> ShortestPathsOutcome<C> {
    bellman_ford::shortest_paths(instance).unwrap()
}

/// Solves `instance`, compares the outcome with the oracle's, and confirms that the
/// checks accept it.
fn assert_agrees_with_oracle<C: Cost + Copy>(instance: &Instance<'_, C>) -> ShortestPathsOutcome<C> {
    let outcome = shortest_paths(instance);
    match (&outcome, brute_force::shortest_distances(instance)) {
        (ShortestPathsOutcome::Optimal(paths), Ok(distances)) => {
            assert_eq!(paths.distances, distances);
            assert_eq!(instance.check_shortest_paths(&paths.distances, &paths.parents), Ok(()));
            let sum = distance_sum(&paths.distances).unwrap();
            assert_eq!(instance.check(&Solution::new(paths.clone(), sum).unwrap()), Ok(()));
        }
        (ShortestPathsOutcome::Infeasible { cycle }, Err(BruteForceError::NegativeCycle)) => {
            assert_eq!(instance.check_negative_cycle(cycle), Ok(()));
        }
        (outcome, oracle) => panic!("Bellman-Ford found {outcome:?} and the oracle {oracle:?}"),
    }
    outcome
}

fn optimal<C: std::fmt::Debug>(outcome: ShortestPathsOutcome<C>) -> ShortestPaths<C> {
    match outcome {
        ShortestPathsOutcome::Optimal(paths) => paths,
        ShortestPathsOutcome::Infeasible { cycle } => panic!("found the negative cycle {cycle:?}"),
    }
}

fn negative_cycle<C: std::fmt::Debug>(outcome: ShortestPathsOutcome<C>) -> NegativeCycle {
    match outcome {
        ShortestPathsOutcome::Infeasible { cycle } => cycle,
        ShortestPathsOutcome::Optimal(paths) => panic!("found shortest paths {paths:?}"),
    }
}

/// The verdict of a solve, with the sum of the distances that is its cost when there are
/// shortest paths.
fn optimal_value<C: Cost + Copy>(outcome: &ShortestPathsOutcome<C>) -> Option<C> {
    match outcome {
        ShortestPathsOutcome::Optimal(paths) => Some(distance_sum(&paths.distances).unwrap()),
        ShortestPathsOutcome::Infeasible { .. } => None,
    }
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn any_signed_digraph_agrees_with_the_oracle(case in case(signed_weight())) {
        let (graph, weights) = case.digraph();
        assert_agrees_with_oracle(&Instance::directed(&graph, &weights, case.source()).unwrap());
    }

    #[test]
    fn any_signed_graph_agrees_with_the_oracle(case in case(signed_weight())) {
        let (graph, weights) = case.graph();
        assert_agrees_with_oracle(&Instance::undirected(&graph, &weights, case.source()).unwrap());
    }

    #[test]
    fn a_non_negative_digraph_agrees_with_dijkstra(case in case(non_negative_weight())) {
        let (graph, weights) = case.digraph();
        let instance = Instance::directed(&graph, &weights, case.source()).unwrap();
        let expected = dijkstra::shortest_paths(&instance).unwrap();

        let paths = optimal(shortest_paths(&instance));

        prop_assert_eq!(&paths.distances, &expected.distances);
        prop_assert_eq!(instance.check_shortest_paths(&paths.distances, &paths.parents), Ok(()));
    }

    #[test]
    fn a_non_negative_graph_with_fractions_agrees_with_dijkstra(
        case in case(non_negative_weight()),
        scale in prop_oneof![Just(0.1), Just(1.0 / 3.0), Just(1e-7)],
    ) {
        let (graph, weights) = case.graph();
        let weights: Vec<f64> = as_f64(&weights).into_iter().map(|weight| weight * scale + scale / 7.0).collect();
        let instance = Instance::undirected(&graph, &weights, case.source()).unwrap();
        let expected = dijkstra::shortest_paths(&instance).unwrap();

        let paths = optimal(shortest_paths(&instance));

        prop_assert_eq!(&paths.distances, &expected.distances);
        prop_assert_eq!(instance.check_shortest_paths(&paths.distances, &paths.parents), Ok(()));
    }

    #[test]
    fn integers_on_f64_give_the_outcome_of_i64(case in case(signed_weight())) {
        let (graph, weights) = case.digraph();
        let exact = shortest_paths(&Instance::directed(&graph, &weights, case.source()).unwrap());
        let weights = as_f64(&weights);

        let rounded = assert_agrees_with_oracle(&Instance::directed(&graph, &weights, case.source()).unwrap());

        match (exact, rounded) {
            (ShortestPathsOutcome::Optimal(exact), ShortestPathsOutcome::Optimal(rounded)) => {
                prop_assert_eq!(rounded.distances, as_f64(&exact.distances));
                prop_assert_eq!(rounded.parents, exact.parents);
            }
            (ShortestPathsOutcome::Infeasible { cycle: exact }, ShortestPathsOutcome::Infeasible { cycle: rounded }) => {
                prop_assert_eq!(rounded, exact);
            }
            (exact, rounded) => panic!("i64 gave {exact:?} and f64 {rounded:?}"),
        }
    }

    #[test]
    fn permuting_the_edges_leaves_the_optimal_value_unchanged(case in case(signed_weight()), salt: u64) {
        let order = shuffled(case.edges.len(), salt);
        let permuted: Vec<Edge> = order.iter().map(|&position| case.edges[position]).collect();
        let (graph, weights) = case.digraph();
        let (permuted_graph, permuted_weights) = digraph(case.nodes, &permuted);

        let outcome = shortest_paths(&Instance::directed(&graph, &weights, case.source()).unwrap());
        let permuted_outcome =
            shortest_paths(&Instance::directed(&permuted_graph, &permuted_weights, case.source()).unwrap());
        prop_assert_eq!(optimal_value(&permuted_outcome), optimal_value(&outcome));
        if let (ShortestPathsOutcome::Optimal(paths), ShortestPathsOutcome::Optimal(permuted_paths)) =
            (&outcome, &permuted_outcome)
        {
            prop_assert_eq!(&permuted_paths.distances, &paths.distances);
        }

        let fractions: Vec<f64> = as_f64(&weights).into_iter().map(|weight| weight / 3.0).collect();
        let permuted_fractions: Vec<f64> = order.iter().map(|&position| fractions[position]).collect();
        // Rounding can break either result, or turn one into a negative cycle.
        let rounded = bellman_ford::shortest_paths(&Instance::directed(&graph, &fractions, case.source()).unwrap());
        let permuted_rounded = bellman_ford::shortest_paths(
            &Instance::directed(&permuted_graph, &permuted_fractions, case.source()).unwrap(),
        );
        if let (Ok(ShortestPathsOutcome::Optimal(paths)), Ok(ShortestPathsOutcome::Optimal(permuted_paths))) =
            (rounded, permuted_rounded)
        {
            prop_assert_eq!(permuted_paths.distances, paths.distances);
        }
    }

    #[test]
    fn changing_one_signed_distance_is_refused(case in case(signed_weight()), salt: u64) {
        let (graph, weights) = case.digraph();
        let instance = Instance::directed(&graph, &weights, case.source()).unwrap();
        let ShortestPathsOutcome::Optimal(ShortestPaths { mut distances, parents }) = shortest_paths(&instance) else {
            return Ok(());
        };
        let node = scrambled(salt, 0) as usize % distances.len();
        let choice = scrambled(salt, 1) as usize % 3;
        let changed = if distances[node] == INFINITE {
            [0, 1, -5][choice]
        } else {
            [distances[node] + 1, distances[node] - 1, INFINITE][choice]
        };
        distances[node] = changed;

        prop_assert!(instance.check_shortest_paths(&distances, &parents).is_err());
    }

    /// Dropping an edge from a cycle, or adding one, leaves a walk that does not close.
    #[test]
    fn a_cycle_with_an_edge_dropped_is_refused(case in case(signed_weight())) {
        let (graph, weights) = case.digraph();
        let instance = Instance::directed(&graph, &weights, case.source()).unwrap();
        let ShortestPathsOutcome::Infeasible { cycle } = shortest_paths(&instance) else {
            return Ok(());
        };
        let mut shorter = cycle.clone();
        shorter.edges.pop();

        prop_assert!(instance.check_negative_cycle(&shorter).is_err());
    }
}

/// Node 1 is cheaper by way of node 2, through the negative arc back.
fn detour() -> (Digraph, Vec<i64>) {
    digraph(3, &[(0, 1, 4), (0, 2, 1), (2, 1, -2)])
}

/// The detour with an arc from node 1 back to node 2, which closes a cycle of weight −1.
fn detour_cycle() -> (Digraph, Vec<i64>) {
    digraph(3, &[(0, 1, 4), (0, 2, 1), (2, 1, -2), (1, 2, 1)])
}

fn instance<'a>(graph: &'a Digraph, weights: &'a [i64]) -> Instance<'a, i64> {
    Instance::directed(graph, weights, NodeId::new(0)).unwrap()
}

#[test]
fn a_negative_arc_gives_negative_distances_with_tight_parents() {
    let (graph, weights) = detour();

    let paths = optimal(assert_agrees_with_oracle(&instance(&graph, &weights)));

    assert_eq!(paths.distances, [0, -1, 1]);
    assert_eq!(paths.parents, [None, Some(EdgeId::new(2)), Some(EdgeId::new(1))]);
    assert_eq!(distance_sum(&paths.distances), Some(0));
}

#[test]
fn ignoring_a_negative_arc_is_refused_for_a_shorter_arc() {
    let (graph, weights) = detour();
    let instance = instance(&graph, &weights);
    let parents = [None, Some(EdgeId::new(0)), Some(EdgeId::new(1))];

    let found = instance.check_shortest_paths(&[0, 4, 1], &parents);

    assert_eq!(found, Err(Violation::ShorterArc { edge: EdgeId::new(2) }));
}

#[test]
fn a_reachable_negative_cycle_is_found_and_checked() {
    let (graph, weights) = detour_cycle();
    let instance = instance(&graph, &weights);

    let cycle = negative_cycle(assert_agrees_with_oracle(&instance));

    assert_eq!(cycle.edges.len(), 2);
    assert!(cycle.edges.contains(&EdgeId::new(2)) && cycle.edges.contains(&EdgeId::new(3)));
}

#[test]
fn distances_are_refused_when_the_source_reaches_a_negative_cycle() {
    let (graph, weights) = detour_cycle();
    let instance = instance(&graph, &weights);
    let parents = [None, Some(EdgeId::new(2)), Some(EdgeId::new(1))];

    let found = instance.check_shortest_paths(&[0, -1, 1], &parents);

    assert_eq!(found, Err(Violation::ShorterArc { edge: EdgeId::new(3) }));
}

#[test]
fn a_negative_cycle_the_source_cannot_reach_is_ignored_and_refused() {
    // Nodes 1 and 2 form a negative cycle, and only node 3 is reached from node 0.
    let (graph, weights) = digraph(4, &[(1, 2, -3), (2, 1, 1), (0, 3, 2), (1, 0, 1)]);
    let instance = instance(&graph, &weights);

    let paths = optimal(assert_agrees_with_oracle(&instance));
    assert_eq!(paths.distances, [0, INFINITE, INFINITE, 2]);

    let cycle = NegativeCycle {
        start: NodeId::new(1),
        edges: edges(&[0, 1]),
    };
    let found = instance.check_negative_cycle(&cycle);
    assert_eq!(found, Err(CycleViolation::Unreached { start: NodeId::new(1) }));
}

#[test]
fn an_undirected_negative_edge_is_a_cycle_there_and_back() {
    let (graph, weights) = graph(3, &[(0, 1, 2), (2, 1, -1)]);
    let instance = Instance::undirected(&graph, &weights, NodeId::new(0)).unwrap();

    let cycle = negative_cycle(assert_agrees_with_oracle(&instance));

    assert_eq!(cycle.edges, edges(&[1, 1]));
}

#[test]
fn a_negative_self_loop_is_a_cycle_of_one_edge() {
    let (graph, weights) = digraph(2, &[(0, 1, 2), (1, 1, -1)]);

    let cycle = negative_cycle(assert_agrees_with_oracle(&instance(&graph, &weights)));

    assert_eq!(
        cycle,
        NegativeCycle {
            start: NodeId::new(1),
            edges: edges(&[1])
        }
    );
}

#[test]
fn a_cycle_of_zero_weight_is_not_negative() {
    let (graph, weights) = digraph(3, &[(0, 1, 4), (1, 2, -2), (2, 1, 2)]);
    let instance = instance(&graph, &weights);

    let paths = optimal(assert_agrees_with_oracle(&instance));
    assert_eq!(paths.distances, [0, 4, 2]);

    let cycle = NegativeCycle {
        start: NodeId::new(1),
        edges: edges(&[1, 2]),
    };
    assert_eq!(instance.check_negative_cycle(&cycle), Err(CycleViolation::NotNegative));
}

#[test]
fn malformed_cycles_are_refused() {
    let (graph, weights) = detour_cycle();
    let instance = instance(&graph, &weights);
    let (one, two) = (NodeId::new(1), NodeId::new(2));
    let cases = [
        (one, vec![], CycleViolation::EdgeCount { nodes: 3, edges: 0 }),
        (
            one,
            edges(&[3, 2, 3, 2]),
            CycleViolation::EdgeCount { nodes: 3, edges: 4 },
        ),
        (
            NodeId::new(3),
            edges(&[3, 2]),
            CycleViolation::UnknownStart { start: NodeId::new(3) },
        ),
        (
            one,
            edges(&[3, 9]),
            CycleViolation::UnknownEdge { edge: EdgeId::new(9) },
        ),
        // Edge 2 runs from node 2 to node 1, so it cannot leave node 1.
        (
            one,
            edges(&[2, 3]),
            CycleViolation::Disconnected { edge: EdgeId::new(2) },
        ),
        (one, edges(&[3]), CycleViolation::Open { end: two }),
    ];
    for (start, edges, violation) in cases {
        let cycle = NegativeCycle { start, edges };
        assert_eq!(instance.check_negative_cycle(&cycle), Err(violation));
    }
    let closed = NegativeCycle {
        start: two,
        edges: edges(&[2, 3]),
    };
    assert_eq!(instance.check_negative_cycle(&closed), Ok(()));
}

#[test]
fn an_infinite_edge_cannot_close_a_cycle() {
    let (graph, weights) = digraph(2, &[(0, 1, -1), (1, 0, INFINITE)]);
    let instance = instance(&graph, &weights);

    let paths = optimal(assert_agrees_with_oracle(&instance));
    assert_eq!(paths.distances, [0, -1]);

    let cycle = NegativeCycle {
        start: NodeId::new(0),
        edges: edges(&[0, 1]),
    };
    let found = instance.check_negative_cycle(&cycle);
    assert_eq!(found, Err(CycleViolation::Disconnected { edge: EdgeId::new(1) }));
}

/// The cycle sits at the end of a chain whose edges come in reverse order, so each pass
/// carries the distances one arc further and the cycle shows only in the last pass.
#[test]
fn a_cycle_at_the_end_of_a_reversed_chain_is_found_in_the_last_pass() {
    let mut chain: Vec<Edge> = (0..5).rev().map(|node| (node, node + 1, 1)).collect();
    chain.extend([(5, 6, -2), (6, 5, 1)]);
    let (graph, weights) = digraph(7, &chain);

    let cycle = negative_cycle(assert_agrees_with_oracle(&instance(&graph, &weights)));

    assert_eq!(cycle.edges.len(), 2);
}

/// Two nodes give k = 8, so L = 4W. Each pass relaxes all forty parallel arcs, and each
/// lowers a distance by W, so the solve must stop once a distance falls below −L. Without
/// that stop the sums would saturate long before pass two.
#[test]
fn a_distance_below_the_limit_ends_the_solve_with_a_cycle() {
    let weight = -((1_i64 << 60) - 1);
    let parallel: Vec<Edge> = (0..20).flat_map(|_| [(0, 1, weight), (1, 0, weight)]).collect();
    let (graph, weights) = digraph(2, &parallel);
    let instance = instance(&graph, &weights);

    let cycle = negative_cycle(shortest_paths(&instance));

    assert_eq!(cycle.edges.len(), 2);
    assert_eq!(instance.check_negative_cycle(&cycle), Ok(()));

    let heavier = vec![-(1_i64 << 60); parallel.len()];
    let refused = Instance::directed(&graph, &heavier, NodeId::new(0)).unwrap_err();
    assert_eq!(refused, PathError::Overflow);
}

#[test]
fn the_range_counts_the_magnitude_of_a_negative_weight() {
    let graph = Digraph::from_edges(3, &[0, 1], &[1, 2]).unwrap();
    let lowest = -((1_i64 << 59) - 1);

    let weights = [lowest, lowest];
    let paths = optimal(shortest_paths(&instance(&graph, &weights)));
    assert_eq!(paths.distances, [0, lowest, 2 * lowest]);
    assert_eq!(distance_sum(&paths.distances), Some(3 * lowest));

    let refused = Instance::directed(&graph, &[0_i64, -(1 << 59)], NodeId::new(0)).unwrap_err();
    assert_eq!(refused, PathError::Overflow);
    let refused = Instance::directed(&graph, &[0, i64::MIN], NodeId::new(0)).unwrap_err();
    assert_eq!(refused, PathError::Overflow);
}

#[test]
fn a_sum_of_signed_distances_overflows_when_either_part_does() {
    assert_eq!(distance_sum(&[-3, INFINITE, 5]), Some(2));
    assert_eq!(distance_sum(&[-(INFINITE - 1), -1]), None);
    assert_eq!(distance_sum(&[INFINITE - 1, 1, -5]), None);
    assert_eq!(distance_sum::<f64>(&[-f64::MAX, -f64::MAX]), None);
}

#[test]
fn a_single_node_is_at_distance_zero() {
    let (graph, weights) = digraph(1, &[]);

    let paths = optimal(assert_agrees_with_oracle(&instance(&graph, &weights)));

    assert_eq!(paths.distances, [0]);
    assert_eq!(paths.parents, [None]);
}

/// Builds a digraph with `f64` weights.
fn fractional_digraph(nodes: u32, edges: &[(u32, u32, f64)]) -> (Digraph, Vec<f64>) {
    let (sources, targets): (Vec<u32>, Vec<u32>) = edges.iter().map(|edge| (edge.0, edge.1)).unzip();
    let weights = edges.iter().map(|edge| edge.2).collect();
    (Digraph::from_edges(nodes, &sources, &targets).unwrap(), weights)
}

/// A quiet pass leaves nodes 1 and 2 each other's parents: the arc back lowers node 1 from
/// 0.1 to 0.09999999999999998 around a cycle of weight zero.
#[test]
fn parents_that_rounding_leaves_in_a_cycle_give_a_rounding_error() {
    let (graph, weights) = fractional_digraph(3, &[(0, 1, 0.1), (1, 2, 0.4), (2, 1, -0.4)]);
    let instance = Instance::directed(&graph, &weights, NodeId::new(0)).unwrap();

    assert_eq!(bellman_ford::shortest_paths(&instance), Err(Rounding));
}

/// The cycle 0, 4, 1, 2, 3 is negative, but whether rounding shows it depends on the order
/// of addition: in edge order a pass lowers the source to −0.2, and from node 3 the cycle
/// sums to zero. Every order of the edges gives a checked result or `Rounding`.
#[test]
fn every_edge_order_gives_a_checked_result_or_a_rounding_error() {
    let edges = [(3, 0, -0.2), (0, 4, 1e-16), (2, 3, -1e16), (1, 2, 1e16), (4, 1, 0.0)];
    let (graph, weights) = fractional_digraph(5, &edges);
    let instance = Instance::directed(&graph, &weights, NodeId::new(0)).unwrap();
    assert_eq!(bellman_ford::shortest_paths(&instance), Err(Rounding));

    let mut infeasible = 0;
    for salt in 0..200 {
        let permuted: Vec<_> = shuffled(edges.len(), salt)
            .iter()
            .map(|&position| edges[position])
            .collect();
        let (graph, weights) = fractional_digraph(5, &permuted);
        let instance = Instance::directed(&graph, &weights, NodeId::new(0)).unwrap();
        match bellman_ford::shortest_paths(&instance) {
            Ok(ShortestPathsOutcome::Optimal(paths)) => {
                assert_eq!(instance.check_shortest_paths(&paths.distances, &paths.parents), Ok(()));
            }
            Ok(ShortestPathsOutcome::Infeasible { cycle }) => {
                assert_eq!(instance.check_negative_cycle(&cycle), Ok(()));
                infeasible += 1;
            }
            Err(Rounding) => {}
        }
    }
    assert!(infeasible > 0);
}

/// Rounding leaves the parents in a cycle through edges 4 and 3, whose weights 0.2 and −0.2
/// sum to zero, although edges 1 and 3 close a truly negative cycle.
#[test]
fn a_parent_cycle_that_fails_its_check_gives_a_rounding_error() {
    let edges = [(1, 0, 0.0), (0, 2, -0.1), (2, 1, 0.4), (2, 0, -0.2), (0, 2, 0.2)];
    let (graph, weights) = fractional_digraph(3, &edges);
    let instance = Instance::directed(&graph, &weights, NodeId::new(0)).unwrap();

    assert_eq!(bellman_ford::shortest_paths(&instance), Err(Rounding));
}
