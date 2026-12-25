//! Brute-force oracles and instance strategies that the propagation and
//! search tests share.

pub(crate) mod heap_cost;

use campion_core::Cost;
use proptest::prelude::*;

use crate::generators::{Uniform, uniform};
use crate::model::{Assignment, Instance, NodeId};
use crate::working::{Observer, WorkingGraph};

/// Instances from [`uniform`] with many ∞ costs, small enough for brute
/// force, with each draw converted by `to_cost`. They have no parallel
/// edges.
pub(crate) fn generated<C: Cost>(to_cost: fn(i64) -> C) -> impl Strategy<Value = Instance<C>> {
    (1..=6_usize, 1..=4_usize, 0..=100_u32, 0..=40_u32, any::<u64>()).prop_map(
        move |(nodes, max_options, edge_percent, forbidden_percent, seed)| {
            let parameters = Uniform {
                nodes,
                max_options,
                edge_percent,
                forbidden_percent,
                max_magnitude: 5,
            };
            uniform(&parameters, seed, to_cost).unwrap()
        },
    )
}

/// An assignment of finite cost, with that cost in the normalised scale.
#[derive(Debug, Clone)]
pub(crate) struct Priced<C> {
    pub(crate) assignment: Assignment,
    pub(crate) cost: C,
}

/// Returns every assignment of `instance` whose cost is finite.
pub(crate) fn finite_assignments<C: Cost>(instance: &Instance<C>) -> Vec<Priced<C>> {
    let mut assignments = vec![Vec::new()];
    for node in 0..instance.node_count() {
        let options = instance.domain_size(NodeId::new(node));
        assignments = assignments
            .into_iter()
            .flat_map(|prefix| {
                (0..options).map(move |option| {
                    let mut assignment = prefix.clone();
                    assignment.push(option);
                    assignment
                })
            })
            .collect();
    }
    assignments
        .into_iter()
        .map(|assignment| Priced {
            cost: instance.total_cost(&assignment).minus(instance.offset()),
            assignment,
        })
        .filter(|priced| !priced.cost.is_infinite())
        .collect()
}

/// Returns whether every option of `assignment` is live in `graph`.
pub(crate) fn is_within_domains<C: Cost, Obs: Observer<C>>(
    graph: &WorkingGraph<'_, C, Obs>,
    assignment: &[usize],
) -> bool {
    assignment
        .iter()
        .enumerate()
        .all(|(node, &option)| graph.domain(NodeId::new(node)).contains(option))
}
