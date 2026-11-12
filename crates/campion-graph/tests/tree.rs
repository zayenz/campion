//! Lowest common ancestors against parent walks, and tree isomorphism against
//! permutations.

use campion_graph::generators::{path, random_tree};
use campion_graph::tree::{LowestCommonAncestors, NotATree, canonical_form, isomorphic, rooted_isomorphic};
use campion_graph::{Bfs, Graph, NodeId, bfs};
use campion_testkit::{property_config, shuffled};
use proptest::prelude::*;

fn graph(nodes: u32, pairs: &[(u32, u32)]) -> Graph {
    let (sources, targets): (Vec<u32>, Vec<u32>) = pairs.iter().copied().unzip();
    Graph::from_edges(nodes, &sources, &targets).unwrap()
}

/// A tree of `nodes` nodes, each after the first joined to an earlier one, with its
/// nodes and edges then shuffled.
fn tree_of(nodes: u32) -> impl Strategy<Value = Graph> {
    let parents = (1..nodes).map(|node| 0..node).collect::<Vec<_>>();
    (parents, any::<u64>()).prop_map(move |(parents, salt)| {
        let pairs: Vec<(u32, u32)> = parents.into_iter().zip(1..).collect();
        relabelled(&graph(nodes, &pairs), salt).0
    })
}

/// Two trees of the same size, at most `max_nodes`.
fn tree_pair(max_nodes: u32) -> impl Strategy<Value = (Graph, Graph)> {
    (1..=max_nodes).prop_flat_map(|nodes| (tree_of(nodes), tree_of(nodes)))
}

/// `tree` with its nodes renamed and its edges reordered by `salt`, and the new name of
/// each node.
fn relabelled(tree: &Graph, salt: u64) -> (Graph, Vec<u32>) {
    let names: Vec<u32> = shuffled(tree.node_count() as usize, salt)
        .into_iter()
        .map(|n| n as u32)
        .collect();
    let order = shuffled(tree.edge_count() as usize, salt.wrapping_add(1));
    let pairs: Vec<(u32, u32)> = order
        .into_iter()
        .map(|edge| {
            let [a, b] = tree.edges()[edge];
            (names[b.index()], names[a.index()])
        })
        .collect();
    (graph(tree.node_count(), &pairs), names)
}

/// The lowest common ancestor of `a` and `b` in the tree of `search`, found by lifting the deeper node, then
/// both, one parent at a time.
fn walked_lca(search: &Bfs, mut a: NodeId, mut b: NodeId) -> NodeId {
    let depth = |node: NodeId| search.levels[node.index()].unwrap();
    let parent = |node: NodeId| search.parents[node.index()].unwrap().node;
    while depth(a) > depth(b) {
        a = parent(a);
    }
    while depth(b) > depth(a) {
        b = parent(b);
    }
    while a != b {
        (a, b) = (parent(a), parent(b));
    }
    a
}

/// Sorted edges with their lower end first, so equal lists mean equal edge sets.
fn edge_set(tree: &Graph, names: &[u32]) -> Vec<(u32, u32)> {
    let mut pairs: Vec<(u32, u32)> = tree
        .edges()
        .iter()
        .map(|&[a, b]| {
            let (a, b) = (names[a.index()], names[b.index()]);
            (a.min(b), a.max(b))
        })
        .collect();
    pairs.sort_unstable();
    pairs
}

/// Whether some renaming of the nodes of `a` gives `b`, of the same size, and maps the
/// first of `roots` to the second, by trying every renaming.
fn brute_isomorphic(a: &Graph, b: &Graph, roots: Option<(NodeId, NodeId)>) -> bool {
    let target = edge_set(b, &(0..b.node_count()).collect::<Vec<_>>());
    let mut names: Vec<u32> = (0..a.node_count()).collect();
    loop {
        let roots_agree = roots.is_none_or(|(a_root, b_root)| names[a_root.index()] == b_root.index() as u32);
        if roots_agree && edge_set(a, &names) == target {
            return true;
        }
        if !next_permutation(&mut names) {
            return false;
        }
    }
}

/// Advances `items` to the next permutation in lexicographic order, or returns false
/// after the last.
fn next_permutation(items: &mut [u32]) -> bool {
    let Some(pivot) = (1..items.len()).rev().find(|&i| items[i - 1] < items[i]) else {
        return false;
    };
    let successor = (pivot..items.len())
        .rev()
        .find(|&i| items[i] > items[pivot - 1])
        .unwrap();
    items.swap(pivot - 1, successor);
    items[pivot..].reverse();
    true
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn lca_agrees_with_walking_parents(nodes in 1..60u32, seed: u64, salt: u64) {
        let (tree, _) = relabelled(&random_tree(nodes, seed).unwrap(), salt);
        let root = NodeId::new((seed % u64::from(nodes)) as u32);
        let ancestors = LowestCommonAncestors::new(&tree, root).unwrap();
        let search = bfs(&tree, root);
        for a in (0..nodes).map(NodeId::new) {
            for b in (0..nodes).map(NodeId::new) {
                prop_assert_eq!(ancestors.lca(a, b), walked_lca(&search, a, b));
            }
        }
    }

    #[test]
    fn isomorphism_agrees_with_permutations((a, b) in tree_pair(7), roots: (u32, u32)) {
        prop_assert_eq!(isomorphic(&a, &b).unwrap(), brute_isomorphic(&a, &b, None));

        let a_root = NodeId::new(roots.0 % a.node_count());
        let b_root = NodeId::new(roots.1 % b.node_count());
        prop_assert_eq!(
            rooted_isomorphic(&a, a_root, &b, b_root).unwrap(),
            brute_isomorphic(&a, &b, Some((a_root, b_root)))
        );
    }

    #[test]
    fn relabelled_trees_are_isomorphic(nodes in 1..300u32, seed: u64, salt: u64) {
        let tree = random_tree(nodes, seed).unwrap();
        let (copy, names) = relabelled(&tree, salt);
        prop_assert!(isomorphic(&tree, &copy).unwrap());

        let root = (seed % u64::from(nodes)) as u32;
        let copy_root = NodeId::new(names[root as usize]);
        prop_assert!(rooted_isomorphic(&tree, NodeId::new(root), &copy, copy_root).unwrap());
    }
}

#[test]
fn a_path_of_a_million_nodes_needs_no_recursion() {
    let nodes = 1_000_000;
    let line = path(nodes).unwrap();

    let ancestors = LowestCommonAncestors::new(&line, NodeId::new(0)).unwrap();
    assert_eq!(
        ancestors.lca(NodeId::new(nodes - 1), NodeId::new(nodes / 2)),
        NodeId::new(nodes / 2)
    );
    assert_eq!(ancestors.lca(NodeId::new(1), NodeId::new(nodes - 1)), NodeId::new(1));

    assert!(isomorphic(&line, &line).unwrap());
}

#[test]
fn graphs_that_are_not_trees_are_rejected() {
    let empty = graph(0, &[]);
    let triangle_and_node = graph(4, &[(0, 1), (1, 2), (2, 0)]);
    let parallel_and_node = graph(3, &[(0, 1), (1, 0)]);
    let self_loop = graph(2, &[(0, 0)]);
    let tree = graph(2, &[(0, 1)]);

    assert_eq!(canonical_form(&empty), Err(NotATree));
    for graph in [&triangle_and_node, &parallel_and_node, &self_loop] {
        assert_eq!(LowestCommonAncestors::new(graph, NodeId::new(0)).err(), Some(NotATree));
        assert_eq!(isomorphic(graph, &tree), Err(NotATree));
    }
}
