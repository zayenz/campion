//! The oracle of feasible circulations.

use std::iter::zip;

use super::BruteForceError;
use crate::circulation::Instance;

/// The most integer flows that [`has_feasible_flow`] agrees to try.
pub const MAX_CIRCULATION_FLOWS: u64 = 1 << 20;

/// Returns whether some integer flow of `instance` meets every bound and every supply, by
/// trying every flow per edge from its lower bound up to its upper bound, capped as below,
/// and checking it with [`Instance::check_flow`].
///
/// If a flow exists, one exists in which each edge carries at most its lower bound plus
/// the total positive excess that the bounds leave, because a maximum flow of the reduction
/// that [`circulation`](crate::circulation) describes has no cycles. That excess is at most
/// the magnitudes of the supplies plus the lower bounds, so the search caps each edge
/// there, which also makes infinite upper bounds finite.
///
/// ```
/// use campion_graph::circulation::Instance;
/// use campion_graph::{Digraph, brute_force};
///
/// let graph = Digraph::from_edges(2, &[0], &[1])?;
/// let fits = Instance::new(graph.clone(), vec![2, -2], vec![1], vec![3])?;
/// assert!(brute_force::has_feasible_flow(&fits)?);
/// let too_small = Instance::new(graph, vec![2, -2], vec![0], vec![1])?;
/// assert!(!brute_force::has_feasible_flow(&too_small)?);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// Returns [`BruteForceError::TooManyFlows`] without searching if there are more than
/// [`MAX_CIRCULATION_FLOWS`] flows to try.
pub fn has_feasible_flow(instance: &Instance) -> Result<bool, BruteForceError> {
    let lower_bounds = instance.lower_bounds();
    let largest_extra: i64 =
        instance.supplies().iter().map(|supply| supply.abs()).sum::<i64>() + lower_bounds.iter().sum::<i64>();
    let highest: Vec<i64> = zip(lower_bounds, instance.upper_bounds())
        .map(|(&lower, &upper)| upper.min(lower + largest_extra))
        .collect();
    let flow_count = zip(lower_bounds, &highest).try_fold(1_u64, |count, (&lower, &high)| {
        count.checked_mul((high - lower + 1) as u64)
    });
    match flow_count {
        Some(count) if count <= MAX_CIRCULATION_FLOWS => {}
        _ => {
            let flows = flow_count.unwrap_or(u64::MAX);
            return Err(BruteForceError::TooManyFlows { flows });
        }
    }

    // An odometer over the flows, the first edge turning fastest.
    let mut flows = lower_bounds.to_vec();
    loop {
        if instance.check_flow(&flows).is_ok() {
            return Ok(true);
        }
        let Some(edge) = (0..flows.len()).find(|&edge| flows[edge] < highest[edge]) else {
            return Ok(false);
        };
        flows[edge] += 1;
        flows[..edge].copy_from_slice(&lower_bounds[..edge]);
    }
}
