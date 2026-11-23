//! Euler trails and circuits against an oracle over edge orders, and their checker
//! against wrong claims.

use campion_graph::brute_force;
use campion_graph::euler::{EulerOutcome, Instance, Obstruction, Violation, solve};
use campion_graph::generators::{cycle, directed_random_walk, random_walk};
use campion_graph::{ArcId, Digraph, Graph, NodeId};
use campion_testkit::{property_config, shuffled};
use proptest::prelude::*;

fn undirected(nodes: u32, edges: &[[u32; 2]]) -> Instance {
    let (firsts, seconds): (Vec<u32>, Vec<u32>) = edges.iter().map(|&[first, second]| (first, second)).unzip();
    Instance::Undirected(Graph::from_edges(nodes, &firsts, &seconds).unwrap())
}

fn directed(nodes: u32, edges: &[[u32; 2]]) -> Instance {
    let (tails, heads): (Vec<u32>, Vec<u32>) = edges.iter().map(|&[tail, head]| (tail, head)).unzip();
    Instance::Directed(Digraph::from_edges(nodes, &tails, &heads).unwrap())
}

fn arcs(ids: &[u32]) -> Vec<ArcId> {
    ids.iter().copied().map(ArcId::new).collect()
}

fn nodes(ids: &[u32]) -> Vec<NodeId> {
    ids.iter().copied().map(NodeId::new).collect()
}

/// What [`solve`] found, without the trail or the obstruction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Existence {
    Circuit,
    Trail,
    None,
}

/// Solves `instance`, confirms the result with the checker, and returns what it found.
fn checked_existence(instance: &Instance) -> Existence {
    match solve(instance) {
        EulerOutcome::Circuit(circuit) => {
            assert_eq!(instance.check_circuit(&circuit), Ok(()));
            Existence::Circuit
        }
        EulerOutcome::Trail(trail) => {
            assert_eq!(instance.check_trail(&trail), Ok(()));
            assert!(instance.check_circuit(&trail).is_err(), "a trail is open");
            Existence::Trail
        }
        EulerOutcome::Obstruction(obstruction) => {
            assert_eq!(instance.check_obstruction(&obstruction), Ok(()));
            Existence::None
        }
    }
}

fn oracle_existence(instance: &Instance) -> Existence {
    if brute_force::has_euler_circuit(instance).unwrap() {
        Existence::Circuit
    } else if brute_force::has_euler_trail(instance).unwrap() {
        Existence::Trail
    } else {
        Existence::None
    }
}

fn trail_of(instance: &Instance) -> Vec<ArcId> {
    match solve(instance) {
        EulerOutcome::Circuit(trail) | EulerOutcome::Trail(trail) => trail,
        EulerOutcome::Obstruction(obstruction) => panic!("{obstruction:?} rules out every trail"),
    }
}

fn obstruction_of(instance: &Instance) -> Obstruction {
    match solve(instance) {
        EulerOutcome::Obstruction(obstruction) => obstruction,
        outcome => panic!("{outcome:?} is a trail"),
    }
}

/// A graph or digraph of at most `max_nodes` nodes and `max_edges` edges, with any ends,
/// so self-loops and parallel edges are common.
fn small_instance(max_nodes: u32, max_edges: usize) -> impl Strategy<Value = Instance> {
    (1..=max_nodes, any::<bool>()).prop_flat_map(move |(nodes, is_directed)| {
        prop::collection::vec([0..nodes, 0..nodes], 0..=max_edges).prop_map(move |edges| {
            if is_directed {
                directed(nodes, &edges)
            } else {
                undirected(nodes, &edges)
            }
        })
    })
}

fn edges_of(instance: &Instance) -> Vec<[u32; 2]> {
    let edges = match instance {
        Instance::Undirected(graph) => graph.edges(),
        Instance::Directed(graph) => graph.edges(),
    };
    edges.iter().map(|ends| ends.map(|node| node.index() as u32)).collect()
}

fn permuted(instance: &Instance, salt: u64) -> Instance {
    let edges = edges_of(instance);
    let permuted: Vec<[u32; 2]> = shuffled(edges.len(), salt)
        .into_iter()
        .map(|index| edges[index])
        .collect();
    match instance {
        Instance::Undirected(graph) => undirected(graph.node_count(), &permuted),
        Instance::Directed(graph) => directed(graph.node_count(), &permuted),
    }
}

#[test]
fn even_degrees_give_a_circuit_through_every_edge() {
    // Two triangles that share node 0.
    let instance = undirected(5, &[[0, 1], [1, 2], [2, 0], [0, 3], [3, 4], [4, 0]]);

    let EulerOutcome::Circuit(circuit) = solve(&instance) else {
        panic!("every node has even degree");
    };
    assert_eq!(circuit.len(), 6);
    assert_eq!(instance.check_circuit(&circuit), Ok(()));
}

#[test]
fn two_odd_nodes_give_a_trail_from_the_first_of_them() {
    // A path 0-1-2 with a triangle 1-3-4 on node 1: nodes 0 and 2 are odd.
    let instance = undirected(5, &[[1, 3], [3, 4], [4, 1], [0, 1], [1, 2]]);

    let EulerOutcome::Trail(trail) = solve(&instance) else {
        panic!("two odd nodes rule out a circuit");
    };
    assert_eq!(instance.check_trail(&trail), Ok(()));
    // Edge 3 is traversed forward, from node 0.
    assert_eq!(trail[0], ArcId::new(6));
}

#[test]
fn a_digraph_trail_starts_at_the_node_with_an_arc_to_spare() {
    // 2 -> 0 -> 1 -> 2 -> 3: node 2 has one more arc out than in.
    let instance = directed(4, &[[0, 1], [1, 2], [2, 0], [2, 3]]);

    let EulerOutcome::Trail(trail) = solve(&instance) else {
        panic!("node 2 has an arc to spare");
    };
    assert_eq!(instance.check_trail(&trail), Ok(()));
    assert_eq!(trail, arcs(&[4, 0, 2, 6]));
}

#[test]
fn a_self_loop_is_traversed() {
    let instance = undirected(2, &[[0, 1], [1, 1], [1, 0]]);

    let circuit = trail_of(&instance);

    assert_eq!(circuit.len(), 3);
    assert!(circuit.iter().any(|arc| arc.edge().index() == 1));
    assert_eq!(instance.check_circuit(&circuit), Ok(()));
}

#[test]
fn a_lone_self_loop_is_a_circuit_of_one_arc() {
    for instance in [undirected(3, &[[2, 2]]), directed(3, &[[2, 2]])] {
        assert_eq!(solve(&instance), EulerOutcome::Circuit(arcs(&[0])));
    }
}

#[test]
fn parallel_edges_are_traversed_separately() {
    let instance = directed(2, &[[0, 1], [1, 0], [0, 1], [1, 0]]);

    let circuit = trail_of(&instance);

    assert_eq!(circuit.len(), 4);
    assert_eq!(instance.check_circuit(&circuit), Ok(()));
}

#[test]
fn a_graph_without_edges_has_the_empty_circuit() {
    for instance in [undirected(0, &[]), undirected(3, &[]), directed(3, &[])] {
        assert_eq!(solve(&instance), EulerOutcome::Circuit(Vec::new()));
        assert_eq!(instance.check_circuit(&[]), Ok(()));
    }
}

#[test]
fn four_odd_nodes_are_the_obstruction() {
    // A star with three leaves, and an isolated node 4.
    let instance = undirected(5, &[[0, 1], [0, 2], [0, 3]]);

    let obstruction = obstruction_of(&instance);

    assert_eq!(obstruction, Obstruction::Unbalanced(nodes(&[0, 1, 2, 3])));
    assert_eq!(instance.check_obstruction(&obstruction), Ok(()));
}

#[test]
fn a_node_two_arcs_out_of_balance_is_an_obstruction() {
    let instance = directed(3, &[[0, 1], [0, 2]]);

    let obstruction = obstruction_of(&instance);

    assert_eq!(obstruction, Obstruction::Unbalanced(nodes(&[0, 1, 2])));
    assert_eq!(instance.check_obstruction(&obstruction), Ok(()));
}

#[test]
fn edges_in_two_components_are_an_obstruction() {
    for instance in [
        undirected(7, &[[0, 1], [1, 2], [2, 0], [4, 5], [5, 6], [6, 4]]),
        directed(7, &[[0, 1], [1, 2], [2, 0], [4, 5], [5, 6], [6, 4]]),
        undirected(2, &[[0, 0], [1, 1]]),
    ] {
        let obstruction = obstruction_of(&instance);

        assert!(matches!(obstruction, Obstruction::Disconnected(_)), "{obstruction:?}");
        assert_eq!(instance.check_obstruction(&obstruction), Ok(()));
    }
}

/// The walk is a loop, not a recursion, so a trail of a million edges fits the stack.
#[test]
fn a_cycle_of_a_million_nodes_is_one_circuit() {
    let nodes = 1_000_000;
    let graph = cycle(nodes).unwrap();
    let (tails, heads): (Vec<u32>, Vec<u32>) = (0..nodes).map(|node| (node, (node + 1) % nodes)).unzip();
    let digraph = Digraph::from_edges(nodes, &tails, &heads).unwrap();

    for instance in [Instance::Undirected(graph), Instance::Directed(digraph)] {
        let EulerOutcome::Circuit(circuit) = solve(&instance) else {
            panic!("a cycle is a circuit");
        };
        assert_eq!(circuit.len(), nodes as usize);
        assert_eq!(instance.check_circuit(&circuit), Ok(()));
    }
}

#[test]
fn a_wrong_trail_is_refused() {
    // The triangle 0-1-2, whose circuit 0, 2, 4 runs 0 -> 1 -> 2 -> 0.
    let triangle = undirected(3, &[[0, 1], [1, 2], [2, 0]]);
    assert_eq!(triangle.check_circuit(&arcs(&[0, 2, 4])), Ok(()));
    assert_eq!(triangle.check_circuit(&arcs(&[5, 3, 1])), Ok(()));

    let refusals = [
        (arcs(&[0, 2, 6]), Violation::UnknownArc { position: 2 }),
        (arcs(&[0, 1, 2]), Violation::RepeatedEdge { position: 1 }),
        (arcs(&[0, 4, 2]), Violation::Gap { position: 1 }),
        (arcs(&[0, 2]), Violation::MissingEdge { edge: 2 }),
    ];
    for (trail, violation) in refusals {
        assert_eq!(triangle.check_trail(&trail), Err(violation), "{trail:?}");
    }

    let path = undirected(3, &[[0, 1], [1, 2]]);
    assert_eq!(path.check_trail(&arcs(&[0, 2])), Ok(()));
    assert_eq!(path.check_circuit(&arcs(&[0, 2])), Err(Violation::Open));

    let directed_triangle = directed(3, &[[0, 1], [1, 2], [2, 0]]);
    assert_eq!(
        directed_triangle.check_trail(&arcs(&[5, 3, 1])),
        Err(Violation::BackwardArc { position: 0 })
    );
}

#[test]
fn a_wrong_obstruction_is_refused() {
    // Nodes 0, 1, 2 and 3 of the star are odd, and node 4 has no edge.
    let star = undirected(5, &[[0, 1], [0, 2], [0, 3]]);
    let refusals = [
        (
            Obstruction::Unbalanced(nodes(&[0, 1])),
            Violation::SmallImbalance { total: 2 },
        ),
        (
            Obstruction::Unbalanced(nodes(&[0, 1, 4, 2])),
            Violation::BalancedNode { node: NodeId::new(4) },
        ),
        (
            Obstruction::Unbalanced(nodes(&[0, 1, 1, 2])),
            Violation::RepeatedNode { node: NodeId::new(1) },
        ),
        (
            Obstruction::Unbalanced(nodes(&[0, 1, 2, 5])),
            Violation::UnknownNode { node: NodeId::new(5) },
        ),
        (
            Obstruction::Disconnected(nodes(&[1, 3]).try_into().unwrap()),
            Violation::Connected,
        ),
        (
            Obstruction::Disconnected(nodes(&[1, 4]).try_into().unwrap()),
            Violation::NoEdge { node: NodeId::new(4) },
        ),
    ];
    for (obstruction, violation) in refusals {
        assert_eq!(star.check_obstruction(&obstruction), Err(violation), "{obstruction:?}");
    }

    // A directed path is out of balance by one at each end, which a trail allows.
    let path = directed(3, &[[0, 1], [1, 2]]);
    assert_eq!(
        path.check_obstruction(&Obstruction::Unbalanced(nodes(&[0, 2]))),
        Err(Violation::SmallImbalance { total: 2 })
    );
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn existence_agrees_with_the_oracle(instance in small_instance(5, 9)) {
        prop_assert_eq!(checked_existence(&instance), oracle_existence(&instance));
    }

    #[test]
    fn permuting_the_edges_leaves_existence_unchanged(instance in small_instance(8, 24), salt: u64) {
        prop_assert_eq!(checked_existence(&permuted(&instance, salt)), checked_existence(&instance));
    }

    #[test]
    fn a_random_walk_is_a_trail(nodes in 1..50_u32, edges in 0..200_u32, closed: bool, seed: u64) {
        for instance in [
            Instance::Undirected(random_walk(nodes, edges, closed, seed).unwrap()),
            Instance::Directed(directed_random_walk(nodes, edges, closed, seed).unwrap()),
        ] {
            let in_order: Vec<ArcId> = (0..edges).map(|edge| ArcId::new(2 * edge)).collect();
            prop_assert_eq!(instance.check_trail(&in_order), Ok(()));
            let existence = checked_existence(&instance);
            prop_assert_ne!(existence, Existence::None);
            if closed {
                prop_assert_eq!(existence, Existence::Circuit);
            }
        }
    }
}
