from collections.abc import Callable
from pathlib import Path

import pytest
from campion import machine_scheduling

FIXTURES = Path(__file__).parents[3] / "crates/campion-machine-scheduling/tests/fixtures"


def read_fixture(name: str) -> machine_scheduling.Instance:
    return machine_scheduling.read_machine(FIXTURES / name)


def read_interval_fixture(name: str) -> machine_scheduling.IntervalInstance:
    return machine_scheduling.read_intervals(FIXTURES / name)


def pieces(schedule: machine_scheduling.Schedule) -> list[tuple[int, int, int, int]]:
    """Returns the (job, start, end, machine) of each piece."""
    columns = (schedule.jobs, schedule.starts, schedule.ends, schedule.machines)
    return list(zip(*(column.tolist() for column in columns), strict=True))


def lateness() -> machine_scheduling.Instance:
    """Builds the instance of lateness.machine."""
    builder = machine_scheduling.InstanceBuilder.single("lmax")
    for processing_time, due_date in [(3, 5), (2, 1), (1, 5)]:
        job = builder.add_job(processing_time)
        builder.set_due_date(job, due_date)
    return builder.build()


def max_cost() -> machine_scheduling.Instance:
    """Builds the instance of max-cost.machine."""
    builder = machine_scheduling.InstanceBuilder.single("fmax")
    for processing_time in [2, 3, 1]:
        builder.add_job(processing_time)
    builder.set_due_date(0, 3)
    builder.set_due_date(1, 4)
    builder.set_step_cost(2, [(0, 0), (5, 4)])
    builder.add_precedence(1, 0)
    return builder.build()


def unrelated_completion() -> machine_scheduling.Instance:
    """Builds the instance of unrelated-completion.machine."""
    builder = machine_scheduling.InstanceBuilder.unrelated(2, "sum-wc")
    for processing_times in [[1, 4], [2, 1], [3, 3]]:
        builder.add_unrelated_job(processing_times)
    return builder.build()


def weighted() -> machine_scheduling.IntervalInstance:
    """Builds the instance of weighted.intervals."""
    builder = machine_scheduling.IntervalInstanceBuilder()
    for start, end, weight in [
        (1, 4, 2),
        (3, 5, 4),
        (0, 6, 4),
        (5, 7, 7),
        (3, 9, 2),
        (5, 9, 1),
        (6, 10, 6),
        (8, 11, 3),
    ]:
        builder.add_interval(start, end, weight)
    return builder.build()


def test_an_instance_built_in_python_equals_the_one_read_from_its_file():
    assert lateness() == read_fixture("lateness.machine")
    assert max_cost() == read_fixture("max-cost.machine")
    assert unrelated_completion() == read_fixture("unrelated-completion.machine")
    assert weighted() == read_interval_fixture("weighted.intervals")


def test_built_and_read_instances_give_the_same_results():
    built, read = machine_scheduling.lawler(max_cost()), machine_scheduling.lawler(read_fixture("max-cost.machine"))
    assert (built.order.tolist(), built.value) == (read.order.tolist(), read.value)

    built, read = (
        machine_scheduling.weighted_intervals(weighted()),
        machine_scheduling.weighted_intervals(read_interval_fixture("weighted.intervals")),
    )
    assert (built.intervals.tolist(), built.value) == (read.intervals.tolist(), read.value)


def test_the_builder_refuses_what_the_model_refuses():
    builder = machine_scheduling.InstanceBuilder.single("lmax")
    builder.add_job(1)
    with pytest.raises(ValueError, match="job 0 needs a due date"):
        builder.build()
    with pytest.raises(ValueError, match="unknown objective"):
        machine_scheduling.InstanceBuilder.single("cmin")  # ty: ignore[invalid-argument-type]

    intervals = machine_scheduling.IntervalInstanceBuilder()
    intervals.add_interval(-1, 2)
    with pytest.raises(ValueError, match="interval 0 has the negative start -1"):
        intervals.build()


# The command-line tests in crates/campion-cli/tests/machine.rs assert the same values,
# starts and bounds for these fixtures.

SEQUENCING_RULES = [
    (machine_scheduling.smith, "weighted-completion.machine", [2, 0, 1, 3], [1, 5, 0, 7], 59),
    (machine_scheduling.edd, "lateness.machine", [1, 0, 2], [2, 0, 5], 1),
    (machine_scheduling.moore_hodgson, "late-jobs.machine", [0, 2, 3, 1], [0, 7, 2, 3], 1),
    (machine_scheduling.lawler_moore, "weighted-late-jobs.machine", [1, 2, 3, 0], [8, 0, 3, 4], 1),
    (machine_scheduling.lawler, "max-cost.machine", [1, 2, 0], [4, 0, 3], 3),
]


@pytest.mark.parametrize(("rule", "fixture", "order", "starts", "value"), SEQUENCING_RULES)
def test_the_sequencing_rules_solve_the_cli_fixtures(
    rule: Callable[[machine_scheduling.Instance], machine_scheduling.Sequence],
    fixture: str,
    order: list[int],
    starts: list[int],
    value: int,
):
    sequence = rule(read_fixture(fixture))

    assert sequence.order.tolist() == order
    assert sequence.schedule.starts.tolist() == starts
    assert sequence.schedule.jobs.tolist() == list(range(len(order)))
    assert sequence.value == value
    assert not sequence.order.flags.writeable


def test_a_rule_refuses_an_instance_outside_its_class():
    with pytest.raises(ValueError, match="the rule minimises MaxLateness"):
        machine_scheduling.edd(read_fixture("tardiness.machine"))


def test_mcnaughton_wraps_the_cli_fixture_around_two_machines():
    result = machine_scheduling.mcnaughton(read_fixture("identical-preemptive.machine"))

    assert result.value == 4
    assert pieces(result.schedule) == [(0, 0, 3, 0), (1, 0, 1, 1), (1, 3, 4, 0), (2, 1, 4, 1)]


@pytest.mark.parametrize("heuristic", [machine_scheduling.list_scheduling, machine_scheduling.lpt])
def test_list_scheduling_and_lpt_bound_the_cli_fixture(
    heuristic: Callable[[machine_scheduling.Instance], machine_scheduling.Approximation],
):
    approximation = heuristic(read_fixture("identical-makespan.machine"))

    assert (approximation.value, approximation.lower_bound) == (7, 6)


def test_list_scheduling_places_the_jobs_of_the_cli_fixture():
    approximation = machine_scheduling.list_scheduling(read_fixture("identical-makespan.machine"))

    assert approximation.schedule.starts.tolist() == [0, 0, 2, 2, 5]
    assert approximation.schedule.machines.tolist() == [0, 1, 0, 1, 0]


def test_spt_solves_the_cli_fixture():
    result = machine_scheduling.spt(read_fixture("identical-completion.machine"))

    assert result.value == 7
    assert result.schedule.starts.tolist() == [1, 0, 0]
    assert result.schedule.machines.tolist() == [0, 0, 1]


def test_assignment_solves_the_cli_fixture():
    result = machine_scheduling.assignment(read_fixture("unrelated-completion.machine"))

    assert result.value == 6
    assert result.schedule.starts.tolist() == [0, 0, 1]
    assert result.schedule.machines.tolist() == [0, 1, 1]


PREEMPTIVE_PIECES = [(0, 0, 1, 0), (1, 1, 3, 0), (0, 3, 6, 0), (2, 6, 8, 0), (0, 8, 9, 0)]


def test_jps_returns_its_pieces_in_time_order_and_its_witness():
    result = machine_scheduling.jps(read_fixture("preemptive-lateness.machine"))

    assert result.value == 1
    assert pieces(result.schedule) == PREEMPTIVE_PIECES
    assert result.witness.tolist() == [2]


def test_jps_times_takes_the_times_of_the_cli_fixture():
    result = machine_scheduling.jps_times([0, 1, 6], [5, 2, 2], [9, 3, 7])

    assert result.value == 1
    assert pieces(result.schedule) == PREEMPTIVE_PIECES
    assert result.witness.tolist() == [2]


def test_jps_times_refuses_sequences_of_different_lengths():
    with pytest.raises(ValueError, match="release dates"):
        machine_scheduling.jps_times([0, 1], [5], [9])


def test_carlier_proves_the_cli_fixture_optimal():
    result = machine_scheduling.carlier(read_fixture("release-lateness.machine"))

    assert result.status == machine_scheduling.Status.Optimal
    assert (result.value, result.lower_bound) == (2, 2)
    assert result.schedule.starts.tolist() == [5, 1, 3]


def test_carlier_times_takes_heads_and_tails():
    # The tails of release-lateness.machine are its due dates, negated.
    result = machine_scheduling.carlier_times([0, 1, 3], [10, 1, 2], [-100, 0, -6])

    assert result.status == machine_scheduling.Status.Optimal
    assert result.value == 2
    assert result.schedule.starts.tolist() == [5, 1, 3]


def test_a_node_limit_stops_carlier_on_the_hard_cli_fixture():
    instance = read_fixture("hard-release-lateness.machine")

    stopped = machine_scheduling.carlier(instance, node_limit=5)

    assert stopped.status == machine_scheduling.Status.Feasible
    assert (stopped.value, stopped.lower_bound) == (108, 106)
    assert stopped.statistics.nodes == 5

    finished = machine_scheduling.carlier(instance)

    assert finished.status == machine_scheduling.Status.Optimal
    assert (finished.value, finished.lower_bound) == (107, 107)
    assert finished.statistics.nodes == 244


def test_activity_selection_returns_its_stabbing_points():
    selection = machine_scheduling.activity_selection(read_interval_fixture("activities.intervals"))

    assert selection.intervals.tolist() == [0, 3, 7]
    assert selection.points.tolist() == [3, 6, 10]


def test_activity_selection_refuses_a_weighted_instance():
    with pytest.raises(ValueError, match="interval 0 has the weight 2"):
        machine_scheduling.activity_selection(read_interval_fixture("weighted.intervals"))


def test_weighted_intervals_returns_its_weighted_points():
    selection = machine_scheduling.weighted_intervals(read_interval_fixture("weighted.intervals"))

    assert selection.intervals.tolist() == [1, 3, 7]
    assert selection.value == 14
    assert selection.point_times.tolist() == [3, 4, 6, 10]
    assert selection.point_weights.tolist() == [2, 2, 7, 3]


def test_interval_partitioning_returns_its_depth_witness():
    partition = machine_scheduling.interval_partitioning(read_interval_fixture("activities.intervals"))

    assert partition.machines.tolist() == [1, 2, 0, 1, 3, 2, 0, 1]
    assert partition.machine_count == 4
    assert partition.point == 3
