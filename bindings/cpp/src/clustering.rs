//! The `campion::clustering` part of the bridge.
//!
//! Points cross as a span of `float` or `double` coordinates, row-major, with their count
//! and dimension, and the k-means solves and DBSCAN in the plane read that span in place.
//! Dissimilarity matrices cross as a span of `int64_t` or `double` entries, an n × n
//! matrix row-major, with n, and are copied into a checked matrix. Each solve is overloaded on the span, and each
//! coordinate or cost type has its own result types. Labels and object indices cross as
//! `size_t` values, except DBSCAN's, which are `int64_t` with -1 for noise.
//!
//! Every result is the one Rust computes, by the same arithmetic in the same order. The
//! solves run without limits, so each ends with a clustering.

use std::num::{NonZeroU32, NonZeroUsize};

use campion_clustering::brute_force::BruteForceError;
use campion_clustering::dbscan;
use campion_clustering::formats::{ReadError, ReadErrorKind};
use campion_clustering::gonzalez::StartOutOfRange;
use campion_clustering::kcenter::{self, HalfUp};
use campion_clustering::kmeans::seeding::CentresError;
use campion_clustering::kmeans::{self, NumericRangeError};
use campion_clustering::kmeans_1d::KMeans1dError;
use campion_clustering::kmedoids;
use campion_clustering::linkage::{self, Height};
use campion_clustering::minibatch;
use campion_clustering::{Coordinate, Dissimilarity, DissimilarityError, PointsError, PointsView, fasterpam, gonzalez};
use campion_core::{Cost, Limits, Outcome, Report, Solution};

impl From<PointsError> for ffi::ClusteringError {
    fn from(error: PointsError) -> Self {
        match error {
            PointsError::NoPoints => Self::NoPoints,
            PointsError::NoDimensions => Self::NoDimensions,
            PointsError::LengthMismatch { .. } => Self::CoordinateCount,
            PointsError::NonFiniteCoordinate { .. } => Self::NonFiniteCoordinate,
        }
    }
}

impl From<kmeans::InstanceError> for ffi::ClusteringError {
    fn from(error: kmeans::InstanceError) -> Self {
        match error {
            kmeans::InstanceError::NoClusters => Self::NoClusters,
            kmeans::InstanceError::MoreClustersThanPoints { .. } => Self::TooManyClusters,
        }
    }
}

impl From<NumericRangeError> for ffi::ClusteringError {
    fn from(_: NumericRangeError) -> Self {
        Self::NumericRange
    }
}

impl From<CentresError> for ffi::ClusteringError {
    fn from(error: CentresError) -> Self {
        match error {
            CentresError::WrongCount { .. } => Self::CentreCount,
            CentresError::OutOfRange { .. } => Self::CentreOutOfRange,
            CentresError::Repeated { .. } => Self::RepeatedCentre,
        }
    }
}

impl From<KMeans1dError> for ffi::ClusteringError {
    fn from(error: KMeans1dError) -> Self {
        match error {
            KMeans1dError::NotOneDimensional { .. } => Self::NotOneDimensional,
            KMeans1dError::NumericRange(error) => error.into(),
        }
    }
}

impl From<BruteForceError> for ffi::ClusteringError {
    fn from(error: BruteForceError) -> Self {
        match error {
            BruteForceError::TooManyPoints { .. } => Self::TooManyPoints,
            BruteForceError::NumericRange(error) => error.into(),
        }
    }
}

impl From<DissimilarityError> for ffi::ClusteringError {
    fn from(error: DissimilarityError) -> Self {
        match error {
            DissimilarityError::NoObjects => Self::NoObjects,
            DissimilarityError::LengthMismatch { .. } => Self::EntryCount,
            DissimilarityError::NotFinite { .. } => Self::NonFiniteEntry,
            DissimilarityError::NonZeroDiagonal { .. } => Self::NonZeroDiagonal,
            DissimilarityError::Negative { .. } => Self::NegativeEntry,
            DissimilarityError::Asymmetric { .. } => Self::Asymmetric,
            // Only matrices built from points refuse these, and the bridge builds none.
            DissimilarityError::TooLarge { .. } | DissimilarityError::DistanceOutOfRange { .. } => Self::CostOutOfRange,
        }
    }
}

impl From<kmedoids::InstanceError> for ffi::ClusteringError {
    fn from(error: kmedoids::InstanceError) -> Self {
        match error {
            kmedoids::InstanceError::NoClusters => Self::NoClusters,
            kmedoids::InstanceError::MoreClustersThanObjects { .. } => Self::TooManyClusters,
            kmedoids::InstanceError::CostOutOfRange => Self::CostOutOfRange,
        }
    }
}

impl From<kcenter::InstanceError> for ffi::ClusteringError {
    fn from(error: kcenter::InstanceError) -> Self {
        match error {
            kcenter::InstanceError::NoClusters => Self::NoClusters,
            kcenter::InstanceError::MoreClustersThanObjects { .. } => Self::TooManyClusters,
        }
    }
}

impl From<StartOutOfRange> for ffi::ClusteringError {
    fn from(_: StartOutOfRange) -> Self {
        Self::StartOutOfRange
    }
}

impl From<dbscan::InstanceError> for ffi::ClusteringError {
    fn from(error: dbscan::InstanceError) -> Self {
        match error {
            dbscan::InstanceError::InvalidEps => Self::InvalidEps,
            dbscan::InstanceError::NoMinPoints => Self::NoMinPoints,
        }
    }
}

impl From<dbscan::PlaneInstanceError> for ffi::ClusteringError {
    fn from(error: dbscan::PlaneInstanceError) -> Self {
        match error {
            dbscan::PlaneInstanceError::Parameter(error) => error.into(),
            dbscan::PlaneInstanceError::NotPlanar { .. } => Self::NotPlanar,
            dbscan::PlaneInstanceError::CoordinateOutOfRange { .. } => Self::CoordinateOutOfRange,
        }
    }
}

impl From<linkage::InstanceError> for ffi::ClusteringError {
    fn from(error: linkage::InstanceError) -> Self {
        match error {
            linkage::InstanceError::NotSquaredEuclidean => {
                unreachable!("the bridge declares a matrix squared Euclidean for Ward linkage")
            }
            linkage::InstanceError::CostOutOfRange => Self::CostOutOfRange,
        }
    }
}

impl From<ReadError> for ffi::ReadError {
    fn from(error: ReadError) -> Self {
        match error.kind {
            ReadErrorKind::Layout { .. } => Self::Layout,
            ReadErrorKind::Empty => Self::NoPoints,
            ReadErrorKind::RaggedRow { .. } => Self::RaggedRow,
        }
    }
}

/// Returns the solution of a solve that ran without limits, which always has one.
fn solution<C: Cost + Copy, A, W>(report: Report<C, A, W>) -> Solution<C, A> {
    match report.outcome {
        Outcome::Optimal { solution, .. } | Outcome::Feasible { solution, .. } => solution,
        Outcome::Infeasible | Outcome::Unknown { .. } => {
            unreachable!("a clustering solve without limits always finds a solution")
        }
    }
}

/// Reads a cap on iterations or batches, which must be at least one.
fn read_iteration_cap(cap: u32) -> Result<NonZeroU32, ffi::ClusteringError> {
    NonZeroU32::new(cap).ok_or(ffi::ClusteringError::ZeroIterations)
}

/// Reads a cap on iterations that may be absent, for none.
fn read_optional_iteration_cap(cap: Option<u32>) -> Result<Option<NonZeroU32>, ffi::ClusteringError> {
    cap.map(read_iteration_cap).transpose()
}

impl TryFrom<ffi::MiniBatchOptions> for minibatch::Options {
    type Error = ffi::ClusteringError;

    fn try_from(options: ffi::MiniBatchOptions) -> Result<Self, Self::Error> {
        Ok(Self {
            seeding: options.seeding.into(),
            seed: options.seed,
            batch_size: NonZeroUsize::new(options.batch_size).ok_or(ffi::ClusteringError::ZeroBatchSize)?,
            max_iterations: read_iteration_cap(options.max_iterations)?,
        })
    }
}

/// The report of a k-means solve on coordinates of type `T`.
type KMeansReport<T> = Report<f64, kmeans::Clustering<T>>;

/// A k-means clustering as C++ reads it.
struct KMeansOutcome<T> {
    labels: Vec<usize>,
    centroids: Vec<T>,
    cost: f64,
}

/// Clusters `point_count` points of `dimension` coordinates each, read in place from
/// `coordinates`, into `clusters` clusters with `solve`.
fn solve_kmeans<T: Coordinate>(
    coordinates: &[T],
    point_count: usize,
    dimension: usize,
    clusters: usize,
    solve: impl FnOnce(&kmeans::Instance<'_, T>) -> Result<KMeansReport<T>, ffi::ClusteringError>,
) -> Result<KMeansOutcome<T>, ffi::ClusteringError> {
    let points = PointsView::new(coordinates, point_count, dimension)?;
    let instance = kmeans::Instance::new(points, clusters)?;
    let solved = solution(solve(&instance)?);
    let cost = solved.cost();
    let kmeans::Clustering { labels, centroids } = solved.assignment().clone();
    Ok(KMeansOutcome {
        labels,
        centroids,
        cost,
    })
}

/// A k-medoids clustering as C++ reads it.
struct KMedoidsOutcome<C> {
    medoids: Vec<usize>,
    labels: Vec<usize>,
    cost: C,
}

fn solve_kmedoids<C: Cost + Copy>(
    entries: &[C],
    objects: usize,
    clusters: usize,
    options: fasterpam::Options,
) -> Result<KMedoidsOutcome<C>, ffi::ClusteringError> {
    let matrix = Dissimilarity::from_square(entries, objects)?;
    let instance = kmedoids::Instance::new(&matrix, clusters)?;
    let solved = solution(fasterpam::solve(&instance, options, Limits::default()));
    let cost = solved.cost();
    let kmedoids::Clustering { medoids, labels } = solved.assignment().clone();
    Ok(KMedoidsOutcome { medoids, labels, cost })
}

/// A k-center clustering as C++ reads it, with the lower bound on the optimal radius that
/// a metric certifies.
struct KCenterOutcome<C> {
    centres: Vec<usize>,
    labels: Vec<usize>,
    radius: C,
    lower_bound: Option<C>,
}

fn solve_kcenter<C: HalfUp>(
    entries: &[C],
    objects: usize,
    clusters: usize,
    start: gonzalez::Start,
    is_metric: bool,
) -> Result<KCenterOutcome<C>, ffi::ClusteringError> {
    let mut matrix = Dissimilarity::from_square(entries, objects)?;
    if is_metric {
        matrix = matrix.declare_metric();
    }
    let instance = kcenter::Instance::new(&matrix, clusters)?;
    let report = gonzalez::solve(&instance, gonzalez::Options { start })?;
    let lower_bound = report.outcome.bound();
    let solved = solution(report);
    let radius = solved.cost();
    let kcenter::Clustering { centres, labels } = solved.assignment().clone();
    Ok(KCenterOutcome {
        centres,
        labels,
        radius,
        lower_bound,
    })
}

/// Returns each object's DBSCAN cluster, or -1 for noise.
fn solve_dbscan<C: Cost + Copy>(
    entries: &[C],
    objects: usize,
    eps: C,
    min_points: usize,
) -> Result<Vec<i64>, ffi::ClusteringError> {
    let matrix = Dissimilarity::from_square(entries, objects)?;
    let instance = dbscan::Instance::new(&matrix, eps, min_points)?;
    Ok(dbscan_labels(solution(dbscan::solve(&instance)).assignment()))
}

/// Returns each point's DBSCAN cluster, or -1 for noise, for `point_count` points in the
/// plane read in place from `coordinates`, found through an R-tree.
fn solve_dbscan_plane<T: Coordinate>(
    coordinates: &[T],
    point_count: usize,
    dimension: usize,
    eps: f64,
    min_points: usize,
) -> Result<Vec<i64>, ffi::ClusteringError> {
    let points = PointsView::new(coordinates, point_count, dimension)?;
    let instance = dbscan::PlaneInstance::new(points, eps, min_points)?;
    Ok(dbscan_labels(solution(dbscan::solve_plane(&instance)).assignment()))
}

/// Returns each object's DBSCAN cluster, or -1 for noise.
fn dbscan_labels(clustering: &dbscan::Clustering) -> Vec<i64> {
    let labels = clustering.labels.iter();
    labels.map(|label| label.map_or(-1, |label| label as i64)).collect()
}

/// The merges of a dendrogram as C++ reads them, one entry per merge in each array.
struct Merges<C> {
    firsts: Vec<usize>,
    seconds: Vec<usize>,
    heights: Vec<C>,
    sizes: Vec<usize>,
}

fn solve_linkage<C: Height>(instance: &linkage::Instance<'_, C>) -> Merges<C> {
    let solved = solution(linkage::solve(instance));
    let merges = &solved.assignment().merges;
    Merges {
        firsts: merges.iter().map(|merge| merge.first).collect(),
        seconds: merges.iter().map(|merge| merge.second).collect(),
        heights: merges.iter().map(|merge| merge.height).collect(),
        sizes: merges.iter().map(|merge| merge.size).collect(),
    }
}

fn solve_int64_linkage(
    entries: &[i64],
    objects: usize,
    method: linkage::Method,
) -> Result<Merges<i64>, ffi::ClusteringError> {
    let matrix = Dissimilarity::from_square(entries, objects)?;
    let instance = match method {
        linkage::Method::Single => linkage::Instance::single(&matrix)?,
        linkage::Method::Complete => linkage::Instance::complete(&matrix)?,
        linkage::Method::Average | linkage::Method::Ward => {
            return Err(ffi::ClusteringError::MethodNeedsFloat64);
        }
    };
    Ok(solve_linkage(&instance))
}

fn solve_float64_linkage(
    entries: &[f64],
    objects: usize,
    method: linkage::Method,
) -> Result<Merges<f64>, ffi::ClusteringError> {
    let mut matrix = Dissimilarity::from_square(entries, objects)?;
    if method == linkage::Method::Ward {
        matrix = matrix.declare_squared_euclidean();
    }
    Ok(solve_linkage(&linkage::Instance::new(&matrix, method)?))
}

#[diplomat::bridge]
#[allow(
    clippy::needless_lifetimes,
    reason = "Diplomat requires named lifetimes on borrowed returns"
)]
#[diplomat::abi_rename = "campion_clustering_{0}"]
#[diplomat::attr(auto, namespace = "clustering")]
pub mod ffi {
    // Diplomat would take the solver modules, imported by name, for duplicates of the
    // free functions below.
    use campion_clustering as solvers;
    use campion_core::Limits;

    use super::{
        KCenterOutcome, KMeansOutcome, KMedoidsOutcome, Merges, read_optional_iteration_cap, solve_dbscan,
        solve_dbscan_plane, solve_float64_linkage, solve_int64_linkage, solve_kcenter, solve_kmeans, solve_kmedoids,
    };
    use crate::guarded;

    /// Why a clustering solve refused its input.
    pub enum ClusteringError {
        /// The point count is zero.
        NoPoints,
        /// The dimension is zero.
        NoDimensions,
        /// The coordinate span does not hold point count × dimension coordinates.
        CoordinateCount,
        /// A coordinate is NaN or infinite.
        NonFiniteCoordinate,
        /// The number of clusters is zero.
        NoClusters,
        /// The number of clusters is above the number of points or objects.
        TooManyClusters,
        /// The number of initial centres differs from the number of clusters.
        CentreCount,
        /// An initial centre is not below the point count.
        CentreOutOfRange,
        /// An initial centre appears twice.
        RepeatedCentre,
        /// A mini-batch size is zero.
        ZeroBatchSize,
        /// A cap on iterations or batches is zero.
        ZeroIterations,
        /// The points are too far apart for the arithmetic to stay finite.
        NumericRange,
        /// Exact k-means takes points in one dimension only.
        NotOneDimensional,
        /// Brute force takes at most 12 points.
        TooManyPoints,
        /// The object count of a matrix is zero.
        NoObjects,
        /// The entry span does not hold n × n entries.
        EntryCount,
        /// A `double` entry is NaN or infinite.
        NonFiniteEntry,
        /// An entry on the diagonal is not zero.
        NonZeroDiagonal,
        /// An entry is negative.
        NegativeEntry,
        /// An entry below the diagonal differs from its mirror above it.
        Asymmetric,
        /// The entries are too large for the cost type to hold every clustering's cost,
        /// or the sums of a linkage.
        CostOutOfRange,
        /// The start object of k-center is not below the object count.
        StartOutOfRange,
        /// DBSCAN's `eps` is NaN or negative.
        InvalidEps,
        /// DBSCAN's `min_points` is zero.
        NoMinPoints,
        /// Average and Ward linkage divide, so they take `double` entries only.
        MethodNeedsFloat64,
        /// DBSCAN in the plane takes points in two dimensions only.
        NotPlanar,
        /// A coordinate of a point in the plane is nonzero and of a magnitude below
        /// 2^−480 or above 2^480, outside the range that the R-tree answers exactly.
        CoordinateOutOfRange,
        /// Campion panicked, which is a bug.
        Panic,
    }

    /// Why a points file could not be read.
    pub enum ReadError {
        /// A line is not a point of numbers separated by spaces or tabs, or a number is
        /// not finite.
        Layout,
        /// The file holds no point.
        NoPoints,
        /// A point has another number of coordinates than the first.
        RaggedRow,
        /// Campion panicked, which is a bug.
        Panic,
    }

    /// How the k-means solves choose their initial centres.
    #[diplomat::enum_convert(solvers::kmeans::seeding::Seeding)]
    pub enum Seeding {
        /// k points uniformly at random, without replacement.
        Uniform,
        /// k-means++: the first centre uniformly at random, and each further one with a
        /// chance proportional to its squared distance to the nearest centre so far.
        KMeansPlusPlus,
        /// Greedy k-means++, as in scikit-learn: at each step after the first, 2 + ⌊ln k⌋
        /// candidates drawn as by k-means++, keeping the one that leaves the least total
        /// squared distance.
        GreedyKMeansPlusPlus,
    }

    /// The configuration of mini-batch k-means: the seeding and its seed, which also
    /// draws the batches, the number of points each batch draws, and the number of
    /// training batches. Both numbers must be at least one.
    pub struct MiniBatchOptions {
        pub seeding: Seeding,
        pub seed: u64,
        pub batch_size: usize,
        pub max_iterations: u32,
    }

    /// How FasterPAM chooses its initial medoids.
    #[diplomat::enum_convert(solvers::kmedoids::Initialisation)]
    pub enum Initialisation {
        /// BUILD, which ignores the seed.
        Build,
        /// k objects uniformly at random, without replacement.
        Random,
    }

    /// How a linkage measures the dissimilarity of two clusters.
    #[diplomat::enum_convert(solvers::linkage::Method)]
    pub enum LinkageMethod {
        /// The least dissimilarity between the clusters' objects.
        Single,
        /// The largest dissimilarity between the clusters' objects.
        Complete,
        /// The mean dissimilarity between the clusters' objects.
        Average,
        /// sqrt(2·ΔSSE), over entries that are squared Euclidean distances.
        Ward,
    }

    /// The points of a points file: one point per line, its coordinates separated by
    /// spaces or tabs, as Fränti's clustering benchmark files hold them.
    #[diplomat::opaque]
    pub struct Points(solvers::Points<f64>);

    impl Points {
        /// Reads a points file from its bytes.
        pub fn read(input: &[u8]) -> Result<Box<Points>, ReadError> {
            guarded(ReadError::Panic, || {
                Ok(Box::new(Points(solvers::formats::read_points(input)?)))
            })
        }

        /// The coordinates, point by point, `dimension` per point.
        pub fn coordinates<'a>(&'a self) -> &'a [f64] {
            self.0.view().coordinates()
        }

        pub fn point_count(&self) -> usize {
            self.0.view().point_count()
        }

        pub fn dimension(&self) -> usize {
            self.0.view().dimension()
        }
    }

    /// A dendrogram of n objects: n - 1 merges in order of height, in SciPy's
    /// linkage-matrix convention. Merge i joins the clusters `firsts()[i]` and
    /// `seconds()[i]`, at the linkage `heights()[i]`, into cluster n + i of `sizes()[i]`
    /// objects. Clusters below n are the objects themselves.
    #[diplomat::opaque]
    pub struct Int64Dendrogram(Merges<i64>);

    impl Int64Dendrogram {
        pub fn firsts<'a>(&'a self) -> &'a [usize] {
            &self.0.firsts
        }

        pub fn seconds<'a>(&'a self) -> &'a [usize] {
            &self.0.seconds
        }

        pub fn heights<'a>(&'a self) -> &'a [i64] {
            &self.0.heights
        }

        pub fn sizes<'a>(&'a self) -> &'a [usize] {
            &self.0.sizes
        }
    }

    /// A dendrogram, as `Int64Dendrogram` holds one, with `double` heights.
    #[diplomat::opaque]
    pub struct Float64Dendrogram(Merges<f64>);

    impl Float64Dendrogram {
        pub fn firsts<'a>(&'a self) -> &'a [usize] {
            &self.0.firsts
        }

        pub fn seconds<'a>(&'a self) -> &'a [usize] {
            &self.0.seconds
        }

        pub fn heights<'a>(&'a self) -> &'a [f64] {
            &self.0.heights
        }

        pub fn sizes<'a>(&'a self) -> &'a [usize] {
            &self.0.sizes
        }
    }

    /// Builds the dendrogram of single or complete linkage of an `objects` × `objects`
    /// matrix of `int64_t` entries, row-major. Average and Ward linkage are
    /// `MethodNeedsFloat64`.
    #[diplomat::attr(cpp, rename = "linkage")]
    pub fn linkage_int64(
        entries: &[i64],
        objects: usize,
        method: LinkageMethod,
    ) -> Result<Box<Int64Dendrogram>, ClusteringError> {
        guarded(ClusteringError::Panic, || {
            Ok(Box::new(Int64Dendrogram(solve_int64_linkage(
                entries,
                objects,
                method.into(),
            )?)))
        })
    }

    /// Builds the dendrogram of a linkage of an `objects` × `objects` matrix of `double`
    /// entries, row-major. Ward linkage takes the entries as squared Euclidean distances.
    #[diplomat::attr(cpp, rename = "linkage")]
    pub fn linkage_float64(
        entries: &[f64],
        objects: usize,
        method: LinkageMethod,
    ) -> Result<Box<Float64Dendrogram>, ClusteringError> {
        guarded(ClusteringError::Panic, || {
            Ok(Box::new(Float64Dendrogram(solve_float64_linkage(
                entries,
                objects,
                method.into(),
            )?)))
        })
    }

    /// Each object's DBSCAN cluster, or -1 for noise.
    #[diplomat::opaque]
    pub struct DbscanClustering(Vec<i64>);

    impl DbscanClustering {
        pub fn labels<'a>(&'a self) -> &'a [i64] {
            &self.0
        }
    }

    /// Clusters `point_count` points in the plane, `coordinates` point by point, with
    /// DBSCAN through an R-tree, without a matrix. It gives the labels that `dbscan`
    /// gives over the points' Euclidean distances, computed in `double`. `dimension`
    /// must be two, and `eps` is the Euclidean radius.
    #[diplomat::attr(cpp, rename = "dbscan_plane")]
    pub fn dbscan_plane_float32(
        coordinates: &[f32],
        point_count: usize,
        dimension: usize,
        eps: f64,
        min_points: usize,
    ) -> Result<Box<DbscanClustering>, ClusteringError> {
        guarded(ClusteringError::Panic, || {
            let labels = solve_dbscan_plane(coordinates, point_count, dimension, eps, min_points)?;
            Ok(Box::new(DbscanClustering(labels)))
        })
    }

    /// Clusters points in the plane as the `float` overload does.
    #[diplomat::attr(cpp, rename = "dbscan_plane")]
    pub fn dbscan_plane_float64(
        coordinates: &[f64],
        point_count: usize,
        dimension: usize,
        eps: f64,
        min_points: usize,
    ) -> Result<Box<DbscanClustering>, ClusteringError> {
        guarded(ClusteringError::Panic, || {
            let labels = solve_dbscan_plane(coordinates, point_count, dimension, eps, min_points)?;
            Ok(Box::new(DbscanClustering(labels)))
        })
    }

    #[diplomat::macro_rules]
    macro_rules! bind_kmeans {
        (
            $coordinate:ty,
            $clustering:ident,
            $lloyd:ident,
            $lloyd_from:ident,
            $hamerly:ident,
            $hamerly_from:ident,
            $minibatch:ident,
            $kmeans_1d:ident,
            $brute_force:ident
        ) => {
            /// A k-means clustering: each point's cluster, the trained centroids, k rows of
            /// d coordinates in the points' type, and the partition SSE of the labels. The
            /// centroids of mini-batch k-means are not the means of the clusters.
            #[diplomat::opaque]
            pub struct $clustering(KMeansOutcome<$coordinate>);

            impl $clustering {
                pub fn labels<'a>(&'a self) -> &'a [usize] {
                    &self.0.labels
                }

                pub fn centroids<'a>(&'a self) -> &'a [$coordinate] {
                    &self.0.centroids
                }

                pub fn cost(&self) -> f64 {
                    self.0.cost
                }
            }

            /// Clusters `point_count` points of `dimension` coordinates each, `coordinates`
            /// point by point, into `clusters` clusters with Lloyd's algorithm, after
            /// `seeding` from `seed`. It runs until no point moves, or for at most
            /// `max_iterations` iterations.
            #[diplomat::attr(cpp, rename = "lloyd")]
            pub fn $lloyd(
                coordinates: &[$coordinate],
                point_count: usize,
                dimension: usize,
                clusters: usize,
                seeding: Seeding,
                seed: u64,
                max_iterations: Option<u32>,
            ) -> Result<Box<$clustering>, ClusteringError> {
                guarded(ClusteringError::Panic, || {
                    let options = solvers::lloyd::Options {
                        seeding: seeding.into(),
                        seed,
                        max_iterations: read_optional_iteration_cap(max_iterations)?,
                    };
                    let clustering = solve_kmeans(coordinates, point_count, dimension, clusters, |instance| {
                        Ok(solvers::lloyd::solve(instance, options, Limits::default())?)
                    })?;
                    Ok(Box::new($clustering(clustering)))
                })
            }

            /// Clusters the points as `lloyd` does, but from `initial_centres`, the indices
            /// of `clusters` distinct points, instead of seeding.
            #[diplomat::attr(cpp, rename = "lloyd_from")]
            pub fn $lloyd_from(
                coordinates: &[$coordinate],
                point_count: usize,
                dimension: usize,
                clusters: usize,
                initial_centres: &[usize],
                max_iterations: Option<u32>,
            ) -> Result<Box<$clustering>, ClusteringError> {
                guarded(ClusteringError::Panic, || {
                    let max_iterations = read_optional_iteration_cap(max_iterations)?;
                    let clustering = solve_kmeans(coordinates, point_count, dimension, clusters, |instance| {
                        let centres = solvers::kmeans::seeding::Centres::new(instance, initial_centres.to_vec())?;
                        Ok(solvers::lloyd::solve_from(
                            instance,
                            &centres,
                            max_iterations,
                            Limits::default(),
                        )?)
                    })?;
                    Ok(Box::new($clustering(clustering)))
                })
            }

            /// Clusters the points as `lloyd` does, with Hamerly's algorithm, which gives
            /// the same iterates with fewer distance computations.
            #[diplomat::attr(cpp, rename = "hamerly")]
            pub fn $hamerly(
                coordinates: &[$coordinate],
                point_count: usize,
                dimension: usize,
                clusters: usize,
                seeding: Seeding,
                seed: u64,
                max_iterations: Option<u32>,
            ) -> Result<Box<$clustering>, ClusteringError> {
                guarded(ClusteringError::Panic, || {
                    let options = solvers::lloyd::Options {
                        seeding: seeding.into(),
                        seed,
                        max_iterations: read_optional_iteration_cap(max_iterations)?,
                    };
                    let clustering = solve_kmeans(coordinates, point_count, dimension, clusters, |instance| {
                        Ok(solvers::hamerly::solve(instance, options, Limits::default())?)
                    })?;
                    Ok(Box::new($clustering(clustering)))
                })
            }

            /// Clusters the points as `lloyd_from` does, with Hamerly's algorithm.
            #[diplomat::attr(cpp, rename = "hamerly_from")]
            pub fn $hamerly_from(
                coordinates: &[$coordinate],
                point_count: usize,
                dimension: usize,
                clusters: usize,
                initial_centres: &[usize],
                max_iterations: Option<u32>,
            ) -> Result<Box<$clustering>, ClusteringError> {
                guarded(ClusteringError::Panic, || {
                    let max_iterations = read_optional_iteration_cap(max_iterations)?;
                    let clustering = solve_kmeans(coordinates, point_count, dimension, clusters, |instance| {
                        let centres = solvers::kmeans::seeding::Centres::new(instance, initial_centres.to_vec())?;
                        Ok(solvers::hamerly::solve_from(
                            instance,
                            &centres,
                            max_iterations,
                            Limits::default(),
                        )?)
                    })?;
                    Ok(Box::new($clustering(clustering)))
                })
            }

            /// Clusters the points as `lloyd` takes them with Sculley's mini-batch k-means,
            /// configured by `options`, then labels every point by its nearest trained
            /// centroid in one more pass.
            #[diplomat::attr(cpp, rename = "minibatch")]
            pub fn $minibatch(
                coordinates: &[$coordinate],
                point_count: usize,
                dimension: usize,
                clusters: usize,
                options: MiniBatchOptions,
            ) -> Result<Box<$clustering>, ClusteringError> {
                guarded(ClusteringError::Panic, || {
                    let options = solvers::minibatch::Options::try_from(options)?;
                    let clustering = solve_kmeans(coordinates, point_count, dimension, clusters, |instance| {
                        Ok(solvers::minibatch::solve(instance, options, Limits::default())?.report)
                    })?;
                    Ok(Box::new($clustering(clustering)))
                })
            }

            /// Clusters points in one dimension optimally by dynamic programming.
            #[diplomat::attr(cpp, rename = "kmeans_1d")]
            pub fn $kmeans_1d(
                coordinates: &[$coordinate],
                point_count: usize,
                dimension: usize,
                clusters: usize,
            ) -> Result<Box<$clustering>, ClusteringError> {
                guarded(ClusteringError::Panic, || {
                    let clustering = solve_kmeans(coordinates, point_count, dimension, clusters, |instance| {
                        Ok(solvers::kmeans_1d::solve(instance, Limits::default())?)
                    })?;
                    Ok(Box::new($clustering(clustering)))
                })
            }

            /// Clusters at most 12 points optimally by trying every partition.
            #[diplomat::attr(cpp, rename = "brute_force")]
            pub fn $brute_force(
                coordinates: &[$coordinate],
                point_count: usize,
                dimension: usize,
                clusters: usize,
            ) -> Result<Box<$clustering>, ClusteringError> {
                guarded(ClusteringError::Panic, || {
                    let clustering = solve_kmeans(coordinates, point_count, dimension, clusters, |instance| {
                        Ok(solvers::brute_force::solve(instance, Limits::default())?)
                    })?;
                    Ok(Box::new($clustering(clustering)))
                })
            }
        };
    }

    #[diplomat::macro_rules]
    macro_rules! bind_dissimilarity {
        (
            $cost:ty,
            $kmedoids_clustering:ident,
            $kcenter_clustering:ident,
            $kmedoids:ident,
            $kcenter:ident,
            $kcenter_random:ident,
            $dbscan:ident
        ) => {
            /// A k-medoids clustering: the medoids, each object's cluster as a position
            /// among them, and the sum of each object's dissimilarity to its medoid.
            #[diplomat::opaque]
            pub struct $kmedoids_clustering(KMedoidsOutcome<$cost>);

            impl $kmedoids_clustering {
                pub fn medoids<'a>(&'a self) -> &'a [usize] {
                    &self.0.medoids
                }

                pub fn labels<'a>(&'a self) -> &'a [usize] {
                    &self.0.labels
                }

                pub fn cost(&self) -> $cost {
                    self.0.cost
                }
            }

            /// A k-center clustering: the centres, each object's cluster as a position
            /// among them, the radius, and the lower bound on the optimal radius that a
            /// metric certifies.
            #[diplomat::opaque]
            pub struct $kcenter_clustering(KCenterOutcome<$cost>);

            impl $kcenter_clustering {
                pub fn centres<'a>(&'a self) -> &'a [usize] {
                    &self.0.centres
                }

                pub fn labels<'a>(&'a self) -> &'a [usize] {
                    &self.0.labels
                }

                /// The largest dissimilarity of an object to its centre.
                pub fn radius(&self) -> $cost {
                    self.0.radius
                }

                /// The lower bound on the optimal radius, or none if the matrix is not
                /// declared a metric or every object is a centre.
                pub fn lower_bound(&self) -> Option<$cost> {
                    self.0.lower_bound
                }
            }

            /// Clusters the objects of an `objects` × `objects` matrix of `entries`,
            /// row-major, into `clusters` clusters with FasterPAM, from `initialisation`
            /// and `seed`. It runs until no swap lowers the cost, or for at most
            /// `max_iterations` passes.
            #[diplomat::attr(cpp, rename = "kmedoids")]
            pub fn $kmedoids(
                entries: &[$cost],
                objects: usize,
                clusters: usize,
                initialisation: Initialisation,
                seed: u64,
                max_iterations: Option<u32>,
            ) -> Result<Box<$kmedoids_clustering>, ClusteringError> {
                guarded(ClusteringError::Panic, || {
                    let options = solvers::fasterpam::Options {
                        initialisation: initialisation.into(),
                        seed,
                        max_iterations: read_optional_iteration_cap(max_iterations)?,
                    };
                    let clustering = solve_kmedoids(entries, objects, clusters, options)?;
                    Ok(Box::new($kmedoids_clustering(clustering)))
                })
            }

            /// Clusters the objects of a matrix, as `kmedoids` takes it, into `clusters`
            /// clusters with Gonzalez's farthest-first traversal from the object `start`.
            /// `is_metric` declares that the entries satisfy the triangle inequality,
            /// which certifies the lower bound.
            #[diplomat::attr(cpp, rename = "kcenter")]
            pub fn $kcenter(
                entries: &[$cost],
                objects: usize,
                clusters: usize,
                start: usize,
                is_metric: bool,
            ) -> Result<Box<$kcenter_clustering>, ClusteringError> {
                guarded(ClusteringError::Panic, || {
                    let start = solvers::gonzalez::Start::Object(start);
                    let clustering = solve_kcenter(entries, objects, clusters, start, is_metric)?;
                    Ok(Box::new($kcenter_clustering(clustering)))
                })
            }

            /// Clusters the objects as `kcenter` does, from an object drawn from `seed`.
            #[diplomat::attr(cpp, rename = "kcenter_random")]
            pub fn $kcenter_random(
                entries: &[$cost],
                objects: usize,
                clusters: usize,
                seed: u64,
                is_metric: bool,
            ) -> Result<Box<$kcenter_clustering>, ClusteringError> {
                guarded(ClusteringError::Panic, || {
                    let start = solvers::gonzalez::Start::Random { seed };
                    let clustering = solve_kcenter(entries, objects, clusters, start, is_metric)?;
                    Ok(Box::new($kcenter_clustering(clustering)))
                })
            }

            /// Clusters the objects of a matrix, as `kmedoids` takes it, with DBSCAN: core
            /// objects have at least `min_points` objects, themselves included, within
            /// `eps`.
            #[diplomat::attr(cpp, rename = "dbscan")]
            pub fn $dbscan(
                entries: &[$cost],
                objects: usize,
                eps: $cost,
                min_points: usize,
            ) -> Result<Box<DbscanClustering>, ClusteringError> {
                guarded(ClusteringError::Panic, || {
                    let labels = solve_dbscan(entries, objects, eps, min_points)?;
                    Ok(Box::new(DbscanClustering(labels)))
                })
            }
        };
    }

    bind_kmeans!(
        f32,
        Float32KMeansClustering,
        lloyd_float32,
        lloyd_from_float32,
        hamerly_float32,
        hamerly_from_float32,
        minibatch_float32,
        kmeans_1d_float32,
        brute_force_float32
    );
    bind_kmeans!(
        f64,
        Float64KMeansClustering,
        lloyd_float64,
        lloyd_from_float64,
        hamerly_float64,
        hamerly_from_float64,
        minibatch_float64,
        kmeans_1d_float64,
        brute_force_float64
    );
    bind_dissimilarity!(
        i64,
        Int64KMedoidsClustering,
        Int64KCenterClustering,
        kmedoids_int64,
        kcenter_int64,
        kcenter_random_int64,
        dbscan_int64
    );
    bind_dissimilarity!(
        f64,
        Float64KMedoidsClustering,
        Float64KCenterClustering,
        kmedoids_float64,
        kcenter_float64,
        kcenter_random_float64,
        dbscan_float64
    );
}
