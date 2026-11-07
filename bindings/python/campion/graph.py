"""Graphs and graph algorithms.

Build a `Graph` from a node count and two arrays of edge ends. Nodes and edges
have dense ids from zero, and edge ids follow input order. Graphs may have
parallel edges and self-loops, and they never change once built, so one graph
serves many weightings.

Weights are an array with one weight per edge, and its dtype chooses the cost
type, which is `int64` or `float64` in the machine's byte order. Other dtypes
raise `TypeError`, since nothing is cast implicitly. A list becomes the array
NumPy gives it.

An infinite weight forbids its edge. In an `int64` array it is `INF`, and in a
`float64` array it is `math.inf`. `INF` inside a `float64` array is an ordinary
large number.

`minimum_spanning_forest` is a preview algorithm, so its API may still change.
"""

import numpy as np
import numpy.typing as npt

from ._campion import graph as _native

INF = _native.INF

Graph = _native.Graph
Forest = _native.Forest

__all__ = ["INF", "Forest", "Graph", "minimum_spanning_forest"]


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
    array = np.require(weights, requirements="A")
    if array.ndim != 1:
        raise ValueError(f"expected an array with 1 dimension, not {array.ndim}")
    return _native.minimum_spanning_forest(graph, array)
