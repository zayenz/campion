//! Howard's minimum ratio cycle against the oracle that enumerates simple cycles, against
//! the minimum mean with unit times, and the checks against wrong claims.

use campion_graph::generators::{directed_gnm, fill_weights};
use campion_graph::{Digraph, EdgeId, NodeId};
use campion_path_search::brute_force::minimum_cycle_ratio;
use campion_path_search::min_mean_cycle::{self, MinMeanCycleOutcome};
use campion_path_search::min_ratio_cycle::{
    Instance, MinRatioCycleOutcome, Ratio, RatioCycle, RatioError, Violation, solve,
};
use campion_path_search::single_source::{Cycle, CycleViolation, PathError};
use campion_testkit::{property_config, shuffled};
use proptest::prelude::*;

const INFINITE: i64 = i64::MAX;

/// An edge of a test graph: its source, its target, its weight and its time.
type Edge = (u32, u32, i64, i64);

struct Network {
    graph: Digraph,
    weights: Vec<i64>,
    times: Vec<i64>,
}

impl Network {
    fn new(nodes: u32, edges: &[Edge]) -> Self {
        let (sources, targets): (Vec<u32>, Vec<u32>) = edges.iter().map(|edge| (edge.0, edge.1)).unzip();
        Self {
            graph: Digraph::from_edges(nodes, &sources, &targets).unwrap(),
            weights: edges.iter().map(|edge| edge.2).collect(),
            times: edges.iter().map(|edge| edge.3).collect(),
        }
    }

    fn instance(&self) -> Result<Instance<'_>, RatioError> {
        Instance::new(&self.graph, &self.weights, &self.times)
    }
}

fn ratio(weight: i64, time: i64) -> Ratio {
    Ratio::new(weight, time).unwrap()
}

/// Solves the instance, checks the result and compares its ratio with the oracle.
fn assert_agrees_with_oracle(instance: &Instance<'_>) -> MinRatioCycleOutcome {
    let outcome = solve(instance);
    match &outcome {
        MinRatioCycleOutcome::Optimal(found) => {
            assert_eq!(instance.check_ratio_cycle(found), Ok(()));
            assert_eq!(Some(found.ratio), minimum_cycle_ratio(instance));
        }
        MinRatioCycleOutcome::Infeasible { order } => {
            assert_eq!(instance.check_acyclic(order), Ok(()));
            assert_eq!(minimum_cycle_ratio(instance), None);
        }
    }
    outcome
}

fn optimal(outcome: MinRatioCycleOutcome) -> RatioCycle {
    match outcome {
        MinRatioCycleOutcome::Optimal(found) => found,
        MinRatioCycleOutcome::Infeasible { order } => panic!("expected a cycle, got the order {order:?}"),
    }
}

/// Asserts that `cycle` is a closed walk of edges of finite weight that takes no time.
fn assert_takes_no_time(network: &Network, cycle: &Cycle) {
    let mut node = cycle.start;
    for &edge in &cycle.edges {
        let [from, to] = network.graph.ends(edge);
        assert_eq!(from, node);
        assert_ne!(network.weights[edge.index()], INFINITE);
        assert_eq!(network.times[edge.index()], 0);
        node = to;
    }
    assert_eq!(node, cycle.start);
}

/// A case of up to seven nodes and fourteen edges, which can be self-loops, parallel,
/// negative and infinite, with times from `times`.
fn case(times: std::ops::RangeInclusive<i64>) -> impl Strategy<Value = (u32, Vec<Edge>)> {
    let weight = prop_oneof![7 => -3_i64..=5, 1 => Just(INFINITE)];
    (1..=7_u32).prop_flat_map(move |nodes| {
        let edge = (0..nodes, 0..nodes, weight.clone(), times.clone());
        (Just(nodes), prop::collection::vec(edge, 0..=14))
    })
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn any_digraph_agrees_with_the_oracle((nodes, edges) in case(0..=3)) {
        let network = Network::new(nodes, &edges);
        match network.instance() {
            Ok(instance) => {
                assert_agrees_with_oracle(&instance);
            }
            Err(RatioError::ZeroTimeCycle(cycle)) => assert_takes_no_time(&network, &cycle),
            Err(error) => panic!("unexpected error {error}"),
        }
    }

    #[test]
    fn unit_times_give_the_minimum_mean((nodes, edges) in case(1..=1)) {
        let network = Network::new(nodes, &edges);
        let ratio = match solve(&network.instance().unwrap()) {
            MinRatioCycleOutcome::Optimal(found) => Some(found.ratio),
            MinRatioCycleOutcome::Infeasible { .. } => None,
        };
        let mean = match min_mean_cycle::solve(&min_mean_cycle::Instance::new(&network.graph, &network.weights).unwrap()) {
            MinMeanCycleOutcome::Optimal(found) => Some(found.mean),
            MinMeanCycleOutcome::Infeasible { .. } => None,
        };

        prop_assert_eq!(ratio, mean.map(|mean| Ratio::new(mean.weight(), i64::from(mean.arcs())).unwrap()));
    }

    #[test]
    fn permuting_the_edges_leaves_the_ratio_unchanged((nodes, edges) in case(1..=4), salt: u64) {
        let permuted: Vec<Edge> = shuffled(edges.len(), salt).into_iter().map(|position| edges[position]).collect();

        let ratio_of = |network: Network| match solve(&network.instance().unwrap()) {
            MinRatioCycleOutcome::Optimal(found) => Some(found.ratio),
            MinRatioCycleOutcome::Infeasible { .. } => None,
        };

        prop_assert_eq!(ratio_of(Network::new(nodes, &edges)), ratio_of(Network::new(nodes, &permuted)));
    }
}

#[test]
fn larger_generated_digraphs_agree_with_the_oracle() {
    let mut cycles = 0;
    for seed in 0..20 {
        let graph = directed_gnm(10, 22, seed).unwrap();
        let mut weights = vec![0; graph.edge_count() as usize];
        fill_weights(&mut weights, -50..=100, seed + 1).unwrap();
        let mut times = vec![0; graph.edge_count() as usize];
        fill_weights(&mut times, 1..=9, seed + 2).unwrap();
        let outcome = assert_agrees_with_oracle(&Instance::new(&graph, &weights, &times).unwrap());
        cycles += usize::from(matches!(outcome, MinRatioCycleOutcome::Optimal(_)));
    }
    assert!(cycles > 10, "only {cycles} digraphs have a cycle");
}

/// Three components in a chain: a cycle of nodes 0 and 1 of ratio 5 / 2, a self-loop on
/// node 2 of ratio 4 / 3, and a cycle of nodes 3, 4 and 5 of weight 1 over time 5, which is
/// least. Arcs of weight −20 lead from each component to the next, and some arcs take no
/// time.
fn chain_of_components() -> Network {
    Network::new(
        6,
        &[
            (0, 1, 2, 1),
            (1, 0, 3, 1),
            (1, 2, -20, 0),
            (2, 2, 4, 3),
            (2, 3, -20, 2),
            (3, 4, 1, 0),
            (4, 5, -2, 3),
            (5, 3, 2, 2),
            (4, 3, 7, 1),
        ],
    )
}

#[test]
fn an_ordinary_digraph_gives_the_least_ratio() {
    let network = chain_of_components();
    let instance = network.instance().unwrap();

    let found = optimal(assert_agrees_with_oracle(&instance));

    assert_eq!(found.ratio, ratio(1, 5));
    assert_eq!(found.cycle.edges.len(), 3);
    assert!(found.potentials.iter().all(|&potential| potential <= 0));
}

#[test]
fn the_least_ratio_need_not_be_the_least_mean() {
    // The self-loop has mean 1 and ratio 1 / 4, and the cycle of nodes 0 and 1 mean 1 / 2
    // and ratio 1 / 2.
    let network = Network::new(2, &[(0, 1, 0, 1), (1, 0, 1, 1), (1, 1, 1, 4)]);

    let found = optimal(assert_agrees_with_oracle(&network.instance().unwrap()));

    assert_eq!(found.ratio, ratio(1, 4));
    assert_eq!(found.cycle.edges, [EdgeId::new(2)]);
}

#[test]
fn an_acyclic_digraph_is_infeasible_with_a_checked_order() {
    // An infinite arc of time zero back from node 2 to node 0 closes no cycle.
    let network = Network::new(3, &[(1, 2, 1, 0), (0, 1, -4, 0), (2, 0, INFINITE, 0)]);
    let instance = network.instance().unwrap();

    let MinRatioCycleOutcome::Infeasible { order } = assert_agrees_with_oracle(&instance) else {
        panic!("the finite arcs close no cycle");
    };

    assert_eq!(order, [NodeId::new(0), NodeId::new(1), NodeId::new(2)]);
    assert_eq!(
        instance.check_acyclic(&[NodeId::new(0), NodeId::new(2), NodeId::new(1)]),
        Err(Violation::BackwardEdge { edge: EdgeId::new(0) })
    );
}

#[test]
fn a_cycle_of_zero_total_time_is_refused_with_the_cycle() {
    // Nodes 1 and 2 form a cycle of time zero, entered from node 0.
    let network = Network::new(3, &[(0, 1, 1, 1), (1, 2, 1, 0), (2, 1, -4, 0), (2, 0, 1, 2)]);
    let Err(RatioError::ZeroTimeCycle(cycle)) = network.instance() else {
        panic!("the cycle of nodes 1 and 2 takes no time");
    };
    assert_takes_no_time(&network, &cycle);
    assert_eq!(cycle.edges.len(), 2);

    // A self-loop of time zero is a cycle too.
    let network = Network::new(2, &[(0, 1, 1, 1), (1, 1, 3, 0)]);
    assert_eq!(
        network.instance().unwrap_err(),
        RatioError::ZeroTimeCycle(Cycle {
            start: NodeId::new(1),
            edges: vec![EdgeId::new(1)],
        })
    );

    // An infinite weight makes its edge absent, so it closes no cycle.
    let network = Network::new(2, &[(0, 1, 1, 0), (1, 0, INFINITE, 0), (1, 1, INFINITE, 0)]);
    assert!(network.instance().is_ok());
}

#[test]
fn times_must_pair_with_the_edges_and_not_be_negative() {
    let network = Network::new(2, &[(0, 1, 1, 1), (1, 0, 1, -1)]);
    assert_eq!(
        network.instance().unwrap_err(),
        RatioError::NegativeTime { edge: EdgeId::new(1) }
    );

    let graph = Digraph::from_edges(2, &[0], &[1]).unwrap();
    assert_eq!(
        Instance::new(&graph, &[1], &[1, 2]).unwrap_err(),
        RatioError::TimeCount { edges: 1, times: 2 }
    );
    assert_eq!(
        Instance::new(&graph, &[1, 2], &[1]).unwrap_err(),
        RatioError::Path(PathError::WeightCount { edges: 1, weights: 2 })
    );
}

#[test]
fn a_cycle_that_is_not_closed_or_of_another_ratio_is_refused() {
    let network = chain_of_components();
    let instance = network.instance().unwrap();
    let found = optimal(solve(&instance));

    let mut open = found.clone();
    open.cycle.edges.pop();
    assert!(matches!(
        instance.check_ratio_cycle(&open),
        Err(Violation::Cycle(CycleViolation::Open { .. }))
    ));

    // The same ratio in other terms is accepted, with potentials for those terms, and
    // another ratio refused.
    let doubled = RatioCycle {
        ratio: ratio(2, 10),
        potentials: found.potentials.iter().map(|potential| 2 * potential).collect(),
        ..found.clone()
    };
    assert_eq!(instance.check_ratio_cycle(&doubled), Ok(()));
    let higher = RatioCycle {
        ratio: ratio(1, 4),
        ..found.clone()
    };
    assert_eq!(instance.check_ratio_cycle(&higher), Err(Violation::WrongRatio));

    // The cycle of nodes 0 and 1 is a cycle, but of ratio 5 / 2.
    let other = RatioCycle {
        cycle: Cycle {
            start: NodeId::new(0),
            edges: vec![EdgeId::new(0), EdgeId::new(1)],
        },
        ..found
    };
    assert_eq!(instance.check_ratio_cycle(&other), Err(Violation::WrongRatio));
}

#[test]
fn tampered_potentials_are_refused() {
    let network = chain_of_components();
    let instance = network.instance().unwrap();
    let found = optimal(solve(&instance));

    let mut short = found.clone();
    short.potentials.pop();
    assert_eq!(
        instance.check_ratio_cycle(&short),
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
        instance.check_ratio_cycle(&raised),
        Err(Violation::NegativeReducedWeight { .. })
    ));

    // The potentials are for the weights scaled by the claimed ratio's terms.
    let other_terms = RatioCycle {
        ratio: ratio(2, 10),
        ..found
    };
    assert!(matches!(
        instance.check_ratio_cycle(&other_terms),
        Err(Violation::NegativeReducedWeight { .. })
    ));
}

#[test]
fn weights_or_times_that_could_overflow_once_scaled_are_refused() {
    // With two nodes and every time one, the rule accepts magnitudes up to 2⁵⁶ − 1.
    let largest = (1_i64 << 56) - 1;
    for (weight, expected) in [
        (largest, true),
        (-largest, true),
        (largest + 1, false),
        (-(largest + 1), false),
    ] {
        let network = Network::new(2, &[(0, 1, weight, 1), (1, 0, 0, 1)]);
        let instance = network.instance();
        assert_eq!(instance.is_ok(), expected, "{weight}");
        if !expected {
            assert_eq!(instance.unwrap_err(), RatioError::Path(PathError::Overflow));
        }
    }

    // With weight one, the rule accepts times up to 2²⁸ − 1. The time of an absent edge
    // does not count.
    let longest = (1_i64 << 28) - 1;
    for (time, expected) in [(longest, true), (longest + 1, false)] {
        let network = Network::new(2, &[(0, 1, 1, time), (1, 0, 0, 1), (1, 0, INFINITE, i64::MAX)]);
        let instance = network.instance();
        assert_eq!(instance.is_ok(), expected, "{time}");
        if !expected {
            assert_eq!(instance.unwrap_err(), RatioError::Path(PathError::Overflow));
        }
    }

    let network = Network::new(2, &[(0, 1, largest, 1), (1, 0, -largest, 1), (1, 1, largest, 1)]);
    assert_eq!(
        optimal(assert_agrees_with_oracle(&network.instance().unwrap())).ratio,
        ratio(0, 2)
    );
}

#[test]
fn an_empty_digraph_is_infeasible() {
    let network = Network::new(0, &[]);

    assert_eq!(
        assert_agrees_with_oracle(&network.instance().unwrap()),
        MinRatioCycleOutcome::Infeasible { order: vec![] }
    );
}

#[test]
fn ratios_compare_as_rationals() {
    assert_eq!(ratio(2, 4), ratio(1, 2));
    assert!(ratio(-1, 3) < ratio(0, 1));
    assert!(ratio(1, 3) < ratio(1, 2));
    assert_eq!(Ratio::new(1, 0), None);
    assert_eq!(Ratio::new(1, -1), None);
}

#[test]
fn zero_costs_do_not_hide_a_time_overflow() {
    let graph = Digraph::from_edges(2, &[0, 1], &[1, 0]).unwrap();
    assert_eq!(
        Instance::new(&graph, &[0, 0], &[i64::MAX, 1]).unwrap_err(),
        RatioError::Path(PathError::Overflow)
    );
}
