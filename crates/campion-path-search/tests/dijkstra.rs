//! Dijkstra against an enumerating oracle, and the checker against wrong claims.

use campion_core::{CheckError, Cost, Solution, SolutionChecker};
use campion_graph::{Digraph, EdgeId, Graph, NodeId};
use campion_path_search::brute_force;
use campion_path_search::dijkstra::{DijkstraWorkspace, NegativeWeight, shortest_paths};
use campion_path_search::single_source::{Instance, PathError, ShortestPaths, Violation, distance_sum};
use campion_testkit::{property_config, scrambled, shuffled};
use proptest::prelude::*;

const INFINITE: i64 = i64::MAX;

/// An edge of a test graph: its first end, its second end and its weight.
type Edge = (u32, u32, i64);

fn ends(edges: &[Edge]) -> (Vec<u32>, Vec<u32>) {
    edges.iter().map(|edge| (edge.0, edge.1)).unzip()
}

fn digraph(nodes: u32, edges: &[Edge]) -> (Digraph, Vec<i64>) {
    let (sources, targets) = ends(edges);
    let weights = edges.iter().map(|edge| edge.2).collect();
    (Digraph::from_edges(nodes, &sources, &targets).unwrap(), weights)
}

fn graph(nodes: u32, edges: &[Edge]) -> (Graph, Vec<i64>) {
    let (sources, targets) = ends(edges);
    let weights = edges.iter().map(|edge| edge.2).collect();
    (Graph::from_edges(nodes, &sources, &targets).unwrap(), weights)
}

fn parents(ids: &[Option<u32>]) -> Vec<Option<EdgeId>> {
    ids.iter().map(|id| id.map(EdgeId::new)).collect()
}

/// Converts `i64` weights or distances to `f64`, infinity included.
fn as_f64(values: &[i64]) -> Vec<f64> {
    let convert = |&value: &i64| if value == INFINITE { f64::INFINITY } else { value as f64 };
    values.iter().map(convert).collect()
}

/// A case of the property tests: edges that can be self-loops, parallel and infinite,
/// with a source.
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

/// A weight that is often zero and ties often, and one time in eight infinite.
fn small_weight() -> impl Strategy<Value = i64> {
    prop_oneof![7 => 0_i64..=3, 1 => Just(INFINITE)]
}

/// A case of up to six nodes and twelve edges, with any source.
fn any_case() -> impl Strategy<Value = Case> {
    (1..=6_u32).prop_flat_map(|nodes| {
        let edge = (0..nodes, 0..nodes, small_weight());
        (prop::collection::vec(edge, 0..=12), 0..nodes).prop_map(move |(edges, source)| Case { nodes, edges, source })
    })
}

/// Solves `instance`, compares the distances with the oracle, and confirms that the
/// checks accept the result.
fn assert_agrees_with_oracle<C: Cost + Copy>(instance: &Instance<'_, C>) -> ShortestPaths<C> {
    let paths = shortest_paths(instance).unwrap();
    assert_eq!(paths.distances, brute_force::shortest_distances(instance).unwrap());
    assert_eq!(instance.check_shortest_paths(&paths.distances, &paths.parents), Ok(()));
    let sum = distance_sum(&paths.distances).unwrap();
    assert_eq!(instance.check(&Solution::new(paths.clone(), sum).unwrap()), Ok(()));
    paths
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn any_digraph_agrees_with_the_oracle(case in any_case()) {
        let (graph, weights) = case.digraph();
        assert_agrees_with_oracle(&Instance::directed(&graph, &weights, case.source()).unwrap());
    }

    #[test]
    fn any_graph_agrees_with_the_oracle(case in any_case()) {
        let (graph, weights) = case.graph();
        assert_agrees_with_oracle(&Instance::undirected(&graph, &weights, case.source()).unwrap());
    }

    #[test]
    fn integers_on_f64_give_the_results_of_i64(case in any_case()) {
        let (graph, weights) = case.digraph();
        let exact = shortest_paths(&Instance::directed(&graph, &weights, case.source()).unwrap()).unwrap();
        let weights = as_f64(&weights);

        let rounded = assert_agrees_with_oracle(&Instance::directed(&graph, &weights, case.source()).unwrap());

        prop_assert_eq!(rounded.distances, as_f64(&exact.distances));
        prop_assert_eq!(rounded.parents, exact.parents);
    }

    #[test]
    fn rounding_on_f64_passes_its_own_check(case in any_case(), scale in prop_oneof![Just(0.1), Just(1.0 / 3.0), Just(1e-7)]) {
        let (graph, weights) = case.graph();
        let weights: Vec<f64> = as_f64(&weights).into_iter().map(|weight| weight * scale + scale / 7.0).collect();
        assert_agrees_with_oracle(&Instance::undirected(&graph, &weights, case.source()).unwrap());
    }

    #[test]
    fn permuting_the_edges_leaves_the_distances_unchanged(case in any_case(), salt: u64) {
        let order = shuffled(case.edges.len(), salt);
        let permuted: Vec<Edge> = order.iter().map(|&position| case.edges[position]).collect();
        let (graph, weights) = case.digraph();
        let (permuted_graph, permuted_weights) = digraph(case.nodes, &permuted);

        let paths = shortest_paths(&Instance::directed(&graph, &weights, case.source()).unwrap()).unwrap();
        let permuted_paths = shortest_paths(&Instance::directed(&permuted_graph, &permuted_weights, case.source()).unwrap()).unwrap();
        prop_assert_eq!(&permuted_paths.distances, &paths.distances);
        prop_assert_eq!(distance_sum(&permuted_paths.distances), distance_sum(&paths.distances));

        let fractions: Vec<f64> = as_f64(&weights).into_iter().map(|weight| weight / 3.0).collect();
        let permuted_fractions: Vec<f64> = order.iter().map(|&position| fractions[position]).collect();
        let rounded = shortest_paths(&Instance::directed(&graph, &fractions, case.source()).unwrap()).unwrap();
        let permuted_rounded =
            shortest_paths(&Instance::directed(&permuted_graph, &permuted_fractions, case.source()).unwrap()).unwrap();
        prop_assert_eq!(permuted_rounded.distances, rounded.distances);
    }

    #[test]
    fn a_reused_workspace_gives_the_result_of_a_fresh_solve(cases in prop::collection::vec(any_case(), 1..=4)) {
        let mut workspace = DijkstraWorkspace::new();
        for case in &cases {
            let (graph, weights) = case.digraph();
            let instance = Instance::directed(&graph, &weights, case.source()).unwrap();
            workspace.solve(&instance).unwrap();
            let fresh = shortest_paths(&instance).unwrap();
            prop_assert_eq!(workspace.distances(), fresh.distances.as_slice());
            prop_assert_eq!(workspace.parents(), fresh.parents.as_slice());
        }
    }

    #[test]
    fn changing_one_distance_is_refused(case in any_case(), salt: u64) {
        let (graph, weights) = case.digraph();
        let instance = Instance::directed(&graph, &weights, case.source()).unwrap();
        let ShortestPaths { mut distances, parents } = shortest_paths(&instance).unwrap();
        let node = scrambled(salt, 0) as usize % distances.len();
        let choice = scrambled(salt, 1) as usize % 3;
        let changed = if distances[node] == INFINITE {
            [0, 1, 5][choice]
        } else {
            [distances[node] + 1, distances[node] - 1, INFINITE][choice]
        };
        distances[node] = changed;

        prop_assert!(instance.check_shortest_paths(&distances, &parents).is_err());
    }
}

/// The shortest paths of the path 0 → 1 → 2 with weights 2 and 3.
fn path() -> (Digraph, Vec<i64>) {
    digraph(3, &[(0, 1, 2), (1, 2, 3)])
}

fn check(graph: &Digraph, weights: &[i64], distances: &[i64], parent_ids: &[Option<u32>]) -> Result<(), Violation> {
    let instance = Instance::directed(graph, weights, NodeId::new(0)).unwrap();
    instance.check_shortest_paths(distances, &parents(parent_ids))
}

#[test]
fn the_tree_of_fewest_arcs_is_refused_for_a_lighter_path() {
    let (graph, weights) = digraph(3, &[(0, 2, 10), (0, 1, 1), (1, 2, 1)]);

    let found = check(&graph, &weights, &[0, 1, 10], &[None, Some(1), Some(0)]);

    assert_eq!(found, Err(Violation::ShorterArc { edge: EdgeId::new(2) }));
}

#[test]
fn a_lowered_cycle_of_zero_weights_is_refused() {
    let (graph, weights) = digraph(3, &[(0, 1, 5), (1, 2, 0), (2, 1, 0)]);
    let instance = Instance::directed(&graph, &weights, NodeId::new(0)).unwrap();
    assert_eq!(shortest_paths(&instance).unwrap().distances, [0, 5, 5]);

    let found = check(&graph, &weights, &[0, 3, 3], &[None, Some(2), Some(1)]);

    assert_eq!(found, Err(Violation::ParentCycle { node: NodeId::new(1) }));
}

#[test]
fn a_cycle_of_zero_weights_passes_its_own_check() {
    let (graph, weights) = digraph(3, &[(0, 1, 5), (1, 2, 0), (2, 1, 0)]);
    assert_agrees_with_oracle(&Instance::directed(&graph, &weights, NodeId::new(0)).unwrap());
}

#[test]
fn a_raised_distance_is_refused_for_a_shorter_arc() {
    let (graph, weights) = path();

    let found = check(&graph, &weights, &[0, 2, 6], &[None, Some(0), Some(1)]);

    assert_eq!(found, Err(Violation::ShorterArc { edge: EdgeId::new(1) }));
}

#[test]
fn a_lowered_distance_is_refused_for_a_loose_parent() {
    let (graph, weights) = path();

    let found = check(&graph, &weights, &[0, 2, 4], &[None, Some(0), Some(1)]);

    let (node, edge) = (NodeId::new(2), EdgeId::new(1));
    assert_eq!(found, Err(Violation::LooseParent { node, edge }));
}

#[test]
fn a_reachable_node_claimed_unreachable_is_refused() {
    let (graph, weights) = path();

    let found = check(&graph, &weights, &[0, 2, INFINITE], &[None, Some(0), None]);

    assert_eq!(found, Err(Violation::ShorterArc { edge: EdgeId::new(1) }));
}

#[test]
fn an_unreachable_node_claimed_reachable_is_refused() {
    // Node 2 is entered only by an infinite edge.
    let (graph, weights) = digraph(3, &[(0, 1, 2), (1, 2, INFINITE)]);
    let node = NodeId::new(2);

    let without_parent = check(&graph, &weights, &[0, 2, 7], &[None, Some(0), None]);
    assert_eq!(without_parent, Err(Violation::MissingParent { node }));

    for edge in [0, 1] {
        let found = check(&graph, &weights, &[0, 2, 7], &[None, Some(0), Some(edge)]);
        let edge = EdgeId::new(edge);
        assert_eq!(found, Err(Violation::WrongParent { node, edge }));
    }
}

#[test]
fn a_heavier_parallel_edge_is_a_loose_parent() {
    let (graph, weights) = digraph(2, &[(0, 1, 2), (0, 1, 5)]);

    let found = check(&graph, &weights, &[0, 2], &[None, Some(1)]);

    let (node, edge) = (NodeId::new(1), EdgeId::new(1));
    assert_eq!(found, Err(Violation::LooseParent { node, edge }));
}

#[test]
fn an_unreachable_node_with_a_parent_is_refused() {
    let (graph, weights) = digraph(3, &[(0, 1, 2), (2, 1, 1)]);

    let found = check(&graph, &weights, &[0, 2, INFINITE], &[None, Some(0), Some(1)]);

    assert_eq!(found, Err(Violation::UnreachedParent { node: NodeId::new(2) }));
}

#[test]
fn malformed_claims_are_refused() {
    let (graph, weights) = path();
    let nodes = 3;
    let (one, two) = (NodeId::new(1), NodeId::new(2));
    type Claim = (&'static [i64], &'static [Option<u32>], Violation);
    let cases: [Claim; 7] = [
        (
            &[0, 2],
            &[None, Some(0), Some(1)],
            Violation::DistanceCount { nodes, distances: 2 },
        ),
        (
            &[0, 2, 5],
            &[None, Some(0)],
            Violation::ParentCount { nodes, parents: 2 },
        ),
        (
            &[0, -25, 5],
            &[None, Some(0), Some(1)],
            Violation::DistanceOutOfRange { node: one },
        ),
        (&[1, 2, 5], &[None, Some(0), Some(1)], Violation::SourceDistance),
        (&[0, 2, 5], &[Some(0), Some(0), Some(1)], Violation::SourceParent),
        (
            &[0, 2, 5],
            &[None, Some(0), Some(9)],
            Violation::UnknownEdge {
                node: two,
                edge: EdgeId::new(9),
            },
        ),
        (
            &[0, 2, 5],
            &[None, Some(1), Some(1)],
            Violation::WrongParent {
                node: one,
                edge: EdgeId::new(1),
            },
        ),
    ];
    for (distances, parent_ids, violation) in cases {
        assert_eq!(check(&graph, &weights, distances, parent_ids), Err(violation));
    }
}

/// Two nodes give k = 8, so with W = 2 the limit L is 8 in either direction.
#[test]
fn nan_negative_infinity_and_distances_below_the_limit_are_out_of_range() {
    let graph = Digraph::from_edges(2, &[0], &[1]).unwrap();
    let weights = [2.0];
    let instance = Instance::directed(&graph, &weights, NodeId::new(0)).unwrap();
    let parents = parents(&[None, Some(0)]);
    let node = NodeId::new(1);

    for distance in [f64::NAN, f64::NEG_INFINITY, -8.5] {
        let found = instance.check_shortest_paths(&[0.0, distance], &parents);
        assert_eq!(found, Err(Violation::DistanceOutOfRange { node }));
    }
}

/// Without the limit, the arc out of node 2 would saturate and accept any distance at its
/// head.
#[test]
fn a_distance_beyond_the_limit_is_out_of_range() {
    let (graph, weights) = digraph(3, &[(0, 1, 1), (2, 1, 1)]);

    let found = check(&graph, &weights, &[0, 1, INFINITE - 1], &[None, Some(0), None]);

    assert_eq!(found, Err(Violation::DistanceOutOfRange { node: NodeId::new(2) }));
}

#[test]
fn an_undirected_parent_enters_from_either_end() {
    // Node 1 is reached along edge 0 against its stored order.
    let (graph, weights) = graph(3, &[(1, 0, 4), (2, 1, 1)]);
    let instance = Instance::undirected(&graph, &weights, NodeId::new(0)).unwrap();

    let paths = assert_agrees_with_oracle(&instance);

    assert_eq!(paths.distances, [0, 4, 5]);
    assert_eq!(paths.parents, parents(&[None, Some(0), Some(1)]));
}

#[test]
fn the_solution_checker_recomputes_the_sum_of_the_distances() {
    let (graph, weights) = path();
    let instance = Instance::directed(&graph, &weights, NodeId::new(0)).unwrap();
    let paths = shortest_paths(&instance).unwrap();

    assert_eq!(instance.recompute_cost(&paths), Ok(7));
    let claimed = Solution::new(paths, 8).unwrap();
    assert_eq!(
        instance.check(&claimed),
        Err(CheckError::WrongCost {
            claimed: 8,
            recomputed: 7
        })
    );
}

#[test]
fn unreachable_nodes_have_infinite_distances_and_no_parents() {
    // Node 2 is entered only by an infinite edge and node 3 by nothing.
    let (graph, weights) = digraph(4, &[(0, 1, 2), (1, 2, INFINITE), (3, 0, 1)]);
    let instance = Instance::directed(&graph, &weights, NodeId::new(0)).unwrap();

    let paths = assert_agrees_with_oracle(&instance);

    assert_eq!(paths.distances, [0, 2, INFINITE, INFINITE]);
    assert_eq!(paths.parents, parents(&[None, Some(0), None, None]));
    assert_eq!(distance_sum(&paths.distances), Some(2));
}

#[test]
fn a_single_node_is_at_distance_zero() {
    let (graph, weights) = digraph(1, &[]);
    let instance = Instance::directed(&graph, &weights, NodeId::new(0)).unwrap();

    let paths = assert_agrees_with_oracle(&instance);

    assert_eq!(paths.distances, [0]);
    assert_eq!(paths.parents, [None]);
    assert_eq!(distance_sum(&paths.distances), Some(0));
}

#[test]
fn self_loops_are_inert_and_the_lightest_parallel_edge_serves() {
    let (graph, weights) = digraph(2, &[(0, 0, 0), (0, 1, 5), (0, 1, 3), (1, 1, 0), (0, 1, 3)]);
    let instance = Instance::directed(&graph, &weights, NodeId::new(0)).unwrap();

    let paths = assert_agrees_with_oracle(&instance);

    assert_eq!(paths.distances, [0, 3]);
    assert_eq!(paths.parents, parents(&[None, Some(2)]));
}

#[test]
fn entry_refuses_invalid_input_in_order() {
    let (graph, _) = path();
    let source = NodeId::new(0);
    let edge = EdgeId::new(1);

    let short = Instance::directed(&graph, &[-1_i64], NodeId::new(3)).unwrap_err();
    assert_eq!(short, PathError::WeightCount { edges: 2, weights: 1 });
    let invalid = Instance::directed(&graph, &[-1.0, f64::NAN], NodeId::new(3)).unwrap_err();
    assert_eq!(invalid, PathError::InvalidWeight { edge });
    let unknown = NodeId::new(3);
    let found = Instance::directed(&graph, &[1_i64 << 62, 1], unknown).unwrap_err();
    assert_eq!(
        found,
        PathError::UnknownSource {
            source: unknown,
            nodes: 3
        }
    );
    let overflow = Instance::directed(&graph, &[1_i64, -(1 << 59)], source).unwrap_err();
    assert_eq!(overflow, PathError::Overflow);
}

#[test]
fn dijkstra_refuses_the_first_negative_weight() {
    let (graph, _) = path();
    let edge = EdgeId::new(1);
    let mut workspace = DijkstraWorkspace::new();

    let negative = Instance::directed(&graph, &[1_i64, -1], NodeId::new(0)).unwrap();
    assert_eq!(shortest_paths(&negative), Err(NegativeWeight { edge }));
    assert_eq!(workspace.solve(&negative), Err(NegativeWeight { edge }));
    let negative = Instance::directed(&graph, &[1.0, -0.5], NodeId::new(0)).unwrap();
    assert_eq!(shortest_paths(&negative), Err(NegativeWeight { edge }));
}

#[test]
fn nan_and_negative_infinity_are_invalid_weights() {
    let (graph, _) = path();
    for weight in [f64::NAN, f64::NEG_INFINITY] {
        let found = Instance::directed(&graph, &[0.0, weight], NodeId::new(0)).unwrap_err();
        assert_eq!(found, PathError::InvalidWeight { edge: EdgeId::new(1) });
    }
}

#[test]
fn negative_zero_is_an_accepted_weight() {
    let (graph, _) = path();
    let weights = [-0.0, 1.0];
    let instance = Instance::directed(&graph, &weights, NodeId::new(0)).unwrap();

    assert_eq!(assert_agrees_with_oracle(&instance).distances, [0.0, 0.0, 1.0]);
}

#[test]
fn the_range_on_i64_ends_below_a_sixteenth_of_its_infinity_with_three_nodes() {
    let (graph, _) = path();
    let largest = (1_i64 << 59) - 1;

    let weights = [largest, largest];
    let instance = Instance::directed(&graph, &weights, NodeId::new(0)).unwrap();
    assert_eq!(shortest_paths(&instance).unwrap().distances, [0, largest, 2 * largest]);

    let refused = Instance::directed(&graph, &[0_i64, 1 << 59], NodeId::new(0)).unwrap_err();
    assert_eq!(refused, PathError::Overflow);
}

#[test]
fn the_range_on_f64_ends_at_a_sixteenth_of_its_largest_value_with_three_nodes() {
    let (graph, _) = path();
    let largest = f64::MAX / 16.0;

    assert!(Instance::directed(&graph, &[largest, largest], NodeId::new(0)).is_ok());

    let refused = Instance::directed(&graph, &[0.0, largest.next_up()], NodeId::new(0)).unwrap_err();
    assert_eq!(refused, PathError::Overflow);
}

/// Sixteen nodes give k = 64, and 64W fits for W = 2⁵⁷ − 1, so entry accepts the chain.
/// The distances reach 15W, but they add up to 120W, beyond `i64`.
#[test]
fn a_sum_of_distances_beyond_i64_is_caught_after_the_solve() {
    let weight = (1_i64 << 57) - 1;
    let chain: Vec<Edge> = (0..15).map(|node| (node, node + 1, weight)).collect();
    let (graph, weights) = digraph(16, &chain);
    let instance = Instance::directed(&graph, &weights, NodeId::new(0)).unwrap();

    let paths = shortest_paths(&instance).unwrap();

    assert_eq!(paths.distances[15], 15 * weight);
    assert_eq!(instance.check_shortest_paths(&paths.distances, &paths.parents), Ok(()));
    assert_eq!(distance_sum(&paths.distances), None);
    assert_eq!(instance.recompute_cost(&paths), Err(Violation::SumOverflow));

    let heavier = vec![1_i64 << 57; 15];
    let refused = Instance::directed(&graph, &heavier, NodeId::new(0)).unwrap_err();
    assert_eq!(refused, PathError::Overflow);
}

#[test]
fn a_sum_fits_until_it_reaches_infinity() {
    assert_eq!(distance_sum(&[3, INFINITE, 4]), Some(7));
    assert_eq!(distance_sum(&[INFINITE - 2, 1]), Some(INFINITE - 1));
    assert_eq!(distance_sum(&[INFINITE - 1, 1]), None);
    assert_eq!(distance_sum::<f64>(&[f64::MAX, f64::MAX]), None);
}

#[test]
fn lexicographic_order_does_not_bound_partial_path_sums() {
    let m = (1_i64 << 62) + 1;
    let from = [0, 1, 2, 0, 3];
    let to = [1, 2, 3, 3, 0];
    let weights = [[0, m], [0, m], [1, -m], [1, m - 1], [2, 0]].map(campion_core::Lex::new);
    let source = NodeId::new(0);
    let directed = Digraph::from_edges(4, &from, &to).unwrap();
    let undirected = Graph::from_edges(4, &from, &to).unwrap();
    assert_eq!(
        Instance::directed(&directed, &weights, source).unwrap_err(),
        PathError::VectorWeights
    );
    assert_eq!(
        Instance::undirected(&undirected, &weights, source).unwrap_err(),
        PathError::VectorWeights
    );
    assert_eq!(
        campion_path_search::all_pairs::Instance::directed(&directed, &weights).unwrap_err(),
        PathError::VectorWeights
    );
    assert_eq!(
        campion_path_search::all_pairs::Instance::undirected(&undirected, &weights).unwrap_err(),
        PathError::VectorWeights
    );
}
