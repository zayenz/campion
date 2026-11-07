"""Graphs and graph algorithms.

Build a `Graph` or a `Digraph` from a node count and two arrays of edge ends.
Nodes and edges have dense ids from zero, and edge ids follow input order. A
`Digraph` edge runs from its source to its target. Graphs may have parallel
edges and self-loops, and they never change once built, so one graph serves
many weightings. Arc `2e` runs along edge `e` from its first end to its second,
and arc `2e + 1` runs back.

Weights and capacities are an array with one cost per edge, and its dtype
chooses the cost type, which is `int64` or `float64` in the machine's byte
order. Other dtypes raise `TypeError`, since nothing is cast implicitly. A list
becomes the array NumPy gives it. Results are read-only NumPy arrays.

An infinite cost is `INF` in an `int64` array and `math.inf` in a `float64`
array. `INF` inside a `float64` array is an ordinary large number. An infinite
weight forbids its edge from a spanning forest, and an infinite capacity or cut
weight is an edge that may not be cut.

With `int64` every result is exact. With `float64` sums round, so a flow or a cut
is optimal only up to rounding, unless the costs are integers whose sums stay
below 2**53. The pages in `docs/algorithms` give each rule.

These are preview algorithms, so their API may still change.
"""

import numpy as np
import numpy.typing as npt

from ._campion import graph as _native

INF = _native.INF

Graph = _native.Graph
Digraph = _native.Digraph
Forest = _native.Forest
MaximumFlow = _native.MaximumFlow
InfinitePath = _native.InfinitePath
GlobalCut = _native.GlobalCut
InfiniteEdges = _native.InfiniteEdges
CutTree = _native.CutTree

__all__ = [
    "INF",
    "CutTree",
    "Digraph",
    "Forest",
    "GlobalCut",
    "Graph",
    "InfiniteEdges",
    "InfinitePath",
    "MaximumFlow",
    "global_minimum_cut",
    "maximum_flow",
    "minimum_cut_tree",
    "minimum_spanning_forest",
]


def _cost_array(costs: npt.ArrayLike) -> np.ndarray:
    """Returns `costs` as a one-dimensional array whose dtype is unchanged."""
    array = np.require(costs, requirements="A")
    if array.ndim != 1:
        raise ValueError(f"expected an array with 1 dimension, not {array.ndim}")
    return array


def minimum_spanning_forest(graph: Graph, weights: npt.ArrayLike) -> Forest:
    """Returns the minimum spanning forest of `graph`, from preview Kruskal.

    A forest has one spanning tree per component, so a disconnected graph is
    not an error. Self-loops and infinite edges are never in it. `Forest.edges`
    holds its edge ids in ascending order as a read-only `int64` array, and
    `Forest.weight` is their total, an `int` or a `float` as `weights` chooses.

    Edges are ordered by (weight, edge id), so ties go to the lower id and the
    forest is the same in Rust, Python and on every call. Choosing edges only
    compares the weights given, with no arithmetic, though converting integers
    to `float64` beforehand can round them and change their order. An `int64`
    total is exact, and a `float64` total is rounded, summed in edge id order.

    Raises `ValueError` if `weights` is not one-dimensional with one weight per
    edge, if a weight is NaN or negative infinity, or if the total overflows the
    cost type, and `TypeError` for any other dtype.
    """
    return _native.minimum_spanning_forest(graph, _cost_array(weights))


def maximum_flow(
    graph: Graph | Digraph, capacities: npt.ArrayLike, source: int, sink: int
) -> MaximumFlow | InfinitePath:
    """Returns a maximum flow from `source` to `sink`, from preview Dinic.

    A `Digraph` edge carries flow from its source to its target, and a `Graph`
    edge either way. Self-loops carry nothing, and a capacity of zero hides an
    edge. `MaximumFlow.flows` holds the net flow along each edge's forward arc,
    with the dtype of `capacities`, and is negative on a `Graph` edge whose flow
    runs from its second end to its first. `MaximumFlow.value` is the net flow
    out of the source, summed in edge id order.

    `closest_to_source` and `closest_to_sink` are `bool` arrays that mark the
    source side of the minimum cut closest to each terminal, so a cut of the
    flow's value proves it maximum, on `float64` only up to rounding.
    `is_cut_unique` says whether these two are equal, and `phases` counts the
    blocking flows pushed.

    If every cut holds an infinite edge, the result is an `InfinitePath`, whose
    `arcs` run from the source to the sink along arcs of infinite capacity.

    Raises `ValueError` if `capacities` is not one-dimensional with one capacity
    per edge, if a capacity is NaN, negative infinity or negative, if a
    terminal is not a node of `graph`, if the terminals are one node, or if 4T
    is not finite, where T is the total of the finite capacities of edges that
    are not self-loops, so the largest `int64` total is 2**61 - 1. Raises `TypeError` for any other dtype or
    if `graph` is neither kind of graph.
    """
    return _native.maximum_flow(graph, _cost_array(capacities), source, sink)


def global_minimum_cut(graph: Graph, weights: npt.ArrayLike) -> GlobalCut | InfiniteEdges:
    """Returns a global minimum cut of `graph`, from preview Stoer-Wagner.

    A cut splits the nodes into two nonempty sets, and its value is the total
    weight of the edges between them. Parallel edges add up, self-loops never
    cross, and a disconnected graph has a cut of zero. `GlobalCut.side` is a
    `bool` array that marks the side without node 0, and `GlobalCut.value` is
    summed in edge id order. On `float64` the cut is minimum up to rounding.

    If infinite edges connect all the nodes, the result is an `InfiniteEdges`,
    whose `edges` are infinite edges that form a spanning tree, in ascending
    order.

    Raises `ValueError` if `weights` is not one-dimensional with one weight per
    edge, if a weight is NaN, negative infinity or negative, if `graph` has
    fewer than two nodes, or if 2T is not finite, where T is the total of the
    finite weights of edges that are not self-loops, so the largest `int64`
    total is 2**62 - 1. Raises
    `TypeError` for any other dtype or if `graph` is a `Digraph`.
    """
    return _native.global_minimum_cut(graph, _cost_array(weights))


def minimum_cut_tree(graph: Graph, weights: npt.ArrayLike) -> CutTree:
    """Returns a cut tree of `graph`, from preview Gusfield.

    Taking away a tree edge splits the tree into a minimum cut between its ends,
    whose value is on the edge, so the minimum cut between any two nodes is the
    lightest edge on their tree path. Node 0 is the root. Entry `i` of
    `CutTree.children`, `CutTree.parents` and `CutTree.values` is the tree edge
    above node `i + 1`, and `CutTree.total` is the sum of the values in that
    order. `CutTree.minimum_cut` answers a pair of nodes and `CutTree.side`
    gives the cut below a child, and they return `None` for a node the tree
    does not hold. On `float64` values are minimum up to rounding.

    Raises `ValueError` if `weights` is not one-dimensional with one weight per
    edge, if a weight is NaN, infinite or negative, or if 4T is not finite,
    where T is the total of the weights of edges that are not self-loops, so
    the largest `int64` total is 2**61 - 1. Raises `TypeError` for any other dtype or if `graph` is a
    `Digraph`. The methods raise `ValueError` for a node id that does not fit in
    32 bits.
    """
    return _native.minimum_cut_tree(graph, _cost_array(weights))
