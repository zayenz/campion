"""Tests the anytime metrics of benchmarks/pbqp_primal.py on hand-built traces."""

import json
from decimal import Decimal

import pytest
from pbqp_primal import (
    primal_gap,
    primal_integral,
    primal_result,
    run_record,
    time_to_reference,
    trace_solutions,
)

LIMIT = 60.0


def trace(*points: tuple[float, int]) -> list[tuple[float, Decimal]]:
    return [(elapsed, Decimal(cost)) for elapsed, cost in points]


def record(
    name: str, known: dict[str, str] | None, solutions: list[dict] | None, digits: int = 0, role: str = "objective"
) -> dict:
    """Returns a campion-bench record with the fields the metrics read."""
    run = {"costs": {"type": "i64", "digits": digits}, "cost_role": role}
    if solutions is not None:
        run["trace"] = {"solutions": solutions, "bounds": []}
    return {"name": name, "known": known, "run": run}


def test_the_gap_is_one_until_the_first_solution():
    solutions = trace((10.0, 10))
    assert primal_integral(solutions, Decimal(10), LIMIT) == 10.0
    assert time_to_reference(solutions, Decimal(10), LIMIT) == 10.0


def test_a_run_without_a_solution_has_gap_one_throughout():
    assert primal_gap(None, Decimal(10)) == 1.0
    assert primal_integral([], Decimal(10), LIMIT) == LIMIT
    assert time_to_reference([], Decimal(10), LIMIT) is None


def test_a_zero_reference():
    assert primal_gap(Decimal(0), Decimal(0)) == 0.0
    assert primal_gap(Decimal(5), Decimal(0)) == 1.0
    assert primal_gap(Decimal(-1), Decimal(0)) == 0.0
    assert primal_integral(trace((0.0, 4), (30.0, 0)), Decimal(0), LIMIT) == 30.0


def test_negative_costs():
    assert primal_gap(Decimal(-5), Decimal(-10)) == 0.5
    assert primal_gap(Decimal(-10), Decimal(-10)) == 0.0
    assert primal_integral(trace((0.0, -5), (20.0, -10)), Decimal(-10), LIMIT) == 10.0


def test_a_reference_of_the_other_sign():
    assert primal_gap(Decimal(3), Decimal(-2)) == 1.0
    assert primal_gap(Decimal(-3), Decimal(2)) == 0.0
    assert primal_integral(trace((0.0, 3), (40.0, -1)), Decimal(-2), LIMIT) == pytest.approx(40.0 + 20.0 * 0.5)


def test_beating_the_reference_never_increases_the_gap_or_the_integral():
    reference = Decimal(10)
    reached = trace((5.0, 12), (20.0, 10))
    beaten = reached + trace((30.0, 6), (40.0, -3))

    assert [primal_gap(cost, reference) for _, cost in beaten] == pytest.approx([2 / 12, 0.0, 0.0, 0.0])
    expected = 5.0 + 15.0 * (2 / 12)
    assert primal_integral(reached, reference, LIMIT) == pytest.approx(expected)
    assert primal_integral(beaten, reference, LIMIT) == pytest.approx(expected)
    assert time_to_reference(beaten, reference, LIMIT) == 20.0


def test_a_solution_after_the_limit_counts_for_nothing():
    late = trace((70.0, 10))
    assert primal_integral(late, Decimal(10), LIMIT) == LIMIT
    assert time_to_reference(late, Decimal(10), LIMIT) is None


def point(elapsed: float, cost: int) -> dict:
    return {"elapsed_seconds": elapsed, "cost": cost}


def test_a_track_excludes_instances_without_a_reference_and_lists_beaten_references():
    records = [
        record("reached", {"optimum": "1.5"}, [point(1.0, 300), point(6.0, 150)], digits=2),
        record("missed", {"best_known": "10"}, []),
        record("beaten", {"best_known": "10"}, [point(2.0, 9)]),
        record("unknown", None, [point(1.0, 4)]),
    ]

    result = primal_result(records, LIMIT)

    assert result.instances == 3
    assert result.excluded == ["unknown"]
    assert result.untraced == []
    assert result.reached == 2
    assert result.primal_integral == pytest.approx((1.0 + 5.0 * 0.5 + LIMIT + 2.0) / 3)
    assert result.time_to_reference == pytest.approx((6.0 + 2 * LIMIT + 2.0) / 3)
    assert result.beat_reference == [{"name": "beaten", "cost": "9", "reference": "10"}]


def test_a_track_with_an_untraced_run_has_no_means():
    records = [record("old", {"optimum": "3"}, None), record("unknown", None, None)]

    result = primal_result(records, LIMIT)

    assert (result.instances, result.untraced, result.excluded) == (1, ["old"], ["unknown"])
    assert (result.primal_integral, result.time_to_reference) == (None, None)


def test_a_summary_or_a_regression_value_gives_no_reference():
    records = [
        record("summary", {"optimum": "3"}, [point(1.0, 3)], role="summary"),
        record("regression", {"regression": "3"}, [point(1.0, 3)]),
    ]

    result = primal_result(records, LIMIT)

    assert (result.instances, result.excluded) == (0, ["summary", "regression"])


@pytest.mark.parametrize("version", [3, 4, 5])
def test_a_record_reads_a_cost_above_2_to_the_53_exactly(version):
    cost = 2**53 + 1
    line = (
        f'{{"name": "big", "known": null, "run": {{"schema_version": {version}, '
        '"cost_role": "objective", "costs": {"type": "i128", "digits": 2}, '
        f'"trace": {{"solutions": [{{"elapsed_seconds": 0.5, "cost": {cost}}}], "bounds": []}}, '
        '"stop": {"reason": "time_limit"}}}'
    )
    record = json.loads(line)

    assert run_record(record)["stop"] == {"reason": "time_limit"}
    assert trace_solutions(record) == [(0.5, Decimal("90071992547409.93"))]


@pytest.mark.parametrize("version", [1, 6, None])
def test_an_unknown_run_record_version_is_refused(version):
    run = {"costs": {"type": "i64", "digits": 0}}
    if version is not None:
        run["schema_version"] = version
    with pytest.raises(ValueError, match="schema version"):
        run_record({"name": "old", "known": None, "run": run})
