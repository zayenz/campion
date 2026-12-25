use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_core::{Cost, Direction, SolutionChecker};

use super::{Dendrogram, Height, Instance, Merge, Method, height_sum};

/// The relative difference within which a claimed average or Ward height matches the one
/// recomputed from the definition, scaled by the magnitude of the terms the
/// recomputation sums. It is far above the rounding of the Lance-Williams updates and far
/// below any difference between linkages worth reporting.
const RELATIVE_TOLERANCE: f64 = 1e-9;

/// Confirms that a dendrogram merges a closest pair of current clusters at every step, as
/// the [definitions](super) require, and returns the sum of its heights.
///
/// It replays the merges in order and recomputes each linkage from the matrix alone,
/// never from the Lance-Williams updates: from the least, the largest or the sum of the
/// dissimilarities between two clusters' objects, and for Ward also the sums within each
/// cluster. Each merge must join two current clusters, form a cluster of the right size,
/// have the linkage of its pair as its height, and no other pair of current clusters may
/// have a smaller linkage. Either child order and any choice among tied pairs passes.
///
/// Single and complete heights are entries of the matrix, so they must match exactly.
/// Average and Ward heights must match within a relative tolerance of 1e-9, as must a
/// closer pair's linkage to count as smaller. The checker takes O(n³) time and O(n²)
/// space.
impl<C: Height> SolutionChecker for Instance<'_, C> {
    type Cost = C;
    type Assignment = Dendrogram<C>;
    type Violation = Violation<C>;

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn recompute_cost(&self, dendrogram: &Dendrogram<C>) -> Result<C, Violation<C>> {
        let objects = self.dissimilarity().object_count();
        if dendrogram.merges.len() != objects - 1 {
            return Err(Violation::WrongMergeCount {
                expected: objects - 1,
                actual: dendrogram.merges.len(),
            });
        }
        let mut replay = Replay::new(self);
        for (step, merge) in dendrogram.merges.iter().enumerate() {
            replay.apply(step, merge)?;
        }
        Ok(height_sum(dendrogram))
    }
}

/// The current clusters while the checker replays a dendrogram, with aggregates of the
/// dissimilarities between and within them that determine their linkages.
///
/// Each current cluster lives in a slot, which a merge passes to the cluster it forms.
struct Replay<C> {
    method: Method,
    objects: usize,
    /// The slot of each cluster id, while that cluster is current.
    slots: Vec<Option<usize>>,
    /// The id of the cluster in each slot.
    ids: Vec<usize>,
    /// The number of objects in each slot's cluster, zero once the slot is merged away.
    sizes: Vec<usize>,
    /// For Ward, the sum of the dissimilarities between the pairs of objects within each
    /// slot's cluster.
    within: Vec<C>,
    /// For each pair of slots, row by row, the least dissimilarity between their
    /// clusters' objects for single linkage, the largest for complete, and the sum for
    /// average and Ward.
    between: Vec<C>,
}

impl<C: Height> Replay<C> {
    /// Starts with every object a cluster of its own.
    fn new(instance: &Instance<'_, C>) -> Self {
        let matrix = instance.dissimilarity();
        let objects = matrix.object_count();
        let between = (0..objects * objects)
            .map(|index| matrix.dissimilarity(index / objects, index % objects))
            .collect();
        let mut slots = vec![None; 2 * objects - 1];
        for (object, slot) in slots.iter_mut().take(objects).enumerate() {
            *slot = Some(object);
        }
        Self {
            method: instance.method(),
            objects,
            slots,
            ids: (0..objects).collect(),
            sizes: vec![1; objects],
            within: vec![C::ZERO; objects],
            between,
        }
    }

    /// Applies `merge`, the merge at `step`, once it confirms that the merge is valid.
    fn apply(&mut self, step: usize, merge: &Merge<C>) -> Result<(), Violation<C>> {
        let first = self.current_slot(step, merge.first)?;
        let second = self.current_slot(step, merge.second)?;
        if first == second {
            return Err(Violation::ReusedChild {
                step,
                child: merge.second,
            });
        }
        let expected = self.sizes[first] + self.sizes[second];
        if merge.size != expected {
            return Err(Violation::WrongSize {
                step,
                expected,
                actual: merge.size,
            });
        }
        let linkage = self.linkage(first, second);
        if !linkage.admits(merge.height) {
            return Err(Violation::WrongHeight {
                step,
                claimed: merge.height,
                recomputed: linkage.value,
            });
        }
        if let Some((closer_first, closer_second)) = self.closer_pair(&linkage) {
            return Err(Violation::NotClosest {
                step,
                first: self.ids[closer_first],
                second: self.ids[closer_second],
            });
        }
        self.join(first, second, self.objects + step);
        Ok(())
    }

    /// Returns the slot of `child`, a child of the merge at `step`, which must be a
    /// current cluster.
    fn current_slot(&self, step: usize, child: usize) -> Result<usize, Violation<C>> {
        if child >= self.objects + step {
            return Err(Violation::InvalidChild { step, child });
        }
        self.slots[child].ok_or(Violation::ReusedChild { step, child })
    }

    /// Returns the slots of a pair of current clusters whose linkage is surely smaller
    /// than `linkage`, if there is one.
    fn closer_pair(&self, linkage: &Linkage<C>) -> Option<(usize, usize)> {
        let current: Vec<usize> = (0..self.objects).filter(|&slot| self.sizes[slot] > 0).collect();
        current.iter().enumerate().find_map(|(position, &first)| {
            current[position + 1..]
                .iter()
                .find(|&&second| self.linkage(first, second).high < linkage.low)
                .map(|&second| (first, second))
        })
    }

    /// Returns the linkage between the clusters in slots `first` and `second`, computed
    /// from the aggregates.
    fn linkage(&self, first: usize, second: usize) -> Linkage<C> {
        let aggregate = self.between[first * self.objects + second];
        match self.method {
            Method::Single | Method::Complete => Linkage::exact(aggregate),
            Method::Average => {
                let pairs = (self.sizes[first] * self.sizes[second]) as f64;
                let mean = aggregate.to_real() / pairs;
                let allowance = RELATIVE_TOLERANCE * mean;
                Linkage::real(mean, mean - allowance, mean + allowance)
            }
            Method::Ward => {
                let (first_size, second_size) = (self.sizes[first] as f64, self.sizes[second] as f64);
                // 2·ΔSSE = 2·|A||B|/(|A| + |B|) · ‖mean A − mean B‖², and the squared
                // distance of the means is the mean cross term less each cluster's spread.
                let factor = 2.0 * first_size * second_size / (first_size + second_size);
                let cross = aggregate.to_real() / (first_size * second_size);
                let first_spread = self.within[first].to_real() / (first_size * first_size);
                let second_spread = self.within[second].to_real() / (second_size * second_size);
                let squared = (factor * (cross - first_spread - second_spread)).max(0.0);
                let allowance = RELATIVE_TOLERANCE * factor * (cross + first_spread + second_spread);
                Linkage::real(
                    squared.sqrt(),
                    (squared - allowance).max(0.0).sqrt(),
                    (squared + allowance).sqrt(),
                )
            }
        }
    }

    /// Joins the clusters in slots `first` and `second` into the cluster `formed`, which
    /// takes slot `first`.
    fn join(&mut self, first: usize, second: usize, formed: usize) {
        if self.method == Method::Ward {
            let between = self.between[first * self.objects + second];
            self.within[first] = self.within[first].plus(self.within[second]).plus(between);
        }
        for other in (0..self.objects).filter(|&other| other != first && other != second && self.sizes[other] > 0) {
            let joined = self.combine(
                self.between[first * self.objects + other],
                self.between[second * self.objects + other],
            );
            self.between[first * self.objects + other] = joined;
            self.between[other * self.objects + first] = joined;
        }
        self.sizes[first] += self.sizes[second];
        self.sizes[second] = 0;
        self.slots[self.ids[first]] = None;
        self.slots[self.ids[second]] = None;
        self.slots[formed] = Some(first);
        self.ids[first] = formed;
    }

    /// Returns the aggregate of the union of two clusters' aggregates with a third.
    fn combine(&self, first: C, second: C) -> C {
        match self.method {
            Method::Single => {
                if second < first {
                    second
                } else {
                    first
                }
            }
            Method::Complete => {
                if second > first {
                    second
                } else {
                    first
                }
            }
            Method::Average | Method::Ward => first.plus(second),
        }
    }
}

/// A recomputed linkage and the heights that match it: only itself for single and
/// complete linkage, and those within the tolerance for average and Ward.
struct Linkage<C> {
    value: C,
    low: C,
    high: C,
}

impl<C: Height> Linkage<C> {
    fn exact(value: C) -> Self {
        Self {
            value,
            low: value,
            high: value,
        }
    }

    fn real(value: f64, low: f64, high: f64) -> Self {
        Self {
            value: C::from_real(value),
            low: C::from_real(low),
            high: C::from_real(high),
        }
    }

    /// Returns whether `height` matches this linkage.
    fn admits(&self, height: C) -> bool {
        self.low <= height && height <= self.high
    }
}

/// The reason a dendrogram is not one that the linkage of an instance builds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Violation<C> {
    /// There are `actual` merges rather than one fewer than the objects.
    WrongMergeCount { expected: usize, actual: usize },
    /// The merge at `step` names the child `child`, which is not an object or a cluster
    /// that an earlier merge formed.
    InvalidChild { step: usize, child: usize },
    /// The merge at `step` names the child `child`, which an earlier merge already joined
    /// or which is both its children.
    ReusedChild { step: usize, child: usize },
    /// The merge at `step` claims `actual` objects, but its children hold `expected`.
    WrongSize {
        step: usize,
        expected: usize,
        actual: usize,
    },
    /// The merge at `step` claims the height `claimed`, but its children's linkage is
    /// `recomputed`.
    WrongHeight { step: usize, claimed: C, recomputed: C },
    /// At the merge at `step`, the current clusters `first` and `second` have a smaller
    /// linkage than the merged pair.
    NotClosest { step: usize, first: usize, second: usize },
}

impl<C: Cost + Copy> Display for Violation<C> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::WrongMergeCount { expected, actual } => {
                write!(formatter, "there are {actual} merges rather than {expected}")
            }
            Self::InvalidChild { step, child } => write!(
                formatter,
                "merge {step} joins cluster {child}, which is neither an object nor formed before it"
            ),
            Self::ReusedChild { step, child } => {
                write!(formatter, "merge {step} joins cluster {child}, which is already joined")
            }
            Self::WrongSize { step, expected, actual } => write!(
                formatter,
                "merge {step} claims {actual} objects, but its children hold {expected}"
            ),
            Self::WrongHeight {
                step,
                claimed,
                recomputed,
            } => write!(
                formatter,
                "merge {step} claims the height {claimed:?}, but its children's linkage is {recomputed:?}"
            ),
            Self::NotClosest { step, first, second } => write!(
                formatter,
                "at merge {step}, clusters {first} and {second} have a smaller linkage than the merged pair"
            ),
        }
    }
}

impl<C: Cost + Copy> Error for Violation<C> {}
