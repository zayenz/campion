//! The incremental workspace of difference constraints and its path queries against
//! Bellman-Ford, its bound on potentials under drift, and its refusals.

use campion_graph::Digraph;
use campion_path_search::bellman_ford::{self, ShortestPathsOutcome};
use campion_path_search::difference_constraints::{
    Addition, ConstraintError, DifferenceConstraint, DifferenceConstraints, EdgeId, Mark, NodeId, Overflow,
    PathViolation,
};
use campion_path_search::single_source::Instance;
use campion_testkit::property_config;
use proptest::prelude::*;
use proptest::sample::Index;

const WEIGHT_LIMIT: u64 = 20;

/// k of the module documentation: 4n rounded up to a power of two.
fn k(nodes: u32) -> u64 {
    (4 * u64::from(nodes)).next_power_of_two()
}

/// −B of the module documentation, the lowest potential the workspace keeps.
fn floor(nodes: u32, weight_limit: u64) -> i64 {
    -((k(nodes) * weight_limit / 2) as i64)
}

fn constraint(from: u32, to: u32, weight: i64) -> DifferenceConstraint {
    DifferenceConstraint {
        from: NodeId::new(from),
        to: NodeId::new(to),
        weight,
    }
}

/// Whether Bellman-Ford finds no negative cycle, from a virtual source with an arc of
/// weight zero to every node.
fn is_feasible(nodes: u32, constraints: &[DifferenceConstraint]) -> bool {
    let source = nodes;
    let mut sources = vec![source; nodes as usize];
    let mut targets: Vec<u32> = (0..nodes).collect();
    let mut weights = vec![0; nodes as usize];
    for constraint in constraints {
        sources.push(constraint.from.index() as u32);
        targets.push(constraint.to.index() as u32);
        weights.push(constraint.weight);
    }
    let graph = Digraph::from_edges(nodes + 1, &sources, &targets).unwrap();
    let instance = Instance::directed(&graph, &weights, NodeId::new(source)).unwrap();
    matches!(
        bellman_ford::shortest_paths(&instance).unwrap(),
        ShortestPathsOutcome::Optimal(_)
    )
}

/// The Bellman-Ford distance from `source` to `target` over `constraints`, which must be
/// feasible, or `None` if `source` cannot reach `target`.
fn shortest_distance(nodes: u32, constraints: &[DifferenceConstraint], source: NodeId, target: NodeId) -> Option<i64> {
    let sources: Vec<u32> = constraints
        .iter()
        .map(|constraint| constraint.from.index() as u32)
        .collect();
    let targets: Vec<u32> = constraints
        .iter()
        .map(|constraint| constraint.to.index() as u32)
        .collect();
    let weights: Vec<i64> = constraints.iter().map(|constraint| constraint.weight).collect();
    let graph = Digraph::from_edges(nodes, &sources, &targets).unwrap();
    let instance = Instance::directed(&graph, &weights, source).unwrap();
    let ShortestPathsOutcome::Optimal(paths) = bellman_ford::shortest_paths(&instance).unwrap() else {
        panic!("{constraints:?} has a negative cycle");
    };
    let distance = paths.distances[target.index()];
    (distance != i64::MAX).then_some(distance)
}

fn assert_potentials_hold(system: &DifferenceConstraints, nodes: u32, weight_limit: u64) {
    let potentials = system.potentials();
    for constraint in system.constraints() {
        assert!(
            potentials[constraint.to.index()] - potentials[constraint.from.index()] <= constraint.weight,
            "{constraint:?} fails under {potentials:?}"
        );
    }
    let floor = floor(nodes, weight_limit);
    for &potential in potentials {
        assert!((floor..=0).contains(&potential), "{potential} is outside [{floor}, 0]");
    }
}

/// The ids of the constraints that satisfy `selects`, newest first.
fn newest_first(constraints: &[DifferenceConstraint], selects: impl Fn(&DifferenceConstraint) -> bool) -> Vec<EdgeId> {
    let ids = (0..constraints.len() as u32).rev().map(EdgeId::new);
    ids.filter(|id| selects(&constraints[id.index()])).collect()
}

/// Asserts that every node lists the constraints from it and to it, newest first.
fn assert_lists_match_constraints(system: &DifferenceConstraints, nodes: u32) {
    let constraints = system.constraints();
    for node in (0..nodes).map(NodeId::new) {
        let outgoing: Vec<EdgeId> = system.outgoing(node).collect();
        let incoming: Vec<EdgeId> = system.incoming(node).collect();
        assert_eq!(
            outgoing,
            newest_first(constraints, |constraint| constraint.from == node)
        );
        assert_eq!(incoming, newest_first(constraints, |constraint| constraint.to == node));
    }
}

/// Asserts that `path` runs over present constraints from the rejected constraint's `to`
/// back to its `from`, and closes with it into a negative cycle.
fn assert_negative_cycle(constraints: &[DifferenceConstraint], rejected: DifferenceConstraint, path: &[u32]) {
    let mut node = rejected.to;
    let mut weight = rejected.weight;
    for &id in path {
        let step = constraints[id as usize];
        assert_eq!(step.from, node, "path {path:?} is not a walk");
        node = step.to;
        weight += step.weight;
    }
    assert_eq!(
        node, rejected.from,
        "path {path:?} does not end at the rejected constraint"
    );
    assert!(weight < 0, "the cycle of {path:?} weighs {weight}");
}

#[derive(Debug, Clone)]
enum Operation {
    Add(DifferenceConstraint),
    Mark,
    Rollback(Index),
    /// A bounded path query at one of the marks or the current state.
    Query {
        source: NodeId,
        target: NodeId,
        bound: i64,
        mark: Index,
    },
}

/// Half the weights are −W, and marks and rollbacks are frequent, so that potentials
/// drift down far enough for the bound to make the workspace recompute them.
fn operation(nodes: u32) -> impl Strategy<Value = Operation> {
    let limit = WEIGHT_LIMIT as i64;
    let weight = prop_oneof![Just(-limit), -limit..=limit];
    prop_oneof![
        4 => (0..nodes, 0..nodes, weight)
            .prop_map(|(from, to, weight)| Operation::Add(constraint(from, to, weight))),
        1 => Just(Operation::Mark),
        2 => any::<Index>().prop_map(Operation::Rollback),
        2 => (0..nodes, 0..nodes, bound(nodes), any::<Index>()).prop_map(|(source, target, bound, mark)| {
            Operation::Query {
                source: NodeId::new(source),
                target: NodeId::new(target),
                bound,
                mark,
            }
        }),
    ]
}

/// Bounds around the possible distances, and the extremes.
fn bound(nodes: u32) -> impl Strategy<Value = i64> {
    let reach = WEIGHT_LIMIT as i64 * i64::from(nodes);
    prop_oneof![8 => -reach..=reach, 1 => Just(i64::MIN), 1 => Just(i64::MAX)]
}

fn case() -> impl Strategy<Value = (u32, Vec<Operation>)> {
    (1u32..=7).prop_flat_map(|nodes| (Just(nodes), prop::collection::vec(operation(nodes), 0..200)))
}

/// Adds `constraint` and checks the outcome against Bellman-Ford and the counters.
fn check_addition(system: &mut DifferenceConstraints, nodes: u32, constraint: DifferenceConstraint) {
    let constraints = system.constraints().to_vec();
    let potentials = system.potentials().to_vec();
    let mark = system.mark();
    let relabels = system.relabels();
    let recomputations = system.recomputations();
    let mut extended = constraints.clone();
    extended.push(constraint);
    let feasible = is_feasible(nodes, &extended);

    let rejected_path = match system.add(constraint).unwrap() {
        Addition::Accepted => None,
        Addition::Rejected { path } => Some(path.iter().map(|id| id.index() as u32).collect::<Vec<_>>()),
    };

    assert!(system.recomputations() >= recomputations);
    match rejected_path {
        None => {
            assert!(feasible, "accepted {constraint:?} after {constraints:?}");
            assert_eq!(system.constraints(), extended);
            if system.recomputations() == recomputations {
                let changed = potentials
                    .iter()
                    .zip(system.potentials())
                    .filter(|(before, after)| before != after)
                    .count();
                assert_eq!(system.relabels() - relabels, changed as u64);
            }
        }
        Some(path) => {
            assert!(!feasible, "rejected {constraint:?} after {constraints:?}");
            assert_negative_cycle(&constraints, constraint, &path);
            assert_eq!(system.constraints(), constraints);
            assert_eq!(system.potentials(), potentials);
            assert_eq!(system.mark(), mark);
        }
    }
}

/// Queries a bounded path at `mark` and checks it against Bellman-Ford over the
/// constraints older than the mark.
fn check_query(
    system: &mut DifferenceConstraints,
    nodes: u32,
    (source, target, bound): (NodeId, NodeId, i64),
    mark: Mark,
) {
    let older = system.constraints()[..mark.constraint_count()].to_vec();
    let distance = shortest_distance(nodes, &older, source, target);
    let within = distance.is_some_and(|distance| distance <= bound);
    let Some(path) = system.bounded_path(source, target, bound, mark) else {
        assert!(
            !within,
            "no path from {source:?} to {target:?} within {bound}, but {distance:?}"
        );
        return;
    };
    assert!(within, "a path {path:?} within {bound}, but {distance:?}");
    let path = path.to_vec();
    assert_eq!(system.check_bounded_path(source, target, bound, mark, &path), Ok(()));
    let weight: i64 = path.iter().map(|id| older[id.index()].weight).sum();
    assert_eq!(Some(weight), distance, "path {path:?} is not a shortest one");
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn additions_rollbacks_and_path_queries_agree_with_bellman_ford((nodes, operations) in case()) {
        let mut system = DifferenceConstraints::new(nodes, WEIGHT_LIMIT).unwrap();
        let mut marks: Vec<(Mark, Vec<DifferenceConstraint>)> = Vec::new();
        for operation in operations {
            match operation {
                Operation::Add(constraint) => check_addition(&mut system, nodes, constraint),
                Operation::Mark => {
                    let mark = system.mark();
                    prop_assert_eq!(mark.constraint_count(), system.constraints().len());
                    marks.push((mark, system.constraints().to_vec()));
                }
                Operation::Rollback(index) if !marks.is_empty() => {
                    let position = index.index(marks.len());
                    marks.truncate(position + 1);
                    let (mark, constraints) = &marks[position];
                    let potentials = system.potentials().to_vec();
                    system.rollback(*mark);
                    prop_assert_eq!(system.constraints(), constraints.as_slice());
                    prop_assert_eq!(system.potentials(), potentials.as_slice());
                }
                Operation::Rollback(_) => {}
                Operation::Query { source, target, bound, mark } => {
                    let position = mark.index(marks.len() + 1);
                    let mark = marks.get(position).map_or(system.mark(), |(mark, _)| *mark);
                    check_query(&mut system, nodes, (source, target, bound), mark);
                }
            }
            assert_potentials_hold(&system, nodes, WEIGHT_LIMIT);
            assert_lists_match_constraints(&system, nodes);
        }
    }
}

/// Adds x₁ − x₀ ≤ −W and x₀ − x₁ ≤ −W in turn, rolling back after each, at the largest
/// weight limit, so that potentials drift down by W per addition until the bound stops
/// them.
#[test]
fn opposing_additions_and_rollbacks_stay_within_the_bound() {
    for nodes in [2, 5] {
        let weight_limit = i64::MAX as u64 / k(nodes);
        let weight = -(weight_limit as i64);
        let mut system = DifferenceConstraints::new(nodes, weight_limit).unwrap();
        for _ in 0..2000 {
            for (from, to) in [(0, 1), (1, 0)] {
                let mark = system.mark();
                assert_eq!(system.add(constraint(from, to, weight)).unwrap(), Addition::Accepted);
                assert_potentials_hold(&system, nodes, weight_limit);
                system.rollback(mark);
                assert_potentials_hold(&system, nodes, weight_limit);
            }
        }
        assert!(system.recomputations() > 0);
    }
}

/// Drives the potentials down to the floor, so that the repair of a constraint that
/// closes a negative cycle runs into the bound first and the recomputation rejects it.
#[test]
fn a_recomputation_rejects_a_constraint_that_closes_a_negative_cycle() {
    let mut system = DifferenceConstraints::new(2, 10).unwrap();
    for (from, to) in [(0, 1), (1, 0), (0, 1), (1, 0)] {
        let mark = system.mark();
        assert_eq!(system.add(constraint(from, to, -10)).unwrap(), Addition::Accepted);
        system.rollback(mark);
    }
    assert_eq!(system.add(constraint(0, 1, 0)).unwrap(), Addition::Accepted);
    assert_eq!(system.potentials(), [floor(2, 10); 2]);
    assert_eq!(system.recomputations(), 0);

    let closing = constraint(1, 0, -1);
    let path = match system.add(closing).unwrap() {
        Addition::Rejected { path } => path.iter().map(|id| id.index() as u32).collect::<Vec<_>>(),
        Addition::Accepted => panic!("x₁ ≤ x₀ and x₀ ≤ x₁ − 1 conflict"),
    };

    assert_eq!(path, [0]);
    assert_eq!(system.recomputations(), 1);
    assert_eq!(system.potentials(), [floor(2, 10); 2]);
    assert_eq!(system.constraints(), [constraint(0, 1, 0)]);
}

#[test]
#[should_panic(expected = "has been rolled back")]
fn bounded_path_panics_at_a_rolled_back_mark() {
    let mut system = DifferenceConstraints::new(2, 10).unwrap();
    let start = system.mark();
    system.add(constraint(0, 1, -1)).unwrap();
    let later = system.mark();
    system.rollback(start);
    system.bounded_path(NodeId::new(0), NodeId::new(1), 0, later);
}

fn ids(indices: &[u32]) -> Vec<EdgeId> {
    indices.iter().map(|&index| EdgeId::new(index)).collect()
}

/// Tampers with the path 0 → 1 → 2 of weight −3 over the constraints before a mark.
#[test]
fn check_bounded_path_reports_each_violation_of_a_tampered_path() {
    let mut system = DifferenceConstraints::new(3, 10).unwrap();
    for (from, to, weight) in [(0, 1, -1), (1, 2, -2), (2, 0, 5)] {
        system.add(constraint(from, to, weight)).unwrap();
    }
    let mark = system.mark();
    system.add(constraint(0, 2, -4)).unwrap();
    let (a, b, c) = (NodeId::new(0), NodeId::new(1), NodeId::new(2));
    let check =
        |source, target, bound, path: &[u32]| system.check_bounded_path(source, target, bound, mark, &ids(path));

    assert_eq!(check(a, c, -3, &[0, 1]), Ok(()));
    assert_eq!(check(a, c, 10, &[0, 1, 2, 0, 1]), Ok(()));
    assert_eq!(check(a, a, 0, &[]), Ok(()));
    assert_eq!(
        check(a, c, -4, &[3]),
        Err(PathViolation::AfterMark {
            id: EdgeId::new(3),
            constraints: 3
        })
    );
    assert_eq!(
        check(a, c, -3, &[0, 7]),
        Err(PathViolation::AfterMark {
            id: EdgeId::new(7),
            constraints: 3
        })
    );
    assert_eq!(
        check(a, c, -3, &[1, 0]),
        Err(PathViolation::WrongStart { id: EdgeId::new(1) })
    );
    assert_eq!(
        check(a, c, -3, &[0, 0]),
        Err(PathViolation::BrokenWalk { id: EdgeId::new(0) })
    );
    assert_eq!(check(a, c, -3, &[0]), Err(PathViolation::WrongEnd { end: b }));
    assert_eq!(check(a, c, 0, &[]), Err(PathViolation::WrongEnd { end: a }));
    assert_eq!(
        check(a, c, -4, &[0, 1]),
        Err(PathViolation::AboveBound { weight: -3, bound: -4 })
    );
    assert_eq!(
        check(a, a, -1, &[]),
        Err(PathViolation::AboveBound { weight: 0, bound: -1 })
    );
}

/// Five turns of a self-loop at the largest weight limit weigh more than `i64::MAX`.
#[test]
fn check_bounded_path_sums_a_weight_that_would_overflow_i64() {
    let weight_limit = i64::MAX as u64 / k(1);
    let mut system = DifferenceConstraints::new(1, weight_limit).unwrap();
    let weight = weight_limit as i64;
    system.add(constraint(0, 0, weight)).unwrap();
    let mark = system.mark();
    let node = NodeId::new(0);

    let total = 5 * i128::from(weight);
    assert!(total > i128::from(i64::MAX));
    assert_eq!(
        system.check_bounded_path(node, node, i64::MAX, mark, &ids(&[0; 5])),
        Err(PathViolation::AboveBound {
            weight: total,
            bound: i64::MAX
        })
    );
    assert_eq!(
        system.check_bounded_path(node, node, i64::MAX, mark, &ids(&[0; 3])),
        Ok(())
    );
}

#[test]
#[should_panic(expected = "has been rolled back")]
fn check_bounded_path_panics_at_a_rolled_back_mark() {
    let mut system = DifferenceConstraints::new(2, 10).unwrap();
    let start = system.mark();
    system.add(constraint(0, 1, -1)).unwrap();
    let later = system.mark();
    system.rollback(start);
    let _ = system.check_bounded_path(NodeId::new(0), NodeId::new(1), 0, later, &[]);
}

#[test]
fn new_refuses_a_weight_limit_that_could_overflow() {
    let largest = i64::MAX as u64 / 8;
    assert_eq!(largest, (1 << 60) - 1);
    assert!(DifferenceConstraints::new(2, largest).is_ok());
    assert_eq!(DifferenceConstraints::new(2, largest + 1).unwrap_err(), Overflow);
    assert!(DifferenceConstraints::new(0, i64::MAX as u64 / 4).is_ok());
    assert_eq!(
        DifferenceConstraints::new(0, i64::MAX as u64 / 4 + 1).unwrap_err(),
        Overflow
    );
}

#[test]
fn add_refuses_a_weight_beyond_the_limit_or_an_unknown_node() {
    let mut system = DifferenceConstraints::new(3, 10).unwrap();
    system.add(constraint(0, 1, -10)).unwrap();
    let potentials = system.potentials().to_vec();
    let mark = system.mark();

    let refusals = [
        (
            constraint(1, 2, 11),
            ConstraintError::Overflow { weight: 11, limit: 10 },
        ),
        (
            constraint(1, 2, i64::MIN),
            ConstraintError::Overflow {
                weight: i64::MIN,
                limit: 10,
            },
        ),
        (
            constraint(3, 0, 0),
            ConstraintError::UnknownNode {
                node: NodeId::new(3),
                nodes: 3,
            },
        ),
        (
            constraint(0, 7, 0),
            ConstraintError::UnknownNode {
                node: NodeId::new(7),
                nodes: 3,
            },
        ),
    ];
    for (refused, error) in refusals {
        assert_eq!(system.add(refused).unwrap_err(), error);
        assert_eq!(system.constraints(), [constraint(0, 1, -10)]);
        assert_eq!(system.potentials(), potentials);
        assert_eq!(system.mark(), mark);
    }
    assert_eq!(system.add(constraint(1, 2, -10)).unwrap(), Addition::Accepted);
}
