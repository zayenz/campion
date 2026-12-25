//! FasterPAM for k-medoids (solver `clustering.fasterpam`).
//!
//! From initial medoids chosen by an [`Initialisation`], it tries each object in turn as
//! a replacement for one medoid and makes the best such swap at once if it lowers the
//! cost (Schubert and Rousseeuw, 2021). It stops when no single swap of a medoid with
//! another object lowers the cost, at its pass cap, or at the time limit, and reports a
//! local optimum as [`Feasible`](campion_core::Outcome::Feasible):
//!
//! ```
//! use campion_clustering::kmedoids::Instance;
//! use campion_clustering::{Dissimilarity, fasterpam};
//! use campion_core::{Limits, SolutionChecker};
//!
//! // Objects at 0, 1, 10 and 12 on a line.
//! #[rustfmt::skip]
//! let entries = [
//!     0_i64, 1, 10, 12,
//!     1, 0, 9, 11,
//!     10, 9, 0, 2,
//!     12, 11, 2, 0,
//! ];
//! let matrix = Dissimilarity::from_square(&entries, 4)?;
//! let instance = Instance::new(&matrix, 2)?;
//! let report = fasterpam::solve(&instance, fasterpam::Options::default(), Limits::default());
//!
//! let clustering = report.outcome.solution().unwrap();
//! assert_eq!(clustering.cost(), 3);
//! assert_eq!(clustering.assignment().labels[0], clustering.assignment().labels[1]);
//! assert_eq!(instance.check(clustering), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # Rules
//!
//! - A pass tries the objects in index order, skipping the medoids. For each, it finds
//!   the medoid whose replacement lowers the cost the most, the lowest position on ties,
//!   and makes that swap if the change is below zero. The new medoid takes the replaced
//!   one's position.
//! - The search stops once every object in a row, since the last swap, has been tried
//!   without a swap: no single swap then lowers the cost, up to rounding in `f64`.
//! - Each object is labelled with its nearest medoid, the lowest position on ties.
//!
//! Each pass takes O(n²) time, and each swap O(n·k) at most to update the nearest and
//! second-nearest medoids.

use std::num::NonZeroU32;
use std::time::Instant;

use campion_core::{Cost, Limits, Outcome, Report, Solution, Statistics};

use crate::dissimilarity::Dissimilarity;
use crate::kmedoids::{
    Clustering, Initialisation, Instance, initial_medoids, least_total_object, medoid_cost, nearest_labels,
};

/// The configuration of [`solve`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    /// How to choose the initial medoids.
    pub initialisation: Initialisation,
    /// The seed of a random initialisation, which BUILD ignores.
    pub seed: u64,
    /// The most passes to run, or `None` to run until no swap lowers the cost.
    pub max_iterations: Option<NonZeroU32>,
}

impl Default for Options {
    /// BUILD with seed 0, and at most 100 passes, which guards against rounding in `f64`
    /// making swaps cycle.
    fn default() -> Self {
        Self {
            initialisation: Initialisation::Build,
            seed: 0,
            max_iterations: NonZeroU32::new(100),
        }
    }
}

/// Runs FasterPAM on `instance` and reports its clustering as feasible.
///
/// One node is one pass over the objects, which a seed repeats exactly. The solve runs
/// at most [`Options::max_iterations`] or `limits.nodes` passes, whichever is fewer, and
/// stops before a pass once `limits.time` is up, so a zero node budget or an expired
/// time limit gives the initial medoids.
///
/// For one cluster, the object of least total dissimilarity is the optimum, which one
/// pass chooses directly.
///
/// The cost is the sum of each object's dissimilarity to its medoid, as the checker
/// computes it, so the two agree exactly.
pub fn solve<C: Cost + Copy>(instance: &Instance<'_, C>, options: Options, limits: Limits) -> Report<C, Clustering> {
    let start = Instant::now();
    let dissimilarity = instance.dissimilarity();
    let initial = initial_medoids(instance, options.initialisation, options.seed);
    let must_stop = |passes: u64| {
        let is_capped = options.max_iterations.is_some_and(|cap| passes >= u64::from(cap.get()));
        let spent = Statistics {
            nodes: passes,
            elapsed: start.elapsed(),
        };
        is_capped || limits.is_reached_by(&spent)
    };
    let (medoids, passes) = if instance.clusters() == 1 {
        single_medoid(dissimilarity, initial, must_stop)
    } else {
        SwapSearch::new(dissimilarity, initial).run(must_stop)
    };
    let labels = nearest_labels(dissimilarity, &medoids);
    let cost = medoid_cost(dissimilarity, &medoids, &labels);
    let solution =
        Solution::new(Clustering { medoids, labels }, cost).expect("the instance bounds the cost of every clustering");
    Report {
        outcome: Outcome::Feasible { solution, bound: None },
        statistics: Statistics {
            nodes: passes,
            elapsed: start.elapsed(),
        },
    }
}

/// Returns the best single medoid in one pass, unless `must_stop` stops it before the
/// pass, with the passes run. Swapping has no second-nearest medoid to work with here.
fn single_medoid<C: Cost + Copy>(
    dissimilarity: &Dissimilarity<C>,
    initial: Vec<usize>,
    must_stop: impl Fn(u64) -> bool,
) -> (Vec<usize>, u64) {
    if must_stop(0) {
        return (initial, 0);
    }
    (vec![least_total_object(dissimilarity)], 1)
}

/// A medoid, by its position among the medoids, and its dissimilarity to an object.
#[derive(Debug, Clone, Copy)]
struct MedoidDistance<C> {
    position: usize,
    distance: C,
}

/// The nearest and second-nearest medoids of an object.
#[derive(Debug, Clone, Copy)]
struct Neighbours<C> {
    nearest: MedoidDistance<C>,
    second: MedoidDistance<C>,
}

/// The best swap for a candidate object: the position of the medoid it replaces, and
/// the change in cost.
struct Swap<C> {
    position: usize,
    change: C,
}

/// The state of the swap search, for two or more medoids.
///
/// Each swap replaces one medoid and then updates, for every object, its nearest and
/// second-nearest medoids, and then every medoid's removal loss: how much the cost
/// would rise if the medoid were removed and its objects moved to their second-nearest
/// medoid.
struct SwapSearch<'a, C> {
    dissimilarity: &'a Dissimilarity<C>,
    medoids: Vec<usize>,
    is_medoid: Vec<bool>,
    neighbours: Vec<Neighbours<C>>,
    removal_losses: Vec<C>,
}

impl<'a, C: Cost + Copy> SwapSearch<'a, C> {
    /// Starts from `medoids`, at least two distinct objects.
    fn new(dissimilarity: &'a Dissimilarity<C>, medoids: Vec<usize>) -> Self {
        let objects = dissimilarity.object_count();
        let mut is_medoid = vec![false; objects];
        medoids.iter().for_each(|&medoid| is_medoid[medoid] = true);
        let neighbours: Vec<Neighbours<C>> = (0..objects)
            .map(|object| {
                let nearest = nearest_medoid(dissimilarity, &medoids, object, None);
                let second = nearest_medoid(dissimilarity, &medoids, object, Some(nearest.position));
                Neighbours { nearest, second }
            })
            .collect();
        let removal_losses = removal_losses(&neighbours, medoids.len());
        Self {
            dissimilarity,
            medoids,
            is_medoid,
            neighbours,
            removal_losses,
        }
    }

    /// Runs passes until no swap lowers the cost or `must_stop`, given the passes run so
    /// far, stops the search before a pass, and returns the medoids and the passes run.
    fn run(mut self, must_stop: impl Fn(u64) -> bool) -> (Vec<usize>, u64) {
        let objects = self.dissimilarity.object_count();
        let mut passes = 0;
        // The objects in a row, up to the current one, that the current medoids admit no
        // improving swap with. A medoid has none, the one just swapped in included.
        let mut settled = 0;
        while !must_stop(passes) {
            passes += 1;
            for candidate in 0..objects {
                settled += 1;
                if !self.is_medoid[candidate] {
                    let swap = self.best_swap(candidate);
                    if swap.change < C::ZERO {
                        self.apply(swap.position, candidate);
                        settled = 1;
                    }
                }
                if settled == objects {
                    return (self.medoids, passes);
                }
            }
        }
        (self.medoids, passes)
    }

    /// Returns the swap of `candidate`, which is not a medoid, with the medoid whose
    /// replacement lowers the cost the most, the lowest position on ties.
    ///
    /// The change for each medoid starts as its removal loss. An object nearer the
    /// candidate than its nearest medoid moves to the candidate whichever medoid goes,
    /// which the shared change collects, and no longer needs its second-nearest medoid if
    /// its nearest goes. An object nearer the candidate than its second-nearest medoid
    /// moves to the candidate rather than to the second if its nearest goes.
    fn best_swap(&self, candidate: usize) -> Swap<C> {
        let mut changes = self.removal_losses.clone();
        let mut shared = C::ZERO;
        for (object, &Neighbours { nearest, second }) in self.neighbours.iter().enumerate() {
            let distance = self.dissimilarity.dissimilarity(object, candidate);
            let change = &mut changes[nearest.position];
            if distance < nearest.distance {
                shared = shared.plus(distance.minus(nearest.distance));
                *change = change.plus(nearest.distance.minus(second.distance));
            } else if distance < second.distance {
                *change = change.plus(distance.minus(second.distance));
            }
        }
        let mut best = 0;
        for (position, &change) in changes.iter().enumerate().skip(1) {
            if change < changes[best] {
                best = position;
            }
        }
        Swap {
            position: best,
            change: changes[best].plus(shared),
        }
    }

    /// Replaces the medoid at `position` by `candidate` and updates the neighbours and
    /// removal losses.
    fn apply(&mut self, position: usize, candidate: usize) {
        self.is_medoid[self.medoids[position]] = false;
        self.is_medoid[candidate] = true;
        self.medoids[position] = candidate;
        for object in 0..self.neighbours.len() {
            self.neighbours[object] = self.updated_neighbours(object, position);
        }
        self.removal_losses = removal_losses(&self.neighbours, self.medoids.len());
    }

    /// Returns the nearest and second-nearest medoids of `object` once the medoid at
    /// `position` has been replaced, from those before.
    fn updated_neighbours(&self, object: usize, position: usize) -> Neighbours<C> {
        let Neighbours { nearest, second } = self.neighbours[object];
        let replaced = MedoidDistance {
            position,
            distance: self.dissimilarity.dissimilarity(object, self.medoids[position]),
        };
        let second_except = |excluded: usize| nearest_medoid(self.dissimilarity, &self.medoids, object, Some(excluded));
        if nearest.position == position {
            // The nearest medoid went, and every medoid but the new one is at least as far
            // as the second.
            return if replaced.distance <= second.distance {
                Neighbours {
                    nearest: replaced,
                    second,
                }
            } else {
                Neighbours {
                    nearest: second,
                    second: second_except(second.position),
                }
            };
        }
        if replaced.distance < nearest.distance {
            Neighbours {
                nearest: replaced,
                second: nearest,
            }
        } else if replaced.distance < second.distance {
            Neighbours {
                nearest,
                second: replaced,
            }
        } else if second.position == position {
            Neighbours {
                nearest,
                second: second_except(nearest.position),
            }
        } else {
            Neighbours { nearest, second }
        }
    }
}

/// Returns the medoid nearest `object`, other than the one at `excluded`, the lowest
/// position on ties. There must be a medoid besides the excluded one.
fn nearest_medoid<C: Cost + Copy>(
    dissimilarity: &Dissimilarity<C>,
    medoids: &[usize],
    object: usize,
    excluded: Option<usize>,
) -> MedoidDistance<C> {
    let mut nearest: Option<MedoidDistance<C>> = None;
    for (position, &medoid) in medoids.iter().enumerate() {
        if Some(position) == excluded {
            continue;
        }
        let distance = dissimilarity.dissimilarity(object, medoid);
        if nearest.is_none_or(|found| distance < found.distance) {
            nearest = Some(MedoidDistance { position, distance });
        }
    }
    nearest.expect("there is a medoid besides the excluded one")
}

/// Returns each medoid's removal loss: the sum, over the objects nearest it, of the
/// rise in distance from their nearest to their second-nearest medoid.
fn removal_losses<C: Cost + Copy>(neighbours: &[Neighbours<C>], medoids: usize) -> Vec<C> {
    let mut losses = vec![C::ZERO; medoids];
    for &Neighbours { nearest, second } in neighbours {
        let loss = &mut losses[nearest.position];
        *loss = loss.plus(second.distance.minus(nearest.distance));
    }
    losses
}
