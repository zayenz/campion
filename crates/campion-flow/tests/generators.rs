//! The seeded generators: determinism, the variety of the small networks, and the
//! sizes and feasibility of NETGEN-like ones.

use campion_flow::brute_force::solve;
use campion_flow::generators::{GeneratorError, Netgen, small_network};
use campion_flow::{FlowOutcome, Network};
use campion_graph::NodeId;

const NETGEN: Netgen = Netgen {
    nodes: 30,
    arcs: 120,
    sources: 4,
    sinks: 6,
    supply: 200,
    min_cost: -5,
    max_cost: 40,
    max_capacity: 30,
};

#[test]
fn a_seed_fixes_the_network() {
    assert_eq!(small_network(5, 9, 3), small_network(5, 9, 3));
    assert_ne!(small_network(5, 9, 3), small_network(5, 9, 4));
    assert_eq!(NETGEN.generate(11), NETGEN.generate(11));
    assert_ne!(NETGEN.generate(11), NETGEN.generate(12));
}

#[test]
fn small_networks_show_every_awkward_case() {
    let networks: Vec<Network<i64>> = (0..200).map(|seed| small_network(4, 6, seed).unwrap()).collect();
    let any = |has: &dyn Fn(&Network<i64>) -> bool| networks.iter().any(has);

    assert!(any(&|network| network.arcs().iter().any(|arc| arc.lower > 0)));
    assert!(any(&|network| network.arcs().iter().any(|arc| arc.is_infinite())));
    assert!(any(&|network| network.arcs().iter().any(|arc| arc.cost < 0)));
    assert!(any(&|network| network
        .graph()
        .edges()
        .iter()
        .any(|[tail, head]| tail == head)));
    assert!(any(&|network| network.supplies().iter().all(|&supply| supply == 0)));
    // A node that no edge touches is a component of its own.
    assert!(any(&|network| {
        let touched = |node| network.graph().edges().iter().any(|ends| ends.contains(&node));
        !network.graph().edges().is_empty() && (0..4).any(|node| !touched(NodeId::new(node)))
    }));
}

#[test]
fn a_netgen_network_has_the_requested_sizes_and_is_feasible() {
    for seed in 0..20 {
        let network = NETGEN.generate(seed).unwrap();

        assert_eq!(network.graph().node_count(), 30);
        assert_eq!(network.graph().edge_count(), 120);
        let supplies = network.supplies();
        assert!(supplies[..4].iter().all(|&supply| supply > 0));
        assert_eq!(supplies[..4].iter().sum::<i64>(), 200);
        assert!(supplies[4..24].iter().all(|&supply| supply == 0));
        assert!(supplies[24..].iter().all(|&supply| supply < 0));
        let FlowOutcome::Optimal(optimal) = solve(&network).unwrap() else {
            panic!("seed {seed} gave a network that is not feasible and bounded")
        };
        assert!(network.check_optimal(&optimal).is_ok());
    }
}

#[test]
fn a_netgen_network_needs_terminals_that_fit_and_a_skeleton() {
    let with = |change: fn(&mut Netgen)| {
        let mut netgen = NETGEN;
        change(&mut netgen);
        netgen.generate(0).unwrap_err()
    };

    assert!(matches!(
        with(|netgen| netgen.sinks = 0),
        GeneratorError::Terminals { .. }
    ));
    assert!(matches!(
        with(|netgen| netgen.sources = 25),
        GeneratorError::Terminals { .. }
    ));
    assert_eq!(
        with(|netgen| netgen.arcs = 28),
        GeneratorError::TooFewArcs { arcs: 28, skeleton: 29 }
    );
    assert_eq!(with(|netgen| netgen.max_capacity = 0), GeneratorError::Ranges);
    // Each of the six sinks needs a demand of at least 1.
    assert_eq!(with(|netgen| netgen.supply = 5), GeneratorError::Ranges);
}
