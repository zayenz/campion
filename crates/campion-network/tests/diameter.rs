//! The diameter against the Floyd-Warshall oracle on multigraphs, its errors, its start
//! and scan orders, relabelling, and the checker against tampered results.

use campion_graph::{Graph, NodeId, SimpleGraph};
use campion_network::brute_force::DistanceMatrix;
use campion_network::diameter::{self, BoundLog, Diameter, DiameterError, DiameterViolation, NodeEccentricity, check};
use campion_testkit::{property_config, shuffled};
use proptest::prelude::*;

type Pairs = Vec<(u32, u32)>;

/// Endpoint pairs on up to `max_nodes` nodes, with self-loops and parallel edges likely,
/// connected or not.
fn any_pairs(max_nodes: u32) -> impl Strategy<Value = (u32, Pairs)> {
    (1..=max_nodes).prop_flat_map(|nodes| {
        let pairs = prop::collection::vec((0..nodes, 0..nodes), 0..=2 * nodes as usize);
        (Just(nodes), pairs)
    })
}

/// Endpoint pairs on up to `max_nodes` nodes that connect them through a random tree,
/// and then extra pairs with self-loops and parallel edges likely.
fn connected_pairs(max_nodes: u32) -> impl Strategy<Value = (u32, Pairs)> {
    any_pairs(max_nodes)
        .prop_flat_map(|(nodes, extra)| {
            let parents: Vec<_> = (1..nodes).map(|node| 0..node).collect();
            (Just(nodes), parents, Just(extra))
        })
        .prop_map(|(nodes, parents, extra)| {
            let tree = parents.into_iter().zip(1..).map(|(parent, node)| (node, parent));
            (nodes, tree.chain(extra).collect())
        })
}

fn graph(nodes: u32, pairs: &[(u32, u32)]) -> Graph {
    let (sources, targets): (Vec<u32>, Vec<u32>) = pairs.iter().copied().unzip();
    Graph::from_edges(nodes, &sources, &targets).unwrap()
}

/// Gives node `v` the new id `new_ids[v]`, keeping the edges in order.
fn relabelled(pairs: &[(u32, u32)], new_ids: &[usize]) -> Pairs {
    let new_id = |node: u32| new_ids[node as usize] as u32;
    pairs
        .iter()
        .map(|&(first, second)| (new_id(first), new_id(second)))
        .collect()
}

fn node(id: u32) -> NodeId {
    NodeId::new(id)
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn the_diameter_of_a_connected_multigraph_is_the_oracles((nodes, pairs) in connected_pairs(10)) {
        let graph = graph(nodes, &pairs);
        let simple = SimpleGraph::new(&graph);
        let matrix = DistanceMatrix::of(&graph);

        let found = diameter::solve(&simple)?;
        prop_assert_eq!(Ok(found.length), matrix.diameter());
        let [from, to] = found.witness;
        prop_assert_eq!(matrix.distance(from, to), Some(found.length));
        prop_assert_eq!(check(&simple, &found), Ok(()));
    }

    #[test]
    fn any_multigraph_has_the_oracles_diameter_or_error((nodes, pairs) in any_pairs(8)) {
        let graph = graph(nodes, &pairs);
        let found = diameter::solve(&SimpleGraph::new(&graph)).map(|found| found.length);

        prop_assert_eq!(found, DistanceMatrix::of(&graph).diameter());
    }

    #[test]
    fn relabelling_nodes_leaves_the_diameter_unchanged(
        (nodes, pairs) in connected_pairs(12),
        salt in any::<u64>(),
    ) {
        let new_ids = shuffled(nodes as usize, salt);
        let length = |pairs: &[(u32, u32)]| {
            diameter::solve(&SimpleGraph::new(&graph(nodes, pairs))).unwrap().length
        };

        prop_assert_eq!(length(&relabelled(&pairs, &new_ids)), length(&pairs));
    }
}

#[test]
fn a_graph_without_nodes_has_no_diameter() {
    let graph = graph(0, &[]);

    assert_eq!(diameter::solve(&SimpleGraph::new(&graph)), Err(DiameterError::Empty));
}

#[test]
fn a_disconnected_graph_has_no_diameter() {
    // Two triangles, with a self-loop that joins nothing.
    let graph = graph(6, &[(0, 1), (1, 2), (2, 0), (3, 4), (4, 5), (5, 3), (2, 2)]);

    assert_eq!(
        diameter::solve(&SimpleGraph::new(&graph)),
        Err(DiameterError::Disconnected)
    );
}

#[test]
fn a_single_node_is_its_own_witness() {
    let simple = SimpleGraph::new(&graph(1, &[(0, 0)]));

    let found = diameter::solve(&simple).unwrap();
    assert_eq!((found.length, found.witness), (0, [node(0), node(0)]));
    assert_eq!(check(&simple, &found), Ok(()));
}

/// A six-cycle 0-1-2-3-4-5 with a pendant node 6 on node 4.
fn cycle_with_pendant() -> Graph {
    graph(7, &[(0, 1), (1, 2), (2, 3), (3, 4), (4, 5), (5, 0), (4, 6)])
}

/// The result that the start and scan rules give on [`cycle_with_pendant`]:
///
/// - 4-Sweep starts at node 4, the only one of degree 3. Node 1 is farthest from it, and
///   node 6 farthest from node 1, at 4, which is the witness. The middle of that path is
///   node 5. Node 2 is farthest from node 5, and nodes 5 and 6 are farthest from node 2,
///   so the lower id, 5, ends the path, whose middle, node 1, is the centre.
/// - From node 1, node 6 is at level 4 and node 4 at level 3. A lower bound of 4 is below
///   twice each, so iFUB searches from both, farthest first, and stops at level 2.
fn expected_cycle_with_pendant() -> Diameter {
    Diameter {
        length: 4,
        witness: [node(1), node(6)],
        certificate: BoundLog {
            centre: node(1),
            threshold: 2,
            eccentricities: vec![eccentricity(6, 4), eccentricity(4, 3)],
        },
    }
}

fn eccentricity(id: u32, eccentricity: u64) -> NodeEccentricity {
    NodeEccentricity {
        node: node(id),
        eccentricity,
    }
}

#[test]
fn the_start_and_scan_orders_follow_degree_then_id() {
    let simple = SimpleGraph::new(&cycle_with_pendant());

    assert_eq!(diameter::solve(&simple), Ok(expected_cycle_with_pendant()));
}

#[test]
fn a_level_is_scanned_in_ascending_id_order() {
    // A six-cycle, every node of degree 2, so 4-Sweep starts at node 0 and ends at
    // centre 0. Level 3 holds node 3 and level 2 nodes 2 and 4.
    let cycle = graph(6, &[(0, 1), (1, 2), (2, 3), (3, 4), (4, 5), (5, 0)]);

    let log = diameter::solve(&SimpleGraph::new(&cycle)).unwrap().certificate;
    assert_eq!((log.centre, log.threshold), (node(0), 1));
    let logged: Vec<NodeId> = log.eccentricities.iter().map(|entry| entry.node).collect();
    assert_eq!(logged, [node(3), node(2), node(4)]);
}

/// Returns the result on [`cycle_with_pendant`] with its bound log changed by `tamper`.
fn tampered_log(tamper: impl FnOnce(&mut BoundLog)) -> Diameter {
    let mut found = expected_cycle_with_pendant();
    tamper(&mut found.certificate);
    found
}

#[test]
fn the_checker_rejects_a_tampered_witness() {
    let simple = SimpleGraph::new(&cycle_with_pendant());
    let mut found = expected_cycle_with_pendant();
    assert_eq!(check(&simple, &found), Ok(()));

    found.witness = [node(1), node(5)];
    assert_eq!(
        check(&simple, &found),
        Err(DiameterViolation::WitnessDistance {
            length: 4,
            found: Some(2)
        })
    );
    found.witness = [node(1), node(7)];
    assert_eq!(
        check(&simple, &found),
        Err(DiameterViolation::UnknownNode { node: node(7) })
    );
}

#[test]
fn the_checker_rejects_a_tampered_bound() {
    let simple = SimpleGraph::new(&cycle_with_pendant());

    let high = tampered_log(|log| log.threshold = 3);
    assert_eq!(
        check(&simple, &high),
        Err(DiameterViolation::ThresholdAboveHalf {
            threshold: 3,
            length: 4
        })
    );
    // Nodes 3 and 5, at distance 2 from the centre, then need entries.
    let low = tampered_log(|log| log.threshold = 1);
    assert_eq!(
        check(&simple, &low),
        Err(DiameterViolation::Uncovered { node: node(3) })
    );
    let missing = tampered_log(|log| {
        log.eccentricities.pop();
    });
    assert_eq!(
        check(&simple, &missing),
        Err(DiameterViolation::Uncovered { node: node(4) })
    );
    let wrong = tampered_log(|log| log.eccentricities[1].eccentricity = 2);
    assert_eq!(
        check(&simple, &wrong),
        Err(DiameterViolation::EccentricityMismatch {
            node: node(4),
            logged: 2,
            found: 3
        })
    );
}

#[test]
fn the_checker_rejects_a_short_length() {
    // Nodes 4 and 1 are 3 apart, and a threshold of 1 needs entries for nodes 3 to 6,
    // whose true eccentricities the log holds, but node 6 is 4 from node 1.
    let simple = SimpleGraph::new(&cycle_with_pendant());
    let found = Diameter {
        length: 3,
        witness: [node(4), node(1)],
        certificate: BoundLog {
            centre: node(1),
            threshold: 1,
            eccentricities: vec![
                eccentricity(6, 4),
                eccentricity(4, 3),
                eccentricity(3, 3),
                eccentricity(5, 3),
            ],
        },
    };

    assert_eq!(
        check(&simple, &found),
        Err(DiameterViolation::EccentricityAboveLength {
            node: node(6),
            eccentricity: 4,
            length: 3
        })
    );
}
