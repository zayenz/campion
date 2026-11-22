"""Maximum clique, maximum independent set and minimum vertex cover on the
graphs of `campion.graph`.

Every solver takes a `campion.graph.Graph`, in which self-loops and parallel
edges are inert, and returns a `Result`. Its `nodes` are the set found, in
ascending order as a read-only `int64` array, so their number is the clique,
set or cover size. Node ids count from 0, as the command line's assignment
does.

A finished solve is `Status.Optimal`. A `time_limit` in seconds or a
`node_limit` of search nodes may stop it first, and then it is
`Status.Feasible` with the best set so far. A solve always keeps a set, so no
other status occurs. `Result.direction` is `Direction.Maximise` for maximum
clique and independent set and `Direction.Minimise` for minimum vertex cover,
and `Result.bound` is the proven bound on the best size in that direction: an
upper bound when maximising and a lower bound when minimising. An optimal
result's size is its own bound. A stopped maximum clique solve has the bound
of its DSATUR colouring, and a stopped maximum independent set or minimum
vertex cover solve has the bound of the linear relaxation or a clique
partition. The solvers are
deterministic, so a node limit stops a solve at the same point on every run,
and `Result.statistics` reports the search nodes visited and the seconds
elapsed.

Proofs are not available here; the command line and Rust write them for
maximum clique.

These are preview algorithms, so their API may still change.
"""

from ._campion import clique as _native
from .graph import Graph

Direction = _native.Direction
Status = _native.Status
Statistics = _native.Statistics
Result = _native.Result

__all__ = [
    "Direction",
    "Result",
    "Statistics",
    "Status",
    "max_clique",
    "max_independent_set",
    "min_vertex_cover",
]


def max_clique(graph: Graph, *, time_limit: float | None = None, node_limit: int | None = None) -> Result:
    """Returns a maximum clique of `graph`, from preview branch and bound with
    greedy colouring bounds over bitsets.

    A graph that the initial greedy clique and colouring bound settle is
    optimal under any limit, since its search visits no node.

    Raises `ValueError` for a negative, NaN or infinite `time_limit`, and
    `OverflowError` for a negative `node_limit`.
    """
    return _native.max_clique(graph, time_limit, node_limit)


def max_independent_set(graph: Graph, *, time_limit: float | None = None, node_limit: int | None = None) -> Result:
    """Returns a maximum independent set of `graph`, from preview degree,
    degree-2 folding, domination and twin reductions and the Nemhauser-Trotter
    kernel, followed by maximum clique on the complement of each remaining
    component.

    The limits cover the whole solve, and `statistics.nodes` counts the search
    nodes of every component. A stopped solve keeps the reductions' nodes and
    the best clique of each component searched so far.

    Raises `ValueError` if a component of the kernel has more than 2048 nodes,
    and for a `time_limit` or `node_limit` as `max_clique` does.
    """
    return _native.max_independent_set(graph, time_limit, node_limit)


def min_vertex_cover(graph: Graph, *, time_limit: float | None = None, node_limit: int | None = None) -> Result:
    """Returns a minimum vertex cover of `graph`: the nodes outside the set that
    preview `max_independent_set` finds.

    Its status, statistics, limits and errors are those of
    `max_independent_set`, and a stopped solve still returns a cover.
    """
    return _native.min_vertex_cover(graph, time_limit, node_limit)
