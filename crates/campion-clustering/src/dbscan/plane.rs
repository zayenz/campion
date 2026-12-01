//! DBSCAN's instance of 2-D points, whose neighbourhoods an R-tree finds.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_geometry::{BoundingBox, MAX_F64_MAGNITUDE, MIN_F64_MAGNITUDE, Point, RTree};

use super::{InstanceError, Neighbourhoods};
use crate::dissimilarity::squared_euclidean;
use crate::points::{Coordinate, PointsView};

/// The relative amount by which the R-tree's search reaches beyond `eps`, far more than
/// the few roundings of [`squared_euclidean`] can move a distance.
const SEARCH_MARGIN: f64 = 1.0 / (1u64 << 40) as f64;

/// Points in the plane, with the radius and the count that make a point a core point.
///
/// Two points are neighbours when the Euclidean distance between them, as
/// [`Dissimilarity::from_points`](crate::Dissimilarity::from_points) computes it in
/// `f64` with [`Distance::Euclidean`](crate::Distance), is at most `eps`. The instance
/// compares squared distances instead, without square roots: it finds once the largest
/// `f64` whose rounded square root is at most `eps`, and a pair are neighbours when their
/// squared distance, summed as the matrix sums it, is at most that. The square root is
/// correctly rounded and so never decreases, so the two tests agree on every pair, and
/// [`solve_plane`](super::solve_plane) gives the labels that [`solve`](super::solve)
/// gives over that matrix.
///
/// The R-tree only narrows the candidates, and the test above decides. Each query asks
/// for the points in the square that reaches a little beyond `eps` from a point on each
/// side, which holds every neighbour. It uses the box query rather than the radius query,
/// whose exact squared distances made each query of a 220,000-point benchmark about
/// seventeen times slower than the box query, which compares coordinates alone.
#[derive(Debug, Clone)]
pub struct PlaneInstance<'a, T> {
    points: PointsView<'a, T>,
    eps: f64,
    min_points: usize,
    /// The largest squared distance whose rounded square root is at most `eps`, or
    /// infinity if every finite one's is.
    squared_eps: f64,
    /// How far from a point, on each axis, the R-tree's queries look for its neighbours.
    search_reach: f64,
    /// The points as `campion-geometry` points.
    locations: Vec<Point<f64>>,
    /// The R-tree over the indices of the points.
    index: RTree<usize, f64>,
}

impl<'a, T: Coordinate> PlaneInstance<'a, T> {
    /// Creates an instance over `points`, which must have two dimensions, whose
    /// neighbourhoods have the Euclidean radius `eps`, which must not be NaN or negative,
    /// and whose core points have at least `min_points` points in their neighbourhoods,
    /// which must be at least one. An infinite `eps` makes every point a neighbour of
    /// every other. It builds the R-tree over the points, in O(n log n) time.
    ///
    /// Every coordinate must be zero or of a magnitude between 2^−480 and 2^480, the
    /// range that `campion-geometry` answers exactly; every `f32` coordinate is.
    pub fn new(points: PointsView<'a, T>, eps: f64, min_points: usize) -> Result<Self, PlaneInstanceError> {
        if eps.is_nan() || eps < 0.0 {
            return Err(InstanceError::InvalidEps.into());
        }
        if min_points == 0 {
            return Err(InstanceError::NoMinPoints.into());
        }
        if points.dimension() != 2 {
            return Err(PlaneInstanceError::NotPlanar {
                dimension: points.dimension(),
            });
        }
        let locations = (0..points.point_count())
            .map(|point| match points.point(point) {
                &[x, y] => {
                    Point::new(x.to_f64(), y.to_f64()).map_err(|_| PlaneInstanceError::CoordinateOutOfRange { point })
                }
                _ => unreachable!("the points have two dimensions"),
            })
            .collect::<Result<Vec<_>, _>>()?;
        let index = RTree::new(0..locations.len(), |&point| {
            BoundingBox::new(locations[point], locations[point])
        });
        let squared_eps = squared_eps(eps);
        Ok(Self {
            points,
            eps,
            min_points,
            squared_eps,
            search_reach: search_reach(squared_eps),
            locations,
            index,
        })
    }

    /// Returns the points.
    pub fn points(&self) -> PointsView<'a, T> {
        self.points
    }

    /// Returns the radius of a neighbourhood.
    pub fn eps(&self) -> f64 {
        self.eps
    }

    /// Returns the least number of points, itself included, in a core point's
    /// neighbourhood.
    pub fn min_points(&self) -> usize {
        self.min_points
    }

    /// Calls `visit` on every neighbour of `point`, itself included, in no particular
    /// order.
    fn visit_neighbours(&self, point: usize, mut visit: impl FnMut(usize)) {
        let centre = self.points.point(point);
        let mut visit_if_neighbour = |other: usize| {
            if squared_euclidean(centre, self.points.point(other)) <= self.squared_eps {
                visit(other);
            }
        };
        let candidates = search_box(self.locations[point], self.search_reach);
        self.index.visit(&candidates, |&other| visit_if_neighbour(other));
    }
}

impl<T: Coordinate> Neighbourhoods for PlaneInstance<'_, T> {
    fn object_count(&self) -> usize {
        self.locations.len()
    }

    /// Sorts the neighbours that the R-tree finds.
    fn neighbours(&self, point: usize) -> impl Iterator<Item = usize> + '_ {
        let mut neighbours = Vec::new();
        self.visit_neighbours(point, |neighbour| neighbours.push(neighbour));
        neighbours.sort_unstable();
        neighbours.into_iter()
    }

    fn is_core(&self, point: usize) -> bool {
        let mut count = 0;
        self.visit_neighbours(point, |_| count += 1);
        count >= self.min_points
    }
}

/// Returns the largest `f64` whose rounded square root is at most `eps`, which is not
/// NaN or negative, or infinity if every finite `f64`'s is.
///
/// `eps · eps` lies within a rounding of it, so the steps from there are few.
fn squared_eps(eps: f64) -> f64 {
    let is_within = |squared: f64| squared.sqrt() <= eps;
    if is_within(f64::MAX) {
        return f64::INFINITY;
    }
    let mut squared = (eps * eps).min(f64::MAX);
    while !is_within(squared) {
        squared = squared.next_down();
    }
    while is_within(squared.next_up()) {
        squared = squared.next_up();
    }
    squared
}

/// Returns a distance whose exact square exceeds the exact squared distance of every
/// pair whose `f64` squared distance is at most `squared_eps`, or infinity.
///
/// The `f64` squared distance of two points has a relative error of a few units in the
/// last place, which [`SEARCH_MARGIN`] covers, plus at most a few multiples of 2^−1074
/// from underflow, which a reach of at least 2^−480 covers.
fn search_reach(squared_eps: f64) -> f64 {
    (squared_eps.sqrt() * (1.0 + SEARCH_MARGIN)).max(MIN_F64_MAGNITUDE)
}

/// Returns a box that holds every accepted point within exact distance `reach` of
/// `centre`: the square of side twice `reach` around it, rounded outward to accepted
/// coordinates.
fn search_box(centre: Point<f64>, reach: f64) -> BoundingBox<f64> {
    let low = |coordinate: f64| accepted_at_most((coordinate - reach).next_down());
    let high = |coordinate: f64| -accepted_at_most(-(coordinate + reach).next_up());
    let corner = |x: f64, y: f64| Point::new(x, y).expect("the corners are accepted coordinates");
    BoundingBox::new(
        corner(low(centre.x()), low(centre.y())),
        corner(high(centre.x()), high(centre.y())),
    )
}

/// Returns the greatest accepted coordinate at most `value`, or −2^480, the least one,
/// if there is none.
fn accepted_at_most(value: f64) -> f64 {
    if value < -MAX_F64_MAGNITUDE {
        -MAX_F64_MAGNITUDE
    } else if value > MAX_F64_MAGNITUDE {
        MAX_F64_MAGNITUDE
    } else if 0.0 < value && value < MIN_F64_MAGNITUDE {
        0.0
    } else if -MIN_F64_MAGNITUDE < value && value < 0.0 {
        -MIN_F64_MAGNITUDE
    } else {
        value
    }
}

/// The reason a [`PlaneInstance`] cannot be built.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaneInstanceError {
    /// `eps` or `min_points` is invalid, as for a matrix instance.
    Parameter(InstanceError),
    /// The points have `dimension` dimensions rather than two.
    NotPlanar { dimension: usize },
    /// A coordinate of `point` is nonzero and of a magnitude below 2^−480 or above
    /// 2^480.
    CoordinateOutOfRange { point: usize },
}

impl From<InstanceError> for PlaneInstanceError {
    fn from(error: InstanceError) -> Self {
        Self::Parameter(error)
    }
}

impl Display for PlaneInstanceError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parameter(error) => error.fmt(formatter),
            Self::NotPlanar { dimension } => {
                write!(formatter, "the points have {dimension} dimensions rather than two")
            }
            Self::CoordinateOutOfRange { point } => write!(
                formatter,
                "point {point} has a coordinate outside the range that campion-geometry answers exactly"
            ),
        }
    }
}

impl Error for PlaneInstanceError {}
