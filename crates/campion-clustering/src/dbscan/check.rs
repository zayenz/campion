use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_core::{Cost, Direction, SolutionChecker};

use super::{Clustering, Instance, Neighbourhoods, PlaneInstance, noise_cost};
use crate::points::Coordinate;

/// Confirms that a clustering labels the objects as the
/// [definitions](super) require, and returns the number of noise objects.
///
/// It recomputes the core objects and their clusters from the matrix alone: every core
/// object is in a cluster, two core objects share a cluster exactly when a chain of
/// neighbouring core objects joins them, the clusters are numbered from zero without
/// gaps, every border object is in the cluster of a core object within `eps`, and every
/// noise object has no core object within `eps`. Any border object's cluster that the
/// definitions allow passes, whatever the solver's order.
impl<C: Cost + Copy> SolutionChecker for Instance<'_, C> {
    type Cost = i64;
    type Assignment = Clustering;
    type Violation = Violation;

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn recompute_cost(&self, clustering: &Clustering) -> Result<i64, Violation> {
        recompute_noise(self, clustering)
    }
}

/// Confirms that a clustering labels the points as the [definitions](super) require,
/// with the checks of the matrix instance's checker, and returns the number of noise
/// points. It finds the neighbourhoods with the instance's R-tree.
impl<T: Coordinate> SolutionChecker for PlaneInstance<'_, T> {
    type Cost = i64;
    type Assignment = Clustering;
    type Violation = Violation;

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn recompute_cost(&self, clustering: &Clustering) -> Result<i64, Violation> {
        recompute_noise(self, clustering)
    }
}

/// Confirms that `clustering` labels the objects of `neighbourhoods` as the checkers
/// describe, and returns the number of noise objects.
fn recompute_noise(neighbourhoods: &impl Neighbourhoods, clustering: &Clustering) -> Result<i64, Violation> {
    let objects = neighbourhoods.object_count();
    let labels = &clustering.labels;
    if labels.len() != objects {
        return Err(Violation::WrongLabelCount {
            expected: objects,
            actual: labels.len(),
        });
    }
    let is_core: Vec<bool> = (0..objects).map(|object| neighbourhoods.is_core(object)).collect();
    check_core_labels(neighbourhoods, &is_core, labels)?;
    check_other_labels(neighbourhoods, &is_core, labels)?;
    Ok(noise_cost(clustering))
}

/// Confirms that the clusters of the core objects are the connected components of the
/// core objects under the neighbour relation, numbered from zero without gaps.
///
/// With every label below the number of components, and different components in
/// different clusters, every label from zero to that number is some component's.
fn check_core_labels(
    neighbourhoods: &impl Neighbourhoods,
    is_core: &[bool],
    labels: &[Option<usize>],
) -> Result<(), Violation> {
    let (components, component_count) = core_components(neighbourhoods, is_core);
    // The first core object of each component, in component order.
    let mut representatives: Vec<usize> = Vec::with_capacity(component_count);
    // The component of each cluster label that a core object has.
    let mut label_components: Vec<Option<usize>> = vec![None; component_count];
    for (object, component) in components.iter().enumerate() {
        let Some(component) = *component else { continue };
        let Some(label) = labels[object] else {
            return Err(Violation::CoreNoise { object });
        };
        if component == representatives.len() {
            representatives.push(object);
        }
        let representative = representatives[component];
        if labels[representative] != Some(label) {
            return Err(Violation::SplitCluster {
                first: representative,
                second: object,
            });
        }
        if label >= component_count {
            return Err(Violation::LabelOutOfRange { object, label });
        }
        match label_components[label] {
            None => label_components[label] = Some(component),
            Some(other) if other != component => {
                return Err(Violation::MergedClusters {
                    first: representatives[other],
                    second: object,
                });
            }
            Some(_) => {}
        }
    }
    Ok(())
}

/// Returns, for each core object, the index of its connected component under the
/// neighbour relation, numbered in the order of each component's first object, and
/// `None` for every other object, with the number of components.
fn core_components(neighbourhoods: &impl Neighbourhoods, is_core: &[bool]) -> (Vec<Option<usize>>, usize) {
    let mut components: Vec<Option<usize>> = vec![None; is_core.len()];
    let mut count = 0;
    let mut stack = Vec::new();
    for first in 0..is_core.len() {
        if !is_core[first] || components[first].is_some() {
            continue;
        }
        components[first] = Some(count);
        stack.push(first);
        while let Some(object) = stack.pop() {
            for neighbour in neighbourhoods.neighbours(object) {
                if is_core[neighbour] && components[neighbour].is_none() {
                    components[neighbour] = Some(count);
                    stack.push(neighbour);
                }
            }
        }
        count += 1;
    }
    (components, count)
}

/// Confirms that each object that is not a core object is either in the cluster of a
/// core object within `eps`, or noise with no core object within `eps`.
fn check_other_labels(
    neighbourhoods: &impl Neighbourhoods,
    is_core: &[bool],
    labels: &[Option<usize>],
) -> Result<(), Violation> {
    let core_neighbours = |object: usize| {
        neighbourhoods
            .neighbours(object)
            .filter(|&neighbour| is_core[neighbour])
    };
    for object in (0..labels.len()).filter(|&object| !is_core[object]) {
        match labels[object] {
            Some(label) => {
                if !core_neighbours(object).any(|core| labels[core] == Some(label)) {
                    return Err(Violation::BorderTooFar { object, label });
                }
            }
            None => {
                if let Some(core) = core_neighbours(object).next() {
                    return Err(Violation::NoiseNearCore { object, core });
                }
            }
        }
    }
    Ok(())
}

/// The reason a clustering is not the DBSCAN clustering of an instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Violation {
    /// There are `actual` labels rather than one per object.
    WrongLabelCount { expected: usize, actual: usize },
    /// The core object `object` is labelled as noise.
    CoreNoise { object: usize },
    /// Core objects `first` and `second` are joined by a chain of neighbouring core
    /// objects but are in different clusters.
    SplitCluster { first: usize, second: usize },
    /// Core objects `first` and `second` are in one cluster but no chain of neighbouring
    /// core objects joins them.
    MergedClusters { first: usize, second: usize },
    /// The core object `object` has the label `label`, which is not below the number of
    /// clusters that the core objects form.
    LabelOutOfRange { object: usize, label: usize },
    /// The border object `object` is in cluster `label`, but no core object of that
    /// cluster is within `eps` of it.
    BorderTooFar { object: usize, label: usize },
    /// The object `object` is labelled as noise, but the core object `core` is within
    /// `eps` of it.
    NoiseNearCore { object: usize, core: usize },
}

impl Display for Violation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::WrongLabelCount { expected, actual } => {
                write!(formatter, "there are {actual} labels rather than {expected}")
            }
            Self::CoreNoise { object } => write!(formatter, "the core object {object} is labelled as noise"),
            Self::SplitCluster { first, second } => write!(
                formatter,
                "core objects {first} and {second} are joined by neighbouring core objects but in different clusters"
            ),
            Self::MergedClusters { first, second } => write!(
                formatter,
                "core objects {first} and {second} are in one cluster but not joined by neighbouring core objects"
            ),
            Self::LabelOutOfRange { object, label } => write!(
                formatter,
                "the core object {object} has label {label}, which is not below the number of clusters"
            ),
            Self::BorderTooFar { object, label } => write!(
                formatter,
                "object {object} is in cluster {label}, but no core object of that cluster is within eps"
            ),
            Self::NoiseNearCore { object, core } => write!(
                formatter,
                "object {object} is labelled as noise, but the core object {core} is within eps"
            ),
        }
    }
}

impl Error for Violation {}
