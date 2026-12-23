"""The anytime metrics of benchmarks/pbqp_study.py: primal integral and time to the reference.

Both read the trace of improving solutions in a campion-bench record (`run.trace`, which the
run record's documentation defines) and the entry's fixed reference, its manifest `known` value:
an `optimum` or a `best_known`, the best known feasible cost, which older manifests write as
`best_bound`. The reference is never taken from the runs being compared, so a run can beat a
`best_known`. A `regression` value, and any known value of a run whose `cost_role` is `summary`,
gives no reference: neither is an optimum or a feasible cost to rank against.

The primal gap of a cost c against the reference r is that of Berthold (2013), with r fixed:

- 0 when c <= r, so beating the reference never increases the gap;
- 1 when there is no solution, or when c and r have different signs;
- |c - r| / max(|c|, |r|) otherwise.

(Both zero is covered by c <= r.) The gap is 1 until the first solution, then that of the latest
solution. The primal integral is the gap integrated over time from 0 to the time limit, in
seconds, so it lies between 0 and the limit. The time to the reference is the first time, within
the limit, that a solution's cost is at or below the reference. A track's figure for each is the
mean over its instances with a reference, where a run that never reaches the reference counts
at twice the limit, as PAR2 does.
"""

from collections.abc import Iterable
from dataclasses import dataclass, field
from decimal import Decimal
from typing import Any

# A solution of a trace: the seconds since the solve began and the real cost.
Point = tuple[float, Decimal]


def primal_gap(cost: Decimal | None, reference: Decimal) -> float:
    """Returns the primal gap of `cost`, or of no solution when it is None, against `reference`."""
    if cost is None:
        return 1.0
    if cost <= reference:
        return 0.0
    if (cost < 0) != (reference < 0):
        return 1.0
    return float(abs(cost - reference) / max(abs(cost), abs(reference)))


def primal_integral(solutions: Iterable[Point], reference: Decimal, limit: float) -> float:
    """Returns the primal gap integrated from 0 to `limit` over the improving `solutions`, given in
    the order found. A solution after the limit counts for nothing."""
    total, time, gap = 0.0, 0.0, 1.0
    for elapsed, cost in solutions:
        elapsed = min(max(elapsed, time), limit)
        total += gap * (elapsed - time)
        time, gap = elapsed, primal_gap(cost, reference)
    return total + gap * (limit - time)


def time_to_reference(solutions: Iterable[Point], reference: Decimal, limit: float) -> float | None:
    """Returns the first time within `limit` that a solution's cost is at or below `reference`, or
    None if no solution reaches it in time."""
    return next((elapsed for elapsed, cost in solutions if cost <= reference and elapsed <= limit), None)


# The run record schema versions that the readers know. Version 3 adds the `stop` reason, which
# they do not read, so its records read as those of version 2. Version 4 adds `cost_role`; the
# records of earlier versions have none and are all PBQP, so they read as `objective`. Version 5
# adds `evidence`, which only flow records fill, so PBQP records read as those of version 4.
RUN_SCHEMA_VERSIONS = (2, 3, 4, 5)


def run_record(record: dict[str, Any]) -> dict[str, Any]:
    """Returns the run record of a campion-bench record, or raises ValueError when its schema
    version is not one of RUN_SCHEMA_VERSIONS. Read the record with `json.loads`, whose integers
    are exact, so a cost above 2**53 keeps every digit."""
    run = record["run"]
    version = run.get("schema_version")
    if version not in RUN_SCHEMA_VERSIONS:
        raise ValueError(f"{record['name']}: run record schema version {version} is not one of {RUN_SCHEMA_VERSIONS}")
    return run


def reference(record: dict[str, Any]) -> Decimal | None:
    """Returns the entry's `optimum` or `best_known` from a campion-bench record, or None when it
    has neither or its run's cost is a summary."""
    known = record["known"]
    if known is None or "regression" in known or record["run"].get("cost_role") == "summary":
        return None
    return Decimal(next(iter(known.values())))


def trace_solutions(record: dict[str, Any]) -> list[Point] | None:
    """Returns the improving solutions of a campion-bench record's trace at their real cost, or None
    when the record has no trace."""
    run = record["run"]
    trace = run.get("trace")
    if trace is None:
        return None
    digits = run["costs"]["digits"]
    return [(point["elapsed_seconds"], Decimal(point["cost"]).scaleb(-digits)) for point in trace["solutions"]]


@dataclass
class PrimalResult:
    """The anytime figures of one solver on one track. The means are None when some run with a
    reference has no trace, and those runs are listed in `untraced`."""

    instances: int
    primal_integral: float | None
    time_to_reference: float | None
    reached: int
    excluded: list[str] = field(default_factory=list)
    untraced: list[str] = field(default_factory=list)
    beat_reference: list[dict[str, str]] = field(default_factory=list)


def primal_result(records: list[dict[str, Any]], limit: float) -> PrimalResult:
    """Returns the anytime figures of a track's records at the time limit `limit`. Entries without a
    reference are excluded and listed, as are runs that found a cost below their reference."""
    integrals, times = [], []
    result = PrimalResult(instances=0, primal_integral=None, time_to_reference=None, reached=0)
    for record in records:
        target = reference(record)
        if target is None:
            result.excluded.append(record["name"])
            continue
        result.instances += 1
        solutions = trace_solutions(record)
        if solutions is None:
            result.untraced.append(record["name"])
            continue
        integrals.append(primal_integral(solutions, target, limit))
        reached = time_to_reference(solutions, target, limit)
        result.reached += reached is not None
        times.append(2 * limit if reached is None else reached)
        if solutions and solutions[-1][1] < target:
            result.beat_reference.append(
                {"name": record["name"], "cost": str(solutions[-1][1]), "reference": str(target)}
            )
    if integrals and not result.untraced:
        result.primal_integral = sum(integrals) / len(integrals)
        result.time_to_reference = sum(times) / len(times)
    return result
