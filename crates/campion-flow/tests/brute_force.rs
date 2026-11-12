//! The oracle on small generated networks and on hand-built ones, with every result
//! confirmed by the checks.

use campion_flow::brute_force::{BruteForceError, solve};
use campion_flow::generators::small_network;
use campion_flow::{Arc, FlowOutcome, INFINITE_CAPACITY, InfeasibleCut, Network, OptimalFlow};
use campion_graph::Digraph;

/// The outcomes of the oracle on the small networks of a few hundred seeds, each
/// confirmed by its check.
fn checked_outcomes() -> Vec<FlowOutcome<i64>> {
    let mut outcomes = Vec::new();
    for seed in 0..600 {
        let nodes = (seed % 6) as u32;
        let edges = if nodes == 0 { 0 } else { (seed / 6 % 10) as u32 };
        let network = small_network(nodes, edges, seed).unwrap();
        let outcome = solve(&network).unwrap();
        let checked = match &outcome {
            FlowOutcome::Optimal(optimal) => network.check_optimal(optimal).map(|_| ()),
            FlowOutcome::Infeasible(cut) => network.check_infeasible(cut),
            FlowOutcome::Unbounded(unbounded) => network.check_unbounded(unbounded),
        };
        assert_eq!(checked, Ok(()), "seed {seed}: {network:?} gave {outcome:?}");
        outcomes.push(outcome);
    }
    outcomes
}

#[test]
fn every_result_on_small_networks_passes_its_check_and_every_outcome_occurs() {
    let outcomes = checked_outcomes();

    let count = |is_kind: fn(&FlowOutcome<i64>) -> bool| outcomes.iter().filter(|&outcome| is_kind(outcome)).count();
    assert!(count(|outcome| matches!(outcome, FlowOutcome::Optimal(_))) > 0);
    assert!(count(|outcome| matches!(outcome, FlowOutcome::Infeasible(_))) > 0);
    assert!(count(|outcome| matches!(outcome, FlowOutcome::Unbounded(_))) > 0);
}

#[test]
fn negative_cycles_of_finite_arcs_are_cancelled() {
    // A circulation round nodes 0 and 1 earns 2 a unit, up to the capacity of 3 of edge 0,
    // and a self-loop of negative cost fills up on its own.
    let graph = Digraph::from_edges(2, &[0, 1, 1], &[1, 0, 1]).unwrap();
    let arcs = vec![
        Arc {
            lower: 0,
            capacity: 3,
            cost: -3,
        },
        Arc {
            lower: 0,
            capacity: INFINITE_CAPACITY,
            cost: 1,
        },
        Arc {
            lower: 1,
            capacity: 4,
            cost: -1,
        },
    ];
    let network = Network::new(graph, vec![0, 0], arcs).unwrap();

    let FlowOutcome::Optimal(optimal) = solve(&network).unwrap() else {
        panic!("the network is feasible and bounded")
    };

    assert_eq!(optimal.flows, [3, 3, 4]);
    assert_eq!(network.check_optimal(&optimal), Ok(-10));
}

#[test]
fn lower_bounds_alone_can_make_a_network_infeasible() {
    let graph = Digraph::from_edges(2, &[0], &[1]).unwrap();
    let network = Network::new(
        graph,
        vec![0, 0],
        vec![Arc {
            lower: 1,
            capacity: 2,
            cost: 0,
        }],
    )
    .unwrap();

    let outcome = solve(&network).unwrap();

    assert_eq!(
        outcome,
        FlowOutcome::Infeasible(InfeasibleCut {
            inside: vec![true, false]
        })
    );
}

#[test]
fn a_network_without_nodes_has_the_empty_flow() {
    let network = Network::<i64>::new(Digraph::from_edges(0, &[], &[]).unwrap(), vec![], vec![]).unwrap();

    let outcome = solve(&network).unwrap();

    let empty = OptimalFlow {
        flows: vec![],
        potentials: vec![],
    };
    assert_eq!(outcome, FlowOutcome::Optimal(empty));
}

#[test]
fn a_large_network_exceeds_the_step_budget() {
    // Listing a path's edges from its end makes Bellman-Ford take a round per node.
    let nodes = 3000;
    let tails: Vec<u32> = (0..nodes - 1).rev().collect();
    let heads: Vec<u32> = (1..nodes).rev().collect();
    let graph = Digraph::from_edges(nodes, &tails, &heads).unwrap();
    let arcs = vec![
        Arc {
            lower: 0,
            capacity: 1,
            cost: -1
        };
        nodes as usize - 1
    ];
    let network = Network::new(graph, vec![0; nodes as usize], arcs).unwrap();

    assert_eq!(solve(&network), Err(BruteForceError::TooManyArcSteps));
}
