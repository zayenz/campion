//! Howard's minimum mean cycle against Karp's oracle, and the checks against wrong claims.

use campion_graph::generators::{directed_gnm, fill_weights};
use campion_graph::{Digraph, EdgeId, NodeId};
use campion_path_search::brute_force::minimum_cycle_mean;
use campion_path_search::min_mean_cycle::{Instance, Mean, MeanCycle, MinMeanCycleOutcome, Violation, solve};
use campion_path_search::single_source::{CycleViolation, PathError};
use campion_testkit::{property_config, shuffled};
use proptest::prelude::*;

const INFINITE: i64 = i64::MAX;

/// An edge of a test graph: its source, its target and its weight.
type Edge = (u32, u32, i64);

fn digraph(nodes: u32, edges: &[Edge]) -> (Digraph, Vec<i64>) {
    let (sources, targets): (Vec<u32>, Vec<u32>) = edges.iter().map(|edge| (edge.0, edge.1)).unzip();
    let weights = edges.iter().map(|edge| edge.2).collect();
    (Digraph::from_edges(nodes, &sources, &targets).unwrap(), weights)
}

fn mean(weight: i64, arcs: u32) -> Mean {
    Mean::new(weight, arcs).unwrap()
}

/// Solves the instance, checks the result and compares its mean with Karp's oracle.
fn assert_agrees_with_karp(instance: &Instance<'_>) -> MinMeanCycleOutcome {
    let outcome = solve(instance);
    match &outcome {
        MinMeanCycleOutcome::Optimal(found) => {
            assert_eq!(instance.check_mean_cycle(found), Ok(()));
            assert_eq!(Some(found.mean), minimum_cycle_mean(instance));
        }
        MinMeanCycleOutcome::Infeasible { order } => {
            assert_eq!(instance.check_acyclic(order), Ok(()));
            assert_eq!(minimum_cycle_mean(instance), None);
        }
    }
    outcome
}

fn optimal(outcome: MinMeanCycleOutcome) -> MeanCycle {
    match outcome {
        MinMeanCycleOutcome::Optimal(found) => found,
        MinMeanCycleOutcome::Infeasible { order } => panic!("expected a cycle, got the order {order:?}"),
    }
}

/// A case of up to seven nodes and fourteen edges, which can be self-loops, parallel,
/// negative and infinite, and so give several strongly connected components.
fn case() -> impl Strategy<Value = (u32, Vec<Edge>)> {
    let weight = prop_oneof![7 => -3_i64..=5, 1 => Just(INFINITE)];
    (1..=7_u32).prop_flat_map(move |nodes| {
        let edge = (0..nodes, 0..nodes, weight.clone());
        (Just(nodes), prop::collection::vec(edge, 0..=14))
    })
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn any_digraph_agrees_with_karp((nodes, edges) in case()) {
        let (graph, weights) = digraph(nodes, &edges);
        assert_agrees_with_karp(&Instance::new(&graph, &weights).unwrap());
    }

    #[test]
    fn permuting_the_edges_leaves_the_mean_unchanged((nodes, edges) in case(), salt: u64) {
        let permuted: Vec<Edge> = shuffled(edges.len(), salt).into_iter().map(|position| edges[position]).collect();
        let (graph, weights) = digraph(nodes, &edges);
        let (permuted_graph, permuted_weights) = digraph(nodes, &permuted);

        let mean_of = |graph: &Digraph, weights: &[i64]| match solve(&Instance::new(graph, weights).unwrap()) {
            MinMeanCycleOutcome::Optimal(found) => Some(found.mean),
            MinMeanCycleOutcome::Infeasible { .. } => None,
        };

        prop_assert_eq!(mean_of(&graph, &weights), mean_of(&permuted_graph, &permuted_weights));
    }
}

#[test]
fn larger_generated_digraphs_agree_with_karp() {
    let mut cycles = 0;
    for seed in 0..20 {
        let graph = directed_gnm(60, 90, seed).unwrap();
        let mut weights = vec![0; graph.edge_count() as usize];
        fill_weights(&mut weights, -50..=100, seed + 1).unwrap();
        let outcome = assert_agrees_with_karp(&Instance::new(&graph, &weights).unwrap());
        cycles += usize::from(matches!(outcome, MinMeanCycleOutcome::Optimal(_)));
    }
    assert!(cycles > 10, "only {cycles} digraphs have a cycle");
}

/// Three components in a chain: a cycle of nodes 0 and 1 of mean 5 / 2, a self-loop on
/// node 2 of mean 4, and a cycle of nodes 3, 4 and 5 of mean 1 / 3, which is least. Arcs
/// of weight −20 lead from each component to the next.
fn chain_of_components() -> (Digraph, Vec<i64>) {
    digraph(
        6,
        &[
            (0, 1, 2),
            (1, 0, 3),
            (1, 2, -20),
            (2, 2, 4),
            (2, 3, -20),
            (3, 4, 1),
            (4, 5, -2),
            (5, 3, 2),
            (4, 3, 7),
        ],
    )
}

#[test]
fn the_least_mean_can_lie_in_a_later_component() {
    let (graph, weights) = chain_of_components();
    let instance = Instance::new(&graph, &weights).unwrap();

    let found = optimal(assert_agrees_with_karp(&instance));

    assert_eq!(found.mean, mean(1, 3));
    assert_eq!(found.cycle.edges.len(), 3);
    assert!(found.potentials.iter().all(|&potential| potential <= 0));
}

#[test]
fn parallel_arcs_and_a_lighter_self_loop_are_compared() {
    // The parallel arcs back from node 1 give means 3 / 2 and 0, and the self-loop on
    // node 1 has mean −1 / 1.
    let (graph, weights) = digraph(2, &[(0, 1, 1), (1, 0, 2), (1, 0, -1), (1, 1, -1)]);
    let instance = Instance::new(&graph, &weights).unwrap();

    let found = optimal(assert_agrees_with_karp(&instance));

    assert_eq!(found.mean, mean(-1, 1));
    assert_eq!(found.cycle.edges, [EdgeId::new(3)]);
}

#[test]
fn an_acyclic_digraph_is_infeasible_with_a_checked_order() {
    // An infinite arc back from node 2 to node 0 closes no cycle.
    let (graph, weights) = digraph(3, &[(1, 2, 1), (0, 1, -4), (2, 0, INFINITE)]);
    let instance = Instance::new(&graph, &weights).unwrap();

    let MinMeanCycleOutcome::Infeasible { order } = assert_agrees_with_karp(&instance) else {
        panic!("the finite arcs close no cycle");
    };

    assert_eq!(order, [NodeId::new(0), NodeId::new(1), NodeId::new(2)]);
}

#[test]
fn a_wrong_order_is_refused() {
    let (graph, weights) = digraph(3, &[(1, 2, 1), (0, 1, -4), (2, 2, INFINITE)]);
    let instance = Instance::new(&graph, &weights).unwrap();
    let nodes = |ids: &[u32]| ids.iter().copied().map(NodeId::new).collect::<Vec<_>>();

    assert_eq!(
        instance.check_acyclic(&nodes(&[0, 1])),
        Err(Violation::OrderLength { nodes: 3, order: 2 })
    );
    assert_eq!(
        instance.check_acyclic(&nodes(&[0, 1, 3])),
        Err(Violation::UnknownNode { node: NodeId::new(3) })
    );
    assert_eq!(
        instance.check_acyclic(&nodes(&[0, 1, 1])),
        Err(Violation::RepeatedNode { node: NodeId::new(1) })
    );
    assert_eq!(
        instance.check_acyclic(&nodes(&[0, 2, 1])),
        Err(Violation::BackwardEdge { edge: EdgeId::new(0) })
    );

    // A self-loop of finite weight runs backwards in every order.
    let (graph, weights) = digraph(1, &[(0, 0, 3)]);
    let instance = Instance::new(&graph, &weights).unwrap();
    assert_eq!(
        instance.check_acyclic(&nodes(&[0])),
        Err(Violation::BackwardEdge { edge: EdgeId::new(0) })
    );
}

#[test]
fn a_cycle_that_is_not_closed_is_refused() {
    let (graph, weights) = chain_of_components();
    let instance = Instance::new(&graph, &weights).unwrap();
    let mut found = optimal(solve(&instance));
    found.cycle.edges.pop();

    assert!(matches!(
        instance.check_mean_cycle(&found),
        Err(Violation::Cycle(CycleViolation::Open { .. }))
    ));
}

#[test]
fn a_cycle_of_another_mean_is_refused() {
    let (graph, weights) = chain_of_components();
    let instance = Instance::new(&graph, &weights).unwrap();
    let found = optimal(solve(&instance));

    // The same mean in other terms is accepted, with potentials for those terms, and
    // another mean refused.
    let doubled = MeanCycle {
        mean: mean(2, 6),
        potentials: found.potentials.iter().map(|potential| 2 * potential).collect(),
        ..found.clone()
    };
    assert_eq!(instance.check_mean_cycle(&doubled), Ok(()));
    let higher = MeanCycle {
        mean: mean(2, 3),
        ..found.clone()
    };
    assert_eq!(instance.check_mean_cycle(&higher), Err(Violation::WrongMean));

    // The cycle of nodes 0 and 1 is a cycle, but of mean 5 / 2.
    let other = MeanCycle {
        cycle: campion_path_search::single_source::Cycle {
            start: NodeId::new(0),
            edges: vec![EdgeId::new(0), EdgeId::new(1)],
        },
        ..found
    };
    assert_eq!(instance.check_mean_cycle(&other), Err(Violation::WrongMean));
}

#[test]
fn tampered_potentials_are_refused() {
    let (graph, weights) = chain_of_components();
    let instance = Instance::new(&graph, &weights).unwrap();
    let found = optimal(solve(&instance));

    let mut short = found.clone();
    short.potentials.pop();
    assert_eq!(
        instance.check_mean_cycle(&short),
        Err(Violation::PotentialCount {
            nodes: 6,
            potentials: 5
        })
    );

    // Raising the potential of node 3, at the head of the arc of weight −20 into its
    // component, must break that arc or one inside the component.
    let mut raised = found.clone();
    raised.potentials[3] += 1_000;
    assert!(matches!(
        instance.check_mean_cycle(&raised),
        Err(Violation::NegativeReducedWeight { .. })
    ));

    // The potentials are for the weights scaled by the claimed mean's terms.
    let other_terms = MeanCycle {
        mean: mean(2, 6),
        ..found
    };
    assert!(matches!(
        instance.check_mean_cycle(&other_terms),
        Err(Violation::NegativeReducedWeight { .. })
    ));
}

#[test]
fn weights_that_could_overflow_once_scaled_are_refused() {
    // With two nodes the scaled rule accepts magnitudes up to 2⁵⁸ − 1, where the
    // single-source rule accepts up to 2⁶⁰ − 1.
    let largest = (1_i64 << 58) - 1;
    for (weight, expected) in [
        (largest, true),
        (-largest, true),
        (largest + 1, false),
        (-(largest + 1), false),
        (1 << 59, false),
    ] {
        let (graph, weights) = digraph(2, &[(0, 1, weight), (1, 0, 0)]);
        let instance = Instance::new(&graph, &weights);
        assert_eq!(instance.is_ok(), expected, "{weight}");
        if !expected {
            assert_eq!(instance.unwrap_err(), PathError::Overflow);
        }
    }

    let (graph, weights) = digraph(2, &[(0, 1, largest), (1, 0, -largest)]);
    let instance = Instance::new(&graph, &weights).unwrap();
    assert_eq!(optimal(assert_agrees_with_karp(&instance)).mean, mean(0, 2));
}

#[test]
fn an_empty_digraph_is_infeasible() {
    let (graph, weights) = digraph(0, &[]);
    let instance = Instance::new(&graph, &weights).unwrap();

    assert_eq!(
        assert_agrees_with_karp(&instance),
        MinMeanCycleOutcome::Infeasible { order: vec![] }
    );
}

#[test]
fn means_compare_as_rationals() {
    assert_eq!(mean(2, 4), mean(1, 2));
    assert!(mean(-1, 3) < mean(0, 1));
    assert!(mean(1, 3) < mean(1, 2));
    assert_eq!(Mean::new(1, 0), None);
}
