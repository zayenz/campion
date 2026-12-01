from collections.abc import Callable
from pathlib import Path

import pytest
from campion import graph, project_scheduling

FIXTURES = Path(__file__).parents[3] / "crates/campion-project-scheduling/tests/fixtures"


def read_fixture(name: str) -> project_scheduling.Project:
    return project_scheduling.read_project(FIXTURES / name)


def textbook() -> project_scheduling.Project:
    """Builds the project of textbook.project."""
    builder = project_scheduling.ProjectBuilder()
    durations = [3, 2, 4, 3, 2, 1]
    for duration in durations:
        builder.add_activity(duration)
    for first, second in [(0, 2), (0, 3), (1, 3), (2, 4), (3, 4), (3, 5)]:
        builder.add_precedence(first, second, durations[first])
    return builder.build()


def rcpsp() -> project_scheduling.Project:
    """Builds the project of rcpsp.project."""
    builder = project_scheduling.ProjectBuilder()
    resource = builder.add_resource(2)
    for duration, demand in [(3, 2), (2, 1), (2, 1), (1, 2)]:
        activity = builder.add_activity(duration)
        builder.set_demand(activity, resource, demand)
    builder.add_precedence(0, 3, 3)
    builder.add_precedence(1, 2, 2)
    return builder.build()


# The command-line tests in crates/campion-cli/tests/project.rs assert the same costs,
# starts and bounds for these fixtures.


def test_cpm_analyses_the_cli_fixture():
    analysis = project_scheduling.cpm(read_fixture("textbook.project"))

    assert analysis.duration == 9
    assert analysis.earliest_starts.tolist() == [0, 0, 3, 3, 7, 6]
    assert analysis.latest_starts.tolist() == [0, 2, 3, 4, 7, 8]
    assert analysis.slacks.tolist() == [0, 2, 0, 1, 0, 2]
    assert analysis.critical_path is not None
    assert analysis.critical_path.first == 0
    assert analysis.critical_path.precedences.tolist() == [0, 3]
    assert not analysis.earliest_starts.flags.writeable


def test_cpm_refuses_a_cyclic_network_and_points_to_stn():
    with pytest.raises(ValueError, match="stn"):
        project_scheduling.cpm(read_fixture("cyclic.project"))


def test_stn_finds_the_earliest_starts_of_the_cli_fixture():
    analysis = project_scheduling.stn(read_fixture("cyclic.project"))

    assert isinstance(analysis, project_scheduling.StnAnalysis)
    assert analysis.start_sum == 2
    assert analysis.earliest_starts.tolist() == [0, 2]
    assert analysis.minimal_network is None


def test_stn_finds_the_minimal_network_of_an_rcpsp_max_file():
    project = project_scheduling.read_rcpsp_max(FIXTURES / "small.sch")

    analysis = project_scheduling.stn(project, minimal_network=True)

    assert isinstance(analysis, project_scheduling.StnAnalysis)
    assert analysis.start_sum == 19
    assert analysis.earliest_starts.tolist() == [0, 0, 4, 6, 9]
    assert analysis.minimal_network is not None
    none = -graph.INF
    assert analysis.minimal_network.tolist() == [
        [0, 0, 4, 6, 9],
        [none, 0, 4, 6, 9],
        [none, -6, 0, 2, 5],
        [none, none, none, 0, 3],
        [none, none, none, none, 0],
    ]


def test_stn_returns_a_positive_cycle_of_lags():
    cycle = project_scheduling.stn(read_fixture("inconsistent.project"))

    assert isinstance(cycle, project_scheduling.PositiveCycle)
    assert cycle.precedences.tolist() == [1, 0]


@pytest.mark.parametrize("heuristic", [project_scheduling.serial_sgs, project_scheduling.parallel_sgs])
def test_the_schemes_schedule_the_cli_fixture_under_lft(
    heuristic: Callable[[project_scheduling.Project], project_scheduling.SgsSchedule],
):
    schedule = heuristic(read_fixture("rcpsp.project"))

    assert schedule.starts.tolist() == [2, 0, 5, 7]
    assert (schedule.makespan, schedule.lower_bound) == (8, 6)


def test_multipass_schedules_a_psplib_file():
    best = project_scheduling.multipass(project_scheduling.read_psplib(FIXTURES / "small.sm"))

    assert best.starts.tolist() == [0, 2, 0, 6, 2, 9]
    assert (best.makespan, best.lower_bound) == (9, 7)
    assert (best.scheme, best.rule) == ("serial", "lft")


def test_forward_backward_schedules_the_cli_fixture():
    schedule = project_scheduling.forward_backward(read_fixture("rcpsp.project"))

    assert (schedule.makespan, schedule.lower_bound) == (8, 6)


def test_the_heuristics_refuse_a_maximum_lag():
    with pytest.raises(ValueError, match="classical RCPSP"):
        project_scheduling.serial_sgs(read_fixture("maximum-lag.project"))


def test_a_project_built_in_python_equals_its_file():
    assert textbook() == read_fixture("textbook.project")
    assert rcpsp() == read_fixture("rcpsp.project")
    assert textbook() != rcpsp()


def test_a_built_project_gives_the_results_of_its_file():
    built, read = textbook(), read_fixture("textbook.project")
    assert project_scheduling.cpm(built).latest_starts.tolist() == project_scheduling.cpm(read).latest_starts.tolist()

    built, read = rcpsp(), read_fixture("rcpsp.project")
    for rule in ["lft", "lst", "mts", "grpw"]:
        assert project_scheduling.serial_sgs(built, rule).starts.tolist() == (
            project_scheduling.serial_sgs(read, rule).starts.tolist()
        )
    assert project_scheduling.forward_backward(built).starts.tolist() == (
        project_scheduling.forward_backward(read).starts.tolist()
    )


def test_a_maximum_lag_is_a_reversed_precedence():
    builder = project_scheduling.ProjectBuilder()
    first, second = builder.add_activity(1), builder.add_activity(1)
    builder.add_precedence(first, second, 2)
    builder.add_maximum_lag(first, second, 4)

    assert builder.build() == read_fixture("cyclic.project")


def test_the_builder_refuses_what_the_model_refuses():
    builder = project_scheduling.ProjectBuilder()
    resource = builder.add_resource(1)
    activity = builder.add_activity(2)

    with pytest.raises(ValueError, match="only 1"):
        builder.set_demand(activity, resource, 2)
    with pytest.raises(ValueError, match="itself"):
        builder.add_precedence(activity, activity, 0)
    with pytest.raises(ValueError, match="does not exist"):
        builder.add_precedence(activity, 5, 0)
    with pytest.raises(ValueError, match="negative"):
        builder.set_deadline(-1)
