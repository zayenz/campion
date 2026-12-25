//! Floyd-Warshall and Johnson against the enumerating oracle, against each other and
//! against repeated Bellman-Ford and Dijkstra, and the checks against wrong claims.

use campion_core::{Cost, Solution, SolutionChecker};
use campion_graph::{Digraph, EdgeId, Graph, NodeId};
use campion_path_search::all_pairs::{AllPairsError, Instance, MatrixViolation, ShortestPaths, ShortestPathsOutcome};
use campion_path_search::brute_force::{self, BruteForceError};
use campion_path_search::single_source::{self, CycleViolation, NegativeCycle, PathError, Violation, distance_sum};
use campion_path_search::{bellman_ford, dijkstra, floyd_warshall, johnson};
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

/// Converts `i64` weights or distances to `f64`, infinity included.
fn as_f64(values: &[i64]) -> Vec<f64> {
    let convert = |&value: &i64| if value == INFINITE { f64::INFINITY } else { value as f64 };
    values.iter().map(convert).collect()
}

/// A case of the property tests: edges that can be self-loops, parallel, negative and
/// infinite.
#[derive(Debug, Clone)]
struct Case {
    nodes: u32,
    edges: Vec<Edge>,
}

impl Case {
    fn digraph(&self) -> (Digraph, Vec<i64>) {
        digraph(self.nodes, &self.edges)
    }

    fn graph(&self) -> (Graph, Vec<i64>) {
        graph(self.nodes, &self.edges)
    }
}

/// A case of up to six nodes and twelve edges, with weights from `weight`.
fn case(weight: impl Strategy<Value = i64> + Clone) -> impl Strategy<Value = Case> {
    (1..=6_u32).prop_flat_map(move |nodes| {
        let edge = (0..nodes, 0..nodes, weight.clone());
        prop::collection::vec(edge, 0..=12).prop_map(move |edges| Case { nodes, edges })
    })
}

/// A weight from −2 to 3, which ties often, and one time in eight infinite.
fn signed_weight() -> impl Strategy<Value = i64> + Clone {
    prop_oneof![7 => -2_i64..=3, 1 => Just(INFINITE)]
}

/// A weight that is often zero and ties often, and one time in eight infinite.
fn non_negative_weight() -> impl Strategy<Value = i64> + Clone {
    prop_oneof![7 => 0_i64..=3, 1 => Just(INFINITE)]
}

type Solver<C> = fn(&Instance<'_, C>) -> Result<ShortestPathsOutcome<C>, AllPairsError>;

fn solvers<C: Cost + Copy>() -> [(&'static str, Solver<C>); 2] {
    [
        ("Floyd-Warshall", floyd_warshall::shortest_paths),
        ("Johnson", johnson::shortest_paths),
    ]
}

/// Asserts that a checked result holds `expected`, or a checked cycle when `expected` is
/// `None`, and that every rebuilt path adds up to its distance.
fn assert_outcome<C: Cost + Copy>(
    instance: &Instance<'_, C>,
    weights: &[C],
    outcome: &ShortestPathsOutcome<C>,
    expected: Option<&[C]>,
    name: &str,
) {
    match (outcome, expected) {
        (ShortestPathsOutcome::Optimal(paths), Some(expected)) => {
            assert_eq!(paths.distances, expected, "{name}");
            assert_eq!(instance.check_shortest_paths(&paths.distances, &paths.parents), Ok(()));
            let sum = distance_sum(&paths.distances).unwrap();
            assert_eq!(instance.check(&Solution::new(paths.clone(), sum).unwrap()), Ok(()));
            assert_paths_add_up(instance, weights, paths);
        }
        (ShortestPathsOutcome::Infeasible { cycle }, None) => {
            assert_eq!(instance.check_negative_cycle(cycle), Ok(()), "{name}");
        }
        (outcome, expected) => panic!("{name} found {outcome:?} where {expected:?} was expected"),
    }
}

/// Asserts that the path that [`Instance::path`] rebuilds for every pair adds up to the
/// reported distance, in path order, and that unreachable pairs have none.
fn assert_paths_add_up<C: Cost + Copy>(instance: &Instance<'_, C>, weights: &[C], paths: &ShortestPaths<C>) {
    let nodes = instance.node_count();
    for source in (0..nodes).map(NodeId::new) {
        for target in (0..nodes).map(NodeId::new) {
            let distance = paths.distances[source.index() * nodes as usize + target.index()];
            match instance.path(paths, source, target) {
                Some(edges) => {
                    let sum = edges.iter().fold(C::ZERO, |sum, edge| sum.plus(weights[edge.index()]));
                    assert_eq!(sum, distance);
                }
                None => assert!(distance.is_infinite()),
            }
        }
    }
}

fn digraph_oracle(graph: &Digraph, weights: &[i64]) -> Option<Vec<i64>> {
    let mut distances = Vec::new();
    for source in (0..graph.node_count()).map(NodeId::new) {
        match brute_force::shortest_distances(&single_source::Instance::directed(graph, weights, source).unwrap()) {
            Ok(row) => distances.extend(row),
            Err(BruteForceError::NegativeCycle) => return None,
            Err(error) => panic!("{error}"),
        }
    }
    Some(distances)
}

fn graph_oracle(graph: &Graph, weights: &[i64]) -> Option<Vec<i64>> {
    let mut distances = Vec::new();
    for source in (0..graph.node_count()).map(NodeId::new) {
        match brute_force::shortest_distances(&single_source::Instance::undirected(graph, weights, source).unwrap()) {
            Ok(row) => distances.extend(row),
            Err(BruteForceError::NegativeCycle) => return None,
            Err(error) => panic!("{error}"),
        }
    }
    Some(distances)
}

/// The distances from every source by Bellman-Ford, row by row, or `None` if some source
/// reaches a negative cycle.
fn repeated_bellman_ford(graph: &Digraph, weights: &[i64]) -> Option<Vec<i64>> {
    let mut distances = Vec::new();
    for source in (0..graph.node_count()).map(NodeId::new) {
        let instance = single_source::Instance::directed(graph, weights, source).unwrap();
        match bellman_ford::shortest_paths(&instance).unwrap() {
            bellman_ford::ShortestPathsOutcome::Optimal(paths) => distances.extend(paths.distances),
            bellman_ford::ShortestPathsOutcome::Infeasible { .. } => return None,
        }
    }
    Some(distances)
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
    fn any_signed_digraph_agrees_with_the_oracle_and_bellman_ford(case in case(signed_weight())) {
        let (graph, weights) = case.digraph();
        let instance = Instance::directed(&graph, &weights).unwrap();
        let expected = digraph_oracle(&graph, &weights);
        prop_assert_eq!(&repeated_bellman_ford(&graph, &weights), &expected);

        for (name, solve) in solvers() {
            assert_outcome(&instance, &weights, &solve(&instance).unwrap(), expected.as_deref(), name);
        }
    }

    #[test]
    fn any_signed_graph_agrees_with_the_oracle(case in case(signed_weight())) {
        let (graph, weights) = case.graph();
        let instance = Instance::undirected(&graph, &weights).unwrap();
        let expected = graph_oracle(&graph, &weights);

        for (name, solve) in solvers() {
            assert_outcome(&instance, &weights, &solve(&instance).unwrap(), expected.as_deref(), name);
        }
    }

    #[test]
    fn floyd_warshall_and_johnson_agree(case in case(signed_weight())) {
        let (graph, weights) = case.digraph();
        let instance = Instance::directed(&graph, &weights).unwrap();

        let floyd_warshall = floyd_warshall::shortest_paths(&instance).unwrap();
        let johnson = johnson::shortest_paths(&instance).unwrap();

        prop_assert_eq!(optimal_value(&floyd_warshall), optimal_value(&johnson));
        if let (ShortestPathsOutcome::Optimal(left), ShortestPathsOutcome::Optimal(right)) = (&floyd_warshall, &johnson) {
            prop_assert_eq!(&left.distances, &right.distances);
        }
    }

    #[test]
    fn integers_on_f64_give_the_outcome_of_i64(case in case(signed_weight())) {
        let (graph, weights) = case.digraph();
        let exact_instance = Instance::directed(&graph, &weights).unwrap();
        let rounded_weights = as_f64(&weights);
        let rounded_instance = Instance::directed(&graph, &rounded_weights).unwrap();

        for ((name, exact_solve), (_, rounded_solve)) in solvers::<i64>().into_iter().zip(solvers::<f64>()) {
            match (exact_solve(&exact_instance).unwrap(), rounded_solve(&rounded_instance).unwrap()) {
                (ShortestPathsOutcome::Optimal(exact), ShortestPathsOutcome::Optimal(rounded)) => {
                    prop_assert_eq!(rounded.distances, as_f64(&exact.distances), "{}", name);
                    prop_assert_eq!(rounded.parents, exact.parents, "{}", name);
                }
                (ShortestPathsOutcome::Infeasible { cycle: exact }, ShortestPathsOutcome::Infeasible { cycle: rounded }) => {
                    prop_assert_eq!(rounded, exact, "{}", name);
                }
                (exact, rounded) => panic!("{name}: i64 gave {exact:?} and f64 {rounded:?}"),
            }
        }
    }

    #[test]
    fn non_negative_fractions_agree_with_repeated_dijkstra(
        case in case(non_negative_weight()),
        scale in prop_oneof![Just(0.1), Just(1.0 / 3.0), Just(1e-7)],
    ) {
        let (graph, weights) = case.digraph();
        let weights: Vec<f64> = as_f64(&weights).into_iter().map(|weight| weight * scale + scale / 7.0).collect();
        let instance = Instance::directed(&graph, &weights).unwrap();
        let expected = (0..case.nodes)
            .flat_map(|source| {
                let row = single_source::Instance::directed(&graph, &weights, NodeId::new(source)).unwrap();
                dijkstra::shortest_paths(&row).unwrap().distances
            })
            .collect::<Vec<f64>>();

        // Johnson reweights nothing here, so it repeats Dijkstra and passes its check.
        let johnson = optimal(johnson::shortest_paths(&instance).unwrap());
        prop_assert_eq!(&johnson.distances, &expected);
        // Floyd-Warshall's parents can fail on rounding, but a result that passes is the
        // least sum in path order, which is Dijkstra's.
        match floyd_warshall::shortest_paths(&instance) {
            Ok(outcome) => prop_assert_eq!(&optimal(outcome).distances, &expected),
            Err(error) => prop_assert_eq!(error, AllPairsError::Rounding),
        }
    }

    #[test]
    fn signed_fractions_give_a_checked_outcome_or_a_rounding_error(case in case(signed_weight())) {
        let (graph, weights) = case.digraph();
        let weights: Vec<f64> = as_f64(&weights).into_iter().map(|weight| weight / 3.0 + 0.1).collect();
        let instance = Instance::directed(&graph, &weights).unwrap();

        for (_, solve) in solvers() {
            match solve(&instance) {
                Ok(ShortestPathsOutcome::Optimal(paths)) => {
                    prop_assert_eq!(instance.check_shortest_paths(&paths.distances, &paths.parents), Ok(()));
                    assert_paths_add_up(&instance, &weights, &paths);
                }
                Ok(ShortestPathsOutcome::Infeasible { cycle }) => {
                    prop_assert_eq!(instance.check_negative_cycle(&cycle), Ok(()));
                }
                Err(error) => prop_assert_eq!(error, AllPairsError::Rounding),
            }
        }
    }

    #[test]
    fn permuting_the_edges_leaves_the_optimal_value_unchanged(case in case(signed_weight()), salt: u64) {
        let order = shuffled(case.edges.len(), salt);
        let permuted: Vec<Edge> = order.iter().map(|&position| case.edges[position]).collect();
        let (graph, weights) = case.digraph();
        let (permuted_graph, permuted_weights) = digraph(case.nodes, &permuted);
        let instance = Instance::directed(&graph, &weights).unwrap();
        let permuted_instance = Instance::directed(&permuted_graph, &permuted_weights).unwrap();

        for (name, solve) in solvers() {
            let outcome = solve(&instance).unwrap();
            let permuted_outcome = solve(&permuted_instance).unwrap();
            prop_assert_eq!(optimal_value(&permuted_outcome), optimal_value(&outcome), "{}", name);
            if let (ShortestPathsOutcome::Optimal(paths), ShortestPathsOutcome::Optimal(permuted_paths)) =
                (&outcome, &permuted_outcome)
            {
                prop_assert_eq!(&permuted_paths.distances, &paths.distances, "{}", name);
            }
        }
    }

    #[test]
    fn changing_one_distance_or_parent_is_refused(case in case(signed_weight()), salt: u64) {
        let (graph, weights) = case.digraph();
        let instance = Instance::directed(&graph, &weights).unwrap();
        let ShortestPathsOutcome::Optimal(paths) = johnson::shortest_paths(&instance).unwrap() else {
            return Ok(());
        };
        let entry = scrambled(salt, 0) as usize % paths.distances.len();

        let mut distances = paths.distances.clone();
        let choice = scrambled(salt, 1) as usize % 3;
        distances[entry] = if distances[entry] == INFINITE {
            [0, 1, -5][choice]
        } else {
            [distances[entry] + 1, distances[entry] - 1, INFINITE][choice]
        };
        prop_assert!(instance.check_shortest_paths(&distances, &paths.parents).is_err());

        let mut parents = paths.parents.clone();
        let edge = scrambled(salt, 2) as usize % (case.edges.len() + 1);
        let changed = (edge < case.edges.len()).then(|| EdgeId::new(edge as u32));
        if parents[entry] != changed {
            parents[entry] = changed;
            let accepted = instance.check_shortest_paths(&paths.distances, &parents).is_ok();
            // Another tight parent can be as good, but it must still trace a path.
            prop_assert!(!accepted || every_path_adds_up(&instance, &weights, &paths.distances, &parents));
        }
    }
}

fn every_path_adds_up(
    instance: &Instance<'_, i64>,
    weights: &[i64],
    distances: &[i64],
    parents: &[Option<EdgeId>],
) -> bool {
    let paths = ShortestPaths {
        distances: distances.to_vec(),
        parents: parents.to_vec(),
    };
    let nodes = instance.node_count() as usize;
    (0..nodes).all(|source| {
        (0..nodes).all(|target| {
            let distance = distances[source * nodes + target];
            match instance.path(&paths, NodeId::new(source as u32), NodeId::new(target as u32)) {
                Some(edges) => edges.iter().map(|edge| weights[edge.index()]).sum::<i64>() == distance,
                None => distance == INFINITE,
            }
        })
    })
}

/// Node 1 is cheaper from node 0 by way of node 2, through the negative arc back, and
/// node 3 reaches node 0.
fn detour() -> (Digraph, Vec<i64>) {
    digraph(4, &[(0, 1, 4), (0, 2, 1), (2, 1, -2), (3, 0, 1)])
}

#[test]
fn every_pair_has_its_shortest_distance_and_a_rebuilt_path() {
    let (graph, weights) = detour();
    let instance = Instance::directed(&graph, &weights).unwrap();
    let inf = INFINITE;
    #[rustfmt::skip]
    let expected = [
        0, -1, 1, inf,
        inf, 0, inf, inf,
        inf, -2, 0, inf,
        1, 0, 2, 0,
    ];

    for (name, solve) in solvers() {
        let paths = optimal(solve(&instance).unwrap());
        assert_eq!(paths.distances, expected, "{name}");
        let edges = |ids: &[u32]| ids.iter().copied().map(EdgeId::new).collect::<Vec<_>>();
        assert_eq!(
            instance.path(&paths, NodeId::new(3), NodeId::new(1)),
            Some(edges(&[3, 1, 2]))
        );
        assert_eq!(instance.path(&paths, NodeId::new(2), NodeId::new(2)), Some(vec![]));
        assert_eq!(instance.path(&paths, NodeId::new(1), NodeId::new(0)), None);
        // The cost leaves out the pairs that cannot be reached.
        assert_eq!(instance.check(&Solution::new(paths.clone(), 1).unwrap()), Ok(()));
        assert!(instance.check(&Solution::new(paths, 0).unwrap()).is_err());
    }
}

#[test]
fn ignoring_the_negative_arc_is_refused_for_a_shorter_arc() {
    let (graph, weights) = detour();
    let instance = Instance::directed(&graph, &weights).unwrap();
    let mut paths = optimal(floyd_warshall::shortest_paths(&instance).unwrap());
    // Node 1 from node 0 by the direct arc, at distance 4.
    paths.distances[1] = 4;
    paths.parents[1] = Some(EdgeId::new(0));

    assert_eq!(
        instance.check_shortest_paths(&paths.distances, &paths.parents),
        Err(MatrixViolation::Row {
            source: NodeId::new(0),
            violation: Violation::ShorterArc { edge: EdgeId::new(2) },
        })
    );
}

#[test]
fn a_matrix_of_the_wrong_size_is_refused() {
    let (graph, weights) = detour();
    let instance = Instance::directed(&graph, &weights).unwrap();
    let paths = optimal(johnson::shortest_paths(&instance).unwrap());

    assert_eq!(
        instance.check_shortest_paths(&paths.distances[..15], &paths.parents),
        Err(MatrixViolation::DistanceCount {
            nodes: 4,
            distances: 15
        })
    );
    assert_eq!(
        instance.check_shortest_paths(&paths.distances, &paths.parents[1..]),
        Err(MatrixViolation::ParentCount { nodes: 4, parents: 15 })
    );
}

#[test]
fn a_negative_cycle_anywhere_is_found_and_checked() {
    // Nodes 1 and 2 close a cycle of weight -1, which node 0 cannot reach.
    let (graph, weights) = digraph(4, &[(1, 2, -3), (2, 1, 2), (0, 3, 1)]);
    let instance = Instance::directed(&graph, &weights).unwrap();

    for (name, solve) in solvers() {
        let cycle = negative_cycle(solve(&instance).unwrap());
        assert_eq!(instance.check_negative_cycle(&cycle), Ok(()), "{name}");
        let mut sorted = cycle.edges.clone();
        sorted.sort();
        assert_eq!(sorted, [EdgeId::new(0), EdgeId::new(1)], "{name}");
    }
}

#[test]
fn a_negative_self_loop_and_an_undirected_negative_edge_are_cycles() {
    let (loop_graph, weights) = digraph(3, &[(0, 1, 1), (2, 2, -1)]);
    let instance = Instance::directed(&loop_graph, &weights).unwrap();
    for (name, solve) in solvers() {
        let cycle = negative_cycle(solve(&instance).unwrap());
        assert_eq!(cycle.start, NodeId::new(2), "{name}");
        assert_eq!(cycle.edges, [EdgeId::new(1)], "{name}");
    }

    let (edge_graph, weights) = graph(3, &[(0, 1, 1), (1, 2, -1)]);
    let instance = Instance::undirected(&edge_graph, &weights).unwrap();
    for (name, solve) in solvers() {
        let cycle = negative_cycle(solve(&instance).unwrap());
        assert_eq!(cycle.edges, [EdgeId::new(1); 2], "{name}");
        assert_eq!(instance.check_negative_cycle(&cycle), Ok(()), "{name}");
    }
}

#[test]
fn malformed_cycles_are_refused() {
    let (graph, weights) = detour();
    let instance = Instance::directed(&graph, &weights).unwrap();
    let cycle = |start: u32, ids: &[u32]| NegativeCycle {
        start: NodeId::new(start),
        edges: ids.iter().copied().map(EdgeId::new).collect(),
    };

    assert_eq!(
        instance.check_negative_cycle(&cycle(9, &[0])),
        Err(CycleViolation::UnknownStart { start: NodeId::new(9) })
    );
    assert_eq!(
        instance.check_negative_cycle(&cycle(0, &[1, 2])),
        Err(CycleViolation::Open { end: NodeId::new(1) })
    );
}

/// Weights at the end of the range around a negative cycle would overflow if
/// Floyd-Warshall went on after the diagonal turned negative.
#[test]
fn a_negative_cycle_of_the_largest_weights_stops_in_range() {
    // With six nodes, k is 32, so k²W is finite up to W = 2⁵³ − 1.
    let weight = -(1_i64 << 53) + 1;
    let ends: Vec<Edge> = (0..6)
        .flat_map(|from| (0..6).filter(move |&to| to != from).map(move |to| (from, to, weight)))
        .collect();
    let (graph, weights) = digraph(6, &ends);
    let instance = Instance::directed(&graph, &weights).unwrap();

    for (name, solve) in solvers() {
        let cycle = negative_cycle(solve(&instance).unwrap());
        assert_eq!(instance.check_negative_cycle(&cycle), Ok(()), "{name}");
    }
}

#[test]
fn the_range_rule_needs_k_squared_w_finite() {
    // With three nodes, k is 16 and k² is 256.
    let (graph, _) = digraph(3, &[(0, 1, 0)]);
    for weight in [(1_i64 << 55) - 1, -(1_i64 << 55) + 1] {
        assert!(Instance::directed(&graph, &[weight]).is_ok(), "{weight}");
    }
    for weight in [1_i64 << 55, -(1_i64 << 55), i64::MIN] {
        assert_eq!(
            Instance::directed(&graph, &[weight]).unwrap_err(),
            PathError::Overflow,
            "{weight}"
        );
    }
    // Single sources take larger weights.
    assert!(single_source::Instance::directed(&graph, &[1_i64 << 55], NodeId::new(0)).is_ok());

    let largest = f64::MAX / 256.0;
    assert!(Instance::directed(&graph, &[largest]).is_ok());
    let above = f64::from_bits(largest.to_bits() + 1);
    assert_eq!(Instance::directed(&graph, &[above]).unwrap_err(), PathError::Overflow);
}

#[test]
fn a_sum_of_all_pairs_that_overflows_is_refused() {
    // A chain of 128 nodes, so k is 512 and k² is 2¹⁸. The weights pass the range rule,
    // but the distances add up to 349504 times the weight, beyond i64.
    let weight = (1_i64 << 45) - 1;
    let ends: Vec<Edge> = (0..127).map(|node| (node, node + 1, weight)).collect();
    let (graph, weights) = digraph(128, &ends);
    let instance = Instance::directed(&graph, &weights).unwrap();

    let paths = optimal(johnson::shortest_paths(&instance).unwrap());

    assert_eq!(distance_sum(&paths.distances), None);
    assert_eq!(instance.recompute_cost(&paths), Err(MatrixViolation::SumOverflow));
}

#[test]
fn a_graph_without_nodes_gives_empty_matrices() {
    let (graph, weights) = digraph(0, &[]);
    let instance = Instance::directed(&graph, &weights).unwrap();

    for (name, solve) in solvers() {
        let paths = optimal(solve(&instance).unwrap());
        assert!(paths.distances.is_empty() && paths.parents.is_empty(), "{name}");
        assert_eq!(instance.check_shortest_paths(&paths.distances, &paths.parents), Ok(()));
    }
}

/// The arc back lowers node 1 from 0.1 to 0.09999999999999998 around a cycle of weight
/// zero, so Floyd-Warshall leaves the parents of nodes 1 and 2 pointing at each other, and
/// Johnson's parents give node 1 a distance that the arc back undercuts.
#[test]
fn rounding_that_breaks_a_result_gives_a_rounding_error() {
    let weights = [0.1, 0.4, -0.4];
    let graph = Digraph::from_edges(3, &[0, 1, 2], &[1, 2, 1]).unwrap();
    let instance = Instance::directed(&graph, &weights).unwrap();

    for (name, solve) in solvers() {
        assert_eq!(solve(&instance), Err(AllPairsError::Rounding), "{name}");
    }
}

#[test]
fn johnson_reweights_weights_that_dijkstra_refuses() {
    // The cycle through nodes 1, 2 and 3 has weight 1, so no cycle is negative.
    let (graph, weights) = digraph(4, &[(0, 1, 5), (1, 2, -4), (0, 2, 2), (2, 3, -1), (3, 1, 6)]);
    let instance = Instance::directed(&graph, &weights).unwrap();
    let row = single_source::Instance::directed(&graph, &weights, NodeId::new(0)).unwrap();
    assert!(dijkstra::shortest_paths(&row).is_err());

    let paths = optimal(johnson::shortest_paths(&instance).unwrap());

    assert_eq!(paths.distances[..4], [0, 5, 1, 0]);
    assert_eq!(Some(paths.distances), repeated_bellman_ford(&graph, &weights));
}
