//! Feasible circulations against an oracle over integer flows, their checker against
//! wrong claims, and the reading of `p min` files.

use std::path::Path;

use campion_graph::brute_force;
use campion_graph::circulation::{CirculationError, CirculationOutcome, Instance, Violation, solve};
use campion_graph::formats::min;
use campion_graph::generators::planted_circulation;
use campion_graph::{Digraph, EdgeId, NodeId};
use campion_testkit::{property_config, shuffled};
use proptest::prelude::*;

const INFINITE: i64 = i64::MAX;

/// An arc from `tail` to `head` that must carry `lower` to `upper`.
#[derive(Debug, Clone, Copy)]
struct Arc {
    tail: u32,
    head: u32,
    lower: i64,
    upper: i64,
}

fn arc(tail: u32, head: u32, lower: i64, upper: i64) -> Arc {
    Arc {
        tail,
        head,
        lower,
        upper,
    }
}

fn network(supplies: &[i64], arcs: &[Arc]) -> Result<Instance, CirculationError> {
    let tails: Vec<u32> = arcs.iter().map(|arc| arc.tail).collect();
    let heads: Vec<u32> = arcs.iter().map(|arc| arc.head).collect();
    let graph = Digraph::from_edges(supplies.len() as u32, &tails, &heads).unwrap();
    Instance::new(
        graph,
        supplies.to_vec(),
        arcs.iter().map(|arc| arc.lower).collect(),
        arcs.iter().map(|arc| arc.upper).collect(),
    )
}

fn instance(supplies: &[i64], arcs: &[Arc]) -> Instance {
    network(supplies, arcs).unwrap()
}

fn nodes(ids: &[u32]) -> Vec<NodeId> {
    ids.iter().copied().map(NodeId::new).collect()
}

/// Solves `instance`, confirms the result with the checker, and returns whether a flow
/// exists.
fn checked_feasibility(instance: &Instance) -> bool {
    match solve(instance) {
        CirculationOutcome::Feasible { flows } => {
            assert_eq!(instance.check_flow(&flows), Ok(()));
            true
        }
        CirculationOutcome::Infeasible { barrier } => {
            assert_eq!(instance.check_barrier(&barrier), Ok(()));
            false
        }
    }
}

fn flows_of(instance: &Instance) -> Vec<i64> {
    match solve(instance) {
        CirculationOutcome::Feasible { flows } => flows,
        CirculationOutcome::Infeasible { barrier } => panic!("expected a flow, found the barrier {barrier:?}"),
    }
}

fn barrier_of(instance: &Instance) -> Vec<NodeId> {
    match solve(instance) {
        CirculationOutcome::Infeasible { barrier } => barrier,
        CirculationOutcome::Feasible { flows } => panic!("expected a barrier, found the flow {flows:?}"),
    }
}

/// A network of at most `max_nodes` nodes and `max_arcs` arcs, with any ends, so
/// self-loops and parallel arcs are common, small bounds, an infinite upper bound on one
/// arc in six, and small supplies that the last node balances.
fn small_network(max_nodes: u32, max_arcs: usize) -> impl Strategy<Value = Instance> {
    (1..=max_nodes).prop_flat_map(move |nodes| {
        let arcs = prop::collection::vec((0..nodes, 0..nodes, 0..=2_i64, 0..=2_i64, 0..6_u8), 0..=max_arcs);
        let supplies = prop::collection::vec(-2..=2_i64, nodes as usize - 1);
        (arcs, supplies).prop_map(|(arcs, mut supplies)| {
            supplies.push(-supplies.iter().sum::<i64>());
            let arcs: Vec<Arc> = arcs
                .into_iter()
                .map(|(tail, head, lower, room, kind)| {
                    let upper = if kind == 0 { INFINITE } else { lower + room };
                    arc(tail, head, lower, upper)
                })
                .collect();
            instance(&supplies, &arcs)
        })
    })
}

fn permuted(instance: &Instance, salt: u64) -> Instance {
    let edges = instance.graph().edges();
    let order = shuffled(edges.len(), salt);
    let arcs: Vec<Arc> = order
        .into_iter()
        .map(|index| {
            let [tail, head] = edges[index];
            arc(
                tail.index() as u32,
                head.index() as u32,
                instance.lower_bounds()[index],
                instance.upper_bounds()[index],
            )
        })
        .collect();
    self::instance(instance.supplies(), &arcs)
}

#[test]
fn lower_bounds_are_met_alongside_the_supplies() {
    // Node 0 sends 3 to node 2: at most 2 directly, and at least 1 through node 1.
    let instance = instance(&[3, 0, -3], &[arc(0, 2, 0, 2), arc(0, 1, 1, 5), arc(1, 2, 1, 5)]);

    let flows = flows_of(&instance);
    assert_eq!(instance.check_flow(&flows), Ok(()));
    assert_eq!(flows[1], flows[2]);
}

#[test]
fn lower_bounds_on_a_cycle_force_a_circulation() {
    let instance = instance(&[0, 0, 0], &[arc(0, 1, 2, 4), arc(1, 2, 0, 3), arc(2, 0, 1, INFINITE)]);

    let flows = flows_of(&instance);
    assert_eq!(instance.check_flow(&flows), Ok(()));
    assert!(flows.iter().all(|&flow| flow >= 2));
}

#[test]
fn an_infinite_upper_bound_takes_any_amount() {
    let instance = instance(&[1_000_000, -1_000_000], &[arc(0, 1, 5, INFINITE)]);

    assert_eq!(flows_of(&instance), [1_000_000]);
}

#[test]
fn a_self_loop_carries_its_lower_bound() {
    let instance = instance(&[1, -1], &[arc(0, 0, 3, 7), arc(0, 1, 0, 1)]);

    assert_eq!(flows_of(&instance), [3, 1]);
}

#[test]
fn a_network_without_arcs_is_feasible_only_without_supplies() {
    assert_eq!(flows_of(&instance(&[0, 0], &[])), Vec::<i64>::new());
    assert_eq!(barrier_of(&instance(&[1, -1], &[])), nodes(&[1]));
}

#[test]
fn a_shortfall_gives_the_nodes_it_cannot_reach() {
    // Node 2 demands 4, but only 2 through node 1 and 1 directly can reach it.
    let instance = instance(&[4, 0, -4], &[arc(0, 1, 0, 2), arc(1, 2, 1, INFINITE), arc(0, 2, 0, 1)]);

    let barrier = barrier_of(&instance);
    assert_eq!(barrier, nodes(&[1, 2]));
    assert_eq!(instance.check_barrier(&barrier), Ok(()));
}

#[test]
fn a_lower_bound_leaving_a_set_can_make_it_a_barrier() {
    // Nothing needs to leave node 1, yet the arc out of it must carry 2, and only 1 can
    // come back in.
    let instance = instance(&[0, 0], &[arc(1, 0, 2, 3), arc(0, 1, 0, 1)]);

    let barrier = barrier_of(&instance);
    assert_eq!(instance.check_barrier(&barrier), Ok(()));
    assert!(barrier.contains(&NodeId::new(1)));
}

#[test]
fn the_instance_refuses_bad_input() {
    let graph = Digraph::from_edges(2, &[0], &[1]).unwrap();
    let new =
        |supplies: Vec<i64>, lower: Vec<i64>, upper: Vec<i64>| Instance::new(graph.clone(), supplies, lower, upper);

    assert_eq!(
        new(vec![1, -1, 0], vec![0], vec![1]),
        Err(CirculationError::SupplyCount { nodes: 2, supplies: 3 })
    );
    assert_eq!(
        new(vec![1, -1], vec![], vec![1]),
        Err(CirculationError::BoundCount { edges: 1, bounds: 0 })
    );
    assert_eq!(
        new(vec![1, -1], vec![0], vec![1, 2]),
        Err(CirculationError::BoundCount { edges: 1, bounds: 2 })
    );
    let crossed = Err(CirculationError::InvalidBounds { edge: EdgeId::new(0) });
    assert_eq!(new(vec![0, 0], vec![2], vec![1]), crossed);
    assert_eq!(new(vec![0, 0], vec![-1], vec![1]), crossed);
    assert_eq!(new(vec![0, 0], vec![INFINITE], vec![INFINITE]), crossed);
    assert_eq!(
        new(vec![2, -1], vec![0], vec![5]),
        Err(CirculationError::Unbalanced { total: 1 })
    );
}

#[test]
fn totals_that_could_overflow_are_refused() {
    let graph = Digraph::from_edges(2, &[0, 0], &[1, 1]).unwrap();
    let new =
        |supplies: Vec<i64>, lower: Vec<i64>, upper: Vec<i64>| Instance::new(graph.clone(), supplies, lower, upper);

    // T is 2⁶¹ − 1 at most, so 4T stays below i64::MAX.
    let largest = (1_i64 << 61) - 1;
    assert!(new(vec![0, 0], vec![0, 0], vec![largest, INFINITE]).is_ok());
    assert_eq!(
        new(vec![0, 0], vec![0, 0], vec![largest + 1, INFINITE]),
        Err(CirculationError::Overflow)
    );
    // A lower bound counts twice.
    assert_eq!(
        new(vec![0, 0], vec![1 << 60, 0], vec![1 << 60, 0]),
        Err(CirculationError::Overflow)
    );
    assert_eq!(
        new(vec![i64::MIN, 0], vec![0, 0], vec![0, 0]),
        Err(CirculationError::Overflow)
    );
}

#[test]
fn a_wrong_flow_is_refused() {
    let instance = instance(&[2, 0, -2], &[arc(0, 1, 1, 3), arc(1, 2, 0, INFINITE), arc(0, 2, 0, 1)]);
    assert_eq!(instance.check_flow(&[1, 1, 1]), Ok(()));

    assert_eq!(
        instance.check_flow(&[1, 1]),
        Err(Violation::FlowCount { edges: 3, flows: 2 })
    );
    let out_of_bounds = |edge| {
        Err(Violation::OutOfBounds {
            edge: EdgeId::new(edge),
        })
    };
    assert_eq!(instance.check_flow(&[0, 0, 2]), out_of_bounds(0));
    assert_eq!(instance.check_flow(&[4, 4, -2]), out_of_bounds(0));
    assert_eq!(instance.check_flow(&[2, 2, 2]), out_of_bounds(2));
    assert_eq!(instance.check_flow(&[1, INFINITE, 1]), out_of_bounds(1));
    assert_eq!(
        instance.check_flow(&[2, 1, 0]),
        Err(Violation::Unbalanced { node: NodeId::new(1) })
    );
    assert_eq!(
        instance.check_flow(&[1, 2, 1]),
        Err(Violation::Unbalanced { node: NodeId::new(1) })
    );
}

#[test]
fn flows_that_sum_past_the_range_are_refused() {
    let instance = instance(&[0, 0], &[arc(0, 1, 0, INFINITE), arc(0, 1, 0, INFINITE)]);
    let huge = INFINITE - 1;

    assert_eq!(
        instance.check_flow(&[huge, huge]),
        Err(Violation::FlowRange { node: NodeId::new(0) })
    );
}

#[test]
fn a_wrong_barrier_is_refused() {
    // Node 2 demands 4, and 3 can reach it, 2 of them through node 1.
    let instance = instance(&[4, 0, -4], &[arc(0, 1, 0, 2), arc(1, 2, 1, 5), arc(0, 2, 0, 1)]);
    assert_eq!(instance.check_barrier(&nodes(&[1, 2])), Ok(()));
    assert_eq!(instance.check_barrier(&nodes(&[2, 1])), Ok(()));

    assert_eq!(
        instance.check_barrier(&nodes(&[1, 3])),
        Err(Violation::UnknownNode { node: NodeId::new(3) })
    );
    assert_eq!(
        instance.check_barrier(&nodes(&[1, 2, 1])),
        Err(Violation::RepeatedNode { node: NodeId::new(1) })
    );
    // Node 2 alone can receive 6, 5 of them from node 1.
    assert_eq!(
        instance.check_barrier(&nodes(&[2])),
        Err(Violation::RequirementMet {
            requirement: 4,
            capacity: 6
        })
    );
    // Node 1 must pass on at least 1, which it can receive.
    assert_eq!(
        instance.check_barrier(&nodes(&[1])),
        Err(Violation::RequirementMet {
            requirement: 0,
            capacity: 1
        })
    );
    assert_eq!(
        instance.check_barrier(&[]),
        Err(Violation::RequirementMet {
            requirement: 0,
            capacity: 0
        })
    );

    let unbounded = self::instance(&[4, 0, -4], &[arc(0, 1, 0, INFINITE), arc(1, 2, 0, 1)]);
    assert_eq!(
        unbounded.check_barrier(&nodes(&[1, 2])),
        Err(Violation::InfiniteInflow { edge: EdgeId::new(0) })
    );
    assert_eq!(unbounded.check_barrier(&nodes(&[2])), Ok(()));
}

#[test]
fn a_p_min_file_is_read_through_the_shared_reader() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let read = |name: &str| {
        let network = min::read(&std::fs::read(fixtures.join(name)).unwrap()).unwrap();
        Instance::new(
            network.graph,
            network.supplies,
            network.lower_bounds,
            network.capacities,
        )
    };

    let feasible = read("tiny-min.dimacs").unwrap();
    assert!(checked_feasibility(&feasible));
    let infeasible = read("infeasible-min.dimacs").unwrap();
    assert_eq!(barrier_of(&infeasible), nodes(&[1, 2]));
    assert_eq!(
        read("unbalanced-min.dimacs"),
        Err(CirculationError::Unbalanced { total: 1 })
    );
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn feasibility_agrees_with_the_oracle(instance in small_network(4, 4)) {
        prop_assert_eq!(checked_feasibility(&instance), brute_force::has_feasible_flow(&instance).unwrap());
    }

    #[test]
    fn permuting_the_edges_leaves_feasibility_unchanged(instance in small_network(8, 24), salt: u64) {
        prop_assert_eq!(checked_feasibility(&permuted(&instance, salt)), checked_feasibility(&instance));
    }

    #[test]
    fn a_planted_flow_is_feasible(nodes in 2..40_u32, edge_share in 0..=100_u32, seed: u64) {
        let edges = nodes * (nodes - 1) * edge_share / 100;
        let planted = planted_circulation(nodes, edges, seed).unwrap();
        prop_assert_eq!(planted.instance.check_flow(&planted.flows), Ok(()));
        prop_assert!(checked_feasibility(&planted.instance));
    }
}
