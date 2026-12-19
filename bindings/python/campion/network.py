"""Distances, centralities and communities on the graphs of `campion.graph`.

Every function takes a `campion.graph.Graph`, whose edges run both ways, and
all but eigenvector centrality, Louvain and Leiden take a
`campion.graph.Digraph` too, whose edges run from source to target. The graph
passes in as it is, without being copied or rebuilt, so one graph can serve
several measures. Nodes and edges have the ids of the graph, counting from 0.

Each kind of measure reads self-loops and parallel edges in its own way, as in
Rust:

- The distance measures, `diameter`, `eccentricity`, `closeness` and
  `betweenness`, take the simple graph underneath: a self-loop never shortens
  a path, and parallel edges count once, or by the lightest with weights.
- `pagerank`, `eigenvector`, `katz` and `hits` count every link: a doubled
  edge carries twice the share, and a self-loop is one link from its node back
  to it.
- `louvain` and `leiden` take the simple graph underneath without weights. With
  weights every edge counts with its weight, so parallel edges add up and a
  self-loop lies inside its node's community.

Weights are an `int64` array with one weight per edge, in the machine's byte
order, and other dtypes raise `TypeError`. A list becomes the array NumPy gives
it. Distance weights must be positive, and modularity weights must not be
negative. Results are read-only NumPy arrays, and exact ratios are
`fractions.Fraction` values.

A shortest-path count that overflows in `betweenness` raises
`PathCountOverflowError`, an `OverflowError`. An iteration that reaches its
limit is a result for `pagerank` and `eigenvector`, with `converged` false and
its `residual` and `iterations`, and raises `NotConvergedError`, a
`RuntimeError`, for `katz` and `hits`, as in Rust. Every solve releases the GIL
and runs until it returns.

These are preview algorithms, so their API may still change.
"""

from fractions import Fraction
from typing import Literal

import numpy as np
import numpy.typing as npt

from ._campion import network as _native
from .graph import Digraph, Graph

Diameter = _native.Diameter
Eccentricities = _native.Eccentricities
Closeness = _native.Closeness
Betweenness = _native.Betweenness
PageRank = _native.PageRank
Eigenvector = _native.Eigenvector
Katz = _native.Katz
Hits = _native.Hits
Communities = _native.Communities
PathCountOverflowError = _native.PathCountOverflowError
NotConvergedError = _native.NotConvergedError

Counting = Literal["exact", "float"]
Dangling = Literal["personalisation", "uniform"]
Objective = Literal["modularity", "cpm"]

__all__ = [
    "Betweenness",
    "Closeness",
    "Communities",
    "Counting",
    "Dangling",
    "Diameter",
    "Eccentricities",
    "Eigenvector",
    "Hits",
    "Katz",
    "NotConvergedError",
    "Objective",
    "PageRank",
    "PathCountOverflowError",
    "betweenness",
    "closeness",
    "diameter",
    "eccentricity",
    "eigenvector",
    "hits",
    "katz",
    "leiden",
    "louvain",
    "pagerank",
]


def _weights(weights: npt.ArrayLike | None) -> np.ndarray | None:
    """Returns `weights` as an array whose dtype is unchanged, or `None`."""
    return None if weights is None else np.require(weights, requirements="A")


def diameter(graph: Graph | Digraph, weights: npt.ArrayLike | None = None) -> Diameter:
    """Returns the diameter of `graph`, the largest distance from one node to
    another, from preview iFUB on a `Graph` and a search from every node on a
    `Digraph`.

    Without weights a distance counts edges, and with them it sums weights.
    `Diameter.length` is the diameter, an `int`, and `witness` two nodes that
    far apart, from the first to the second.

    Raises `ValueError` if `graph` has no node, is not connected, or for a
    `Digraph` not strongly connected, or if `weights` are refused: not
    one-dimensional with one weight per edge, a weight not positive,
    `campion.graph.INF`, or weights so large that a distance could overflow.
    Raises `TypeError` for a dtype other than `int64` or if `graph` is neither
    kind of graph.
    """
    return _native.diameter(graph, _weights(weights))


def eccentricity(graph: Graph | Digraph, weights: npt.ArrayLike | None = None) -> Eccentricities:
    """Returns every node's eccentricity, its largest distance to another node,
    from preview Takes-Kosters bounding on a `Graph` and a search from every
    node on a `Digraph`.

    Distances are those of `diameter`. `Eccentricities.per_node` holds each
    node's eccentricity, and `centre` and `periphery` the nodes whose
    eccentricity is the `radius` or the `diameter`, in ascending order, all as
    read-only `int64` arrays. For a graph with no node the arrays are empty and
    `radius` and `diameter` are `None`.

    Raises `ValueError` if `graph` is not connected, or for a `Digraph` not
    strongly connected, and for `weights` as `diameter` does. Raises
    `TypeError` as `diameter` does.
    """
    return _native.eccentricity(graph, _weights(weights))


def closeness(graph: Graph | Digraph, weights: npt.ArrayLike | None = None) -> Closeness:
    """Returns every node's closeness and harmonic closeness, from a preview
    search from every node, as NetworkX's `closeness_centrality` and
    `harmonic_centrality` define them.

    Both take the distances to a node from the nodes that reach it, which on a
    `Digraph` are incoming distances, and distances are those of `diameter`.
    `Closeness.per_node` holds each node's closeness, with the
    Wasserman-Faust correction for nodes that do not reach it, as a tuple of
    exact `fractions.Fraction` values, zero where no other node reaches it.
    `harmonic` holds each node's sum of 1/d as a read-only `float64` array, and
    `distance_total` is the exact sum of every finite distance over ordered
    pairs of different nodes, an `int`.

    Raises `ValueError` and `TypeError` for `weights` and `graph` as
    `diameter` does.
    """
    return _native.closeness(graph, _weights(weights))


def betweenness(
    graph: Graph | Digraph,
    weights: npt.ArrayLike | None = None,
    *,
    counting: Counting = "exact",
    normalized: bool = False,
    endpoints: bool = False,
) -> Betweenness:
    """Returns every node's and every edge's betweenness, from preview Brandes'
    algorithm, as NetworkX's `betweenness_centrality` and
    `edge_betweenness_centrality` define them.

    Shortest paths are those of `diameter`. `Betweenness.per_node` and
    `per_edge` hold the values as read-only `float64` arrays, and `maximum` is
    the largest node value, or 0 without nodes. Each of several parallel edges
    of the lightest length shows the whole value of the edge they stand for,
    and a heavier parallel edge and a self-loop show 0. On a `Graph` each
    unordered pair of nodes counts once.

    `counting` is `"exact"` to count shortest paths in exact 128-bit integers,
    or `"float"` to count them in `float64`, which rounds above 2**53.
    `normalized` divides by the number of pairs, and `endpoints` also counts
    each path towards the node values of its two ends.

    Raises `PathCountOverflowError` if a path count exceeds 2**128 - 1 under
    `"exact"`, or a count or value is not finite under `"float"`. Raises
    `ValueError` for an unknown `counting` and for `weights` as `diameter`
    does, and `TypeError` as `diameter` does.
    """
    return _native.betweenness(graph, _weights(weights), counting, normalized, endpoints)


def pagerank(
    graph: Graph | Digraph,
    *,
    alpha: float = 0.85,
    personalisation: npt.ArrayLike | None = None,
    dangling: Dangling = "personalisation",
    tolerance: float = 1e-12,
    max_iterations: int = 1000,
) -> PageRank:
    """Returns the PageRank scores of `graph`, from preview power iteration.

    A random surfer follows a link with probability `alpha`, strictly between
    0 and 1, and otherwise jumps to a node drawn from `personalisation`, one
    non-negative weight per node that sum to one within 1e-9, or uniformly if
    it is `None`. Its values are converted to `float64`. A node without
    out-links sends its score along the jumps with `dangling` set to
    `"personalisation"`, as NetworkX does, or to every node equally with
    `"uniform"`. Every link counts: a doubled edge carries twice the share,
    and a self-loop is one link from its node back to it, also in a `Graph`,
    which counts each other edge as a link each way.

    The solve stops when the residual is at most the node count times
    `tolerance`, or after `max_iterations` steps. `PageRank.scores` holds each
    node's score as a read-only `float64` array, `iterations` the steps taken,
    `residual` the 1-norm residual of the scores and `error_bound` the
    residual over 1 - `alpha`, which bounds the 1-norm distance from the exact
    scores whether or not the solve converged. `converged` is false when the
    iteration limit stopped the solve first, which is a result, not an error.

    Raises `ValueError` for an `alpha`, `tolerance` or `personalisation` that
    Rust refuses, an unknown `dangling`, or a `personalisation` that is not
    one-dimensional, and `OverflowError` for a negative `max_iterations`.
    Raises `TypeError` if `graph` is neither kind of graph.
    """
    weights = None if personalisation is None else np.asarray(personalisation, dtype=np.float64)
    return _native.pagerank(graph, alpha, weights, dangling, tolerance, max_iterations)


def eigenvector(graph: Graph, *, tolerance: float = 1e-12, max_iterations: int = 10_000) -> Eigenvector:
    """Returns the eigenvector centrality of the connected `graph`, from
    preview power iteration on A + I, as NetworkX's `eigenvector_centrality`
    defines it.

    The adjacency matrix A counts links as `pagerank` does: an entry is the
    number of edges between two nodes, and a diagonal entry the number of
    self-loops. `Eigenvector.scores` holds each node's centrality as a
    read-only `float64` array, positive with 2-norm 1, `eigenvalue` its
    Rayleigh quotient and `residual` the 2-norm of Ax minus the eigenvalue
    times x. The solve stops when the residual is at most `tolerance` times
    the eigenvalue, or after `max_iterations` steps, the number `iterations`
    reports. `converged` is false when the iteration limit stopped it first,
    which is a result, not an error. The residual bounds no error in the
    scores without the spectral gap, which the solve does not know.

    Raises `ValueError` if `graph` has no node or is not connected, or for a
    negative `tolerance`, and `TypeError` if `graph` is a `Digraph`.
    """
    return _native.eigenvector(graph, tolerance, max_iterations)


def katz(
    graph: Graph | Digraph,
    *,
    alpha: float = 0.1,
    beta: float = 1.0,
    tolerance: float = 1e-12,
    max_iterations: int = 1000,
) -> Katz:
    """Returns the unnormalised Katz centrality x = alpha A^T x + beta of
    `graph`, from preview fixed-point iteration, as NetworkX's
    `katz_centrality` defines it with `normalized=False`.

    A counts links as `pagerank` does. The solve stops when the infinity-norm
    residual is at most `tolerance` times the largest score's magnitude.
    `Katz.scores` holds each node's centrality as a read-only `float64` array,
    `iterations` the steps taken and `residual` the residual of the scores.
    `error_bound` bounds the largest distance from the exact centrality when
    `alpha` times the largest in-degree is below one, and is `None` otherwise.

    Raises `NotConvergedError` if the residual is still above the tolerance
    after `max_iterations` steps, since `alpha` may be too large for the
    centrality to exist. Raises `ValueError` for a negative or infinite
    `alpha`, an infinite `beta` or a negative `tolerance`, and `TypeError` if
    `graph` is neither kind of graph.
    """
    return _native.katz(graph, alpha, beta, tolerance, max_iterations)


def hits(graph: Graph | Digraph, *, tolerance: float = 1e-12, max_iterations: int = 10_000) -> Hits:
    """Returns the HITS hubs and authorities of `graph`, from preview power
    iteration on A^T A, each normalised to sum 1, as NetworkX's `hits` does.

    A counts links as `pagerank` does, so on a `Graph` the hubs equal the
    authorities. `Hits.hubs` and `authorities` hold the scores as read-only
    `float64` arrays, `eigenvalue` their common eigenvalue,
    `hub_residual` and `authority_residual` the 2-norm residuals of the two
    eigen-equations, and `iterations` the steps taken. The solve stops when
    every residual is at most `tolerance` times its eigenvalue.

    Raises `NotConvergedError` if a residual is still above the tolerance after
    `max_iterations` steps. Raises `ValueError` if the scores are not unique,
    as on a graph with nodes but no edges or a connected bipartite graph, or
    for a negative `tolerance`, and `TypeError` if `graph` is neither kind of
    graph.
    """
    return _native.hits(graph, tolerance, max_iterations)


def louvain(
    graph: Graph,
    weights: npt.ArrayLike | None = None,
    *,
    resolution: Fraction | int = 1,
    seed: int = 0,
) -> Communities:
    """Returns communities of `graph` from preview seeded Louvain, which moves
    nodes while that raises the modularity, comparing gains exactly.

    Without weights the graph is its simple graph, and with them every edge
    counts with its non-negative weight, as the module describes.
    `Communities.labels` holds each node's community, numbered from 0 in order
    of each community's lowest node, as a read-only `int64` array. `quality`
    is the exact modularity at `resolution` as a `Fraction`, and `scaled` over
    `scale` is the same value as Rust holds it, with `scale` q*4W**2 for the
    resolution p/q in lowest terms and the total weight W, and 0 when W is.
    The result is a local optimum that depends on `seed`: no single node can
    move to raise the modularity.

    Raises `ValueError` for a negative `resolution`, for `weights` that are not
    one-dimensional with one non-negative weight per edge, or if a scaled
    gain could overflow 128 bits, `OverflowError` for a negative `seed`, and
    `TypeError` for a dtype other than `int64` or if `graph` is a `Digraph`.
    """
    exact = Fraction(resolution)
    return _native.louvain(graph, _weights(weights), exact.numerator, exact.denominator, seed)


def leiden(
    graph: Graph,
    weights: npt.ArrayLike | None = None,
    *,
    objective: Objective = "modularity",
    resolution: Fraction | int = 1,
    seed: int = 0,
) -> Communities:
    """Returns connected communities of `graph` from preview seeded Leiden,
    with exact gains.

    `objective` is `"modularity"` or `"cpm"`, the constant Potts model, which
    penalises each pair of nodes in a community by `resolution`. The graph and
    `Communities` are read as `louvain` reads and gives them, except that
    `scale` is q for CPM. Every community is connected, and no single node can
    move to raise the quality. A seed repeats its result on one platform, but
    not necessarily across platforms.

    Raises `ValueError` for an unknown `objective` and as `louvain` does, and
    `TypeError` as `louvain` does.
    """
    exact = Fraction(resolution)
    return _native.leiden(graph, _weights(weights), objective, exact.numerator, exact.denominator, seed)
