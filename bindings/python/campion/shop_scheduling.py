"""Shop scheduling: jobs of operations on machines in a flow, job or open shop,
minimising the makespan.

An `Instance` has jobs, each a sequence of operations, one per visit to a
machine. In a flow shop every job visits machines 0 to m - 1 in that order, in
a job shop each job follows its own route, and in an open shop the solution
chooses each job's order. Build one with `InstanceBuilder`, whose shop is named
as in Campion's native format: `"flow"`, `"job"` or `"open"`. Or read one with
`read_shop` from that format, with `read_jobshop` from the OR-Library and
JSPLIB job-shop layout, or with `read_taillard` from Taillard's layout. Jobs,
machines and operations have dense ids from zero in the order the builder
added them, or in file order, and the operations of a job are contiguous in
visit order.

Instances never change once built, and two instances are equal when their
contents are. The builder raises `ValueError` for anything that the model
refuses, such as an unknown machine, a negative processing time, a flow-shop
job that does not visit every machine in order, or times too large to add up
safely. Readers raise `ValueError` for a file that breaks its format, with the
line at fault, or that holds several instances, and `OSError` if it cannot be
read. Every solver raises `ValueError` for an instance outside its class, with
the reason.

A `Schedule` gives `machine_orders`, a tuple with one read-only NumPy `int64`
array per machine of the operations it runs, in the order it runs them;
`starts`, each operation's start, by operation id; and `makespan`. Each
operation starts as soon as its job and its machine allow. Results match
Rust's exactly. Python has no checker, so to check a result, use Rust's. Every
solve releases the GIL.

The flow- and job-shop solvers `giffler_thompson`, `tabu_search` and
`shifting_bottleneck` return a `BoundedSchedule`: its `Schedule`, a
`lower_bound` on the optimal makespan, `Status.Optimal` when the solver proved
the schedule optimal and `Status.Feasible` otherwise, and `statistics` with
the search nodes and the seconds elapsed. An optimal schedule's makespan is
its own lower bound. A `time_limit` in seconds or a `node_limit` stops a
search with the best schedule so far. A negative, NaN, infinite or too large
`time_limit` raises `ValueError`, and a negative `node_limit` raises
`OverflowError`.

These are preview algorithms, so their API may still change.
"""

from os import PathLike
from pathlib import Path
from typing import Literal, TypeAlias

from ._campion import shop_scheduling as _native

InstanceBuilder = _native.InstanceBuilder
Instance = _native.Instance
Schedule = _native.Schedule
PermutationSchedule = _native.PermutationSchedule
Status = _native.Status
Statistics = _native.Statistics
BoundedSchedule = _native.BoundedSchedule

Shop: TypeAlias = Literal["flow", "job", "open"]
Rule: TypeAlias = Literal["spt", "lpt", "mwkr", "lwkr"]

__all__ = [
    "BoundedSchedule",
    "Instance",
    "InstanceBuilder",
    "PermutationSchedule",
    "Rule",
    "Schedule",
    "Shop",
    "Statistics",
    "Status",
    "giffler_thompson",
    "johnson",
    "makespan_lower_bound",
    "neh",
    "read_jobshop",
    "read_shop",
    "read_taillard",
    "shifting_bottleneck",
    "tabu_search",
]


def read_shop(path: str | PathLike[str]) -> Instance:
    """Returns the instance in the file at `path`, in Campion's native shop
    format.

    The file is read as it is, so unlike the command line it may not be
    compressed.
    """
    return _native.read_shop(Path(path).read_bytes())


def read_jobshop(path: str | PathLike[str]) -> Instance:
    """Returns the job shop in the file at `path`, in the OR-Library and
    JSPLIB layout, which may not be compressed. Raises `ValueError` if the file
    holds several instances.
    """
    return _native.read_jobshop(Path(path).read_bytes())


def read_taillard(path: str | PathLike[str]) -> Instance:
    """Returns the flow or job shop in the file at `path`, in Taillard's
    layout, which may not be compressed. Raises `ValueError` if the file holds
    several instances.
    """
    return _native.read_taillard(Path(path).read_bytes())


def johnson(instance: Instance) -> PermutationSchedule:
    """Returns the optimal schedule of the two-machine flow shop `instance`,
    from preview Johnson's rule.

    `PermutationSchedule.order` lists the jobs in the order that both machines
    run them, and `schedule` is that order's `Schedule`. Raises `ValueError`
    for a job or open shop, or for a flow shop on other than two machines.
    """
    return _native.johnson(instance)


def neh(instance: Instance) -> PermutationSchedule:
    """Returns the permutation schedule that the preview NEH heuristic, with
    Taillard's acceleration, builds for the flow shop `instance`, on any number
    of machines.

    `PermutationSchedule.order` lists the jobs in the order that every machine
    runs them, and `schedule` is that order's `Schedule`, which need not be
    optimal; `makespan_lower_bound` bounds the optimum from below. Raises
    `ValueError` for a job or open shop.
    """
    return _native.neh(instance)


def makespan_lower_bound(instance: Instance) -> int:
    """Returns the larger of the largest machine load and the longest job of
    `instance`, or 0 without operations. No schedule has a smaller makespan, so
    a schedule that meets the bound is optimal.
    """
    return _native.makespan_lower_bound(instance)


def giffler_thompson(instance: Instance, rule: Rule = "mwkr") -> BoundedSchedule:
    """Returns the schedule that preview Giffler and Thompson's algorithm
    builds for the flow or job shop `instance` under the dispatching `rule`.

    The rules are named as on the command line: `"spt"` (shortest processing
    time), `"lpt"` (longest processing time), `"mwkr"` (most work remaining,
    the default) and `"lwkr"` (least work remaining). The algorithm does not
    search: it runs to completion and visits no nodes. `lower_bound` is
    `makespan_lower_bound`, and the schedule is `Status.Optimal` when it meets
    that bound. Raises `ValueError` for an unknown rule or an open shop.
    """
    return _native.giffler_thompson(instance, rule)


def tabu_search(
    instance: Instance, *, time_limit: float | None = None, node_limit: int | None = None
) -> BoundedSchedule:
    """Returns the best schedule that preview tabu search with the N5
    neighbourhood finds for the flow or job shop `instance`, starting from
    Giffler and Thompson's MWKR schedule.

    The search counts each iteration as a node and runs at most 10,000. It
    ends early as `Status.Optimal` when a schedule meets `lower_bound`, which
    is `makespan_lower_bound`; otherwise the result is `Status.Feasible`. It is
    deterministic, so the same `node_limit` without a `time_limit` gives the
    same schedule and node count on every run, and the same as the command
    line. Raises `ValueError` for an open shop.
    """
    return _native.tabu_search(instance, time_limit, node_limit)


def shifting_bottleneck(
    instance: Instance, *, time_limit: float | None = None, node_limit: int | None = None
) -> BoundedSchedule:
    """Returns the schedule that preview shifting bottleneck finds for the flow
    or job shop `instance`. It is never longer than Giffler and Thompson's MWKR
    schedule, which the run starts from and keeps when it finds nothing
    shorter.

    Nodes are those of Carlier's branch and bound over every one-machine
    solve. A stopped run keeps a feasible schedule. `lower_bound` takes the
    one-machine bounds of the first step into account, so it can exceed
    `makespan_lower_bound`, and the schedule is `Status.Optimal` when it meets
    it. Raises `ValueError` for an open shop or for processing times too
    large for the one-machine searches to stay in range.
    """
    return _native.shifting_bottleneck(instance, time_limit, node_limit)
