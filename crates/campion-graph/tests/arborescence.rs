//! Minimum arborescences against an enumerating oracle, and the checkers against wrong
//! claims.

use campion_core::{CheckError, Cost, Solution, SolutionChecker};
use campion_graph::arborescence::{
    Arborescence, ArborescenceError, ArborescenceOutcome, DualSet, Duals, Instance, Violation, minimum_arborescence,
};
use campion_graph::brute_force::{self, BruteForceError, MAX_ARBORESCENCE_CHOICES};
use campion_graph::generators::{fill_weights, rooted_gnm};
use campion_graph::{Digraph, EdgeId, NodeId};
use campion_testkit::{property_config, shuffled};
use proptest::prelude::*;

const INFINITE: i64 = i64::MAX;

/// Enough nodes that a recursive expansion overflows the thread's stack.
const DEEP_CYCLES: u32 = 1_000_000;

/// An arc of a test graph: its tail, its head and its weight.
type Arc = (u32, u32, i64);

fn digraph(nodes: u32, arcs: &[Arc]) -> (Digraph, Vec<i64>) {
    let sources: Vec<u32> = arcs.iter().map(|arc| arc.0).collect();
    let targets: Vec<u32> = arcs.iter().map(|arc| arc.1).collect();
    let weights = arcs.iter().map(|arc| arc.2).collect();
    (Digraph::from_edges(nodes, &sources, &targets).unwrap(), weights)
}

fn edge_ids(ids: &[u32]) -> Vec<EdgeId> {
    ids.iter().copied().map(EdgeId::new).collect()
}

fn node_ids(ids: &[u32]) -> Vec<NodeId> {
    ids.iter().copied().map(NodeId::new).collect()
}

fn solved<C: Cost + Copy>(instance: &Instance<'_, C>) -> Arborescence<C> {
    match minimum_arborescence(instance) {
        ArborescenceOutcome::Optimal(found) => found,
        ArborescenceOutcome::Infeasible { unreachable } => panic!("{unreachable:?} are unreachable"),
    }
}

/// Returns how many contracted sets lie inside each other at most, so a set of nodes alone
/// counts one and a set holding it two.
fn nesting_depth<C>(duals: &Duals<C>) -> usize {
    let mut depths = vec![0; duals.sets.len()];
    for (id, set) in duals.sets.iter().enumerate() {
        if let Some(parent) = set.parent {
            depths[parent] = depths[parent].max(depths[id] + 1);
        }
    }
    depths.into_iter().max().unwrap_or(0)
}

/// A case of the property tests: arcs that can be self-loops, parallel, infinite and into
/// the root, with a root.
#[derive(Debug, Clone)]
struct Case {
    nodes: u32,
    arcs: Vec<Arc>,
    root: u32,
}

impl Case {
    fn digraph(&self) -> (Digraph, Vec<i64>) {
        digraph(self.nodes, &self.arcs)
    }

    fn root(&self) -> NodeId {
        NodeId::new(self.root)
    }
}

/// A weight that ties often, with some infinite ones.
fn small_weight() -> impl Strategy<Value = i64> {
    prop_oneof![9 => -3_i64..=3, 1 => Just(INFINITE)]
}

fn arc(nodes: u32) -> impl Strategy<Value = Arc> {
    (0..nodes, 0..nodes, small_weight())
}

/// A case of up to six nodes and 3n arcs, with any root, which is often infeasible.
fn any_case() -> impl Strategy<Value = Case> {
    (1..=6_u32).prop_flat_map(|nodes| {
        (prop::collection::vec(arc(nodes), 0..=3 * nodes as usize), 0..nodes).prop_map(move |(arcs, root)| Case {
            nodes,
            arcs,
            root,
        })
    })
}

/// A case whose arcs start with a tree from node 0, so that most are feasible.
fn rooted_case() -> impl Strategy<Value = Case> {
    (1..=6_u32).prop_flat_map(|nodes| {
        let tree = (1..nodes)
            .map(|node| (0..node, Just(node), small_weight()))
            .collect::<Vec<_>>();
        (tree, prop::collection::vec(arc(nodes), 0..=2 * nodes as usize)).prop_map(move |(tree, extra)| Case {
            nodes,
            arcs: tree.into_iter().chain(extra).collect(),
            root: 0,
        })
    })
}

/// Solves `instance`, compares the result with the oracle and confirms that every checker
/// accepts it.
fn assert_agrees_with_oracle(instance: &Instance<'_, i64>) -> Option<Arborescence<i64>> {
    let oracle = brute_force::minimum_arborescence_weight(instance).unwrap();
    match (minimum_arborescence(instance), oracle) {
        (ArborescenceOutcome::Optimal(found), Some(weight)) => {
            assert_eq!(found.weight, weight);
            assert_eq!(instance.check_optimal(&found.edges, &found.duals), Ok(()));
            let claimed = Solution::new(found.edges.clone(), found.weight).unwrap();
            assert_eq!(instance.check(&claimed), Ok(()));
            Some(found)
        }
        (ArborescenceOutcome::Infeasible { unreachable }, None) => {
            assert_eq!(instance.check_unreachable(&unreachable), Ok(()));
            None
        }
        (outcome, oracle) => panic!("{outcome:?} disagrees with {oracle:?}"),
    }
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn any_digraph_agrees_with_the_oracle(case in any_case()) {
        let (graph, weights) = case.digraph();
        assert_agrees_with_oracle(&Instance::new(&graph, &weights, case.root()).unwrap());
    }

    #[test]
    fn a_rooted_digraph_agrees_with_the_oracle(case in rooted_case()) {
        let (graph, weights) = case.digraph();
        assert_agrees_with_oracle(&Instance::new(&graph, &weights, case.root()).unwrap());
    }

    /// Swaps each arc of the optimum for each other arc into its head, which reaches
    /// arborescences that a wrong certificate could let through.
    #[test]
    fn only_arborescences_of_the_least_weight_pass_the_duals(case in rooted_case()) {
        let (graph, weights) = case.digraph();
        let instance = Instance::new(&graph, &weights, case.root()).unwrap();
        let Some(found) = assert_agrees_with_oracle(&instance) else {
            return Ok(());
        };
        for (position, replaced) in found.edges.iter().enumerate() {
            let head = graph.ends(*replaced)[1];
            for edge in (0..graph.edge_count()).map(EdgeId::new).filter(|&edge| graph.ends(edge)[1] == head) {
                let mut neighbour = found.edges.clone();
                neighbour[position] = edge;
                let Ok(weight) = instance.recompute_cost(&neighbour) else {
                    continue;
                };
                prop_assert!(weight >= found.weight);
                let verdict = instance.check_optimal(&neighbour, &found.duals);
                if weight > found.weight {
                    prop_assert_eq!(verdict, Err(Violation::DualTotal));
                } else {
                    prop_assert_eq!(verdict, Ok(()));
                }
            }
        }
    }

    #[test]
    fn permuting_the_edges_leaves_the_weight(case in any_case(), salt in any::<u64>()) {
        let (graph, weights) = case.digraph();
        let instance = Instance::new(&graph, &weights, case.root()).unwrap();
        let arcs: Vec<Arc> = shuffled(case.arcs.len(), salt).into_iter().map(|position| case.arcs[position]).collect();
        let (permuted_graph, permuted_weights) = digraph(case.nodes, &arcs);
        let permuted = Instance::new(&permuted_graph, &permuted_weights, case.root()).unwrap();

        match (minimum_arborescence(&instance), minimum_arborescence(&permuted)) {
            (ArborescenceOutcome::Optimal(first), ArborescenceOutcome::Optimal(second)) => {
                prop_assert_eq!(first.weight, second.weight);
            }
            (ArborescenceOutcome::Infeasible { unreachable: first }, ArborescenceOutcome::Infeasible { unreachable: second }) => {
                prop_assert_eq!(first, second);
            }
            (first, second) => panic!("{first:?} and {second:?} differ in feasibility"),
        }
    }

    #[test]
    fn a_repeated_solve_returns_the_same_result(case in any_case()) {
        let (graph, weights) = case.digraph();
        let instance = Instance::new(&graph, &weights, case.root()).unwrap();

        prop_assert_eq!(minimum_arborescence(&instance), minimum_arborescence(&instance));
    }

    #[test]
    fn an_infinite_arc_counts_as_absent(case in any_case()) {
        let (graph, weights) = case.digraph();
        let instance = Instance::new(&graph, &weights, case.root()).unwrap();
        let finite: Vec<Arc> = case.arcs.iter().copied().filter(|arc| arc.2 != INFINITE).collect();
        let (finite_graph, finite_weights) = digraph(case.nodes, &finite);
        let without = Instance::new(&finite_graph, &finite_weights, case.root()).unwrap();

        match (minimum_arborescence(&instance), minimum_arborescence(&without)) {
            (ArborescenceOutcome::Optimal(first), ArborescenceOutcome::Optimal(second)) => {
                prop_assert_eq!(first.weight, second.weight);
            }
            (ArborescenceOutcome::Infeasible { unreachable: first }, ArborescenceOutcome::Infeasible { unreachable: second }) => {
                prop_assert_eq!(first, second);
            }
            (first, second) => panic!("{first:?} and {second:?} differ in feasibility"),
        }
    }

    #[test]
    fn negative_weights_alone_agree_with_the_oracle(case in rooted_case()) {
        let arcs: Vec<Arc> = case.arcs.iter().map(|&(tail, head, weight)| {
            (tail, head, if weight == INFINITE { -9 } else { -1 - weight.abs() })
        }).collect();
        let (graph, weights) = digraph(case.nodes, &arcs);
        let instance = Instance::new(&graph, &weights, case.root()).unwrap();

        prop_assert!(assert_agrees_with_oracle(&instance).is_some());
    }

    #[test]
    fn integers_on_f64_give_the_results_of_i64(case in rooted_case()) {
        let (graph, weights) = case.digraph();
        let exact = Instance::new(&graph, &weights, case.root()).unwrap();
        let floats: Vec<f64> = weights.iter().map(|&weight| {
            if weight == INFINITE { f64::INFINITY } else { weight as f64 }
        }).collect();
        let instance = Instance::new(&graph, &floats, case.root()).unwrap();

        match (minimum_arborescence(&exact), minimum_arborescence(&instance)) {
            (ArborescenceOutcome::Optimal(expected), ArborescenceOutcome::Optimal(found)) => {
                prop_assert_eq!(found.weight, expected.weight as f64);
                prop_assert_eq!(instance.check_optimal(&found.edges, &found.duals), Ok(()));
            }
            (ArborescenceOutcome::Infeasible { unreachable: expected }, ArborescenceOutcome::Infeasible { unreachable }) => {
                prop_assert_eq!(unreachable, expected);
            }
            (expected, found) => panic!("{expected:?} and {found:?} differ in feasibility"),
        }
    }

    #[test]
    fn rounding_on_f64_still_gives_an_arborescence(case in rooted_case(), scale in 0.1_f64..10.0) {
        let (graph, weights) = case.digraph();
        let floats: Vec<f64> = weights.iter().map(|&weight| {
            if weight == INFINITE { f64::INFINITY } else { weight as f64 * scale }
        }).collect();
        let instance = Instance::new(&graph, &floats, case.root()).unwrap();

        if let ArborescenceOutcome::Optimal(found) = minimum_arborescence(&instance) {
            prop_assert_eq!(instance.recompute_cost(&found.edges), Ok(found.weight));
        }
    }
}

/// Random proptest cases rarely nest cycles, so this searches seeds until many do. A
/// solve that handled only a single level would fail here.
#[test]
fn seeded_digraphs_with_nested_cycles_agree_with_the_oracle() {
    let mut nested = 0;
    for seed in 0..2000 {
        let graph = rooted_gnm(10, 15, seed).unwrap();
        let mut weights = vec![0; graph.edge_count() as usize];
        fill_weights(&mut weights, -5..=5, seed).unwrap();
        let instance = Instance::new(&graph, &weights, NodeId::new(0)).unwrap();
        let found = assert_agrees_with_oracle(&instance).unwrap();
        if nesting_depth(&found.duals) >= 2 {
            nested += 1;
        }
    }
    assert!(nested > 20, "only {nested} seeds nest cycles");
}

/// Two copies of a shape where the arc entering a nested cycle has a different head from
/// the arc entering the inner cycle. Searching all the selected arcs from the root, as
/// Tarjan's paper does, can reach the inner cycle by a heavier path. The second copy swaps
/// two ids, so that no order of neighbours saves such a search.
fn gadgets() -> (Digraph, Vec<i64>) {
    digraph(
        9,
        &[
            (0, 2, 10),
            (1, 2, 1),
            (2, 4, 1),
            (4, 1, 1),
            (3, 1, 2),
            (2, 3, 1),
            (0, 6, 10),
            (5, 6, 1),
            (6, 7, 1),
            (7, 5, 1),
            (8, 5, 2),
            (6, 8, 1),
        ],
    )
}

#[test]
fn the_arc_entering_a_nested_cycle_decides_which_arcs_stay() {
    let (graph, weights) = gadgets();
    let instance = Instance::new(&graph, &weights, NodeId::new(0)).unwrap();

    let found = solved(&instance);

    assert_eq!(found.edges, edge_ids(&[0, 2, 3, 5, 6, 8, 9, 11]));
    assert_eq!(found.weight, 26);
    assert_eq!(nesting_depth(&found.duals), 2);
    assert_eq!(instance.check_optimal(&found.edges, &found.duals), Ok(()));

    let heavier = edge_ids(&[0, 2, 4, 5, 6, 8, 9, 11]);
    assert_eq!(instance.recompute_cost(&heavier), Ok(27));
    assert_eq!(
        instance.check_optimal(&heavier, &found.duals),
        Err(Violation::DualTotal)
    );
}

/// The fixture of the command line tests, with a nested cycle, a self-loop, an infinite
/// arc and an arc into the root. Its result has sets 5 and 6 above the nodes:
/// 5 holds nodes 1, 2 and 4, and 6 holds 5 and node 3.
fn nested() -> (Digraph, Vec<i64>) {
    digraph(
        5,
        &[
            (0, 2, 10),
            (1, 2, 1),
            (2, 4, 1),
            (4, 1, 1),
            (3, 1, 2),
            (2, 3, 1),
            (2, 2, -5),
            (0, 2, INFINITE),
            (3, 0, 6),
        ],
    )
}

#[test]
fn the_duals_name_each_cycle_after_its_members() {
    let (graph, weights) = nested();
    let instance = Instance::new(&graph, &weights, NodeId::new(0)).unwrap();

    let found = solved(&instance);

    assert_eq!(found.edges, edge_ids(&[0, 2, 3, 5]));
    assert_eq!(found.weight, 13);
    let parents: Vec<Option<usize>> = found.duals.sets.iter().map(|set| set.parent).collect();
    assert_eq!(parents, [None, Some(5), Some(5), Some(6), Some(5), Some(6), None]);
    let values: Vec<i64> = found.duals.sets.iter().map(|set| set.value).collect();
    assert_eq!(values, [0, 1, 1, 1, 1, 1, 8]);
}

/// Asserts that `tamper` makes the duals of [`nested`] fail with `expected`, and that an
/// honest result passes first.
fn assert_refused(tamper: impl FnOnce(&mut Vec<DualSet<i64>>), expected: Violation) {
    let (graph, weights) = nested();
    let instance = Instance::new(&graph, &weights, NodeId::new(0)).unwrap();
    let mut found = solved(&instance);
    assert_eq!(instance.check_optimal(&found.edges, &found.duals), Ok(()));

    tamper(&mut found.duals.sets);

    assert_eq!(instance.check_optimal(&found.edges, &found.duals), Err(expected));
}

#[test]
fn a_raised_value_overpays_an_arc() {
    assert_refused(|sets| sets[6].value += 1, Violation::Overpaid { edge: EdgeId::new(0) });
}

#[test]
fn a_lowered_value_misses_the_total() {
    assert_refused(|sets| sets[6].value -= 1, Violation::DualTotal);
}

#[test]
fn a_value_moved_between_sets_overpays_an_arc_though_the_total_holds() {
    let tamper = |sets: &mut Vec<DualSet<i64>>| {
        sets[1].value += 1;
        sets[4].value -= 1;
    };
    assert_refused(tamper, Violation::Overpaid { edge: EdgeId::new(3) });
}

#[test]
fn a_negative_value_on_a_contracted_set_is_refused_though_the_total_holds() {
    let tamper = |sets: &mut Vec<DualSet<i64>>| {
        sets[5].value -= 2;
        sets[6].value += 2;
    };
    assert_refused(tamper, Violation::NegativeValue { set: 5 });
}

#[test]
fn a_set_with_one_member_is_refused() {
    let tamper = |sets: &mut Vec<DualSet<i64>>| {
        sets[6].parent = Some(7);
        sets.push(DualSet { parent: None, value: 0 });
    };
    assert_refused(tamper, Violation::TooFewMembers { set: 7 });
}

#[test]
fn a_parent_below_its_child_is_refused() {
    assert_refused(|sets| sets[6].parent = Some(5), Violation::InvalidParent { set: 6 });
}

#[test]
fn a_parent_that_is_a_node_is_refused() {
    assert_refused(|sets| sets[1].parent = Some(4), Violation::InvalidParent { set: 1 });
}

#[test]
fn a_parent_out_of_bounds_is_refused() {
    assert_refused(|sets| sets[1].parent = Some(7), Violation::InvalidParent { set: 1 });
}

#[test]
fn the_root_in_a_set_is_refused() {
    assert_refused(|sets| sets[0].parent = Some(6), Violation::RootInSet);
}

#[test]
fn a_value_on_the_root_is_refused() {
    assert_refused(|sets| sets[0].value = 1, Violation::RootValue);
}

#[test]
fn too_few_entries_are_refused() {
    assert_refused(|sets| sets.truncate(4), Violation::TooFewSets { nodes: 5, sets: 4 });
}

#[test]
fn a_value_beyond_the_limit_is_refused() {
    // The heaviest usable arc weighs 10, so the limit is 20.
    assert_refused(|sets| sets[6].value = 21, Violation::ValueBeyondLimit { set: 6 });
    assert_refused(|sets| sets[1].value = -21, Violation::ValueBeyondLimit { set: 1 });
    assert_refused(|sets| sets[1].value = i64::MIN, Violation::ValueBeyondLimit { set: 1 });
}

#[test]
fn an_infinite_value_is_refused() {
    assert_refused(|sets| sets[6].value = INFINITE, Violation::InvalidValue { set: 6 });
}

#[test]
fn a_nan_value_is_refused() {
    let (graph, weights) = nested();
    let floats: Vec<f64> = weights
        .iter()
        .map(|&weight| {
            if weight == INFINITE {
                f64::INFINITY
            } else {
                weight as f64
            }
        })
        .collect();
    let instance = Instance::new(&graph, &floats, NodeId::new(0)).unwrap();
    let mut found = solved(&instance);
    assert_eq!(instance.check_optimal(&found.edges, &found.duals), Ok(()));

    found.duals.sets[6].value = f64::NAN;

    assert_eq!(
        instance.check_optimal(&found.edges, &found.duals),
        Err(Violation::InvalidValue { set: 6 })
    );
}

/// An empty set is entered by nothing, so a positive value on it pays for no arc. Without
/// the rule on members, this would pass with a heavier arborescence.
#[test]
fn a_childless_set_cannot_pad_the_total_of_a_heavier_arborescence() {
    let (graph, weights) = nested();
    let instance = Instance::new(&graph, &weights, NodeId::new(0)).unwrap();
    let mut found = solved(&instance);
    let heavier = edge_ids(&[0, 2, 4, 5]);
    assert_eq!(instance.recompute_cost(&heavier), Ok(14));

    found.duals.sets.push(DualSet { parent: None, value: 1 });

    assert_eq!(
        instance.check_optimal(&heavier, &found.duals),
        Err(Violation::TooFewMembers { set: 7 })
    );
}

/// Asserts that `edges` fail with `expected`, both with the duals and as a claim.
fn assert_not_arborescence(edges: &[u32], expected: Violation) {
    let (graph, weights) = nested();
    let instance = Instance::new(&graph, &weights, NodeId::new(0)).unwrap();
    let found = solved(&instance);
    let edges = edge_ids(edges);

    assert_eq!(instance.check_optimal(&edges, &found.duals), Err(expected));
    let claimed = Solution::new(edges, found.weight).unwrap();
    assert_eq!(instance.check(&claimed), Err(CheckError::Violation(expected)));
}

#[test]
fn a_missing_edge_is_refused() {
    assert_not_arborescence(&[0, 2, 3], Violation::EdgeCount { expected: 4, edges: 3 });
}

#[test]
fn an_extra_edge_is_refused() {
    assert_not_arborescence(&[0, 2, 3, 4, 5], Violation::EdgeCount { expected: 4, edges: 5 });
}

#[test]
fn an_unknown_edge_is_refused() {
    let edge = EdgeId::new(99);
    assert_not_arborescence(&[0, 2, 3, 99], Violation::UnknownEdge { edge });
}

#[test]
fn an_infinite_edge_is_refused() {
    let edge = EdgeId::new(7);
    assert_not_arborescence(&[7, 2, 3, 5], Violation::UnusableEdge { edge });
}

#[test]
fn a_self_loop_is_refused() {
    let edge = EdgeId::new(6);
    assert_not_arborescence(&[6, 2, 3, 5], Violation::UnusableEdge { edge });
}

#[test]
fn an_edge_into_the_root_is_refused() {
    let edge = EdgeId::new(8);
    assert_not_arborescence(&[8, 2, 3, 5], Violation::UnusableEdge { edge });
}

#[test]
fn two_edges_into_a_node_are_refused() {
    let node = NodeId::new(2);
    assert_not_arborescence(&[0, 1, 2, 5], Violation::RepeatedHead { node });
}

#[test]
fn a_cycle_is_refused() {
    let edge = EdgeId::new(3);
    assert_not_arborescence(&[1, 2, 3, 5], Violation::Cycle { edge });
}

#[test]
fn a_wrong_claimed_cost_is_refused() {
    let (graph, weights) = nested();
    let instance = Instance::new(&graph, &weights, NodeId::new(0)).unwrap();
    let found = solved(&instance);

    let claimed = Solution::new(found.edges, 12).unwrap();

    assert_eq!(
        instance.check(&claimed),
        Err(CheckError::WrongCost {
            claimed: 12,
            recomputed: 13
        })
    );
}

/// Node 1 is reached, and nodes 2 and 3 form a cycle that the root cannot enter.
fn split() -> (Digraph, Vec<i64>) {
    digraph(4, &[(0, 1, 1), (2, 3, 1), (3, 2, 1)])
}

#[test]
fn an_unreachable_node_gives_an_infeasible_outcome() {
    let (graph, weights) = split();
    let instance = Instance::new(&graph, &weights, NodeId::new(0)).unwrap();

    let outcome = minimum_arborescence(&instance);

    let unreachable = node_ids(&[2, 3]);
    assert_eq!(
        outcome,
        ArborescenceOutcome::Infeasible {
            unreachable: unreachable.clone()
        }
    );
    assert_eq!(instance.check_unreachable(&unreachable), Ok(()));
}

#[test]
fn a_witness_of_some_unreachable_nodes_is_enough() {
    let (graph, weights) = digraph(3, &[(1, 2, 1)]);
    let instance = Instance::new(&graph, &weights, NodeId::new(0)).unwrap();

    assert_eq!(instance.check_unreachable(&node_ids(&[1])), Ok(()));
}

#[test]
fn wrong_witnesses_are_refused() {
    let (graph, weights) = split();
    let instance = Instance::new(&graph, &weights, NodeId::new(0)).unwrap();
    let check = |nodes: &[u32]| instance.check_unreachable(&node_ids(nodes));

    assert_eq!(check(&[]), Err(Violation::EmptyWitness));
    assert_eq!(check(&[2, 9]), Err(Violation::UnknownNode { node: NodeId::new(9) }));
    assert_eq!(check(&[2, 3, 2]), Err(Violation::RepeatedNode { node: NodeId::new(2) }));
    assert_eq!(check(&[0, 2, 3]), Err(Violation::WitnessHoldsRoot));
    assert_eq!(check(&[1, 2, 3]), Err(Violation::EnteringEdge { edge: EdgeId::new(0) }));
    assert_eq!(check(&[2]), Err(Violation::EnteringEdge { edge: EdgeId::new(2) }));
}

#[test]
fn a_node_entered_only_by_an_infinite_arc_is_unreachable() {
    let (graph, weights) = digraph(3, &[(0, 1, INFINITE), (0, 2, 1)]);
    let instance = Instance::new(&graph, &weights, NodeId::new(0)).unwrap();

    let outcome = minimum_arborescence(&instance);

    assert_eq!(
        outcome,
        ArborescenceOutcome::Infeasible {
            unreachable: node_ids(&[1])
        }
    );
}

#[test]
fn a_node_reached_only_through_an_infinite_arc_is_unreachable() {
    let (graph, weights) = digraph(4, &[(0, 1, INFINITE), (1, 2, 1), (0, 3, 1)]);
    let instance = Instance::new(&graph, &weights, NodeId::new(0)).unwrap();

    let outcome = minimum_arborescence(&instance);

    assert_eq!(
        outcome,
        ArborescenceOutcome::Infeasible {
            unreachable: node_ids(&[1, 2])
        }
    );
}

#[test]
fn an_arc_into_the_root_reaches_nothing_new() {
    let (graph, weights) = digraph(2, &[(1, 0, 1)]);
    let instance = Instance::new(&graph, &weights, NodeId::new(0)).unwrap();

    assert_eq!(
        minimum_arborescence(&instance),
        ArborescenceOutcome::Infeasible {
            unreachable: node_ids(&[1])
        }
    );
}

#[test]
fn a_single_node_has_an_empty_arborescence() {
    let (graph, weights) = digraph(1, &[(0, 0, 5)]);
    let instance = Instance::new(&graph, &weights, NodeId::new(0)).unwrap();

    let found = solved(&instance);

    assert_eq!(found.edges, []);
    assert_eq!(found.weight, 0);
    assert_eq!(found.duals.sets, [DualSet { parent: None, value: 0 }]);
    assert_eq!(instance.check_optimal(&found.edges, &found.duals), Ok(()));
    assert_eq!(brute_force::minimum_arborescence_weight(&instance), Ok(Some(0)));
}

#[test]
fn zero_nodes_have_no_root() {
    let (graph, weights) = digraph(0, &[]);

    let error = Instance::new(&graph, &weights, NodeId::new(0)).unwrap_err();

    assert_eq!(
        error,
        ArborescenceError::UnknownRoot {
            root: NodeId::new(0),
            nodes: 0
        }
    );
}

#[test]
fn entry_refuses_a_root_the_graph_lacks() {
    let (graph, weights) = digraph(2, &[(0, 1, 1)]);

    let error = Instance::new(&graph, &weights, NodeId::new(2)).unwrap_err();

    assert_eq!(
        error,
        ArborescenceError::UnknownRoot {
            root: NodeId::new(2),
            nodes: 2
        }
    );
}

#[test]
fn entry_refuses_a_wrong_number_of_weights() {
    let (graph, _) = digraph(2, &[(0, 1, 1)]);

    let error = Instance::new(&graph, &[1_i64, 2], NodeId::new(0)).unwrap_err();

    assert_eq!(error, ArborescenceError::WeightCount { edges: 1, weights: 2 });
}

#[test]
fn entry_refuses_nan_and_negative_infinity_on_every_edge() {
    let graph = Digraph::from_edges(2, &[0, 1], &[1, 1]).unwrap();
    let edge = EdgeId::new(1);

    for invalid in [f64::NAN, f64::NEG_INFINITY] {
        let error = Instance::new(&graph, &[1.0, invalid], NodeId::new(0)).unwrap_err();
        assert_eq!(error, ArborescenceError::InvalidWeight { edge });
    }
}

/// Three nodes make k = 64, so 2⁵⁷ − 1 is the largest magnitude accepted. These arcs reach
/// the bound on a contracted set's dual, which is 2W.
fn extreme_arcs(sign: i64, magnitude: i64) -> (Digraph, Vec<i64>) {
    let weight = sign * magnitude;
    digraph(3, &[(0, 1, weight), (0, 2, weight), (1, 2, -weight), (2, 1, -weight)])
}

#[test]
fn the_largest_weights_in_range_are_solved_and_checked_with_either_sign() {
    let largest = (1 << 57) - 1;
    for (sign, weight) in [(1, 0), (-1, -2 * largest)] {
        let (graph, weights) = extreme_arcs(sign, largest);
        let instance = Instance::new(&graph, &weights, NodeId::new(0)).unwrap();

        let found = solved(&instance);

        assert_eq!(found.weight, weight);
        assert_eq!(instance.check_optimal(&found.edges, &found.duals), Ok(()));
        assert_eq!(brute_force::minimum_arborescence_weight(&instance), Ok(Some(weight)));
    }
}

#[test]
fn a_contracted_set_can_reach_the_limit_on_duals() {
    let (graph, weights) = extreme_arcs(1, 7);
    let instance = Instance::new(&graph, &weights, NodeId::new(0)).unwrap();

    let found = solved(&instance);

    let values: Vec<i64> = found.duals.sets.iter().map(|set| set.value).collect();
    assert_eq!(values, [0, -7, -7, 14]);
    assert_eq!(instance.check_optimal(&found.edges, &found.duals), Ok(()));
}

#[test]
fn weights_beyond_the_range_are_refused() {
    for sign in [1, -1] {
        let (graph, weights) = extreme_arcs(sign, 1 << 57);
        let error = Instance::new(&graph, &weights, NodeId::new(0)).unwrap_err();
        assert_eq!(error, ArborescenceError::Overflow);
    }
}

#[test]
fn the_lowest_integer_is_refused() {
    let (graph, weights) = digraph(2, &[(0, 1, i64::MIN)]);

    let error = Instance::new(&graph, &weights, NodeId::new(0)).unwrap_err();

    assert_eq!(error, ArborescenceError::Overflow);
}

#[test]
fn a_weight_no_arborescence_can_use_is_outside_the_range() {
    let huge = INFINITE - 1;
    let (graph, weights) = digraph(2, &[(0, 1, 1), (1, 1, huge), (1, 0, huge), (1, 1, i64::MIN)]);
    let instance = Instance::new(&graph, &weights, NodeId::new(0)).unwrap();

    let found = solved(&instance);

    assert_eq!(found.weight, 1);
    assert_eq!(instance.check_optimal(&found.edges, &found.duals), Ok(()));
}

/// Each node's cheapest arc comes from the next node up, so each contraction swallows the
/// last, and the cycles nest k − 1 deep. The root's arc is too heavy to take early.
#[test]
fn cycles_nested_a_million_deep_need_no_recursion() {
    let cycles = DEEP_CYCLES;
    let mut arcs = Vec::with_capacity(2 * cycles as usize);
    for node in 1..cycles {
        arcs.push((node + 1, node, 1));
        arcs.push((node, node + 1, 2));
    }
    arcs.push((0, cycles, 3 * i64::from(cycles)));
    let (graph, weights) = digraph(cycles + 1, &arcs);
    let instance = Instance::new(&graph, &weights, NodeId::new(0)).unwrap();

    let found = solved(&instance);

    assert_eq!(found.weight, 4 * i64::from(cycles) - 1);
    assert_eq!(nesting_depth(&found.duals), cycles as usize - 1);
    assert_eq!(instance.check_optimal(&found.edges, &found.duals), Ok(()));
}

#[test]
fn the_oracle_refuses_too_many_choices_and_answers_none_first() {
    // Two parallel arcs into each of 23 nodes make 2²³ choices.
    let nodes = 24;
    let arcs: Vec<Arc> = (1..nodes).flat_map(|node| [(0, node, 1), (0, node, 2)]).collect();
    let (graph, weights) = digraph(nodes, &arcs);
    let instance = Instance::new(&graph, &weights, NodeId::new(0)).unwrap();

    let error = brute_force::minimum_arborescence_weight(&instance).unwrap_err();

    assert_eq!(
        error,
        BruteForceError::TooManyArborescenceChoices {
            choices: 2 * MAX_ARBORESCENCE_CHOICES
        }
    );

    let (graph, weights) = digraph(nodes + 1, &arcs);
    let instance = Instance::new(&graph, &weights, NodeId::new(0)).unwrap();
    assert_eq!(brute_force::minimum_arborescence_weight(&instance), Ok(None));
}
