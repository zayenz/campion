//! The exhaustive k-medoids solver, which the [parent module](super) describes.

use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::time::Instant;

use campion_core::{Cost, Limits, Outcome, Report, Solution, Statistics};

use crate::kmedoids::{Clustering, Instance, medoid_cost, nearest_labels};

/// The most objects that [`solve_kmedoids`] accepts. Twenty objects have at most
/// 184,756 sets of medoids of one size.
pub const MAX_OBJECTS: usize = 20;

/// Solves the k-medoids instance by examining every set of k medoids, and keeping the
/// first of least cost.
///
/// The sets come in lexicographic order of their increasing object indices, and each
/// labels every object with its nearest medoid, the lowest position on ties.
///
/// Each set examined is a search node in the statistics. Before each, it stops if
/// `limits` are reached, and then reports the best clustering so far as feasible, or an
/// unknown outcome if it has none.
///
/// An instance of more than [`MAX_OBJECTS`] objects is [`TooManyObjects`].
pub fn solve_kmedoids<C: Cost>(
    instance: &Instance<'_, C>,
    limits: Limits,
) -> Result<Report<C, Clustering>, TooManyObjects> {
    let start = Instant::now();
    let dissimilarity = instance.dissimilarity();
    let objects = dissimilarity.object_count();
    if objects > MAX_OBJECTS {
        return Err(TooManyObjects { objects });
    }
    let mut statistics = Statistics::default();
    let mut best: Option<Solution<C, Clustering>> = None;
    let mut medoids: Vec<usize> = (0..instance.clusters()).collect();
    let is_complete = loop {
        statistics.elapsed = start.elapsed();
        if limits.is_reached_by(&statistics) {
            break false;
        }
        statistics.nodes += 1;
        let labels = nearest_labels(dissimilarity, &medoids);
        let cost = medoid_cost(dissimilarity, &medoids, &labels);
        if best.as_ref().is_none_or(|best| cost < best.cost()) {
            let clustering = Clustering {
                medoids: medoids.clone(),
                labels,
            };
            best = Some(Solution::new(clustering, cost).expect("the instance bounds the cost of every clustering"));
        }
        if !advance(&mut medoids, objects) {
            break true;
        }
    };
    statistics.elapsed = start.elapsed();
    let outcome = match (best, is_complete) {
        (Some(solution), true) => Outcome::Optimal { solution, witness: () },
        (Some(solution), false) => Outcome::Feasible { solution, bound: None },
        (None, _) => Outcome::Unknown { bound: None },
    };
    Ok(Report { outcome, statistics })
}

/// Moves `subset`, increasing indices below `objects`, to the next such subset of its
/// size in lexicographic order, and returns whether there was one.
fn advance(subset: &mut [usize], objects: usize) -> bool {
    let size = subset.len();
    // Position i holds at most objects − size + i, so that the positions after it fit.
    let Some(last_movable) = (0..size)
        .rev()
        .find(|&position| subset[position] < objects - size + position)
    else {
        return false;
    };
    subset[last_movable] += 1;
    for position in last_movable + 1..size {
        subset[position] = subset[position - 1] + 1;
    }
    true
}

/// An instance has `objects` objects, more than [`MAX_OBJECTS`], which the k-medoids
/// oracle refuses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TooManyObjects {
    /// The objects of the instance.
    pub objects: usize,
}

impl Display for TooManyObjects {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{} objects are more than the {MAX_OBJECTS} that brute force takes",
            self.objects
        )
    }
}

impl Error for TooManyObjects {}
