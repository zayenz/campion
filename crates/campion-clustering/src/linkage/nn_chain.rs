//! The nearest-neighbour chain algorithm with the Lance-Williams updates (Müllner, 2011,
//! <https://arxiv.org/abs/1109.2378>), for complete, average and Ward linkage.
//!
//! The chain starts at a cluster and repeatedly appends the nearest neighbour of its last
//! cluster, until the last two are each other's nearest neighbours. Those two merge, and
//! the rest of the chain stays valid, because these linkages are reducible: a merge never
//! brings the merged cluster nearer to a third cluster than both its parts were. So the
//! algorithm finds every merge of the greedy order, but not in order of height.

use campion_core::Cost;

use super::{Height, Method, ObjectMerge};
use crate::dissimilarity::{Dissimilarity, triangle_position};

/// Returns the merges of `method` over `matrix`, each with one object from each cluster
/// it joins, in the order the chain finds them. Ward's heights are the square roots of
/// the squared linkages it works on.
pub(super) fn merges<C: Height>(matrix: &Dissimilarity<C>, method: Method) -> Vec<ObjectMerge<C>> {
    let objects = matrix.object_count();
    // Each cluster lives in the slot of one of its objects, so a slot names an object of
    // its cluster. For Ward the linkages are squared, as the matrix is.
    let mut linkages = Linkages {
        objects,
        values: matrix.upper_triangle().to_vec(),
    };
    // The number of objects in each slot's cluster, zero once the slot is merged away.
    let mut sizes = vec![1_usize; objects];
    // The linkage at which each slot's cluster formed.
    let mut formed_at = vec![C::ZERO; objects];
    let mut chain: Vec<usize> = Vec::with_capacity(objects);
    let mut merges = Vec::with_capacity(objects - 1);
    for _ in 1..objects {
        if chain.is_empty() {
            let first = (0..objects).find(|&slot| sizes[slot] > 0);
            chain.push(first.expect("two clusters remain before each merge"));
        }
        let (x, y) = reciprocal_pair(&mut chain, &linkages, &sizes);
        // A reducible linkage never forms a cluster below its parts. Rounding in the
        // updates can, by a hair, and the renumbering needs every merge after the merges
        // of its parts, so the linkage is kept at least theirs.
        let linkage = largest([linkages.get(x, y), formed_at[x], formed_at[y]]);
        let height = match method {
            Method::Ward => C::from_real(linkage.to_real().sqrt()),
            Method::Single | Method::Complete | Method::Average => linkage,
        };
        merges.push(ObjectMerge {
            first: x,
            second: y,
            height,
        });
        // The union takes the slot of y.
        for z in (0..objects).filter(|&z| z != x && z != y && sizes[z] > 0) {
            let merge_sizes = MergeSizes {
                x: sizes[x],
                y: sizes[y],
                z: sizes[z],
            };
            let updated = lance_williams(method, linkages.get(x, z), linkages.get(y, z), linkage, merge_sizes);
            linkages.set(y, z, updated);
        }
        sizes[y] += sizes[x];
        sizes[x] = 0;
        formed_at[y] = linkage;
    }
    merges
}

/// Extends `chain`, which holds at least one current cluster, until its last two clusters
/// are each other's nearest neighbours, and pops and returns them, the last one first.
///
/// A cluster's nearest neighbour is the current cluster of least linkage to it. On a tie
/// it is the cluster before it in the chain, which guarantees that the chain ends, or
/// else the lowest slot.
fn reciprocal_pair<C: Cost + Copy>(chain: &mut Vec<usize>, linkages: &Linkages<C>, sizes: &[usize]) -> (usize, usize) {
    loop {
        let tip = *chain.last().expect("the chain is not empty");
        let previous = chain.len().checked_sub(2).map(|position| chain[position]);
        let mut nearest = previous;
        for other in (0..sizes.len()).filter(|&other| other != tip && sizes[other] > 0) {
            if nearest.is_none_or(|nearest| linkages.get(tip, other) < linkages.get(tip, nearest)) {
                nearest = Some(other);
            }
        }
        let nearest = nearest.expect("two clusters remain before each merge");
        if Some(nearest) == previous {
            chain.truncate(chain.len() - 2);
            return (tip, nearest);
        }
        chain.push(nearest);
    }
}

/// The sizes of the clusters x and y that merge, and of a third cluster z.
#[derive(Debug, Clone, Copy)]
struct MergeSizes {
    x: usize,
    y: usize,
    z: usize,
}

/// Returns the linkage between cluster z and the union of clusters x and y, by the
/// Lance-Williams formula of `method`, from z's linkages `to_x` and `to_y` and the
/// linkage `between` x and y. Ward's linkages are squared.
fn lance_williams<C: Height>(method: Method, to_x: C, to_y: C, between: C, sizes: MergeSizes) -> C {
    match method {
        Method::Single => {
            if to_y < to_x {
                to_y
            } else {
                to_x
            }
        }
        Method::Complete => largest([to_x, to_y]),
        Method::Average => {
            let (x, y) = (sizes.x as f64, sizes.y as f64);
            C::from_real((x * to_x.to_real() + y * to_y.to_real()) / (x + y))
        }
        Method::Ward => {
            let (x, y, z) = (sizes.x as f64, sizes.y as f64, sizes.z as f64);
            let total = x + y + z;
            let squared =
                (x + z) / total * to_x.to_real() + (y + z) / total * to_y.to_real() - z / total * between.to_real();
            // On squared Euclidean distances the result is finite and not negative. The
            // clamp keeps a matrix wrongly declared so from producing NaN.
            C::from_real(squared.clamp(0.0, f64::MAX))
        }
    }
}

/// Returns the largest of `values`.
fn largest<C: Cost + Copy, const N: usize>(values: [C; N]) -> C {
    values
        .into_iter()
        .reduce(|largest, value| if value > largest { value } else { largest })
        .expect("there is at least one value")
}

/// The linkages between the slots, in the layout of a matrix's upper triangle.
struct Linkages<C> {
    objects: usize,
    values: Vec<C>,
}

impl<C: Cost + Copy> Linkages<C> {
    fn get(&self, first: usize, second: usize) -> C {
        self.values[triangle_position(first, second, self.objects)]
    }

    fn set(&mut self, first: usize, second: usize, value: C) {
        self.values[triangle_position(first, second, self.objects)] = value;
    }
}
