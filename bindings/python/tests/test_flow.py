from pathlib import Path
from typing import Any

import numpy as np
import pytest
from campion import flow, graph

FIXTURES = Path(__file__).parents[3] / "crates/campion-flow/tests/fixtures"
SOLVERS = [flow.ssp, flow.network_simplex]
INF = graph.INF


def read_network(name: str, dtype: Any = np.int64) -> dict[str, Any]:
    """Reads a DIMACS `p min` fixture as the keyword arguments of a solve, with costs of
    `dtype`."""
    node_count = 0
    supplies: dict[int, int] = {}
    arcs = []
    for line in (FIXTURES / f"{name}.dimacs").read_text().splitlines():
        match line.split():
            case ["p", "min", nodes, _]:
                node_count = int(nodes)
            case ["n", node, supply]:
                supplies[int(node) - 1] = int(supply)
            case ["a", source, target, lower, capacity, cost]:
                arcs.append([int(source) - 1, int(target) - 1, int(lower), int(capacity), int(cost)])
    sources, targets, lower_bounds, capacities, costs = zip(*arcs, strict=True)
    return {
        "graph": graph.Digraph(node_count, sources, targets),
        "supplies": [supplies.get(node, 0) for node in range(node_count)],
        "capacities": capacities,
        "costs": np.array(costs, dtype=dtype),
        "lower_bounds": lower_bounds,
    }


def read_postman(name: str) -> tuple[graph.Graph | graph.Digraph, np.ndarray]:
    """Reads a DIMACS `p edge` fixture as a graph, or a `p sp` fixture as a digraph, with
    its weights."""
    kind = graph.Graph
    node_count = 0
    sources = []
    targets = []
    weights = []
    for line in (FIXTURES / f"{name}.dimacs").read_text().splitlines():
        match line.split():
            case ["p", problem, nodes, _]:
                kind = graph.Graph if problem == "edge" else graph.Digraph
                node_count = int(nodes)
            case ["e" | "a", source, target, weight]:
                sources.append(int(source) - 1)
                targets.append(int(target) - 1)
                weights.append(int(weight))
    return kind(node_count, sources, targets), np.array(weights, dtype=np.int64)


# The command-line tests in crates/campion-cli/tests/flow.rs assert the same costs, flows
# and walks for these fixtures.


@pytest.mark.parametrize("solve", SOLVERS)
def test_min_cost_solves_the_cli_fixture(solve: Any):
    optimal = solve(**read_network("tiny"))

    assert isinstance(optimal, flow.OptimalFlow)
    assert optimal.cost == 8
    assert optimal.flows.tolist() == [3, 3, 1]


def test_ssp_takes_float64_costs():
    optimal = flow.ssp(**read_network("tiny", np.float64))

    assert isinstance(optimal, flow.OptimalFlow)
    assert optimal.cost == 8.0
    assert optimal.potentials.dtype == np.float64
    assert optimal.flows.tolist() == [3, 3, 1]


@pytest.mark.parametrize("solve", SOLVERS)
def test_potentials_prove_the_optimal_flow(solve: Any):
    network = read_network("tiny")
    sources, targets = [0, 1, 0], [1, 2, 2]

    optimal = solve(**network)

    potentials = optimal.potentials
    reduced = network["costs"] + potentials[sources] - potentials[targets]
    below_capacity = optimal.flows < np.array(network["capacities"])
    above_lower = optimal.flows > np.array(network["lower_bounds"])
    assert (reduced[below_capacity] >= 0).all()
    assert (reduced[above_lower] <= 0).all()


@pytest.mark.parametrize("solve", SOLVERS)
def test_an_infeasible_network_comes_with_its_cut(solve: Any):
    cut = solve(**read_network("infeasible"))

    assert isinstance(cut, flow.InfeasibleCut)
    assert cut.inside.tolist() == [False, True]


@pytest.mark.parametrize(("solve", "cycle"), [(flow.ssp, [1, 2]), (flow.network_simplex, [2, 1])])
def test_an_unbounded_network_comes_with_its_flow_and_cycle(solve: Any, cycle: list[int]):
    unbounded = solve(**read_network("unbounded"))

    assert isinstance(unbounded, flow.UnboundedCycle)
    assert unbounded.flows.tolist() == [1, 0, 0]
    assert unbounded.cycle.tolist() == cycle


def test_a_reused_workspace_matches_cold_solves():
    network = read_network("tiny")
    cheaper: dict[str, Any] = {**network, "costs": np.array([2, -1, 1])}
    workspace = flow.SspWorkspace()

    first = workspace.solve(**network)
    warm = workspace.solve_warm(**cheaper)

    cold_first = flow.ssp(**network)
    cold = flow.ssp(**cheaper)
    assert isinstance(first, flow.OptimalFlow)
    assert isinstance(warm, flow.OptimalFlow)
    assert isinstance(cold_first, flow.OptimalFlow)
    assert isinstance(cold, flow.OptimalFlow)
    assert first.cost == cold_first.cost == 8
    assert first.flows.tolist() == cold_first.flows.tolist()
    assert warm.cost == cold.cost == 4
    assert warm.flows.tolist() == cold.flows.tolist() == [1, 1, 3]


@pytest.mark.parametrize("dtype", [np.int64, np.float64])
def test_reoptimise_after_an_update_and_a_change_of_graph(dtype: Any):
    network = read_network("tiny", dtype)
    workspace = flow.SspWorkspace()
    workspace.solve(**network)
    network["capacities"] = [2, INF, 4]
    network["costs"][2] = 3
    other: dict[str, Any] = {
        "graph": graph.Digraph(2, [0], [1]),
        "supplies": [1, -1],
        "capacities": [2],
        "costs": np.array([4], dtype=dtype),
    }
    for case in (network, other):
        updated = workspace.reoptimise(**case)
        cold = flow.ssp(**case)
        assert isinstance(updated, flow.OptimalFlow)
        assert isinstance(cold, flow.OptimalFlow)
        assert updated.cost == cold.cost


def test_set_potentials_seeds_a_warm_solve_without_trusting_it():
    network = read_network("tiny")
    workspace = flow.SspWorkspace()
    workspace.set_potentials(np.array([5, 5, 5]))

    warm = workspace.solve_warm(**network)

    assert isinstance(warm, flow.OptimalFlow)
    assert warm.cost == 8


def test_network_simplex_takes_int64_costs_only():
    with pytest.raises(TypeError):
        flow.network_simplex(**read_network("tiny", np.float64))


@pytest.mark.parametrize(
    "change",
    [
        {"supplies": [4, 0, -3]},
        {"capacities": [3, INF]},
        {"lower_bounds": [-1, 0, 0]},
        {"costs": np.array([2.0, np.nan, 5.0])},
    ],
)
@pytest.mark.parametrize("solve", [flow.ssp, flow.SspWorkspace().solve])
def test_an_invalid_network_is_refused(solve: Any, change: dict[str, Any]):
    with pytest.raises(ValueError):
        solve(**{**read_network("tiny"), **change})


def test_a_graph_is_not_a_network():
    undirected: dict[str, Any] = {**read_network("tiny"), "graph": graph.Graph(3, [0, 1, 0], [1, 2, 2])}

    with pytest.raises(TypeError):
        flow.ssp(**undirected)


@pytest.mark.parametrize(
    ("name", "walk", "weight"),
    [("postman-graph", [0, 2, 6, 7, 4], 14), ("postman-digraph", [0, 2, 0, 4, 6], 11)],
)
def test_chinese_postman_walks_a_graph_and_a_digraph(name: str, walk: list[int], weight: int):
    walked, weights = read_postman(name)

    tour = flow.chinese_postman(walked, weights)

    assert isinstance(tour, flow.Tour)
    assert tour.weight == weight
    assert tour.walk.tolist() == walk


def test_chinese_postman_returns_the_closed_set_of_edges_apart():
    closed = flow.chinese_postman(*read_postman("postman-apart"))

    assert isinstance(closed, flow.ClosedSet)
    assert closed.inside.tolist() == [True, True, False, False]


def test_chinese_postman_refuses_a_negative_weight():
    walked, _ = read_postman("postman-graph")

    with pytest.raises(ValueError):
        flow.chinese_postman(walked, [1, -2, 3, 4])


# Links of a two by two problem: row 0 to columns 0 and 1, then row 1 to columns 0 and 1.
ROWS = [0, 0, 1, 1]
COLUMNS = [0, 1, 0, 1]


def test_transportation_ships_at_least_cost():
    solved = flow.transportation([2, 1], [1, 2], ROWS, COLUMNS, [1, 3, 2, 1])

    assert isinstance(solved, flow.BipartiteSolution)
    assert solved.solution.tolist() == [1, 1, 0, 1]
    assert solved.cost == solved.flow.cost == 5
    assert solved.flow.flows.tolist() == [1, 1, 0, 1]


def test_transportation_refuses_unequal_totals():
    with pytest.raises(ValueError):
        flow.transportation([2, 1], [1, 1], ROWS, COLUMNS, [1, 3, 2, 1])


def test_b_matching_chooses_the_lightest_links():
    solved = flow.b_matching([1, 1], [1, 1], ROWS, COLUMNS, np.array([1.0, 3.0, 2.0, 1.0]))

    assert isinstance(solved, flow.BipartiteSolution)
    assert solved.solution.tolist() == [0, 3]
    assert solved.cost == 2.0


def test_b_matching_of_unequal_degrees_is_infeasible():
    cut = flow.b_matching([2, 1], [1, 1], ROWS, COLUMNS, [1, 3, 2, 1])

    assert isinstance(cut, flow.InfeasibleCut)
    assert cut.inside.tolist() == [False, False, False, False, True]


def test_semi_assignment_meets_the_quotas():
    # Both rows prefer column 0, but column 1 must take at least one of them.
    solved = flow.semi_assignment(2, [0, 1], [2, 2], ROWS, COLUMNS, [0, 4, 0, 3])

    assert isinstance(solved, flow.BipartiteSolution)
    assert solved.solution.tolist() == [0, 1]
    assert solved.cost == 3


def test_links_must_agree_in_length():
    with pytest.raises(ValueError):
        flow.semi_assignment(2, [0, 1], [2, 2], ROWS, COLUMNS[:3], [0, 4, 0, 3])
