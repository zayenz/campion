//! Bridges, cut vertices, blocks and 2-edge-connected components against the
//! brute-force oracles, and their checker against wrong claims.

use std::collections::BTreeSet;

use campion_graph::biconnectivity::{Decomposition, Instance, Violation, decompose};
use campion_graph::generators::{path, random_tree};
use campion_graph::{ArcId, EdgeId, Graph, NodeId, brute_force, components};
use campion_testkit::{property_config, shuffled};
use proptest::prelude::*;

fn graph(nodes: u32, pairs: &[(u32, u32)]) -> Graph {
    let (sources, targets): (Vec<u32>, Vec<u32>) = pairs.iter().copied().unzip();
    Graph::from_edges(nodes, &sources, &targets).unwrap()
}

fn pairs_of(graph: &Graph) -> Vec<(u32, u32)> {
    graph
        .edges()
        .iter()
        .map(|&[first, second]| (first.index() as u32, second.index() as u32))
        .collect()
}

/// Multigraphs with self-loops and parallel edges, spread over several components when
/// the edges are few.
fn multigraphs() -> impl Strategy<Value = Graph> {
    (1..=10_u32).prop_flat_map(|nodes| {
        prop::collection::vec((0..nodes, 0..nodes), 0..=20).prop_map(move |pairs| graph(nodes, &pairs))
    })
}

fn checked(graph: &Graph) -> Decomposition {
    let found = decompose(graph);
    assert_eq!(
        Instance::new(graph).check_bridges(&found.bridges, &found.chains),
        Ok(())
    );
    found
}

/// Confirms that the block-cut tree is a forest whose edges each join a block to a cut
/// vertex in it, and in which every cut vertex has at least two blocks.
fn assert_block_cut_tree(graph: &Graph, found: &Decomposition) {
    let tree = &found.block_cut_tree;
    let blocks = found.block_count;
    assert_eq!(tree.node_count(), blocks + found.cut_vertices.len() as u32);
    for &[block, cut_node] in tree.edges() {
        assert!(block.index() < blocks as usize && cut_node.index() >= blocks as usize);
        let cut_vertex = found.cut_vertices[cut_node.index() - blocks as usize];
        let touches = |edge: &ArcId| found.block_labels[edge.edge().index()] == Some(block.index() as u32);
        assert!(graph.arcs(cut_vertex).iter().any(touches));
    }
    for cut_node in blocks..tree.node_count() {
        assert!(tree.neighbours(NodeId::new(cut_node)).len() >= 2);
    }
    assert_eq!(tree.edge_count() + components(tree).count, tree.node_count());
}

#[test]
fn a_self_loop_is_in_no_block_and_a_doubled_edge_is_no_bridge() {
    let graph = graph(3, &[(0, 1), (1, 1), (1, 2), (2, 1)]);

    let found = checked(&graph);

    assert_eq!(found.bridges, [EdgeId::new(0)]);
    assert_eq!(found.cut_vertices, [NodeId::new(1)]);
    assert_eq!(found.block_labels, [Some(0), None, Some(1), Some(1)]);
    assert_eq!(found.component_labels, [0, 1, 1]);
}

#[test]
fn every_edge_of_a_tree_is_a_bridge_until_it_is_doubled() {
    let tree = random_tree(200, 7).unwrap();
    let all_edges: Vec<EdgeId> = (0..tree.edge_count()).map(EdgeId::new).collect();
    assert_eq!(checked(&tree).bridges, all_edges);

    let mut pairs = pairs_of(&tree);
    pairs.push(pairs[42]);
    let doubled = checked(&graph(tree.node_count(), &pairs));

    let mut expected = all_edges;
    expected.remove(42);
    assert_eq!(doubled.bridges, expected);
}

#[test]
fn the_checker_refuses_wrong_bridges_and_chains() {
    // A square 0..3 with a tail 3 - 4: the tail is the only bridge.
    let graph = graph(5, &[(0, 1), (1, 2), (2, 3), (3, 0), (3, 4)]);
    let found = decompose(&graph);
    let instance = Instance::new(&graph);
    let tail = EdgeId::new(4);
    assert_eq!(found.bridges, [tail]);

    let unclaimed = instance.check_bridges(&[], &found.chains);
    assert_eq!(unclaimed, Err(Violation::UnclaimedEdge { edge: tail }));

    let tail_chain = [found.chains.clone(), vec![vec![ArcId::new(8)]]].concat();
    let loose = instance.check_bridges(&[], &tail_chain);
    assert_eq!(
        loose,
        Err(Violation::LooseChain {
            chain: found.chains.len()
        })
    );

    let open_square = [vec![ArcId::new(2), ArcId::new(4), ArcId::new(6)]];
    let cut_square = instance.check_bridges(&[tail, EdgeId::new(0)], &open_square);
    assert_eq!(cut_square, Err(Violation::LooseChain { chain: 0 }));

    let every_edge: Vec<EdgeId> = (0..5).map(EdgeId::new).collect();
    let all_bridges = instance.check_bridges(&every_edge, &[]);
    assert_eq!(all_bridges, Err(Violation::NotABridge { edge: EdgeId::new(3) }));

    let repeated = instance.check_bridges(&[tail, tail], &found.chains);
    assert_eq!(repeated, Err(Violation::RepeatedEdge { edge: tail }));

    let broken = instance.check_bridges(
        &[tail],
        &[vec![ArcId::new(0), ArcId::new(4), ArcId::new(2), ArcId::new(6)]],
    );
    assert_eq!(broken, Err(Violation::BrokenChain { arc: ArcId::new(4) }));
}

#[test]
fn a_path_of_a_million_nodes_does_not_overflow_the_stack() {
    let graph = path(1_000_000).unwrap();

    let found = decompose(&graph);

    assert_eq!(found.bridges.len(), 999_999);
    assert_eq!(found.cut_vertices.len(), 999_998);
    assert_eq!(found.block_count, 999_999);
    assert_eq!(found.block_cut_tree.edge_count(), 2 * 999_998);
}

/// The members of each label, as a set of sets that ignores the numbers.
fn partition<T: Ord + Copy>(members: impl Iterator<Item = (T, Option<u32>)>) -> BTreeSet<BTreeSet<T>> {
    let mut groups: Vec<BTreeSet<T>> = Vec::new();
    for (member, label) in members {
        let Some(label) = label else { continue };
        if groups.len() <= label as usize {
            groups.resize(label as usize + 1, BTreeSet::new());
        }
        groups[label as usize].insert(member);
    }
    groups.into_iter().collect()
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn the_decomposition_agrees_with_the_oracles(graph in multigraphs()) {
        let found = checked(&graph);

        prop_assert_eq!(&found.bridges, &brute_force::bridges(&graph));
        prop_assert_eq!(&found.cut_vertices, &brute_force::cut_vertices(&graph));
        prop_assert_eq!(&found.block_labels, &brute_force::block_labels(&graph));
        prop_assert_eq!(&found.component_labels, &brute_force::two_edge_component_labels(&graph));
        prop_assert_eq!(found.block_count, found.block_labels.iter().flatten().max().map_or(0, |&last| last + 1));
        prop_assert_eq!(found.component_count, found.component_labels.iter().max().map_or(0, |&last| last + 1));
        assert_block_cut_tree(&graph, &found);
    }

    #[test]
    fn permuting_the_edges_permutes_only_edge_ids(graph in multigraphs(), salt in any::<u64>()) {
        let order = shuffled(graph.edge_count() as usize, salt);
        let original_pairs = pairs_of(&graph);
        let pairs: Vec<(u32, u32)> = order.iter().map(|&edge| original_pairs[edge]).collect();
        let original = decompose(&graph);

        let permuted = checked(&self::graph(graph.node_count(), &pairs));

        // Edge `e` of the permuted graph is edge `order[e]` of the original.
        let mut bridges: Vec<EdgeId> = permuted.bridges.iter().map(|edge| EdgeId::new(order[edge.index()] as u32)).collect();
        bridges.sort_unstable();
        prop_assert_eq!(bridges, original.bridges);
        prop_assert_eq!(permuted.cut_vertices, original.cut_vertices);
        let blocks_of = |labels: &[Option<u32>], name: &dyn Fn(usize) -> usize| {
            partition(labels.iter().enumerate().map(|(edge, &label)| (name(edge), label)))
        };
        prop_assert_eq!(
            blocks_of(&permuted.block_labels, &|edge| order[edge]),
            blocks_of(&original.block_labels, &|edge| edge)
        );
        let components_of = |labels: &[u32]| partition(labels.iter().enumerate().map(|(node, &label)| (node, Some(label))));
        prop_assert_eq!(components_of(&permuted.component_labels), components_of(&original.component_labels));
    }
}
