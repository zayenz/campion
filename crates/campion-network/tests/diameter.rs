//! The diameter against the Floyd-Warshall oracle on multigraphs and digraphs, with and
//! without weights, its errors, its start and scan orders, relabelling, and the checker
//! against tampered results.

use campion_graph::{Digraph, EdgeId, Graph, NodeId};
use campion_network::brute_force::DistanceMatrix;
use campion_network::diameter::{
    self, BoundLog, Certificate, Diameter, DiameterError, DiameterViolation, NodeEccentricity,
};
use campion_network::distance::{Instance, WeightError};
use campion_testkit::{property_config, shuffled};
use proptest::prelude::*;

/// The largest weight the property tests draw.
const MAX_WEIGHT: i64 = 9;

type Pairs = Vec<(u32, u32)>;

/// Endpoint pairs on up to `max_nodes` nodes, with self-loops and parallel edges likely,
/// connected or not.
fn any_pairs(max_nodes: u32) -> impl Strategy<Value = (u32, Pairs)> {
    (1..=max_nodes).prop_flat_map(|nodes| {
        let pairs = prop::collection::vec((0..nodes, 0..nodes), 0..=2 * nodes as usize);
        (Just(nodes), pairs)
    })
}

/// Endpoint pairs on up to `max_nodes` nodes that connect them, as a graph, through a
/// random tree, and then extra pairs with self-loops and parallel edges likely.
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

/// Endpoint pairs on up to `max_nodes` nodes that connect them strongly, as a digraph,
/// through a cycle of every node, and then extra arcs with self-loops and parallel
/// arcs likely.
fn strongly_connected_pairs(max_nodes: u32) -> impl Strategy<Value = (u32, Pairs)> {
    any_pairs(max_nodes).prop_map(|(nodes, extra)| {
        let cycle = (0..nodes).map(|node| (node, (node + 1) % nodes));
        (nodes, cycle.chain(extra).collect())
    })
}

/// Adds a weight from 1 to [`MAX_WEIGHT`] to each pair.
fn with_weights((nodes, pairs): (u32, Pairs)) -> impl Strategy<Value = (u32, Pairs, Vec<i64>)> {
    let weights = prop::collection::vec(1..=MAX_WEIGHT, pairs.len());
    (Just(nodes), Just(pairs), weights)
}

fn graph(nodes: u32, pairs: &[(u32, u32)]) -> Graph {
    let (sources, targets): (Vec<u32>, Vec<u32>) = pairs.iter().copied().unzip();
    Graph::from_edges(nodes, &sources, &targets).unwrap()
}

fn digraph(nodes: u32, pairs: &[(u32, u32)]) -> Digraph {
    let (sources, targets): (Vec<u32>, Vec<u32>) = pairs.iter().copied().unzip();
    Digraph::from_edges(nodes, &sources, &targets).unwrap()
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

/// Solves `instance`, and requires the oracle's diameter, a witness pair that the
/// oracle puts that far apart, and a result that the checker accepts.
fn assert_agrees_with_oracle(instance: &Instance<'_>) -> Result<(), TestCaseError> {
    let matrix = DistanceMatrix::of(instance);
    let found = diameter::solve(instance)?;
    prop_assert_eq!(Ok(found.length), matrix.diameter());
    let [from, to] = found.witness;
    prop_assert_eq!(matrix.distance(from, to), Some(found.length));
    prop_assert_eq!(instance.check_diameter(&found), Ok(()));
    Ok(())
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn the_diameter_of_a_connected_multigraph_is_the_oracles((nodes, pairs) in connected_pairs(10)) {
        let graph = graph(nodes, &pairs);
        assert_agrees_with_oracle(&Instance::undirected(&graph))?;
    }

    #[test]
    fn the_weighted_diameter_of_a_connected_multigraph_is_the_oracles(
        (nodes, pairs, weights) in connected_pairs(10).prop_flat_map(with_weights)
    ) {
        let graph = graph(nodes, &pairs);
        assert_agrees_with_oracle(&Instance::weighted_undirected(&graph, &weights).unwrap())?;
    }

    #[test]
    fn the_diameter_of_a_strongly_connected_digraph_is_the_oracles(
        (nodes, pairs) in strongly_connected_pairs(10)
    ) {
        let graph = digraph(nodes, &pairs);
        assert_agrees_with_oracle(&Instance::directed(&graph))?;
    }

    #[test]
    fn the_weighted_diameter_of_a_strongly_connected_digraph_is_the_oracles(
        (nodes, pairs, weights) in strongly_connected_pairs(10).prop_flat_map(with_weights)
    ) {
        let graph = digraph(nodes, &pairs);
        assert_agrees_with_oracle(&Instance::weighted_directed(&graph, &weights).unwrap())?;
    }

    #[test]
    fn any_graph_or_digraph_has_the_oracles_diameter_or_error((nodes, pairs) in any_pairs(8)) {
        let undirected = graph(nodes, &pairs);
        let instance = Instance::undirected(&undirected);
        prop_assert_eq!(diameter::solve(&instance).map(|found| found.length), DistanceMatrix::of(&instance).diameter());

        let directed = digraph(nodes, &pairs);
        let instance = Instance::directed(&directed);
        prop_assert_eq!(diameter::solve(&instance).map(|found| found.length), DistanceMatrix::of(&instance).diameter());
    }

    #[test]
    fn relabelling_nodes_leaves_the_diameter_unchanged(
        (nodes, pairs, weights) in connected_pairs(12).prop_flat_map(with_weights),
        salt in any::<u64>(),
    ) {
        let new_ids = shuffled(nodes as usize, salt);
        let (original, moved) = (graph(nodes, &pairs), graph(nodes, &relabelled(&pairs, &new_ids)));
        let length = |graph: &Graph, weights: Option<&[i64]>| {
            let instance = match weights {
                Some(weights) => Instance::weighted_undirected(graph, weights).unwrap(),
                None => Instance::undirected(graph),
            };
            diameter::solve(&instance).unwrap().length
        };
        prop_assert_eq!(length(&moved, None), length(&original, None));
        prop_assert_eq!(length(&moved, Some(&weights)), length(&original, Some(&weights)));

        let (original, moved) = (digraph(nodes, &pairs), digraph(nodes, &relabelled(&pairs, &new_ids)));
        prop_assert_eq!(
            diameter::solve(&Instance::directed(&moved)).map(|found| found.length),
            diameter::solve(&Instance::directed(&original)).map(|found| found.length)
        );
    }
}

#[test]
fn a_graph_without_nodes_has_no_diameter() {
    let (graph, directed) = (graph(0, &[]), digraph(0, &[]));

    assert_eq!(
        diameter::solve(&Instance::undirected(&graph)),
        Err(DiameterError::Empty)
    );
    assert_eq!(
        diameter::solve(&Instance::directed(&directed)),
        Err(DiameterError::Empty)
    );
    assert_eq!(
        diameter::solve(&Instance::weighted_undirected(&graph, &[]).unwrap()),
        Err(DiameterError::Empty)
    );
}

#[test]
fn a_disconnected_graph_has_no_diameter() {
    // Two triangles, with a self-loop that joins nothing.
    let graph = graph(6, &[(0, 1), (1, 2), (2, 0), (3, 4), (4, 5), (5, 3), (2, 2)]);

    assert_eq!(
        diameter::solve(&Instance::undirected(&graph)),
        Err(DiameterError::Disconnected)
    );
}

#[test]
fn a_digraph_that_is_not_strongly_connected_has_no_diameter() {
    // A directed path: each node reaches those after it only.
    let path = digraph(3, &[(0, 1), (1, 2)]);

    assert_eq!(
        diameter::solve(&Instance::directed(&path)),
        Err(DiameterError::NotStronglyConnected)
    );
    assert_eq!(
        diameter::solve(&Instance::weighted_directed(&path, &[1, 1]).unwrap()),
        Err(DiameterError::NotStronglyConnected)
    );
}

#[test]
fn a_single_node_is_its_own_witness() {
    let graph = graph(1, &[(0, 0)]);
    let instance = Instance::undirected(&graph);

    let found = diameter::solve(&instance).unwrap();
    assert_eq!((found.length, found.witness), (0, [node(0), node(0)]));
    assert_eq!(instance.check_diameter(&found), Ok(()));
}

#[test]
fn weights_must_be_positive_finite_and_in_range() {
    let path = graph(3, &[(0, 1), (1, 2)]);
    let refused = |weights: &[i64]| Instance::weighted_undirected(&path, weights).unwrap_err();

    assert_eq!(refused(&[1, 0]), WeightError::NonPositive { edge: EdgeId::new(1) });
    assert_eq!(refused(&[-3, 1]), WeightError::NonPositive { edge: EdgeId::new(0) });
    assert_eq!(refused(&[1, i64::MAX]), WeightError::Infinite { edge: EdgeId::new(1) });
    assert_eq!(refused(&[1]), WeightError::WeightCount { edges: 2, weights: 1 });
    // With three nodes k is 16, so 2⁵⁹ − 1 is the largest weight accepted.
    assert_eq!(refused(&[1, 1 << 59]), WeightError::Overflow);
    assert!(Instance::weighted_undirected(&path, &[1, (1 << 59) - 1]).is_ok());

    let arcs = digraph(2, &[(0, 1), (1, 0)]);
    assert_eq!(
        Instance::weighted_directed(&arcs, &[0, 1]).unwrap_err(),
        WeightError::NonPositive { edge: EdgeId::new(0) }
    );
}

#[test]
fn the_lightest_parallel_edge_serves_and_a_self_loop_never_does() {
    // Nodes 0 and 1 joined twice, at weights 5 and 2, and node 1 with a light self-loop.
    let graph = graph(3, &[(0, 1), (1, 0), (1, 1), (1, 2)]);
    let instance = Instance::weighted_undirected(&graph, &[5, 2, 1, 4]).unwrap();

    let found = diameter::solve(&instance).unwrap();
    assert_eq!((found.length, found.witness), (6, [node(2), node(0)]));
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
        certificate: Certificate::Fringe(BoundLog {
            centre: node(1),
            threshold: 2,
            eccentricities: vec![eccentricity(6, 4), eccentricity(4, 3)],
        }),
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
    let graph = cycle_with_pendant();

    assert_eq!(
        diameter::solve(&Instance::undirected(&graph)),
        Ok(expected_cycle_with_pendant())
    );
}

#[test]
fn a_level_is_scanned_in_ascending_id_order() {
    // A six-cycle, every node of degree 2, so 4-Sweep starts at node 0 and ends at
    // centre 0. Level 3 holds node 3 and level 2 nodes 2 and 4.
    let cycle = graph(6, &[(0, 1), (1, 2), (2, 3), (3, 4), (4, 5), (5, 0)]);

    let found = diameter::solve(&Instance::undirected(&cycle)).unwrap();
    let Certificate::Fringe(log) = found.certificate else {
        panic!("a graph has a bound log");
    };
    assert_eq!((log.centre, log.threshold), (node(0), 1));
    let logged: Vec<NodeId> = log.eccentricities.iter().map(|entry| entry.node).collect();
    assert_eq!(logged, [node(3), node(2), node(4)]);
}

#[test]
fn a_digraph_is_searched_from_every_node() {
    // A directed four-cycle with a chord from 0 to 2.
    let graph = digraph(4, &[(0, 1), (1, 2), (2, 3), (3, 0), (0, 2)]);
    let instance = Instance::directed(&graph);

    let found = diameter::solve(&instance).unwrap();
    assert_eq!(found.length, 3);
    assert_eq!(found.witness, [node(1), node(0)]);
    assert_eq!(found.certificate, Certificate::Exhaustive);
    assert_eq!(instance.check_diameter(&found), Ok(()));
}

/// Returns the result on [`cycle_with_pendant`] with its bound log changed by `tamper`.
fn tampered_log(tamper: impl FnOnce(&mut BoundLog)) -> Diameter {
    let mut found = expected_cycle_with_pendant();
    let Certificate::Fringe(log) = &mut found.certificate else {
        unreachable!("the expected result has a bound log");
    };
    tamper(log);
    found
}

#[test]
fn the_checker_rejects_a_tampered_witness() {
    let graph = cycle_with_pendant();
    let instance = Instance::undirected(&graph);
    let mut found = expected_cycle_with_pendant();
    assert_eq!(instance.check_diameter(&found), Ok(()));

    found.witness = [node(1), node(5)];
    assert_eq!(
        instance.check_diameter(&found),
        Err(DiameterViolation::WitnessDistance {
            length: 4,
            found: Some(2)
        })
    );
    found.witness = [node(1), node(7)];
    assert_eq!(
        instance.check_diameter(&found),
        Err(DiameterViolation::UnknownNode { node: node(7) })
    );
}

#[test]
fn the_checker_rejects_a_tampered_bound() {
    let graph = cycle_with_pendant();
    let instance = Instance::undirected(&graph);

    let high = tampered_log(|log| log.threshold = 3);
    assert_eq!(
        instance.check_diameter(&high),
        Err(DiameterViolation::ThresholdAboveHalf {
            threshold: 3,
            length: 4
        })
    );
    // Nodes 3 and 5, at distance 2 from the centre, then need entries.
    let low = tampered_log(|log| log.threshold = 1);
    assert_eq!(
        instance.check_diameter(&low),
        Err(DiameterViolation::Uncovered { node: node(3) })
    );
    let missing = tampered_log(|log| {
        log.eccentricities.pop();
    });
    assert_eq!(
        instance.check_diameter(&missing),
        Err(DiameterViolation::Uncovered { node: node(4) })
    );
    let wrong = tampered_log(|log| log.eccentricities[1].eccentricity = 2);
    assert_eq!(
        instance.check_diameter(&wrong),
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
    let graph = cycle_with_pendant();
    let found = Diameter {
        length: 3,
        witness: [node(4), node(1)],
        certificate: Certificate::Fringe(BoundLog {
            centre: node(1),
            threshold: 1,
            eccentricities: vec![
                eccentricity(6, 4),
                eccentricity(4, 3),
                eccentricity(3, 3),
                eccentricity(5, 3),
            ],
        }),
    };

    assert_eq!(
        Instance::undirected(&graph).check_diameter(&found),
        Err(DiameterViolation::EccentricityAboveLength {
            node: node(6),
            eccentricity: 4,
            length: 3
        })
    );
}

#[test]
fn the_checker_rejects_a_bound_log_on_a_digraph() {
    let graph = digraph(2, &[(0, 1), (1, 0)]);
    let instance = Instance::directed(&graph);
    let found = Diameter {
        length: 1,
        witness: [node(0), node(1)],
        certificate: Certificate::Fringe(BoundLog {
            centre: node(0),
            threshold: 0,
            eccentricities: Vec::new(),
        }),
    };

    assert_eq!(instance.check_diameter(&found), Err(DiameterViolation::FringeOnDigraph));
}

#[test]
fn the_checker_rejects_a_short_length_on_a_digraph() {
    // A directed four-cycle has diameter 3, and nodes 0 and 2 are 2 apart.
    let graph = digraph(4, &[(0, 1), (1, 2), (2, 3), (3, 0)]);
    let instance = Instance::directed(&graph);
    let found = Diameter {
        length: 2,
        witness: [node(0), node(2)],
        certificate: Certificate::Exhaustive,
    };

    assert_eq!(
        instance.check_diameter(&found),
        Err(DiameterViolation::EccentricityAboveLength {
            node: node(0),
            eccentricity: 3,
            length: 2
        })
    );
}
