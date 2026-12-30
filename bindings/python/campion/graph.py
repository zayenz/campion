"""Graphs and graph algorithms.

Build a `Graph` or a `Digraph` from a node count and two arrays of edge ends.
Nodes and edges have dense ids from zero, and edge ids follow input order. A
`Digraph` edge runs from its source to its target. Graphs may have parallel
edges and self-loops, and they never change once built, so one graph serves
many weightings. Every id counts from 0, roots and terminals included, though
the command line's `--root` counts nodes from 1 as a DIMACS file does. 2-SAT
variables count from 1 too, so that a negative literal can negate any of them.
Arc `2e` runs along edge `e` from its first end to its second, and arc `2e + 1`
runs back. A matching's `mates` hold, per node, the arc that leaves it along
its matched edge, or -1 if it is free.

Weights, costs and capacities are an array with one cost per edge, and its
dtype chooses the cost type, which is `int64` or `float64` in the machine's
byte order. A feasible circulation's supplies and bounds are `int64` only.
Other dtypes raise `TypeError`, since nothing is cast implicitly. A
list becomes the array NumPy gives it. The two sides of a bipartite graph are
one `bool` per node, `True` for the right side. Results are read-only NumPy
arrays, except exact ratios, which are `fractions.Fraction` values so that no
digit of their numerator or denominator is lost.

An infinite cost is `INF` in an `int64` array and `math.inf` in a `float64`
array. `INF` inside a `float64` array is an ordinary large number. An infinite
weight forbids its edge from a spanning forest, an arborescence, an assignment
or a weighted matching, and an infinite capacity or cut weight is an edge that may not be cut.

With `int64` every result is exact. With `float64` sums round, so a flow, a cut,
an arborescence, an assignment or a weighted matching is optimal only up to
rounding, and its
certificate proves it only where the arithmetic is exact. Integer costs within
a range that each page in `docs/algorithms` gives keep it exact.

These are preview algorithms, so their API may still change.
"""

from collections.abc import Iterable
from typing import Literal, TypeAlias

import numpy as np
import numpy.typing as npt

from ._campion import graph as _native

INF = _native.INF

Graph = _native.Graph
Digraph = _native.Digraph
StrongComponents = _native.StrongComponents
Cycle = _native.Cycle
Condensation = _native.Condensation
Arborescence = _native.Arborescence
Unreachable = _native.Unreachable
Forest = _native.Forest
MaximumFlow = _native.MaximumFlow
InfinitePath = _native.InfinitePath
GlobalCut = _native.GlobalCut
InfiniteEdges = _native.InfiniteEdges
CutTree = _native.CutTree
BipartiteMatching = _native.BipartiteMatching
GeneralMatching = _native.GeneralMatching
Assignment = _native.Assignment
HallViolator = _native.HallViolator
BottleneckAssignment = _native.BottleneckAssignment
CostedAssignment = _native.CostedAssignment
Duals = _native.Duals
WeightedMatching = _native.WeightedMatching
LargestWeightedMatching = _native.LargestWeightedMatching
Barrier = _native.Barrier
CoreDecomposition = _native.CoreDecomposition
Colouring = _native.Colouring
PerfectEliminationOrder = _native.PerfectEliminationOrder
ChordlessCycle = _native.ChordlessCycle
TreeDecomposition = _native.TreeDecomposition
ParallelEdgesError = _native.ParallelEdgesError
EdgeColouring = _native.EdgeColouring
Embedding = _native.Embedding
KuratowskiSubdivision = _native.KuratowskiSubdivision
TriangleCounts = _native.TriangleCounts
Clustering = _native.Clustering
TrussDecomposition = _native.TrussDecomposition
DominatorTree = _native.DominatorTree
ImplicationCycle = _native.ImplicationCycle
EulerTrail = _native.EulerTrail
Unbalanced = _native.Unbalanced
Disconnected = _native.Disconnected
HoffmanBarrier = _native.HoffmanBarrier

ColouringAlgorithm: TypeAlias = Literal["dsatur", "largest_first", "smallest_last", "rlf"]
EliminationAlgorithm: TypeAlias = Literal["min_fill", "min_degree"]
FlowAlgorithm: TypeAlias = Literal["dinic", "push_relabel", "push_relabel_fifo"]
CutAlgorithm: TypeAlias = Literal["stoer_wagner", "hao_orlin"]

__all__ = [
    "INF",
    "Arborescence",
    "Assignment",
    "Barrier",
    "BipartiteMatching",
    "BottleneckAssignment",
    "ChordlessCycle",
    "Clustering",
    "Colouring",
    "ColouringAlgorithm",
    "Condensation",
    "CoreDecomposition",
    "CostedAssignment",
    "CutAlgorithm",
    "CutTree",
    "Cycle",
    "Digraph",
    "Disconnected",
    "DominatorTree",
    "Duals",
    "EdgeColouring",
    "EliminationAlgorithm",
    "Embedding",
    "EulerTrail",
    "FlowAlgorithm",
    "Forest",
    "GeneralMatching",
    "GlobalCut",
    "Graph",
    "HallViolator",
    "HoffmanBarrier",
    "ImplicationCycle",
    "InfiniteEdges",
    "InfinitePath",
    "KuratowskiSubdivision",
    "LargestWeightedMatching",
    "MaximumFlow",
    "ParallelEdgesError",
    "PerfectEliminationOrder",
    "StrongComponents",
    "TreeDecomposition",
    "TriangleCounts",
    "TrussDecomposition",
    "Unbalanced",
    "Unreachable",
    "WeightedMatching",
    "bottleneck_assignment",
    "clustering",
    "colour_edges",
    "condensation",
    "core_decomposition",
    "dense_forced_pair_costs",
    "dominator_tree",
    "euler_trail",
    "feasible_circulation",
    "forced_pair_costs",
    "global_minimum_cut",
    "greedy_colouring",
    "is_planar",
    "k_best_assignments",
    "maximal_cliques",
    "maximum_bipartite_matching",
    "maximum_cardinality_matching",
    "maximum_flow",
    "maximum_matching",
    "maximum_weight_matching",
    "minimum_arborescence",
    "minimum_assignment",
    "minimum_cut_tree",
    "minimum_spanning_forest",
    "minimum_weight_perfect_matching",
    "planarity",
    "recognise_chordal",
    "strongly_connected_components",
    "topological_order",
    "tree_decomposition",
    "triangle_counts",
    "truss_decomposition",
    "two_sat",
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
    graph: Graph | Digraph,
    capacities: npt.ArrayLike,
    source: int,
    sink: int,
    algorithm: FlowAlgorithm = "dinic",
) -> MaximumFlow | InfinitePath:
    """Returns a maximum flow from `source` to `sink`, from preview Dinic or
    push-relabel.

    `algorithm` chooses the solver: `"dinic"` for Dinic's blocking flows,
    `"push_relabel"` for push-relabel that takes the node with the highest
    label first, and `"push_relabel_fifo"` for push-relabel that takes nodes
    first in, first out. They match the command line's `--algorithm
    push-relabel` without and with `--fifo`. All three find the same value,
    cuts and `is_cut_unique` on `int64`, though the flows may differ.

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
    blocking flows of Dinic or the global relabellings of push-relabel.

    If every cut holds an infinite edge, the result is an `InfinitePath`, whose
    `arcs` run from the source to the sink along arcs of infinite capacity.

    Raises `ValueError` for an unknown algorithm, if `capacities` is not
    one-dimensional with one capacity per edge, if a capacity is NaN, negative
    infinity or negative, if a terminal is not a node of `graph`, if the
    terminals are one node, or if 4T is not finite, where T is the total of the
    finite capacities of edges that are not self-loops, so the largest `int64`
    total is 2**61 - 1. Raises `TypeError` for any other dtype or if `graph` is
    neither kind of graph.
    """
    return _native.maximum_flow(graph, _cost_array(capacities), source, sink, algorithm)


def global_minimum_cut(
    graph: Graph | Digraph, weights: npt.ArrayLike, algorithm: CutAlgorithm = "stoer_wagner"
) -> GlobalCut | InfiniteEdges:
    """Returns a global minimum cut of `graph`, from preview Stoer-Wagner or
    Hao-Orlin.

    `algorithm` chooses the solver: `"stoer_wagner"` takes a `Graph` only, and
    `"hao_orlin"` takes a `Graph` or a `Digraph`, as the command line's
    `--algorithm` does. On a `Graph` both find the same value.

    A cut splits the nodes into two nonempty sets. On a `Graph` its value is
    the total weight of the edges between them, and on a `Digraph` that of the
    edges that enter the side of `True`. Parallel edges add up, self-loops never
    cross, and a disconnected graph has a cut of zero. `GlobalCut.side` is a
    `bool` array that marks the side the crossing edges enter, which on a
    `Graph` is the side without node 0, and `GlobalCut.value` is summed in edge
    id order. On `float64` the cut is minimum up to rounding.

    If every cut holds an infinite edge, the result is an `InfiniteEdges`,
    whose `edges` are infinite edges in ascending order along which every node
    reaches every other, along their forward arcs on a `Digraph`. From
    Stoer-Wagner they form a spanning tree.

    Raises `ValueError` for an unknown algorithm, if `weights` is not
    one-dimensional with one weight per edge, if a weight is NaN, negative
    infinity or negative, if `graph` has fewer than two nodes, or if the total
    is past the range. Let T be the total of the finite weights of edges that
    are not self-loops. For Stoer-Wagner 2T must be finite, so the largest
    `int64` total is 2**62 - 1. For Hao-Orlin 4T' must be finite, where T' adds
    2T for each infinite edge that is not a self-loop, so with no infinite edge
    the largest `int64` total is 2**61 - 1. Raises `TypeError` for any other dtype, if `graph` is
    neither kind of graph, or if Stoer-Wagner is given a `Digraph`.
    """
    return _native.global_minimum_cut(graph, _cost_array(weights), algorithm)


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


def maximum_bipartite_matching(graph: Graph, is_right: npt.ArrayLike) -> BipartiteMatching:
    """Returns a maximum matching of `graph`, from preview Hopcroft-Karp.

    `is_right` holds one `bool` per node, `True` for the right side, and every
    edge but a self-loop must join the two sides. A disconnected graph may split
    in any way that fits, and any split gives a matching of the same size.
    Self-loops are never matched, a matching uses at most one of a set of
    parallel edges, and isolated nodes stay free.

    `BipartiteMatching.mates` holds, per node, the arc leaving it along its
    matched edge, or -1 if it is free. `edges` holds the matched edge ids and
    `cover` a König cover, both in ascending order and as read-only `int64`
    arrays. The cover has as many nodes as the matching has edges and holds an
    end of every edge but a self-loop, which proves that no matching is larger.

    Raises `ValueError` if `is_right` is not one-dimensional, if it does not
    have one flag per node, or if an edge that is not a self-loop has both ends
    on one side. Raises `TypeError` if `is_right` is not a sequence of `bool`,
    or if `graph` is a `Digraph`.
    """
    return _native.maximum_bipartite_matching(graph, is_right)


def maximum_matching(graph: Graph) -> GeneralMatching:
    """Returns a maximum matching of `graph`, which may be any graph, from
    preview Edmonds.

    Self-loops are never matched, a matching uses at most one of a set of
    parallel edges, and isolated nodes stay free.

    `GeneralMatching.mates` holds, per node, the arc leaving it along its
    matched edge, or -1 if it is free. `edges` holds the matched edge ids and
    `barrier` the Gallai-Edmonds set, both in ascending order and as read-only
    `int64` arrays. Through the Tutte-Berge formula the barrier proves that no
    matching is larger, and it depends on the graph alone, never on which
    maximum matching came back.

    Raises `TypeError` if `graph` is a `Digraph`.
    """
    return _native.maximum_matching(graph)


def minimum_assignment(graph: Graph, is_right: npt.ArrayLike, costs: npt.ArrayLike) -> Assignment | HallViolator:
    """Returns a least-cost assignment of `graph`, from the preview shortest
    augmenting path solver.

    An assignment is a matching that covers every node of the smaller side, and
    the left side counts as smaller on a tie. `is_right` holds one `bool` per
    node, `True` for the right side, as in `maximum_bipartite_matching`. Costs
    may be negative, and an infinite cost forbids its edge. A self-loop is never
    chosen, and of parallel edges the cheapest is, with the lowest id on equal
    costs. Zero nodes on either side give an empty assignment of cost zero.

    `Assignment.edges` holds the chosen edge ids in ascending order as a
    read-only `int64` array, and `Assignment.cost` is their total, summed in
    that order, an `int` or a `float` as `costs` chooses. `potentials` holds a
    potential per node, with the dtype of `costs`, which proves the assignment
    optimal: on `float64` only when the costs, the potentials and their sums are
    integers below 2**53. `scans` counts the nodes that the searches after the
    initialisation scanned.

    If no assignment covers the smaller side, the result is a `HallViolator`,
    whose `nodes` are nodes of that side, in ascending order, with fewer
    neighbours than members.

    On `float64` the search rounds, so the assignment can be suboptimal. Integer
    costs stay exact while kM is below 2**53, with k and M as below.

    Raises `ValueError` if `is_right` does not fit `graph`, as in
    `maximum_bipartite_matching`, if `costs` is not one-dimensional with one
    cost per edge, if a cost is NaN or negative infinity, even on a self-loop,
    or if kM is not finite. Here M is the largest magnitude of a finite cost on
    an edge that is not a self-loop, and k is 16 times the size of the smaller
    side, rounded up to a power of two, so the largest `int64` magnitude is
    2**59 - 1 for one node on the smaller side and 2**57 - 1 for three, and
    -(2**63 - 1) and -(2**63) are refused on any edge but a self-loop. Raises
    `TypeError` if `is_right` is not a sequence of `bool`, for any other dtype
    of `costs`, or if `graph` is a `Digraph`.
    """
    return _native.minimum_assignment(graph, is_right, _cost_array(costs))


def forced_pair_costs(graph: Graph, is_right: npt.ArrayLike, costs: npt.ArrayLike) -> list[int | float | None]:
    """Returns, per edge, the least cost of an assignment of `graph` that uses
    it, from the preview shortest augmenting path solver.

    Takes the input of `minimum_assignment` and solves it once. Entry `e` of the
    list is the forced cost of edge `e`, an `int` or a `float` as `costs`
    chooses, so unequal parallel edges get their own costs. It is `None` when no
    assignment covering the smaller side uses edge `e`: a self-loop, an infinite
    edge, an edge whose forcing leaves a node of the smaller side without a
    partner, and every edge when no assignment exists. A finite forced cost is
    never `None`, however large.

    Forced costs have the range and the rounding of `minimum_assignment`, and
    this raises what that function raises.
    """
    return _native.forced_pair_costs(graph, is_right, _cost_array(costs))


def dense_forced_pair_costs(costs: npt.ArrayLike) -> list[list[int | float | None]]:
    """Returns, per pair of a cost matrix, the least cost of an assignment that
    uses it, from the preview shortest augmenting path solver.

    `costs` is a two-dimensional array with one cost per row and column, and an
    infinite cost forbids its pair. An assignment pairs every row or every
    column, whichever are fewer, the rows on a tie. Entry `[r][c]` of the result
    is the forced cost of row `r` with column `c`, an `int` or a `float` as
    `costs` chooses, or `None` when no assignment uses that pair, a forbidden
    one included, and for every pair when no assignment exists.

    Forced costs have the range and the rounding of `minimum_assignment`, with
    the fewer of the rows and columns as the smaller side. Raises `ValueError`
    if `costs` is not two-dimensional, if a cost is NaN or negative infinity, if
    the costs are past that range, or if rows and columns together exceed
    2**32 - 1, and `TypeError` for any other dtype.
    """
    return _native.dense_forced_pair_costs(_cost_matrix(costs))


def _cost_matrix(costs: npt.ArrayLike) -> np.ndarray:
    """Returns `costs` as a two-dimensional array whose dtype is unchanged."""
    array = np.require(costs, requirements="A")
    if array.ndim != 2:
        raise ValueError(f"expected an array with 2 dimensions, not {array.ndim}")
    return array


def bottleneck_assignment(
    graph: Graph, is_right: npt.ArrayLike, costs: npt.ArrayLike
) -> BottleneckAssignment | HallViolator:
    """Returns an assignment of `graph` whose largest pair cost is least, from
    the preview threshold search.

    Takes the input of `minimum_assignment`. `BottleneckAssignment.edges` holds
    the chosen edge ids in ascending order as a read-only `int64` array, and
    `bottleneck` is their largest cost, an `int` or a `float` as `costs`
    chooses, or zero when the smaller side is empty. `violator` is the
    certificate: nodes of the smaller side, in ascending order as a read-only
    `int64` array, with fewer neighbours than members along the pairs that cost
    less than `bottleneck`, so no assignment has a smaller largest cost. It is
    empty when the smaller side is. Only comparisons touch the costs, so the
    result is exact on `float64` too.

    If no assignment covers the smaller side, the result is a `HallViolator`,
    as in `minimum_assignment`. Raises what `minimum_assignment` raises, costs
    past its range included.
    """
    return _native.bottleneck_assignment(graph, is_right, _cost_array(costs))


def k_best_assignments(
    graph: Graph, is_right: npt.ArrayLike, costs: npt.ArrayLike, k: int
) -> list[CostedAssignment] | HallViolator:
    """Returns the `k` cheapest distinct assignments of `graph`, from preview
    Murty partitioning.

    Takes the input of `minimum_assignment`. The list holds a
    `CostedAssignment` per assignment, in non-decreasing order of cost. Its
    `edges` are the chosen edge ids in ascending order as a read-only `int64`
    array, and its `cost` is their total, summed in that order, an `int` or a
    `float` as `costs` chooses. Two assignments are distinct when their edges
    differ, so parallel edges give distinct assignments. If fewer than `k`
    exist, the list holds them all, and with `k` zero it is empty. Equal costs
    come in a deterministic order. On `float64` the costs can round.

    If no assignment covers the smaller side, the result is a `HallViolator`,
    as in `minimum_assignment`, whatever `k` is. Raises what
    `minimum_assignment` raises, and `ValueError` if `k` is negative.
    """
    return _native.k_best_assignments(graph, is_right, _cost_array(costs), k)


def maximum_weight_matching(graph: Graph, weights: npt.ArrayLike) -> WeightedMatching:
    """Returns a matching of greatest weight of `graph`, of any size, from the
    preview weighted blossom.

    Weights may be negative or zero, an infinite weight makes its edge absent,
    and a self-loop is inert, whatever its weight. A matching uses at most one
    of a set of parallel edges.

    `WeightedMatching.mates` holds, per node, the arc leaving it along its
    matched edge, or -1 if it is free, and `edges` the matched edge ids in
    ascending order, both as read-only `int64` arrays. `weight` is their total,
    summed in that order, an `int` or a `float` as `weights` chooses.
    `duals` is the certificate that Rust's `check_maximum_weight` takes, and
    `Duals` describes its arrays.

    On `int64` the matching is exact. On `float64` the solve rounds, so it
    returns a valid matching that can fall short of the optimum, and its duals
    prove it only when the weights, the duals and their sums are integers below
    2**53. Integer weights stay exact while kW, as below, is below 2**53.

    Raises `ValueError` if `weights` is not one-dimensional with one weight per
    edge, if a weight is NaN or negative infinity, or if kW is not finite. Here
    W is the largest magnitude of a weight on an edge that is neither infinite
    nor a self-loop, and k is 16 times the node count, rounded up to a power of
    two, so the largest `int64` magnitude is 2**58 - 1 on two nodes and
    2**57 - 1 on three, and -(2**63 - 1) and -(2**63) are refused on any edge
    but a self-loop. Also raises `ValueError` if `graph` has 2**31 nodes or
    more, since a blossom needs an id that fits in 32 bits. Raises `TypeError`
    for any other dtype or if `graph` is a `Digraph`.
    """
    return _native.maximum_weight_matching(graph, _cost_array(weights))


def maximum_cardinality_matching(graph: Graph, weights: npt.ArrayLike) -> LargestWeightedMatching:
    """Returns a heaviest matching among the largest of `graph`, from the
    preview weighted blossom.

    The weights follow the rules of `maximum_weight_matching`, and an infinite
    weight makes its edge absent, so the size counts finite edges alone.

    `LargestWeightedMatching.matching` is a `WeightedMatching`, as
    `maximum_weight_matching` describes, whose duals Rust's
    `check_maximum_cardinality` takes together with `barrier`. `barrier` is the
    Gallai-Edmonds set of the finite edges, in ascending order as a read-only
    `int64` array, which proves that no matching of those edges is larger.

    On `int64` the matching is exact. On `float64` it can fall short of the
    optimum in weight or in size, under the rules of `maximum_weight_matching`.

    Raises `ValueError` and `TypeError` as `maximum_weight_matching` does.
    """
    return _native.maximum_cardinality_matching(graph, _cost_array(weights))


def minimum_weight_perfect_matching(graph: Graph, weights: npt.ArrayLike) -> WeightedMatching | Barrier:
    """Returns a perfect matching of least weight of `graph`, or proves that
    none exists, from the preview weighted blossom.

    A perfect matching covers every node, so a node with only self-loops or
    infinite edges rules one out, and the graph of no nodes has one, of no
    edges. The weights otherwise follow the rules of `maximum_weight_matching`.

    The result is a `WeightedMatching`, as `maximum_weight_matching` describes,
    whose `weight` is the total of the weights as given. Its `duals` are duals
    of the negated weights, which Rust's `check_minimum_perfect` takes. If no
    perfect matching exists, the result is a `Barrier`, whose `nodes` are the
    Gallai-Edmonds set of the finite edges, in ascending order.

    Whether a perfect matching exists is decided by counting alone, so the kind
    of result is exact on `float64` too, and a `WeightedMatching` is always
    perfect. On `float64` its weight can fall short of the least, under the
    rules of `maximum_weight_matching`, and its duals need not certify it.

    Raises `ValueError` and `TypeError` as `maximum_weight_matching` does, and
    the range applies to the weights as given, before any verdict that no
    perfect matching exists.
    """
    return _native.minimum_weight_perfect_matching(graph, _cost_array(weights))


def strongly_connected_components(graph: Digraph) -> StrongComponents:
    """Returns the strongly connected components of `graph`, from preview Tarjan.

    Two nodes share a component when each reaches the other along edges, and a
    node on no cycle is a component of its own. `StrongComponents.count` is the
    number of components, and `labels` holds each node's component as a
    read-only `int64` array. Components count from 0 in a topological order of
    the condensation, so no edge runs from a higher label to a lower one. The
    labels depend only on which edges exist, never on their order. Self-loops
    and parallel edges change nothing.

    Raises `TypeError` if `graph` is a `Graph`.
    """
    return _native.strongly_connected_components(graph)


def topological_order(graph: Digraph) -> npt.NDArray[np.int64] | Cycle:
    """Returns the nodes of `graph` in an order that runs every edge forward, or
    a `Cycle` that shows no such order exists, from preview Tarjan.

    The order is a read-only `int64` array of node ids. A self-loop is inert, so
    it is not a cycle and puts no constraint on the order: look for edges with
    equal ends if `x before x` is a contradiction for you. `Cycle.arcs` holds
    the cycle's forward arcs in order as a read-only `int64` array, where arc
    `2e` runs along edge `e`. The cycle has at least two edges and no repeated
    node.

    Raises `TypeError` if `graph` is a `Graph`.
    """
    return _native.topological_order(graph)


def condensation(graph: Digraph) -> Condensation:
    """Returns `graph` with each strongly connected component contracted to a
    node, from preview Tarjan.

    `Condensation.graph` is a `Digraph` whose node `c` is component `c`, so each
    of its edges runs from a lower id to a higher one and it has no cycle.
    Every edge of `graph` between two components stays, so it can have parallel
    edges, while self-loops and edges inside a component leave none.
    `input_edges` holds, per edge of the contracted graph, the edge of `graph`
    it stands for, in ascending order, and `labels` holds each node's component
    as `strongly_connected_components` numbers it. Both are read-only `int64`
    arrays.

    Raises `TypeError` if `graph` is a `Graph`.
    """
    return _native.condensation(graph)


def minimum_arborescence(graph: Digraph, weights: npt.ArrayLike, root: int) -> Arborescence | Unreachable:
    """Returns a minimum arborescence of `graph` from `root`, from preview
    Tarjan.

    An arborescence gives every node but the root one edge entering it, so that
    following them back from any node ends at the root. `root` is a node id from
    0, unlike the command line's `--root`, which counts from 1. An arc is usable
    when its weight is finite, it is no self-loop and it does not enter the
    root, and only usable arcs exist for the solve. Weights may have any sign.

    `Arborescence.edges` holds the chosen edge ids in ascending order as a
    read-only `int64` array, and `weight` is their total, summed in that order,
    an `int` or a `float` as `weights` chooses. `dual_parents` and `dual_values`
    hold the duals that Rust's `check_optimal` takes, one entry per set. Set `i`
    is node `i` alone for `i` below the node count, and each later set is a
    contracted cycle, which comes after its members. `dual_parents[i]` is the
    contracted set that holds set `i`, or -1, as an `int64` array, and
    `dual_values[i]` its value, with the dtype of `weights`.

    If the root cannot reach every node along usable arcs, the result is an
    `Unreachable`, whose `nodes` hold every such node in ascending order.

    On `int64` the result is exact. On `float64` the solve rounds, so it returns
    an arborescence that can be slightly heavier than the lightest, and its
    duals prove it minimum only when the weights are integers and 4nW, as
    below, is below 2**53. An `Unreachable` result is exact on `float64` too.

    Raises `ValueError` if `weights` is not one-dimensional with one weight per
    edge, if a weight is NaN or negative infinity, on any edge, if `root` is not
    a node of `graph`, which holds for every root of a graph with no nodes, or
    if kW is not finite. Here W is the largest magnitude of a weight on a usable
    arc and k is 16 times the node count, rounded up to a power of two, so the
    largest `int64` magnitude is 2**58 - 1 on two nodes and 2**57 - 1 on three,
    and -(2**63 - 1) and -(2**63) are refused on a usable arc. Weights on
    self-loops, on arcs into the root and infinite weights are exempt from that
    range. Raises `TypeError` for any other dtype or if `graph` is a `Graph`.
    """
    return _native.minimum_arborescence(graph, _cost_array(weights), root)


def core_decomposition(graph: Graph) -> CoreDecomposition:
    """Returns the core number of every node of `graph` and a degeneracy order,
    from preview Batagelj-Zaversnik.

    A node's core number is the largest k such that it lies in a subgraph where
    every node has at least k neighbours. Degrees count distinct neighbours, so
    self-loops and parallel edges change nothing. `CoreDecomposition.core_numbers`
    holds each node's core number and `order` every node once, in the order the
    peeling removed them, both as read-only `int64` arrays. Core numbers never
    fall along the order, and each node has at most `degeneracy` neighbours after
    it. `degeneracy` is the largest core number, or 0 for a graph with no nodes.

    Raises `TypeError` if `graph` is a `Digraph`.
    """
    return _native.core_decomposition(graph)


def greedy_colouring(graph: Graph, algorithm: ColouringAlgorithm = "dsatur") -> Colouring:
    """Returns a proper colouring of `graph` from a preview greedy heuristic,
    with a clique that bounds the number of colours from below.

    `algorithm` chooses the heuristic: `"dsatur"` for Brelaz's DSATUR,
    `"largest_first"` for nodes by falling degree, `"smallest_last"` for the
    reverse of the degeneracy order of `core_decomposition`, and `"rlf"` for
    Leighton's recursive largest first. Self-loops are ignored and parallel
    edges count once.

    `Colouring.colours` holds each node's colour as a read-only `int64` array,
    and adjacent nodes have different colours. `colour_count` is the number of
    colours, each from 0 up to it used. `clique` holds a clique found greedily
    from a node of largest degree, in the order it was found, as a read-only
    `int64` array. Every colouring needs at least as many colours as it has
    nodes, so when `colour_count` equals its length the colouring is optimal.
    The results match the command line's `--algorithm` choice of the same name.

    Raises `ValueError` for an unknown algorithm and `TypeError` if `graph` is a
    `Digraph`.
    """
    return _native.greedy_colouring(graph, algorithm)


def recognise_chordal(graph: Graph) -> PerfectEliminationOrder | ChordlessCycle:
    """Decides whether `graph` is chordal, from preview maximum cardinality
    search, and returns a perfect elimination order or a chordless cycle.

    A graph is chordal when every cycle of four or more nodes has a chord.
    Self-loops and parallel edges change nothing. On a chordal graph the result
    is a `PerfectEliminationOrder`, whose `order` holds every node once, each
    with its neighbours after it joined to each other. Its `colouring` is a
    `Colouring` with as few colours as possible, whose `clique` is a largest
    clique in ascending order, so the two have the same size. `independent_set`
    is a largest independent set in ascending order.

    Otherwise the result is a `ChordlessCycle`, whose `nodes` hold a cycle of
    four or more nodes in walking order: each is joined to the next and the last
    to the first, and no other two are joined. Every array is a read-only
    `int64` array.

    Raises `TypeError` if `graph` is a `Digraph`.
    """
    return _native.recognise_chordal(graph)


def tree_decomposition(graph: Graph, algorithm: EliminationAlgorithm = "min_fill") -> TreeDecomposition:
    """Returns a tree decomposition of `graph` from a preview greedy elimination
    order.

    `algorithm` chooses the next node to eliminate: `"min_fill"` takes the one
    that adds the fewest fill edges, and `"min_degree"` the one with the fewest
    remaining neighbours, the lowest id on a tie for both. Self-loops and
    parallel edges change nothing.

    `TreeDecomposition.order` holds the nodes in the order of elimination. Bag
    `i` holds `order[i]` and its later neighbours in the fill graph, which are
    `bag_nodes[bag_offsets[i]:bag_offsets[i + 1]]` in ascending order. `edges`
    is a read-only `int64` array of shape `(k, 2)` whose rows join two bags by
    index and form a tree on the bags, even when `graph` is disconnected. `width` is the size of the largest bag
    minus one, or 0 for a graph with no nodes, and bounds the treewidth from
    above. Every array is a read-only `int64` array.

    Raises `ValueError` for an unknown algorithm and `TypeError` if `graph` is a
    `Digraph`.
    """
    return _native.tree_decomposition(graph, algorithm)


def maximal_cliques(graph: Graph, limit: int | None = None) -> list[npt.NDArray[np.int64]]:
    """Returns the maximal cliques of `graph`, from preview Eppstein-Löffler-Strash
    enumeration.

    A clique is a set of nodes, each adjacent to all the others, and it is
    maximal when no other node is adjacent to all of its nodes. Self-loops and
    parallel edges change nothing, an isolated node is a maximal clique of its
    own, and a graph with no nodes has none. Each clique is a read-only `int64`
    array of its nodes in ascending order. The list holds the cliques in the
    order the enumeration finds them, which is deterministic but not part of
    the contract.

    With a `limit`, the enumeration stops once it has found that many, so the
    list holds `limit` cliques, or all of them if there are fewer, and with
    `limit` zero it is empty. The number of maximal cliques can grow
    exponentially with the number of nodes, and every one returned is held in
    memory.

    Raises `ValueError` if `limit` is negative and `TypeError` if `graph` is a
    `Digraph`.
    """
    return _native.maximal_cliques(graph, limit)


def colour_edges(graph: Graph) -> EdgeColouring:
    """Returns an edge colouring of `graph`, from preview alternating paths on a
    bipartite graph and preview Misra-Gries on any other.

    Edges that share a node have different colours. A bipartite graph, parallel
    edges included, gets as many colours as its largest degree, which is the
    fewest, and any other graph at most one more. A self-loop has no colour and
    adds nothing to a degree.

    `EdgeColouring.colours` holds each edge's colour as a read-only `int64`
    array, or -1 for a self-loop. `colour_count` is the number of colours, each
    from 0 up to it used, and `maximum_degree` the most edges other than
    self-loops at one node. Every edge colouring needs at least
    `maximum_degree` colours, so when the two are equal the colouring is
    optimal. Otherwise it may have one colour more than the fewest.

    Raises `ParallelEdgesError`, a `ValueError` that names two parallel edges,
    if `graph` has parallel edges and is not bipartite, and `TypeError` if
    `graph` is a `Digraph`.
    """
    return _native.colour_edges(graph)


def planarity(graph: Graph) -> Embedding | KuratowskiSubdivision:
    """Decides whether `graph` can be drawn in the plane without crossings, from
    the preview left-right test, and returns such a drawing or a proof that none
    exists.

    On a planar graph the result is an `Embedding`. Its `rotation` holds every
    arc once, as a read-only `int64` array: those that leave node 0 in clockwise
    order, then those that leave node 1, and so on. Arc `2e` runs along edge `e`
    from its first end to its second, and arc `2e + 1` runs back. `face_count`
    is the number of faces of the drawing, the outer one included.

    Otherwise the result is a `KuratowskiSubdivision`, whose `edges` are the ids
    of edges of `graph`, in ascending order as a read-only `int64` array. They
    form the graph that its `graph` names, `"K5"` or `"K3,3"`, with each edge
    replaced by a path. No edge can be left out, though `graph` may hold a
    smaller subdivision elsewhere.

    Self-loops and parallel edges do not change the verdict, but the rotation
    includes them. Finding the subdivision can take quadratic time, so call
    `is_planar` when only the verdict matters.

    Raises `TypeError` if `graph` is a `Digraph`.
    """
    return _native.planarity(graph)


def is_planar(graph: Graph) -> bool:
    """Returns whether `graph` can be drawn in the plane without crossings, from
    the preview left-right test.

    The verdict is that of `planarity`, without the drawing or the subdivision
    that proves it.

    Raises `TypeError` if `graph` is a `Digraph`.
    """
    return _native.is_planar(graph)


def triangle_counts(graph: Graph | Digraph) -> TriangleCounts:
    """Returns the triangles of the simple graph underneath `graph`, from the
    preview edge iterator.

    A triangle is three nodes, each adjacent to the other two. Self-loops add
    nothing and parallel edges count once, and a `Digraph` counts as the
    undirected graph underneath it, so opposite edges count once too.
    `TriangleCounts.per_node` holds the number of triangles that hold each node
    as a read-only `int64` array, and `total` is the number of triangles, an
    `int`. Both are exact.

    Raises `TypeError` if `graph` is neither kind of graph.
    """
    return _native.triangle_counts(graph)


def clustering(graph: Graph | Digraph) -> Clustering:
    """Returns the clustering of the simple graph underneath `graph`, from the
    preview edge iterator, with the meanings of NetworkX's `clustering`,
    `average_clustering` and `transitivity`.

    The graph is read as `triangle_counts` reads it. `Clustering.local` holds
    each node's local clustering coefficient as a tuple of exact
    `fractions.Fraction` values: the number of edges among its neighbours over
    the number of pairs of them, and zero for a node of degree below two.
    `transitivity` is three times the number of triangles over the number of
    paths of two edges, an exact `Fraction`, zero when there is no such path.
    `average` is the mean of the local values, a `float`, which adds each
    exact value as a `float` in node id order and divides by the node count,
    and is zero for a graph with no nodes.

    Raises `TypeError` if `graph` is neither kind of graph.
    """
    return _native.clustering(graph)


def truss_decomposition(graph: Graph | Digraph) -> TrussDecomposition:
    """Returns the truss number of every edge of the simple graph underneath
    `graph`, from preview Wang-Cheng peeling.

    The k-truss, for k of two or more, is the largest subgraph in which every
    pair of adjacent nodes is in at least k - 2 triangles inside it, and a
    pair's truss number is the largest k whose k-truss holds it. The graph is
    read as `triangle_counts` reads it, so parallel edges, and on a `Digraph`
    opposite edges, are one pair, and a self-loop is no pair.

    `TrussDecomposition.truss_numbers` holds each edge's truss number, its
    pair's, or -1 for a self-loop. `order` has shape `(k, 2)`, with a row per
    distinct pair, lower node first, in the order the peeling removed them,
    along which truss numbers never fall. Both are read-only `int64` arrays.
    `max_truss` is the largest truss number, or 0 for a graph with no pair.

    Raises `TypeError` if `graph` is neither kind of graph.
    """
    return _native.truss_decomposition(graph)


def dominator_tree(graph: Digraph, root: int) -> DominatorTree:
    """Returns the dominator tree of `graph` from `root`, with a low-high order
    that certifies it, from preview Lengauer-Tarjan.

    A node `d` dominates a node `v` when every path from the root to `v` passes
    through `d`, and `v`'s immediate dominator is the closest of its dominators
    other than itself. `root` is a node id from 0, unlike the command line's
    `--root`, which counts from 1. Self-loops, arcs into the root and arcs from
    nodes the root cannot reach change nothing, and parallel arcs count as one.

    `DominatorTree.immediate_dominators` holds each node's immediate dominator,
    or -1 for the root and for every node the root cannot reach.
    `low_high_order` is a preorder of the tree over the reachable nodes, in
    which every node but the root has an arc from its immediate dominator, or
    arcs from a node before it and from a node after it that it does not
    dominate. Rust's `check_low_high` confirms both without computing
    dominators. Both are read-only `int64` arrays. `depth_sum` is the sum of
    the reachable nodes' depths in the tree.

    Raises `ValueError` if `root` is not a node of `graph`, and `TypeError` if
    `graph` is a `Graph`.
    """
    return _native.dominator_tree(graph, root)


def two_sat(variable_count: int, clauses: Iterable[Iterable[int]]) -> npt.NDArray[np.bool_] | ImplicationCycle:
    """Returns an assignment that satisfies every clause, or an
    `ImplicationCycle` that shows none does, from preview Aspvall-Plass-Tarjan.

    The variables count from 1, as in a DIMACS `p cnf` file, unlike every other
    id here. Each clause is a sequence of one or two literals, where `v` is
    variable `v` and `-v` its negation, so a row of a NumPy array of shape
    `(m, 2)` is a clause too. A clause of one literal `l` is `l or l`.

    The assignment is a read-only `bool` array with entry `i` the value of
    variable `i + 1`. `ImplicationCycle.literals` holds signed literals and
    `clauses` the position of a clause, counted from 0, per literal, both as
    read-only `int64` arrays. Clause `clauses[i]` holds the negation of
    `literals[i]` and the next literal, the first after the last, so each
    literal implies the next. The cycle passes through some literal and its
    negation, so that variable can be neither true nor false.

    Raises `ValueError` if a clause has no literal or more than two, if a
    literal is 0 or names a variable beyond `variable_count`, or if
    `variable_count` exceeds 2**31 - 1. Raises `TypeError` if a clause is not a
    sequence of integers.
    """
    return _native.two_sat(variable_count, clauses)


def euler_trail(graph: Graph | Digraph) -> EulerTrail | Unbalanced | Disconnected:
    """Returns a trail that uses every edge of `graph` exactly once, or the
    reason that none exists, from preview Hierholzer.

    The trail is a circuit when one exists, and otherwise starts at a node of
    odd degree, or on a `Digraph` at the node with one more arc out than in.
    `EulerTrail.arcs` holds its arcs in order as a read-only `int64` array,
    where arc `2e` runs along edge `e` from its first end to its second and arc
    `2e + 1` runs back, and only forward arcs occur on a `Digraph`.
    `is_circuit` tells whether it ends where it starts. Parallel edges and
    self-loops are traversed like any other edge, and a graph without edges has
    the empty circuit.

    If no trail exists, the result is an `Unbalanced`, whose `nodes` hold the
    unbalanced nodes in ascending order when their imbalance adds up to more
    than two: the nodes of odd degree of a `Graph`, or the nodes of a `Digraph`
    whose out-degree and in-degree differ. Otherwise it is a `Disconnected`,
    whose `nodes` hold two nodes that both have an edge but no chain of edges
    joins, ignoring direction. Both are read-only `int64` arrays.

    Raises `TypeError` if `graph` is neither kind of graph.
    """
    return _native.euler_trail(graph)


def feasible_circulation(
    graph: Digraph,
    supplies: npt.ArrayLike,
    capacities: npt.ArrayLike,
    lower_bounds: npt.ArrayLike | None = None,
) -> npt.NDArray[np.int64] | HoffmanBarrier:
    """Returns a flow that keeps every edge between its lower bound and its
    capacity and meets every supply, or a `HoffmanBarrier` that shows none
    does, from preview circulation.

    The arguments are those of `campion.flow.ssp` without the costs, and all
    are `int64`: a supply per node, positive for what a node sends and negative
    for what it demands, which must sum to zero, and a capacity and an optional
    lower bound per edge, which defaults to zero. A capacity of `INF` is
    infinite. With every supply zero the flow is a circulation. A self-loop
    carries its lower bound.

    The flow is a read-only `int64` array, one entry per edge. If none exists,
    `HoffmanBarrier.nodes` holds the nodes of a set, in ascending order, as a
    read-only `int64` array: its requirement, the negative of its total supply,
    exceeds the capacities of the edges entering it less the lower bounds of
    the edges leaving it, so no flow meets the supplies. Rust's
    `check_barrier` confirms it.

    Raises `ValueError` if an array is not one-dimensional, if there is not a
    supply per node and a capacity and a lower bound per edge, if a lower bound
    is negative, `INF` or above its capacity, if the supplies do not sum to
    zero, or if the input is past the range on the page in `docs/algorithms`.
    Raises `TypeError` for any dtype but `int64` or if `graph` is not a
    `Digraph`.
    """
    return _native.feasible_circulation(
        graph,
        _cost_array(supplies),
        _cost_array(capacities),
        None if lower_bounds is None else _cost_array(lower_bounds),
    )
