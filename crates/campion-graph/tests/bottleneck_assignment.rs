//! The public behaviour of bottleneck assignment, its checker and its oracle.

use campion_graph::assignment::{AssignmentOutcome, BottleneckAssignment, Instance, Violation, bottleneck_assignment};
use campion_graph::brute_force::bottleneck_assignment_cost;
use campion_graph::{EdgeId, Graph, NodeId, Sides};
use campion_testkit::{property_config, scrambled, shuffled};
use proptest::prelude::*;

const FORBIDDEN: i64 = i64::MAX;

fn edges(ids: &[u32]) -> Vec<EdgeId> {
    ids.iter().copied().map(EdgeId::new).collect()
}

fn nodes(ids: &[u32]) -> Vec<NodeId> {
    ids.iter().copied().map(NodeId::new).collect()
}

fn graph(node_count: u32, ends: &[(u32, u32)]) -> Graph {
    let (sources, targets): (Vec<u32>, Vec<u32>) = ends.iter().copied().unzip();
    Graph::from_edges(node_count, &sources, &targets).unwrap()
}

/// A graph split by sides, with its costs.
#[derive(Debug, Clone)]
struct Bipartite {
    graph: Graph,
    sides: Sides,
    costs: Vec<i64>,
}

impl Bipartite {
    fn new(node_count: u32, is_right: Vec<bool>, ends: &[(u32, u32)], costs: Vec<i64>) -> Self {
        let graph = graph(node_count, ends);
        let sides = Sides::new(&graph, is_right).unwrap();
        Self { graph, sides, costs }
    }

    fn instance(&self) -> Instance<'_, i64> {
        Instance::new(&self.graph, &self.sides, &self.costs).unwrap()
    }

    fn solve(&self) -> AssignmentOutcome<BottleneckAssignment<i64>> {
        bottleneck_assignment(&self.graph, &self.sides, &self.costs).unwrap()
    }

    fn optimal(&self) -> BottleneckAssignment<i64> {
        match self.solve() {
            AssignmentOutcome::Optimal(found) => found,
            AssignmentOutcome::Infeasible { violator } => panic!("infeasible with violator {violator:?}"),
        }
    }

    fn is_square(&self) -> bool {
        let right = (0..self.graph.node_count())
            .filter(|&node| self.sides.is_right(NodeId::new(node)))
            .count() as u32;
        2 * right == self.graph.node_count()
    }
}

/// Two left nodes, 0 and 1, and two right nodes, 2 and 3. The least-cost assignment,
/// edges 0 and 1, has a largest cost of 5, and edges 2 and 3 one of 3.
fn crossed() -> Bipartite {
    Bipartite::new(
        4,
        vec![false, false, true, true],
        &[(0, 2), (1, 3), (0, 3), (1, 2)],
        vec![0, 5, 3, 3],
    )
}

/// Returns a cost for `index`, a forbidden one about one time in five. The spread is
/// sometimes zero or one, so that ties are common and all-equal costs occur.
fn cost_from(seed: u64, index: usize) -> i64 {
    let spread = [0, 1, 3, 20][(scrambled(seed, 0) % 4) as usize];
    let draw = scrambled(seed, index + 1);
    if draw.is_multiple_of(5) {
        return FORBIDDEN;
    }
    ((draw / 5) % (2 * spread + 1)) as i64 - spread as i64
}

/// A multigraph with parallel edges, self-loops and side ids that interleave, small
/// enough for the oracle. Its sides are equal half of the time, and otherwise drawn
/// apart, so square and rectangular instances both occur.
fn bipartite_from(seed: u64) -> Bipartite {
    let left = (scrambled(seed, 1000) % 6) as u32;
    let right = if scrambled(seed, 1001).is_multiple_of(2) {
        left
    } else {
        (scrambled(seed, 1002) % 7) as u32
    };
    let node_count = left + right;
    let order = shuffled(node_count as usize, scrambled(seed, 1003));
    let mut is_right = vec![false; node_count as usize];
    for &node in &order[left as usize..] {
        is_right[node] = true;
    }
    let (lefts, rights) = (&order[..left as usize], &order[left as usize..]);
    let pick = |choices: &[usize], salt: u64| choices[(salt % choices.len() as u64) as usize] as u32;

    let mut ends = Vec::new();
    for index in 0..(scrambled(seed, 1100) % 20) as usize {
        let (first, second) = (scrambled(seed, 1200 + index), scrambled(seed, 1300 + index));
        if second.is_multiple_of(9) && node_count > 0 {
            let loop_node = (first % u64::from(node_count)) as u32;
            ends.push((loop_node, loop_node));
        } else if !lefts.is_empty() && !rights.is_empty() {
            let (left, right) = (pick(lefts, first), pick(rights, second));
            ends.push(if second.is_multiple_of(2) {
                (left, right)
            } else {
                (right, left)
            });
        }
    }
    let costs = (0..ends.len()).map(|index| cost_from(seed, index)).collect();
    Bipartite::new(node_count, is_right, &ends, costs)
}

/// Asserts everything a result promises, against the oracle and the checkers.
fn assert_result_holds(bipartite: &Bipartite) {
    let Bipartite { graph, sides, costs } = bipartite;
    let oracle = bottleneck_assignment_cost(graph, sides, costs).unwrap();
    let instance = bipartite.instance();
    match bipartite.solve() {
        AssignmentOutcome::Optimal(found) => {
            assert_eq!(oracle, Some(found.bottleneck));
            assert!(found.edges.is_sorted());
            assert!(found.violator.is_sorted());
            assert_eq!(
                instance.check_bottleneck(&found.edges, &found.violator),
                Ok(found.bottleneck)
            );
        }
        AssignmentOutcome::Infeasible { violator } => {
            assert_eq!(oracle, None);
            assert!(violator.is_sorted());
            assert_eq!(instance.check_violator(&violator), Ok(()));
        }
    }
}

fn bottleneck_of(bipartite: &Bipartite) -> Option<i64> {
    match bipartite.solve() {
        AssignmentOutcome::Optimal(found) => Some(found.bottleneck),
        AssignmentOutcome::Infeasible { .. } => None,
    }
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn results_agree_with_the_oracle_and_their_certificates(seed in any::<u64>()) {
        assert_result_holds(&bipartite_from(seed));
    }

    #[test]
    fn permuting_the_edges_keeps_the_bottleneck(seed in any::<u64>(), salt in any::<u64>()) {
        let bipartite = bipartite_from(seed);
        let order = shuffled(bipartite.costs.len(), salt);
        let ends: Vec<(u32, u32)> = order
            .iter()
            .map(|&position| {
                let [first, second] = bipartite.graph.ends(EdgeId::new(position as u32));
                (first.index() as u32, second.index() as u32)
            })
            .collect();
        let permuted = Bipartite {
            graph: graph(bipartite.graph.node_count(), &ends),
            sides: bipartite.sides.clone(),
            costs: order.iter().map(|&position| bipartite.costs[position]).collect(),
        };
        prop_assert_eq!(bottleneck_of(&permuted), bottleneck_of(&bipartite));
    }
}

/// The generator must reach square and rectangular instances, feasible and infeasible
/// ones, and bottlenecks above the least cost, whose violator comes from a failed probe.
#[test]
fn the_generated_instances_cover_every_kind_of_result() {
    let (mut square, mut rectangular, mut infeasible, mut probed) = (0, 0, 0, 0);
    for seed in 0..500 {
        let bipartite = bipartite_from(seed);
        match bipartite.solve() {
            AssignmentOutcome::Optimal(found) if !found.edges.is_empty() => {
                if bipartite.is_square() {
                    square += 1;
                } else {
                    rectangular += 1;
                }
                let least = bipartite.costs.iter().filter(|&&cost| cost != FORBIDDEN).min();
                if least.is_some_and(|&least| least < found.bottleneck) {
                    probed += 1;
                }
            }
            AssignmentOutcome::Optimal(_) => {}
            AssignmentOutcome::Infeasible { .. } => infeasible += 1,
        }
    }
    assert!(square > 20 && rectangular > 20 && infeasible > 20 && probed > 20);
}

#[test]
fn the_bottleneck_can_differ_from_the_least_cost_assignment() {
    let crossed = crossed();

    let found = crossed.optimal();

    assert_eq!(found.edges, edges(&[2, 3]));
    assert_eq!(found.bottleneck, 3);
    assert_eq!(
        crossed.instance().check_bottleneck(&found.edges, &found.violator),
        Ok(3)
    );
}

#[test]
fn a_rectangular_instance_covers_its_smaller_side_on_the_right() {
    // Right node 3 is the smaller side, and its cheapest edge, from node 0, costs 1. No
    // pair costs less, so node 3 alone is the violator.
    let bipartite = Bipartite::new(
        4,
        vec![false, false, false, true],
        &[(0, 3), (1, 3), (2, 3)],
        vec![1, 7, 4],
    );

    let found = bipartite.optimal();

    assert_eq!(found.edges, edges(&[0]));
    assert_eq!(found.bottleneck, 1);
    assert_eq!(found.violator, nodes(&[3]));
}

#[test]
fn an_instance_with_no_complete_assignment_is_infeasible_with_a_hall_violator() {
    // Left nodes 0 and 1 share right node 2, and left node 1's edge to node 3 is
    // forbidden.
    let bipartite = Bipartite::new(
        4,
        vec![false, false, true, true],
        &[(0, 2), (1, 2), (1, 3)],
        vec![1, 2, FORBIDDEN],
    );

    let AssignmentOutcome::Infeasible { violator } = bipartite.solve() else {
        panic!("node 3 is reached only by a forbidden edge");
    };

    assert_eq!(violator, nodes(&[0, 1]));
    assert_eq!(bipartite.instance().check_violator(&violator), Ok(()));
}

#[test]
fn an_empty_side_is_optimal_with_no_pairs() {
    let bipartite = Bipartite::new(2, vec![false, false], &[], vec![]);

    let found = bipartite.optimal();

    assert_eq!(
        found,
        BottleneckAssignment {
            edges: vec![],
            bottleneck: 0,
            violator: vec![],
        }
    );
    let instance = bipartite.instance();
    assert_eq!(instance.check_bottleneck(&[], &[]), Ok(0));
    assert_eq!(
        instance.check_bottleneck(&[], &nodes(&[0])),
        Err(Violation::ViolatorSide { node: NodeId::new(0) })
    );
}

#[test]
fn self_loops_and_parallel_edges_follow_the_least_cost_rules() {
    // A cheap self-loop on node 0, and parallel edges of costs 9 and 2.
    let bipartite = Bipartite::new(2, vec![false, true], &[(0, 0), (0, 1), (1, 0)], vec![-5, 9, 2]);

    let found = bipartite.optimal();

    assert_eq!(found.edges, edges(&[2]));
    assert_eq!(found.bottleneck, 2);
}

#[test]
fn float_costs_give_the_exact_bottleneck() {
    let graph = graph(4, &[(0, 2), (1, 3), (0, 3), (1, 2)]);
    let sides = Sides::new(&graph, vec![false, false, true, true]).unwrap();
    let costs = [0.1, 0.5, 0.3, f64::INFINITY];

    let AssignmentOutcome::Optimal(found) = bottleneck_assignment(&graph, &sides, &costs).unwrap() else {
        panic!("edges 0 and 1 are a perfect matching");
    };

    assert_eq!(found.bottleneck, 0.5);
    let instance = Instance::new(&graph, &sides, &costs).unwrap();
    assert_eq!(instance.check_bottleneck(&found.edges, &found.violator), Ok(0.5));
}

#[test]
fn the_checker_refuses_a_bottleneck_that_a_cheaper_assignment_beats() {
    let instance_owner = crossed();
    let instance = instance_owner.instance();

    // Edges 0 and 1 are complete, but edges 2 and 3 cost less than 5, which gives every
    // set of left nodes as many neighbours as members.
    for violator in [nodes(&[0]), nodes(&[1]), nodes(&[0, 1])] {
        let refusal = instance.check_bottleneck(&edges(&[0, 1]), &violator);
        assert!(
            matches!(refusal, Err(Violation::EnoughNeighbours { .. })),
            "{violator:?}: {refusal:?}"
        );
    }
}

#[test]
fn the_checker_refuses_a_violator_that_proves_too_little() {
    let instance_owner = crossed();
    let instance = instance_owner.instance();
    let found = instance_owner.optimal();
    // Below 3 only edge 0 remains, so node 1 alone is the violator.
    assert_eq!(found.violator, nodes(&[1]));

    let refusals = [
        (
            nodes(&[]),
            Violation::EnoughNeighbours {
                neighbours: 0,
                nodes: 0,
            },
        ),
        (
            nodes(&[0]),
            Violation::EnoughNeighbours {
                neighbours: 1,
                nodes: 1,
            },
        ),
        (nodes(&[2]), Violation::ViolatorSide { node: NodeId::new(2) }),
        (nodes(&[1, 1]), Violation::RepeatedNode { node: NodeId::new(1) }),
        (nodes(&[7]), Violation::UnknownNode { node: NodeId::new(7) }),
    ];
    for (violator, refusal) in refusals {
        assert_eq!(
            instance.check_bottleneck(&found.edges, &violator),
            Err(refusal),
            "{violator:?}"
        );
    }
}

#[test]
fn the_checker_refuses_claims_that_are_not_complete_assignments() {
    let instance_owner = crossed();
    let instance = instance_owner.instance();
    let violator = nodes(&[1]);

    assert_eq!(
        instance.check_bottleneck(&edges(&[2]), &violator),
        Err(Violation::Uncovered { node: NodeId::new(1) })
    );
    assert_eq!(
        instance.check_bottleneck(&edges(&[2, 3, 0]), &violator),
        Err(Violation::SharedNode { node: NodeId::new(0) })
    );
    assert_eq!(
        instance.check_bottleneck(&edges(&[2, 9]), &violator),
        Err(Violation::UnknownEdge { edge: EdgeId::new(9) })
    );
}

#[test]
fn the_oracle_finds_known_values() {
    let crossed = crossed();
    assert_eq!(
        bottleneck_assignment_cost(&crossed.graph, &crossed.sides, &crossed.costs),
        Ok(Some(3))
    );

    let negative = Bipartite::new(4, vec![false, false, true, true], &[(0, 2), (1, 3)], vec![-4, -7]);
    assert_eq!(
        bottleneck_assignment_cost(&negative.graph, &negative.sides, &negative.costs),
        Ok(Some(-4))
    );

    let blocked = Bipartite::new(4, vec![false, false, true, true], &[(0, 2), (1, 2)], vec![1, 1]);
    assert_eq!(
        bottleneck_assignment_cost(&blocked.graph, &blocked.sides, &blocked.costs),
        Ok(None)
    );
}
