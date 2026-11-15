//! The `campion-runner` adapters of this crate, behind the `runner` feature.
//!
//! ```no_run
//! use std::path::Path;
//!
//! use campion_clustering::lloyd;
//! use campion_clustering::runner::Lloyd;
//! use campion_core::Limits;
//!
//! let adapter = Lloyd { clusters: 15, options: lloyd::Options { seed: 1, ..lloyd::Options::default() } };
//! let record = campion_runner::run(&adapter, Path::new("s1.points"), Limits::default())?;
//! println!("{:?}", record.status);
//! # Ok::<(), campion_runner::RunError>(())
//! ```
//!
//! [`Lloyd`] runs [`lloyd::solve`], [`Hamerly`] runs [`hamerly::solve`], [`MiniBatch`]
//! runs [`minibatch::solve`], [`KMeans1d`] runs [`kmeans_1d::solve`] and [`BruteForce`]
//! runs the oracle, [`brute_force::solve`]. Each reads a [points file](crate::formats),
//! whatever the file's extension, as `f64` points; instances use `.points`. The number
//! of clusters is not part of the file, so each adapter holds it, and the record's
//! solver configuration shows it as `clusters`. The configurations of Lloyd and Hamerly
//! also hold their `seeding`, by its [name](crate::kmeans::seeding), and their
//! `max_iterations`, or `none` for no cap, and the record's seed is their seed.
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
//! honours `Limits.time`, and brute force `Limits.nodes` as well, as their solvers
//! describe. More clusters than points, more points than brute force takes, points in
//! more than one dimension for the exact one-dimensional solver, or arithmetic out of
//! range is an error, which the runner reports as a failed solve.

use std::collections::BTreeMap;

use campion_core::{Limits, Outcome, Report, Solution};
use campion_runner::{Adapter, FamilyError, SolverInfo};
use serde::Serialize;

#[cfg(feature = "experimental")]
use crate::experimental::e_means;
use crate::formats;
use crate::kmeans::{Clustering, FinalPass, Instance};
use crate::minibatch::Training;
use crate::points::Points;
use crate::{brute_force, hamerly, kmeans_1d, lloyd, minibatch};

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
];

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
    fn new(clustering: &Clustering<f64>, dimension: usize) -> Self {
        Self {
            labels: clustering.labels.clone(),
            centroids: clustering
                .centroids
                .chunks_exact(dimension)
                .map(<[f64]>::to_vec)
                .collect(),
        }
    }
}

/// Runs [`lloyd::solve`] on a points file.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lloyd {
    /// The number of clusters, k.
    pub clusters: usize,
    /// The seeding, seed and iteration cap.
    pub options: lloyd::Options,
}

impl Adapter for Lloyd {
    type Instance = Points<f64>;
    type Cost = f64;
    type Assignment = KMeansCertificate;

    fn solver(&self) -> SolverInfo {
        iterative_solver("clustering.lloyd", self.clusters, self.options)
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<Points<f64>, FamilyError> {
        Ok(formats::read_points(bytes)?)
    }

    fn digits(&self, _points: &Points<f64>) -> u32 {
        0
    }

    fn solve(&self, points: &Points<f64>, limits: Limits) -> Result<Report<f64, KMeansCertificate>, FamilyError> {
        let instance = Instance::new(points.view(), self.clusters)?;
        let report = lloyd::solve(&instance, self.options, limits)?;
        let dimension = points.view().dimension();
        Ok(with_certificate(report, |clustering| {
            KMeansCertificate::new(clustering, dimension)
        }))
    }
}

/// Runs [`hamerly::solve`] on a points file.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hamerly {
    /// The number of clusters, k.
    pub clusters: usize,
    /// The seeding, seed and iteration cap.
    pub options: hamerly::Options,
}

impl Adapter for Hamerly {
    type Instance = Points<f64>;
    type Cost = f64;
    type Assignment = KMeansCertificate;

    fn solver(&self) -> SolverInfo {
        iterative_solver("clustering.hamerly", self.clusters, self.options)
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<Points<f64>, FamilyError> {
        Ok(formats::read_points(bytes)?)
    }

    fn digits(&self, _points: &Points<f64>) -> u32 {
        0
    }

    fn solve(&self, points: &Points<f64>, limits: Limits) -> Result<Report<f64, KMeansCertificate>, FamilyError> {
        let instance = Instance::new(points.view(), self.clusters)?;
        let report = hamerly::solve(&instance, self.options, limits)?;
        let dimension = points.view().dimension();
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
    /// The seeding, seed, batch size and batch cap.
    pub options: minibatch::Options,
}

impl Adapter for MiniBatch {
    type Instance = Points<f64>;
    type Cost = f64;
    type Assignment = MiniBatchCertificate;

    fn solver(&self) -> SolverInfo {
        SolverInfo {
            id: "clustering.minibatch".to_owned(),
            configuration: BTreeMap::from([
                ("clusters".to_owned(), self.clusters.to_string()),
                ("seeding".to_owned(), self.options.seeding.to_string()),
                ("batch_size".to_owned(), self.options.batch_size.to_string()),
                ("max_iterations".to_owned(), self.options.max_iterations.to_string()),
            ]),
            seed: Some(self.options.seed),
        }
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<Points<f64>, FamilyError> {
        Ok(formats::read_points(bytes)?)
    }

    fn digits(&self, _points: &Points<f64>) -> u32 {
        0
    }

    fn solve(&self, points: &Points<f64>, limits: Limits) -> Result<Report<f64, MiniBatchCertificate>, FamilyError> {
        let instance = Instance::new(points.view(), self.clusters)?;
        let run = minibatch::solve(&instance, self.options, limits)?;
        let dimension = points.view().dimension();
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
    /// The seeding, seed, epoch budget, and batch size and peak step if explicit.
    pub options: e_means::Options,
}

#[cfg(feature = "experimental")]
impl Adapter for EMeans {
    type Instance = Points<f64>;
    type Cost = f64;
    type Assignment = EMeansCertificate;

    fn solver(&self) -> SolverInfo {
        let options = self.options;
        let or_auto = |value: Option<String>| value.unwrap_or_else(|| "auto".to_owned());
        SolverInfo {
            id: "clustering.e_means".to_owned(),
            configuration: BTreeMap::from([
                ("clusters".to_owned(), self.clusters.to_string()),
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

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<Points<f64>, FamilyError> {
        Ok(formats::read_points(bytes)?)
    }

    fn digits(&self, _points: &Points<f64>) -> u32 {
        0
    }

    fn solve(&self, points: &Points<f64>, limits: Limits) -> Result<Report<f64, EMeansCertificate>, FamilyError> {
        let instance = Instance::new(points.view(), self.clusters)?;
        let run = e_means::solve(&instance, self.options, limits)?;
        let dimension = points.view().dimension();
        Ok(with_certificate(run.report, |clustering| EMeansCertificate {
            clustering: KMeansCertificate::new(clustering, dimension),
            schedule: run.schedule,
            training: run.training,
            final_pass: run.final_pass,
        }))
    }
}

/// Describes the solver `id`, which iterates as Lloyd does, for `clusters` clusters
/// and `options`.
fn iterative_solver(id: &str, clusters: usize, options: lloyd::Options) -> SolverInfo {
    let max_iterations = match options.max_iterations {
        Some(cap) => cap.to_string(),
        None => "none".to_owned(),
    };
    SolverInfo {
        id: id.to_owned(),
        configuration: BTreeMap::from([
            ("clusters".to_owned(), clusters.to_string()),
            ("seeding".to_owned(), options.seeding.to_string()),
            ("max_iterations".to_owned(), max_iterations),
        ]),
        seed: Some(options.seed),
    }
}

/// Runs [`kmeans_1d::solve`] on a points file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KMeans1d {
    /// The number of clusters, k.
    pub clusters: usize,
}

impl Adapter for KMeans1d {
    type Instance = Points<f64>;
    type Cost = f64;
    type Assignment = KMeansCertificate;

    fn solver(&self) -> SolverInfo {
        SolverInfo {
            id: "clustering.kmeans_1d".to_owned(),
            configuration: BTreeMap::from([("clusters".to_owned(), self.clusters.to_string())]),
            seed: None,
        }
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<Points<f64>, FamilyError> {
        Ok(formats::read_points(bytes)?)
    }

    fn digits(&self, _points: &Points<f64>) -> u32 {
        0
    }

    fn solve(&self, points: &Points<f64>, limits: Limits) -> Result<Report<f64, KMeansCertificate>, FamilyError> {
        let instance = Instance::new(points.view(), self.clusters)?;
        let report = kmeans_1d::solve(&instance, limits)?;
        let dimension = points.view().dimension();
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
}

impl Adapter for BruteForce {
    type Instance = Points<f64>;
    type Cost = f64;
    type Assignment = KMeansCertificate;

    fn solver(&self) -> SolverInfo {
        SolverInfo {
            id: "clustering.brute_force".to_owned(),
            configuration: BTreeMap::from([("clusters".to_owned(), self.clusters.to_string())]),
            seed: None,
        }
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<Points<f64>, FamilyError> {
        Ok(formats::read_points(bytes)?)
    }

    fn digits(&self, _points: &Points<f64>) -> u32 {
        0
    }

    fn solve(&self, points: &Points<f64>, limits: Limits) -> Result<Report<f64, KMeansCertificate>, FamilyError> {
        let instance = Instance::new(points.view(), self.clusters)?;
        let report = brute_force::solve(&instance, limits)?;
        let dimension = points.view().dimension();
        Ok(with_certificate(report, |clustering| {
            KMeansCertificate::new(clustering, dimension)
        }))
    }
}

/// Replaces the clustering of the report's solution by the certificate that `certify`
/// makes of it.
fn with_certificate<C>(
    report: Report<f64, Clustering<f64>>,
    certify: impl Fn(&Clustering<f64>) -> C,
) -> Report<f64, C> {
    let certified = |solution: Solution<f64, Clustering<f64>>| {
        let certificate = certify(solution.assignment());
        Solution::new(certificate, solution.cost()).expect("the cost was already finite")
    };
    let outcome = match report.outcome {
        Outcome::Optimal(solution) => Outcome::Optimal(certified(solution)),
        Outcome::Feasible { solution, lower_bound } => Outcome::Feasible {
            solution: certified(solution),
            lower_bound,
        },
        Outcome::Infeasible => Outcome::Infeasible,
        Outcome::Unknown { lower_bound } => Outcome::Unknown { lower_bound },
    };
    Report {
        outcome,
        statistics: report.statistics,
    }
}
