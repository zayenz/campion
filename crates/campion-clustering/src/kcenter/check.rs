use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::iter::zip;

use campion_core::{Bound, Cost, Direction, SolutionChecker};

use super::{Clustering, HalfUp, Instance, Separation};
use crate::dissimilarity::Dissimilarity;

/// Confirms that a clustering has k distinct centres and labels every object with a
/// centre of least dissimilarity to it, and returns the radius: the largest of those
/// dissimilarities.
///
/// Any centre of least dissimilarity passes, whatever the solver's tie-breaking. The
/// radius comes from the labels and the matrix alone.
impl<C: Cost + Copy> SolutionChecker for Instance<'_, C> {
    type Cost = C;
    type Assignment = Clustering;
    type Violation = Violation;

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn recompute_cost(&self, clustering: &Clustering) -> Result<C, Violation> {
        self.check_centres(&clustering.centres)?;
        self.check_labels(clustering)?;
        Ok(radius(self.dissimilarity(), &clustering.centres, &clustering.labels))
    }
}

impl<C: Cost + Copy> Instance<'_, C> {
    /// Confirms that there are k centres, each an object, and none repeated.
    fn check_centres(&self, centres: &[usize]) -> Result<(), Violation> {
        if centres.len() != self.clusters() {
            return Err(Violation::WrongCentreCount {
                expected: self.clusters(),
                actual: centres.len(),
            });
        }
        let objects = self.dissimilarity().object_count();
        if let Some(&centre) = centres.iter().find(|&&centre| centre >= objects) {
            return Err(Violation::CentreOutOfRange { centre });
        }
        if let Some(centre) = first_repeated(centres, objects) {
            return Err(Violation::RepeatedCentre { centre });
        }
        Ok(())
    }

    /// Confirms that every object has a label, each the position of a centre of least
    /// dissimilarity to the object. The centres must already be checked.
    fn check_labels(&self, clustering: &Clustering) -> Result<(), Violation> {
        let dissimilarity = self.dissimilarity();
        let objects = dissimilarity.object_count();
        if clustering.labels.len() != objects {
            return Err(Violation::WrongLabelCount {
                expected: objects,
                actual: clustering.labels.len(),
            });
        }
        for (object, &label) in clustering.labels.iter().enumerate() {
            let Some(&labelled) = clustering.centres.get(label) else {
                return Err(Violation::LabelOutOfRange { object, label });
            };
            let distance = dissimilarity.dissimilarity(object, labelled);
            let has_nearer = clustering
                .centres
                .iter()
                .any(|&centre| dissimilarity.dissimilarity(object, centre) < distance);
            if has_nearer {
                return Err(Violation::NotNearest { object });
            }
        }
        Ok(())
    }
}

impl<C: HalfUp> Instance<'_, C> {
    /// Confirms that `bound` is a lower bound on the optimal radius that its separation
    /// certifies, as the [module documentation](super#lower-bounds) describes.
    ///
    /// The matrix must be known to be a metric. The separation must hold k + 1 distinct
    /// objects, each pair at least its distance apart, which must be a valid cost, and
    /// the bound must not exceed half that distance, rounded up for `i64`. The pairwise
    /// dissimilarities come from the matrix alone.
    pub fn check_bound(&self, bound: &Bound<C, Separation<C>>) -> Result<(), BoundViolation> {
        let dissimilarity = self.dissimilarity();
        if !dissimilarity.is_metric() {
            return Err(BoundViolation::NotMetric);
        }
        let Separation { objects, distance } = &bound.witness;
        if objects.len() != self.clusters() + 1 {
            return Err(BoundViolation::WrongObjectCount {
                expected: self.clusters() + 1,
                actual: objects.len(),
            });
        }
        let object_count = dissimilarity.object_count();
        if let Some(&object) = objects.iter().find(|&&object| object >= object_count) {
            return Err(BoundViolation::ObjectOutOfRange { object });
        }
        if let Some(object) = first_repeated(objects, object_count) {
            return Err(BoundViolation::RepeatedObject { object });
        }
        if !distance.is_valid() {
            return Err(BoundViolation::InvalidDistance);
        }
        for (position, &first) in objects.iter().enumerate() {
            for &second in &objects[position + 1..] {
                if dissimilarity.dissimilarity(first, second) < *distance {
                    return Err(BoundViolation::TooClose { first, second });
                }
            }
        }
        if bound.value > bound.witness.lower_bound() {
            return Err(BoundViolation::AboveHalfDistance);
        }
        Ok(())
    }
}

/// Returns the first index in `indices`, all below `bound`, that appeared before it.
fn first_repeated(indices: &[usize], bound: usize) -> Option<usize> {
    let mut is_seen = vec![false; bound];
    indices
        .iter()
        .find(|&&index| std::mem::replace(&mut is_seen[index], true))
        .copied()
}

/// Returns the radius of a k-center clustering: the largest dissimilarity of an object
/// to the centre of its label, or zero.
///
/// The labels must number one per object, each a position in `centres`.
pub(crate) fn radius<C: Cost + Copy>(dissimilarity: &Dissimilarity<C>, centres: &[usize], labels: &[usize]) -> C {
    zip(0..dissimilarity.object_count(), labels).fold(C::ZERO, |largest, (object, &label)| {
        let distance = dissimilarity.dissimilarity(object, centres[label]);
        if distance > largest { distance } else { largest }
    })
}

/// The reason a clustering is not a solution of a k-center instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Violation {
    /// There are `actual` centres rather than k.
    WrongCentreCount { expected: usize, actual: usize },
    /// The centre is not an object's index.
    CentreOutOfRange { centre: usize },
    /// The centre appears more than once.
    RepeatedCentre { centre: usize },
    /// There are `actual` labels rather than one per object.
    WrongLabelCount { expected: usize, actual: usize },
    /// The label of `object` is not a position among the centres.
    LabelOutOfRange { object: usize, label: usize },
    /// Another centre is less dissimilar to `object` than the one it is labelled with.
    NotNearest { object: usize },
}

impl Display for Violation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::WrongCentreCount { expected, actual } => {
                write!(formatter, "there are {actual} centres rather than {expected}")
            }
            Self::CentreOutOfRange { centre } => write!(formatter, "centre {centre} is not an object"),
            Self::RepeatedCentre { centre } => write!(formatter, "centre {centre} appears more than once"),
            Self::WrongLabelCount { expected, actual } => {
                write!(formatter, "there are {actual} labels rather than {expected}")
            }
            Self::LabelOutOfRange { object, label } => write!(
                formatter,
                "object {object} has label {label}, which is not a centre's position"
            ),
            Self::NotNearest { object } => write!(
                formatter,
                "object {object} is labelled with a centre farther than another"
            ),
        }
    }
}

impl Error for Violation {}

/// The reason a separation does not certify a claimed lower bound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoundViolation {
    /// The matrix is not known to be a metric, so a separation certifies nothing.
    NotMetric,
    /// The separation holds `actual` objects rather than k + 1.
    WrongObjectCount { expected: usize, actual: usize },
    /// The object is not an object's index.
    ObjectOutOfRange { object: usize },
    /// The object appears more than once.
    RepeatedObject { object: usize },
    /// The separation's distance is not a valid cost, such as NaN.
    InvalidDistance,
    /// Objects `first` and `second` are closer than the separation's distance.
    TooClose { first: usize, second: usize },
    /// The bound exceeds half the separation's distance.
    AboveHalfDistance,
}

impl Display for BoundViolation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotMetric => write!(formatter, "the matrix is not known to be a metric"),
            Self::WrongObjectCount { expected, actual } => write!(
                formatter,
                "the separation holds {actual} objects rather than {expected}"
            ),
            Self::ObjectOutOfRange { object } => write!(formatter, "{object} is not an object"),
            Self::RepeatedObject { object } => write!(formatter, "object {object} appears more than once"),
            Self::InvalidDistance => write!(formatter, "the separation's distance is not a valid cost"),
            Self::TooClose { first, second } => write!(
                formatter,
                "objects {first} and {second} are closer than the separation's distance"
            ),
            Self::AboveHalfDistance => write!(formatter, "the bound exceeds half the separation's distance"),
        }
    }
}

impl Error for BoundViolation {}
