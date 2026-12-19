//! The `campion._campion.network` module, which `campion.network` wraps.
//!
//! It takes the `Graph` and `Digraph` of `campion._campion.graph` directly, so a graph
//! built once serves every measure without being copied. Weights and personalisation
//! weights are copied, so every solve runs without the GIL. Exact ratios cross as
//! `fractions.Fraction`, whose integers have no fixed width, so no `i128` part is
//! narrowed.
//!
//! A path count that overflows in betweenness raises `PathCountOverflowError`. An
//! iteration that stops at its limit is a result with `converged` false where Rust
//! returns one, for PageRank and eigenvector centrality, and raises
//! `NotConvergedError` where Rust returns an error, for Katz and HITS.

use campion_graph::{NodeId, Ratio};
use campion_network as solvers;
use campion_network::betweenness::{BetweennessError, Counting};
use campion_network::distance::{Instance, WeightError};
use campion_network::hits::HitsError;
use campion_network::katz::KatzError;
use campion_network::modularity::{self, Objective, Quality};
use campion_network::pagerank::{Dangling, Links};
use pyo3::create_exception;
use pyo3::exceptions::{PyOverflowError, PyRuntimeError, PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyTuple;

use crate::graph::{
    Graph, Network, check_one_dimension, native_buffer, node_array, numpy_array, read_int64, value_error,
};

create_exception!(
    campion.network,
    PathCountOverflowError,
    PyOverflowError,
    "A shortest-path count in betweenness does not fit its counting type."
);
create_exception!(
    campion.network,
    NotConvergedError,
    PyRuntimeError,
    "An iteration that Rust reports as an error stopped at its limit unconverged."
);

/// Returns the graph that `graph` holds as a plain reference, which a solve without the
/// GIL can take. `Links` is only that reference until a measure reads it: PageRank and
/// the spectral measures count its links, and [`distance_instance`] and
/// `modularity::Instance` build their own views of it.
fn links<'a>(graph: &'a Network<'_>) -> Links<'a> {
    match graph {
        Network::Directed(graph) => Links::Directed(&graph.get().0),
        Network::Undirected(graph) => Links::Undirected(&graph.get().0),
    }
}

/// Returns `ratio` as a `fractions.Fraction`.
fn fraction(py: Python<'_>, ratio: Ratio) -> PyResult<Py<PyAny>> {
    let fraction = py.import("fractions")?.getattr("Fraction")?;
    Ok(fraction.call1((ratio.numerator(), ratio.denominator()))?.unbind())
}

/// Reads a one-dimensional `float64` array, such as personalisation weights.
fn read_float64(values: &Bound<'_, PyAny>, name: &str) -> PyResult<Vec<f64>> {
    check_one_dimension(values)?;
    let buffer = native_buffer::<f64>(values)
        .ok_or_else(|| PyTypeError::new_err(format!("{name} must have dtype float64, in the machine's byte order")))?;
    buffer.to_vec(values.py())
}

/// Builds the distance instance of `graph`, with `weights` if given, and runs `measure`
/// on it, both without the GIL.
fn measure_distances<T: Send>(
    py: Python<'_>,
    graph: &Network<'_>,
    weights: Option<&Bound<'_, PyAny>>,
    measure: impl FnOnce(&Instance<'_>) -> T + Send,
) -> PyResult<T> {
    let weights = weights
        .map(|weights| read_int64(weights, "the distance measures", "weights"))
        .transpose()?;
    let links = links(graph);
    let found = py.detach(|| distance_instance(links, weights.as_deref()).map(|instance| measure(&instance)));
    found.map_err(value_error)
}

/// Returns the distance instance of the graph of `links`.
fn distance_instance<'a>(links: Links<'a>, weights: Option<&'a [i64]>) -> Result<Instance<'a>, WeightError> {
    match (links, weights) {
        (Links::Undirected(graph), None) => Ok(Instance::undirected(graph)),
        (Links::Directed(graph), None) => Ok(Instance::directed(graph)),
        (Links::Undirected(graph), Some(weights)) => Instance::weighted_undirected(graph, weights),
        (Links::Directed(graph), Some(weights)) => Instance::weighted_directed(graph, weights),
    }
}

/// The diameter, the largest distance from one node to another, and two nodes that far
/// apart, from the first to the second.
#[pyclass(frozen, get_all, module = "campion.network")]
struct Diameter {
    length: u64,
    witness: (usize, usize),
}

/// Finds the diameter by iFUB or a search from every node, without the GIL.
#[pyfunction]
#[pyo3(signature = (graph, weights))]
fn diameter(py: Python<'_>, graph: Network<'_>, weights: Option<&Bound<'_, PyAny>>) -> PyResult<Diameter> {
    let found = measure_distances(py, &graph, weights, solvers::diameter::solve)?.map_err(value_error)?;
    let [from, to] = found.witness;
    Ok(Diameter {
        length: found.length,
        witness: (from.index(), to.index()),
    })
}

/// Each node's eccentricity, the radius and diameter, `None` without nodes, and the
/// nodes of the centre and the periphery.
#[pyclass(frozen, get_all, module = "campion.network")]
struct Eccentricities {
    per_node: Py<PyAny>,
    radius: Option<u64>,
    diameter: Option<u64>,
    centre: Py<PyAny>,
    periphery: Py<PyAny>,
}

/// Finds every node's eccentricity by Takes-Kosters bounding or a search from every
/// node, without the GIL.
#[pyfunction]
#[pyo3(signature = (graph, weights))]
fn eccentricity(py: Python<'_>, graph: Network<'_>, weights: Option<&Bound<'_, PyAny>>) -> PyResult<Eccentricities> {
    let found = measure_distances(py, &graph, weights, solvers::eccentricity::solve)?.map_err(value_error)?;
    // A distance is below 2^62 by the range rule of the weights, so it fits an `int64`.
    let per_node = found.as_slice().iter().map(|&eccentricity| eccentricity as i64);
    Ok(Eccentricities {
        per_node: numpy_array(py, per_node)?,
        radius: found.radius().ok(),
        diameter: found.diameter().ok(),
        centre: node_array(py, &found.centre().collect::<Vec<NodeId>>())?,
        periphery: node_array(py, &found.periphery().collect::<Vec<NodeId>>())?,
    })
}

/// Each node's exact closeness as a `Fraction`, its harmonic closeness, and the sum of
/// every finite distance from one node to another.
#[pyclass(frozen, get_all, module = "campion.network")]
struct Closeness {
    per_node: Py<PyTuple>,
    harmonic: Py<PyAny>,
    distance_total: u128,
}

/// Finds every node's closeness and harmonic closeness by a search from every node,
/// without the GIL.
#[pyfunction]
#[pyo3(signature = (graph, weights))]
fn closeness(py: Python<'_>, graph: Network<'_>, weights: Option<&Bound<'_, PyAny>>) -> PyResult<Closeness> {
    let found = measure_distances(py, &graph, weights, solvers::closeness::solve)?;
    let per_node: Vec<Py<PyAny>> = (found.as_slice().iter())
        .map(|&ratio| fraction(py, ratio))
        .collect::<PyResult<_>>()?;
    Ok(Closeness {
        per_node: PyTuple::new(py, per_node)?.unbind(),
        harmonic: numpy_array(py, found.harmonic().iter().copied())?,
        distance_total: found.distance_total(),
    })
}

/// Each node's and each edge's betweenness, and the largest node betweenness.
#[pyclass(frozen, get_all, module = "campion.network")]
struct Betweenness {
    per_node: Py<PyAny>,
    per_edge: Py<PyAny>,
    maximum: f64,
}

/// Finds every node's and every edge's betweenness by Brandes' algorithm, without the
/// GIL.
#[pyfunction]
#[pyo3(signature = (graph, weights, counting, normalized, endpoints))]
fn betweenness(
    py: Python<'_>,
    graph: Network<'_>,
    weights: Option<&Bound<'_, PyAny>>,
    counting: &str,
    normalized: bool,
    endpoints: bool,
) -> PyResult<Betweenness> {
    let options = solvers::betweenness::Options {
        counting: read_counting(counting)?,
        normalized,
        endpoints,
    };
    let found = measure_distances(py, &graph, weights, |instance| {
        solvers::betweenness::solve(instance, &options)
    })?
    .map_err(|error: BetweennessError| PathCountOverflowError::new_err(error.to_string()))?;
    Ok(Betweenness {
        per_node: numpy_array(py, found.as_slice().iter().copied())?,
        per_edge: numpy_array(py, found.edges().iter().copied())?,
        maximum: found.maximum(),
    })
}

/// Reads the type that betweenness counts shortest paths in, by its name.
fn read_counting(name: &str) -> PyResult<Counting> {
    match name {
        "exact" => Ok(Counting::Exact),
        "float" => Ok(Counting::Float),
        _ => Err(PyValueError::new_err(format!(
            "counting must be \"exact\" or \"float\", not {name:?}"
        ))),
    }
}

/// The PageRank scores, the number of steps taken, the residual and the error bound of
/// the scores, and whether the residual met the tolerance before the iteration limit.
#[pyclass(frozen, get_all, module = "campion.network")]
struct PageRank {
    scores: Py<PyAny>,
    iterations: u64,
    residual: f64,
    error_bound: f64,
    converged: bool,
}

/// Finds the PageRank scores by power iteration, without the GIL.
#[pyfunction]
#[pyo3(signature = (graph, alpha, personalisation, dangling, tolerance, max_iterations))]
fn pagerank(
    py: Python<'_>,
    graph: Network<'_>,
    alpha: f64,
    personalisation: Option<&Bound<'_, PyAny>>,
    dangling: &str,
    tolerance: f64,
    max_iterations: u64,
) -> PyResult<PageRank> {
    let personalisation = personalisation
        .map(|weights| read_float64(weights, "personalisation"))
        .transpose()?;
    let options = solvers::pagerank::Options {
        alpha,
        personalisation: personalisation.as_deref(),
        dangling: read_dangling(dangling)?,
        tolerance,
        max_iterations,
    };
    let links = links(&graph);
    let found = py
        .detach(|| solvers::pagerank::solve(links, &options))
        .map_err(value_error)?;
    Ok(PageRank {
        scores: numpy_array(py, found.scores)?,
        iterations: found.iterations,
        residual: found.residual,
        error_bound: found.error_bound,
        converged: found.converged,
    })
}

/// Reads where a node without out-links sends its score, by its name.
fn read_dangling(name: &str) -> PyResult<Dangling> {
    match name {
        "personalisation" => Ok(Dangling::Personalisation),
        "uniform" => Ok(Dangling::Uniform),
        _ => Err(PyValueError::new_err(format!(
            "dangling must be \"personalisation\" or \"uniform\", not {name:?}"
        ))),
    }
}

/// The eigenvector centrality, its eigenvalue and residual, the number of steps taken,
/// and whether the residual met the tolerance before the iteration limit.
#[pyclass(frozen, get_all, module = "campion.network")]
struct Eigenvector {
    scores: Py<PyAny>,
    eigenvalue: f64,
    residual: f64,
    iterations: u64,
    converged: bool,
}

/// Finds the eigenvector centrality by power iteration on A + I, without the GIL.
#[pyfunction]
#[pyo3(signature = (graph, tolerance, max_iterations))]
fn eigenvector(py: Python<'_>, graph: &Graph, tolerance: f64, max_iterations: u64) -> PyResult<Eigenvector> {
    let options = solvers::eigenvector::Options {
        tolerance,
        max_iterations,
    };
    let links = Links::Undirected(&graph.0);
    let found = py
        .detach(|| solvers::eigenvector::solve(links, &options))
        .map_err(value_error)?;
    Ok(Eigenvector {
        scores: numpy_array(py, found.scores)?,
        eigenvalue: found.eigenvalue,
        residual: found.residual,
        iterations: found.iterations,
        converged: found.converged,
    })
}

/// The Katz centrality, the number of steps taken, its residual, and its error bound, or
/// `None` where the solve knows none.
#[pyclass(frozen, get_all, module = "campion.network")]
struct Katz {
    scores: Py<PyAny>,
    iterations: u64,
    residual: f64,
    error_bound: Option<f64>,
}

/// Finds the Katz centrality by fixed-point iteration, without the GIL.
#[pyfunction]
#[pyo3(signature = (graph, alpha, beta, tolerance, max_iterations))]
fn katz(
    py: Python<'_>,
    graph: Network<'_>,
    alpha: f64,
    beta: f64,
    tolerance: f64,
    max_iterations: u64,
) -> PyResult<Katz> {
    let options = solvers::katz::Options {
        alpha,
        beta,
        tolerance,
        max_iterations,
    };
    let links = links(&graph);
    let found = py
        .detach(|| solvers::katz::solve(links, &options))
        .map_err(|error| match error {
            KatzError::NotConverged { .. } => NotConvergedError::new_err(error.to_string()),
            _ => value_error(error),
        })?;
    Ok(Katz {
        scores: numpy_array(py, found.scores)?,
        iterations: found.iterations,
        residual: found.residual,
        error_bound: found.error_bound,
    })
}

/// The hub and authority scores, their common eigenvalue, the residual of each, and the
/// number of steps taken.
#[pyclass(frozen, get_all, module = "campion.network")]
struct Hits {
    hubs: Py<PyAny>,
    authorities: Py<PyAny>,
    eigenvalue: f64,
    hub_residual: f64,
    authority_residual: f64,
    iterations: u64,
}

/// Finds the HITS hubs and authorities by power iteration on AᵀA, without the GIL.
#[pyfunction]
#[pyo3(signature = (graph, tolerance, max_iterations))]
fn hits(py: Python<'_>, graph: Network<'_>, tolerance: f64, max_iterations: u64) -> PyResult<Hits> {
    let options = solvers::hits::Options {
        tolerance,
        max_iterations,
    };
    let links = links(&graph);
    let found = py
        .detach(|| solvers::hits::solve(links, &options))
        .map_err(|error| match error {
            HitsError::NotConverged { .. } => NotConvergedError::new_err(error.to_string()),
            _ => value_error(error),
        })?;
    Ok(Hits {
        hubs: numpy_array(py, found.hubs)?,
        authorities: numpy_array(py, found.authorities)?,
        eigenvalue: found.eigenvalue,
        hub_residual: found.hub_residual,
        authority_residual: found.authority_residual,
        iterations: found.iterations,
    })
}

/// Each node's community, and the quality of the partition: exactly as a `Fraction`, and
/// as the integer `scaled` over `scale` that Rust and the run record hold.
#[pyclass(frozen, get_all, module = "campion.network")]
struct Communities {
    labels: Py<PyAny>,
    quality: Py<PyAny>,
    scaled: i128,
    scale: i128,
}

impl Communities {
    fn new(py: Python<'_>, labels: &[usize], quality: Quality) -> PyResult<Self> {
        // A modularity without edges has scale 0 and is 0.
        let exact = Ratio::new(quality.scaled, quality.scale).unwrap_or(Ratio::from_integer(0));
        Ok(Self {
            labels: numpy_array(py, labels.iter().map(|&label| label as i64))?,
            quality: fraction(py, exact)?,
            scaled: quality.scaled,
            scale: quality.scale,
        })
    }
}

/// Builds the modularity instance of `graph`, with `weights` if given, and runs
/// `search` on it, both without the GIL.
fn search_communities<T: Send, E: std::fmt::Display + Send>(
    py: Python<'_>,
    graph: &Graph,
    weights: Option<&Bound<'_, PyAny>>,
    search: impl FnOnce(&modularity::Instance) -> Result<T, E> + Send,
) -> PyResult<T> {
    let weights = weights
        .map(|weights| read_int64(weights, "modularity", "weights"))
        .transpose()?;
    let links = Links::Undirected(&graph.0);
    py.detach(|| {
        let instance = match &weights {
            Some(weights) => modularity::Instance::weighted(links, weights),
            None => modularity::Instance::unweighted(links),
        }
        .map_err(value_error)?;
        search(&instance).map_err(value_error)
    })
}

/// Returns the resolution `numerator / denominator`.
fn read_resolution(numerator: i128, denominator: i128) -> PyResult<Ratio> {
    Ratio::new(numerator, denominator).ok_or_else(|| PyValueError::new_err("the resolution has denominator 0"))
}

/// Finds communities by seeded Louvain, without the GIL.
#[pyfunction]
#[pyo3(signature = (graph, weights, resolution_numerator, resolution_denominator, seed))]
fn louvain(
    py: Python<'_>,
    graph: &Graph,
    weights: Option<&Bound<'_, PyAny>>,
    resolution_numerator: i128,
    resolution_denominator: i128,
    seed: u64,
) -> PyResult<Communities> {
    let options = solvers::louvain::Options {
        resolution: read_resolution(resolution_numerator, resolution_denominator)?,
        seed,
    };
    let found = search_communities(py, graph, weights, |instance| {
        solvers::louvain::solve(instance, &options)
    })?;
    Communities::new(py, &found.labels, found.modularity)
}

/// Finds connected communities by seeded Leiden, without the GIL.
#[pyfunction]
#[pyo3(signature = (graph, weights, objective, resolution_numerator, resolution_denominator, seed))]
fn leiden(
    py: Python<'_>,
    graph: &Graph,
    weights: Option<&Bound<'_, PyAny>>,
    objective: &str,
    resolution_numerator: i128,
    resolution_denominator: i128,
    seed: u64,
) -> PyResult<Communities> {
    let options = solvers::leiden::Options {
        objective: read_objective(objective)?,
        resolution: read_resolution(resolution_numerator, resolution_denominator)?,
        seed,
    };
    let found = search_communities(py, graph, weights, |instance| {
        solvers::leiden::solve(instance, &options)
    })?;
    Communities::new(py, &found.labels, found.quality)
}

/// Reads the quality that Leiden maximises, by its name.
fn read_objective(name: &str) -> PyResult<Objective> {
    match name {
        "modularity" => Ok(Objective::Modularity),
        "cpm" => Ok(Objective::Cpm),
        _ => Err(PyValueError::new_err(format!(
            "objective must be \"modularity\" or \"cpm\", not {name:?}"
        ))),
    }
}

#[pymodule(gil_used = false)]
pub mod network {
    #[pymodule_export]
    use super::{
        Betweenness, Closeness, Communities, Diameter, Eccentricities, Eigenvector, Hits, Katz, NotConvergedError,
        PageRank, PathCountOverflowError, betweenness, closeness, diameter, eccentricity, eigenvector, hits, katz,
        leiden, louvain, pagerank,
    };
}
