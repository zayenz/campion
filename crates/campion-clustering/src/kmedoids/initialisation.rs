//! The choice of initial medoids for k-medoids algorithms.

use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::str::FromStr;

use campion_core::Cost;
use campion_random::SplitMix64;

use super::Instance;
use crate::dissimilarity::Dissimilarity;
use crate::random::distinct_indices;

/// A method of choosing initial medoids.
///
/// Each method has a name, which the command line, benchmark options and run records
/// use: `build` and `random`.
///
/// ```
/// use campion_clustering::kmedoids::Initialisation;
///
/// assert_eq!("random".parse(), Ok(Initialisation::Random));
/// assert_eq!(Initialisation::Build.to_string(), "build");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Initialisation {
    /// BUILD (Kaufman and Rousseeuw): first the object of least total dissimilarity,
    /// then repeatedly the object whose addition most lowers the total dissimilarity to
    /// the nearest medoid, the lowest index first on ties. It ignores the seed.
    Build,
    /// k objects uniformly at random, without replacement.
    Random,
}

impl Initialisation {
    const ALL: [Self; 2] = [Self::Build, Self::Random];

    /// Returns the method's name.
    fn name(self) -> &'static str {
        match self {
            Self::Build => "build",
            Self::Random => "random",
        }
    }
}

impl Display for Initialisation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.name())
    }
}

impl FromStr for Initialisation {
    type Err = ParseInitialisationError;

    /// Parses a method's name, which must match exactly.
    fn from_str(name: &str) -> Result<Self, ParseInitialisationError> {
        Self::ALL
            .into_iter()
            .find(|initialisation| initialisation.name() == name)
            .ok_or_else(|| ParseInitialisationError { name: name.to_owned() })
    }
}

/// The error of parsing a name that is not an initialisation method's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseInitialisationError {
    /// The name that was given.
    pub name: String,
}

impl Display for ParseInitialisationError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "'{}' is not an initialisation; use build or random",
            self.name
        )
    }
}

impl Error for ParseInitialisationError {}

/// Returns k distinct object indices as initial medoids, in the order chosen, which is
/// the same for a seed.
///
/// BUILD sums the dissimilarities in object order, so its choices are exact in `i64`
/// and repeatable in `f64`.
pub fn initial_medoids<C: Cost + Copy>(
    instance: &Instance<'_, C>,
    initialisation: Initialisation,
    seed: u64,
) -> Vec<usize> {
    let objects = instance.dissimilarity().object_count();
    match initialisation {
        Initialisation::Build => build(instance),
        Initialisation::Random => distinct_indices(&mut SplitMix64::new(seed), objects, instance.clusters()),
    }
}

/// Chooses the medoids by BUILD, as [`Initialisation::Build`] describes.
fn build<C: Cost + Copy>(instance: &Instance<'_, C>) -> Vec<usize> {
    let dissimilarity = instance.dissimilarity();
    let first = least_total_object(dissimilarity);
    let mut medoids = vec![first];
    let mut nearest_distances: Vec<C> = (0..dissimilarity.object_count())
        .map(|object| dissimilarity.dissimilarity(object, first))
        .collect();
    while medoids.len() < instance.clusters() {
        let next = best_addition(dissimilarity, &medoids, &nearest_distances);
        medoids.push(next);
        for (object, nearest) in nearest_distances.iter_mut().enumerate() {
            let distance = dissimilarity.dissimilarity(object, next);
            if distance < *nearest {
                *nearest = distance;
            }
        }
    }
    medoids
}

/// Returns the object of least total dissimilarity to all objects, the lowest index on
/// ties, which is the best single medoid.
pub(crate) fn least_total_object<C: Cost + Copy>(dissimilarity: &Dissimilarity<C>) -> usize {
    let objects = dissimilarity.object_count();
    let total = |candidate: usize| {
        (0..objects).fold(C::ZERO, |sum, object| {
            sum.plus(dissimilarity.dissimilarity(object, candidate))
        })
    };
    let (mut best, mut least_total) = (0, total(0));
    for candidate in 1..objects {
        let candidate_total = total(candidate);
        if candidate_total < least_total {
            (best, least_total) = (candidate, candidate_total);
        }
    }
    best
}

/// Returns the object, not among `medoids`, whose addition most lowers the total of
/// `nearest_distances`, each object's dissimilarity to its nearest medoid, the lowest
/// index on ties.
fn best_addition<C: Cost + Copy>(
    dissimilarity: &Dissimilarity<C>,
    medoids: &[usize],
    nearest_distances: &[C],
) -> usize {
    let mut best: Option<(usize, C)> = None;
    for candidate in (0..dissimilarity.object_count()).filter(|candidate| !medoids.contains(candidate)) {
        let reduction = nearest_distances
            .iter()
            .enumerate()
            .fold(C::ZERO, |sum, (object, &nearest)| {
                let distance = dissimilarity.dissimilarity(object, candidate);
                if distance < nearest {
                    sum.plus(nearest.minus(distance))
                } else {
                    sum
                }
            });
        if best.is_none_or(|(_, largest)| reduction > largest) {
            best = Some((candidate, reduction));
        }
    }
    let (candidate, _) = best.expect("there are fewer medoids than objects");
    candidate
}
