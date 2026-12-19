//! Eccentricities, the radius, the centre and the periphery against the Floyd-Warshall
//! oracle on multigraphs and digraphs, with and without weights, the largest eccentricity
//! against the iFUB diameter, the errors and the empty graph, relabelling, and the check
//! against tampered eccentricities and source lists.

use campion_graph::{Digraph, Graph, NodeId};
use campion_network::brute_force::DistanceMatrix;
use campion_network::diameter;
use campion_network::distance::Instance;
use campion_network::eccentricity::{self, Eccentricities, EccentricityError, EccentricityViolation, EmptyGraph};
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

/// Returns the nodes whose value in `values` is `target`, in ascending id order.
fn nodes_at(values: &[u64], target: u64) -> Vec<NodeId> {
    (0..values.len() as u32)
        .map(NodeId::new)
        .filter(|node| values[node.index()] == target)
        .collect()
}

/// Solves `instance`, and requires the oracle's eccentricities, which the check confirms,
/// the radius, centre and periphery they give, and a largest eccentricity equal to the
/// iFUB diameter.
fn assert_agrees_with_oracle(instance: &Instance<'_>) -> Result<(), TestCaseError> {
    let expected = DistanceMatrix::of(instance).eccentricities()?;
    let found = eccentricity::solve(instance)?;
    prop_assert_eq!(found.as_slice(), expected.as_slice());
    prop_assert_eq!(instance.check_eccentricities(&found), Ok(()));

    let radius = *expected.iter().min().unwrap();
    let largest = *expected.iter().max().unwrap();
    prop_assert_eq!(found.radius(), Ok(radius));
    prop_assert_eq!(found.diameter(), Ok(largest));
    prop_assert_eq!(found.centre().collect::<Vec<_>>(), nodes_at(&expected, radius));
    prop_assert_eq!(found.periphery().collect::<Vec<_>>(), nodes_at(&expected, largest));
    prop_assert_eq!(largest, diameter::solve(instance)?.length);
    Ok(())
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn the_eccentricities_of_a_connected_multigraph_are_the_oracles((nodes, pairs) in connected_pairs(10)) {
        let graph = graph(nodes, &pairs);
        assert_agrees_with_oracle(&Instance::undirected(&graph))?;
    }

    #[test]
    fn the_weighted_eccentricities_of_a_connected_multigraph_are_the_oracles(
        (nodes, pairs, weights) in connected_pairs(10).prop_flat_map(with_weights)
    ) {
        let graph = graph(nodes, &pairs);
        assert_agrees_with_oracle(&Instance::weighted_undirected(&graph, &weights).unwrap())?;
    }

    #[test]
    fn the_eccentricities_of_a_strongly_connected_digraph_are_the_oracles(
        (nodes, pairs) in strongly_connected_pairs(10)
    ) {
        let graph = digraph(nodes, &pairs);
        assert_agrees_with_oracle(&Instance::directed(&graph))?;
    }

    #[test]
    fn the_weighted_eccentricities_of_a_strongly_connected_digraph_are_the_oracles(
        (nodes, pairs, weights) in strongly_connected_pairs(10).prop_flat_map(with_weights)
    ) {
        let graph = digraph(nodes, &pairs);
        assert_agrees_with_oracle(&Instance::weighted_directed(&graph, &weights).unwrap())?;
    }

    #[test]
    fn any_graph_or_digraph_has_the_oracles_eccentricities_or_error((nodes, pairs) in any_pairs(8)) {
        let undirected = graph(nodes, &pairs);
        let directed = digraph(nodes, &pairs);
        for instance in [Instance::undirected(&undirected), Instance::directed(&directed)] {
            let found = eccentricity::solve(&instance).map(|found| found.as_slice().to_vec());
            prop_assert_eq!(found, DistanceMatrix::of(&instance).eccentricities());
        }
    }

    /// Any sources give the right verdict on a graph and a digraph: the check passes the
    /// solve's eccentricities and refuses them with one changed.
    #[test]
    fn the_check_is_right_whatever_the_sources(
        (nodes, pairs, weights) in strongly_connected_pairs(10).prop_flat_map(with_weights),
        sources in prop::collection::vec(any::<prop::sample::Index>(), 0..6),
        tampered in any::<prop::sample::Index>(),
        raise in any::<bool>(),
    ) {
        let (undirected, directed) = (graph(nodes, &pairs), digraph(nodes, &pairs));
        let instances = [
            Instance::undirected(&undirected),
            Instance::weighted_undirected(&undirected, &weights).unwrap(),
            Instance::weighted_directed(&directed, &weights).unwrap(),
        ];
        let sources: Vec<NodeId> = sources.iter().map(|index| NodeId::new(index.index(nodes as usize) as u32)).collect();
        let node = NodeId::new(tampered.index(nodes as usize) as u32);
        for instance in instances {
            let mut by_node = eccentricity::solve(&instance).unwrap().as_slice().to_vec();
            prop_assert_eq!(
                instance.check_eccentricities(&Eccentricities::new(by_node.clone(), sources.clone())),
                Ok(())
            );

            let exact = by_node[node.index()];
            let claimed = if raise || exact == 0 { exact + 1 } else { exact - 1 };
            by_node[node.index()] = claimed;
            prop_assert_eq!(
                instance.check_eccentricities(&Eccentricities::new(by_node, sources.clone())),
                Err(EccentricityViolation::EccentricityMismatch { node, claimed, found: exact })
            );
        }
    }

    #[test]
    fn relabelling_nodes_permutes_the_eccentricities(
        (nodes, pairs, weights) in connected_pairs(12).prop_flat_map(with_weights),
        salt in any::<u64>(),
    ) {
        let new_ids = shuffled(nodes as usize, salt);
        let moved_pairs = relabelled(&pairs, &new_ids);
        let (original, moved) = (graph(nodes, &pairs), graph(nodes, &moved_pairs));
        let (original_digraph, moved_digraph) = (digraph(nodes, &pairs), digraph(nodes, &moved_pairs));
        let instances = [
            (Instance::undirected(&original), Instance::undirected(&moved)),
            (
                Instance::weighted_undirected(&original, &weights).unwrap(),
                Instance::weighted_undirected(&moved, &weights).unwrap(),
            ),
            (Instance::directed(&original_digraph), Instance::directed(&moved_digraph)),
        ];
        for (original, moved) in instances {
            let (before, after) = (eccentricity::solve(&original), eccentricity::solve(&moved));
            match (before, after) {
                (Ok(before), Ok(after)) => {
                    for (node, &new_id) in new_ids.iter().enumerate() {
                        prop_assert_eq!(after.of(NodeId::new(new_id as u32)), before.of(NodeId::new(node as u32)));
                    }
                }
                (before, after) => prop_assert_eq!(before, after),
            }
        }
    }
}

#[test]
fn a_graph_without_nodes_has_no_eccentricities_and_no_radius() {
    let (graph, directed) = (graph(0, &[]), digraph(0, &[]));
    let instances = [
        Instance::undirected(&graph),
        Instance::directed(&directed),
        Instance::weighted_undirected(&graph, &[]).unwrap(),
    ];

    for instance in instances {
        let found = eccentricity::solve(&instance).unwrap();
        assert!(found.as_slice().is_empty());
        assert_eq!(found.radius(), Err(EmptyGraph));
        assert_eq!(found.diameter(), Err(EmptyGraph));
        assert_eq!(found.centre().count(), 0);
        assert_eq!(found.periphery().count(), 0);
    }
}

#[test]
fn a_disconnected_graph_has_an_infinite_eccentricity() {
    // Two triangles, with a self-loop that joins nothing.
    let graph = graph(6, &[(0, 1), (1, 2), (2, 0), (3, 4), (4, 5), (5, 3), (2, 2)]);

    assert_eq!(
        eccentricity::solve(&Instance::undirected(&graph)),
        Err(EccentricityError::Disconnected)
    );
    assert_eq!(
        eccentricity::solve(&Instance::weighted_undirected(&graph, &[1; 7]).unwrap()),
        Err(EccentricityError::Disconnected)
    );
}

#[test]
fn a_digraph_that_is_not_strongly_connected_has_an_infinite_eccentricity() {
    // A directed path: each node reaches those after it only.
    let path = digraph(3, &[(0, 1), (1, 2)]);

    assert_eq!(
        eccentricity::solve(&Instance::directed(&path)),
        Err(EccentricityError::NotStronglyConnected)
    );
    assert_eq!(
        eccentricity::solve(&Instance::weighted_directed(&path, &[1, 1]).unwrap()),
        Err(EccentricityError::NotStronglyConnected)
    );
}

#[test]
fn a_digraph_takes_out_eccentricities() {
    // A directed four-cycle with a chord from 0 to 2: nodes 1 and 2 need 3 steps to reach
    // the node before them, and the chord brings nodes 0 and 3 within 2 of every node.
    let graph = digraph(4, &[(0, 1), (1, 2), (2, 3), (3, 0), (0, 2)]);

    let found = eccentricity::solve(&Instance::directed(&graph)).unwrap();
    assert_eq!(found.as_slice(), [2, 3, 3, 2]);
    assert_eq!(found.centre().collect::<Vec<_>>(), [NodeId::new(0), NodeId::new(3)]);
    assert_eq!(found.sources(), (0..4).map(NodeId::new).collect::<Vec<_>>());
}

#[test]
fn the_lightest_parallel_edge_serves_and_a_self_loop_never_does() {
    // Nodes 0 and 1 joined twice, at weights 5 and 2, and node 1 with a light self-loop.
    let graph = graph(3, &[(0, 1), (1, 0), (1, 1), (1, 2)]);
    let instance = Instance::weighted_undirected(&graph, &[5, 2, 1, 4]).unwrap();

    let found = eccentricity::solve(&instance).unwrap();
    assert_eq!(found.as_slice(), [6, 4, 6]);
    assert_eq!(found.periphery().collect::<Vec<_>>(), [NodeId::new(0), NodeId::new(2)]);
}

#[test]
fn the_check_refuses_a_malformed_result_or_a_disconnected_graph() {
    let triangle = graph(3, &[(0, 1), (1, 2), (2, 0)]);
    let instance = Instance::undirected(&triangle);
    let check = |by_node: &[u64], sources: &[u32]| {
        let sources = sources.iter().copied().map(NodeId::new).collect();
        instance.check_eccentricities(&Eccentricities::new(by_node.to_vec(), sources))
    };

    assert_eq!(check(&[1, 1, 1], &[2]), Ok(()));
    assert_eq!(
        check(&[1, 1], &[0]),
        Err(EccentricityViolation::Length { nodes: 3, length: 2 })
    );
    assert_eq!(
        check(&[1, 1, 1], &[3]),
        Err(EccentricityViolation::UnknownSource { node: NodeId::new(3) })
    );

    // Two edges and an isolated node, which no eccentricities fit.
    let disconnected = graph(3, &[(0, 1), (1, 0)]);
    let unreached = EccentricityViolation::Unreached {
        source: NodeId::new(0),
        node: NodeId::new(2),
    };
    let claimed = Eccentricities::new(vec![1, 1, 0], vec![]);
    assert_eq!(
        Instance::undirected(&disconnected).check_eccentricities(&claimed),
        Err(unreached)
    );
    assert_eq!(
        Instance::directed(&digraph(3, &[(0, 1), (1, 0)])).check_eccentricities(&claimed),
        Err(unreached)
    );
}
