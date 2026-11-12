//! The public behaviour of the Dulmage-Mendelsohn decomposition, against brute force.

use campion_graph::brute_force::maximum_matching_size;
use campion_graph::dulmage_mendelsohn::{Decomposition, DecompositionError, Part, decompose, decompose_from};
use campion_graph::{ArcId, EdgeId, Graph, NodeId, Sides};
use campion_testkit::{property_config, scrambled};
use proptest::collection::vec;
use proptest::prelude::*;

/// The most edges of a generated graph, few enough to enumerate every matching.
const MAX_GENERATED_EDGES: usize = 12;

fn graph(node_count: u32, ends: &[(u32, u32)]) -> Graph {
    let (sources, targets): (Vec<u32>, Vec<u32>) = ends.iter().copied().unzip();
    Graph::from_edges(node_count, &sources, &targets).unwrap()
}

/// The edges of `graph` whose ends both pass `keeps`, on the same nodes.
fn subgraph(graph: &Graph, keeps: impl Fn(NodeId) -> bool) -> Graph {
    let ends: Vec<(u32, u32)> = graph
        .edges()
        .iter()
        .filter(|ends| ends.iter().all(|&node| keeps(node)))
        .map(|&[first, second]| (first.index() as u32, second.index() as u32))
        .collect();
    self::graph(graph.node_count(), &ends)
}

fn is_self_loop(graph: &Graph, edge: EdgeId) -> bool {
    let [first, second] = graph.ends(edge);
    first == second
}

/// Every maximum matching of `graph`, as its edges in ascending order.
fn maximum_matchings(graph: &Graph) -> Vec<Vec<EdgeId>> {
    fn extend(graph: &Graph, next: u32, used: &mut Vec<bool>, chosen: &mut Vec<EdgeId>, found: &mut Vec<Vec<EdgeId>>) {
        if next == graph.edge_count() {
            found.push(chosen.clone());
            return;
        }
        extend(graph, next + 1, used, chosen, found);
        let edge = EdgeId::new(next);
        let [first, second] = graph.ends(edge);
        if first == second || used[first.index()] || used[second.index()] {
            return;
        }
        used[first.index()] = true;
        used[second.index()] = true;
        chosen.push(edge);
        extend(graph, next + 1, used, chosen, found);
        chosen.pop();
        used[first.index()] = false;
        used[second.index()] = false;
    }
    let mut matchings = Vec::new();
    let mut used = vec![false; graph.node_count() as usize];
    extend(graph, 0, &mut used, &mut Vec::new(), &mut matchings);
    let largest = matchings.iter().map(Vec::len).max().unwrap_or(0);
    matchings.retain(|matching| matching.len() == largest);
    for matching in &mut matchings {
        matching.sort();
    }
    matchings
}

fn mates_of(graph: &Graph, edges: &[EdgeId]) -> Vec<Option<ArcId>> {
    let mut mates = vec![None; graph.node_count() as usize];
    for &edge in edges {
        let [first, second] = graph.ends(edge);
        let forward = ArcId::new(2 * edge.index() as u32);
        mates[first.index()] = Some(forward);
        mates[second.index()] = Some(forward.rev());
    }
    mates
}

/// A bipartite multigraph with parallel edges, self-loops, isolated nodes and side ids
/// that interleave.
fn bipartite_multigraph() -> impl Strategy<Value = (Graph, Sides)> {
    (vec(any::<bool>(), 0..9), vec(any::<u64>(), 0..=MAX_GENERATED_EDGES)).prop_map(|(is_right, salts)| {
        let side = |right: bool| -> Vec<u32> {
            (0..is_right.len() as u32)
                .filter(|&node| is_right[node as usize] == right)
                .collect()
        };
        let (lefts, rights) = (side(false), side(true));
        let pick = |choices: &[u32], salt: u64| choices[(salt % choices.len() as u64) as usize];
        let mut ends = Vec::new();
        for (index, &salt) in salts.iter().enumerate() {
            let chooser = scrambled(salt, index);
            if chooser.is_multiple_of(8) && !is_right.is_empty() {
                let node = (salt % is_right.len() as u64) as u32;
                ends.push((node, node));
            } else if !lefts.is_empty() && !rights.is_empty() {
                let (left, right) = (pick(&lefts, salt), pick(&rights, chooser));
                ends.push(if chooser.is_multiple_of(2) {
                    (left, right)
                } else {
                    (right, left)
                });
            }
        }
        let graph = graph(is_right.len() as u32, &ends);
        let sides = Sides::new(&graph, is_right).unwrap();
        (graph, sides)
    })
}

/// The coarse parts by their definition through free nodes: a node of the side with a
/// surplus is in a part if some maximum matching leaves it free, and a node of the other
/// side if it neighbours such a node.
fn parts_by_free_nodes(graph: &Graph, sides: &Sides) -> Vec<Part> {
    let size = maximum_matching_size(graph).unwrap();
    let is_sometimes_free: Vec<bool> = (0..graph.node_count())
        .map(|removed| maximum_matching_size(&subgraph(graph, |node| node.index() as u32 != removed)).unwrap() == size)
        .collect();
    let neighbours_sometimes_free_on = |node: NodeId, right: bool| {
        graph
            .neighbours(node)
            .iter()
            .any(|&neighbour| sides.is_right(neighbour) == right && is_sometimes_free[neighbour.index()])
    };
    (0..graph.node_count())
        .map(NodeId::new)
        .map(|node| {
            let right = sides.is_right(node);
            let is_reached_from = |free_side_is_right: bool| {
                if right == free_side_is_right {
                    is_sometimes_free[node.index()]
                } else {
                    neighbours_sometimes_free_on(node, free_side_is_right)
                }
            };
            if is_reached_from(false) {
                Part::OverDetermined
            } else if is_reached_from(true) {
                Part::UnderDetermined
            } else {
                Part::Square
            }
        })
        .collect()
}

fn assert_blocks_have_perfect_matchings(graph: &Graph, decomposition: &Decomposition) {
    for block in 0..decomposition.block_count {
        let is_in_block = |node: NodeId| decomposition.blocks[node.index()] == Some(block);
        let size = (0..graph.node_count())
            .map(NodeId::new)
            .filter(|&node| is_in_block(node))
            .count();
        let matched = maximum_matching_size(&subgraph(graph, is_in_block)).unwrap();
        assert_eq!(2 * matched as usize, size, "block {block}");
    }
}

#[test]
fn a_chain_of_forced_choices_splits_into_blocks() {
    // Left 0 takes right 3 alone, so left 1 must take right 4, and left 2 right 5. The
    // edges from left 1 to right 3 and from left 2 to right 4 are in no maximum matching.
    let chain = graph(6, &[(0, 3), (1, 3), (1, 4), (2, 4), (2, 5)]);
    let sides = Sides::new(&chain, vec![false, false, false, true, true, true]).unwrap();

    let decomposition = decompose(&chain, &sides).unwrap();

    assert_eq!(decomposition.parts, [Part::Square; 6]);
    assert_eq!(decomposition.block_count, 3);
    assert_eq!(
        decomposition.blocks,
        [Some(0), Some(1), Some(2), Some(0), Some(1), Some(2)]
    );
    assert_eq!(decomposition.in_some_maximum_matching, [true, false, true, false, true]);
}

#[test]
fn surplus_nodes_on_each_side_make_the_outer_parts() {
    // Lefts 0 and 1 share right 4, rights 5 and 6 share left 2, and left 3 with right 7
    // form a square of their own. The edge from left 3 to right 4 joins two parts.
    let graph = graph(8, &[(0, 4), (1, 4), (2, 5), (2, 6), (3, 7), (3, 4)]);
    let sides = Sides::new(&graph, (0..8).map(|node| node >= 4).collect()).unwrap();

    let decomposition = decompose(&graph, &sides).unwrap();

    use Part::{OverDetermined as Over, Square, UnderDetermined as Under};
    assert_eq!(
        decomposition.parts,
        [Over, Over, Under, Square, Over, Under, Under, Square]
    );
    assert_eq!(
        decomposition.in_some_maximum_matching,
        [true, true, true, true, true, false]
    );
}

#[test]
fn self_loops_and_isolated_nodes_are_inert() {
    let graph = graph(3, &[(0, 0), (0, 1), (1, 1)]);
    let sides = Sides::new(&graph, vec![false, true, false]).unwrap();

    let decomposition = decompose(&graph, &sides).unwrap();

    assert_eq!(decomposition.parts, [Part::Square, Part::Square, Part::OverDetermined]);
    assert_eq!(decomposition.in_some_maximum_matching, [false, true, false]);
}

#[test]
fn an_invalid_matching_is_refused() {
    let path = graph(3, &[(0, 1), (1, 2)]);
    let sides = Sides::new(&path, vec![false, true, false]).unwrap();

    assert_eq!(
        decompose_from(&path, &sides, &[None]),
        Err(DecompositionError::MateCount { nodes: 3, mates: 1 })
    );
    let one_sided = [Some(ArcId::new(0)), None, None];
    assert_eq!(
        decompose_from(&path, &sides, &one_sided),
        Err(DecompositionError::InvalidMate { node: NodeId::new(0) })
    );
    let missing_arc = [Some(ArcId::new(9)), None, None];
    assert_eq!(
        decompose_from(&path, &sides, &missing_arc),
        Err(DecompositionError::InvalidMate { node: NodeId::new(0) })
    );
    let wrong_sides = Sides::new(&graph(3, &[]), vec![false, false, false]).unwrap();
    assert!(matches!(
        decompose_from(&path, &wrong_sides, &[None; 3]),
        Err(DecompositionError::Sides(_))
    ));
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn an_edge_is_in_some_maximum_matching_exactly_when_brute_force_finds_one((graph, sides) in bipartite_multigraph()) {
        let decomposition = decompose(&graph, &sides).unwrap();
        let size = maximum_matching_size(&graph).unwrap();

        for edge in (0..graph.edge_count()).map(EdgeId::new) {
            let ends = graph.ends(edge);
            let rest = subgraph(&graph, |node| !ends.contains(&node));
            let is_expected = !is_self_loop(&graph, edge) && maximum_matching_size(&rest).unwrap() + 1 == size;
            prop_assert_eq!(decomposition.in_some_maximum_matching[edge.index()], is_expected, "edge {:?}", edge);
        }
    }

    #[test]
    fn coarse_parts_follow_their_definition_and_blocks_match_perfectly((graph, sides) in bipartite_multigraph()) {
        let decomposition = decompose(&graph, &sides).unwrap();

        prop_assert_eq!(&decomposition.parts, &parts_by_free_nodes(&graph, &sides));
        for (part, block) in decomposition.parts.iter().zip(&decomposition.blocks) {
            prop_assert_eq!(*part == Part::Square, block.is_some());
        }
        assert_blocks_have_perfect_matchings(&graph, &decomposition);
    }

    #[test]
    fn every_maximum_matching_gives_the_same_decomposition((graph, sides) in bipartite_multigraph()) {
        let expected = decompose(&graph, &sides).unwrap();

        for matching in maximum_matchings(&graph) {
            let decomposition = decompose_from(&graph, &sides, &mates_of(&graph, &matching));
            prop_assert_eq!(decomposition.as_ref(), Ok(&expected), "from {:?}", matching);
        }
    }

    #[test]
    fn a_matching_short_of_maximum_is_refused((graph, sides) in bipartite_multigraph()) {
        let mut matching = maximum_matchings(&graph).swap_remove(0);
        prop_assume!(!matching.is_empty());
        matching.pop();

        let refused = decompose_from(&graph, &sides, &mates_of(&graph, &matching));
        let is_not_maximum = matches!(refused, Err(DecompositionError::NotMaximum { .. }));
        prop_assert!(is_not_maximum);
    }
}
