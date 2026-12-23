//! The seeded generators: determinism, the variety of the small networks, and the
//! sizes and feasibility of NETGEN-, GRIDGEN- and GOTO-like ones.

use campion_flow::brute_force::{BruteForceError, solve};
use campion_flow::generators::{GeneratorError, Goto, Gridgen, Netgen, small_network};
use campion_flow::{FlowOutcome, Network, ssp};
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

/// 5 rows of 8 nodes, whose grid has 2(5 · 7 + 8 · 4) = 134 arcs.
const GRIDGEN: Gridgen = Gridgen {
    rows: 5,
    columns: 8,
    arcs: 200,
    sources: 3,
    sinks: 4,
    supply: 150,
    min_cost: 1,
    max_cost: 60,
    max_capacity: 20,
};

/// 4 rows of 6 nodes, whose torus has 48 arcs.
const GOTO: Goto = Goto {
    rows: 4,
    columns: 6,
    arcs: 100,
    max_cost: 50,
    max_capacity: 30,
};

#[test]
fn a_seed_fixes_the_network() {
    assert_eq!(small_network(5, 9, 3), small_network(5, 9, 3));
    assert_ne!(small_network(5, 9, 3), small_network(5, 9, 4));
    assert_eq!(NETGEN.generate(11), NETGEN.generate(11));
    assert_ne!(NETGEN.generate(11), NETGEN.generate(12));
    assert_eq!(GRIDGEN.generate(11), GRIDGEN.generate(11));
    assert_ne!(GRIDGEN.generate(11), GRIDGEN.generate(12));
    assert_eq!(GOTO.generate(11), GOTO.generate(11));
    assert_ne!(GOTO.generate(11), GOTO.generate(12));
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

#[test]
fn a_gridgen_network_has_its_terminals_in_the_outer_columns_and_is_feasible() {
    for seed in 0..20 {
        let network = GRIDGEN.generate(seed).unwrap();

        assert_eq!(network.graph().node_count(), 40);
        assert_eq!(network.graph().edge_count(), 200);
        let supplies = network.supplies();
        let in_column = |column: usize| supplies.iter().skip(column).step_by(8);
        assert_eq!(in_column(0).filter(|&&supply| supply > 0).count(), 3);
        assert_eq!(in_column(0).sum::<i64>(), 150);
        assert_eq!(in_column(7).filter(|&&supply| supply < 0).count(), 4);
        assert_eq!(in_column(7).sum::<i64>(), -150);
        assert_eq!(supplies.iter().filter(|&&supply| supply != 0).count(), 7);
        assert_optimal(&network, seed);
    }
}

#[test]
fn a_goto_network_supplies_a_maximum_flow_from_its_corner_to_its_middle() {
    for seed in 0..20 {
        let network = GOTO.generate(seed).unwrap();

        assert_eq!(network.graph().node_count(), 24);
        assert_eq!(network.graph().edge_count(), 100);
        // The sink is in row 2 and column 3.
        let supplies = network.supplies();
        let supply = supplies[0];
        assert!(supply > 0);
        assert_eq!(supplies[15], -supply);
        assert_eq!(supplies.iter().filter(|&&supply| supply != 0).count(), 2);
        assert_optimal(&network, seed);

        // One more unit has nowhere to go.
        let mut raised = supplies.to_vec();
        raised[0] += 1;
        raised[15] -= 1;
        let raised = Network::new(network.graph().clone(), raised, network.arcs().to_vec()).unwrap();
        assert!(
            matches!(ssp::solve(&raised), Ok(FlowOutcome::Infeasible(_))),
            "seed {seed}"
        );
    }
}

#[test]
fn tiny_grid_and_torus_networks_agree_with_the_oracle() {
    let gridgen = Gridgen {
        rows: 2,
        columns: 3,
        arcs: 18,
        sources: 2,
        sinks: 1,
        supply: 6,
        min_cost: 1,
        max_cost: 9,
        max_capacity: 4,
    };
    let goto = Goto {
        rows: 2,
        columns: 3,
        arcs: 16,
        max_cost: 9,
        max_capacity: 4,
    };
    let mut oracle_checks = 0;
    for seed in 0..10 {
        for network in [gridgen.generate(seed).unwrap(), goto.generate(seed).unwrap()] {
            let FlowOutcome::Optimal(optimal) = ssp::solve(&network).unwrap() else {
                panic!("seed {seed} gave a network that is not feasible and bounded")
            };
            let cost = network.check_optimal(&optimal).unwrap();
            match solve(&network) {
                Ok(FlowOutcome::Optimal(oracle)) => {
                    assert_eq!(network.check_optimal(&oracle), Ok(cost), "seed {seed}");
                    oracle_checks += 1;
                }
                Err(BruteForceError::TooManyArcSteps) => {}
                Ok(outcome) => panic!("seed {seed}: the oracle gave {outcome:?}"),
            }
        }
    }
    assert!(oracle_checks > 10);
}

#[test]
fn grid_and_torus_networks_need_a_shape_terminals_and_arcs_that_fit() {
    let gridgen = |change: fn(&mut Gridgen)| {
        let mut gridgen = GRIDGEN;
        change(&mut gridgen);
        gridgen.generate(0).unwrap_err()
    };
    assert_eq!(
        gridgen(|gridgen| gridgen.rows = 1),
        GeneratorError::Shape { rows: 1, columns: 8 }
    );
    assert_eq!(
        gridgen(|gridgen| gridgen.columns = u32::MAX),
        GeneratorError::Shape {
            rows: 5,
            columns: u32::MAX
        }
    );
    // Each column has only five rows.
    assert!(matches!(
        gridgen(|gridgen| gridgen.sinks = 6),
        GeneratorError::Terminals { .. }
    ));
    assert!(matches!(
        gridgen(|gridgen| gridgen.sources = 0),
        GeneratorError::Terminals { .. }
    ));
    assert_eq!(
        gridgen(|gridgen| gridgen.arcs = 133),
        GeneratorError::TooFewArcs {
            arcs: 133,
            skeleton: 134
        }
    );
    assert_eq!(gridgen(|gridgen| gridgen.min_cost = 61), GeneratorError::Ranges);
    assert_eq!(gridgen(|gridgen| gridgen.supply = 3), GeneratorError::Ranges);

    let goto = |change: fn(&mut Goto)| {
        let mut goto = GOTO;
        change(&mut goto);
        goto.generate(0).unwrap_err()
    };
    assert_eq!(
        goto(|goto| goto.columns = 0),
        GeneratorError::Shape { rows: 4, columns: 0 }
    );
    assert_eq!(
        goto(|goto| goto.arcs = 47),
        GeneratorError::TooFewArcs { arcs: 47, skeleton: 48 }
    );
    assert_eq!(goto(|goto| goto.max_cost = 0), GeneratorError::Ranges);
    assert_eq!(goto(|goto| goto.max_capacity = i64::MAX), GeneratorError::Ranges);
}

/// Requires successive shortest paths to find an optimal flow of `network` that its check
/// accepts.
fn assert_optimal(network: &Network<i64>, seed: u64) {
    let FlowOutcome::Optimal(optimal) = ssp::solve(network).unwrap() else {
        panic!("seed {seed} gave a network that is not feasible and bounded")
    };
    assert!(network.check_optimal(&optimal).is_ok(), "seed {seed}");
}
