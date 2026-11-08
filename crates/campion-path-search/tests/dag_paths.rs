//! Shortest and longest paths in DAGs against the enumerating oracle and Bellman-Ford, the
//! cycles they refuse, and the check of longest paths against wrong claims.
//!
//! `random_dag` gives graphs whose edges all run from a lower id to a higher one, so the
//! cases here relabel the nodes at random and shuffle the edges. Id order is then rarely a
//! topological order, and a solve that took the nodes in id order would fail.

use campion_core::{Cost, Solution, SolutionChecker};
use campion_graph::generators::random_dag;
use campion_graph::{Digraph, EdgeId, Graph, NodeId};
use campion_path_search::bellman_ford::{self, ShortestPathsOutcome};
use campion_path_search::brute_force;
use campion_path_search::dag_paths::{longest_paths, shortest_paths};
use campion_path_search::single_source::{
    Cycle, CycleViolation, Instance, LongestPaths, PathError, ShortestPaths, Violation, distance_sum,
};
use campion_testkit::{property_config, scrambled, shuffled};
use proptest::prelude::*;

const INFINITE: i64 = i64::MAX;

/// An edge of a test graph: its source, its target and its weight.
type Edge = (u32, u32, i64);

fn digraph(nodes: u32, edges: &[Edge]) -> (Digraph, Vec<i64>) {
    let (sources, targets): (Vec<u32>, Vec<u32>) = edges.iter().map(|edge| (edge.0, edge.1)).unzip();
    let weights = edges.iter().map(|edge| edge.2).collect();
    (Digraph::from_edges(nodes, &sources, &targets).unwrap(), weights)
}

fn instance<'a>(graph: &'a Digraph, weights: &'a [i64]) -> Instance<'a, i64> {
    Instance::directed(graph, weights, NodeId::new(0)).unwrap()
}

fn edges(ids: &[u32]) -> Vec<EdgeId> {
    ids.iter().copied().map(EdgeId::new).collect()
}

/// Negates every finite weight and keeps every infinite one.
fn negated(weights: &[i64]) -> Vec<i64> {
    weights
        .iter()
        .map(|&weight| if weight == INFINITE { INFINITE } else { -weight })
        .collect()
}

/// Turns the distances of the negated weights into lengths, with `None` for infinity.
fn lengths_of_negated(distances: &[i64]) -> Vec<Option<i64>> {
    distances
        .iter()
        .map(|&distance| (distance != INFINITE).then_some(-distance))
        .collect()
}

/// Converts `i64` weights to `f64`, infinity included.
fn as_f64(values: &[i64]) -> Vec<f64> {
    let convert = |&value: &i64| if value == INFINITE { f64::INFINITY } else { value as f64 };
    values.iter().map(convert).collect()
}

/// A DAG of a property test, with its edges in random order and a source.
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

    fn source(&self) -> NodeId {
        NodeId::new(self.source)
    }
}

/// A DAG from `random_dag` of up to `max_nodes` nodes, with its nodes relabelled by a
/// random permutation, its edges shuffled, weights from `weight` and any source.
fn dag_case(max_nodes: u32, weight: impl Strategy<Value = i64> + Clone) -> impl Strategy<Value = Case> {
    (1..=max_nodes).prop_flat_map(move |nodes| {
        let pairs = nodes * (nodes - 1) / 2;
        let weight = weight.clone();
        (0..=pairs, any::<u64>(), any::<u64>(), 0..nodes).prop_flat_map(move |(edge_count, seed, salt, source)| {
            let weights = prop::collection::vec(weight.clone(), edge_count as usize);
            weights.prop_map(move |weights| {
                let graph = random_dag(nodes, edge_count, seed).unwrap();
                let labels = shuffled(nodes as usize, salt);
                let order = shuffled(graph.edge_count() as usize, salt.wrapping_add(1));
                let edges = order
                    .iter()
                    .map(|&position| {
                        let [from, to] = graph.edges()[position];
                        (
                            labels[from.index()] as u32,
                            labels[to.index()] as u32,
                            weights[position],
                        )
                    })
                    .collect();
                Case { nodes, edges, source }
            })
        })
    })
}

/// A weight from −3 to 3, which ties often, and one time in eight infinite.
fn signed_weight() -> impl Strategy<Value = i64> + Clone {
    prop_oneof![7 => -3_i64..=3, 1 => Just(INFINITE)]
}

/// Solves both ways, confirms that the checks accept both results, and returns them.
fn solve_and_check<C: Cost>(instance: &Instance<'_, C>) -> (ShortestPaths<C>, LongestPaths<C>) {
    let shortest = shortest_paths(instance).unwrap();
    assert_eq!(
        instance.check_shortest_paths(&shortest.distances, &shortest.parents),
        Ok(())
    );
    let sum = distance_sum(&shortest.distances).unwrap();
    assert_eq!(instance.check(&Solution::new(shortest.clone(), sum).unwrap()), Ok(()));
    let longest = longest_paths(instance).unwrap();
    assert_eq!(instance.check_longest_paths(&longest.lengths, &longest.parents), Ok(()));
    (shortest, longest)
}

/// Returns the Bellman-Ford distances of `weights`, which must give no negative cycle.
fn bellman_ford_distances(graph: &Digraph, weights: &[i64], source: NodeId) -> Vec<i64> {
    let instance = Instance::directed(graph, weights, source).unwrap();
    match bellman_ford::shortest_paths(&instance).unwrap() {
        ShortestPathsOutcome::Optimal(paths) => paths.distances,
        ShortestPathsOutcome::Infeasible { cycle } => panic!("a DAG has the negative cycle {cycle:?}"),
    }
}

/// Confirms from the input alone that `cycle` is a closed walk of edges of finite weight,
/// each leaving the node where the one before it ends.
fn assert_real_cycle(graph: &Digraph, weights: &[i64], cycle: &Cycle) {
    assert!(!cycle.edges.is_empty());
    let mut node = cycle.start;
    for edge in &cycle.edges {
        let [from, to] = graph.edges()[edge.index()];
        assert_eq!(from, node, "edge {edge:?} does not continue the cycle");
        assert_ne!(weights[edge.index()], INFINITE);
        node = to;
    }
    assert_eq!(node, cycle.start);
}

/// Returns whether the edges of finite weight close a cycle, self-loops included, by
/// removing nodes with no entering edge until none is left or every node has one.
fn has_cycle(nodes: u32, edges: &[Edge]) -> bool {
    let finite: Vec<&Edge> = edges.iter().filter(|edge| edge.2 != INFINITE).collect();
    let mut is_removed = vec![false; nodes as usize];
    loop {
        let entered = |node: u32| finite.iter().any(|edge| edge.1 == node && !is_removed[edge.0 as usize]);
        let Some(node) = (0..nodes).find(|&node| !is_removed[node as usize] && !entered(node)) else {
            return is_removed.iter().any(|&removed| !removed);
        };
        is_removed[node as usize] = true;
    }
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn a_small_dag_agrees_with_the_oracle(case in dag_case(7, signed_weight())) {
        let (graph, weights) = case.digraph();
        let instance = Instance::directed(&graph, &weights, case.source()).unwrap();

        let (shortest, longest) = solve_and_check(&instance);

        prop_assert_eq!(shortest.distances, brute_force::shortest_distances(&instance).unwrap());
        let negated_weights = negated(&weights);
        let negated = Instance::directed(&graph, &negated_weights, case.source()).unwrap();
        let oracle = brute_force::shortest_distances(&negated).unwrap();
        prop_assert_eq!(longest.lengths, lengths_of_negated(&oracle));
    }

    /// Longest paths agree with Bellman-Ford on the negated weights, which is the
    /// cross-check of the brief.
    #[test]
    fn a_larger_dag_agrees_with_bellman_ford(case in dag_case(40, signed_weight())) {
        let (graph, weights) = case.digraph();
        let instance = Instance::directed(&graph, &weights, case.source()).unwrap();

        let (shortest, longest) = solve_and_check(&instance);

        prop_assert_eq!(shortest.distances, bellman_ford_distances(&graph, &weights, case.source()));
        let negated_distances = bellman_ford_distances(&graph, &negated(&weights), case.source());
        prop_assert_eq!(longest.lengths, lengths_of_negated(&negated_distances));
    }

    #[test]
    fn permuting_the_edges_leaves_the_optimal_value_unchanged(case in dag_case(20, signed_weight()), salt: u64) {
        let order = shuffled(case.edges.len(), salt);
        let permuted: Vec<Edge> = order.iter().map(|&position| case.edges[position]).collect();
        let (graph, weights) = case.digraph();
        let (permuted_graph, permuted_weights) = digraph(case.nodes, &permuted);
        let instance = Instance::directed(&graph, &weights, case.source()).unwrap();
        let permuted_instance = Instance::directed(&permuted_graph, &permuted_weights, case.source()).unwrap();

        let shortest = shortest_paths(&instance).unwrap();
        let permuted_shortest = shortest_paths(&permuted_instance).unwrap();
        prop_assert_eq!(distance_sum(&permuted_shortest.distances), distance_sum(&shortest.distances));
        prop_assert_eq!(permuted_shortest.distances, shortest.distances);

        let longest = longest_paths(&instance).unwrap();
        let permuted_longest = longest_paths(&permuted_instance).unwrap();
        prop_assert_eq!(permuted_longest.lengths, longest.lengths);
    }

    #[test]
    fn integers_on_f64_give_the_results_of_i64(case in dag_case(20, signed_weight())) {
        let (graph, weights) = case.digraph();
        let (exact_shortest, exact_longest) =
            solve_and_check(&Instance::directed(&graph, &weights, case.source()).unwrap());
        let weights = as_f64(&weights);

        let (shortest, longest) = solve_and_check(&Instance::directed(&graph, &weights, case.source()).unwrap());

        prop_assert_eq!(shortest.distances, as_f64(&exact_shortest.distances));
        let exact_lengths: Vec<Option<f64>> =
            exact_longest.lengths.iter().map(|length| length.map(|length| length as f64)).collect();
        prop_assert_eq!(longest.lengths, exact_lengths);
    }

    /// Fractions round, and every result still passes its check, which the solve does not
    /// run.
    #[test]
    fn fractions_give_results_that_pass_their_checks(
        case in dag_case(20, signed_weight()),
        scale in prop_oneof![Just(0.1), Just(1.0 / 3.0), Just(1e-7)],
    ) {
        let (graph, weights) = case.digraph();
        let weights: Vec<f64> = as_f64(&weights).into_iter().map(|weight| weight * scale + scale / 7.0).collect();

        solve_and_check(&Instance::directed(&graph, &weights, case.source()).unwrap());
    }

    #[test]
    fn changing_one_length_is_refused(case in dag_case(10, signed_weight()), salt: u64) {
        let (graph, weights) = case.digraph();
        let instance = Instance::directed(&graph, &weights, case.source()).unwrap();
        let LongestPaths { mut lengths, parents } = longest_paths(&instance).unwrap();
        let node = scrambled(salt, 0) as usize % lengths.len();
        let choice = scrambled(salt, 1) as usize % 3;
        lengths[node] = match lengths[node] {
            None => [Some(0), Some(1), Some(-5)][choice],
            Some(length) => [Some(length + 1), Some(length - 1), None][choice],
        };

        prop_assert!(instance.check_longest_paths(&lengths, &parents).is_err());
    }

    /// Any digraph, cyclic or not: a refused graph has the cycle it names, and an accepted
    /// one has no cycle and the distances of Bellman-Ford.
    #[test]
    fn a_cycle_is_refused_with_a_real_cycle(
        nodes in 1..=6_u32,
        raw_edges in prop::collection::vec((0..6_u32, 0..6_u32, signed_weight()), 0..=10),
    ) {
        let edges: Vec<Edge> = raw_edges.into_iter().map(|(from, to, weight)| (from % nodes, to % nodes, weight)).collect();
        let (graph, weights) = digraph(nodes, &edges);
        let instance = instance(&graph, &weights);

        match (shortest_paths(&instance), longest_paths(&instance)) {
            (Err(cycle), Err(longest_cycle)) => {
                prop_assert!(has_cycle(nodes, &edges));
                assert_real_cycle(&graph, &weights, &cycle);
                prop_assert_eq!(instance.check_cycle(&cycle), Ok(()));
                prop_assert_eq!(longest_cycle, cycle);
            }
            (Ok(shortest), Ok(_)) => {
                prop_assert!(!has_cycle(nodes, &edges));
                prop_assert_eq!(shortest.distances, bellman_ford_distances(&graph, &weights, NodeId::new(0)));
            }
            (shortest, longest) => panic!("the solves disagree: {shortest:?} and {longest:?}"),
        }
    }
}

/// Node 2 comes between nodes 0 and 1 in every topological order, so id order is not one.
/// A solve that took the nodes in id order would carry node 1's first distance, 5, on to
/// node 3 before the negative arc from node 2 lowers it to -1.
#[test]
fn the_nodes_are_taken_in_topological_order_not_id_order() {
    let (graph, weights) = digraph(5, &[(1, 3, 1), (0, 2, 1), (2, 1, -2), (0, 1, 5), (4, 0, 1)]);

    let (shortest, longest) = solve_and_check(&instance(&graph, &weights));

    assert_eq!(shortest.distances, [0, -1, 1, 0, INFINITE]);
    let parents = |ids: [Option<u32>; 5]| ids.map(|id| id.map(EdgeId::new));
    assert_eq!(shortest.parents, parents([None, Some(2), Some(1), Some(0), None]));
    assert_eq!(longest.lengths, [Some(0), Some(5), Some(1), Some(6), None]);
    assert_eq!(longest.parents, parents([None, Some(3), Some(1), Some(0), None]));
}

#[test]
fn shortest_distances_are_refused_as_longest_lengths() {
    let (graph, weights) = digraph(3, &[(0, 1, 1), (1, 2, 1), (0, 2, 1)]);
    let instance = instance(&graph, &weights);
    let parents = [None, Some(EdgeId::new(0)), Some(EdgeId::new(2))];

    let found = instance.check_longest_paths(&[Some(0), Some(1), Some(1)], &parents);

    assert_eq!(found, Err(Violation::LongerArc { edge: EdgeId::new(1) }));
}

#[test]
fn a_reachable_node_claimed_unreached_is_refused() {
    let (graph, weights) = digraph(2, &[(0, 1, 4)]);
    let instance = instance(&graph, &weights);

    let found = instance.check_longest_paths(&[Some(0), None], &[None, None]);

    assert_eq!(found, Err(Violation::LongerArc { edge: EdgeId::new(0) }));
}

/// `i64::MIN` has no negation in `i64`, and saturating it would turn it into infinity,
/// which would claim the node unreached. The check refuses it before negating.
#[test]
fn a_length_out_of_range_is_refused_before_negation() {
    let (graph, weights) = digraph(2, &[(0, 1, 4)]);
    let instance = instance(&graph, &weights);
    let parents = [None, Some(EdgeId::new(0))];

    for length in [i64::MIN, INFINITE, 1 << 40] {
        let found = instance.check_longest_paths(&[Some(0), Some(length)], &parents);
        assert_eq!(found, Err(Violation::DistanceOutOfRange { node: NodeId::new(1) }));
    }
    let found = instance.check_longest_paths(&[Some(0), Some(4)], &parents);
    assert_eq!(found, Ok(()));
    let nan = Instance::directed(&graph, &[4.0], NodeId::new(0)).unwrap();
    let found = nan.check_longest_paths(&[Some(0.0), Some(f64::NAN)], &parents);
    assert_eq!(found, Err(Violation::DistanceOutOfRange { node: NodeId::new(1) }));
}

#[test]
fn malformed_longest_paths_are_refused() {
    let (graph, weights) = digraph(2, &[(0, 1, 4)]);
    let instance = instance(&graph, &weights);

    let found = instance.check_longest_paths(&[Some(0)], &[None, None]);
    assert_eq!(found, Err(Violation::DistanceCount { nodes: 2, distances: 1 }));
    let found = instance.check_longest_paths(&[Some(1), Some(5)], &[None, Some(EdgeId::new(0))]);
    assert_eq!(found, Err(Violation::SourceDistance));
    let found = instance.check_longest_paths(&[Some(0), Some(4)], &[None, None]);
    assert_eq!(found, Err(Violation::MissingParent { node: NodeId::new(1) }));
}

#[test]
fn a_three_arc_cycle_is_refused_and_checked() {
    let (graph, weights) = digraph(4, &[(0, 1, 1), (1, 2, 1), (2, 3, 1), (3, 1, 1)]);
    let instance = instance(&graph, &weights);

    let cycle = shortest_paths(&instance).unwrap_err();

    assert_real_cycle(&graph, &weights, &cycle);
    assert_eq!(cycle.edges.len(), 3);
    assert_eq!(instance.check_cycle(&cycle), Ok(()));
    assert_eq!(longest_paths(&instance).unwrap_err(), cycle);
}

/// The source does not reach the cycle, and the graph is refused all the same.
#[test]
fn a_cycle_the_source_cannot_reach_is_refused() {
    let (graph, weights) = digraph(3, &[(1, 2, 1), (2, 1, 1)]);
    let instance = instance(&graph, &weights);

    let cycle = shortest_paths(&instance).unwrap_err();

    assert_real_cycle(&graph, &weights, &cycle);
    assert_eq!(instance.check_cycle(&cycle), Ok(()));
}

#[test]
fn an_infinite_edge_closes_no_cycle() {
    let (graph, weights) = digraph(3, &[(0, 1, 2), (1, 2, 3), (2, 0, INFINITE), (2, 2, INFINITE)]);

    let (shortest, longest) = solve_and_check(&instance(&graph, &weights));

    assert_eq!(shortest.distances, [0, 2, 5]);
    assert_eq!(longest.lengths, [Some(0), Some(2), Some(5)]);
    let cycle = Cycle {
        start: NodeId::new(0),
        edges: edges(&[0, 1, 2]),
    };
    let found = instance(&graph, &weights).check_cycle(&cycle);
    assert_eq!(found, Err(CycleViolation::Disconnected { edge: EdgeId::new(2) }));
}

#[test]
fn a_self_loop_is_a_cycle_of_one_edge() {
    for weight in [0, 2, -2] {
        let (graph, weights) = digraph(3, &[(0, 1, 1), (2, 2, weight), (1, 1, weight)]);
        let instance = instance(&graph, &weights);

        let cycle = shortest_paths(&instance).unwrap_err();

        assert_eq!(
            cycle,
            Cycle {
                start: NodeId::new(2),
                edges: edges(&[1])
            }
        );
        assert_eq!(instance.check_cycle(&cycle), Ok(()));
    }
}

#[test]
fn an_undirected_edge_is_a_cycle_there_and_back() {
    let graph = Graph::from_edges(3, &[0, 2], &[1, 1]).unwrap();
    let weights = [INFINITE, 3];
    let instance = Instance::undirected(&graph, &weights, NodeId::new(0)).unwrap();

    let cycle = longest_paths(&instance).unwrap_err();

    assert_eq!(
        cycle,
        Cycle {
            start: NodeId::new(2),
            edges: edges(&[1, 1])
        }
    );
    assert_eq!(instance.check_cycle(&cycle), Ok(()));

    let absent = [INFINITE, INFINITE];
    let instance = Instance::undirected(&graph, &absent, NodeId::new(0)).unwrap();
    let (shortest, longest) = solve_and_check(&instance);
    assert_eq!(shortest.distances, [0, INFINITE, INFINITE]);
    assert_eq!(longest.lengths, [Some(0), None, None]);
}

#[test]
fn malformed_cycles_are_refused() {
    let (graph, weights) = digraph(3, &[(0, 1, 1), (1, 2, 1), (2, 1, 1)]);
    let instance = instance(&graph, &weights);
    let cases = [
        (1, vec![], CycleViolation::EdgeCount { nodes: 3, edges: 0 }),
        (
            1,
            edges(&[1, 2, 1, 2]),
            CycleViolation::EdgeCount { nodes: 3, edges: 4 },
        ),
        (
            3,
            edges(&[1, 2]),
            CycleViolation::UnknownStart { start: NodeId::new(3) },
        ),
        (1, edges(&[1, 9]), CycleViolation::UnknownEdge { edge: EdgeId::new(9) }),
        (1, edges(&[2, 1]), CycleViolation::Disconnected { edge: EdgeId::new(2) }),
        (1, edges(&[1]), CycleViolation::Open { end: NodeId::new(2) }),
    ];
    for (start, edges, violation) in cases {
        let cycle = Cycle {
            start: NodeId::new(start),
            edges,
        };
        assert_eq!(instance.check_cycle(&cycle), Err(violation));
    }
}

#[test]
fn weights_that_could_overflow_are_refused() {
    let graph = Digraph::from_edges(3, &[0, 1], &[1, 2]).unwrap();
    let largest = (1_i64 << 59) - 1;

    for weights in [[largest, largest], [-largest, -largest]] {
        let instance = instance(&graph, &weights);
        let (shortest, longest) = solve_and_check(&instance);
        assert_eq!(shortest.distances, [0, weights[0], 2 * weights[0]]);
        assert_eq!(longest.lengths, [Some(0), Some(weights[0]), Some(2 * weights[0])]);
    }
    for weight in [1 << 59, -(1 << 59), i64::MIN] {
        let refused = Instance::directed(&graph, &[0, weight], NodeId::new(0)).unwrap_err();
        assert_eq!(refused, PathError::Overflow);
    }
}

#[test]
fn a_single_node_has_length_zero() {
    let (graph, weights) = digraph(1, &[]);

    let (shortest, longest) = solve_and_check(&instance(&graph, &weights));

    assert_eq!(shortest.distances, [0]);
    assert_eq!(longest.lengths, [Some(0)]);
    assert_eq!(longest.parents, [None]);
}
