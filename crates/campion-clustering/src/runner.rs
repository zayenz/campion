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
//! [`Lloyd`] runs [`lloyd::solve`], [`Hamerly`] runs [`hamerly::solve`], [`KMeans1d`]
//! runs [`kmeans_1d::solve`] and [`BruteForce`] runs the oracle, [`brute_force::solve`]. Each reads a
//! [points file](crate::formats), whatever the file's extension, as `f64` points;
//! instances use `.points`. The number of clusters is not part of the file, so each
//! adapter holds it, and the record's solver configuration shows it as `clusters`. The
//! configurations of Lloyd and Hamerly also hold their `seeding`, by its
//! [name](crate::kmeans::seeding), and their `max_iterations`, or `none` for no cap, and
//! the record's seed is their seed.
//!
//! The certificate is a [`KMeansCertificate`]: each point's label, counted from zero,
//! and the centroids. The cost is the partition SSE, which the
//! [checker](crate::kmeans) recomputes from the labels. Every adapter honours
//! `Limits.time`, and brute force `Limits.nodes` as well, as their solvers describe.
//! More clusters than points, more points than brute force takes, points in more than
//! one dimension for the exact one-dimensional solver, or arithmetic out of range is an
//! error, which the runner reports as a failed solve.

use std::collections::BTreeMap;

use campion_core::{Limits, Outcome, Report, Solution};
use campion_runner::{Adapter, FamilyError, SolverInfo};
use serde::Serialize;

use crate::formats;
use crate::kmeans::{Clustering, Instance};
use crate::points::Points;
use crate::{brute_force, hamerly, kmeans_1d, lloyd};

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
        Ok(with_certificate(report, points.view().dimension()))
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
        Ok(with_certificate(report, points.view().dimension()))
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
        Ok(with_certificate(report, points.view().dimension()))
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
        Ok(with_certificate(report, points.view().dimension()))
    }
}

/// Replaces the clustering of the report's solution by its certificate, for points in
/// `dimension` dimensions.
fn with_certificate(report: Report<f64, Clustering<f64>>, dimension: usize) -> Report<f64, KMeansCertificate> {
    let certified = |solution: Solution<f64, Clustering<f64>>| {
        let certificate = KMeansCertificate::new(solution.assignment(), dimension);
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
