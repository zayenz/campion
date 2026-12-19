"""Minimum-cost flow, transportation, b-matching and semi-assignment, and the
Chinese postman, on the graphs of `campion.graph`.

A network is a `campion.graph.Digraph` with a supply per node and, per edge, a
capacity, a cost and an optional lower bound, which defaults to zero. A
positive supply is what a node sends and a negative one what it demands, and
the supplies must sum to zero. A flow keeps each edge between its lower bound
and its capacity, and a solver finds one of least total cost. Nodes and edges
have the ids of the graph, counting from 0.

Supplies, lower bounds and capacities are `int64`, and a capacity of
`campion.graph.INF` puts no limit on its edge. The dtype of the costs chooses
the cost type, which is `int64` or `float64` in the machine's byte order;
network simplex and the Chinese postman take `int64` only. Other dtypes raise
`TypeError`, since nothing is cast implicitly. A list becomes the array NumPy
gives it. Results are read-only NumPy arrays.

Each solve returns one of three outcomes, each with its certificate:

- `OptimalFlow`: a flow per edge, a potential per node under which no residual
  arc has a negative reduced cost, and the flow's total cost.
- `InfeasibleCut`: a set of nodes whose net demand exceeds what can enter it.
- `UnboundedCycle`: a feasible flow and a cycle of infinite edges of negative
  total cost, along which the cost falls without limit.

Inputs are refused if a solve's sums could overflow, as the module
documentation of the Rust crate `campion_flow::network` describes. With `int64`
every result is exact. With `float64` each operation rounds, so a result is
optimal in the arithmetic of `float64`.

These are preview algorithms, so their API may still change.
"""

import numpy as np
import numpy.typing as npt

from ._campion import flow as _native
from .graph import Digraph, Graph

OptimalFlow = _native.OptimalFlow
InfeasibleCut = _native.InfeasibleCut
UnboundedCycle = _native.UnboundedCycle
Tour = _native.Tour
ClosedSet = _native.ClosedSet
BipartiteSolution = _native.BipartiteSolution

__all__ = [
    "BipartiteSolution",
    "ClosedSet",
    "InfeasibleCut",
    "OptimalFlow",
    "SspWorkspace",
    "Tour",
    "UnboundedCycle",
    "b_matching",
    "chinese_postman",
    "network_simplex",
    "semi_assignment",
    "ssp",
    "transportation",
]


def _values(values: npt.ArrayLike) -> np.ndarray:
    """Returns `values`, such as costs, as a one-dimensional array whose dtype is
    unchanged."""
    array = np.require(values, requirements="A")
    if array.ndim != 1:
        raise ValueError(f"expected an array with 1 dimension, not {array.ndim}")
    return array


def _optional_values(values: npt.ArrayLike | None) -> np.ndarray | None:
    return None if values is None else _values(values)


def ssp(
    graph: Digraph,
    supplies: npt.ArrayLike,
    capacities: npt.ArrayLike,
    costs: npt.ArrayLike,
    lower_bounds: npt.ArrayLike | None = None,
) -> OptimalFlow | InfeasibleCut | UnboundedCycle:
    """Returns a minimum-cost flow of the network, or the certificate that it is
    infeasible or unbounded, from preview successive shortest paths.

    `OptimalFlow.flows` holds each edge's flow, `potentials` each node's
    potential, with the dtype of `costs`, and `cost` the total cost.
    `InfeasibleCut.inside` is `True` for each node of the cut.
    `UnboundedCycle.flows` holds a feasible flow and `cycle` the edges of the
    negative cycle in order, the last entering the node that the first leaves.

    Raises `ValueError` if an array is not one-dimensional, if there is not a
    supply per node and a capacity, a cost and a lower bound per edge, if a
    lower bound is negative or above its capacity, if a cost is not finite, if
    the supplies do not sum to zero, if the input is out of range, if the
    optimal cost is not a finite cost, or if rounding on `float64` invalidates
    a negative cycle or the final potentials. Raises `TypeError` for any other dtype or
    if `graph` is not a `Digraph`.
    """
    return _native.ssp(graph, _values(supplies), _values(capacities), _values(costs), _optional_values(lower_bounds))


def network_simplex(
    graph: Digraph,
    supplies: npt.ArrayLike,
    capacities: npt.ArrayLike,
    costs: npt.ArrayLike,
    lower_bounds: npt.ArrayLike | None = None,
) -> OptimalFlow | InfeasibleCut | UnboundedCycle:
    """Returns a minimum-cost flow of the network, or the certificate that it is
    infeasible or unbounded, from preview network simplex.

    Costs are `int64` only. The outcomes are those of `ssp`, with the same
    optimal cost, though the flow and the potentials can differ.

    Raises `ValueError` as `ssp` does, except for rounding. Raises `TypeError`
    for any dtype of the costs but `int64`, and as `ssp` does.
    """
    return _native.network_simplex(
        graph, _values(supplies), _values(capacities), _values(costs), _optional_values(lower_bounds)
    )


class SspWorkspace:
    """The buffers of successive shortest paths and the potentials of its last
    solve, kept between solves.

    `solve` starts from zero potentials, as `ssp` does, and `solve_warm` from
    the potentials of the last solve, or those that `set_potentials` copied in,
    which suits many solves of close networks. `reoptimise` also starts from
    the flow of the last solve. Warm potentials are never trusted: if they do
    not fit the network, the solve starts from zeros, and a warm solve or a
    re-solve gives the same outcome and optimal cost as a cold one. The
    workspace keeps the flows and potentials of `int64` and of `float64` costs
    apart, and never the input arrays. Solves from several threads run one at
    a time.
    """

    def __init__(self) -> None:
        self._native = _native.SspWorkspace()

    def solve(
        self,
        graph: Digraph,
        supplies: npt.ArrayLike,
        capacities: npt.ArrayLike,
        costs: npt.ArrayLike,
        lower_bounds: npt.ArrayLike | None = None,
    ) -> OptimalFlow | InfeasibleCut | UnboundedCycle:
        """Solves the network from zero potentials, as `ssp` does, with its
        results and errors."""
        return self._solve(graph, supplies, capacities, costs, lower_bounds, start="cold")

    def solve_warm(
        self,
        graph: Digraph,
        supplies: npt.ArrayLike,
        capacities: npt.ArrayLike,
        costs: npt.ArrayLike,
        lower_bounds: npt.ArrayLike | None = None,
    ) -> OptimalFlow | InfeasibleCut | UnboundedCycle:
        """Solves the network from the held potentials of its cost type, with the
        results and errors of `ssp`. The flow can be another one of the same
        cost."""
        return self._solve(graph, supplies, capacities, costs, lower_bounds, start="warm")

    def reoptimise(
        self,
        graph: Digraph,
        supplies: npt.ArrayLike,
        capacities: npt.ArrayLike,
        costs: npt.ArrayLike,
        lower_bounds: npt.ArrayLike | None = None,
    ) -> OptimalFlow | InfeasibleCut | UnboundedCycle:
        """Solves the network again from the held flow and potentials of its
        cost type, those of the last solve whatever it returned, after any
        change of costs, bounds or supplies, with the results and errors of
        `ssp`.

        Each held flow is clamped into its edge's new bounds, and only what the
        change left unbalanced is sent, which after a small change is a few
        paths. Potentials that do not fit the network are replaced by zeros, as
        in `solve_warm`. Another graph with as many nodes and edges is solved
        correctly, with little gain, and one with another number of edges
        starts its flows at their lower bounds. Nothing checks that the graph is
        the same. The outcome and the optimal cost are those of `solve`, though
        the flow can be another one of the same cost.
        """
        return self._solve(graph, supplies, capacities, costs, lower_bounds, start="reoptimise")

    def set_potentials(self, potentials: npt.ArrayLike) -> None:
        """Replaces the held potentials of the cost type that the dtype of
        `potentials` chooses, for the next `solve_warm` or `reoptimise`.

        Raises `ValueError` if `potentials` is not one-dimensional and
        `TypeError` for any dtype but `int64` or `float64`.
        """
        self._native.set_potentials(_values(potentials))

    def _solve(
        self,
        graph: Digraph,
        supplies: npt.ArrayLike,
        capacities: npt.ArrayLike,
        costs: npt.ArrayLike,
        lower_bounds: npt.ArrayLike | None,
        *,
        start: str,
    ) -> OptimalFlow | InfeasibleCut | UnboundedCycle:
        return self._native.solve(
            graph,
            _values(supplies),
            _values(capacities),
            _values(costs),
            _optional_values(lower_bounds),
            start=start,
        )


def chinese_postman(graph: Graph | Digraph, weights: npt.ArrayLike) -> Tour | ClosedSet:
    """Returns a shortest closed walk that traverses every edge at least once,
    or a set of nodes that proves there is none, from the preview Chinese
    postman.

    A `Graph`'s edges may be walked either way and a `Digraph`'s only from
    source to target. Weights are `int64` and at least zero. `Tour.walk` holds
    the arcs of the walk in order, where arc `2e` traverses edge `e` from its
    first end to its second and arc `2e + 1` back, and `weight` is its total
    weight. A graph without edges has the empty walk. If the edges are not all
    connected, strongly on a `Digraph`, the result is a `ClosedSet` whose
    `inside` is `True` for each node of a set that no edge leaves, with edges
    both at it and away from it.

    Raises `ValueError` if `weights` is not one-dimensional with one weight per
    edge, if a weight is negative, or if the weights could overflow the walk's
    arithmetic. Raises `TypeError` for any dtype but `int64` or if `graph` is
    neither kind of graph.
    """
    return _native.chinese_postman(graph, _values(weights))


def transportation(
    supplies: npt.ArrayLike,
    demands: npt.ArrayLike,
    rows: npt.ArrayLike,
    columns: npt.ArrayLike,
    costs: npt.ArrayLike,
) -> BipartiteSolution | InfeasibleCut:
    """Returns the shipments of least cost that meet every row's supply and every
    column's demand exactly, or the cut that proves there are none, by preview
    successive shortest paths.

    Link `i` joins row `rows[i]` and column `columns[i]` and costs `costs[i]`
    per unit. `BipartiteSolution.solution` holds the shipment of each link,
    `cost` the total cost, and `flow` the `OptimalFlow` of the problem's
    network, whose node r is row r, node R + c is column c for R rows, and edge
    i is link i. An `InfeasibleCut` is in terms of that network.

    Raises `ValueError` if a supply or demand is negative, if the totals
    differ, if `rows`, `columns` and `costs` differ in length, if a link names
    a row or column that the problem lacks, or if the problem is out of range.
    Raises `TypeError` for the dtypes that `ssp` refuses.
    """
    return _native.transportation(_values(supplies), _values(demands), rows, columns, _values(costs))


def b_matching(
    row_degrees: npt.ArrayLike,
    column_degrees: npt.ArrayLike,
    rows: npt.ArrayLike,
    columns: npt.ArrayLike,
    costs: npt.ArrayLike,
) -> BipartiteSolution | InfeasibleCut:
    """Returns a perfect b-matching of least cost, a set of links on which each
    row and column lies exactly as many times as its degree, or the cut that
    proves there is none, by preview successive shortest paths.

    Links are as in `transportation`. `BipartiteSolution.solution` holds the
    chosen links in ascending order. The network is a circulation through a
    hub, its last node, as the Rust crate's `campion_flow::bipartite`
    describes, and `flow` and an `InfeasibleCut` are in its terms. Degrees with
    different totals give an `InfeasibleCut`.

    Raises `ValueError` if a degree is negative, and otherwise as
    `transportation` does. Raises `TypeError` as `transportation` does.
    """
    return _native.b_matching(_values(row_degrees), _values(column_degrees), rows, columns, _values(costs))


def semi_assignment(
    row_count: int,
    lower_quotas: npt.ArrayLike,
    upper_quotas: npt.ArrayLike,
    rows: npt.ArrayLike,
    columns: npt.ArrayLike,
    costs: npt.ArrayLike,
) -> BipartiteSolution | InfeasibleCut:
    """Returns an assignment of least cost of each row to exactly one column
    along a link, with each column's count of rows between its lower and upper
    quota, or the cut that proves there is none, by preview successive shortest
    paths.

    An upper quota of `campion.graph.INF` puts no limit on its column. Links are
    as in `transportation`, and the network as in `b_matching`.
    `BipartiteSolution.solution` holds the column of each row.

    Raises `ValueError` if a quota is negative or its lower bound is above its
    upper bound, if the quotas differ in length, and otherwise as
    `transportation` does. Raises `TypeError` as `transportation` does.
    """
    return _native.semi_assignment(
        row_count, _values(lower_quotas), _values(upper_quotas), rows, columns, _values(costs)
    )
