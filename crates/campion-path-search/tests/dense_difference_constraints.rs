//! Dense closure and historical walks against independent small-graph oracles.
use campion_path_search::difference_constraints::{
    ConstraintError, DenseAddition, DenseDifferenceConstraints, DenseError, DifferenceConstraint, DistanceChange,
    EdgeId, NodeId,
};
use campion_testkit::property_config;
use proptest::prelude::*;

fn edge(from: usize, to: usize, weight: i64) -> DifferenceConstraint {
    DifferenceConstraint {
        from: NodeId::new(from as u32),
        to: NodeId::new(to as u32),
        weight,
    }
}

fn closure(nodes: usize, edges: &[DifferenceConstraint]) -> Vec<i64> {
    let mut d = vec![i64::MAX; nodes * nodes];
    for i in 0..nodes {
        d[i * nodes + i] = 0;
    }
    for e in edges {
        let cell = &mut d[e.from.index() * nodes + e.to.index()];
        *cell = (*cell).min(e.weight);
    }
    for k in 0..nodes {
        for i in 0..nodes {
            for j in 0..nodes {
                if d[i * nodes + k] != i64::MAX && d[k * nodes + j] != i64::MAX {
                    d[i * nodes + j] = d[i * nodes + j].min(d[i * nodes + k] + d[k * nodes + j]);
                }
            }
        }
    }
    d
}

fn bellman_ford(nodes: usize, edges: &[DifferenceConstraint], source: NodeId, target: NodeId) -> Option<i128> {
    let mut d = vec![None; nodes];
    d[source.index()] = Some(0i128);
    for _ in 1..nodes {
        for e in edges {
            if let Some(prefix) = d[e.from.index()] {
                let next = prefix + i128::from(e.weight);
                if d[e.to.index()].is_none_or(|old| next < old) {
                    d[e.to.index()] = Some(next);
                }
            }
        }
    }
    d[target.index()]
}

fn walk(edges: &[DifferenceConstraint], path: &[EdgeId], source: NodeId, target: NodeId) -> i128 {
    let mut node = source;
    let mut sum = 0i128;
    for id in path {
        let e = edges[id.index()];
        assert_eq!(e.from, node);
        node = e.to;
        sum += i128::from(e.weight);
    }
    assert_eq!(node, target);
    sum
}

fn assert_distances(system: &DenseDifferenceConstraints, nodes: usize, expected: &[i64]) {
    for i in 0..nodes {
        for j in 0..nodes {
            let value = expected[i * nodes + j];
            assert_eq!(
                system.distance(NodeId::new(i as u32), NodeId::new(j as u32)),
                (value != i64::MAX).then_some(value)
            );
        }
    }
}

proptest! {
    #![proptest_config(property_config())]
    #[test]
    fn closure_changes_conflicts_and_historical_walks_agree_with_oracles(
        nodes in 0usize..8,
        operations in prop::collection::vec((0u8..8, any::<u8>(), any::<u8>(), -20i64..=20), 0..160),
    ) {
        let mut system = DenseDifferenceConstraints::new(nodes as u32, 20).unwrap();
        let mut marks = vec![system.mark()];
        for (op, a, b, weight) in operations {
            let before = closure(nodes, system.constraints());
            match op {
                0..=3 if nodes > 0 => {
                    let e = edge(a as usize % nodes, b as usize % nodes, weight);
                    let old = system.constraints().to_vec();
                    let mark = system.mark();
                    let mut extended = old.clone();
                    extended.push(e);
                    let after = closure(nodes, &extended);
                    let feasible = (0..nodes).all(|i| after[i * nodes + i] == 0);
                    match system.add(e).unwrap() {
                        DenseAddition::Accepted { changes } => {
                            assert!(feasible);
                            let expected: Vec<_> = (0..nodes * nodes)
                                .filter(|&i| after[i] < before[i])
                                .map(|i| DistanceChange {
                                    from: NodeId::new((i / nodes) as u32),
                                    to: NodeId::new((i % nodes) as u32),
                                    distance: after[i],
                                })
                                .collect();
                            assert_eq!(changes, expected);
                            assert_eq!(system.constraints(), extended);
                        }
                        DenseAddition::Rejected { path } => {
                            assert!(!feasible);
                            assert!(walk(&old, path, e.to, e.from) + i128::from(e.weight) < 0);
                            assert_eq!(system.constraints(), old);
                            assert_eq!(system.mark(), mark);
                            assert_distances(&system, nodes, &before);
                        }
                    }
                }
                4 => marks.push(system.mark()),
                5 => {
                    let position = a as usize % marks.len();
                    let expected = system.constraints()[..marks[position].constraint_count()].to_vec();
                    system.rollback(marks[position]);
                    assert_eq!(system.constraints(), expected);
                    marks.truncate(position + 1);
                }
                _ if nodes > 0 => {
                    let mark = marks[a as usize % marks.len()];
                    let source = NodeId::new(a as u32 % nodes as u32);
                    let target = NodeId::new(b as u32 % nodes as u32);
                    let older = system.constraints()[..mark.constraint_count()].to_vec();
                    let bound = match b % 10 { 0 => i64::MIN, 1 => i64::MAX, _ => weight };
                    let expected = bellman_ford(nodes, &older, source, target);
                    let result = system.bounded_path(source, target, bound, mark);
                    assert_eq!(result.is_some(), expected.is_some_and(|d| d <= i128::from(bound)));
                    if let Some(path) = result { assert_eq!(Some(walk(&older, path, source, target)), expected); }
                }
                _ => {}
            }
            assert_distances(&system, nodes, &closure(nodes, system.constraints()));
        }
    }
}

#[test]
fn older_explanations_survive_shorter_paths_and_rollback() {
    let mut system = DenseDifferenceConstraints::new(3, 10).unwrap();
    system.add(edge(0, 1, 4)).unwrap();
    system.add(edge(1, 2, 4)).unwrap();
    let older = system.mark();
    system.add(edge(0, 2, 1)).unwrap();
    assert_eq!(
        system.bounded_path(NodeId::new(0), NodeId::new(2), 8, older),
        Some([EdgeId::new(0), EdgeId::new(1)].as_slice())
    );
    assert!(system.bounded_path(NodeId::new(0), NodeId::new(2), 7, older).is_none());
    let later = system.mark();
    system.rollback(older);
    assert_eq!(system.distance(NodeId::new(0), NodeId::new(2)), Some(8));
    assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| system.rollback(later))).is_err());
    assert!(
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            system.bounded_path(NodeId::new(0), NodeId::new(2), 10, later);
        }))
        .is_err()
    );
}

#[test]
fn range_extreme_bounds_and_invalid_inputs_preserve_contracts() {
    assert_eq!(
        DenseDifferenceConstraints::new(513, 0).unwrap_err(),
        DenseError::TooManyNodes { nodes: 513 }
    );
    for nodes in [0, 2, 5, 512] {
        let k = (4 * u64::from(nodes.max(1))).next_power_of_two();
        let limit = i64::MAX as u64 / k;
        assert_eq!(
            DenseDifferenceConstraints::new(nodes, limit + 1).unwrap_err(),
            DenseError::Overflow
        );
        let mut system = DenseDifferenceConstraints::new(nodes, limit).unwrap();
        let start = system.mark();
        assert!(matches!(
            system.add(edge(nodes as usize, 0, 0)),
            Err(ConstraintError::UnknownNode { .. })
        ));
        if nodes == 0 {
            continue;
        }
        let weight = -(limit as i64);
        system.add(edge(0, 1, weight)).unwrap();
        if nodes > 2 {
            system.add(edge(1, 2, weight)).unwrap();
        }
        let before = system.constraints().to_vec();
        let now = system.mark();
        assert!(matches!(
            system.add(edge(0, 1, i64::MIN)),
            Err(ConstraintError::Overflow { .. })
        ));
        assert_eq!(system.constraints(), before);
        assert_eq!(system.mark(), now);
        assert!(
            system
                .bounded_path(NodeId::new(0), NodeId::new(1), i64::MAX, now)
                .is_some()
        );
        assert!(
            system
                .bounded_path(NodeId::new(0), NodeId::new(1), i64::MIN, now)
                .is_none()
        );
        assert!(std::panic::catch_unwind(|| system.distance(NodeId::new(nodes), NodeId::new(0))).is_err());
        assert!(
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                system.bounded_path(NodeId::new(0), NodeId::new(nodes), 0, now);
            }))
            .is_err()
        );
        system.rollback(start);
        assert_eq!(system.distance(NodeId::new(0), NodeId::new(1)), None);
    }
}
