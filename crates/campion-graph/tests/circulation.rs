//! Feasible circulations against an oracle over integer flows, their checker against
//! wrong claims, the reading of `p min` files, and re-solves of a workspace against solves
//! from scratch and an oracle over every feasible flow.

use std::path::Path;

use campion_graph::brute_force;
use campion_graph::circulation::{
    CirculationError, CirculationOutcome, CirculationStatus, CirculationWorkspace, Instance, Violation, solve,
};
use campion_graph::formats::min;
use campion_graph::generators::planted_circulation;
use campion_graph::scc::strongly_connected_components;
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

/// One change of a search's upper bounds: lower one edge's upper bound, or go back to
/// bounds saved before an earlier change.
#[derive(Debug, Clone, Copy)]
enum Step {
    Lower { pick: u64, amount: u64 },
    Rollback { pick: u64 },
}

fn steps(max_len: usize) -> impl Strategy<Value = Vec<Step>> {
    let step = prop_oneof![
        3 => (any::<u64>(), any::<u64>()).prop_map(|(pick, amount)| Step::Lower { pick, amount }),
        1 => any::<u64>().prop_map(|pick| Step::Rollback { pick }),
    ];
    prop::collection::vec(step, 1..=max_len)
}

/// Returns the upper bounds of `instance` after each of `steps`. A lowered bound goes to
/// the lower bound one time in three, and an infinite one becomes finite. A rollback
/// returns to the bounds before a lowering, as a backtracking search does.
fn upper_bound_sequence(instance: &Instance, steps: &[Step]) -> Vec<Vec<i64>> {
    let lower_bounds = instance.lower_bounds();
    let mut current = instance.upper_bounds().to_vec();
    let mut saved: Vec<Vec<i64>> = Vec::new();
    let mut sequence = Vec::new();
    for &step in steps {
        match step {
            Step::Lower { pick, amount } if !current.is_empty() => {
                let edge = (pick % current.len() as u64) as usize;
                let lower = lower_bounds[edge];
                let room = if current[edge] == INFINITE {
                    100
                } else {
                    current[edge] - lower
                };
                saved.push(current.clone());
                current[edge] = if amount % 3 == 0 {
                    lower
                } else {
                    lower + (amount % (room as u64 + 1)) as i64
                };
            }
            Step::Rollback { pick } if !saved.is_empty() => {
                let depth = (pick % saved.len() as u64) as usize;
                current = saved[depth].clone();
                saved.truncate(depth);
            }
            _ => {}
        }
        sequence.push(current.clone());
    }
    sequence
}

/// Solves `workspace` for each bound of `sequence` and hands each status to `inspect`.
fn replay(
    workspace: &mut CirculationWorkspace,
    sequence: &[Vec<i64>],
    mut inspect: impl FnMut(&mut CirculationWorkspace, CirculationStatus),
) {
    for upper_bounds in sequence {
        let status = workspace.solve(upper_bounds).unwrap();
        inspect(workspace, status);
    }
}

/// Confirms that the workspace's instance is `original` with the workspace's upper
/// bounds, that its result passes the checker, and that a solve from scratch agrees on
/// feasibility.
fn assert_agrees_with_scratch(original: &Instance, workspace: &CirculationWorkspace, status: CirculationStatus) {
    let current = workspace.instance();
    let scratch = Instance::new(
        original.graph().clone(),
        original.supplies().to_vec(),
        original.lower_bounds().to_vec(),
        current.upper_bounds().to_vec(),
    )
    .unwrap();
    assert_eq!(current, &scratch);
    match status {
        CirculationStatus::Feasible => {
            assert_eq!(current.check_flow(workspace.flows()), Ok(()));
            assert!(workspace.barrier().is_empty());
        }
        CirculationStatus::Infeasible => assert_eq!(current.check_barrier(workspace.barrier()), Ok(())),
    }
    let is_feasible = matches!(solve(&scratch), CirculationOutcome::Feasible { .. });
    assert_eq!(is_feasible, status == CirculationStatus::Feasible);
}

/// The residual graph of `flows`: per edge, an arc along it below its upper bound and
/// one against it above its lower bound.
fn residual_digraph(instance: &Instance, flows: &[i64]) -> Digraph {
    let mut tails = Vec::new();
    let mut heads = Vec::new();
    let bounds = instance.lower_bounds().iter().zip(instance.upper_bounds());
    for ((&[tail, head], &flow), (&lower, &upper)) in instance.graph().edges().iter().zip(flows).zip(bounds) {
        let (tail, head) = (tail.index() as u32, head.index() as u32);
        if flow < upper {
            tails.push(tail);
            heads.push(head);
        }
        if flow > lower {
            tails.push(head);
            heads.push(tail);
        }
    }
    Digraph::from_edges(instance.graph().node_count(), &tails, &heads).unwrap()
}

/// Confirms the components against a search of the residual graph built explicitly, and
/// that each separating set holds the right end, not the other, and no residual arc
/// leaves it.
fn assert_residual_witnesses(workspace: &mut CirculationWorkspace) {
    let instance = workspace.instance().clone();
    let flows = workspace.flows().to_vec();
    let residual = residual_digraph(&instance, &flows);
    let expected: Vec<Option<u32>> = strongly_connected_components(&residual)
        .labels
        .into_iter()
        .map(Some)
        .collect();
    assert_eq!(workspace.residual_labels(), expected);

    let mut set = Vec::new();
    for edge in (0..instance.graph().edge_count()).map(EdgeId::new) {
        let separating = workspace.separating_set(edge, &mut set).map(<[NodeId]>::to_vec);
        if workspace.can_leave_bound(edge) != Some(false) {
            assert_eq!(separating, None);
            continue;
        }
        let separating = separating.unwrap();
        let [tail, head] = instance.graph().ends(edge);
        let (inside, outside) = if flows[edge.index()] == instance.upper_bounds()[edge.index()] {
            (tail, head)
        } else {
            (head, tail)
        };
        assert!(separating.contains(&inside));
        assert!(!separating.contains(&outside));
        for &[from, to] in residual.edges() {
            assert!(!separating.contains(&from) || separating.contains(&to));
        }
    }
}

/// Per edge, the lowest and the highest flow among every integer feasible flow of
/// `instance`, whose upper bounds are finite, or `None` if it has no feasible flow.
fn flow_ranges(instance: &Instance) -> Option<Vec<[i64; 2]>> {
    let lower_bounds = instance.lower_bounds();
    let upper_bounds = instance.upper_bounds();
    let mut ranges: Option<Vec<[i64; 2]>> = None;
    // An odometer over the flows, the first edge turning fastest.
    let mut flows = lower_bounds.to_vec();
    loop {
        if instance.check_flow(&flows).is_ok() {
            let ranges = ranges.get_or_insert_with(|| flows.iter().map(|&flow| [flow, flow]).collect());
            for (range, &flow) in ranges.iter_mut().zip(&flows) {
                *range = [range[0].min(flow), range[1].max(flow)];
            }
        }
        let Some(edge) = (0..flows.len()).find(|&edge| flows[edge] < upper_bounds[edge]) else {
            return ranges;
        };
        flows[edge] += 1;
        flows[..edge].copy_from_slice(&lower_bounds[..edge]);
    }
}

/// Confirms feasibility and every edge's report against [`flow_ranges`].
fn assert_reports_match_the_oracle(workspace: &CirculationWorkspace, status: CirculationStatus) {
    let instance = workspace.instance();
    let ranges = flow_ranges(instance);
    assert_eq!(ranges.is_some(), status == CirculationStatus::Feasible);
    let Some(ranges) = ranges else {
        assert!((0..instance.graph().edge_count()).all(|edge| workspace.can_leave_bound(EdgeId::new(edge)).is_none()));
        return;
    };
    for (index, [lowest, highest]) in ranges.into_iter().enumerate() {
        let (lower, upper) = (instance.lower_bounds()[index], instance.upper_bounds()[index]);
        let flow = workspace.flows()[index];
        let expected = if lower == upper || (lower < flow && flow < upper) {
            None
        } else if flow == upper {
            Some(lowest < upper)
        } else {
            Some(highest > lower)
        };
        assert_eq!(
            workspace.can_leave_bound(EdgeId::new(index as u32)),
            expected,
            "edge {index}"
        );
    }
}

/// A network of at most `max_nodes` nodes and `max_arcs` arcs, as [`small_network`] but
/// with every upper bound finite, so that [`flow_ranges`] can try every flow.
fn tiny_finite_network(max_nodes: u32, max_arcs: usize) -> impl Strategy<Value = Instance> {
    (1..=max_nodes).prop_flat_map(move |nodes| {
        let arcs = prop::collection::vec((0..nodes, 0..nodes, 0..=2_i64, 0..=2_i64), 0..=max_arcs);
        let supplies = prop::collection::vec(-2..=2_i64, nodes as usize - 1);
        (arcs, supplies).prop_map(|(arcs, mut supplies)| {
            supplies.push(-supplies.iter().sum::<i64>());
            let arcs: Vec<Arc> = arcs
                .into_iter()
                .map(|(tail, head, lower, room)| arc(tail, head, lower, lower + room))
                .collect();
            instance(&supplies, &arcs)
        })
    })
}

fn feasible_workspace(instance: Instance) -> CirculationWorkspace {
    let upper_bounds = instance.upper_bounds().to_vec();
    let mut workspace = CirculationWorkspace::new(instance).unwrap();
    assert_eq!(workspace.solve(&upper_bounds), Ok(CirculationStatus::Feasible));
    workspace
}

#[test]
fn an_edge_strictly_between_its_bounds_or_with_equal_bounds_is_not_reported() {
    // Both flows are fixed at 1, yet the residual graph runs both ways between the nodes.
    let workspace = feasible_workspace(instance(&[0, 0], &[arc(0, 1, 0, 2), arc(1, 0, 1, 1)]));

    assert_eq!(workspace.flows(), [1, 1]);
    assert_eq!(workspace.residual_labels(), [Some(0), Some(0)]);
    assert_eq!(workspace.can_leave_bound(EdgeId::new(0)), None);
    assert_eq!(workspace.can_leave_bound(EdgeId::new(1)), None);
    assert_reports_match_the_oracle(&workspace, CirculationStatus::Feasible);
}

#[test]
fn a_self_loop_can_always_leave_its_bound() {
    let workspace = feasible_workspace(instance(&[1, -1], &[arc(0, 0, 0, 2), arc(0, 1, 0, 1)]));

    assert_eq!(workspace.flows(), [0, 1]);
    assert_eq!(workspace.can_leave_bound(EdgeId::new(0)), Some(true));
    assert_eq!(workspace.can_leave_bound(EdgeId::new(1)), Some(false));
    assert_reports_match_the_oracle(&workspace, CirculationStatus::Feasible);
}

#[test]
fn an_edge_held_at_its_lower_bound_is_separated_from_its_tail() {
    // Node 0 sends 1 to node 2 through node 1. Arc 2 runs back from node 2 to node 1, and
    // can carry 1 only while arc 1 can carry 2.
    let mut workspace = feasible_workspace(instance(
        &[1, 0, -1],
        &[arc(0, 1, 1, 1), arc(1, 2, 0, 3), arc(2, 1, 0, 1)],
    ));
    assert_eq!(workspace.flows(), [1, 1, 0]);
    assert_eq!(workspace.can_leave_bound(EdgeId::new(2)), Some(true));

    assert_eq!(workspace.solve(&[1, 1, 1]), Ok(CirculationStatus::Feasible));

    assert_eq!(workspace.can_leave_bound(EdgeId::new(2)), Some(false));
    let mut set = Vec::new();
    assert_eq!(
        workspace.separating_set(EdgeId::new(2), &mut set),
        Some(&[NodeId::new(1)][..])
    );
    assert_residual_witnesses(&mut workspace);
}

#[test]
fn bounds_that_rise_again_after_a_rollback_are_solved_afresh() {
    // Two routes from node 0 to node 2. Closing the one in use moves the flow, and
    // reopening it must not leave a stale residual.
    let original = instance(&[2, 0, -2], &[arc(0, 2, 0, 2), arc(0, 1, 0, 2), arc(1, 2, 0, 2)]);
    let mut workspace = CirculationWorkspace::new(original.clone()).unwrap();
    let sequence = [
        vec![2, 2, 2],
        vec![0, 2, 2],
        vec![0, 1, 2],
        vec![2, 2, 2],
        vec![1, 2, 2],
    ];
    let mut statuses = Vec::new();

    replay(&mut workspace, &sequence, |workspace, status| {
        assert_agrees_with_scratch(&original, workspace, status);
        statuses.push(status);
    });

    use CirculationStatus::{Feasible, Infeasible};
    assert_eq!(statuses, [Feasible, Feasible, Infeasible, Feasible, Feasible]);
}

#[test]
fn refused_bounds_leave_the_workspace_as_it_was() {
    let mut workspace = feasible_workspace(instance(&[1, -1], &[arc(0, 1, 1, 3)]));
    let before = workspace.clone();

    assert_eq!(
        workspace.solve(&[3, 3]),
        Err(CirculationError::BoundCount { edges: 1, bounds: 2 })
    );
    assert_eq!(
        workspace.solve(&[0]),
        Err(CirculationError::InvalidBounds { edge: EdgeId::new(0) })
    );
    assert_eq!(workspace.solve(&[1 << 61]), Err(CirculationError::Overflow));
    assert_eq!(workspace.instance(), before.instance());
    assert_eq!(workspace.flows(), before.flows());
    assert_eq!(
        workspace.can_leave_bound(EdgeId::new(0)),
        before.can_leave_bound(EdgeId::new(0))
    );
}

#[test]
fn a_repair_past_the_flow_range_starts_from_the_lower_bounds() {
    // A path of eight arcs with no upper bound carries 2⁵⁸. The instance is in range, but
    // the room to cancel that flow totals 2⁶¹, which a repair cannot take.
    let supply = 1_i64 << 58;
    let path: Vec<Arc> = (0..8).map(|node| arc(node, node + 1, 0, INFINITE)).collect();
    let mut supplies = vec![0; 9];
    supplies[0] = supply;
    supplies[8] = -supply;
    let mut workspace = feasible_workspace(instance(&supplies, &path));
    assert_eq!(workspace.flows(), [supply; 8]);

    assert_eq!(workspace.solve(&[INFINITE; 8]), Ok(CirculationStatus::Feasible));

    // A warm repair would have nothing to send.
    assert_eq!(workspace.augmentations(), 1);
    assert_eq!(workspace.instance().check_flow(workspace.flows()), Ok(()));
}

/// A global cardinality constraint as a b-flow: each of 30 variables sends 1 along an arc
/// of [0, 1] to one of its 6 values, and each of 10 values passes on 1 to 5 to a sink
/// that demands 30. Closing the arc that carries a variable's flow moves only that unit.
#[test]
fn closing_single_arcs_repairs_with_less_work_than_solving_afresh() {
    let (variables, values, domain) = (30_u32, 10_u32, 6_u32);
    let sink = variables + values;
    let mut arcs = Vec::new();
    for variable in 0..variables {
        arcs.extend((0..domain).map(|offset| arc(variable, variables + (variable + offset) % values, 0, 1)));
    }
    arcs.extend((0..values).map(|value| arc(variables + value, sink, 1, 5)));
    let mut supplies = vec![1; variables as usize];
    supplies.extend(vec![0; values as usize]);
    supplies.push(-(variables as i64));
    let original = instance(&supplies, &arcs);
    let mut warm = feasible_workspace(original.clone());

    let mut upper_bounds = original.upper_bounds().to_vec();
    let [
        mut warm_augmentations,
        mut warm_arcs,
        mut fresh_augmentations,
        mut fresh_arcs,
    ] = [0; 4];
    for variable in 0..20 {
        let domain_arcs = (variable * domain) as usize..((variable + 1) * domain) as usize;
        let used = domain_arcs.into_iter().find(|&edge| warm.flows()[edge] == 1).unwrap();
        upper_bounds[used] = 0;
        let mut fresh = CirculationWorkspace::new(original.clone()).unwrap();

        assert_eq!(warm.solve(&upper_bounds), Ok(CirculationStatus::Feasible));
        assert_eq!(fresh.solve(&upper_bounds), Ok(CirculationStatus::Feasible));
        assert!(warm.augmentations() < fresh.augmentations());
        assert!(warm.scanned_arcs() < fresh.scanned_arcs());
        warm_augmentations += warm.augmentations();
        warm_arcs += warm.scanned_arcs();
        fresh_augmentations += fresh.augmentations();
        fresh_arcs += fresh.scanned_arcs();
    }

    // The module documentation quotes these totals.
    assert_eq!(
        [warm_augmentations, fresh_augmentations, warm_arcs, fresh_arcs],
        [20, 600, 21_168, 49_409]
    );
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn re_solves_agree_with_solves_from_scratch(
        nodes in 2..30_u32,
        edge_share in 0..=100_u32,
        seed: u64,
        steps in steps(16),
    ) {
        let edges = nodes * (nodes - 1) * edge_share / 100;
        let original = planted_circulation(nodes, edges, seed).unwrap().instance;
        let sequence = upper_bound_sequence(&original, &steps);
        let mut workspace = CirculationWorkspace::new(original.clone()).unwrap();
        workspace.solve(original.upper_bounds()).unwrap();

        replay(&mut workspace, &sequence, |workspace, status| {
            assert_agrees_with_scratch(&original, workspace, status);
            if status == CirculationStatus::Feasible {
                assert_residual_witnesses(workspace);
            }
        });
    }

    #[test]
    fn re_solves_of_self_loops_and_parallel_arcs_agree_with_solves_from_scratch(
        original in small_network(6, 12),
        steps in steps(12),
    ) {
        let sequence = upper_bound_sequence(&original, &steps);
        let mut workspace = CirculationWorkspace::new(original.clone()).unwrap();

        replay(&mut workspace, &sequence, |workspace, status| {
            assert_agrees_with_scratch(&original, workspace, status);
            if status == CirculationStatus::Feasible {
                assert_residual_witnesses(workspace);
            }
        });
    }

    #[test]
    fn reported_edges_agree_with_every_feasible_flow(original in tiny_finite_network(4, 5), steps in steps(4)) {
        let mut sequence = vec![original.upper_bounds().to_vec()];
        sequence.extend(upper_bound_sequence(&original, &steps));
        let mut workspace = CirculationWorkspace::new(original).unwrap();

        replay(&mut workspace, &sequence, |workspace, status| assert_reports_match_the_oracle(workspace, status));
    }
}
