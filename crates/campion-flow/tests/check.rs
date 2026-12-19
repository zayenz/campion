//! The checks of flows and of the three certificates, against hand-built results,
//! right and wrong.

use campion_core::{CheckError, Solution, SolutionChecker};
use campion_flow::{Arc, FlowCost, INFINITE_CAPACITY, InfeasibleCut, Network, OptimalFlow, UnboundedCycle, Violation};
use campion_graph::{ArcId, Digraph, EdgeId, NodeId};
use campion_testkit::property_config;
use proptest::prelude::*;

fn arc<C>(lower: i64, capacity: i64, cost: C) -> Arc<C> {
    Arc { lower, capacity, cost }
}

fn network<C: FlowCost>(nodes: u32, ends: &[(u32, u32)], supplies: Vec<i64>, arcs: Vec<Arc<C>>) -> Network<C> {
    let tails: Vec<u32> = ends.iter().map(|&(tail, _)| tail).collect();
    let heads: Vec<u32> = ends.iter().map(|&(_, head)| head).collect();
    Network::new(Digraph::from_edges(nodes, &tails, &heads).unwrap(), supplies, arcs).unwrap()
}

/// Node 0 sends 4 units to node 2. Edge 0, 0 → 1, must carry at least one unit and
/// at most 3. Edge 1, 1 → 2, has no upper limit and a negative cost. Edge 2, 0 → 2,
/// is the dear way round.
///
/// The optimum sends 3 units through node 1, for 3 · 2 − 3 = 3, and one directly,
/// for 5, so 8 in all. The potentials 0, 6 and 5 prove it: they make edges 1 and 2
/// tight, and edge 0, which is full, has a reduced cost of −4 only backward.
fn detour() -> Network<i64> {
    network(
        3,
        &[(0, 1), (1, 2), (0, 2)],
        vec![4, 0, -4],
        vec![arc(1, 3, 2), arc(0, INFINITE_CAPACITY, -1), arc(0, 4, 5)],
    )
}

fn optimal_detour() -> OptimalFlow<i64> {
    OptimalFlow {
        flows: vec![3, 3, 1],
        potentials: vec![0, 6, 5],
    }
}

fn violation(network: &Network<i64>, flows: Vec<i64>, potentials: Vec<i64>) -> Violation {
    network.check_optimal(&OptimalFlow { flows, potentials }).unwrap_err()
}

#[test]
fn an_optimal_flow_passes_with_its_recomputed_cost() {
    let network = detour();

    assert_eq!(network.check_optimal(&optimal_detour()), Ok(8));
    assert_eq!(network.check_flow(&[3, 3, 1]), Ok(8));
    assert_eq!(network.check(&Solution::new(vec![3, 3, 1], 8).unwrap()), Ok(()));
    assert_eq!(
        network.check(&Solution::new(vec![3, 3, 1], 7).unwrap()),
        Err(CheckError::WrongCost {
            claimed: 7,
            recomputed: 8
        })
    );
}

#[test]
fn potentials_may_shift_by_a_constant_and_be_negative() {
    let shifted = OptimalFlow {
        potentials: vec![-10, -4, -5],
        ..optimal_detour()
    };

    assert_eq!(detour().check_optimal(&shifted), Ok(8));
}

#[test]
fn a_flow_must_respect_every_bound() {
    let network = detour();
    let edge = |index| Violation::OutOfBounds {
        edge: EdgeId::new(index),
    };

    // Below the lower bound of edge 0, and above its capacity.
    assert_eq!(network.check_flow(&[0, 0, 4]), Err(edge(0)));
    assert_eq!(network.check_flow(&[4, 4, 0]), Err(edge(0)));
    assert_eq!(network.check_flow(&[3, 3, 5]), Err(edge(2)));
    assert_eq!(network.check_flow(&[1, 1, -1]), Err(edge(2)));
}

#[test]
fn a_flow_must_conserve_each_supply() {
    let network = detour();
    let node = |index| Violation::Unbalanced {
        node: NodeId::new(index),
    };

    assert_eq!(network.check_flow(&[2, 3, 1]), Err(node(0)));
    assert_eq!(network.check_flow(&[3, 2, 1]), Err(node(1)));
    assert_eq!(network.check_flow(&[3, 3, 0]), Err(node(0)));
    assert_eq!(
        network.check_flow(&[3, 3]),
        Err(Violation::FlowCount { edges: 3, flows: 2 })
    );
}

#[test]
fn a_self_loop_keeps_the_balance_and_adds_its_cost() {
    let network = network(1, &[(0, 0)], vec![0], vec![arc(1, 4, 3)]);

    assert_eq!(network.check_flow(&[2]), Ok(6));
}

#[test]
fn a_cost_that_overflows_is_refused_rather_than_saturated() {
    let big = 1_i64 << 62;
    let infinite = |cost| arc(0, INFINITE_CAPACITY, cost);
    // One product, 2⁶² · 2, overflows.
    let dear = network(2, &[(0, 1), (1, 0)], vec![0, 0], vec![infinite(2), infinite(0)]);
    // Two products of 2⁶² each fit, and their sum does not.
    let summed = network(2, &[(0, 1), (1, 0)], vec![0, 0], vec![infinite(1), infinite(1)]);
    // The products cancel exactly, ending at zero.
    let cancelling = network(2, &[(0, 1), (1, 0)], vec![0, 0], vec![infinite(1), infinite(-1)]);

    assert_eq!(dear.check_flow(&[big, big]), Err(Violation::CostOverflow));
    assert_eq!(summed.check_flow(&[big, big]), Err(Violation::CostOverflow));
    assert_eq!(cancelling.check_flow(&[big, big]), Ok(0));
}

#[test]
fn potentials_must_leave_no_residual_arc_negative() {
    let network = detour();
    let arc = |id| Violation::NegativeReducedCost { arc: ArcId::new(id) };

    // Edge 2 is not full, and 5 + 0 − 6 < 0 on its forward arc.
    assert_eq!(violation(&network, vec![3, 3, 1], vec![0, 7, 6]), arc(4));
    // Edge 1 has no upper limit, and −1 + 6 − 6 < 0 on its forward arc.
    assert_eq!(violation(&network, vec![3, 3, 1], vec![0, 6, 6]), arc(2));
    // Edge 2 carries a unit above its lower bound, and 5 + 0 − 4 > 0 makes its
    // backward arc negative.
    assert_eq!(violation(&network, vec![3, 3, 1], vec![0, 5, 4]), arc(5));
    // A worse flow, one unit through node 1 and three direct, has no potentials:
    // edge 0 has room, edge 2 carries flow, and edge 1 needs π(2) = π(1) − 1.
    assert_eq!(violation(&network, vec![1, 1, 3], vec![0, 6, 5]), arc(0));
    assert_eq!(violation(&network, vec![1, 1, 3], vec![0, 2, 1]), arc(5));
}

#[test]
fn potentials_must_be_finite_and_one_per_node() {
    let network = detour();

    assert_eq!(
        violation(&network, vec![3, 3, 1], vec![0, 6]),
        Violation::PotentialCount {
            nodes: 3,
            potentials: 2
        }
    );
    assert_eq!(
        violation(&network, vec![3, 3, 1], vec![0, i64::MAX, 5]),
        Violation::InvalidPotential { node: NodeId::new(1) }
    );
}

#[test]
fn f64_potentials_and_reduced_costs_must_be_finite() {
    let network = network(2, &[(0, 1)], vec![1, -1], vec![arc(0, 1, 1.0)]);
    let check = |potentials| {
        network.check_optimal(&OptimalFlow {
            flows: vec![1],
            potentials,
        })
    };

    assert_eq!(check(vec![0.0, 1.0]), Ok(1.0));
    assert_eq!(
        check(vec![f64::NAN, 0.0]),
        Err(Violation::InvalidPotential { node: NodeId::new(0) })
    );
    assert_eq!(
        check(vec![f64::MAX, -f64::MAX]),
        Err(Violation::ReducedCostRange { edge: EdgeId::new(0) })
    );
}

#[test]
fn a_cut_whose_demand_exceeds_what_can_enter_proves_infeasibility() {
    // Node 2 demands 5 but its arcs bring at most 2 + 2.
    let network = network(
        3,
        &[(0, 2), (1, 2), (0, 1)],
        vec![5, 0, -5],
        vec![arc(0, 2, 1), arc(0, 2, 1), arc(0, INFINITE_CAPACITY, 1)],
    );

    assert_eq!(
        network.check_infeasible(&InfeasibleCut {
            inside: vec![false, false, true]
        }),
        Ok(())
    );
    // The complement holds the supply that cannot leave, which the inequality does
    // not take in that form.
    assert_eq!(
        network.check_infeasible(&InfeasibleCut {
            inside: vec![true, true, false]
        }),
        Err(Violation::DemandCovered)
    );
}

#[test]
fn lower_bounds_alone_can_make_a_network_without_supplies_infeasible() {
    // Edge 0 must carry a unit from node 0, which nothing can bring back.
    let network = network(2, &[(0, 1), (0, 1)], vec![0, 0], vec![arc(1, 1, 0), arc(0, 3, 0)]);

    assert_eq!(
        network.check_infeasible(&InfeasibleCut {
            inside: vec![true, false]
        }),
        Ok(())
    );
    assert_eq!(
        network.check_infeasible(&InfeasibleCut {
            inside: vec![false, true]
        }),
        Err(Violation::DemandCovered)
    );
}

#[test]
fn a_cut_must_fail_the_inequality_strictly_and_take_no_infinite_arc() {
    // Node 1 demands exactly what its arc can bring.
    let tight = network(2, &[(0, 1)], vec![2, -2], vec![arc(0, 2, 1)]);
    let open = network(2, &[(0, 1)], vec![2, -2], vec![arc(0, INFINITE_CAPACITY, 1)]);
    let sink = InfeasibleCut {
        inside: vec![false, true],
    };

    assert_eq!(tight.check_infeasible(&sink), Err(Violation::DemandCovered));
    assert_eq!(
        open.check_infeasible(&sink),
        Err(Violation::InfiniteEntering { edge: EdgeId::new(0) })
    );
    for inside in [vec![false, false], vec![true, true]] {
        assert_eq!(
            tight.check_infeasible(&InfeasibleCut { inside }),
            Err(Violation::DemandCovered)
        );
    }
    assert_eq!(
        tight.check_infeasible(&InfeasibleCut { inside: vec![true] }),
        Err(Violation::CutSize { nodes: 2, flags: 1 })
    );
}

/// Node 0 sends 1 unit to node 1 along edge 0. Edges 1, 2 and 3 form a cycle 1 → 2 →
/// 3 → 1 of infinite edges costing −1 in all, and edge 4, 2 → 1, is a finite way back.
fn cyclic() -> Network<i64> {
    let infinite = |cost| arc(0, INFINITE_CAPACITY, cost);
    network(
        4,
        &[(0, 1), (1, 2), (2, 3), (3, 1), (2, 1)],
        vec![1, -1, 0, 0],
        vec![arc(0, 1, 0), infinite(2), infinite(-4), infinite(1), arc(0, 9, -5)],
    )
}

fn unbounded(flows: Vec<i64>, cycle: &[u32]) -> UnboundedCycle {
    UnboundedCycle {
        flows,
        cycle: cycle.iter().map(|&edge| EdgeId::new(edge)).collect(),
    }
}

#[test]
fn a_feasible_flow_and_a_negative_infinite_cycle_prove_unboundedness() {
    let network = cyclic();

    assert_eq!(
        network.check_unbounded(&unbounded(vec![1, 0, 0, 0, 0], &[1, 2, 3])),
        Ok(())
    );
    assert_eq!(
        network.check_unbounded(&unbounded(vec![1, 5, 5, 5, 0], &[2, 3, 1])),
        Ok(())
    );
}

#[test]
fn an_unbounded_cycle_must_close_and_follow_its_edges() {
    let network = cyclic();
    let check = |cycle: &[u32]| network.check_unbounded(&unbounded(vec![1, 0, 0, 0, 0], cycle));

    assert_eq!(check(&[1, 2]), Err(Violation::OpenCycle));
    assert_eq!(check(&[1, 3, 2]), Err(Violation::BrokenCycle { edge: EdgeId::new(3) }));
    assert_eq!(check(&[1, 9, 3]), Err(Violation::UnknownEdge { edge: EdgeId::new(9) }));
    assert_eq!(check(&[]), Err(Violation::CycleLength { edges: 0, nodes: 4 }));
    assert_eq!(
        check(&[1, 2, 3, 1, 2, 3]),
        Err(Violation::CycleLength { edges: 6, nodes: 4 })
    );
}

#[test]
fn an_unbounded_cycle_must_be_negative_and_use_infinite_edges_only() {
    let infinite = |cost| arc(0, INFINITE_CAPACITY, cost);
    let level = network(2, &[(0, 1), (1, 0)], vec![0, 0], vec![infinite(-1), infinite(1)]);
    let network = cyclic();

    assert_eq!(
        level.check_unbounded(&unbounded(vec![0, 0], &[0, 1])),
        Err(Violation::CycleNotNegative)
    );
    // 1 → 2 → 1 along edge 4 costs −3, but edge 4 is finite.
    assert_eq!(
        network.check_unbounded(&unbounded(vec![1, 0, 0, 0, 0], &[1, 4])),
        Err(Violation::FiniteEdge { edge: EdgeId::new(4) })
    );
}

#[test]
fn an_unbounded_cycle_needs_a_flow_that_meets_the_supplies() {
    let network = cyclic();

    assert_eq!(
        network.check_unbounded(&unbounded(vec![0, 0, 0, 0, 0], &[1, 2, 3])),
        Err(Violation::Unbalanced { node: NodeId::new(0) })
    );
}

#[test]
fn a_negative_infinite_cycle_proves_nothing_when_no_flow_is_feasible() {
    // Node 1 demands a unit, and nothing enters it. The self-loop at node 0 is a
    // negative infinite cycle, but every flow leaves node 1 short.
    let network = network(2, &[(0, 0)], vec![1, -1], vec![arc(0, INFINITE_CAPACITY, -1)]);

    for flow in [0, 1, 5] {
        assert_eq!(
            network.check_unbounded(&unbounded(vec![flow], &[0])),
            Err(Violation::Unbalanced { node: NodeId::new(0) })
        );
    }
    assert_eq!(
        network.check_infeasible(&InfeasibleCut {
            inside: vec![false, true]
        }),
        Ok(())
    );
}

#[test]
fn a_total_is_narrowed_once_and_never_to_the_infinity() {
    let two_to_the = |power: u32| 1_i64 << power;
    // Two self-loops: 2³¹ units at 2³² − 1 make 2⁶³ − 2³¹, and one unit at the
    // second cost adds the rest.
    let total = |last_cost| {
        let loops = network(
            1,
            &[(0, 0), (0, 0)],
            vec![0],
            vec![arc(0, two_to_the(31), two_to_the(32) - 1), arc(0, 1, last_cost)],
        );
        loops.check_flow(&[two_to_the(31), 1])
    };

    assert_eq!(total(two_to_the(31) - 2), Ok(i64::MAX - 1));
    // Exactly i64::MAX is the infinity of the cost, not a finite total.
    assert_eq!(total(two_to_the(31) - 1), Err(Violation::CostOverflow));
    assert_eq!(total(two_to_the(31)), Err(Violation::CostOverflow));
}

/// Up to eight self-loops on one node, each with a fixed flow and a cost, so every
/// flow balances. The products range from small to well past `i64`, and some come
/// in pairs of opposite cost that cancel, so a total often fits where a product
/// does not.
fn loop_terms() -> impl Strategy<Value = Vec<(i64, i64)>> {
    let flow = 0_i64..=1 << 40;
    let cost = -(1_i64 << 30)..=1 << 30;
    proptest::collection::vec((flow, cost, any::<bool>()), 0..=4).prop_map(|terms| {
        terms
            .into_iter()
            .flat_map(|(flow, cost, paired)| {
                let pair = paired.then_some((flow, -cost));
                std::iter::once((flow, cost)).chain(pair)
            })
            .collect()
    })
}

fn loop_cost(terms: &[(i64, i64)]) -> Result<i64, Violation> {
    let ends = vec![(0, 0); terms.len()];
    let arcs = terms.iter().map(|&(flow, cost)| arc(flow, flow, cost)).collect();
    let flows: Vec<i64> = terms.iter().map(|&(flow, _)| flow).collect();
    network(1, &ends, vec![0], arcs).check_flow(&flows)
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn an_integer_total_does_not_depend_on_the_arc_order(
        (terms, permuted) in loop_terms().prop_flat_map(|terms| (Just(terms.clone()), Just(terms).prop_shuffle()))
    ) {
        let exact: i128 = terms.iter().map(|&(flow, cost)| i128::from(flow) * i128::from(cost)).sum();
        let expected = i64::try_from(exact).ok().filter(|&total| total != i64::MAX).ok_or(Violation::CostOverflow);

        prop_assert_eq!(loop_cost(&terms), expected);
        prop_assert_eq!(loop_cost(&permuted), expected);
    }
}
