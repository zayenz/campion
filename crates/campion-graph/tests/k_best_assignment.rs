//! The public behaviour of k-best assignment, its checker and its oracle.

use campion_graph::assignment::{
    AssignmentOutcome, CostedAssignment, Instance, KBestViolation, Violation, k_best_assignments,
};
use campion_graph::brute_force::k_best_assignment_costs;
use campion_graph::{EdgeId, Graph, NodeId, Sides};
use campion_testkit::{property_config, scrambled, shuffled};
use proptest::prelude::*;

const FORBIDDEN: i64 = i64::MAX;

/// More assignments than any generated instance has.
const ALL: usize = 100_000;

fn edges(ids: &[u32]) -> Vec<EdgeId> {
    ids.iter().copied().map(EdgeId::new).collect()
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

    fn solve(&self, k: usize) -> AssignmentOutcome<Vec<CostedAssignment<i64>>> {
        k_best_assignments(&self.graph, &self.sides, &self.costs, k).unwrap()
    }

    fn optimal(&self, k: usize) -> Vec<CostedAssignment<i64>> {
        match self.solve(k) {
            AssignmentOutcome::Optimal(found) => found,
            AssignmentOutcome::Infeasible { violator } => panic!("infeasible with violator {violator:?}"),
        }
    }

    /// Returns the costs of the `k` cheapest assignments, or `None` if there is none.
    fn costs_of(&self, k: usize) -> Option<Vec<i64>> {
        match self.solve(k) {
            AssignmentOutcome::Optimal(found) => Some(found.iter().map(|assignment| assignment.cost).collect()),
            AssignmentOutcome::Infeasible { .. } => None,
        }
    }

    fn oracle(&self, k: usize) -> Vec<i64> {
        k_best_assignment_costs(&self.graph, &self.sides, &self.costs, k).unwrap()
    }

    /// Returns this instance with its edges in the order of `order`, a permutation.
    fn permuted(&self, order: &[usize]) -> Self {
        let ends: Vec<(u32, u32)> = order
            .iter()
            .map(|&position| {
                let [first, second] = self.graph.ends(EdgeId::new(position as u32));
                (first.index() as u32, second.index() as u32)
            })
            .collect();
        Self {
            graph: graph(self.graph.node_count(), &ends),
            sides: self.sides.clone(),
            costs: order.iter().map(|&position| self.costs[position]).collect(),
        }
    }
}

/// Two left nodes, 0 and 1, and two right nodes, 2 and 3, as in `k-best-asn.dimacs`.
/// Edges 0 and 1 join nodes 0 and 2 at costs 1 and 4, so the assignments are edges 0
/// and 2 at 3, edges 1 and 2 at 6 and edges 3 and 4 at 6.
fn parallel() -> Bipartite {
    Bipartite::new(
        4,
        vec![false, false, true, true],
        &[(0, 2), (0, 2), (1, 3), (0, 3), (1, 2)],
        vec![1, 4, 2, 3, 3],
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
    let left = (scrambled(seed, 1000) % 5) as u32;
    let right = if scrambled(seed, 1001).is_multiple_of(2) {
        left
    } else {
        (scrambled(seed, 1002) % 6) as u32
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
    for index in 0..(scrambled(seed, 1100) % 18) as usize {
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

/// Asserts everything a result for `k` promises, against the oracle and the checkers.
fn assert_result_holds(bipartite: &Bipartite, k: usize) {
    let oracle = bipartite.oracle(k);
    let instance = bipartite.instance();
    match bipartite.solve(k) {
        AssignmentOutcome::Optimal(found) => {
            let costs: Vec<i64> = found.iter().map(|assignment| assignment.cost).collect();
            assert_eq!(costs, oracle, "k = {k}");
            assert!(found.iter().all(|assignment| assignment.edges.is_sorted()));
            let claimed: Vec<Vec<EdgeId>> = found.into_iter().map(|assignment| assignment.edges).collect();
            assert_eq!(instance.check_k_best(&claimed), Ok(costs));
        }
        AssignmentOutcome::Infeasible { violator } => {
            assert!(oracle.is_empty(), "k = {k}");
            assert_eq!(instance.check_violator(&violator), Ok(()));
        }
    }
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn the_costs_are_the_cheapest_that_the_oracle_finds(seed in any::<u64>()) {
        let bipartite = bipartite_from(seed);
        for k in [0, 1, 2, 5, 17, ALL] {
            assert_result_holds(&bipartite, k);
        }
    }

    #[test]
    fn permuting_the_edges_keeps_the_costs(seed in any::<u64>(), salt in any::<u64>()) {
        let bipartite = bipartite_from(seed);
        let permuted = bipartite.permuted(&shuffled(bipartite.costs.len(), salt));
        prop_assert_eq!(permuted.costs_of(ALL), bipartite.costs_of(ALL));
    }
}

/// The generator must reach square and rectangular instances with several assignments,
/// tied costs among them, and infeasible instances.
#[test]
fn the_generated_instances_cover_every_kind_of_result() {
    let (mut square, mut rectangular, mut tied, mut infeasible) = (0, 0, 0, 0);
    for seed in 0..500 {
        let bipartite = bipartite_from(seed);
        let Some(costs) = bipartite.costs_of(ALL) else {
            infeasible += 1;
            continue;
        };
        if costs.len() < 3 {
            continue;
        }
        let right = (0..bipartite.graph.node_count())
            .filter(|&node| bipartite.sides.is_right(NodeId::new(node)))
            .count() as u32;
        if 2 * right == bipartite.graph.node_count() {
            square += 1;
        } else {
            rectangular += 1;
        }
        if costs.windows(2).any(|pair| pair[0] == pair[1]) {
            tied += 1;
        }
    }
    assert!(square > 20 && rectangular > 20 && tied > 20 && infeasible > 20);
}

#[test]
fn assignments_that_differ_only_in_a_parallel_edge_are_listed_apart() {
    let found = parallel().optimal(10);

    assert_eq!(found.len(), 3);
    assert_eq!(
        found[0],
        CostedAssignment {
            edges: edges(&[0, 2]),
            cost: 3
        }
    );
    let mut rest: Vec<Vec<EdgeId>> = found[1..].iter().map(|assignment| assignment.edges.clone()).collect();
    rest.sort();
    assert_eq!(rest, [edges(&[1, 2]), edges(&[3, 4])]);
    assert!(found[1..].iter().all(|assignment| assignment.cost == 6));
}

#[test]
fn asking_for_more_assignments_than_exist_returns_them_all() {
    let parallel = parallel();

    assert_eq!(parallel.costs_of(2), Some(vec![3, 6]));
    assert_eq!(parallel.costs_of(3), Some(vec![3, 6, 6]));
    assert_eq!(parallel.costs_of(ALL), Some(vec![3, 6, 6]));
    assert_eq!(parallel.costs_of(0), Some(vec![]));
}

#[test]
fn a_rectangular_instance_lists_every_partner_of_its_smaller_side() {
    // Right node 3 is the smaller side, with an edge from each left node.
    let bipartite = Bipartite::new(
        4,
        vec![false, false, false, true],
        &[(0, 3), (1, 3), (2, 3)],
        vec![1, 7, 4],
    );

    let found = bipartite.optimal(ALL);

    let listed: Vec<(Vec<EdgeId>, i64)> = found.into_iter().map(|found| (found.edges, found.cost)).collect();
    assert_eq!(listed, [(edges(&[0]), 1), (edges(&[2]), 4), (edges(&[1]), 7)]);
}

#[test]
fn an_instance_with_no_complete_assignment_is_infeasible_whatever_k_is() {
    // Left nodes 0 and 1 share right node 2, and left node 1's edge to node 3 is
    // forbidden.
    let bipartite = Bipartite::new(
        4,
        vec![false, false, true, true],
        &[(0, 2), (1, 2), (1, 3)],
        vec![1, 2, FORBIDDEN],
    );

    for k in [0, 1, ALL] {
        let AssignmentOutcome::Infeasible { violator } = bipartite.solve(k) else {
            panic!("node 3 is reached only by a forbidden edge");
        };
        assert_eq!(bipartite.instance().check_violator(&violator), Ok(()));
    }
}

#[test]
fn an_empty_side_has_one_empty_assignment() {
    let bipartite = Bipartite::new(2, vec![false, false], &[], vec![]);

    assert_eq!(bipartite.optimal(ALL), [CostedAssignment { edges: vec![], cost: 0 }]);
    assert_eq!(bipartite.instance().check_k_best(&[vec![]]), Ok(vec![0]));
    assert_eq!(bipartite.oracle(ALL), [0]);
}

#[test]
fn float_costs_are_listed_in_order() {
    let graph = graph(4, &[(0, 2), (0, 2), (1, 3), (0, 3), (1, 2)]);
    let sides = Sides::new(&graph, vec![false, false, true, true]).unwrap();
    let costs = [0.5, 2.0, 1.0, 1.5, f64::INFINITY];

    let AssignmentOutcome::Optimal(found) = k_best_assignments(&graph, &sides, &costs, ALL).unwrap() else {
        panic!("edges 0 and 2 are a perfect matching");
    };

    let found_costs: Vec<f64> = found.iter().map(|assignment| assignment.cost).collect();
    assert_eq!(found_costs, [1.5, 3.0]);
}

#[test]
fn the_checker_refuses_lists_that_are_incomplete_repeated_or_out_of_order() {
    let parallel = parallel();
    let instance = parallel.instance();

    let refusals = [
        (
            vec![edges(&[0])],
            KBestViolation::Assignment {
                position: 0,
                violation: Violation::Uncovered { node: NodeId::new(1) },
            },
        ),
        (
            vec![edges(&[0, 2]), edges(&[0, 1, 2])],
            KBestViolation::Assignment {
                position: 1,
                violation: Violation::SharedNode { node: NodeId::new(0) },
            },
        ),
        (
            vec![edges(&[0, 2]), edges(&[3, 9])],
            KBestViolation::Assignment {
                position: 1,
                violation: Violation::UnknownEdge { edge: EdgeId::new(9) },
            },
        ),
        (
            vec![edges(&[0, 2]), edges(&[3, 4]), edges(&[2, 0])],
            KBestViolation::Repeated { first: 0, second: 2 },
        ),
        (
            vec![edges(&[3, 4]), edges(&[0, 2])],
            KBestViolation::Descending { position: 1 },
        ),
    ];
    for (claimed, refusal) in refusals {
        assert_eq!(instance.check_k_best(&claimed), Err(refusal), "{claimed:?}");
    }
    assert_eq!(instance.check_k_best(&[]), Ok(vec![]));
}

#[test]
fn the_oracle_finds_known_values() {
    let parallel = parallel();
    assert_eq!(parallel.oracle(ALL), [3, 6, 6]);
    assert_eq!(parallel.oracle(1), [3]);
    assert_eq!(parallel.oracle(0), Vec::<i64>::new());

    let blocked = Bipartite::new(4, vec![false, false, true, true], &[(0, 2), (1, 2)], vec![1, 1]);
    assert_eq!(blocked.oracle(ALL), Vec::<i64>::new());
}
