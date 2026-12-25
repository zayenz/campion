//! The `campion-runner` adapters of this crate, behind the `runner` feature.
//!
//! ```no_run
//! use std::path::Path;
//!
//! use campion_clustering::lloyd;
//! use campion_clustering::runner::Lloyd;
//! use campion_core::Limits;
//!
//! let options = lloyd::Options { seed: 1, ..lloyd::Options::default() };
//! let adapter = Lloyd { clusters: 15, options, rows: None, initial_centres: None };
//! let record = campion_runner::run(&adapter, Path::new("s1.points"), Limits::default())?;
//! println!("{:?}", record.status);
//! # Ok::<(), campion_runner::RunError>(())
//! ```
//!
//! [`Lloyd`] runs [`lloyd::solve`], [`Hamerly`] runs [`hamerly::solve`], [`MiniBatch`]
//! runs [`minibatch::solve`], [`KMeans1d`] runs [`kmeans_1d::solve`] and [`BruteForce`]
//! runs the oracle, [`brute_force::solve`].
//!
//! Each reads a [file](crate::formats) by its extension into a [`PointSet`]: `.fvecs`,
//! `.bvecs` and `.fbin` as `f32` points, and any other extension as a points file of
//! `f64` points; instances use `.points`. An adapter's `rows`, if set, keeps only the
//! first that many points, so a benchmark can use a subset of a large file, and a file
//! with fewer points is a failed read with [`TooFewRows`].
//!
//! The number of clusters is not part of the file, so each adapter holds it, and the
//! record's solver configuration shows it as `clusters`, and the rows as `rows`, or
//! `all` without a limit. The configurations of Lloyd and Hamerly
//! also hold their `seeding`, by its [name](crate::kmeans::seeding), and their
//! `max_iterations`, or `none` for no cap, and the record's seed is their seed. With
//! `initial_centres`, Lloyd and Hamerly start from those points instead of seeding: the
//! configuration holds them as `initial_centres`, their indices separated by spaces, in
//! place of the `seeding`, and the record has no seed.
//! Mini-batch's configuration holds its `seeding`, `batch_size` and `max_iterations`,
//! and the record's seed is its seed.
//!
//! With the `experimental` feature, `EMeans` runs `experimental::e_means::solve`, as
//! `clustering.e_means`. Its configuration holds its `seeding`, `epochs`, and its
//! `batch_size` and `peak_step`, each a value or `auto` for the scaling laws, and the
//! record's seed is its seed.
//!
//! The certificate is a [`KMeansCertificate`]: each point's label, counted from zero,
//! and the centroids. Mini-batch's is a [`MiniBatchCertificate`], which adds the work
//! of its training batches and of its final assignment pass. e-means's is an
//! `EMeansCertificate`, which adds its planned schedule as well. The cost is the partition
//! SSE, which the [checker](crate::kmeans) recomputes from the labels. Every adapter
//! honours `Limits.time` and `Limits.nodes` in the unit its solver names: an iteration
//! for Lloyd and Hamerly, a training batch for mini-batch and e-means, a row of the
//! programme for k-means 1-D and a partition for brute force. More clusters than points, more points than brute force takes, points in
//! more than one dimension for the exact one-dimensional solver, or arithmetic out of
//! range is an error, which the runner reports as a failed solve.
//!
//! # k-medoids
//!
//! [`FasterPamPmed`] and [`FasterPamPoints`] both run [`fasterpam::solve`], as
//! `clustering.fasterpam`. [`FasterPamPmed`] reads an OR-Library p-median file, which
//! must have the extension `.pmed`, as an `i64` [dissimilarity](crate::formats) matrix,
//! and takes k from the file's p unless it holds a k of its own. [`FasterPamPoints`]
//! reads a points or vector file as the k-means adapters do and solves over the matrix
//! of `f64` Euclidean distances between the points. Their configuration holds the
//! `clusters`, or `file` for the file's p, the `initialisation` by its
//! [name](crate::kmedoids::Initialisation), and `max_iterations`, the pass cap, or
//! `none`. The record's seed is the seed of a random initialisation, and absent for
//! BUILD. Both honour `Limits.time` and `Limits.nodes`, which counts passes. The
//! certificate is the [`kmedoids::Clustering`]: the medoids as object indices and each
//! object's label as a position among them, both counted from zero. More clusters than
//! objects, or dissimilarities too large for the cost type, is a failed solve.
//!
//! # k-center
//!
//! [`GonzalezPmed`] and [`GonzalezPoints`] both run [`gonzalez::solve`], as
//! `clustering.gonzalez`, and read their files as [`FasterPamPmed`] and
//! [`FasterPamPoints`] do. Their configuration holds the `clusters`, or `file` for the
//! file's p, and the `start`: the first centre's object index, or `random` for one drawn
//! from the record's seed, which is absent otherwise. The certificate is the
//! [`kcenter::Clustering`]: the centres as object indices and each object's label as a
//! position among them. A p-median file's matrix and Euclidean distances are metrics,
//! so the record holds a lower bound with its [`kcenter::Separation`] as the witness,
//! unless k is the number of objects. The traversal runs to completion: a time limit
//! does not stop it, and the runner refuses a node limit. More clusters
//! than objects, or a start object out of range, is a failed solve.
//!
//! # DBSCAN
//!
//! [`Dbscan`] runs DBSCAN, as `clustering.dbscan`, on an OR-Library p-median file with
//! the extension `.pmed`, read as an `i64` matrix whose p it ignores, or on a points or
//! vector file. It runs [`dbscan::solve_plane`] on points in two dimensions, finding
//! neighbourhoods with an R-tree, and [`dbscan::solve`] on the matrix of `f64` Euclidean
//! distances between points in any other dimension; both give the labels of the matrix.
//! On an `i64` matrix, `eps` counts as its floor, which keeps the same neighbours. The configuration holds `eps` and `min_points`. The certificate is the
//! [`dbscan::Clustering`]: each object's cluster, counted from zero, or `null` for noise.
//! The cost is the number of noise objects, a summary of the result, so the adapter
//! declares the [`CostRole::Summary`] role and the record shows a feasible outcome
//! without a bound. DBSCAN runs to completion: a time limit does not
//! stop it, and the runner refuses a node limit. An `eps` that is NaN or
//! negative, or a `min_points` of zero, is a failed solve.
//!
//! # Linkage
//!
//! [`Linkage`] runs [`linkage::solve`], as `clustering.linkage`, on a points or vector
//! file, read as the matrix of `f64` squared Euclidean distances between its points for
//! Ward linkage and of Euclidean distances for the other methods. It refuses p-median
//! files. The configuration holds the `method`, by its [name](crate::linkage::Method),
//! and `clusters`, the number of flat clusters to cut the dendrogram into, or `none`.
//! The certificate is a [`LinkageCertificate`]: the dendrogram's merges in SciPy's
//! linkage-matrix convention and, with a number of clusters, each object's cluster in
//! the cut. The cost is the sum of the merge heights, a summary for every method, so
//! the record shows a feasible outcome without a bound. Linkage runs to completion: a time limit does not stop it, and the runner refuses a node
//! limit. More clusters than points is a failed solve.

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::num::NonZeroUsize;

use campion_core::{Cost, Direction, Limits, Report};
use campion_runner::{Adapter, CostRole, FamilyError, SolverInfo};
use serde::Serialize;

use crate::dissimilarity::{Dissimilarity, Distance};
#[cfg(feature = "experimental")]
use crate::experimental::e_means;
use crate::formats::{self, Pmed};
use crate::kcenter::HalfUp;
use crate::kmeans::seeding::Centres;
use crate::kmeans::{Clustering, FinalPass, Instance};
use crate::linkage::{Dendrogram, Method};
use crate::minibatch::Training;
use crate::points::{Coordinate, Points, PointsView};
use crate::{
    brute_force, dbscan, fasterpam, gonzalez, hamerly, kcenter, kmeans_1d, kmedoids, linkage, lloyd, minibatch,
};

/// Every solver id that the adapters of this module report. Each one needs an
/// entry in `algorithms.toml`, which `crates/campion/tests/registry.rs` checks.
pub const SOLVER_IDS: &[&str] = &[
    "clustering.lloyd",
    "clustering.hamerly",
    "clustering.minibatch",
    #[cfg(feature = "experimental")]
    "clustering.e_means",
    "clustering.kmeans_1d",
    "clustering.brute_force",
    "clustering.fasterpam",
    "clustering.gonzalez",
    "clustering.dbscan",
    "clustering.linkage",
];

/// The points that an adapter reads, with the coordinate type of their file's format.
#[derive(Debug, Clone, PartialEq)]
pub enum PointSet {
    /// Points from a text points file.
    F64(Points<f64>),
    /// Points from an `.fvecs`, `.bvecs` or `.fbin` file.
    F32(Points<f32>),
}

impl PointSet {
    /// Returns the number of coordinates per point.
    fn dimension(&self) -> usize {
        match self {
            Self::F64(points) => points.view().dimension(),
            Self::F32(points) => points.view().dimension(),
        }
    }

    /// Returns the matrix of `f64` `distance` between these points.
    fn matrix(&self, distance: Distance) -> Result<Dissimilarity<f64>, FamilyError> {
        let matrix = match self {
            Self::F64(points) => Dissimilarity::from_points(points.view(), distance)?,
            Self::F32(points) => Dissimilarity::from_points(points.view(), distance)?,
        };
        Ok(matrix)
    }

    /// Runs `solver` on these points, whatever their coordinate type.
    fn solve_with<S: PointsSolver>(
        &self,
        solver: &S,
        limits: Limits,
    ) -> Result<Report<f64, S::Certificate>, FamilyError> {
        match self {
            Self::F64(points) => solver.solve_points(points.view(), limits),
            Self::F32(points) => solver.solve_points(points.view(), limits),
        }
    }
}

/// A file holds `available` points, fewer than the `requested` rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TooFewRows {
    /// The rows that the adapter asked for.
    pub requested: usize,
    /// The points in the file.
    pub available: usize,
}

impl Display for TooFewRows {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "the file holds {} points, fewer than the {} rows asked for",
            self.available, self.requested
        )
    }
}

impl Error for TooFewRows {}

/// Reads `bytes`, whose extension is `format`, as the [module documentation](self)
/// describes, and keeps the first `rows` points.
fn read_point_set(format: &str, bytes: &[u8], rows: Option<NonZeroUsize>) -> Result<PointSet, FamilyError> {
    Ok(match format {
        "fvecs" => PointSet::F32(first_rows(formats::read_fvecs(bytes, rows)?, rows)?),
        "bvecs" => PointSet::F32(first_rows(formats::read_bvecs(bytes, rows)?, rows)?),
        "fbin" => PointSet::F32(first_rows(formats::read_fbin(bytes, rows)?, rows)?),
        _ => PointSet::F64(first_rows(formats::read_points(bytes)?, rows)?),
    })
}

/// Returns the first `rows` of `points`, or all of them without `rows`.
fn first_rows<T: Coordinate>(points: Points<T>, rows: Option<NonZeroUsize>) -> Result<Points<T>, TooFewRows> {
    let view = points.view();
    let Some(requested) = rows.map(NonZeroUsize::get) else {
        return Ok(points);
    };
    match requested.cmp(&view.point_count()) {
        Ordering::Greater => Err(TooFewRows {
            requested,
            available: view.point_count(),
        }),
        Ordering::Equal => Ok(points),
        Ordering::Less => {
            let kept = view.coordinates()[..requested * view.dimension()].to_vec();
            Ok(Points::new(kept, requested, view.dimension()).expect("the first rows of valid points are valid"))
        }
    }
}

/// Returns the `rows` setting of a solver configuration: the limit, or `all`.
fn rows_setting(rows: Option<NonZeroUsize>) -> (String, String) {
    let value = rows.map_or_else(|| "all".to_owned(), |rows| rows.to_string());
    ("rows".to_owned(), value)
}

/// A k-means solver that runs on points of either coordinate type.
trait PointsSolver {
    /// What the record keeps of a solution.
    type Certificate;

    /// Solves k-means on `points` within `limits`.
    fn solve_points<T: Coordinate>(
        &self,
        points: PointsView<'_, T>,
        limits: Limits,
    ) -> Result<Report<f64, Self::Certificate>, FamilyError>;
}

/// A k-means result as a run record holds it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct KMeansCertificate {
    /// The cluster of each point, in `0..k`.
    pub labels: Vec<usize>,
    /// The algorithm's trained centroids, one row of d coordinates per cluster.
    pub centroids: Vec<Vec<f64>>,
}

impl KMeansCertificate {
    /// Splits the flat centroids of `clustering`, of points in `dimension` dimensions,
    /// into one row per cluster.
    fn new<T: Coordinate>(clustering: &Clustering<T>, dimension: usize) -> Self {
        Self {
            labels: clustering.labels.clone(),
            centroids: clustering
                .centroids
                .chunks_exact(dimension)
                .map(|centroid| centroid.iter().map(|&coordinate| coordinate.to_f64()).collect())
                .collect(),
        }
    }
}

/// Runs [`lloyd::solve`] on a points file, or [`lloyd::solve_from`] from initial
/// centres.
#[derive(Debug, Clone, PartialEq)]
pub struct Lloyd {
    /// The number of clusters, k.
    pub clusters: usize,
    /// The points to read from the start of the file, or `None` for all of them.
    pub rows: Option<NonZeroUsize>,
    /// The seeding, seed and iteration cap.
    pub options: lloyd::Options,
    /// The indices of the points to start from, which replace the options' seeding and
    /// seed, or `None` to seed.
    pub initial_centres: Option<Vec<usize>>,
}

impl Adapter for Lloyd {
    type Instance = PointSet;
    type Cost = f64;
    type Assignment = KMeansCertificate;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        iterative_solver(
            "clustering.lloyd",
            self.clusters,
            self.rows,
            self.options,
            self.initial_centres.as_deref(),
        )
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<PointSet, FamilyError> {
        read_point_set(format, bytes, self.rows)
    }

    fn digits(&self, _points: &PointSet) -> u32 {
        0
    }

    /// Accepts a node limit, which caps the completed iterations.
    fn check_limits(&self, _limits: Limits) -> Result<(), String> {
        Ok(())
    }

    fn solve(&self, points: &PointSet, limits: Limits) -> Result<Report<f64, KMeansCertificate>, FamilyError> {
        points.solve_with(self, limits)
    }
}

impl PointsSolver for Lloyd {
    type Certificate = KMeansCertificate;

    fn solve_points<T: Coordinate>(
        &self,
        points: PointsView<'_, T>,
        limits: Limits,
    ) -> Result<Report<f64, KMeansCertificate>, FamilyError> {
        let instance = Instance::new(points, self.clusters)?;
        let report = match &self.initial_centres {
            Some(indices) => {
                let centres = Centres::new(&instance, indices.clone())?;
                lloyd::solve_from(&instance, &centres, self.options.max_iterations, limits)?
            }
            None => lloyd::solve(&instance, self.options, limits)?,
        };
        let dimension = points.dimension();
        Ok(with_certificate(report, |clustering| {
            KMeansCertificate::new(clustering, dimension)
        }))
    }
}

/// Runs [`hamerly::solve`] on a points file, or [`hamerly::solve_from`] from initial
/// centres.
#[derive(Debug, Clone, PartialEq)]
pub struct Hamerly {
    /// The number of clusters, k.
    pub clusters: usize,
    /// The points to read from the start of the file, or `None` for all of them.
    pub rows: Option<NonZeroUsize>,
    /// The seeding, seed and iteration cap.
    pub options: hamerly::Options,
    /// The indices of the points to start from, which replace the options' seeding and
    /// seed, or `None` to seed.
    pub initial_centres: Option<Vec<usize>>,
}

impl Adapter for Hamerly {
    type Instance = PointSet;
    type Cost = f64;
    type Assignment = KMeansCertificate;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        iterative_solver(
            "clustering.hamerly",
            self.clusters,
            self.rows,
            self.options,
            self.initial_centres.as_deref(),
        )
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<PointSet, FamilyError> {
        read_point_set(format, bytes, self.rows)
    }

    fn digits(&self, _points: &PointSet) -> u32 {
        0
    }

    /// Accepts a node limit, which caps the completed iterations.
    fn check_limits(&self, _limits: Limits) -> Result<(), String> {
        Ok(())
    }

    fn solve(&self, points: &PointSet, limits: Limits) -> Result<Report<f64, KMeansCertificate>, FamilyError> {
        points.solve_with(self, limits)
    }
}

impl PointsSolver for Hamerly {
    type Certificate = KMeansCertificate;

    fn solve_points<T: Coordinate>(
        &self,
        points: PointsView<'_, T>,
        limits: Limits,
    ) -> Result<Report<f64, KMeansCertificate>, FamilyError> {
        let instance = Instance::new(points, self.clusters)?;
        let report = match &self.initial_centres {
            Some(indices) => {
                let centres = Centres::new(&instance, indices.clone())?;
                hamerly::solve_from(&instance, &centres, self.options.max_iterations, limits)?
            }
            None => hamerly::solve(&instance, self.options, limits)?,
        };
        let dimension = points.dimension();
        Ok(with_certificate(report, |clustering| {
            KMeansCertificate::new(clustering, dimension)
        }))
    }
}

/// A mini-batch k-means result as a run record holds it: the clustering, with the
/// trained centroids, and the work of training apart from the final assignment pass.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MiniBatchCertificate {
    /// The labels of the final pass and the trained centroids, which the record shows
    /// as the fields of a [`KMeansCertificate`].
    #[serde(flatten)]
    pub clustering: KMeansCertificate,
    /// The training batches completed and the points they drew.
    pub training: Training,
    /// The points that the final pass assigned.
    pub final_pass: FinalPass,
}

impl From<MiniBatchCertificate> for KMeansCertificate {
    /// Keeps the clustering and drops the work.
    fn from(certificate: MiniBatchCertificate) -> Self {
        certificate.clustering
    }
}

/// Runs [`minibatch::solve`] on a points file.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MiniBatch {
    /// The number of clusters, k.
    pub clusters: usize,
    /// The points to read from the start of the file, or `None` for all of them.
    pub rows: Option<NonZeroUsize>,
    /// The seeding, seed, batch size and batch cap.
    pub options: minibatch::Options,
}

impl Adapter for MiniBatch {
    type Instance = PointSet;
    type Cost = f64;
    type Assignment = MiniBatchCertificate;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        SolverInfo {
            id: "clustering.minibatch".to_owned(),
            configuration: BTreeMap::from([
                ("clusters".to_owned(), self.clusters.to_string()),
                rows_setting(self.rows),
                ("seeding".to_owned(), self.options.seeding.to_string()),
                ("batch_size".to_owned(), self.options.batch_size.to_string()),
                ("max_iterations".to_owned(), self.options.max_iterations.to_string()),
            ]),
            seed: Some(self.options.seed),
        }
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<PointSet, FamilyError> {
        read_point_set(format, bytes, self.rows)
    }

    fn digits(&self, _points: &PointSet) -> u32 {
        0
    }

    /// Accepts a node limit, which caps the training batches.
    fn check_limits(&self, _limits: Limits) -> Result<(), String> {
        Ok(())
    }

    fn solve(&self, points: &PointSet, limits: Limits) -> Result<Report<f64, MiniBatchCertificate>, FamilyError> {
        points.solve_with(self, limits)
    }
}

impl PointsSolver for MiniBatch {
    type Certificate = MiniBatchCertificate;

    fn solve_points<T: Coordinate>(
        &self,
        points: PointsView<'_, T>,
        limits: Limits,
    ) -> Result<Report<f64, MiniBatchCertificate>, FamilyError> {
        let instance = Instance::new(points, self.clusters)?;
        let run = minibatch::solve(&instance, self.options, limits)?;
        let dimension = points.dimension();
        Ok(with_certificate(run.report, |clustering| MiniBatchCertificate {
            clustering: KMeansCertificate::new(clustering, dimension),
            training: run.training,
            final_pass: run.final_pass,
        }))
    }
}

/// An e-means result as a run record holds it: the clustering, with the finalised
/// centroids, the planned schedule, and the work of training apart from the final
/// assignment pass.
#[cfg(feature = "experimental")]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EMeansCertificate {
    /// The labels of the final pass and the finalised centroids, which the record shows
    /// as the fields of a [`KMeansCertificate`].
    #[serde(flatten)]
    pub clustering: KMeansCertificate,
    /// The batch size, peak step and number of batches that training planned.
    pub schedule: e_means::Schedule,
    /// The training batches completed, the points they took and those as epochs.
    pub training: e_means::Training,
    /// The points that the final pass assigned.
    pub final_pass: FinalPass,
}

#[cfg(feature = "experimental")]
impl From<EMeansCertificate> for KMeansCertificate {
    /// Keeps the clustering and drops the schedule and the work.
    fn from(certificate: EMeansCertificate) -> Self {
        certificate.clustering
    }
}

/// Runs [`e_means::solve`] on a points file.
#[cfg(feature = "experimental")]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EMeans {
    /// The number of clusters, k.
    pub clusters: usize,
    /// The points to read from the start of the file, or `None` for all of them.
    pub rows: Option<NonZeroUsize>,
    /// The seeding, seed, epoch budget, and batch size and peak step if explicit.
    pub options: e_means::Options,
}

#[cfg(feature = "experimental")]
impl Adapter for EMeans {
    type Instance = PointSet;
    type Cost = f64;
    type Assignment = EMeansCertificate;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        let options = self.options;
        let or_auto = |value: Option<String>| value.unwrap_or_else(|| "auto".to_owned());
        SolverInfo {
            id: "clustering.e_means".to_owned(),
            configuration: BTreeMap::from([
                ("clusters".to_owned(), self.clusters.to_string()),
                rows_setting(self.rows),
                ("seeding".to_owned(), options.seeding.to_string()),
                ("epochs".to_owned(), options.epochs.get().to_string()),
                (
                    "batch_size".to_owned(),
                    or_auto(options.batch_size.map(|size| size.get().to_string())),
                ),
                (
                    "peak_step".to_owned(),
                    or_auto(options.peak_step.map(|step| step.get().to_string())),
                ),
            ]),
            seed: Some(options.seed),
        }
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<PointSet, FamilyError> {
        read_point_set(format, bytes, self.rows)
    }

    fn digits(&self, _points: &PointSet) -> u32 {
        0
    }

    /// Accepts a node limit, which caps the training batches.
    fn check_limits(&self, _limits: Limits) -> Result<(), String> {
        Ok(())
    }

    fn solve(&self, points: &PointSet, limits: Limits) -> Result<Report<f64, EMeansCertificate>, FamilyError> {
        points.solve_with(self, limits)
    }
}

#[cfg(feature = "experimental")]
impl PointsSolver for EMeans {
    type Certificate = EMeansCertificate;

    fn solve_points<T: Coordinate>(
        &self,
        points: PointsView<'_, T>,
        limits: Limits,
    ) -> Result<Report<f64, EMeansCertificate>, FamilyError> {
        let instance = Instance::new(points, self.clusters)?;
        let run = e_means::solve(&instance, self.options, limits)?;
        let dimension = points.dimension();
        Ok(with_certificate(run.report, |clustering| EMeansCertificate {
            clustering: KMeansCertificate::new(clustering, dimension),
            schedule: run.schedule,
            training: run.training,
            final_pass: run.final_pass,
        }))
    }
}

/// Describes the solver `id`, which iterates as Lloyd does, for `clusters` clusters,
/// `rows` and `options`, starting from `initial_centres` if given.
fn iterative_solver(
    id: &str,
    clusters: usize,
    rows: Option<NonZeroUsize>,
    options: lloyd::Options,
    initial_centres: Option<&[usize]>,
) -> SolverInfo {
    let max_iterations = match options.max_iterations {
        Some(cap) => cap.to_string(),
        None => "none".to_owned(),
    };
    let (start, seed) = match initial_centres {
        Some(indices) => {
            let indices: Vec<String> = indices.iter().map(usize::to_string).collect();
            (("initial_centres".to_owned(), indices.join(" ")), None)
        }
        None => (("seeding".to_owned(), options.seeding.to_string()), Some(options.seed)),
    };
    SolverInfo {
        id: id.to_owned(),
        configuration: BTreeMap::from([
            ("clusters".to_owned(), clusters.to_string()),
            rows_setting(rows),
            start,
            ("max_iterations".to_owned(), max_iterations),
        ]),
        seed,
    }
}

/// Runs [`kmeans_1d::solve`] on a points file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KMeans1d {
    /// The number of clusters, k.
    pub clusters: usize,
    /// The points to read from the start of the file, or `None` for all of them.
    pub rows: Option<NonZeroUsize>,
}

impl Adapter for KMeans1d {
    type Instance = PointSet;
    type Cost = f64;
    type Assignment = KMeansCertificate;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        SolverInfo {
            id: "clustering.kmeans_1d".to_owned(),
            configuration: BTreeMap::from([
                ("clusters".to_owned(), self.clusters.to_string()),
                rows_setting(self.rows),
            ]),
            seed: None,
        }
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<PointSet, FamilyError> {
        read_point_set(format, bytes, self.rows)
    }

    fn digits(&self, _points: &PointSet) -> u32 {
        0
    }

    /// Accepts a node limit, which caps the rows of the programme after the first.
    fn check_limits(&self, _limits: Limits) -> Result<(), String> {
        Ok(())
    }

    fn solve(&self, points: &PointSet, limits: Limits) -> Result<Report<f64, KMeansCertificate>, FamilyError> {
        points.solve_with(self, limits)
    }
}

impl PointsSolver for KMeans1d {
    type Certificate = KMeansCertificate;

    fn solve_points<T: Coordinate>(
        &self,
        points: PointsView<'_, T>,
        limits: Limits,
    ) -> Result<Report<f64, KMeansCertificate>, FamilyError> {
        let instance = Instance::new(points, self.clusters)?;
        let report = kmeans_1d::solve(&instance, limits)?;
        let dimension = points.dimension();
        Ok(with_certificate(report, |clustering| {
            KMeansCertificate::new(clustering, dimension)
        }))
    }
}

/// Runs [`brute_force::solve`] on a points file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BruteForce {
    /// The number of clusters, k.
    pub clusters: usize,
    /// The points to read from the start of the file, or `None` for all of them.
    pub rows: Option<NonZeroUsize>,
}

impl Adapter for BruteForce {
    type Instance = PointSet;
    type Cost = f64;
    type Assignment = KMeansCertificate;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        SolverInfo {
            id: "clustering.brute_force".to_owned(),
            configuration: BTreeMap::from([
                ("clusters".to_owned(), self.clusters.to_string()),
                rows_setting(self.rows),
            ]),
            seed: None,
        }
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<PointSet, FamilyError> {
        read_point_set(format, bytes, self.rows)
    }

    fn digits(&self, _points: &PointSet) -> u32 {
        0
    }

    /// Accepts a node limit, which caps the partitions examined.
    fn check_limits(&self, _limits: Limits) -> Result<(), String> {
        Ok(())
    }

    fn solve(&self, points: &PointSet, limits: Limits) -> Result<Report<f64, KMeansCertificate>, FamilyError> {
        points.solve_with(self, limits)
    }
}

impl PointsSolver for BruteForce {
    type Certificate = KMeansCertificate;

    fn solve_points<T: Coordinate>(
        &self,
        points: PointsView<'_, T>,
        limits: Limits,
    ) -> Result<Report<f64, KMeansCertificate>, FamilyError> {
        let instance = Instance::new(points, self.clusters)?;
        let report = brute_force::solve(&instance, limits)?;
        let dimension = points.dimension();
        Ok(with_certificate(report, |clustering| {
            KMeansCertificate::new(clustering, dimension)
        }))
    }
}

/// Replaces the clustering of the report's solution by the certificate that `certify`
/// makes of it.
fn with_certificate<T, C>(report: Report<f64, Clustering<T>>, certify: impl Fn(&Clustering<T>) -> C) -> Report<f64, C> {
    let outcome = report.outcome.map_assignment(|clustering| certify(&clustering));
    Report {
        outcome,
        statistics: report.statistics,
    }
}

/// Runs [`fasterpam::solve`] on an OR-Library p-median file, as the
/// [module documentation](self#k-medoids) describes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FasterPamPmed {
    /// The number of clusters, k, or `None` for the file's p.
    pub clusters: Option<usize>,
    /// The initialisation, seed and pass cap.
    pub options: fasterpam::Options,
}

impl Adapter for FasterPamPmed {
    type Instance = Pmed;
    type Cost = i64;
    type Assignment = kmedoids::Clustering;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        fasterpam_solver(self.clusters, self.options)
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<Pmed, FamilyError> {
        read_pmed_file("FasterPAM", format, bytes)
    }

    fn digits(&self, _pmed: &Pmed) -> u32 {
        0
    }

    /// Accepts a node limit, which caps the passes over the objects.
    fn check_limits(&self, _limits: Limits) -> Result<(), String> {
        Ok(())
    }

    fn solve(&self, pmed: &Pmed, limits: Limits) -> Result<Report<i64, kmedoids::Clustering>, FamilyError> {
        let clusters = self.clusters.unwrap_or(pmed.medians);
        solve_fasterpam(&pmed.dissimilarity, clusters, self.options, limits)
    }
}

/// Runs [`fasterpam::solve`] on the Euclidean distances between the points of a points
/// or vector file, as the [module documentation](self#k-medoids) describes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FasterPamPoints {
    /// The number of clusters, k.
    pub clusters: usize,
    /// The initialisation, seed and pass cap.
    pub options: fasterpam::Options,
}

impl Adapter for FasterPamPoints {
    type Instance = Dissimilarity<f64>;
    type Cost = f64;
    type Assignment = kmedoids::Clustering;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        fasterpam_solver(Some(self.clusters), self.options)
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<Dissimilarity<f64>, FamilyError> {
        read_point_matrix(format, bytes, Distance::Euclidean)
    }

    fn digits(&self, _matrix: &Dissimilarity<f64>) -> u32 {
        0
    }

    /// Accepts a node limit, which caps the passes over the objects.
    fn check_limits(&self, _limits: Limits) -> Result<(), String> {
        Ok(())
    }

    fn solve(
        &self,
        matrix: &Dissimilarity<f64>,
        limits: Limits,
    ) -> Result<Report<f64, kmedoids::Clustering>, FamilyError> {
        solve_fasterpam(matrix, self.clusters, self.options, limits)
    }
}

/// Runs [`fasterpam::solve`] on `matrix` for `clusters` clusters, which is an error if
/// the matrix does not make an instance.
fn solve_fasterpam<C: Cost + Copy>(
    matrix: &Dissimilarity<C>,
    clusters: usize,
    options: fasterpam::Options,
    limits: Limits,
) -> Result<Report<C, kmedoids::Clustering>, FamilyError> {
    let instance = kmedoids::Instance::new(matrix, clusters)?;
    Ok(fasterpam::solve(&instance, options, limits))
}

/// Describes `clustering.fasterpam` for `clusters` clusters, or the file's p for `None`,
/// and `options`.
fn fasterpam_solver(clusters: Option<usize>, options: fasterpam::Options) -> SolverInfo {
    let clusters = clusters.map_or_else(|| "file".to_owned(), |clusters| clusters.to_string());
    let max_iterations = match options.max_iterations {
        Some(cap) => cap.to_string(),
        None => "none".to_owned(),
    };
    let seed = match options.initialisation {
        kmedoids::Initialisation::Build => None,
        kmedoids::Initialisation::Random => Some(options.seed),
    };
    SolverInfo {
        id: "clustering.fasterpam".to_owned(),
        configuration: BTreeMap::from([
            ("clusters".to_owned(), clusters),
            ("initialisation".to_owned(), options.initialisation.to_string()),
            ("max_iterations".to_owned(), max_iterations),
        ]),
        seed,
    }
}

/// Reads a p-median file for the algorithm `algorithm`, which is an error unless its
/// format is `pmed`.
fn read_pmed_file(algorithm: &str, format: &str, bytes: &[u8]) -> Result<Pmed, FamilyError> {
    if format != "pmed" {
        return Err(format!("{algorithm} reads p-median files with the extension .pmed, not .{format}").into());
    }
    Ok(formats::read_pmed(bytes)?)
}

/// Reads a points or vector file as the matrix of `f64` `distance` between its points.
fn read_point_matrix(format: &str, bytes: &[u8], distance: Distance) -> Result<Dissimilarity<f64>, FamilyError> {
    read_point_set(format, bytes, None)?.matrix(distance)
}

/// Runs [`gonzalez::solve`] on an OR-Library p-median file, as the
/// [module documentation](self#k-center) describes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GonzalezPmed {
    /// The number of clusters, k, or `None` for the file's p.
    pub clusters: Option<usize>,
    /// The start of the traversal.
    pub options: gonzalez::Options,
}

impl Adapter for GonzalezPmed {
    type Instance = Pmed;
    type Cost = i64;
    type Assignment = kcenter::Clustering;
    type Witness = kcenter::Separation<i64>;

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        gonzalez_solver(self.clusters, self.options)
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<Pmed, FamilyError> {
        read_pmed_file("Gonzalez's traversal", format, bytes)
    }

    fn digits(&self, _pmed: &Pmed) -> u32 {
        0
    }

    fn solve(&self, pmed: &Pmed, _limits: Limits) -> Result<GonzalezReport<i64>, FamilyError> {
        let clusters = self.clusters.unwrap_or(pmed.medians);
        solve_gonzalez(&pmed.dissimilarity, clusters, self.options)
    }
}

/// Runs [`gonzalez::solve`] on the Euclidean distances between the points of a points or
/// vector file, as the [module documentation](self#k-center) describes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GonzalezPoints {
    /// The number of clusters, k.
    pub clusters: usize,
    /// The start of the traversal.
    pub options: gonzalez::Options,
}

impl Adapter for GonzalezPoints {
    type Instance = Dissimilarity<f64>;
    type Cost = f64;
    type Assignment = kcenter::Clustering;
    type Witness = kcenter::Separation<f64>;

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        gonzalez_solver(Some(self.clusters), self.options)
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<Dissimilarity<f64>, FamilyError> {
        read_point_matrix(format, bytes, Distance::Euclidean)
    }

    fn digits(&self, _matrix: &Dissimilarity<f64>) -> u32 {
        0
    }

    fn solve(&self, matrix: &Dissimilarity<f64>, _limits: Limits) -> Result<GonzalezReport<f64>, FamilyError> {
        solve_gonzalez(matrix, self.clusters, self.options)
    }
}

/// The report of [`gonzalez::solve`], with its separation as the bound's witness.
type GonzalezReport<C> = Report<C, kcenter::Clustering, kcenter::Separation<C>>;

/// Runs [`gonzalez::solve`] on `matrix` for `clusters` clusters, which is an error if
/// the matrix does not make an instance or the start object is out of range.
fn solve_gonzalez<C: HalfUp>(
    matrix: &Dissimilarity<C>,
    clusters: usize,
    options: gonzalez::Options,
) -> Result<GonzalezReport<C>, FamilyError> {
    let instance = kcenter::Instance::new(matrix, clusters)?;
    Ok(gonzalez::solve(&instance, options)?)
}

/// Describes `clustering.gonzalez` for `clusters` clusters, or the file's p for `None`,
/// and `options`.
fn gonzalez_solver(clusters: Option<usize>, options: gonzalez::Options) -> SolverInfo {
    let clusters = clusters.map_or_else(|| "file".to_owned(), |clusters| clusters.to_string());
    let (start, seed) = match options.start {
        gonzalez::Start::Object(object) => (object.to_string(), None),
        gonzalez::Start::Random { seed } => ("random".to_owned(), Some(seed)),
    };
    SolverInfo {
        id: "clustering.gonzalez".to_owned(),
        configuration: BTreeMap::from([("clusters".to_owned(), clusters), ("start".to_owned(), start)]),
        seed,
    }
}

/// Runs DBSCAN on a p-median, points or vector file, as the
/// [module documentation](self#dbscan) describes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dbscan {
    /// The radius of a neighbourhood. On an `i64` matrix its floor counts.
    pub eps: f64,
    /// The least number of objects, itself included, in a core object's neighbourhood.
    pub min_points: usize,
}

/// The objects that [`Dbscan`] reads, as its file's format and dimension give them.
#[derive(Debug, Clone, PartialEq)]
pub enum DbscanObjects {
    /// The shortest distances of a p-median file.
    Integer(Dissimilarity<i64>),
    /// The Euclidean distances between the points, in other than two dimensions, of a
    /// points or vector file.
    Real(Dissimilarity<f64>),
    /// The points, in two dimensions, of a points or vector file.
    Plane(PointSet),
}

impl Adapter for Dbscan {
    type Instance = DbscanObjects;
    type Cost = i64;
    type Assignment = dbscan::Clustering;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn cost_role(&self) -> CostRole {
        CostRole::Summary
    }

    fn solver(&self) -> SolverInfo {
        SolverInfo {
            id: "clustering.dbscan".to_owned(),
            configuration: BTreeMap::from([
                ("eps".to_owned(), self.eps.to_string()),
                ("min_points".to_owned(), self.min_points.to_string()),
            ]),
            seed: None,
        }
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<DbscanObjects, FamilyError> {
        if format == "pmed" {
            return Ok(DbscanObjects::Integer(formats::read_pmed(bytes)?.dissimilarity));
        }
        let points = read_point_set(format, bytes, None)?;
        if points.dimension() == 2 {
            return Ok(DbscanObjects::Plane(points));
        }
        Ok(DbscanObjects::Real(points.matrix(Distance::Euclidean)?))
    }

    fn digits(&self, _objects: &DbscanObjects) -> u32 {
        0
    }

    fn solve(&self, objects: &DbscanObjects, _limits: Limits) -> Result<Report<i64, dbscan::Clustering>, FamilyError> {
        let report = match objects {
            DbscanObjects::Integer(matrix) => {
                if self.eps.is_nan() {
                    return Err(dbscan::InstanceError::InvalidEps.into());
                }
                // An integer is at most eps exactly when it is at most eps's floor. The
                // conversion saturates, so a huge eps becomes `i64::MAX`, which is
                // infinity.
                let eps = self.eps.floor() as i64;
                dbscan::solve(&dbscan::Instance::new(matrix, eps, self.min_points)?)
            }
            DbscanObjects::Real(matrix) => dbscan::solve(&dbscan::Instance::new(matrix, self.eps, self.min_points)?),
            DbscanObjects::Plane(PointSet::F64(points)) => {
                dbscan::solve_plane(&dbscan::PlaneInstance::new(points.view(), self.eps, self.min_points)?)
            }
            DbscanObjects::Plane(PointSet::F32(points)) => {
                dbscan::solve_plane(&dbscan::PlaneInstance::new(points.view(), self.eps, self.min_points)?)
            }
        };
        Ok(report)
    }
}

/// Runs [`linkage::solve`] on a points or vector file, as the
/// [module documentation](self#linkage) describes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Linkage {
    /// The linkage.
    pub method: Method,
    /// The number of flat clusters to cut the dendrogram into, if any.
    pub clusters: Option<NonZeroUsize>,
}

/// A linkage result as a run record holds it: the dendrogram and, if asked for, its cut
/// into flat clusters.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LinkageCertificate {
    /// The merges, in SciPy's linkage-matrix convention.
    pub dendrogram: Dendrogram<f64>,
    /// Each object's cluster in the cut, numbered from zero in the order of each
    /// cluster's first object, or `None` without a number of clusters.
    pub labels: Option<Vec<usize>>,
}

impl Adapter for Linkage {
    type Instance = Dissimilarity<f64>;
    type Cost = f64;
    type Assignment = LinkageCertificate;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn cost_role(&self) -> CostRole {
        CostRole::Summary
    }

    fn solver(&self) -> SolverInfo {
        let clusters = self
            .clusters
            .map_or_else(|| "none".to_owned(), |clusters| clusters.to_string());
        SolverInfo {
            id: "clustering.linkage".to_owned(),
            configuration: BTreeMap::from([
                ("method".to_owned(), self.method.to_string()),
                ("clusters".to_owned(), clusters),
            ]),
            seed: None,
        }
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<Dissimilarity<f64>, FamilyError> {
        if format == "pmed" {
            return Err("linkage reads points or vector files, not p-median files".into());
        }
        let distance = match self.method {
            Method::Ward => Distance::SquaredEuclidean,
            Method::Single | Method::Complete | Method::Average => Distance::Euclidean,
        };
        read_point_matrix(format, bytes, distance)
    }

    fn digits(&self, _matrix: &Dissimilarity<f64>) -> u32 {
        0
    }

    fn solve(
        &self,
        matrix: &Dissimilarity<f64>,
        _limits: Limits,
    ) -> Result<Report<f64, LinkageCertificate>, FamilyError> {
        let report = linkage::solve(&linkage::Instance::new(matrix, self.method)?);
        let dendrogram = report
            .outcome
            .solution()
            .expect("linkage always builds a dendrogram")
            .assignment();
        let labels = match self.clusters {
            Some(clusters) => Some(dendrogram.cut(clusters.get())?),
            None => None,
        };
        Ok(Report {
            outcome: report
                .outcome
                .map_assignment(|dendrogram| LinkageCertificate { dendrogram, labels }),
            statistics: report.statistics,
        })
    }
}
