//! Planarity verdicts against an oracle over contractions and against graphs planar by
//! construction, every embedding and witness against its checker, and the checkers against
//! wrong claims.

use campion_graph::brute_force;
use campion_graph::generators::{complete, gnm, grid, path, planar_triangulation, random_tree};
use campion_graph::planarity::{
    Embedding, Instance, KuratowskiGraph, KuratowskiSubdivision, PlanarityOutcome, Violation, is_planar, solve,
};
use campion_graph::{ArcId, EdgeId, Graph, NodeId, components};
use campion_testkit::{property_config, scrambled, shuffled};
use proptest::prelude::*;

const K33: [[u32; 2]; 9] = [[0, 3], [0, 4], [0, 5], [1, 3], [1, 4], [1, 5], [2, 3], [2, 4], [2, 5]];

const PETERSEN: [[u32; 2]; 15] = [
    [0, 1],
    [1, 2],
    [2, 3],
    [3, 4],
    [4, 0],
    [0, 5],
    [1, 6],
    [2, 7],
    [3, 8],
    [4, 9],
    [5, 7],
    [7, 9],
    [9, 6],
    [6, 8],
    [8, 5],
];

fn graph_of(nodes: u32, edges: &[[u32; 2]]) -> Graph {
    let (firsts, seconds): (Vec<u32>, Vec<u32>) = edges.iter().map(|&[first, second]| (first, second)).unzip();
    Graph::from_edges(nodes, &firsts, &seconds).unwrap()
}

fn edges_of(graph: &Graph) -> Vec<[u32; 2]> {
    graph
        .edges()
        .iter()
        .map(|ends| ends.map(|node| node.index() as u32))
        .collect()
}

fn arcs(ids: &[u32]) -> Vec<ArcId> {
    ids.iter().copied().map(ArcId::new).collect()
}

fn edge_ids(ids: impl IntoIterator<Item = u32>) -> Vec<EdgeId> {
    ids.into_iter().map(EdgeId::new).collect()
}

/// Returns `graph` with its nodes numbered in an order that depends on `salt`.
fn relabelled(graph: &Graph, salt: u64) -> Graph {
    let labels = shuffled(graph.node_count() as usize, salt);
    let edges: Vec<[u32; 2]> = edges_of(graph)
        .iter()
        .map(|ends| ends.map(|node| labels[node as usize] as u32))
        .collect();
    graph_of(graph.node_count(), &edges)
}

/// Returns `graph` with each edge replaced by a path of `length` edges through new nodes.
fn subdivided(graph: &Graph, length: u32) -> Graph {
    let mut node_count = graph.node_count();
    let mut edges = Vec::new();
    for [first, second] in edges_of(graph) {
        let mut end = first;
        for _ in 1..length {
            edges.push([end, node_count]);
            end = node_count;
            node_count += 1;
        }
        edges.push([end, second]);
    }
    graph_of(node_count, &edges)
}

/// Returns the graph that has `parts` as its components, one after another.
fn side_by_side(parts: &[&Graph]) -> Graph {
    let mut node_count = 0;
    let mut edges = Vec::new();
    for part in parts {
        edges.extend(edges_of(part).iter().map(|ends| ends.map(|node| node + node_count)));
        node_count += part.node_count();
    }
    graph_of(node_count, &edges)
}

/// Returns `graph` with one more edge.
fn with_edge(graph: &Graph, ends: [u32; 2]) -> Graph {
    let mut edges = edges_of(graph);
    edges.push(ends);
    graph_of(graph.node_count(), &edges)
}

/// Solves `graph`, confirms the result with the checker, and compares it with [`is_planar`].
fn checked_outcome(graph: &Graph) -> PlanarityOutcome {
    let instance = Instance::new(graph);
    let outcome = solve(graph);
    match &outcome {
        PlanarityOutcome::Planar(embedding) => {
            assert_eq!(instance.check_embedding(embedding), Ok(()), "{graph:?}");
            assert!(is_planar(graph));
        }
        PlanarityOutcome::NonPlanar(witness) => {
            assert_eq!(instance.check_subdivision(witness), Ok(()), "{graph:?}");
            assert!(witness.edges.is_sorted());
            assert!(!is_planar(graph));
        }
    }
    outcome
}

fn embedding_of(graph: &Graph) -> Embedding {
    match checked_outcome(graph) {
        PlanarityOutcome::Planar(embedding) => embedding,
        PlanarityOutcome::NonPlanar(witness) => panic!("{witness:?} makes the graph non-planar"),
    }
}

fn witness_of(graph: &Graph) -> KuratowskiSubdivision {
    match checked_outcome(graph) {
        PlanarityOutcome::Planar(embedding) => panic!("{embedding:?} is planar"),
        PlanarityOutcome::NonPlanar(witness) => witness,
    }
}

fn faces_of(nodes: u32, edges: &[[u32; 2]]) -> u32 {
    embedding_of(&graph_of(nodes, edges)).face_count
}

#[test]
fn small_random_graphs_agree_with_the_oracle() {
    let mut planar_count = 0;
    for seed in 0..2000 {
        let nodes = 5 + scrambled(seed, 0) as u32 % 4;
        let most_edges = 3 * nodes - 6;
        // Fewer edges than nodes would nearly always be planar.
        let edges = nodes + scrambled(seed, 1) as u32 % (most_edges + 1 - nodes);
        let graph = gnm(nodes, edges, seed).unwrap();

        let is_planar = matches!(checked_outcome(&graph), PlanarityOutcome::Planar(_));

        assert_eq!(Ok(is_planar), brute_force::is_planar(&graph), "{graph:?}");
        planar_count += u32::from(is_planar);
    }
    assert!((500..1800).contains(&planar_count), "{planar_count} planar graphs");
}

/// Triangulations reach constraints that small random graphs seldom do.
#[test]
fn triangulations_and_their_parts_are_planar() {
    for seed in 0..300 {
        let nodes = 5 + scrambled(seed, 0) as u32 % 36;
        let triangulation = relabelled(&planar_triangulation(nodes, seed).unwrap(), seed);
        assert_eq!(embedding_of(&triangulation).face_count, 2 * nodes - 4);

        let removed_percent = scrambled(seed, 1) % 60;
        let kept: Vec<[u32; 2]> = edges_of(&triangulation)
            .into_iter()
            .enumerate()
            .filter(|&(index, _)| scrambled(seed, 2 + index) % 100 >= removed_percent)
            .map(|(_, ends)| ends)
            .collect();
        embedding_of(&graph_of(nodes, &kept));
    }
}

#[test]
fn one_edge_too_many_leaves_a_witness() {
    for seed in 0..50 {
        let triangulation = relabelled(&planar_triangulation(6 + seed as u32 % 30, seed).unwrap(), seed);
        let absent = (1..triangulation.node_count())
            .flat_map(|second| (0..second).map(move |first| [first, second]))
            .find(|&[first, second]| {
                !triangulation
                    .neighbours(NodeId::new(first))
                    .contains(&NodeId::new(second))
            })
            .expect("only triangulations of up to four nodes are complete");
        witness_of(&with_edge(&triangulation, absent));
    }
    // Few enough edges for a planar graph, so only the constraints can rule this one out.
    let grid = grid(12, 12).unwrap();
    witness_of(&with_edge(&grid, [2 * 12 + 2, 8 * 12 + 9]));
}

#[test]
fn trees_and_grids_are_planar() {
    assert_eq!(embedding_of(&random_tree(50, 1).unwrap()).face_count, 1);
    assert_eq!(embedding_of(&grid(4, 6).unwrap()).face_count, 3 * 5 + 1);
    assert_eq!(embedding_of(&complete(4).unwrap()).face_count, 4);
}

#[test]
fn kuratowski_graphs_and_their_subdivisions_are_their_own_witness() {
    let k5 = complete(5).unwrap();
    let k33 = graph_of(6, &K33);
    for length in 1..4 {
        for (graph, expected) in [(&k5, KuratowskiGraph::K5), (&k33, KuratowskiGraph::K33)] {
            let graph = subdivided(graph, length);
            let witness = witness_of(&graph);

            assert_eq!(witness.graph, expected);
            assert_eq!(witness.edges, edge_ids(0..graph.edge_count()));
        }
    }
}

#[test]
fn the_petersen_graph_holds_only_k33() {
    // Its nodes have degree three, so none can be a branch node of K5.
    assert_eq!(witness_of(&graph_of(10, &PETERSEN)).graph, KuratowskiGraph::K33);
}

#[test]
fn a_witness_is_found_among_planar_components() {
    let (grid, k5) = (grid(5, 5).unwrap(), complete(5).unwrap());
    let graph = side_by_side(&[&grid, &k5, &grid]);

    let first_k5_edge = grid.edge_count();
    assert_eq!(
        witness_of(&graph).edges,
        edge_ids(first_k5_edge..first_k5_edge + k5.edge_count())
    );
}

#[test]
fn a_witness_names_the_lowest_of_parallel_edges_and_no_loop() {
    // A self-loop, an edge parallel to edge 2 of K5 turned round, and the edges of K5.
    let mut edges = vec![[4, 4], [3, 0]];
    edges.extend(edges_of(&complete(5).unwrap()));

    // Edge 4 of the graph is edge 2 of K5, between nodes 0 and 3.
    assert_eq!(
        witness_of(&graph_of(5, &edges)).edges,
        edge_ids([1, 2, 3, 5, 6, 7, 8, 9, 10, 11])
    );
}

#[test]
fn components_share_the_outer_face() {
    let triangle = [[0, 1], [1, 2], [2, 0]];
    assert_eq!(faces_of(0, &[]), 1);
    assert_eq!(faces_of(3, &[]), 1);
    assert_eq!(faces_of(5, &triangle), 2);
    assert_eq!(faces_of(6, &[[0, 1], [1, 2], [2, 0], [3, 4], [4, 5], [5, 3]]), 3);
}

#[test]
fn each_loop_and_each_further_parallel_edge_adds_a_face() {
    assert_eq!(faces_of(1, &[[0, 0]]), 2);
    assert_eq!(faces_of(1, &[[0, 0], [0, 0]]), 3);
    assert_eq!(faces_of(2, &[[0, 1], [1, 0], [0, 1]]), 3);
}

#[test]
fn the_rotation_places_loops_and_parallel_edges_as_documented() {
    // A path 0 - 1 - 2 with edges 0 and 2 parallel between nodes 0 and 1, and a loop on node 1.
    let embedding = embedding_of(&graph_of(3, &[[1, 0], [1, 1], [0, 1], [2, 1]]));

    // Ascending at node 0, descending at node 1, whose loop comes last.
    assert_eq!(embedding.rotation, arcs(&[1, 4, 5, 0, 7, 2, 3, 6]));
    assert_eq!(embedding.face_count, 3);
}

#[test]
fn a_path_of_a_million_nodes_does_not_overflow_the_stack() {
    assert_eq!(embedding_of(&path(1_000_000).unwrap()).face_count, 1);
}

/// A wheel with a pendant node 0, whose search runs from there round the rim to the hub. The
/// side of each spoke is relative to that of the next, and the rim is numbered backwards so
/// that following these references starts at the far end of a chain of almost every spoke.
#[test]
fn a_chain_of_a_million_sides_does_not_overflow_the_stack() {
    let nodes = 1_000_000;
    let (hub, rim_end, rim_start) = (nodes - 1, nodes - 2, nodes - 3);
    let mut edges = vec![[0, rim_start], [rim_end, rim_start], [1, rim_end]];
    edges.extend((1..rim_start).map(|node| [node + 1, node]));
    edges.extend((1..hub).map(|node| [node, hub]));

    let embedding = embedding_of(&graph_of(nodes, &edges));

    // Every spoke is an edge of two triangles, and the rim bounds the outer face.
    assert_eq!(embedding.face_count, nodes - 2 + 1);
}

/// The embedding of K4 with nodes 0, 1 and 2 round node 3, which has edges 0 1, 0 2, 0 3,
/// 1 2, 1 3 and 2 3.
const K4_ROTATION: [u32; 12] = [0, 4, 2, 6, 8, 1, 3, 10, 7, 5, 9, 11];

fn refusal_of_rotation(graph: &Graph, rotation: &[u32], face_count: u32) -> Violation {
    let embedding = Embedding {
        rotation: arcs(rotation),
        face_count,
    };
    Instance::new(graph).check_embedding(&embedding).unwrap_err()
}

#[test]
fn the_checker_accepts_a_correct_embedding() {
    let embedding = Embedding {
        rotation: arcs(&K4_ROTATION),
        face_count: 4,
    };
    assert_eq!(Instance::new(&complete(4).unwrap()).check_embedding(&embedding), Ok(()));
}

#[test]
fn the_checker_refuses_embeddings_with_crossings() {
    let k4 = complete(4).unwrap();
    let mut rotation = K4_ROTATION;
    rotation.swap(1, 2);
    for face_count in [2, 4] {
        assert!(matches!(
            refusal_of_rotation(&k4, &rotation, face_count),
            Violation::NotPlane {
                nodes: 4,
                edges: 6,
                faces: 2,
                ..
            }
        ));
    }

    // A planar component does not hide the one with crossings.
    let beside_an_edge = side_by_side(&[&k4, &path(2).unwrap()]);
    let rotation: Vec<u32> = rotation.into_iter().chain([12, 13]).collect();
    assert!(matches!(
        refusal_of_rotation(&beside_an_edge, &rotation, 2),
        Violation::NotPlane { nodes: 4, .. }
    ));
}

#[test]
fn the_checker_refuses_rotations_that_are_not_of_the_graph() {
    let k4 = complete(4).unwrap();
    let altered = |position: usize, arc: u32| {
        let mut rotation = K4_ROTATION;
        rotation[position] = arc;
        refusal_of_rotation(&k4, &rotation, 4)
    };

    assert_eq!(
        refusal_of_rotation(&k4, &K4_ROTATION[..11], 4),
        Violation::EntryCount { arcs: 12, entries: 11 }
    );
    assert_eq!(altered(1, 0), Violation::RepeatedArc { arc: ArcId::new(0) });
    assert_eq!(altered(1, 12), Violation::UnknownArc { arc: ArcId::new(12) });
    assert_eq!(
        altered(1, 6),
        Violation::MisplacedArc {
            arc: ArcId::new(6),
            node: NodeId::new(0)
        }
    );
}

#[test]
fn the_checker_refuses_a_wrong_face_count() {
    assert_eq!(
        refusal_of_rotation(&complete(4).unwrap(), &K4_ROTATION, 5),
        Violation::FaceCount { claimed: 5, actual: 4 }
    );
    // One face, not one for each component.
    let two_edges = graph_of(4, &[[0, 1], [2, 3]]);
    assert_eq!(
        refusal_of_rotation(&two_edges, &[0, 1, 2, 3], 2),
        Violation::FaceCount { claimed: 2, actual: 1 }
    );
}

fn refusal_of_edges(graph: &Graph, claimed: KuratowskiGraph, edges: impl IntoIterator<Item = u32>) -> Violation {
    let subdivision = KuratowskiSubdivision {
        graph: claimed,
        edges: edge_ids(edges),
    };
    Instance::new(graph).check_subdivision(&subdivision).unwrap_err()
}

#[test]
fn the_checker_refuses_edge_lists_that_are_no_subdivision() {
    let k5 = complete(5).unwrap();
    let refusal = |edges: Vec<u32>| refusal_of_edges(&k5, KuratowskiGraph::K5, edges);

    // Without edge 0 its ends have degree three.
    assert_eq!(
        refusal((1..10).collect()),
        Violation::Degree {
            node: NodeId::new(0),
            degree: 3
        }
    );
    assert_eq!(
        refusal((0..10).chain([4]).collect()),
        Violation::RepeatedEdge { edge: EdgeId::new(4) }
    );
    assert_eq!(
        refusal((0..11).collect()),
        Violation::UnknownEdge { edge: EdgeId::new(10) }
    );
    assert_eq!(refusal(vec![]), Violation::BranchCount { expected: 5, found: 0 });

    let with_loop = with_edge(&k5, [2, 2]);
    assert_eq!(
        refusal_of_edges(&with_loop, KuratowskiGraph::K5, 0..11),
        Violation::SelfLoop { edge: EdgeId::new(10) }
    );
}

#[test]
fn the_checker_refuses_the_other_kuratowski_graph() {
    assert_eq!(
        refusal_of_edges(&complete(5).unwrap(), KuratowskiGraph::K33, 0..10),
        Violation::Degree {
            node: NodeId::new(0),
            degree: 4
        }
    );
    assert_eq!(
        refusal_of_edges(&graph_of(6, &K33), KuratowskiGraph::K5, 0..9),
        Violation::Degree {
            node: NodeId::new(0),
            degree: 3
        }
    );
}

#[test]
fn the_checker_refuses_paths_that_join_the_wrong_branch_nodes() {
    // A triangular prism has six nodes of degree three, as K3,3 has, and is planar.
    let prism = graph_of(
        6,
        &[[0, 1], [1, 2], [2, 0], [3, 4], [4, 5], [5, 3], [0, 3], [1, 4], [2, 5]],
    );
    assert!(matches!(
        refusal_of_edges(&subdivided(&prism, 2), KuratowskiGraph::K33, 0..18),
        Violation::SameSide { .. }
    ));

    // Five nodes of degree four each: a ring in which each two neighbours are joined twice,
    // and one in which each node has a cycle of its own.
    let double_ring: Vec<[u32; 2]> = (0..10).map(|index| [index % 5, (index + 1) % 5]).collect();
    assert!(matches!(
        refusal_of_edges(&graph_of(5, &double_ring), KuratowskiGraph::K5, 0..10),
        Violation::RepeatedPath { .. }
    ));
    let ring_with_cycles: Vec<[u32; 2]> = (0..5)
        .flat_map(|node| [[node, (node + 1) % 5], [node, node + 5], [node + 5, node]])
        .collect();
    assert!(matches!(
        refusal_of_edges(&graph_of(10, &ring_with_cycles), KuratowskiGraph::K5, 0..15),
        Violation::ClosedPath { .. }
    ));
}

#[test]
fn the_checker_refuses_a_cycle_apart_from_the_paths() {
    let triangle = graph_of(3, &[[0, 1], [1, 2], [2, 0]]);
    let graph = side_by_side(&[&complete(5).unwrap(), &triangle]);

    assert_eq!(
        refusal_of_edges(&graph, KuratowskiGraph::K5, 0..13),
        Violation::StrayEdge { edge: EdgeId::new(10) }
    );
}

/// A multigraph with any ends, so self-loops and parallel edges are common.
fn multigraph() -> impl Strategy<Value = Graph> {
    (1..=12_u32).prop_flat_map(|nodes| {
        prop::collection::vec([0..nodes, 0..nodes], 0..=30).prop_map(move |edges| graph_of(nodes, &edges))
    })
}

/// The face count of a planar graph, or `None` for another.
fn face_count_of(outcome: &PlanarityOutcome) -> Option<u32> {
    match outcome {
        PlanarityOutcome::Planar(embedding) => Some(embedding.face_count),
        PlanarityOutcome::NonPlanar(_) => None,
    }
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn a_planar_multigraph_has_the_faces_of_eulers_formula(graph in multigraph()) {
        if let PlanarityOutcome::Planar(embedding) = checked_outcome(&graph) {
            let expected = graph.edge_count() + components(&graph).count + 1 - graph.node_count();
            prop_assert_eq!(embedding.face_count, expected);
        }
    }

    #[test]
    fn permuting_and_reversing_edges_keeps_the_verdict_and_faces(graph in multigraph(), salt: u64) {
        let edges = edges_of(&graph);
        let permuted: Vec<[u32; 2]> = shuffled(edges.len(), salt)
            .into_iter()
            .map(|index| {
                let [first, second] = edges[index];
                if scrambled(salt, index).is_multiple_of(2) { [first, second] } else { [second, first] }
            })
            .collect();
        let permuted = graph_of(graph.node_count(), &permuted);

        prop_assert_eq!(
            face_count_of(&checked_outcome(&permuted)),
            face_count_of(&checked_outcome(&graph))
        );
    }

    #[test]
    fn relabelling_nodes_keeps_the_verdict_and_faces(graph in multigraph(), salt: u64) {
        prop_assert_eq!(
            face_count_of(&checked_outcome(&relabelled(&graph, salt))),
            face_count_of(&checked_outcome(&graph))
        );
    }
}
