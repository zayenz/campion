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

Or read a graph with `read_opengm` from an HDF5 file of an OpenGM model.

`solve` runs exact branch and bound unless another config is named:
`"dfs_bab_wdeg_edac_lap"` for an `int64` graph and `"dfs_bab_wdeg_edac"` for a
`float64` one. The brute-force solver, the RN heuristic configurations,
fusion and the exact solver configurations, among them parallel hybrid
best-first search on several threads, are preview algorithms, so their API
may still change.

For an `int64` graph, an exact config can also write a VeriPB proof of the
result's bounds, with `solve(graph, proof=ProofFiles(opb, proof))`.
"""

from collections.abc import Callable, Sequence
from dataclasses import dataclass
from os import PathLike
from pathlib import Path
from typing import Any, Literal, TypeAlias, overload

import numpy as np
import numpy.typing as npt

from ._campion import Cancellation
from ._campion import pbqp as _native

INF = _native.INF

Assign = _native.Assign
Remove = _native.Remove
Direction = _native.Direction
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

Config: TypeAlias = Literal[
    "brute_force",
    "rn_llvm",
    "rn_early_llvm",
    "rn_early_ratio",
    "fusion",
    "dfs_bab",
    "dfs_bab_wdeg_edac",
    "dfs_bab_wdeg_edac_alt",
    "dfs_bab_wdeg_edac_ls",
    "dfs_bab_wdeg_edac_lap",
    "phbfs_wdeg_edac",
]
Assumption: TypeAlias = Assign | Remove
CostArray: TypeAlias = npt.NDArray[np.int64] | npt.NDArray[np.float64]
_StrPath: TypeAlias = str | PathLike[str]
Graph: TypeAlias = Int64Graph | Float64Graph
Result: TypeAlias = Int64Result | Float64Result

_NativeBuilder: TypeAlias = _native.Int64GraphBuilder | _native.Float64GraphBuilder

_EXACT_CONFIGS = (
    "dfs_bab",
    "dfs_bab_wdeg_edac",
    "dfs_bab_wdeg_edac_alt",
    "dfs_bab_wdeg_edac_ls",
    "dfs_bab_wdeg_edac_lap",
    "phbfs_wdeg_edac",
)

__all__ = [
    "INF",
    "Assign",
    "Assumption",
    "BuildError",
    "Config",
    "CostArray",
    "CostRangeError",
    "Direction",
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
    "ProofFiles",
    "Remove",
    "Result",
    "SelfEdgeError",
    "Statistics",
    "Status",
    "TooManyAssignmentsError",
    "UnknownNodeError",
    "read_opengm",
    "solve",
]


@dataclass(frozen=True)
class ProofFiles:
    """Where an exact solve writes its OPB model and the VeriPB proof of its result."""

    opb: _StrPath
    proof: _StrPath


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
def read_opengm(path: _StrPath) -> Float64Graph: ...
@overload
def read_opengm(path: _StrPath, dtype: type[np.float64]) -> Float64Graph: ...
@overload
def read_opengm(path: _StrPath, dtype: type[np.int64]) -> Int64Graph: ...
def read_opengm(path: _StrPath, dtype: type[np.float64] | type[np.int64] = np.float64) -> Graph:
    """Reads an OpenGM model of order 2 from its HDF5 file, usually named `.h5`.

    Variable `i` of the model becomes node `i`, and its energies become costs.
    A `float64` graph keeps each energy. An `int64` graph counts in millionths:
    each energy is multiplied by 10^6 and rounded to the nearest integer, so a
    result's cost divided by 10^6 is the energy. An infinite energy forbids its
    options under both.

    The file is read as it is, so unlike the command line it may not be
    compressed. Raises `ValueError` for a file that is damaged or not an OpenGM
    model, has a factor of three or more variables, or uses an unsupported
    function type or part of HDF5, and `OSError` if the file cannot be read.
    """
    if dtype is np.int64:
        return Int64Graph.read_opengm(Path(path).read_bytes())
    if dtype is np.float64:
        return Float64Graph.read_opengm(Path(path).read_bytes())
    raise TypeError(f"dtype must be numpy.int64 or numpy.float64, not {dtype!r}")


@overload
def solve(
    graph: Int64Graph,
    *,
    config: Config | None = None,
    time_limit: float | None = None,
    node_limit: int | None = None,
    seed: int | None = None,
    local_search_moves: int | None = None,
    threads: int | None = None,
    assumptions: Sequence[Assumption] = (),
    warm_start: Sequence[int] | None = None,
    on_solution: Callable[[int, list[int]], object] | None = None,
    on_bound: Callable[[int], object] | None = None,
    proof: ProofFiles | None = None,
    cancellation: Cancellation | None = None,
) -> Int64Result: ...
@overload
def solve(
    graph: Float64Graph,
    *,
    config: Config | None = None,
    time_limit: float | None = None,
    node_limit: int | None = None,
    seed: int | None = None,
    local_search_moves: int | None = None,
    threads: int | None = None,
    assumptions: Sequence[Assumption] = (),
    warm_start: Sequence[int] | None = None,
    on_solution: Callable[[float, list[int]], object] | None = None,
    on_bound: Callable[[float], object] | None = None,
    proof: ProofFiles | None = None,
    cancellation: Cancellation | None = None,
) -> Float64Result: ...
def solve(
    graph: Graph,
    *,
    config: Config | None = None,
    time_limit: float | None = None,
    node_limit: int | None = None,
    seed: int | None = None,
    local_search_moves: int | None = None,
    threads: int | None = None,
    assumptions: Sequence[Assumption] = (),
    warm_start: Sequence[int] | None = None,
    on_solution: Callable[[Any, list[int]], object] | None = None,
    on_bound: Callable[[Any], object] | None = None,
    proof: ProofFiles | None = None,
    cancellation: Cancellation | None = None,
) -> Result:
    """Solves `graph` with the preview solver that `config` names.

    Without a `config`, an `int64` graph runs `"dfs_bab_wdeg_edac_lap"` and a
    `float64` graph `"dfs_bab_wdeg_edac"`. These defaults follow measurements
    and can change; a named config keeps its meaning. `"dfs_bab_wdeg_edac"` is
    exact depth-first branch and bound with dom/wdeg ordering and EDAC,
    `pbqp.dfs_bab_wdeg_edac`, and `"dfs_bab_wdeg_edac_lap"` adds the LAP
    clique bound, `pbqp.dfs_bab_wdeg_edac_lap`. `"dfs_bab_wdeg_edac_alt"` also
    propagates the root in the reverse DAC order,
    `pbqp.dfs_bab_wdeg_edac_alt`, and `"dfs_bab"` runs the same search with
    LLVM's ordering and AC*, `pbqp.dfs_bab`. `"dfs_bab_wdeg_edac_ls"`,
    `pbqp.dfs_bab_wdeg_edac_ls`, improves the RN seed by 10,000 moves of
    descent before the search, and only it takes `local_search_moves`, a
    positive number of moves to use instead. `"phbfs_wdeg_edac"`,
    `pbqp.phbfs_wdeg_edac`, runs the propagation and ordering of
    `"dfs_bab_wdeg_edac"` as hybrid best-first search on `threads` worker
    threads that share its open nodes, and only it takes `threads`, which it
    needs: a positive count. Above one thread its search nodes, solutions and
    bounds vary from run to run, but a proved optimum's cost does not. A
    `time_limit` that interrupts any of these searches gives a `Feasible` or
    `Unknown` result, with the best lower bound it proved; a search that
    finished keeps its proof. Only these six configs take the incremental
    arguments:

    - `assumptions`: `Assign` and `Remove` constraints that hold for the
      whole solve. The result is the best assignment that satisfies them.
      The heuristics that seed the search keep to them too.
    - `warm_start`: an assignment that satisfies the assumptions and seeds
      the search's upper bound. It is never passed to `on_solution`.
    - `on_solution(cost, assignment)`: called for each solution cheaper than
      every one before.
    - `on_bound(bound)`: called each time the lower bound rises. The bound
      is a lower bound because PBQP minimises.
    - `proof`: the two output paths. The solver writes
      the OPB model of the graph under the assumptions and a VeriPB proof of
      the result's bounds. The two files must differ. Only `int64` graphs
      have exact costs and take it, and a solve with a proof takes no
      callbacks. `"phbfs_wdeg_edac"` writes no proof, since proofs log a
      sequential search. A refused solve leaves both files untouched.
      The two files are replaced separately after the writes succeed.
      After an `OSError`, verify the pair before using it.
    - `cancellation`: a `campion.Cancellation` that another thread may
      cancel while the solve runs. The solve then stops as it would at its
      time limit, with a `Feasible` result holding the best solution or an
      `Unknown` one; a search that finished keeps its proof.

    The solve releases the GIL, and takes it back for each callback, which
    runs on the calling thread, also when `"phbfs_wdeg_edac"` searches on
    other threads. An exception in a callback stops the solve,
    no callback runs after it, and `solve` raises it.

    `"brute_force"` enumerates every assignment. Reaching `time_limit`, in
    seconds, is a result and not an exception: the status is
    `Status.Feasible` with the best assignment so far, or `Status.Unknown`
    with none. A solve can take minutes and Ctrl-C has no effect until it
    returns, so set `time_limit` for a large graph. To interrupt an exact
    solve, run it on a worker thread with a `cancellation` and cancel it
    from the main thread.

    `"rn_llvm"`, `"rn_early_llvm"` and `"rn_early_ratio"` run the RN heuristic
    configurations of the same names in the registry, such as
    `pbqp.rn_llvm`. The result is `Status.Optimal` only if the reductions
    alone solve the graph. After a heuristic decision it is `Status.Feasible`,
    or `Status.Unknown` if the decisions reach an infinite cost, and `bound`
    is the cost that the reductions showed every assignment pays before the
    first decision. `statistics.nodes` counts those decisions. The heuristic
    takes no limits, so `time_limit` has no effect on it.

    `"fusion"`, `pbqp.fusion`, fuses pairs of solutions from a pool that RN,
    local search and beam RN fill. It proves nothing: the result is
    `Status.Feasible` without a lower bound, or `Status.Unknown`. `seed`, 0 by
    default, seeds its random draws. It stops by itself, at `time_limit` or
    after `node_limit` search nodes. Only fusion takes `seed` and
    `node_limit`, and the same graph, seed and node limit give the same
    result on every run.

    A result's `bound` is the proven bound on the optimum in its `direction`,
    which is always `Direction.Minimise`, so the bound is a lower bound. An
    `Optimal` result has a bound equal to its cost, and an `Infeasible` one
    has `None` for the assignment, cost and bound. For
    `float64` graphs `Status.Optimal` means best under floating-point
    arithmetic, and it is never certified.

    Brute force raises `TooManyAssignmentsError` without searching if the
    graph has more than 2^30 assignments. Every config raises `ValueError`
    for an unknown `config` or a negative, NaN or infinite `time_limit`, and
    for a `seed`, `node_limit`, `local_search_moves` or `threads` given to a
    config that does not take it.
    The exact configs raise `ValueError` for an assumption outside the graph
    or an invalid warm start, and for a proof with a `float64` graph, with
    callbacks, with the same file for both or with `"phbfs_wdeg_edac"`, which
    also raises it without a positive `threads`. The other configs raise it if
    they get an incremental argument, such as a cancellation, or a proof. Writing a proof raises `OSError` if a file cannot be written.
    """
    name = "the default config" if config is None else f"config {config!r}"
    if config != "fusion" and (seed is not None or node_limit is not None):
        raise ValueError(f"{name} takes no seed or node limit")
    if config != "dfs_bab_wdeg_edac_ls" and local_search_moves is not None:
        raise ValueError(f"{name} takes no local-search moves")
    if config != "phbfs_wdeg_edac" and threads is not None:
        raise ValueError(f"{name} takes no thread count")
    if config == "phbfs_wdeg_edac" and threads is None:
        raise ValueError(f"{name} needs a thread count")
    if config is None or config in _EXACT_CONFIGS:
        files = None if proof is None else (proof.opb, proof.proof)
        return graph.solve_exact(
            config,
            time_limit,
            assumptions,
            warm_start,
            on_solution,
            on_bound,
            files,
            local_search_moves,
            threads,
            cancellation,
        )
    if (
        assumptions
        or warm_start is not None
        or on_solution is not None
        or on_bound is not None
        or proof is not None
        or cancellation is not None
    ):
        raise ValueError(f"{name} takes no assumptions, warm start, callbacks, proof or cancellation")
    if config == "fusion":
        return graph.solve_fusion(0 if seed is None else seed, time_limit, node_limit)
    if config == "brute_force":
        return graph.solve_brute_force(time_limit)
    return graph.solve_heuristic(config, time_limit)
