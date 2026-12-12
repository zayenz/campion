//! Shows that warm difference-constraint workspaces allocate nothing. This binary
//! installs the counting allocator, so it holds only what needs it.

use campion_graph::generators::fill_weights;
use campion_path_search::difference_constraints::{
    Addition, DenseAddition, DenseDifferenceConstraints, DifferenceConstraint, DifferenceConstraints, NodeId,
};
use campion_testkit::{CountingAllocator, allocations_in};

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

const NODES: u32 = 50;
const WEIGHT_LIMIT: u64 = 100;

/// Seeded constraints between random nodes, mostly negative so that some close
/// negative cycles.
fn constraints(count: usize, seed: u64) -> Vec<DifferenceConstraint> {
    let mut ends = vec![0; 2 * count];
    fill_weights(&mut ends, 0..=i64::from(NODES) - 1, seed).unwrap();
    let mut weights = vec![0; count];
    fill_weights(&mut weights, -(WEIGHT_LIMIT as i64)..=WEIGHT_LIMIT as i64 / 4, seed + 1).unwrap();
    let node = |end: i64| NodeId::new(end as u32);
    (0..count)
        .map(|index| DifferenceConstraint {
            from: node(ends[2 * index]),
            to: node(ends[2 * index + 1]),
            weight: weights[index],
        })
        .collect()
}

/// Adds every constraint, queries a bounded path from each new constraint's head to its
/// tail among the constraints before the middle one, walks every node's outgoing and
/// incoming lists, then rolls them all back. Returns how many constraints were rejected
/// and how many queries found a path.
fn round(system: &mut DifferenceConstraints, constraints: &[DifferenceConstraint]) -> (usize, usize) {
    let mark = system.mark();
    let mut rejected = 0;
    let mut middle = mark;
    for (index, &constraint) in constraints.iter().enumerate() {
        if index == constraints.len() / 2 {
            middle = system.mark();
        }
        if let Addition::Rejected { .. } = system.add(constraint).unwrap() {
            rejected += 1;
        }
    }
    let found = constraints
        .iter()
        .filter(|constraint| {
            let bound = WEIGHT_LIMIT as i64 * 2;
            system
                .bounded_path(constraint.to, constraint.from, bound, middle)
                .is_some()
        })
        .count();
    let listed: usize = (0..NODES)
        .map(NodeId::new)
        .map(|node| system.outgoing(node).count() + system.incoming(node).count())
        .sum();
    assert_eq!(listed, 2 * system.constraints().len());
    system.rollback(mark);
    (rejected, found)
}

/// The same constraints with every one reversed.
fn reversed(constraints: &[DifferenceConstraint]) -> Vec<DifferenceConstraint> {
    let reverse = |constraint: &DifferenceConstraint| DifferenceConstraint {
        from: constraint.to,
        to: constraint.from,
        weight: constraint.weight,
    };
    constraints.iter().map(reverse).collect()
}

/// The rollbacks keep the lowered potentials, so rounds of opposing constraints drift
/// down until the bound makes the workspace recompute them, inside the measured rounds
/// too.
#[test]
fn a_warm_workspace_adds_rejects_recomputes_queries_and_rolls_back_without_allocating() {
    let forward = constraints(300, 7);
    let backward = reversed(&forward);
    let mut system = DifferenceConstraints::new(NODES, WEIGHT_LIMIT).unwrap();
    let (mut rejected, mut found) = (0, 0);
    for _ in 0..20 {
        for constraints in [&forward, &backward] {
            let (round_rejected, round_found) = round(&mut system, constraints);
            rejected += round_rejected;
            found += round_found;
        }
    }
    let warm_recomputations = system.recomputations();
    assert!(rejected > 0, "no constraint was rejected");
    assert!(found > 0, "no query found a path");
    assert!(warm_recomputations > 0, "no recomputation happened");

    let allocations = allocations_in(|| {
        for _ in 0..20 {
            round(&mut system, &forward[..200]);
            round(&mut system, &backward);
        }
    });

    assert_eq!(allocations, 0);
    assert!(system.recomputations() > warm_recomputations);
}

fn dense_round(system: &mut DenseDifferenceConstraints, edges: &[DifferenceConstraint]) -> (usize, usize) {
    let start = system.mark();
    let mut middle = start;
    let mut rejected = 0;
    for (i, &edge) in edges.iter().enumerate() {
        if i == edges.len() / 2 {
            middle = system.mark();
        }
        match system.add(edge).unwrap() {
            DenseAddition::Rejected { path } => {
                std::hint::black_box(path);
                rejected += 1;
            }
            DenseAddition::Accepted { changes } => {
                std::hint::black_box(changes);
            }
        }
    }
    let found = edges
        .iter()
        .filter(|e| system.bounded_path(e.to, e.from, 200, middle).is_some())
        .count();
    system.rollback(start);
    (rejected, found)
}

#[test]
fn warm_dense_additions_conflicts_historical_queries_and_rollbacks_allocate_nothing() {
    let forward = constraints(300, 7);
    let backward = reversed(&forward);
    let mut system = DenseDifferenceConstraints::new(NODES, WEIGHT_LIMIT).unwrap();
    let mut rejected = 0;
    let mut found = 0;
    // Replay the complete traces to warm their trail and output peaks, not just
    // their constraint count.
    for edges in [&forward, &backward] {
        let (r, f) = dense_round(&mut system, edges);
        rejected += r;
        found += f;
    }
    assert!(rejected > 0 && found > 0);
    assert_eq!(
        allocations_in(|| {
            for _ in 0..20 {
                for edges in [&forward, &backward] {
                    dense_round(&mut system, edges);
                }
            }
        }),
        0
    );
}
