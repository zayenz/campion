"""Partitioned Boolean Quadratic Programming (PBQP).

A PBQP graph chooses one option for every node. Each option has a cost, each
edge has a matrix of costs for the option pairs of its two nodes, and the goal
is the lowest total.

Build a graph with `GraphBuilder` from NumPy arrays and pass it to `solve`. The
dtype of the arrays chooses the cost type, which is `int64` or `float64`. An
`int64` result is exact. A `float64` `Status.Optimal` means best under
floating-point arithmetic, and it is never certified.

An infinite cost forbids a choice. In an `int64` array it is `INF`, and in a
`float64` array it is `math.inf`. `INF` inside a `float64` array is an ordinary
large number.

The brute-force solver and the RN heuristic configurations are preview
algorithms, so their API may still change.
"""

from typing import Any, Literal, TypeAlias, overload

import numpy as np
import numpy.typing as npt

from ._campion import pbqp as _native

INF = _native.INF

Status = _native.Status
Statistics = _native.Statistics
Int64Graph = _native.Int64Graph
Float64Graph = _native.Float64Graph
Int64Result = _native.Int64Result
Float64Result = _native.Float64Result

BuildError = _native.BuildError
EmptyDomainError = _native.EmptyDomainError
InvalidCostError = _native.InvalidCostError
UnknownNodeError = _native.UnknownNodeError
SelfEdgeError = _native.SelfEdgeError
MatrixShapeError = _native.MatrixShapeError
OptionLabelCountError = _native.OptionLabelCountError
CostRangeError = _native.CostRangeError
TooManyAssignmentsError = _native.TooManyAssignmentsError

Config: TypeAlias = Literal["brute_force", "rn_llvm", "rn_early_llvm", "rn_early_ratio"]
CostArray: TypeAlias = npt.NDArray[np.int64] | npt.NDArray[np.float64]
Graph: TypeAlias = Int64Graph | Float64Graph
Result: TypeAlias = Int64Result | Float64Result

_NativeBuilder: TypeAlias = _native.Int64GraphBuilder | _native.Float64GraphBuilder

__all__ = [
    "INF",
    "BuildError",
    "Config",
    "CostArray",
    "CostRangeError",
    "EmptyDomainError",
    "Float64Graph",
    "Float64Result",
    "Graph",
    "GraphBuilder",
    "Int64Graph",
    "Int64Result",
    "InvalidCostError",
    "MatrixShapeError",
    "OptionLabelCountError",
    "Result",
    "SelfEdgeError",
    "Statistics",
    "Status",
    "TooManyAssignmentsError",
    "UnknownNodeError",
    "solve",
]


class GraphBuilder:
    """Collects the nodes and edges of a graph.

    The first array fixes the cost type, and later arrays must have the same
    dtype. Other dtypes raise `TypeError`, since nothing is cast implicitly.
    """

    def __init__(self) -> None:
        self._native: _NativeBuilder | None = None

    def add_node(self, costs: CostArray) -> int:
        """Adds a node with one cost per option and returns its id.

        The id is also the node's index in a result's `assignment`.
        """
        return self._selected_by(costs, ndim=1).add_node(costs.tolist())

    def add_edge(self, first: int, second: int, costs: CostArray) -> int:
        """Adds an edge and returns its id.

        `costs` has a row for each option of `first` and a column for each
        option of `second`.
        """
        builder = self._selected_by(costs, ndim=2)
        # The element type depends on the dtype, which ty cannot match to the builder.
        flat: Any = costs.ravel().tolist()
        rows, cols = costs.shape
        return builder.add_edge(first, second, rows, cols, flat)

    def label_node(self, node: int, label: str) -> None:
        """Sets the label of `node`, replacing any earlier one."""
        self._native_or_empty().label_node(node, label)

    def label_options(self, node: int, labels: list[str]) -> None:
        """Sets one label per option of `node`, replacing any earlier ones."""
        self._native_or_empty().label_options(node, labels)

    def build(self) -> Graph:
        """Checks and returns the graph.

        The builder is left empty, even if this raises, and its next array
        chooses the cost type again. With no array yet the graph is an empty
        `Int64Graph`. Use `isinstance` to narrow the result to one cost type.
        """
        builder = self._native_or_empty()
        self._native = None
        return builder.build()

    def _selected_by(self, costs: CostArray, ndim: int) -> _NativeBuilder:
        """Returns the native builder for `costs`, creating it for the first array."""
        if not isinstance(costs, np.ndarray):
            raise TypeError(f"costs must be a NumPy array, not {type(costs).__name__}")
        if costs.dtype == np.int64:
            selected = _native.Int64GraphBuilder
        elif costs.dtype == np.float64:
            selected = _native.Float64GraphBuilder
        else:
            raise TypeError(f"costs must have dtype int64 or float64, not {costs.dtype}")
        if costs.ndim != ndim:
            raise ValueError(f"costs must have {ndim} dimensions, not {costs.ndim}")

        if self._native is None:
            self._native = selected()
        elif not isinstance(self._native, selected):
            raise TypeError(f"costs must have the same dtype as earlier arrays, not {costs.dtype}")
        return self._native

    def _native_or_empty(self) -> _NativeBuilder:
        """Returns the native builder, or an empty one that leaves the cost type open."""
        return _native.Int64GraphBuilder() if self._native is None else self._native


@overload
def solve(
    graph: Int64Graph,
    *,
    config: Config = "brute_force",
    time_limit: float | None = None,
) -> Int64Result: ...
@overload
def solve(
    graph: Float64Graph,
    *,
    config: Config = "brute_force",
    time_limit: float | None = None,
) -> Float64Result: ...
def solve(
    graph: Graph,
    *,
    config: Config = "brute_force",
    time_limit: float | None = None,
) -> Result:
    """Solves `graph` with the preview solver that `config` names.

    `"brute_force"` enumerates every assignment. Reaching `time_limit`, in
    seconds, is a result and not an exception: the status is
    `Status.Feasible` with the best assignment so far, or `Status.Unknown`
    with none. A solve can take minutes and Ctrl-C has no effect until it
    returns, so set `time_limit` for a large graph.

    `"rn_llvm"`, `"rn_early_llvm"` and `"rn_early_ratio"` run the RN heuristic
    configurations of the same names in the registry, such as
    `pbqp.rn_llvm`. The result is `Status.Optimal` only if the reductions
    alone solve the graph. After a heuristic decision it is `Status.Feasible`
    without a lower bound, or `Status.Unknown` if the decisions reach an
    infinite cost. `statistics.nodes` counts those decisions. The heuristic
    takes no limits, so `time_limit` has no effect on it.

    An `Optimal` result has a lower bound equal to its cost, and an
    `Infeasible` one has `None` for the assignment, cost and lower bound. For
    `float64` graphs `Status.Optimal` means best under floating-point
    arithmetic, and it is never certified.

    Brute force raises `TooManyAssignmentsError` without searching if the
    graph has more than 2^30 assignments. Every config raises `ValueError`
    for an unknown `config` or a negative, NaN or infinite `time_limit`.
    """
    if config == "brute_force":
        return graph.solve_brute_force(time_limit)
    return graph.solve_heuristic(config, time_limit)
