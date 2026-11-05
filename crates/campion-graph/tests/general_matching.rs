//! The public behaviour of maximum matching on general graphs and its barrier check.
//!
//! Two things shape these tests. A [`Graph`] sorts each node's arcs by head, so shuffling
//! the edges of a simple graph leaves the search order alone, and [`permuted`] relabels
//! the nodes as well. The minimum-degree start also solves most small graphs by itself,
//! so correctness tests run [`solves`], which includes a solve with no start at all.

use campion_core::{Solution, SolutionChecker};
use campion_graph::brute_force::{MAX_EDGES, maximum_matching_size};
use campion_graph::generators::{self, gnm};
use campion_graph::matching::{GeneralMatching, GeneralMatchingWorkspace, Instance, Violation, maximum_matching};
use campion_graph::{EdgeId, Graph, Mask, NodeId, View};
use campion_testkit::{property_config, scrambled, shuffled};
use proptest::collection::vec;
use proptest::prelude::*;

fn edges(ids: &[u32]) -> Vec<EdgeId> {
    ids.iter().copied().map(EdgeId::new).collect()
}

fn nodes(ids: &[u32]) -> Vec<NodeId> {
    ids.iter().copied().map(NodeId::new).collect()
}

fn graph(node_count: u32, ends: &[(u32, u32)]) -> Graph {
    let (sources, targets): (Vec<u32>, Vec<u32>) = ends.iter().copied().unzip();
    Graph::from_edges(node_count, &sources, &targets).unwrap()
}

fn graph_of(node_count: u32, ends: &[[NodeId; 2]]) -> Graph {
    let ids: Vec<(u32, u32)> = ends
        .iter()
        .map(|[first, second]| (first.index() as u32, second.index() as u32))
        .collect();
    graph(node_count, &ids)
}

/// Three triangles, each joined to node 0 by one edge. Removing node 0 leaves three
/// odd components, so a matching has at most four edges.
fn triangles_around_a_centre() -> Graph {
    graph(
        10,
        &[
            (1, 2),
            (2, 3),
            (3, 1),
            (4, 5),
            (5, 6),
            (6, 4),
            (7, 8),
            (8, 9),
            (9, 7),
            (0, 1),
            (0, 4),
            (0, 7),
        ],
    )
}

fn star() -> Graph {
    generators::star(4).unwrap()
}

fn triangle() -> Graph {
    generators::cycle(3).unwrap()
}

fn five_cycle() -> Graph {
    generators::cycle(5).unwrap()
}

/// The size and the barrier of a graph that is small enough to work out by hand.
struct HandResult {
    graph: Graph,
    size: usize,
    barrier: Vec<NodeId>,
}

fn hand_results() -> Vec<HandResult> {
    let result = |graph, size, barrier: &[u32]| HandResult {
        graph,
        size,
        barrier: nodes(barrier),
    };
    vec![
        result(triangles_around_a_centre(), 4, &[0]),
        result(star(), 1, &[0]),
        result(triangle(), 1, &[]),
        result(five_cycle(), 2, &[]),
    ]
}

/// One of the shapes below.
struct NamedShape {
    name: &'static str,
    nodes: u32,
    /// The ends as the source numbers them, from one.
    ends: &'static [(u32, u32)],
    size: usize,
}

impl NamedShape {
    fn graph(&self) -> Graph {
        let ends: Vec<(u32, u32)> = self
            .ends
            .iter()
            .map(|&(first, second)| (first - 1, second - 1))
            .collect();
        graph(self.nodes, &ends)
    }
}

/// The blossom shapes of `networkx/algorithms/tests/test_matching.py`, class
/// `TestMaxWeightMatching`, on the `main` branch of NetworkX (BSD-3-Clause), which took
/// them from Joris van Rantwijk's test suite. Their weights are dropped, so
/// `test_nasty_blossom1`, `test_nasty_blossom2` and `test_nasty_blossom_least_slack`,
/// which differ only in weight, collapse into `nasty_blossom`. Each has a perfect matching.
const NAMED_SHAPES: [NamedShape; 12] = [
    NamedShape {
        name: "s_blossom",
        nodes: 4,
        ends: &[(1, 2), (1, 3), (2, 3), (3, 4)],
        size: 2,
    },
    NamedShape {
        name: "s_blossom_augmented",
        nodes: 6,
        ends: &[(1, 2), (1, 3), (2, 3), (3, 4), (1, 6), (4, 5)],
        size: 3,
    },
    NamedShape {
        name: "s_t_blossom",
        nodes: 6,
        ends: &[(1, 2), (1, 3), (2, 3), (1, 4), (4, 5), (1, 6)],
        size: 3,
    },
    NamedShape {
        name: "s_t_blossom_moved",
        nodes: 6,
        ends: &[(1, 2), (1, 3), (2, 3), (1, 4), (4, 5), (3, 6)],
        size: 3,
    },
    NamedShape {
        name: "nested_s_blossom",
        nodes: 6,
        ends: &[(1, 2), (1, 3), (2, 3), (2, 4), (3, 5), (4, 5), (5, 6)],
        size: 3,
    },
    NamedShape {
        name: "nested_s_blossom_relabel",
        nodes: 8,
        ends: &[(1, 2), (1, 7), (2, 3), (3, 4), (3, 5), (4, 5), (5, 6), (6, 7), (7, 8)],
        size: 4,
    },
    NamedShape {
        name: "nested_s_blossom_expand",
        nodes: 8,
        ends: &[
            (1, 2),
            (1, 3),
            (2, 3),
            (2, 4),
            (3, 5),
            (4, 5),
            (4, 6),
            (5, 7),
            (6, 7),
            (7, 8),
        ],
        size: 4,
    },
    NamedShape {
        name: "s_blossom_relabel_expand",
        nodes: 8,
        ends: &[(1, 2), (1, 5), (1, 6), (2, 3), (3, 4), (4, 5), (4, 8), (5, 7)],
        size: 4,
    },
    NamedShape {
        name: "nested_s_blossom_relabel_expand",
        nodes: 8,
        ends: &[(1, 2), (1, 3), (1, 8), (2, 3), (2, 4), (3, 5), (4, 5), (4, 7), (5, 6)],
        size: 4,
    },
    NamedShape {
        name: "nasty_blossom",
        nodes: 10,
        ends: &[
            (1, 2),
            (1, 5),
            (2, 3),
            (3, 4),
            (4, 5),
            (1, 6),
            (3, 9),
            (4, 8),
            (5, 7),
            (9, 10),
        ],
        size: 5,
    },
    NamedShape {
        name: "nasty_blossom_augmenting",
        nodes: 12,
        ends: &[
            (1, 2),
            (1, 7),
            (2, 3),
            (3, 4),
            (4, 5),
            (4, 6),
            (5, 6),
            (6, 7),
            (1, 8),
            (3, 11),
            (5, 9),
            (7, 10),
            (11, 12),
        ],
        size: 6,
    },
    NamedShape {
        name: "nasty_blossom_expand_recursively",
        nodes: 10,
        ends: &[
            (1, 2),
            (1, 3),
            (2, 3),
            (2, 4),
            (3, 5),
            (4, 5),
            (1, 8),
            (5, 7),
            (7, 6),
            (8, 10),
            (4, 9),
        ],
        size: 5,
    },
];

/// The shapes that never form a blossom here. Their only odd cycle is ringed by pendant
/// nodes, and a free pendant ends every search first. Their difficulty lies in the
/// weighted duals.
const SHAPES_WITHOUT_BLOSSOMS: [&str; 2] = ["s_blossom_relabel_expand", "nasty_blossom"];

/// Returns `graph` with its edges shuffled and its nodes relabelled, and the new id of
/// each node. Shuffling edges alone would not change the order of a search.
fn permuted(graph: &Graph, salt: u64) -> (Graph, Vec<NodeId>) {
    let new_ids: Vec<NodeId> = shuffled(graph.node_count() as usize, salt)
        .into_iter()
        .map(|id| NodeId::new(id as u32))
        .collect();
    let ends: Vec<[NodeId; 2]> = shuffled(graph.edge_count() as usize, scrambled(salt, 0))
        .into_iter()
        .map(|edge| graph.edges()[edge].map(|node| new_ids[node.index()]))
        .collect();
    (graph_of(graph.node_count(), &ends), new_ids)
}

fn mapped(barrier: &[NodeId], new_ids: &[NodeId]) -> Vec<NodeId> {
    let mut mapped: Vec<NodeId> = barrier.iter().map(|node| new_ids[node.index()]).collect();
    mapped.sort_unstable();
    mapped
}

/// Returns a seed that depends on `salt`, of any length, with entries that conflict,
/// self-loops if the graph has them, and ids of edges that do not exist.
fn salted_seed(graph: &Graph, salt: u64) -> Vec<EdgeId> {
    let candidates = graph.edge_count() as usize + 3;
    let length = scrambled(salt, 0) as usize % (candidates + 1);
    shuffled(candidates, salt)
        .into_iter()
        .take(length)
        .map(|edge| EdgeId::new(edge as u32))
        .collect()
}

fn result_of(workspace: &GeneralMatchingWorkspace) -> GeneralMatching {
    GeneralMatching {
        mates: workspace.mates().to_vec(),
        edges: workspace.edges().to_vec(),
        barrier: workspace.barrier().to_vec(),
    }
}

fn solved_from(graph: &Graph, seed: &[EdgeId]) -> GeneralMatching {
    let mut workspace = GeneralMatchingWorkspace::new();
    workspace.maximum_from(graph, seed);
    result_of(&workspace)
}

/// Solves `graph` with the start, with no start, and from a salted seed.
fn solves(graph: &Graph, salt: u64) -> [GeneralMatching; 3] {
    [
        maximum_matching(graph),
        solved_from(graph, &[]),
        solved_from(graph, &salted_seed(graph, salt)),
    ]
}

/// Asserts everything a result promises that needs no oracle.
fn assert_proven_maximum(graph: &Graph, matching: &GeneralMatching) {
    let instance = Instance::new(graph);
    let claimed = Solution::new(matching.edges.clone(), matching.edges.len() as i64).unwrap();
    assert_eq!(instance.check(&claimed), Ok(()));
    assert_eq!(instance.check_barrier(&matching.edges, &matching.barrier), Ok(()));
    assert!(matching.edges.is_sorted());
    assert!(matching.barrier.is_sorted());
    assert_mates_agree_with_edges(graph, matching);
}

fn assert_mates_agree_with_edges(graph: &Graph, matching: &GeneralMatching) {
    assert_eq!(matching.mates.len(), graph.node_count() as usize);
    let matched_nodes = matching.mates.iter().flatten().count();
    assert_eq!(matched_nodes, 2 * matching.edges.len());
    for (node, arc) in matching.mates.iter().enumerate() {
        let Some(arc) = *arc else { continue };
        assert!(matching.edges.binary_search(&arc.edge()).is_ok());
        assert_eq!(graph.head(arc.rev()), NodeId::new(node as u32));
        assert_eq!(matching.mates[graph.head(arc).index()], Some(arc.rev()));
    }
}

fn oracle_size(graph: &Graph) -> usize {
    maximum_matching_size(graph).unwrap() as usize
}

fn without_node(graph: &Graph, removed: NodeId) -> Graph {
    let ends: Vec<[NodeId; 2]> = graph
        .edges()
        .iter()
        .copied()
        .filter(|ends| !ends.contains(&removed))
        .collect();
    graph_of(graph.node_count(), &ends)
}

/// Returns the Gallai-Edmonds set A from its definition, by the oracle: D is the nodes
/// that some maximum matching leaves free, and A is the neighbours of D outside D.
fn gallai_edmonds_set(graph: &Graph) -> Vec<NodeId> {
    let size = oracle_size(graph);
    let all_nodes = (0..graph.node_count()).map(NodeId::new);
    let is_in_d: Vec<bool> = all_nodes
        .clone()
        .map(|node| oracle_size(&without_node(graph, node)) == size)
        .collect();
    all_nodes
        .filter(|node| !is_in_d[node.index()])
        .filter(|&node| graph.neighbours(node).iter().any(|other| is_in_d[other.index()]))
        .collect()
}

/// A multigraph of at most 12 nodes, with parallel edges, self-loops and isolated nodes,
/// and few enough edges for the oracle.
fn multigraph() -> impl Strategy<Value = Graph> {
    (1..=12_u32)
        .prop_flat_map(|node_count| (Just(node_count), vec((0..node_count, 0..node_count), 0..=MAX_EDGES)))
        .prop_map(|(node_count, ends)| graph(node_count, &ends))
}

#[test]
fn a_barrier_proves_a_matching_maximum() {
    let claims: [(Graph, &[u32], &[u32]); 4] = [
        // One edge of each triangle, and the centre's edge to the third.
        (triangles_around_a_centre(), &[0, 3, 7, 11], &[0]),
        (star(), &[0], &[0]),
        (triangle(), &[0], &[]),
        (five_cycle(), &[0, 2], &[]),
    ];
    for (graph, claim, barrier) in claims {
        assert_eq!(
            Instance::new(&graph).check_barrier(&edges(claim), &nodes(barrier)),
            Ok(())
        );
    }
}

#[test]
fn a_self_loop_changes_no_bound() {
    let looped = graph(3, &[(0, 1), (1, 2), (2, 0), (1, 1)]);

    assert_eq!(Instance::new(&looped).check_barrier(&edges(&[0]), &[]), Ok(()));
}

/// Each of these matchings is maximal, so nothing but the bound tells them from a
/// maximum one. No set of nodes may pass.
#[test]
fn a_non_maximum_matching_has_no_passing_barrier() {
    let claims: [(Graph, &[u32]); 3] = [
        (generators::path(4).unwrap(), &[1]),
        (generators::cycle(6).unwrap(), &[0, 3]),
        // The triangle's edge opposite the pendant node strands that node's neighbour.
        (graph(4, &[(0, 1), (1, 2), (2, 0), (2, 3)]), &[1]),
    ];
    for (graph, claim) in claims {
        let instance = Instance::new(&graph);
        for subset in 0_u32..1 << graph.node_count() {
            let barrier: Vec<NodeId> = (0..graph.node_count())
                .filter(|node| subset >> node & 1 == 1)
                .map(NodeId::new)
                .collect();
            let violation = instance.check_barrier(&edges(claim), &barrier).unwrap_err();
            assert!(matches!(violation, Violation::BarrierBound { .. }), "{violation}");
        }
    }
}

#[test]
fn a_wrong_barrier_is_refused() {
    let star = star();
    let instance = Instance::new(&star);
    let matching = edges(&[0]);

    assert_eq!(
        instance.check_barrier(&matching, &[]),
        Err(Violation::BarrierBound { bound: 2, matching: 1 })
    );
    assert_eq!(
        instance.check_barrier(&matching, &nodes(&[1])),
        Err(Violation::BarrierBound { bound: 2, matching: 1 })
    );
}

#[test]
fn a_barrier_is_checked_after_its_matching() {
    let star = star();

    assert_eq!(
        Instance::new(&star).check_barrier(&edges(&[0, 1]), &nodes(&[0, 0])),
        Err(Violation::SharedNode { node: NodeId::new(0) })
    );
}

#[test]
fn a_barrier_may_not_repeat_a_node() {
    let star = star();

    assert_eq!(
        Instance::new(&star).check_barrier(&edges(&[0]), &nodes(&[0, 0])),
        Err(Violation::RepeatedNode { node: NodeId::new(0) })
    );
}

#[test]
fn an_unknown_barrier_node_is_refused() {
    let star = star();

    assert_eq!(
        Instance::new(&star).check_barrier(&edges(&[0]), &nodes(&[4])),
        Err(Violation::UnknownNode { node: NodeId::new(4) })
    );
}

#[test]
fn a_view_changes_what_a_barrier_proves() {
    let path = generators::path(4).unwrap();
    let middle = edges(&[1]);
    assert!(Instance::new(&path).check_barrier(&middle, &[]).is_err());

    let mut hidden_edges = Mask::showing_all(path.edge_count());
    hidden_edges.hide(0);
    hidden_edges.hide(2);
    let view = View {
        nodes: None,
        edges: Some(&hidden_edges),
    };
    assert_eq!(
        Instance::in_view(&path, view).unwrap().check_barrier(&middle, &[]),
        Ok(())
    );

    let mut hidden_nodes = Mask::showing_all(path.node_count());
    hidden_nodes.hide(3);
    let view = View {
        nodes: Some(&hidden_nodes),
        edges: None,
    };
    assert_eq!(
        Instance::in_view(&path, view).unwrap().check_barrier(&middle, &[]),
        Ok(())
    );
}

#[test]
fn a_hidden_barrier_node_proves_nothing_false() {
    let pair = graph(3, &[(0, 1)]);
    let mut hidden = Mask::showing_all(pair.node_count());
    hidden.hide(2);
    let view = View {
        nodes: Some(&hidden),
        edges: None,
    };
    let instance = Instance::in_view(&pair, view).unwrap();

    assert_eq!(instance.check_barrier(&edges(&[0]), &nodes(&[2])), Ok(()));
    assert_eq!(
        instance.check_barrier(&[], &nodes(&[2])),
        Err(Violation::BarrierBound { bound: 1, matching: 0 })
    );
}

#[test]
fn hand_results_have_their_size_and_barrier() {
    for HandResult { graph, size, barrier } in hand_results() {
        for salt in 0..16 {
            for matching in solves(&graph, salt) {
                assert_proven_maximum(&graph, &matching);
                assert_eq!(matching.edges.len(), size);
                assert_eq!(matching.barrier, barrier);
            }
        }
    }
}

#[test]
fn named_shapes_have_their_known_size() {
    for shape in &NAMED_SHAPES {
        for salt in 0..64 {
            let (graph, _) = permuted(&shape.graph(), salt);
            assert_eq!(oracle_size(&graph), shape.size, "{}", shape.name);
            for seed_salt in 0..8 {
                for matching in solves(&graph, scrambled(salt, seed_salt)) {
                    assert_proven_maximum(&graph, &matching);
                    assert_eq!(matching.edges.len(), shape.size, "{}", shape.name);
                    assert_eq!(matching.barrier, [], "{}", shape.name);
                }
            }
        }
    }
}

/// Returns the most blossoms any solve of the shape closed, over the same solves as
/// [`named_shapes_have_their_known_size`].
fn most_blossoms(shape: &NamedShape) -> u64 {
    let mut workspace = GeneralMatchingWorkspace::new();
    let mut most = 0;
    for salt in 0..64 {
        let (graph, _) = permuted(&shape.graph(), salt);
        for seed_salt in 0..8 {
            workspace.maximum_from(&graph, &salted_seed(&graph, scrambled(salt, seed_salt)));
            most = most.max(workspace.blossoms());
        }
    }
    most
}

#[test]
fn named_shapes_reach_blossoms() {
    for shape in &NAMED_SHAPES {
        let most = most_blossoms(shape);
        if SHAPES_WITHOUT_BLOSSOMS.contains(&shape.name) {
            assert_eq!(most, 0, "{}", shape.name);
        } else {
            assert!(most > 0, "{}", shape.name);
        }
    }
    let nested = NAMED_SHAPES
        .iter()
        .find(|shape| shape.name == "nested_s_blossom")
        .unwrap();
    assert!(most_blossoms(nested) >= 2);
}

#[test]
fn the_empty_graph_has_an_empty_matching() {
    let empty = graph(0, &[]);
    for matching in solves(&empty, 0) {
        assert_proven_maximum(&empty, &matching);
        assert_eq!(matching.edges, []);
        assert_eq!(matching.barrier, []);
    }
}

#[test]
fn isolated_nodes_stay_free_and_out_of_the_barrier() {
    let graph = graph(5, &[(1, 3)]);
    for matching in solves(&graph, 0) {
        assert_proven_maximum(&graph, &matching);
        assert_eq!(matching.edges, edges(&[0]));
        assert_eq!(matching.barrier, []);
        assert_eq!(matching.mates[0], None);
        assert_eq!(matching.mates[4], None);
    }
}

#[test]
fn a_single_node_stays_free() {
    let lone = graph(1, &[]);

    assert_eq!(maximum_matching(&lone).mates, [None]);
}

#[test]
fn a_self_loop_is_never_matched() {
    let looped = graph(3, &[(0, 0), (0, 1), (2, 2)]);
    for matching in solves(&looped, 0) {
        assert_proven_maximum(&looped, &matching);
        assert_eq!(matching.edges, edges(&[1]));
    }
    assert_eq!(solved_from(&looped, &edges(&[0, 2])).edges, edges(&[1]));
}

#[test]
fn exactly_one_parallel_edge_is_matched() {
    let doubled = graph(2, &[(0, 1), (1, 0), (0, 1)]);
    for matching in solves(&doubled, 1) {
        assert_proven_maximum(&doubled, &matching);
        assert_eq!(matching.edges.len(), 1);
    }
    assert_eq!(solved_from(&doubled, &edges(&[1])).edges, edges(&[1]));
}

#[test]
fn a_parallel_of_a_matched_edge_closes_no_blossom() {
    let doubled = graph(4, &[(0, 1), (1, 2), (1, 2), (2, 3)]);
    let mut workspace = GeneralMatchingWorkspace::new();

    workspace.maximum_from(&doubled, &edges(&[1]));

    assert_eq!(workspace.edges(), edges(&[0, 3]));
    assert_eq!(workspace.blossoms(), 0);
}

#[test]
fn a_new_workspace_has_an_empty_result() {
    let workspace = GeneralMatchingWorkspace::new();

    assert_eq!(workspace.mates(), []);
    assert_eq!(workspace.edges(), []);
    assert_eq!(workspace.barrier(), []);
    assert_eq!(workspace.searches(), 0);
    assert_eq!(workspace.blossoms(), 0);
}

#[test]
fn searches_count_the_free_nodes_met() {
    let triangle = triangle();
    let mut workspace = GeneralMatchingWorkspace::new();

    workspace.maximum(&triangle);
    assert_eq!(workspace.searches(), 1);

    workspace.maximum_from(&triangle, &[]);
    assert_eq!(workspace.searches(), 2);
}

#[test]
fn a_maximum_seed_needs_no_augmenting() {
    let graph = triangles_around_a_centre();
    let matching = maximum_matching(&graph);
    let mut workspace = GeneralMatchingWorkspace::new();

    workspace.maximum_from(&graph, &matching.edges);

    assert_eq!(workspace.edges(), matching.edges);
    assert_eq!(workspace.barrier(), matching.barrier);
    let free_nodes = matching.mates.iter().filter(|mate| mate.is_none()).count();
    assert_eq!(workspace.searches(), free_nodes as u64);
}

#[test]
fn a_seed_keeps_the_first_of_two_conflicting_edges() {
    let path = generators::path(3).unwrap();

    assert_eq!(solved_from(&path, &edges(&[1, 0])).edges, edges(&[1]));
    assert_eq!(solved_from(&path, &edges(&[0, 1])).edges, edges(&[0]));
}

#[test]
fn a_seed_may_repeat_an_edge_or_name_an_unknown_one() {
    let pair = graph(2, &[(0, 1)]);

    assert_eq!(solved_from(&pair, &edges(&[7, 0, 0])).edges, edges(&[0]));
}

/// A root, then `depth` matched pairs that each close a blossom over the last one, then
/// a free node at the far end. Returns the graph and the pairs' edges, the seed that
/// makes one search go through every level.
fn nested_blossoms(depth: u32) -> (Graph, Vec<EdgeId>) {
    let mut ends = Vec::new();
    let mut pairs = Vec::new();
    let mut previous = 0;
    for level in 0..depth {
        let (first, second) = (2 * level + 1, 2 * level + 2);
        pairs.push(EdgeId::new(ends.len() as u32));
        ends.extend([(first, second), (previous, first), (previous, second)]);
        previous = second;
    }
    ends.push((2 * depth - 1, 2 * depth + 1));
    (graph(2 * depth + 2, &ends), pairs)
}

#[test]
fn nesting_as_deep_as_the_graph_does_not_exhaust_the_stack() {
    let depth = 100_000;
    let (graph, seed) = nested_blossoms(depth);
    let mut workspace = GeneralMatchingWorkspace::new();

    workspace.maximum_from(&graph, &seed);

    assert_eq!(workspace.edges().len(), depth as usize + 1);
    assert_eq!(workspace.searches(), 1);
    assert_eq!(workspace.blossoms(), u64::from(depth));
    assert_proven_maximum(&graph, &result_of(&workspace));
}

/// Seeded with every second edge, the only free nodes are at the ends, if there are two,
/// so the one search walks the whole path. With an odd node count it finds nothing.
#[test]
fn a_long_path_does_not_exhaust_the_stack() {
    for node_count in [200_001, 200_002] {
        let path = generators::path(node_count).unwrap();
        let seed: Vec<EdgeId> = (1..path.edge_count()).step_by(2).map(EdgeId::new).collect();
        let mut workspace = GeneralMatchingWorkspace::new();

        workspace.maximum_from(&path, &seed);

        assert_eq!(workspace.edges().len(), node_count as usize / 2);
        assert_eq!(workspace.searches(), 1);
        assert_proven_maximum(&path, &result_of(&workspace));
    }
}

/// The sizes of Boost's failing shape, and of a sparser one where the start leaves more
/// to the search, with a few seeds each.
fn large_random_graphs() -> Vec<Graph> {
    (0..3)
        .flat_map(|seed| [gnm(1000, 10_000, seed).unwrap(), gnm(2000, 3000, seed).unwrap()])
        .collect()
}

#[test]
fn large_random_graphs_are_stable() {
    let mut blossoms = 0;
    for graph in large_random_graphs() {
        let mut workspace = GeneralMatchingWorkspace::new();
        workspace.maximum_from(&graph, &[]);
        blossoms += workspace.blossoms();
        let from_nothing = result_of(&workspace);
        let matching = maximum_matching(&graph);
        assert_proven_maximum(&graph, &matching);
        assert_proven_maximum(&graph, &from_nothing);
        assert_eq!(from_nothing.edges.len(), matching.edges.len());
        assert_eq!(from_nothing.barrier, matching.barrier);

        assert_eq!(maximum_matching(&graph), matching);
        workspace.maximum(&graph);
        assert_eq!(result_of(&workspace), matching);

        for salt in 0..3 {
            let (permuted, new_ids) = permuted(&graph, salt);
            for solved in [maximum_matching(&permuted), solved_from(&permuted, &[])] {
                assert_proven_maximum(&permuted, &solved);
                assert_eq!(solved.edges.len(), matching.edges.len());
                assert_eq!(solved.barrier, mapped(&matching.barrier, &new_ids));
            }
        }
    }
    assert!(blossoms > 0);
}

#[test]
fn repeating_a_solve_repeats_its_result() {
    let graph = gnm(300, 450, 5).unwrap();
    let seed = salted_seed(&graph, 5);
    let mut workspace = GeneralMatchingWorkspace::new();

    workspace.maximum(&graph);
    let first = result_of(&workspace);
    workspace.maximum(&graph);
    assert_eq!(result_of(&workspace), first);

    workspace.maximum_from(&graph, &seed);
    let seeded = result_of(&workspace);
    workspace.maximum_from(&graph, &seed);
    assert_eq!(result_of(&workspace), seeded);
}

#[test]
fn a_reused_workspace_equals_a_fresh_one() {
    let first = gnm(300, 450, 6).unwrap();
    let second = gnm(120, 400, 7).unwrap();
    let mut workspace = GeneralMatchingWorkspace::new();

    workspace.maximum(&first);
    workspace.maximum(&second);
    assert_eq!(result_of(&workspace), maximum_matching(&second));

    workspace.maximum_from(&first, &[]);
    workspace.maximum_from(&second, &[]);
    assert_eq!(result_of(&workspace), solved_from(&second, &[]));
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn edmonds_agrees_with_the_oracle(graph in multigraph(), salt in any::<u64>()) {
        let size = oracle_size(&graph);
        for matching in solves(&graph, salt) {
            assert_proven_maximum(&graph, &matching);
            prop_assert_eq!(matching.edges.len(), size);
        }
    }

    #[test]
    fn the_barrier_is_the_gallai_edmonds_set(graph in multigraph(), salt in any::<u64>()) {
        let expected = gallai_edmonds_set(&graph);
        for matching in solves(&graph, salt) {
            prop_assert_eq!(&matching.barrier, &expected);
        }
    }

    #[test]
    fn a_warm_start_keeps_the_size_and_the_barrier(graph in multigraph(), salt in any::<u64>()) {
        let cold = maximum_matching(&graph);
        let warm = solved_from(&graph, &salted_seed(&graph, salt));
        assert_proven_maximum(&graph, &warm);
        prop_assert_eq!(warm.edges.len(), cold.edges.len());
        prop_assert_eq!(warm.barrier, cold.barrier);
    }

    #[test]
    fn permuting_keeps_the_size_and_moves_the_barrier(graph in multigraph(), salt in any::<u64>()) {
        let matching = maximum_matching(&graph);
        let (permuted, new_ids) = permuted(&graph, salt);
        for solved in solves(&permuted, salt) {
            assert_proven_maximum(&permuted, &solved);
            prop_assert_eq!(solved.edges.len(), matching.edges.len());
            prop_assert_eq!(solved.barrier, mapped(&matching.barrier, &new_ids));
        }
    }
}
