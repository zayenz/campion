//! The public behaviour of k-best arborescences and their oracle.

use campion_core::{Cost, Lex, SolutionChecker};
use campion_graph::arborescence::{
    ArborescenceOutcome, Instance, WeightedArborescence, k_best_arborescences, minimum_arborescence,
};
use campion_graph::brute_force::{self, BruteForceError, MAX_ARBORESCENCE_CHOICES};
use campion_graph::generators::{fill_weights, rooted_gnm};
use campion_graph::{Digraph, EdgeId, NodeId};
use campion_testkit::{property_config, scrambled, shuffled};
use proptest::prelude::*;

const ABSENT: i64 = i64::MAX;

/// More arborescences than any instance here has.
const ALL: usize = usize::MAX;

/// An arc of a test graph: its tail, its head and its weight.
type Arc = (u32, u32, i64);

fn digraph(nodes: u32, arcs: &[Arc]) -> (Digraph, Vec<i64>) {
    let sources: Vec<u32> = arcs.iter().map(|arc| arc.0).collect();
    let targets: Vec<u32> = arcs.iter().map(|arc| arc.1).collect();
    let weights = arcs.iter().map(|arc| arc.2).collect();
    (Digraph::from_edges(nodes, &sources, &targets).unwrap(), weights)
}

fn arborescence<C>(ids: &[u32], weight: C) -> WeightedArborescence<C> {
    WeightedArborescence {
        edges: ids.iter().copied().map(EdgeId::new).collect(),
        weight,
    }
}

/// Lists the `k` cheapest arborescences from node 0, which must reach every node.
fn listed_from_first(nodes: u32, arcs: &[Arc], k: usize) -> Vec<WeightedArborescence<i64>> {
    let (graph, weights) = digraph(nodes, arcs);
    let instance = Instance::new(&graph, &weights, NodeId::new(0)).unwrap();
    listed(&instance, k).expect("the root reaches every node")
}

/// Lists the `k` cheapest arborescences, or returns `None` if the root cannot reach every
/// node, after checking the witness of that.
fn listed<C: Cost + Copy>(instance: &Instance<'_, C>, k: usize) -> Option<Vec<WeightedArborescence<C>>> {
    match k_best_arborescences(instance, k) {
        ArborescenceOutcome::Optimal(listed) => Some(listed),
        ArborescenceOutcome::Infeasible { unreachable } => {
            assert_eq!(instance.check_unreachable(&unreachable), Ok(()));
            None
        }
    }
}

fn as_floats(weights: &[i64]) -> Vec<f64> {
    weights
        .iter()
        .map(|&weight| if weight == ABSENT { f64::INFINITY } else { weight as f64 })
        .collect()
}

fn weights_of<C: Copy>(listed: &[WeightedArborescence<C>]) -> Vec<C> {
    listed.iter().map(|arborescence| arborescence.weight).collect()
}

fn edges_of<C>(listed: Vec<WeightedArborescence<C>>) -> Vec<Vec<EdgeId>> {
    listed.into_iter().map(|arborescence| arborescence.edges).collect()
}

// Known lists.

/// A search that branched only on the arcs of the minimum arborescence of each part would
/// list arcs 1 and 3 first.
#[test]
fn arborescences_of_equal_weight_are_listed_by_edge_ids() {
    let (graph, weights) = digraph(3, &[(2, 1, 0), (0, 1, 1), (0, 2, 1), (1, 2, 0)]);
    let instance = Instance::new(&graph, &weights, NodeId::new(0)).unwrap();
    let ArborescenceOutcome::Optimal(minimum) = minimum_arborescence(&instance) else {
        panic!("the root reaches every node");
    };
    assert_eq!(minimum.edges, arborescence(&[1, 3], 1).edges);

    let ranked = [
        arborescence(&[0, 2], 1),
        arborescence(&[1, 3], 1),
        arborescence(&[1, 2], 2),
    ];
    assert_eq!(listed(&instance, 1).unwrap(), ranked[..1]);
    assert_eq!(listed(&instance, 9).unwrap(), ranked);
}

/// Each of the 5³ trees of the complete graph gives one arborescence from the root.
#[test]
fn asking_for_more_arborescences_than_exist_lists_each_once() {
    let arcs: Vec<Arc> = (0..5)
        .flat_map(|tail| (0..5).map(move |head| (tail, head, 0)))
        .filter(|(tail, head, _)| tail != head)
        .collect();

    let edges = edges_of(listed_from_first(5, &arcs, 126));

    assert_eq!(edges.len(), 125);
    assert!(edges.is_sorted_by(|first, second| first < second));
}

#[test]
fn arborescences_that_differ_only_in_a_parallel_arc_are_listed_apart() {
    assert_eq!(
        listed_from_first(3, &[(0, 1, 4), (1, 2, 7), (0, 1, 2), (0, 1, 4)], ALL),
        [
            arborescence(&[1, 2], 9),
            arborescence(&[0, 1], 11),
            arborescence(&[1, 3], 11)
        ]
    );
}

#[test]
fn an_unusable_arc_is_in_no_arborescence() {
    let arcs = [(0, 1, 1), (1, 1, i64::MIN), (1, 0, -9), (0, 2, ABSENT), (1, 2, 2)];
    assert_eq!(listed_from_first(3, &arcs, ALL), [arborescence(&[0, 4], 3)]);
}

#[test]
fn an_unreachable_node_is_named_whatever_k_is() {
    // Nodes 2 and 3 form a cycle that only an infinite arc enters.
    let (graph, weights) = digraph(4, &[(0, 1, 1), (1, 2, ABSENT), (2, 3, 1), (3, 2, 1)]);
    let instance = Instance::new(&graph, &weights, NodeId::new(0)).unwrap();
    for k in [0, 1, ALL] {
        assert_eq!(
            k_best_arborescences(&instance, k),
            ArborescenceOutcome::Infeasible {
                unreachable: vec![NodeId::new(2), NodeId::new(3)]
            }
        );
    }
}

#[test]
fn a_single_node_has_one_empty_arborescence() {
    assert_eq!(listed_from_first(1, &[(0, 0, 5)], ALL), [arborescence(&[], 0)]);
}

#[test]
fn asking_for_no_arborescences_gives_an_empty_list() {
    assert_eq!(listed_from_first(2, &[(0, 1, 1)], 0), []);
}

/// Three nodes accept magnitudes up to 2⁵⁷ − 1, and these arcs reach the largest dual.
#[test]
fn the_largest_weights_in_range_are_listed_with_either_sign() {
    for weight in [(1 << 57) - 1, 1 - (1 << 57)] {
        let (graph, weights) = digraph(3, &[(0, 1, weight), (0, 2, weight), (1, 2, -weight), (2, 1, -weight)]);
        let instance = Instance::new(&graph, &weights, NodeId::new(0)).unwrap();
        for k in [1, 2, ALL] {
            assert_eq!(
                listed(&instance, k),
                brute_force::k_best_arborescences(&instance, k).ok(),
                "k = {k}"
            );
        }
    }
}

#[test]
fn lexicographic_weights_are_ordered_by_every_component() {
    let graph = Digraph::from_edges(3, &[0, 0, 1, 2], &[1, 2, 2, 1]).unwrap();
    let weights = [[1, 5], [1, -5], [0, 9], [0, 2]].map(Lex::new);
    let instance = Instance::new(&graph, &weights, NodeId::new(0)).unwrap();
    assert_eq!(
        listed(&instance, ALL).unwrap(),
        [
            arborescence(&[1, 3], Lex::new([1, -3])),
            arborescence(&[0, 2], Lex::new([1, 14])),
            arborescence(&[0, 1], Lex::new([2, 0])),
        ]
    );
}

// Generated digraphs.

/// A digraph of one to six nodes with a random root, small enough for the oracle. It has
/// self-loops, parallel arcs, infinite arcs and arcs into the root.
///
/// Half of the digraphs have only two finite weights, so that many arborescences tie. Three
/// in four end with a tree from the root, which makes more of them feasible. The tree comes
/// last because a minimum solve breaks ties against the edge ids mostly when a cycle has
/// lower ids than the arcs that enter it.
fn weighted_digraph(seed: u64) -> (Digraph, Vec<i64>, NodeId) {
    let nodes = 1 + scrambled(seed, 0) % 6;
    let root = scrambled(seed, 1) % nodes;
    let weight_count = [2, 2, 4, 20][(scrambled(seed, 2) % 4) as usize];
    let any_arcs = (0..scrambled(seed, 3) % 18).map(|arc| {
        let arc = arc as usize;
        [100 + arc, 200 + arc].map(|index| scrambled(seed, index) % nodes)
    });
    let tree_size = if seed.is_multiple_of(4) { 0 } else { nodes - 1 };
    let tree_arcs = (1..=tree_size).map(|child| {
        let parent = scrambled(seed, 300 + child as usize) % child;
        [parent, child].map(|step| (root + step) % nodes)
    });
    let arcs: Vec<Arc> = any_arcs
        .chain(tree_arcs)
        .enumerate()
        .map(|(arc, [tail, head])| {
            let is_absent = scrambled(seed, 400 + arc).is_multiple_of(10);
            let weight = (scrambled(seed, 500 + arc) % weight_count) as i64 - weight_count as i64 / 2;
            (tail as u32, head as u32, if is_absent { ABSENT } else { weight })
        })
        .collect();
    let (graph, weights) = digraph(nodes as u32, &arcs);
    (graph, weights, NodeId::new(root as u32))
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn the_list_is_the_one_the_oracle_finds(seed: u64) {
        let (graph, weights, root) = weighted_digraph(seed);
        let instance = Instance::new(&graph, &weights, root).unwrap();
        let ranked = brute_force::k_best_arborescences(&instance, ALL).unwrap();
        for k in [0, 1, 2, 5, ALL] {
            let expected = (!ranked.is_empty()).then(|| ranked[..k.min(ranked.len())].to_vec());
            prop_assert_eq!(listed(&instance, k), expected, "k = {}", k);
        }
    }

    /// The sums here are exact, because the weights are small whole numbers.
    #[test]
    fn whole_float_weights_give_the_integer_list(seed: u64) {
        let (graph, weights, root) = weighted_digraph(seed);
        let float_weights = as_floats(&weights);
        let floats = listed(&Instance::new(&graph, &float_weights, root).unwrap(), 5);
        let integers = listed(&Instance::new(&graph, &weights, root).unwrap(), 5);
        let expected = integers.map(|integers| {
            integers
                .into_iter()
                .map(|arborescence| WeightedArborescence {
                    edges: arborescence.edges,
                    weight: arborescence.weight as f64,
                })
                .collect::<Vec<_>>()
        });
        prop_assert_eq!(floats, expected);
    }

    /// Rounding may disturb the order of these weights, but not which arborescences exist.
    #[test]
    fn every_arborescence_is_listed_once_despite_rounding(seed: u64) {
        let (graph, weights, root) = weighted_digraph(seed);
        let weights: Vec<f64> = as_floats(&weights).iter().map(|weight| weight / 10.0).collect();
        let instance = Instance::new(&graph, &weights, root).unwrap();
        let mut found = edges_of(listed(&instance, ALL).unwrap_or_default());
        let mut expected = edges_of(brute_force::k_best_arborescences(&instance, ALL).unwrap());
        found.sort();
        expected.sort();
        prop_assert_eq!(found, expected);
    }

    #[test]
    fn permuting_the_arcs_keeps_the_weights(seed: u64, salt: u64) {
        let (graph, weights, root) = weighted_digraph(seed);
        let arcs: Vec<Arc> = shuffled(weights.len(), salt)
            .into_iter()
            .map(|arc| {
                let [tail, head] = graph.ends(EdgeId::new(arc as u32));
                (tail.index() as u32, head.index() as u32, weights[arc])
            })
            .collect();
        let (permuted_graph, permuted_weights) = digraph(graph.node_count(), &arcs);
        let instance = Instance::new(&graph, &weights, root).unwrap();
        let permuted = Instance::new(&permuted_graph, &permuted_weights, root).unwrap();

        for k in [3, ALL] {
            prop_assert_eq!(
                listed(&permuted, k).map(|listed| weights_of(&listed)),
                listed(&instance, k).map(|listed| weights_of(&listed))
            );
        }
    }
}

/// Few digraphs make a minimum solve break a tie against the edge ids, so this takes enough
/// seeds to be sure of some, and counts the kinds of list that the properties above need.
#[test]
fn seeded_digraphs_of_every_kind_agree_with_the_oracle() {
    let (mut infeasible, mut several, mut tied, mut reordered) = (0, 0, 0, 0);
    for seed in 0..2000 {
        let (graph, weights, root) = weighted_digraph(seed);
        let instance = Instance::new(&graph, &weights, root).unwrap();
        let ArborescenceOutcome::Optimal(minimum) = minimum_arborescence(&instance) else {
            infeasible += 1;
            continue;
        };
        let ranked = brute_force::k_best_arborescences(&instance, ALL).unwrap();
        assert_eq!(listed(&instance, 3).unwrap(), ranked[..ranked.len().min(3)]);
        several += usize::from(ranked.len() > 5);
        tied += usize::from(ranked.windows(2).any(|pair| pair[0].weight == pair[1].weight));
        reordered += usize::from(ranked[0].edges != minimum.edges);
    }
    assert!(
        infeasible > 200 && several > 200 && tied > 200 && reordered > 10,
        "{infeasible} infeasible, {several} with several arborescences, {tied} tied, {reordered} reordered"
    );
}

/// This digraph has too many arborescences for the oracle, so this checks each entry alone
/// and the order between neighbours.
#[test]
fn a_larger_digraph_gets_distinct_arborescences_in_order() {
    let graph = rooted_gnm(40, 160, 7).unwrap();
    let mut weights = vec![0; graph.edge_count() as usize];
    fill_weights(&mut weights, -5..=5, 8).unwrap();
    let instance = Instance::new(&graph, &weights, NodeId::new(0)).unwrap();
    let ArborescenceOutcome::Optimal(minimum) = minimum_arborescence(&instance) else {
        panic!("the root reaches every node");
    };

    let ranked = listed(&instance, 100).unwrap();

    assert_eq!(ranked.len(), 100);
    assert_eq!(ranked[0].weight, minimum.weight);
    for arborescence in &ranked {
        assert_eq!(instance.recompute_cost(&arborescence.edges), Ok(arborescence.weight));
    }
    assert!(ranked.is_sorted_by(|first, second| (first.weight, &first.edges) < (second.weight, &second.edges)));
}

// The oracle.

#[test]
fn the_oracle_finds_known_lists() {
    // Arc 4 is parallel to arc 0. Arc 5 is infinite, 6 enters the root and 7 is a self-loop.
    // Arcs 1 and 2 form a cycle.
    let (graph, weights) = digraph(
        3,
        &[
            (0, 1, 2),
            (1, 2, 1),
            (2, 1, 1),
            (0, 2, 2),
            (0, 1, 5),
            (0, 2, ABSENT),
            (1, 0, -9),
            (2, 2, -9),
        ],
    );
    let instance = Instance::new(&graph, &weights, NodeId::new(0)).unwrap();
    let ranked = [
        arborescence(&[0, 1], 3),
        arborescence(&[2, 3], 3),
        arborescence(&[0, 3], 4),
        arborescence(&[1, 4], 6),
        arborescence(&[3, 4], 7),
    ];

    for k in [0, 1, 4] {
        assert_eq!(brute_force::k_best_arborescences(&instance, k).unwrap(), ranked[..k]);
    }
    assert_eq!(brute_force::k_best_arborescences(&instance, ALL).unwrap(), ranked);
}

#[test]
fn the_oracle_refuses_too_many_choices_and_lists_nothing_first() {
    // Two parallel arcs into each of 23 nodes make 2²³ choices.
    let nodes = 24;
    let arcs: Vec<Arc> = (1..nodes).flat_map(|node| [(0, node, 1), (0, node, 2)]).collect();
    let (graph, weights) = digraph(nodes, &arcs);
    let instance = Instance::new(&graph, &weights, NodeId::new(0)).unwrap();
    assert_eq!(
        brute_force::k_best_arborescences(&instance, 1),
        Err(BruteForceError::TooManyArborescenceChoices {
            choices: 2 * MAX_ARBORESCENCE_CHOICES
        })
    );

    // One more node, which no arc enters, rules out every arborescence.
    let (graph, weights) = digraph(nodes + 1, &arcs);
    let instance = Instance::new(&graph, &weights, NodeId::new(0)).unwrap();
    assert_eq!(brute_force::k_best_arborescences(&instance, 1), Ok(vec![]));
}
