"""Machine scheduling: jobs on one, identical, uniform or unrelated machines,
and fixed intervals.

An `Instance` has jobs with processing times, release dates, due dates,
weights, step costs and precedences on a machine environment, with an
objective to minimise and a preemption flag. Build one with
`InstanceBuilder.single`, `identical`, `uniform` or `unrelated`, or read one
with `read_machine` from Campion's native machine-scheduling format. The
objective is named as in that format: `"cmax"` (makespan), `"lmax"` (maximum
lateness), `"sum-wc"` (weighted completion), `"sum-u"` (late jobs), `"sum-wu"`
(weight of the late jobs), `"sum-wt"` (weighted tardiness) or `"fmax"`
(largest job cost). Jobs and machines have dense ids from zero in the order the
builder added them, or in file order. A job has release date 0, no due date
and weight 1 until a setter says otherwise.

An `IntervalInstance` holds half-open intervals [start, end) with weights.
Build one with `IntervalInstanceBuilder`, or read one with `read_intervals`
from Campion's native fixed-interval format. Intervals have dense ids from zero
in the order of addition, or in file order.

Instances never change once built, and two instances are equal when their
contents are. The builders raise `ValueError` for anything that the model
refuses, such as an unknown job, a negative time or weight, a precedence cycle,
or times too large to add up safely. Readers raise `ValueError` for a file
that breaks its format, with the line at fault, and `OSError` if it cannot be
read. Every solver raises `ValueError` for an instance outside its class, with
the reason.

A `Schedule` lists the pieces of a schedule as four read-only NumPy `int64`
arrays: piece i runs job `jobs[i]` on machine `machines[i]` over
[`starts[i]`, `ends[i]`). Without preemption each job has one piece. Results
are read-only NumPy `int64` arrays and `int`s that match Rust's exactly.
Python has no checker, so to check a result, use Rust's. Every solve releases
the GIL.

These are preview algorithms, so their API may still change.
"""

from collections.abc import Sequence as _Sequence
from os import PathLike
from pathlib import Path
from typing import Literal, TypeAlias

from ._campion import machine_scheduling as _native

InstanceBuilder = _native.InstanceBuilder
Instance = _native.Instance
Schedule = _native.Schedule
Sequence = _native.Sequence
ParallelSchedule = _native.ParallelSchedule
Approximation = _native.Approximation
PreemptiveSchedule = _native.PreemptiveSchedule
Status = _native.Status
Statistics = _native.Statistics
CarlierSchedule = _native.CarlierSchedule
IntervalInstanceBuilder = _native.IntervalInstanceBuilder
IntervalInstance = _native.IntervalInstance
ActivitySelection = _native.ActivitySelection
WeightedSelection = _native.WeightedSelection
IntervalPartition = _native.IntervalPartition

Objective: TypeAlias = Literal["cmax", "lmax", "sum-wc", "sum-u", "sum-wu", "sum-wt", "fmax"]

__all__ = [
    "ActivitySelection",
    "Approximation",
    "CarlierSchedule",
    "Instance",
    "InstanceBuilder",
    "IntervalInstance",
    "IntervalInstanceBuilder",
    "IntervalPartition",
    "Objective",
    "ParallelSchedule",
    "PreemptiveSchedule",
    "Schedule",
    "Sequence",
    "Statistics",
    "Status",
    "WeightedSelection",
    "activity_selection",
    "assignment",
    "carlier",
    "carlier_times",
    "edd",
    "interval_partitioning",
    "jps",
    "jps_times",
    "lawler",
    "lawler_moore",
    "list_scheduling",
    "lpt",
    "mcnaughton",
    "moore_hodgson",
    "read_intervals",
    "read_machine",
    "smith",
    "spt",
    "weighted_intervals",
]


def read_machine(path: str | PathLike[str]) -> Instance:
    """Returns the instance in the file at `path`, in Campion's native
    machine-scheduling format.

    The file is read as it is, so unlike the command line it may not be
    compressed.
    """
    return _native.read_machine(Path(path).read_bytes())


def read_intervals(path: str | PathLike[str]) -> IntervalInstance:
    """Returns the instance in the file at `path`, in Campion's native
    fixed-interval format, which may not be compressed.
    """
    return _native.read_intervals(Path(path).read_bytes())


def smith(instance: Instance) -> Sequence:
    """Returns the sequence that the preview Smith's rule gives for 1||ΣwjCj:
    the jobs of processing time 0 first, then by non-increasing ratio of
    weight to processing time, ties by id.

    `Sequence.order` lists the jobs in the order the machine runs them, back to
    back from 0, `schedule` has one piece per job in job order, and `value` is
    the objective value.
    """
    return _native.smith(instance)


def edd(instance: Instance) -> Sequence:
    """Returns the sequence that the preview earliest due date rule gives for
    1||Lmax: the jobs by due date, ties by id, as `smith` describes it."""
    return _native.edd(instance)


def moore_hodgson(instance: Instance) -> Sequence:
    """Returns the sequence that preview Moore and Hodgson's algorithm gives
    for 1||ΣUj: the on-time jobs by due date, then the late ones by id, as
    `smith` describes it."""
    return _native.moore_hodgson(instance)


def lawler_moore(instance: Instance) -> Sequence:
    """Returns the sequence that preview Lawler and Moore's dynamic program
    gives for 1||ΣwjUj, as `smith` describes it.

    Also raises `ValueError` for an instance whose table would be too large.
    """
    return _native.lawler_moore(instance)


def lawler(instance: Instance) -> Sequence:
    """Returns the sequence that preview Lawler's backward algorithm gives for
    1|prec|fmax, as `smith` describes it. It alone of the sequencing rules
    accepts precedences."""
    return _native.lawler(instance)


def mcnaughton(instance: Instance) -> ParallelSchedule:
    """Returns the optimal schedule that preview McNaughton's wrap-around rule
    gives for P|pmtn|Cmax, with its makespan as `value`.

    The schedule's pieces are ordered by job, then start, and a job may have
    two pieces on different machines.
    """
    return _native.mcnaughton(instance)


def list_scheduling(instance: Instance) -> Approximation:
    """Returns the schedule that preview Graham's list scheduling gives for
    P||Cmax: each job in id order on the machine that becomes free first.

    `Approximation.value` is the makespan, within 2 - 1/m of the optimum on m
    machines, and `lower_bound` is max(p_max, ceil(Σp / m)).
    """
    return _native.list_scheduling(instance)


def lpt(instance: Instance) -> Approximation:
    """Returns the schedule that the preview longest processing time rule
    gives for P||Cmax, within 4/3 - 1/(3m) of the optimum, as
    `list_scheduling` describes it."""
    return _native.lpt(instance)


def spt(instance: Instance) -> ParallelSchedule:
    """Returns the optimal schedule that the preview shortest processing time
    rule gives for P||ΣCj, with its total completion as `value`."""
    return _native.spt(instance)


def assignment(instance: Instance) -> ParallelSchedule:
    """Returns the optimal schedule for R||ΣCj that preview reduction to an
    assignment gives, on any machine environment, with its weighted
    completion as `value`.

    The jobs need equal weights. Also raises `ValueError` if the slot cost
    matrix would be too large or its costs out of range. The assignment's
    potentials, which prove the schedule optimal, are available from Rust and
    the command line.
    """
    return _native.assignment(instance)


def jps(instance: Instance) -> PreemptiveSchedule:
    """Returns Jackson's preemptive schedule for 1|rj,pmtn|Lmax, from the
    preview solver.

    `PreemptiveSchedule.schedule` holds the pieces in time order on machine 0,
    `value` is the maximum lateness, 0 without jobs, and `witness` is the set
    Ω of jobs in increasing order of id, whose bound
    min r(Ω) + p(Ω) - max d(Ω) equals `value`, so no preemptive schedule does
    better.
    """
    return _native.jps(instance)


def jps_times(
    release_dates: _Sequence[int], processing_times: _Sequence[int], due_dates: _Sequence[int]
) -> PreemptiveSchedule:
    """Returns Jackson's preemptive schedule of jobs given by one release
    date, processing time and due date each, as `jps` describes it.

    Times may be negative. Raises `ValueError` if the sequences differ in
    length, a processing time is negative, or the times are too large to add
    up safely.
    """
    return _native.jps_times(release_dates, processing_times, due_dates)


def carlier(instance: Instance, *, time_limit: float | None = None, node_limit: int | None = None) -> CarlierSchedule:
    """Returns the schedule that preview Carlier's branch and bound finds for
    1|rj|Lmax.

    `CarlierSchedule.schedule` has one piece per job in job order, and `value`
    is its maximum lateness. A finished search is `Status.Optimal`, and its
    `lower_bound` equals `value`. A `time_limit` in seconds or a `node_limit`
    of evaluated nodes may stop it first, and then it is `Status.Feasible`
    with the best schedule found and the least bound of the nodes still
    pending as `lower_bound`, below `value`. The search is deterministic, so a
    node limit stops it at the same point on every run, and `statistics`
    reports the nodes evaluated and the seconds elapsed.

    Raises `ValueError` if the times are too large for the search to stay in
    range, or for a negative, NaN or infinite `time_limit`, and
    `OverflowError` for a negative `node_limit`.
    """
    return _native.carlier(instance, time_limit, node_limit)


def carlier_times(
    heads: _Sequence[int],
    processing_times: _Sequence[int],
    tails: _Sequence[int],
    *,
    time_limit: float | None = None,
    node_limit: int | None = None,
) -> CarlierSchedule:
    """Returns the schedule that Carlier's branch and bound finds for
    1|rj,qj|Cmax, of jobs given by one head r_j, processing time p_j and tail
    q_j each, as `carlier` describes it.

    Its `value` is the makespan max(S_j + p_j + q_j), so the tails q_j = -d_j
    make it the maximum lateness, and it is 0 without jobs. Times may be
    negative. Also raises `ValueError` if the sequences differ in length or a
    processing time is negative.
    """
    return _native.carlier_times(heads, processing_times, tails, time_limit, node_limit)


def activity_selection(instance: IntervalInstance) -> ActivitySelection:
    """Returns the most pairwise disjoint intervals of `instance`, from the
    preview greedy algorithm by earliest end.

    `ActivitySelection.intervals` holds the selected ids in increasing order of
    end, and `points` the last time of each, in the same order. Every interval
    of the instance holds one of the points, which proves that no selection
    has more. Raises `ValueError` for an interval of weight other than 1.
    """
    return _native.activity_selection(instance)


def weighted_intervals(instance: IntervalInstance) -> WeightedSelection:
    """Returns pairwise disjoint intervals of `instance` of the largest total
    weight, from the preview dynamic program.

    `WeightedSelection.intervals` holds the selected ids in increasing order of
    end, and `value` their total weight. `point_times` and `point_weights`
    give points of positive weight in increasing order of time, whose weights
    add up to `value`. The points in each interval weigh at least as much as
    the interval, which proves that no selection weighs more.
    """
    return _native.weighted_intervals(instance)


def interval_partitioning(instance: IntervalInstance) -> IntervalPartition:
    """Returns an assignment of every interval of `instance` to one of the
    fewest machines, from the preview greedy algorithm by earliest start.

    `IntervalPartition.machines` holds each interval's machine in id order,
    numbered from 0 in the order the machines are first needed, and
    `machine_count` their number. `point` is a time that lies in
    `machine_count` intervals, which proves that no assignment has fewer, or
    `None` without intervals. The weights play no part.
    """
    return _native.interval_partitioning(instance)
