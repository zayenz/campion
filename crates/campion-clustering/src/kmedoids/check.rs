use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::iter::zip;

use campion_core::{Cost, Direction, SolutionChecker};

use super::{Clustering, Instance};
use crate::dissimilarity::Dissimilarity;

/// Confirms that a clustering has k distinct medoids and labels every object with a
/// medoid of least dissimilarity to it, and returns the sum of those dissimilarities.
///
/// Any medoid of least dissimilarity passes, whatever the solver's tie-breaking. The
/// cost comes from the labels and the matrix alone, by the one computation that the
/// solvers also use for the cost they report, so a correct solver's cost agrees exactly.
impl<C: Cost + Copy> SolutionChecker for Instance<'_, C> {
    type Cost = C;
    type Assignment = Clustering;
    type Violation = Violation;

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn recompute_cost(&self, clustering: &Clustering) -> Result<C, Violation> {
        self.check_medoids(&clustering.medoids)?;
        self.check_labels(clustering)?;
        Ok(medoid_cost(
            self.dissimilarity(),
            &clustering.medoids,
            &clustering.labels,
        ))
    }
}

impl<C: Cost + Copy> Instance<'_, C> {
    /// Confirms that there are k medoids, each an object, and none repeated.
    fn check_medoids(&self, medoids: &[usize]) -> Result<(), Violation> {
        if medoids.len() != self.clusters() {
            return Err(Violation::WrongMedoidCount {
                expected: self.clusters(),
                actual: medoids.len(),
            });
        }
        let objects = self.dissimilarity().object_count();
        if let Some(&medoid) = medoids.iter().find(|&&medoid| medoid >= objects) {
            return Err(Violation::MedoidOutOfRange { medoid });
        }
        let mut is_medoid = vec![false; objects];
        for &medoid in medoids {
            if is_medoid[medoid] {
                return Err(Violation::RepeatedMedoid { medoid });
            }
            is_medoid[medoid] = true;
        }
        Ok(())
    }

    /// Confirms that every object has a label, each the position of a medoid of least
    /// dissimilarity to the object. The medoids must already be checked.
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
            let Some(&labelled) = clustering.medoids.get(label) else {
                return Err(Violation::LabelOutOfRange { object, label });
            };
            let distance = dissimilarity.dissimilarity(object, labelled);
            let has_nearer = clustering
                .medoids
                .iter()
                .any(|&medoid| dissimilarity.dissimilarity(object, medoid) < distance);
            if has_nearer {
                return Err(Violation::NotNearest { object });
            }
        }
        Ok(())
    }
}

/// Returns the cost of a k-medoids clustering: the dissimilarity of each object to the
/// medoid of its label, summed in object order.
///
/// The labels must number one per object, each a position in `medoids`. The instance's
/// [cost range](super#cost-range) keeps the sum finite.
pub(crate) fn medoid_cost<C: Cost + Copy>(dissimilarity: &Dissimilarity<C>, medoids: &[usize], labels: &[usize]) -> C {
    zip(0..dissimilarity.object_count(), labels).fold(C::ZERO, |sum, (object, &label)| {
        sum.plus(dissimilarity.dissimilarity(object, medoids[label]))
    })
}

/// The reason a clustering is not a solution of a k-medoids instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Violation {
    /// There are `actual` medoids rather than k.
    WrongMedoidCount { expected: usize, actual: usize },
    /// The medoid is not an object's index.
    MedoidOutOfRange { medoid: usize },
    /// The medoid appears more than once.
    RepeatedMedoid { medoid: usize },
    /// There are `actual` labels rather than one per object.
    WrongLabelCount { expected: usize, actual: usize },
    /// The label of `object` is not a position among the medoids.
    LabelOutOfRange { object: usize, label: usize },
    /// Another medoid is less dissimilar to `object` than the one it is labelled with.
    NotNearest { object: usize },
}

impl Display for Violation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::WrongMedoidCount { expected, actual } => {
                write!(formatter, "there are {actual} medoids rather than {expected}")
            }
            Self::MedoidOutOfRange { medoid } => write!(formatter, "medoid {medoid} is not an object"),
            Self::RepeatedMedoid { medoid } => write!(formatter, "medoid {medoid} appears more than once"),
            Self::WrongLabelCount { expected, actual } => {
                write!(formatter, "there are {actual} labels rather than {expected}")
            }
            Self::LabelOutOfRange { object, label } => {
                write!(
                    formatter,
                    "object {object} has label {label}, which is not a medoid's position"
                )
            }
            Self::NotNearest { object } => write!(
                formatter,
                "object {object} is labelled with a medoid farther than another"
            ),
        }
    }
}

impl Error for Violation {}
