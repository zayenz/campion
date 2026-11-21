"""Shortest and longest paths, and cycles of least mean or ratio, on the graphs
of `campion.graph`.

Every solver takes a `campion.graph.Digraph`, whose edges run from source to
target, and all but the contraction hierarchy and the cycle solvers take a
`campion.graph.Graph` too, whose edges run both ways. Nodes and edges have the ids of the graph, counting
from 0, so a source is one less than the command line's `--source`.

Weights are an array with one weight per edge, and its dtype chooses the cost
type, which is `int64` or `float64` in the machine's byte order. Other dtypes
raise `TypeError`, since nothing is cast implicitly. A list becomes the array
NumPy gives it. Results are read-only NumPy arrays, and a parent of -1 means
none.

An infinite weight makes its edge absent. It is `campion.graph.INF` in an
`int64` array and `math.inf` in a `float64` array, and a node that the source
cannot reach has that infinite distance. A node that no longest path reaches
has a length of `-campion.graph.INF` or `-math.inf`.

Weights may be negative, except for Dijkstra and the solvers between two
nodes: the contraction hierarchy, A*, bidirectional Dijkstra and Yen. An
undirected edge of negative weight is a negative cycle, there and back. A
negative cycle is a result rather than an error: a `NegativeCycle` whose
`edges` run from `start` back to it.

Weights are refused if sums could overflow. With W the largest magnitude of a
finite weight and k = 4n rounded up to a power of two, kW must stay finite, and
for all pairs k**2 W as well. So on three nodes the largest `int64` magnitude
is 2**59 - 1, and for all pairs 2**55 - 1.

With `int64` every result is exact. With `float64` each addition rounds: a
distance is the least sum along a path in that arithmetic, rounding can hide a
negative cycle, and a solve whose result fails its own check raises
`ValueError` instead of returning it. Integer weights with kW at most 2**53,
and k**2 W for all pairs, keep `float64` exact.

These are preview algorithms, so their API may still change.
"""

import numpy as np
import numpy.typing as npt

from ._campion import path_search as _native
from .graph import Digraph, Graph

ShortestPaths = _native.ShortestPaths
LongestPaths = _native.LongestPaths
NegativeCycle = _native.NegativeCycle
Cycle = _native.Cycle
AllPairsShortestPaths = _native.AllPairsShortestPaths
Route = _native.Route
SimplePath = _native.SimplePath
MeanCycle = _native.MeanCycle
RatioCycle = _native.RatioCycle
TopologicalOrder = _native.TopologicalOrder

__all__ = [
    "AllPairsShortestPaths",
    "ContractionHierarchy",
    "Cycle",
    "LongestPaths",
    "MeanCycle",
    "NegativeCycle",
    "RatioCycle",
    "Route",
    "ShortestPaths",
    "SimplePath",
    "TopologicalOrder",
    "astar",
    "bellman_ford",
    "bidirectional_dijkstra",
    "dag_longest_paths",
    "dag_shortest_paths",
    "dijkstra",
    "floyd_warshall",
    "johnson",
    "min_mean_cycle",
    "min_ratio_cycle",
    "yen",
]


def _one_dimensional(values: npt.ArrayLike) -> np.ndarray:
    """Returns `values`, such as weights or a heuristic, as a one-dimensional
    array whose dtype is unchanged."""
    array = np.require(values, requirements="A")
    if array.ndim != 1:
        raise ValueError(f"expected an array with 1 dimension, not {array.ndim}")
    return array


def dijkstra(graph: Graph | Digraph, weights: npt.ArrayLike, source: int) -> ShortestPaths:
    """Returns the shortest paths from `source` to every node, from preview
    Dijkstra.

    `ShortestPaths.distances` holds each node's distance, with the dtype of
    `weights`, and `parents` the edge by which a shortest path enters each node,
    or -1 for the source and the nodes it cannot reach. Following parents back
    from a node traces a shortest path.

    Raises `ValueError` if `weights` is not one-dimensional with one weight per
    edge, if a weight is NaN, negative infinity or negative, if `source` is not
    a node, or if the weights are out of range. Raises `TypeError` for any other
    dtype or if `graph` is neither kind of graph.
    """
    return _native.dijkstra(graph, _one_dimensional(weights), source)


def bellman_ford(graph: Graph | Digraph, weights: npt.ArrayLike, source: int) -> ShortestPaths | NegativeCycle:
    """Returns the shortest paths from `source` to every node, or a cycle of
    negative total weight that `source` reaches, from preview Bellman-Ford.

    `ShortestPaths` is as `dijkstra` describes. A `NegativeCycle` holds the
    node `start` and the `edges` in cycle order: the first leaves `start` and
    the last enters it. The cycle proves that no shortest paths exist, on
    `float64` in the arithmetic of `float64` only.

    Raises `ValueError` as `dijkstra` does, except that negative weights are
    allowed, and if rounding on `float64` gave a result that fails its check.
    Raises `TypeError` as `dijkstra` does.
    """
    return _native.bellman_ford(graph, _one_dimensional(weights), source)


def dag_shortest_paths(graph: Graph | Digraph, weights: npt.ArrayLike, source: int) -> ShortestPaths | Cycle:
    """Returns the shortest paths from `source` to every node of a graph with no
    cycle, in linear time, from preview DAG paths.

    Weights may be negative. `ShortestPaths` is as `dijkstra` describes. If the
    edges of finite weight have a cycle, which `source` need not reach, the
    result is a `Cycle` with the node `start` and the `edges` in cycle order. A
    self-loop is a cycle of one edge, and an undirected edge one of two.

    Raises `ValueError` and `TypeError` as `bellman_ford` does, except that
    rounding raises nothing.
    """
    return _native.dag_shortest_paths(graph, _one_dimensional(weights), source)


def dag_longest_paths(graph: Graph | Digraph, weights: npt.ArrayLike, source: int) -> LongestPaths | Cycle:
    """Returns the longest paths from `source` to every node of a graph with no
    cycle, in linear time, from preview DAG paths.

    `LongestPaths.lengths` holds each node's length, the greatest sum along a
    path from `source`, with the dtype of `weights`, and negative infinity
    (`-campion.graph.INF` or `-math.inf`) for a node that `source` cannot reach.
    `parents` holds the edge by which a longest path enters each node, or -1.
    A cycle gives a `Cycle`, as in `dag_shortest_paths`.

    Raises `ValueError` and `TypeError` as `dag_shortest_paths` does.
    """
    return _native.dag_longest_paths(graph, _one_dimensional(weights), source)


def floyd_warshall(graph: Graph | Digraph, weights: npt.ArrayLike) -> AllPairsShortestPaths | NegativeCycle:
    """Returns the shortest paths between every pair of nodes, or a cycle of
    negative total weight anywhere in the graph, from preview Floyd-Warshall,
    which suits dense graphs.

    `AllPairsShortestPaths.distances` is an n by n array with the dtype of
    `weights`, whose entry `[source, target]` is the distance from `source` to
    `target`, infinite if `source` cannot reach it. `parents[source, target]`
    is the edge by which a shortest path from `source` enters `target`, or -1.
    A `NegativeCycle` is as `bellman_ford` describes.

    Raises `ValueError` if `weights` is not one-dimensional with one weight per
    edge, if a weight is NaN or negative infinity, if the weights are out of
    range for all pairs, or if rounding on `float64` gave a result that fails
    its check. Raises `MemoryError` if an n by n matrix cannot be allocated,
    and `TypeError` for any other dtype or if `graph` is neither kind of graph.
    """
    return _native.floyd_warshall(graph, _one_dimensional(weights))


def johnson(graph: Graph | Digraph, weights: npt.ArrayLike) -> AllPairsShortestPaths | NegativeCycle:
    """Returns the shortest paths between every pair of nodes, or a cycle of
    negative total weight, from preview Johnson, which suits sparse graphs.

    It accepts the instances that `floyd_warshall` accepts, and its results and
    errors are as there.
    """
    return _native.johnson(graph, _one_dimensional(weights))


class ContractionHierarchy:
    """A digraph preprocessed once for fast shortest-path queries between two
    nodes, from preview contraction hierarchies.

    The hierarchy keeps no reference to the graph or the weights, so changing
    the weights means building a new one. It takes `int64` weights only, which
    may not be negative. `query` returns a `Route` or `None`, and searches
    without the GIL. Queries from several threads run one at a time.
    """

    def __init__(self, graph: Digraph, weights: npt.ArrayLike) -> None:
        """Builds the hierarchy.

        Raises `ValueError` if `weights` is not one-dimensional with one weight
        per edge, if a weight is negative, if the weights are out of range, or
        if the hierarchy would need more than 2**32 - 1 arcs. Raises `TypeError`
        for any dtype but `int64`, `float64` included, or if `graph` is a
        `Graph`.
        """
        self._native = _native.ContractionHierarchy(graph, _one_dimensional(weights))

    @property
    def node_count(self) -> int:
        """The number of nodes of the graph."""
        return self._native.node_count

    @property
    def shortcut_count(self) -> int:
        """The number of arcs that the build added, each standing for a path of
        two or more edges."""
        return self._native.shortcut_count

    def query(self, source: int, target: int) -> Route | None:
        """Returns a shortest path from `source` to `target`, or `None` if
        `source` cannot reach `target`.

        `Route.distance` is the distance, an `int`, and `Route.edges` the edges
        of a simple path from `source` to `target` whose weights add up to it,
        empty when `source` is `target`.

        Raises `ValueError` if either node is not a node of the graph.
        """
        return self._native.query(source, target)


def astar(
    graph: Graph | Digraph, weights: npt.ArrayLike, source: int, target: int, heuristic: npt.ArrayLike
) -> Route | None:
    """Returns a shortest path from `source` to `target`, or `None` if `source`
    cannot reach `target`, from preview A* search guided by `heuristic`.

    Weights are `int64` only and may not be negative. `heuristic` holds one
    `int64` estimate per node of its distance to `target`, from 0 to 2**62 - 1.
    It must be consistent: h[u] <= w + h[v] for every edge of finite weight w
    from u to v, both ways for a `Graph`. Zero everywhere is consistent, and
    makes A* Dijkstra stopped at `target`. The distance is Dijkstra's.

    `Route` is as `ContractionHierarchy.query` describes.

    Raises `ValueError` if `weights` is not one-dimensional with one weight per
    edge, if a weight is negative, if the weights are out of range, if `source`
    or `target` is not a node, if `heuristic` is not one-dimensional with one
    value per node, if a value is out of range, or if the heuristic is not
    consistent on some edge, which the message names. Raises `TypeError` for
    any dtype but `int64`, of weights or heuristic, or if `graph` is neither
    kind of graph.
    """
    return _native.astar(graph, _one_dimensional(weights), source, target, _one_dimensional(heuristic))


def bidirectional_dijkstra(graph: Graph | Digraph, weights: npt.ArrayLike, source: int, target: int) -> Route | None:
    """Returns a shortest path from `source` to `target`, or `None` if `source`
    cannot reach `target`, from preview bidirectional Dijkstra.

    Weights are `int64` only and may not be negative. The distance is
    Dijkstra's, though of several shortest paths the one returned can differ.
    `Route` is as `ContractionHierarchy.query` describes.

    Raises `ValueError` if `weights` is not one-dimensional with one weight per
    edge, if a weight is negative, if the weights are out of range, or if
    `source` or `target` is not a node. Raises `TypeError` for any dtype but
    `int64` or if `graph` is neither kind of graph.
    """
    return _native.bidirectional_dijkstra(graph, _one_dimensional(weights), source, target)


def yen(graph: Graph | Digraph, weights: npt.ArrayLike, source: int, target: int, k: int) -> list[SimplePath]:
    """Returns the first `k` simple paths from `source` to `target`, or all of
    them if there are fewer, from preview Yen's algorithm.

    Weights are `int64` only and may not be negative. A simple path visits no
    node twice, and parallel edges give different paths. The paths come by
    length, then by the fewest edges, then by their edge ids in path order.
    `SimplePath.length` is a path's total weight, an `int`, and `edges` its
    edges from `source` to `target`. A `target` that `source` cannot reach
    gives no path, and `target` equal to `source` the one path with no edge.

    Raises `ValueError` as `bidirectional_dijkstra` does, and if `k` is
    negative. Raises `TypeError` as `bidirectional_dijkstra` does.
    """
    return _native.yen(graph, _one_dimensional(weights), source, target, k)


def min_mean_cycle(graph: Digraph, weights: npt.ArrayLike) -> MeanCycle | TopologicalOrder:
    """Returns a cycle of least mean, its weight over its number of edges, or a
    topological order if the digraph has no cycle, from preview Howard's policy
    iteration.

    Weights are `int64` only, so that the mean is exact, and `campion.graph.INF`
    makes its edge absent. A self-loop is a cycle of one edge.

    `MeanCycle.mean` is the mean as a `fractions.Fraction`, and `weight` and
    `arcs` are the cycle's own total weight p and number of edges q, which need
    not be in lowest terms. `start` and `edges` are as in a `NegativeCycle`.
    `potentials` holds an `int64` potential d per node under which every edge
    of finite weight w from u to v has d[v] <= d[u] + q * w - p, which proves
    that no cycle has a lower mean.

    If the edges of finite weight close no cycle, the result is a
    `TopologicalOrder` whose `nodes` hold every node once, with every such edge
    from an earlier node to a later one.

    Raises `ValueError` if `weights` is not one-dimensional with one weight per
    edge, if a weight is -2**63, or if the weights are out of range. Raises
    `TypeError` for any dtype but `int64` or if `graph` is a `Graph`.
    """
    return _native.min_mean_cycle(graph, _one_dimensional(weights))


def min_ratio_cycle(graph: Digraph, weights: npt.ArrayLike, times: npt.ArrayLike) -> RatioCycle | TopologicalOrder:
    """Returns a cycle of least ratio, its total weight over its total time, or
    a topological order if the digraph has no cycle, from preview Howard's
    policy iteration.

    Weights and times are `int64` only, with one of each per edge, and no time
    may be negative. Weights are as in `min_mean_cycle`. Every cycle of edges
    of finite weight must take a positive total time.

    `RatioCycle.ratio` is the ratio as a `fractions.Fraction`, and `weight` and
    `time` are the cycle's own totals p and q. `start`, `edges` and
    `potentials` are as in a `MeanCycle`, except that every edge of finite
    weight w and time t from u to v has d[v] <= d[u] + q * w - p * t. A digraph
    with no cycle gives a `TopologicalOrder`, as in `min_mean_cycle`.

    Raises `ValueError` as `min_mean_cycle` does, and if `times` does not have
    one time per edge, if a time is negative, or if a cycle takes zero total
    time. Raises `TypeError` as `min_mean_cycle` does, for times too.
    """
    return _native.min_ratio_cycle(graph, _one_dimensional(weights), _one_dimensional(times))
