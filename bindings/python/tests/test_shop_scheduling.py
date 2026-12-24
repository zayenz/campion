from collections.abc import Callable
from pathlib import Path

import pytest
from campion import shop_scheduling

FIXTURES = Path(__file__).parents[3] / "crates/campion-shop-scheduling/tests/fixtures"

Solver = Callable[[shop_scheduling.Instance], shop_scheduling.PermutationSchedule]


def flow_shop(times: list[list[int]]) -> shop_scheduling.Instance:
    """Builds a flow shop with one row of processing times per job, one per machine."""
    builder = shop_scheduling.InstanceBuilder("flow", len(times[0]))
    for row in times:
        builder.add_job(list(enumerate(row)))
    return builder.build()


def two_machines() -> shop_scheduling.Instance:
    """Builds the instance of two-machines.shop."""
    return flow_shop([[3, 6], [5, 2], [1, 2]])


def three_machines() -> shop_scheduling.Instance:
    """Builds the instance of three-machines.shop."""
    return flow_shop([[3, 4, 2], [1, 5, 4], [4, 1, 3]])


def machine_orders(schedule: shop_scheduling.Schedule) -> list[list[int]]:
    return [order.tolist() for order in schedule.machine_orders]


# The command-line tests johnson_prints_the_makespan_and_the_machine_orders and
# neh_prints_its_schedule_with_the_lower_bound in crates/campion-cli/tests/shop.rs
# assert the same makespans and machine orders for these fixtures.


def test_johnson_solves_the_cli_fixture():
    found = shop_scheduling.johnson(shop_scheduling.read_shop(FIXTURES / "two-machines.shop"))

    assert found.order.tolist() == [2, 0, 1]
    assert machine_orders(found.schedule) == [[4, 0, 2], [5, 1, 3]]
    assert found.schedule.starts.tolist() == [1, 4, 4, 10, 0, 1]
    assert found.schedule.makespan == 12
    assert not found.order.flags.writeable
    assert not found.schedule.starts.flags.writeable


def test_neh_solves_the_cli_fixture_above_its_lower_bound():
    instance = shop_scheduling.read_shop(FIXTURES / "three-machines.shop")
    found = shop_scheduling.neh(instance)

    assert found.order.tolist() == [1, 2, 0]
    assert machine_orders(found.schedule) == [[3, 6, 0], [4, 7, 1], [5, 8, 2]]
    assert found.schedule.starts.tolist() == [5, 8, 13, 0, 1, 6, 1, 6, 10]
    assert found.schedule.makespan == 15
    assert shop_scheduling.makespan_lower_bound(instance) == 10


# The command-line tests in crates/campion-cli/tests/shop.rs assert the same statuses,
# makespans, machine orders, lower bounds and node counts as the next four tests. The
# Giffler-Thompson schedule of three-routes.shop is optimal, but its lower bound is 7.
THREE_ROUTES_ORDERS = [[0, 4, 8], [3, 1, 7], [6, 2, 5]]


def test_giffler_thompson_solves_the_cli_fixture_under_each_rule():
    instance = shop_scheduling.read_shop(FIXTURES / "three-routes.shop")
    found = shop_scheduling.giffler_thompson(instance)

    assert found.status == shop_scheduling.Status.Feasible
    assert machine_orders(found.schedule) == THREE_ROUTES_ORDERS
    assert found.schedule.makespan == 8
    assert found.lower_bound == 7
    assert found.statistics.nodes == 0
    spt = shop_scheduling.giffler_thompson(instance, "spt")
    assert (spt.status, spt.schedule.makespan, spt.lower_bound) == (shop_scheduling.Status.Feasible, 9, 7)


def test_tabu_search_with_a_node_limit_matches_the_cli():
    found = shop_scheduling.tabu_search(shop_scheduling.read_shop(FIXTURES / "three-routes.shop"), node_limit=5)

    assert found.status == shop_scheduling.Status.Feasible
    assert machine_orders(found.schedule) == THREE_ROUTES_ORDERS
    assert found.schedule.makespan == 8
    assert found.lower_bound == 7
    assert found.statistics.nodes == 5


@pytest.mark.parametrize(
    ("fixture", "orders", "makespan"),
    [
        ("reoptimised.shop", [[0, 4, 7], [5, 2, 8], [3, 6, 1]], 15),
        ("three-routes.shop", THREE_ROUTES_ORDERS, 8),
    ],
)
def test_shifting_bottleneck_proves_the_cli_fixtures_optimal(fixture: str, orders: list[list[int]], makespan: int):
    found = shop_scheduling.shifting_bottleneck(shop_scheduling.read_shop(FIXTURES / fixture))

    assert found.status == shop_scheduling.Status.Optimal
    assert machine_orders(found.schedule) == orders
    assert found.schedule.makespan == found.lower_bound == makespan


def test_shifting_bottleneck_without_nodes_keeps_the_giffler_thompson_schedule():
    instance = shop_scheduling.read_shop(FIXTURES / "reoptimised.shop")
    found = shop_scheduling.shifting_bottleneck(instance, node_limit=0)

    assert found.status == shop_scheduling.Status.Feasible
    assert (found.schedule.makespan, found.lower_bound, found.statistics.nodes) == (16, 12, 0)
    start = shop_scheduling.giffler_thompson(instance)
    assert machine_orders(found.schedule) == machine_orders(start.schedule)
    assert found.schedule.starts.tolist() == start.schedule.starts.tolist()


def open_shop() -> shop_scheduling.Instance:
    builder = shop_scheduling.InstanceBuilder("open", 2)
    builder.add_job([(0, 1), (1, 2)])
    return builder.build()


@pytest.mark.parametrize(
    "solver", [shop_scheduling.giffler_thompson, shop_scheduling.tabu_search, shop_scheduling.shifting_bottleneck]
)
def test_the_job_shop_solvers_refuse_an_open_shop(solver: Callable[[shop_scheduling.Instance], object]):
    with pytest.raises(ValueError, match="the algorithm needs a job shop, not an open shop"):
        solver(open_shop())


def test_giffler_thompson_refuses_an_unknown_rule():
    instance = shop_scheduling.read_shop(FIXTURES / "three-routes.shop")

    with pytest.raises(ValueError, match="unknown rule"):
        shop_scheduling.giffler_thompson(instance, "fifo")  # ty: ignore[invalid-argument-type]


@pytest.mark.parametrize("solver", [shop_scheduling.tabu_search, shop_scheduling.shifting_bottleneck])
def test_the_searches_refuse_negative_limits(solver: Callable[..., shop_scheduling.BoundedSchedule]):
    instance = shop_scheduling.read_shop(FIXTURES / "three-routes.shop")

    with pytest.raises(ValueError, match="invalid time limit"):
        solver(instance, time_limit=-1.0)
    with pytest.raises(OverflowError):
        solver(instance, node_limit=-1)
    assert solver(instance, time_limit=0.0).status == shop_scheduling.Status.Feasible


@pytest.mark.parametrize(
    ("solver", "build", "fixture"),
    [
        (shop_scheduling.johnson, two_machines, "two-machines.shop"),
        (shop_scheduling.neh, three_machines, "three-machines.shop"),
    ],
)
def test_a_built_instance_equals_its_file_and_solves_the_same(
    solver: Solver, build: Callable[[], shop_scheduling.Instance], fixture: str
):
    built = build()
    read = shop_scheduling.read_shop(FIXTURES / fixture)

    assert built == read
    from_built, from_read = solver(built), solver(read)
    assert from_built.order.tolist() == from_read.order.tolist()
    assert machine_orders(from_built.schedule) == machine_orders(from_read.schedule)
    assert from_built.schedule.starts.tolist() == from_read.schedule.starts.tolist()
    assert from_built.schedule.makespan == from_read.schedule.makespan


@pytest.mark.parametrize(
    ("solver", "fixture", "reason"),
    [
        (shop_scheduling.johnson, "three-routes.shop", "the algorithm needs a flow shop, not a job shop"),
        (shop_scheduling.johnson, "three-machines.shop", "the algorithm needs 2 machines, not 3"),
        (shop_scheduling.neh, "three-routes.shop", "the algorithm needs a flow shop, not a job shop"),
    ],
)
def test_solvers_refuse_an_instance_outside_their_class(solver: Solver, fixture: str, reason: str):
    with pytest.raises(ValueError, match=reason):
        solver(shop_scheduling.read_shop(FIXTURES / fixture))


@pytest.mark.parametrize(
    ("read", "fixture", "shop", "jobs", "machines"),
    [
        (shop_scheduling.read_shop, "three-routes.shop", "job", 3, 3),
        (shop_scheduling.read_jobshop, "three-jobs.jobshop", "job", 3, 3),
        (shop_scheduling.read_taillard, "job-shop.taillard", "job", 3, 3),
    ],
)
def test_readers_read_each_format(
    read: Callable[[Path], shop_scheduling.Instance], fixture: str, shop: str, jobs: int, machines: int
):
    instance = read(FIXTURES / fixture)

    assert (instance.shop, instance.job_count, instance.machine_count) == (shop, jobs, machines)
    assert instance.operation_count == jobs * machines


def test_a_reader_refuses_a_file_with_several_instances():
    with pytest.raises(ValueError, match="the file holds 2 instances, not one"):
        shop_scheduling.read_taillard(FIXTURES / "two-flow-shops.taillard")


def test_a_reader_names_the_line_at_fault(tmp_path: Path):
    path = tmp_path / "bad.shop"
    path.write_text("shop-scheduling 1 2\nshop flow\njob 0 2 0 3 1 -1\n")

    with pytest.raises(ValueError, match="^line 3: "):
        shop_scheduling.read_shop(path)


@pytest.mark.parametrize(
    ("shop", "visits", "reason"),
    [
        ("flow", [(0, 1)], "a flow-shop job does not visit every machine once in machine order"),
        ("job", [(2, 1)], "machine 2 does not exist"),
        ("job", [(0, 1), (0, 2)], "a job visits machine 0 twice"),
        ("open", [(1, -1)], "the visit to machine 1 has the negative processing time -1"),
    ],
)
def test_the_builder_refuses_a_job_with_rusts_reason(
    shop: shop_scheduling.Shop, visits: list[tuple[int, int]], reason: str
):
    with pytest.raises(ValueError, match=reason):
        shop_scheduling.InstanceBuilder(shop, 2).add_job(visits)


def test_the_builder_refuses_an_unknown_shop_and_times_too_large():
    with pytest.raises(ValueError, match="unknown shop"):
        shop_scheduling.InstanceBuilder("mixed", 2)  # ty: ignore[invalid-argument-type]
    builder = shop_scheduling.InstanceBuilder("open", 1)
    builder.add_job([(0, 2**62)])
    builder.add_job([(0, 2**62)])
    with pytest.raises(ValueError, match="too large"):
        builder.build()


def test_build_empties_the_builder():
    builder = shop_scheduling.InstanceBuilder("job", 2)
    builder.add_job([(1, 3), (0, 2)])
    first = builder.build()

    assert (first.shop, first.job_count, first.operation_count) == ("job", 1, 2)
    assert builder.add_job([(0, 1)]) == 0
    assert builder.build().job_count == 1
