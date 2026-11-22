from collections.abc import Callable
from pathlib import Path
from typing import cast

import gecode_iris as iris
import pytest
from campion import clique, graph

FIXTURES = Path(__file__).parents[3] / "crates/campion-clique/tests/fixtures"
EDGE_SPEC = iris.Spec.load(Path(__file__).parents[3] / "crates/campion-graph/formats/edge.iris")
Solver = Callable[..., clique.Result]


def read_graph(name: str) -> graph.Graph:
    """Reads a DIMACS `p edge` fixture as a graph with Iris."""
    path = FIXTURES / f"{name}.dimacs"
    data = EDGE_SPEC.read(path.read_bytes(), origin=str(path))
    # The spec declares node_count an integer.
    node_count = cast(int, data["node_count"])
    sources = [node - 1 for node in data.ints("first")]
    targets = [node - 1 for node in data.ints("second")]
    return graph.Graph(node_count, sources, targets)


# The command-line tests in crates/campion-cli/tests/clique.rs assert the same sets for
# these fixtures with `--algorithm branch-and-bound`.
@pytest.mark.parametrize(
    ("solve", "fixture", "expected"),
    [
        (clique.max_clique, "two-triangles", [3, 4, 5]),
        (clique.max_independent_set, "two-triangles", [0, 3]),
        (clique.min_vertex_cover, "two-triangles", [1, 2, 4, 5]),
        (clique.max_clique, "petersen", [0, 1]),
        (clique.max_independent_set, "petersen", [0, 2, 8, 9]),
        (clique.min_vertex_cover, "petersen", [1, 3, 4, 5, 6, 7]),
    ],
)
def test_solves_the_cli_fixtures(solve: Solver, fixture: str, expected: list[int]):
    result = solve(read_graph(fixture))

    assert result.status == clique.Status.Optimal
    assert result.nodes.tolist() == expected
    assert result.bound == len(expected)
    assert not result.nodes.flags.writeable
    assert result.statistics.elapsed >= 0


@pytest.mark.parametrize(
    ("solve", "direction"),
    [
        (clique.max_clique, clique.Direction.Maximise),
        (clique.max_independent_set, clique.Direction.Maximise),
        (clique.min_vertex_cover, clique.Direction.Minimise),
    ],
)
def test_each_solver_reports_its_direction(solve: Solver, direction: clique.Direction):
    assert solve(read_graph("petersen")).direction == direction


@pytest.mark.parametrize("solve", [clique.max_clique, clique.max_independent_set, clique.min_vertex_cover])
def test_a_node_limit_stops_with_the_best_set_so_far(solve: Solver):
    petersen = read_graph("petersen")
    assert solve(petersen).statistics.nodes > 1

    result = solve(petersen, node_limit=1)

    assert result.status == clique.Status.Feasible
    bound = result.bound
    if solve is clique.max_clique:
        assert bound is None
    elif result.direction == clique.Direction.Maximise:
        assert bound is not None and bound >= len(result.nodes)
    else:
        assert bound is not None and bound <= len(result.nodes)
    assert result.statistics.nodes == 1
    assert solve(petersen, node_limit=1).nodes.tolist() == result.nodes.tolist()


@pytest.mark.parametrize("solve", [clique.max_clique, clique.max_independent_set, clique.min_vertex_cover])
def test_an_invalid_time_limit_is_refused(solve: Solver):
    with pytest.raises(ValueError):
        solve(read_graph("petersen"), time_limit=-1.0)


@pytest.mark.parametrize("solve", [clique.max_independent_set, clique.min_vertex_cover])
def test_a_component_too_large_for_the_search_is_refused(solve: Solver):
    # The kernel leaves a prism, two cycles joined node by node, whole.
    rungs = 1025
    edges = [
        edge
        for node in range(rungs)
        for edge in [
            (node, (node + 1) % rungs),
            (rungs + node, rungs + (node + 1) % rungs),
            (node, rungs + node),
        ]
    ]
    prism = graph.Graph(2 * rungs, [first for first, _ in edges], [second for _, second in edges])

    with pytest.raises(ValueError, match="2050"):
        solve(prism)
