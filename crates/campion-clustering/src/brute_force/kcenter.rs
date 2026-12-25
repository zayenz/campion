//! The exhaustive k-center solver, which the [parent module](super) describes.

use std::time::Instant;

use campion_core::{Cost, Limits, Outcome, Report, Solution, Statistics};

use super::{MAX_OBJECTS, TooManyObjects, advance};
use crate::kcenter::{Clustering, Instance, radius};
use crate::kmedoids::nearest_labels;

/// Solves the k-center instance by examining every set of k centres, and keeping the
/// first of least radius.
///
/// The sets come in lexicographic order of their increasing object indices, and each
/// labels every object with its nearest centre, the lowest position on ties.
///
/// Each set examined is a search node in the statistics. Before each, it stops if
/// `limits` are reached, and then reports the best clustering so far as feasible, or an
/// unknown outcome if it has none.
///
/// An instance of more than [`MAX_OBJECTS`] objects is [`TooManyObjects`].
pub fn solve_kcenter<C: Cost + Copy>(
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
    let mut centres: Vec<usize> = (0..instance.clusters()).collect();
    let is_complete = loop {
        statistics.elapsed = start.elapsed();
        if limits.is_reached_by(&statistics) {
            break false;
        }
        statistics.nodes += 1;
        let labels = nearest_labels(dissimilarity, &centres);
        let radius = radius(dissimilarity, &centres, &labels);
        if best.as_ref().is_none_or(|best| radius < best.cost()) {
            let clustering = Clustering {
                centres: centres.clone(),
                labels,
            };
            best = Some(Solution::new(clustering, radius).expect("a radius is a matrix entry, which is finite"));
        }
        if !advance(&mut centres, objects) {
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
