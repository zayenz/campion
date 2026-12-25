//! The `campion._campion.clustering` module, which `campion.clustering` wraps.
//!
//! Points come in as `(n, d)` NumPy arrays of `float32` or `float64`. An aligned
//! C-contiguous array is passed to the solver as borrowed coordinates, with no copy, and any other
//! layout is copied into row-major order first. Dissimilarity matrices are square
//! `int64` or `float64` arrays, copied into a [`Dissimilarity`], which checks them.
//!
//! A solve runs without the GIL, so the caller must not change the points while it runs.

use std::num::{NonZeroU32, NonZeroUsize};

use campion_clustering as solvers;
use campion_clustering::kmeans::seeding::{Centres, Seeding};
use campion_clustering::kmeans::{Instance, NumericRangeError};
use campion_clustering::kmedoids::Initialisation;
use campion_clustering::linkage::{Dendrogram, Height, Method};
use campion_clustering::{Coordinate, Dissimilarity, PointsView};
use campion_core::{Cost, Limits, Outcome, Report, Solution};
use numpy::{Element, PyArray1, PyArrayMethods, PyReadonlyArray2, PyUntypedArray, PyUntypedArrayMethods};
use pyo3::IntoPyObjectExt;
use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyInt;

use crate::graph::value_error;

/// Points read from a NumPy array, in the array's own coordinate type.
enum PointArray<'py> {
    Float32(PyReadonlyArray2<'py, f32>),
    Float64(PyReadonlyArray2<'py, f64>),
}

/// Reads a two-dimensional array of `float32` or `float64` points, whose `shape` the
/// error for another number of dimensions names. That is a `ValueError`, and another
/// dtype or a value that is no array a `TypeError`.
fn read_points<'py>(points: &Bound<'py, PyAny>, shape: &str) -> PyResult<PointArray<'py>> {
    let array = read_two_dimensional(points, "points", shape)?;
    if let Ok(points) = array.extract() {
        return Ok(PointArray::Float32(points));
    }
    if let Ok(points) = array.extract() {
        return Ok(PointArray::Float64(points));
    }
    Err(PyTypeError::new_err(format!(
        "points must have dtype float32 or float64, in the machine's byte order, not {}",
        array.dtype()
    )))
}

/// Returns `values` as a NumPy array with two dimensions, whose `shape` the error for
/// another number names.
fn read_two_dimensional<'py>(
    values: &Bound<'py, PyAny>,
    name: &str,
    shape: &str,
) -> PyResult<Bound<'py, PyUntypedArray>> {
    let array = values
        .cast::<PyUntypedArray>()
        .map_err(|_| PyTypeError::new_err(format!("{name} must be a NumPy array")))?;
    if array.ndim() != 2 {
        return Err(PyValueError::new_err(format!(
            "{name} must have shape {shape}, not {:?}",
            array.shape()
        )));
    }
    if array.is_c_contiguous() && array.is_aligned() {
        return Ok(array.clone());
    }
    // NumPy can copy byte strides that are not whole numbers of elements.
    Ok(array.call_method1("copy", ("C",))?.cast_into::<PyUntypedArray>()?)
}

/// Returns the address of the coordinates that the k-means solvers read for `points`,
/// so that a test can compare it with the array's own storage.
#[pyfunction(name = "_coordinates_address")]
fn coordinates_address(points: &Bound<'_, PyAny>) -> PyResult<usize> {
    Ok(match read_points(points, "(n, d)")? {
        PointArray::Float32(points) => points.as_slice()?.as_ptr() as usize,
        PointArray::Float64(points) => points.as_slice()?.as_ptr() as usize,
    })
}

/// A k-means algorithm and its configuration.
enum KMeansAlgorithm {
    Lloyd(LloydStart),
    Hamerly(LloydStart),
    MiniBatch(solvers::minibatch::Options),
    Exact1d,
    BruteForce,
}

/// The options of Lloyd's or Hamerly's algorithm, and the caller's initial centres, if
/// they replace seeding.
struct LloydStart {
    options: solvers::lloyd::Options,
    initial_centres: Option<Vec<usize>>,
}

/// The report of a k-means solve on coordinates of type `T`.
type KMeansReport<T> = Report<f64, solvers::kmeans::Clustering<T>>;

/// Lloyd's or Hamerly's `solve`, which seeds the initial centres.
type SeededSolve<'a, T> =
    fn(&Instance<'a, T>, solvers::lloyd::Options, Limits) -> Result<KMeansReport<T>, NumericRangeError>;

/// Lloyd's or Hamerly's `solve_from`, which starts from the caller's initial centres.
type CentresSolve<'a, T> =
    fn(&Instance<'a, T>, &Centres, Option<NonZeroU32>, Limits) -> Result<KMeansReport<T>, NumericRangeError>;

impl KMeansAlgorithm {
    /// Runs the algorithm on `instance` to the end, as no limits apply.
    fn solve<T: Coordinate>(
        self,
        instance: &Instance<'_, T>,
    ) -> PyResult<Solution<f64, solvers::kmeans::Clustering<T>>> {
        let report = match self {
            Self::Lloyd(start) => start.solve(instance, solvers::lloyd::solve, solvers::lloyd::solve_from)?,
            Self::Hamerly(start) => start.solve(instance, solvers::hamerly::solve, solvers::hamerly::solve_from)?,
            Self::MiniBatch(options) => {
                solvers::minibatch::solve(instance, options, Limits::default())
                    .map_err(value_error)?
                    .report
            }
            Self::Exact1d => solvers::kmeans_1d::solve(instance, Limits::default()).map_err(value_error)?,
            Self::BruteForce => solvers::brute_force::solve(instance, Limits::default()).map_err(value_error)?,
        };
        Ok(solution(report))
    }
}

impl LloydStart {
    /// Runs `seeded` on `instance`, or `from_centres` if the caller chose the initial
    /// centres.
    fn solve<'a, T: Coordinate>(
        self,
        instance: &Instance<'a, T>,
        seeded: SeededSolve<'a, T>,
        from_centres: CentresSolve<'a, T>,
    ) -> PyResult<KMeansReport<T>> {
        let limits = Limits::default();
        let report = match self.initial_centres {
            None => seeded(instance, self.options, limits),
            Some(indices) => {
                let centres = Centres::new(instance, indices).map_err(value_error)?;
                from_centres(instance, &centres, self.options.max_iterations, limits)
            }
        };
        report.map_err(value_error)
    }
}

/// Returns the solution of a solve that ran without limits, which always has one.
fn solution<C, A, W>(report: Report<C, A, W>) -> Solution<C, A> {
    match report.outcome {
        Outcome::Optimal { solution, .. } | Outcome::Feasible { solution, .. } => solution,
        Outcome::Infeasible | Outcome::Unknown { .. } => {
            unreachable!("a clustering solve without limits always finds a solution")
        }
    }
}

/// A k-means clustering: each point's cluster, the trained centroids, one row per
/// cluster in the points' dtype, and the partition SSE of the labels.
#[pyclass(frozen, get_all, module = "campion.clustering")]
struct KMeansClustering {
    labels: Py<PyAny>,
    centroids: Py<PyAny>,
    cost: f64,
}

/// Runs `algorithm` on `points` without the GIL.
fn solve_kmeans(
    py: Python<'_>,
    points: &Bound<'_, PyAny>,
    clusters: usize,
    algorithm: KMeansAlgorithm,
) -> PyResult<KMeansClustering> {
    match read_points(points, "(n, d)")? {
        PointArray::Float32(points) => solve_kmeans_in(py, &points, clusters, algorithm),
        PointArray::Float64(points) => solve_kmeans_in(py, &points, clusters, algorithm),
    }
}

fn solve_kmeans_in<T: Coordinate + Element>(
    py: Python<'_>,
    array: &PyReadonlyArray2<'_, T>,
    clusters: usize,
    algorithm: KMeansAlgorithm,
) -> PyResult<KMeansClustering> {
    let coordinates = array.as_slice()?;
    let [rows, dimension] = [array.shape()[0], array.shape()[1]];
    let solved = py.detach(|| {
        let points = PointsView::new(coordinates, rows, dimension).map_err(value_error)?;
        let instance = Instance::new(points, clusters).map_err(value_error)?;
        algorithm.solve(&instance)
    })?;
    let cost = solved.cost();
    let clustering = solved.assignment();
    Ok(KMeansClustering {
        labels: index_array(py, &clustering.labels),
        centroids: PyArray1::from_slice(py, &clustering.centroids)
            .reshape([clusters, dimension])?
            .into_any()
            .unbind(),
        cost,
    })
}

/// Returns cluster labels or object indices as an `int64` array.
fn index_array(py: Python<'_>, indices: &[usize]) -> Py<PyAny> {
    PyArray1::from_iter(py, indices.iter().map(|&index| index as i64))
        .into_any()
        .unbind()
}

/// Reads a seeding method by its name.
fn read_seeding(name: &str) -> PyResult<Seeding> {
    name.parse().map_err(value_error)
}

/// Runs Lloyd's algorithm without the GIL.
#[pyfunction]
fn lloyd(
    py: Python<'_>,
    points: &Bound<'_, PyAny>,
    clusters: usize,
    seeding: &str,
    seed: u64,
    max_iterations: Option<u32>,
    initial_centres: Option<Vec<usize>>,
) -> PyResult<KMeansClustering> {
    let start = lloyd_start(seeding, seed, max_iterations, initial_centres)?;
    solve_kmeans(py, points, clusters, KMeansAlgorithm::Lloyd(start))
}

/// Runs Hamerly's algorithm without the GIL.
#[pyfunction]
fn hamerly(
    py: Python<'_>,
    points: &Bound<'_, PyAny>,
    clusters: usize,
    seeding: &str,
    seed: u64,
    max_iterations: Option<u32>,
    initial_centres: Option<Vec<usize>>,
) -> PyResult<KMeansClustering> {
    let start = lloyd_start(seeding, seed, max_iterations, initial_centres)?;
    solve_kmeans(py, points, clusters, KMeansAlgorithm::Hamerly(start))
}

/// Returns how Lloyd's or Hamerly's algorithm starts, from the options of the Python
/// call.
fn lloyd_start(
    seeding: &str,
    seed: u64,
    max_iterations: Option<u32>,
    initial_centres: Option<Vec<usize>>,
) -> PyResult<LloydStart> {
    Ok(LloydStart {
        options: solvers::lloyd::Options {
            seeding: read_seeding(seeding)?,
            seed,
            max_iterations: max_iterations.map(read_iteration_cap).transpose()?,
        },
        initial_centres,
    })
}

/// Reads a cap on iterations or batches, which must be at least one.
fn read_iteration_cap(cap: u32) -> PyResult<NonZeroU32> {
    NonZeroU32::new(cap).ok_or_else(|| PyValueError::new_err("max_iterations must be at least 1"))
}

/// Runs mini-batch k-means without the GIL.
#[pyfunction]
fn minibatch(
    py: Python<'_>,
    points: &Bound<'_, PyAny>,
    clusters: usize,
    seeding: &str,
    seed: u64,
    batch_size: usize,
    max_iterations: u32,
) -> PyResult<KMeansClustering> {
    let options = solvers::minibatch::Options {
        seeding: read_seeding(seeding)?,
        seed,
        batch_size: NonZeroUsize::new(batch_size)
            .ok_or_else(|| PyValueError::new_err("batch_size must be at least 1"))?,
        max_iterations: read_iteration_cap(max_iterations)?,
    };
    solve_kmeans(py, points, clusters, KMeansAlgorithm::MiniBatch(options))
}

/// Solves one-dimensional k-means exactly without the GIL.
#[pyfunction]
fn kmeans_1d(py: Python<'_>, points: &Bound<'_, PyAny>, clusters: usize) -> PyResult<KMeansClustering> {
    solve_kmeans(py, points, clusters, KMeansAlgorithm::Exact1d)
}

/// Solves k-means by trying every partition, without the GIL.
#[pyfunction]
fn brute_force(py: Python<'_>, points: &Bound<'_, PyAny>, clusters: usize) -> PyResult<KMeansClustering> {
    solve_kmeans(py, points, clusters, KMeansAlgorithm::BruteForce)
}

/// A dissimilarity matrix in the cost type of the caller's array.
enum Matrix {
    Int64(Dissimilarity<i64>),
    Float64(Dissimilarity<f64>),
}

/// Reads a square `int64` or `float64` matrix of dissimilarities. Another shape, or a
/// matrix that is not symmetric with a zero diagonal and finite, non-negative entries,
/// is a `ValueError`, and another dtype or a value that is no array a `TypeError`.
fn read_dissimilarities(values: &Bound<'_, PyAny>) -> PyResult<Matrix> {
    let array = read_two_dimensional(values, "dissimilarities", "(n, n)")?;
    let [rows, columns] = [array.shape()[0], array.shape()[1]];
    if rows != columns {
        return Err(PyValueError::new_err(format!(
            "dissimilarities must be square, not of shape ({rows}, {columns})"
        )));
    }
    if let Ok(matrix) = array.extract::<PyReadonlyArray2<'_, i64>>() {
        let matrix = Dissimilarity::from_square(matrix.as_slice()?, rows).map_err(value_error)?;
        return Ok(Matrix::Int64(matrix));
    }
    if let Ok(matrix) = array.extract::<PyReadonlyArray2<'_, f64>>() {
        let matrix = Dissimilarity::from_square(matrix.as_slice()?, rows).map_err(value_error)?;
        return Ok(Matrix::Float64(matrix));
    }
    Err(PyTypeError::new_err(format!(
        "dissimilarities must have dtype int64 or float64, in the machine's byte order, not {}",
        array.dtype()
    )))
}

/// A k-medoids clustering: the medoids, each object's cluster as a position among them,
/// and the sum of each object's dissimilarity to its medoid.
#[pyclass(frozen, get_all, module = "campion.clustering")]
struct KMedoidsClustering {
    medoids: Py<PyAny>,
    labels: Py<PyAny>,
    cost: Py<PyAny>,
}

/// Runs FasterPAM without the GIL.
#[pyfunction]
fn kmedoids(
    py: Python<'_>,
    dissimilarities: &Bound<'_, PyAny>,
    clusters: usize,
    initialisation: &str,
    seed: u64,
    max_iterations: Option<u32>,
) -> PyResult<KMedoidsClustering> {
    let options = solvers::fasterpam::Options {
        initialisation: initialisation.parse::<Initialisation>().map_err(value_error)?,
        seed,
        max_iterations: max_iterations.map(read_iteration_cap).transpose()?,
    };
    match read_dissimilarities(dissimilarities)? {
        Matrix::Int64(matrix) => solve_kmedoids(py, &matrix, clusters, options),
        Matrix::Float64(matrix) => solve_kmedoids(py, &matrix, clusters, options),
    }
}

fn solve_kmedoids<C>(
    py: Python<'_>,
    matrix: &Dissimilarity<C>,
    clusters: usize,
    options: solvers::fasterpam::Options,
) -> PyResult<KMedoidsClustering>
where
    C: Cost + Copy + Send + Sync + for<'py> IntoPyObject<'py>,
{
    let instance = solvers::kmedoids::Instance::new(matrix, clusters).map_err(value_error)?;
    let solved = solution(py.detach(|| solvers::fasterpam::solve(&instance, options, Limits::default())));
    let clustering = solved.assignment();
    Ok(KMedoidsClustering {
        medoids: index_array(py, &clustering.medoids),
        labels: index_array(py, &clustering.labels),
        cost: solved.cost().into_py_any(py)?,
    })
}

/// A k-center clustering: the centres, each object's cluster as a position among them,
/// the radius, and the lower bound on the optimal radius that a metric certifies, or
/// `None`.
#[pyclass(frozen, get_all, module = "campion.clustering")]
struct KCenterClustering {
    centres: Py<PyAny>,
    labels: Py<PyAny>,
    radius: Py<PyAny>,
    lower_bound: Option<Py<PyAny>>,
}

/// Runs Gonzalez's farthest-first traversal without the GIL, from `start`, or from an
/// object drawn from `seed` if one is given.
#[pyfunction]
fn kcenter(
    py: Python<'_>,
    dissimilarities: &Bound<'_, PyAny>,
    clusters: usize,
    start: usize,
    seed: Option<u64>,
    is_metric: bool,
) -> PyResult<KCenterClustering> {
    let start = match seed {
        Some(seed) => solvers::gonzalez::Start::Random { seed },
        None => solvers::gonzalez::Start::Object(start),
    };
    let options = solvers::gonzalez::Options { start };
    match read_dissimilarities(dissimilarities)? {
        Matrix::Int64(matrix) => solve_kcenter(py, &declared_metric(matrix, is_metric), clusters, options),
        Matrix::Float64(matrix) => solve_kcenter(py, &declared_metric(matrix, is_metric), clusters, options),
    }
}

/// Returns `matrix`, declared metric if the caller says it is.
fn declared_metric<C: Cost + Copy>(matrix: Dissimilarity<C>, is_metric: bool) -> Dissimilarity<C> {
    if is_metric { matrix.declare_metric() } else { matrix }
}

fn solve_kcenter<C>(
    py: Python<'_>,
    matrix: &Dissimilarity<C>,
    clusters: usize,
    options: solvers::gonzalez::Options,
) -> PyResult<KCenterClustering>
where
    C: solvers::kcenter::HalfUp + Send + Sync + for<'py> IntoPyObject<'py>,
{
    let instance = solvers::kcenter::Instance::new(matrix, clusters).map_err(value_error)?;
    let report = py
        .detach(|| solvers::gonzalez::solve(&instance, options))
        .map_err(value_error)?;
    let lower_bound = report.outcome.bound();
    let solved = solution(report);
    let clustering = solved.assignment();
    Ok(KCenterClustering {
        centres: index_array(py, &clustering.centres),
        labels: index_array(py, &clustering.labels),
        radius: solved.cost().into_py_any(py)?,
        lower_bound: lower_bound.map(|bound| bound.into_py_any(py)).transpose()?,
    })
}

/// Runs DBSCAN without the GIL and returns each object's cluster, or -1 for noise. On an
/// `int64` matrix, `eps` counts as its floor, which keeps the same neighbours.
#[pyfunction]
fn dbscan(
    py: Python<'_>,
    dissimilarities: &Bound<'_, PyAny>,
    eps: &Bound<'_, PyAny>,
    min_points: usize,
) -> PyResult<Py<PyAny>> {
    let clustering = match read_dissimilarities(dissimilarities)? {
        Matrix::Int64(matrix) => {
            let radius = if eps.is_instance_of::<PyInt>() {
                if eps.lt(0)? {
                    return Err(value_error(solvers::dbscan::InstanceError::InvalidEps));
                }
                // A positive integer outside i64 covers every finite distance.
                eps.extract::<i64>().unwrap_or(i64::MAX)
            } else {
                let value = eps.extract::<f64>()?;
                if value.is_nan() {
                    return Err(value_error(solvers::dbscan::InstanceError::InvalidEps));
                }
                value.floor() as i64
            };
            solve_dbscan(py, &matrix, radius, min_points)?
        }
        Matrix::Float64(matrix) => solve_dbscan(py, &matrix, eps.extract()?, min_points)?,
    };
    Ok(dbscan_labels(py, &clustering))
}

/// Returns each object's DBSCAN cluster, or -1 for noise, as an `int64` array.
fn dbscan_labels(py: Python<'_>, clustering: &solvers::dbscan::Clustering) -> Py<PyAny> {
    let labels = clustering
        .labels
        .iter()
        .map(|label| label.map_or(-1, |label| label as i64));
    PyArray1::from_iter(py, labels).into_any().unbind()
}

fn solve_dbscan<C: Cost + Copy + Send + Sync>(
    py: Python<'_>,
    matrix: &Dissimilarity<C>,
    eps: C,
    min_points: usize,
) -> PyResult<solvers::dbscan::Clustering> {
    let instance = solvers::dbscan::Instance::new(matrix, eps, min_points).map_err(value_error)?;
    let solved = solution(py.detach(|| solvers::dbscan::solve(&instance)));
    Ok(solved.assignment().clone())
}

/// Runs DBSCAN on `(n, 2)` points through an R-tree, without the GIL, and returns the
/// labels that `dbscan` returns over their Euclidean distances.
#[pyfunction]
fn dbscan_plane(py: Python<'_>, points: &Bound<'_, PyAny>, eps: f64, min_points: usize) -> PyResult<Py<PyAny>> {
    let clustering = match read_points(points, "(n, 2)")? {
        PointArray::Float32(points) => solve_dbscan_plane(py, &points, eps, min_points)?,
        PointArray::Float64(points) => solve_dbscan_plane(py, &points, eps, min_points)?,
    };
    Ok(dbscan_labels(py, &clustering))
}

fn solve_dbscan_plane<T: Coordinate + Element>(
    py: Python<'_>,
    array: &PyReadonlyArray2<'_, T>,
    eps: f64,
    min_points: usize,
) -> PyResult<solvers::dbscan::Clustering> {
    let coordinates = array.as_slice()?;
    let [rows, dimension] = [array.shape()[0], array.shape()[1]];
    py.detach(|| {
        let points = PointsView::new(coordinates, rows, dimension).map_err(value_error)?;
        let instance = solvers::dbscan::PlaneInstance::new(points, eps, min_points).map_err(value_error)?;
        let solved = solution(solvers::dbscan::solve_plane(&instance));
        Ok(solved.assignment().clone())
    })
}

/// Builds the dendrogram of a linkage without the GIL, as a SciPy linkage matrix: one
/// `float64` row per merge, with its two children, its height and its size. Ward
/// linkage takes the entries as squared Euclidean distances, and `int64` matrices take
/// single and complete linkage only.
#[pyfunction]
fn linkage(py: Python<'_>, dissimilarities: &Bound<'_, PyAny>, method: &str) -> PyResult<Py<PyAny>> {
    let method: Method = method.parse().map_err(value_error)?;
    match read_dissimilarities(dissimilarities)? {
        Matrix::Int64(matrix) => {
            let instance = match method {
                Method::Single => solvers::linkage::Instance::single(&matrix),
                Method::Complete => solvers::linkage::Instance::complete(&matrix),
                Method::Average | Method::Ward => {
                    return Err(PyTypeError::new_err(format!(
                        "{method} linkage takes float64 dissimilarities"
                    )));
                }
            }
            .map_err(value_error)?;
            let dendrogram = solve_linkage(py, &instance);
            linkage_matrix(py, &dendrogram, |height| height as f64)
        }
        Matrix::Float64(matrix) => {
            let matrix = match method {
                Method::Ward => matrix.declare_squared_euclidean(),
                Method::Single | Method::Complete | Method::Average => matrix,
            };
            let instance = solvers::linkage::Instance::new(&matrix, method).map_err(value_error)?;
            let dendrogram = solve_linkage(py, &instance);
            linkage_matrix(py, &dendrogram, |height| height)
        }
    }
}

fn solve_linkage<C: Height + Send + Sync>(
    py: Python<'_>,
    instance: &solvers::linkage::Instance<'_, C>,
) -> Dendrogram<C> {
    let solved = solution(py.detach(|| solvers::linkage::solve(instance)));
    solved.assignment().clone()
}

/// Returns `dendrogram` as an `(n - 1, 4)` `float64` array, with each height converted
/// by `to_f64`.
fn linkage_matrix<C: Copy>(
    py: Python<'_>,
    dendrogram: &Dendrogram<C>,
    to_f64: impl Fn(C) -> f64,
) -> PyResult<Py<PyAny>> {
    let rows = dendrogram.merges.iter().flat_map(|merge| {
        [
            merge.first as f64,
            merge.second as f64,
            to_f64(merge.height),
            merge.size as f64,
        ]
    });
    let matrix = PyArray1::from_iter(py, rows).reshape([dendrogram.merges.len(), 4])?;
    Ok(matrix.into_any().unbind())
}

#[pymodule(gil_used = false)]
pub mod clustering {
    #[pymodule_export]
    use super::{
        KCenterClustering, KMeansClustering, KMedoidsClustering, brute_force, coordinates_address, dbscan,
        dbscan_plane, hamerly, kcenter, kmeans_1d, kmedoids, linkage, lloyd, minibatch,
    };
}
