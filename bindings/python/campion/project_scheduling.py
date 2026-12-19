"""Project scheduling: the critical path method, simple temporal networks and
heuristics for the resource-constrained project scheduling problem (RCPSP).

A `Project` has activities with durations, generalised precedences, and
renewable resources that the activities demand, with an optional deadline.
Build one with `ProjectBuilder`, or read one with `read_project` from Campion's
native project format, with `read_psplib` from a PSPLIB single-mode `.sm` file
or with `read_rcpsp_max` from an RCPSP/max file in the ProGen/max layout.
RCPSP/max projects get temporal analysis only: `stn` analyses their lag
networks, including the cycles that maximum lags create, while `cpm` refuses a
cyclic network and the schedule-generation schemes handle classical RCPSP.
Activities, precedences and resources have dense ids from zero in the order the
builder added them, or in file order, which is one less than PSPLIB's job
numbers. A precedence (i, j, l) means that activity j starts at least l after
activity i starts, for a lag l of either sign, so a plain finish-to-start
precedence has the duration of i as its lag. A maximum lag d from i to j is
stored as the precedence (j, i, -d). Every start is at least 0.

Projects never change once built, and two projects are equal when their
activities, precedences, resources, demands and deadline are. The builder
raises `ValueError` for anything that the model refuses: an unknown id, a
negative duration, capacity, demand or deadline, a demand above its capacity, a
precedence from an activity to itself, or times or demands too large to add up
safely. Readers raise `ValueError` for a file that breaks its format, with the
line at fault, and `OSError` if it cannot be read.

`cpm` and `stn` ignore resources. `serial_sgs`, `parallel_sgs`, `multipass`
and `forward_backward` schedule classical RCPSP projects, whose every lag is
at least its first activity's duration, and report max(LB0, LB1), the larger of
the critical path duration and the resource energy bound, beside the schedule.
They ignore the deadline while scheduling, but raise `ValueError` for one below
the critical path duration. Results are read-only NumPy `int64` arrays and
`int`s that match Rust's exactly. Python has no checker, so to check a result,
use Rust's.

These are preview algorithms, so their API may still change.
"""

from os import PathLike
from pathlib import Path
from typing import Literal, TypeAlias

from ._campion import project_scheduling as _native

ProjectBuilder = _native.ProjectBuilder
Project = _native.Project
CpmAnalysis = _native.CpmAnalysis
CriticalPath = _native.CriticalPath
StnAnalysis = _native.StnAnalysis
PositiveCycle = _native.PositiveCycle
SgsSchedule = _native.SgsSchedule
MultipassSchedule = _native.MultipassSchedule

Rule: TypeAlias = Literal["lft", "lst", "mts", "grpw"]

__all__ = [
    "CpmAnalysis",
    "CriticalPath",
    "MultipassSchedule",
    "PositiveCycle",
    "Project",
    "ProjectBuilder",
    "Rule",
    "SgsSchedule",
    "StnAnalysis",
    "cpm",
    "forward_backward",
    "multipass",
    "parallel_sgs",
    "read_project",
    "read_psplib",
    "read_rcpsp_max",
    "serial_sgs",
    "stn",
]


def read_project(path: str | PathLike[str]) -> Project:
    """Returns the project in the file at `path`, in Campion's native project
    format.

    The file is read as it is, so unlike the command line it may not be
    compressed.
    """
    return _native.read_project(Path(path).read_bytes())


def read_psplib(path: str | PathLike[str]) -> Project:
    """Returns the project in the PSPLIB single-mode `.sm` file at `path`,
    which may not be compressed. The supersource and supersink stay activities
    of duration zero.
    """
    return _native.read_psplib(Path(path).read_bytes())


def read_rcpsp_max(path: str | PathLike[str]) -> Project:
    """Returns the project in the RCPSP/max file at `path`, in the ProGen/max
    layout, which may not be compressed.
    """
    return _native.read_rcpsp_max(Path(path).read_bytes())


def cpm(project: Project) -> CpmAnalysis:
    """Returns the critical path analysis of `project`, from the preview
    critical path method, which ignores resources.

    `CpmAnalysis.duration` is the least makespan that meets every lag, and
    `earliest_starts`, `latest_starts` and `slacks` hold one value per
    activity. The latest starts finish by the deadline, or by the duration
    without one. `critical_path` is a `CriticalPath` whose `precedences` are
    tight lags in chain order from the activity `first`, which starts at 0, to
    one that finishes at the duration, or `None` for a project without
    activities.

    Raises `ValueError` if the precedences form a cycle, which `stn` handles,
    if the deadline is below the duration, or if the times are beyond the
    longest-path search's range.
    """
    return _native.cpm(project)


def stn(project: Project, minimal_network: bool = False) -> StnAnalysis | PositiveCycle:
    """Returns whether the lags of `project` admit a schedule, from the preview
    simple temporal network solver, which ignores resources and accepts cyclic
    lag networks.

    A consistent project gives a `StnAnalysis` with each activity's earliest
    start and their sum, `start_sum`. With `minimal_network`, its
    `minimal_network` is an n × n array whose row i, column j holds the
    tightest lag from activity i to activity j that the precedences imply, and
    `-campion.graph.INF` where they imply none; otherwise it is `None`. An
    inconsistent project gives a `PositiveCycle` whose `precedences`, in cycle
    order, have lags with a positive total, which no schedule can meet.

    Raises `ValueError` if the deadline is below the largest earliest finish,
    or if the project is beyond the searches' range or size.
    """
    return _native.stn(project, minimal_network)


def serial_sgs(project: Project, rule: Rule = "lft") -> SgsSchedule:
    """Returns the schedule that the preview serial schedule-generation scheme
    builds for the classical RCPSP `project` under the priority `rule`: latest
    finish time, latest start time, most total successors or greatest rank
    positional weight.

    `SgsSchedule.starts` holds each activity's start, `makespan` the largest
    finish, and `lower_bound` max(LB0, LB1). Raises `ValueError` if the project
    is not classical RCPSP, if its precedences form a cycle, if the deadline is
    below the critical path duration, or for an unknown rule.
    """
    return _native.serial_sgs(project, rule)


def parallel_sgs(project: Project, rule: Rule = "lft") -> SgsSchedule:
    """Returns the schedule that the preview parallel schedule-generation
    scheme builds for the classical RCPSP `project` under the priority `rule`,
    as `serial_sgs` describes.
    """
    return _native.parallel_sgs(project, rule)


def multipass(project: Project) -> MultipassSchedule:
    """Returns the best schedule of both schemes under every rule for the
    classical RCPSP `project`, from preview multipass.

    `MultipassSchedule` has the fields of `SgsSchedule`, and `scheme`,
    `"serial"` or `"parallel"`, and `rule` name the first pass, serial before
    parallel and rules in the order of `Rule`, that reached the least makespan.
    It raises what `serial_sgs` raises, but for the rule.
    """
    return _native.multipass(project)


def forward_backward(project: Project) -> SgsSchedule:
    """Returns the multipass schedule of the classical RCPSP `project`
    improved by preview forward-backward improvement, double justification
    repeated while it shortens the schedule.

    It raises what `multipass` raises.
    """
    return _native.forward_backward(project)
