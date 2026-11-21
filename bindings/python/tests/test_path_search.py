import math
import threading
from fractions import Fraction
from pathlib import Path
from typing import Any

import numpy as np
import pytest
from campion import graph, path_search

FIXTURES = Path(__file__).parents[3] / "crates/campion-path-search/tests/fixtures"
BOTH_KINDS = [graph.Graph, graph.Digraph]
ALL_PAIRS = [path_search.floyd_warshall, path_search.johnson]
SINGLE_SOURCE = [
    path_search.dijkstra,
    path_search.bellman_ford,
    path_search.dag_shortest_paths,
    path_search.dag_longest_paths,
]
INF = graph.INF
DTYPES = [(np.int64, INF), (np.float64, math.inf)]


def read_fixture(name: str, dtype: Any = np.int64) -> tuple[graph.Digraph, np.ndarray]:
    """Reads a DIMACS `p sp` fixture as a digraph and its weights of `dtype`."""
    node_count = 0
    sources = []
    targets = []
    weights = []
    for line in (FIXTURES / f"{name}.dimacs").read_text().splitlines():
        match line.split():
            case ["p", "sp", nodes, _]:
                node_count = int(nodes)
            case ["a", source, target, weight]:
                sources.append(int(source) - 1)
                targets.append(int(target) - 1)
                weights.append(int(weight))
    return graph.Digraph(node_count, sources, targets), np.array(weights, dtype=dtype)


def read_arcs(name: str) -> tuple[int, np.ndarray]:
    """Reads a DIMACS `p sp` or `p ratio` fixture as its node count and one row per
    arc: its source and target, counting from 0, its weight and, for `p ratio`, its
    time."""
    node_count = 0
    arcs = []
    for line in (FIXTURES / f"{name}.dimacs").read_text().splitlines():
        match line.split():
            case ["p", _, nodes, _]:
                node_count = int(nodes)
            case ["a", source, target, *values]:
                arcs.append([int(source) - 1, int(target) - 1, *map(int, values)])
    return node_count, np.array(arcs, dtype=np.int64)


def assert_potentials_prove(potentials: np.ndarray, arcs: np.ndarray, weight: int, time: int) -> None:
    """Asserts that every arc from u to v of weight w and time t, one if `arcs` has no
    times, has d[v] <= d[u] + time * w - weight * t, so that no cycle has a lower
    ratio than weight / time."""
    times = arcs[:, 3] if arcs.shape[1] > 3 else 1
    reduced = potentials[arcs[:, 0]] + time * arcs[:, 2] - weight * times - potentials[arcs[:, 1]]
    assert (reduced >= 0).all()


def assert_topological(order: np.ndarray, node_count: int, arcs: np.ndarray) -> None:
    """Asserts that `order` holds every node once, with every arc from an earlier node
    to a later one."""
    assert sorted(order.tolist()) == list(range(node_count))
    position = np.argsort(order)
    assert (position[arcs[:, 0]] < position[arcs[:, 1]]).all()


def with_infinity(values: list[Any], infinity: Any) -> list[Any]:
    """Replaces `INF` in `values` with `infinity` and `-INF` with its negation."""
    replacements = {INF: infinity, -INF: -infinity}
    return [replacements.get(value, value) for value in values]


# The command-line tests in crates/campion-cli/tests/path_search.rs assert the same
# distances, lengths, cycles and routes for these fixtures.


@pytest.mark.parametrize(("dtype", "infinity"), DTYPES)
@pytest.mark.parametrize("solve", [path_search.dijkstra, path_search.bellman_ford])
def test_shortest_paths_solve_the_cli_fixture(solve: Any, dtype: Any, infinity: Any):
    tiny, weights = read_fixture("tiny-sp", dtype)

    from_first = solve(tiny, weights, 0)
    from_third = solve(tiny, weights, 2)

    assert isinstance(from_first, path_search.ShortestPaths)
    assert isinstance(from_third, path_search.ShortestPaths)
    assert from_first.distances.dtype == dtype
    assert from_first.distances.tolist() == with_infinity([0, 2, 3, INF], infinity)
    assert from_first.parents.tolist() == [-1, 0, 3, -1]
    assert from_third.distances.tolist() == with_infinity([0, 2, 0, INF], infinity)
    assert from_third.parents.tolist() == [4, 0, -1, -1]


@pytest.mark.parametrize(("dtype", "infinity"), DTYPES)
def test_bellman_ford_takes_negative_weights(dtype: Any, infinity: Any):
    negative, weights = read_fixture("negative-sp", dtype)

    paths = path_search.bellman_ford(negative, weights, 0)

    assert isinstance(paths, path_search.ShortestPaths)
    assert paths.distances.tolist() == with_infinity([0, -1, 1, INF], infinity)
    assert paths.parents.tolist() == [-1, 2, 1, -1]


@pytest.mark.parametrize("solve", [path_search.bellman_ford, *ALL_PAIRS])
def test_a_negative_cycle_is_a_result(solve: Any):
    negative_cycle, weights = read_fixture("negative-cycle-sp")

    cycle = solve(negative_cycle, weights) if solve in ALL_PAIRS else solve(negative_cycle, weights, 0)

    assert isinstance(cycle, path_search.NegativeCycle)
    assert (cycle.start, cycle.edges.tolist()) == (1, [1, 2])


@pytest.mark.parametrize(("dtype", "infinity"), DTYPES)
def test_dag_paths_solve_the_cli_fixture(dtype: Any, infinity: Any):
    dag, weights = read_fixture("dag-sp", dtype)

    shortest = path_search.dag_shortest_paths(dag, weights, 0)
    longest = path_search.dag_longest_paths(dag, weights, 0)
    from_last = path_search.dag_longest_paths(dag, weights, 4)

    assert isinstance(shortest, path_search.ShortestPaths)
    assert shortest.distances.tolist() == with_infinity([0, -1, 1, 0, INF], infinity)
    assert shortest.parents.tolist() == [-1, 2, 1, 0, -1]
    assert isinstance(longest, path_search.LongestPaths)
    assert longest.lengths.dtype == dtype
    assert longest.lengths.tolist() == with_infinity([0, 5, 1, 6, -INF], infinity)
    assert longest.parents.tolist() == [-1, 3, 1, 0, -1]
    assert isinstance(from_last, path_search.LongestPaths)
    assert from_last.lengths.tolist() == [1, 6, 2, 7, 0]


@pytest.mark.parametrize("solve", [path_search.dag_shortest_paths, path_search.dag_longest_paths])
def test_dag_paths_return_a_cycle(solve: Any):
    tiny, weights = read_fixture("tiny-sp")

    cycle = solve(tiny, weights, 0)

    assert isinstance(cycle, path_search.Cycle)
    assert (cycle.start, cycle.edges.tolist()) == (0, [0, 2, 4])


@pytest.mark.parametrize(("dtype", "infinity"), DTYPES)
@pytest.mark.parametrize("solve", ALL_PAIRS)
def test_all_pairs_solve_the_cli_fixture(solve: Any, dtype: Any, infinity: Any):
    negative, weights = read_fixture("negative-sp", dtype)

    paths = solve(negative, weights)

    assert isinstance(paths, path_search.AllPairsShortestPaths)
    assert paths.distances.shape == (4, 4)
    assert paths.distances.dtype == dtype
    expected = [[0, -1, 1, INF], [INF, 0, INF, INF], [INF, -2, 0, INF], [1, 0, 2, 0]]
    assert paths.distances.tolist() == [with_infinity(row, infinity) for row in expected]
    assert paths.parents.tolist() == [[-1, 2, 1, -1], [-1, -1, -1, -1], [-1, 2, -1, -1], [3, 2, 1, -1]]


@pytest.mark.parametrize(
    ("name", "mean", "start", "edges"),
    [("negative-cycle-sp", Fraction(-1, 2), 1, [1, 2]), ("tiny-sp", Fraction(1), 0, [0, 3, 4])],
)
def test_min_mean_cycle_solves_the_cli_fixture(name: str, mean: Fraction, start: int, edges: list[int]):
    digraph, weights = read_fixture(name)
    _, arcs = read_arcs(name)

    found = path_search.min_mean_cycle(digraph, weights)

    assert isinstance(found, path_search.MeanCycle)
    assert found.mean == mean
    assert found.weight == weights[found.edges].sum()
    assert found.arcs == len(edges)
    assert (found.start, found.edges.tolist()) == (start, edges)
    assert_potentials_prove(found.potentials, arcs, found.weight, found.arcs)


def test_min_ratio_cycle_solves_the_cli_fixture():
    node_count, arcs = read_arcs("tiny-ratio")
    digraph = graph.Digraph(node_count, arcs[:, 0], arcs[:, 1])

    found = path_search.min_ratio_cycle(digraph, arcs[:, 2], arcs[:, 3])

    assert isinstance(found, path_search.RatioCycle)
    assert found.ratio == Fraction(2, 3)
    assert (found.weight, found.time) == (2, 3)
    assert (found.start, found.edges.tolist()) == (0, [0, 1])
    assert_potentials_prove(found.potentials, arcs, found.weight, found.time)


def test_min_mean_cycle_orders_an_acyclic_digraph():
    dag, weights = read_fixture("dag-sp")
    node_count, arcs = read_arcs("dag-sp")

    found = path_search.min_mean_cycle(dag, weights)

    assert isinstance(found, path_search.TopologicalOrder)
    assert_topological(found.nodes, node_count, arcs)


def test_min_ratio_cycle_orders_an_acyclic_digraph():
    node_count, arcs = read_arcs("dag-ratio")
    dag = graph.Digraph(node_count, arcs[:, 0], arcs[:, 1])

    found = path_search.min_ratio_cycle(dag, arcs[:, 2], arcs[:, 3])

    assert isinstance(found, path_search.TopologicalOrder)
    assert_topological(found.nodes, node_count, arcs)


def test_min_ratio_cycle_refuses_a_cycle_of_zero_total_time():
    node_count, arcs = read_arcs("zero-time-ratio")
    digraph = graph.Digraph(node_count, arcs[:, 0], arcs[:, 1])

    with pytest.raises(ValueError, match="a cycle of 2 edges through node 1 takes zero total time"):
        path_search.min_ratio_cycle(digraph, arcs[:, 2], arcs[:, 3])


@pytest.mark.parametrize(
    "solve",
    [path_search.min_mean_cycle, lambda graph, weights: path_search.min_ratio_cycle(graph, weights, [1])],
)
def test_cycle_solvers_take_a_digraph_and_int64_weights_only(solve: Any):
    loop = graph.Digraph(1, [0], [0])

    with pytest.raises(TypeError):
        solve(loop, [1.0])
    with pytest.raises(TypeError):
        solve(graph.Graph(1, [0], [0]), [1])


def test_hierarchy_answers_the_cli_queries():
    tiny, weights = read_fixture("tiny-sp")

    hierarchy = path_search.ContractionHierarchy(tiny, weights)
    route = hierarchy.query(0, 2)
    back = hierarchy.query(1, 0)

    assert hierarchy.node_count == 4
    assert route is not None
    assert (route.distance, route.edges.tolist()) == (3, [0, 3])
    assert back is not None
    assert (back.distance, back.edges.tolist()) == (1, [3, 4])
    assert hierarchy.query(0, 3) is None


def test_hierarchy_agrees_with_dijkstra_on_every_pair():
    rng = np.random.default_rng(7)
    node_count = 30
    sources = rng.integers(0, node_count, 120)
    targets = rng.integers(0, node_count, 120)
    weights = rng.integers(0, 50, 120)
    digraph = graph.Digraph(node_count, sources, targets)

    hierarchy = path_search.ContractionHierarchy(digraph, weights)

    for source in range(node_count):
        distances = path_search.dijkstra(digraph, weights, source).distances
        for target in range(node_count):
            route = hierarchy.query(source, target)
            if distances[target] == INF:
                assert route is None
            else:
                assert route is not None
                assert route.distance == distances[target]
                assert weights[route.edges].sum() == route.distance


def test_hierarchy_route_from_a_node_to_itself_is_empty():
    hierarchy = path_search.ContractionHierarchy(graph.Digraph(2, [0], [1]), [5])

    route = hierarchy.query(1, 1)

    assert route is not None
    assert (route.distance, route.edges.tolist()) == (0, [])


def test_hierarchy_answers_queries_from_several_threads():
    tiny, weights = read_fixture("tiny-sp")
    hierarchy = path_search.ContractionHierarchy(tiny, weights)
    distances = []

    def query() -> None:
        for _ in range(200):
            route = hierarchy.query(0, 2)
            distances.append(route.distance if route else None)

    threads = [threading.Thread(target=query) for _ in range(4)]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()

    assert distances == [3] * 800


@pytest.mark.parametrize(
    "weights",
    [np.array([1.0]), np.array([1], dtype=np.int32), np.array([1], dtype=">i8"), [1.5]],
)
def test_hierarchy_takes_int64_weights_only(weights: Any):
    with pytest.raises(TypeError):
        path_search.ContractionHierarchy(graph.Digraph(2, [0], [1]), weights)


@pytest.mark.parametrize("weights", [[-1], [1, 2], np.ones((1, 1), dtype=np.int64), [2**61]])
def test_hierarchy_refuses_what_rust_refuses(weights: Any):
    with pytest.raises(ValueError):
        path_search.ContractionHierarchy(graph.Digraph(2, [0], [1]), weights)


def test_hierarchy_needs_a_digraph():
    with pytest.raises(TypeError):
        path_search.ContractionHierarchy(graph.Graph(2, [0], [1]), [1])  # ty: ignore[invalid-argument-type]


@pytest.mark.parametrize(("source", "target"), [(2, 0), (0, 2), (-1, 0), (0, 2**32)])
def test_hierarchy_query_refuses_unknown_nodes(source: int, target: int):
    hierarchy = path_search.ContractionHierarchy(graph.Digraph(2, [0], [1]), [1])

    with pytest.raises(ValueError):
        hierarchy.query(source, target)


def zero_heuristic(graph: Any, weights: Any, source: int, target: int) -> Any:
    """Runs A* with the zero heuristic, as the command line does."""
    return path_search.astar(graph, weights, source, target, [0] * graph.node_count)


POINT_TO_POINT = [path_search.bidirectional_dijkstra, zero_heuristic]


@pytest.mark.parametrize("solve", POINT_TO_POINT)
def test_point_to_point_answers_the_cli_queries(solve: Any):
    tiny, weights = read_fixture("tiny-sp")

    route = solve(tiny, weights, 0, 2)
    back = solve(tiny, weights, 1, 0)

    assert route is not None
    assert (route.distance, route.edges.tolist()) == (3, [0, 3])
    assert back is not None
    assert (back.distance, back.edges.tolist()) == (1, [3, 4])
    assert solve(tiny, weights, 0, 3) is None


def test_astar_with_a_consistent_heuristic_gives_dijkstras_distance():
    tiny, weights = read_fixture("tiny-sp")
    # Each node's distance to node 2, and zero for node 3, which reaches nothing.
    heuristic = [3, 1, 0, 0]

    route = path_search.astar(tiny, weights, 0, 2, heuristic)

    assert route is not None
    assert route.distance == path_search.dijkstra(tiny, weights, 0).distances[2]
    assert route.edges.tolist() == [0, 3]


def test_astar_refuses_an_inconsistent_heuristic():
    tiny, weights = read_fixture("tiny-sp")
    # Node 1 is an edge of weight 1 from node 2, so 2 overestimates its distance.
    heuristic = [3, 2, 0, 0]

    with pytest.raises(ValueError, match="the heuristic is not consistent on edge 3 from node 1 to node 2"):
        path_search.astar(tiny, weights, 0, 2, heuristic)


@pytest.mark.parametrize(
    ("heuristic", "error"),
    [([0, 0], ValueError), ([0, 0, -1], ValueError), ([0, 0, 2**62], ValueError), ([0.0, 0.0, 0.0], TypeError)],
)
def test_astar_refuses_a_heuristic_rust_refuses(heuristic: Any, error: type[Exception]):
    with pytest.raises(error):
        path_search.astar(graph.Digraph(3, [0, 1], [1, 2]), [1, 1], 0, 2, heuristic)


def test_yen_finds_the_cli_paths():
    tiny, weights = read_fixture("tiny-sp")

    paths = path_search.yen(tiny, weights, 0, 2, 2)

    assert [(path.length, path.edges.tolist()) for path in paths] == [(3, [0, 3]), (5, [0, 2])]


def test_yen_gives_every_simple_path_when_there_are_fewer_than_k():
    tiny, weights = read_fixture("tiny-sp")

    paths = path_search.yen(tiny, weights, 0, 2, 10)

    assert [(path.length, path.edges.tolist()) for path in paths] == [(3, [0, 3]), (5, [0, 2]), (9, [1])]
    assert path_search.yen(tiny, weights, 0, 3, 10) == []
    assert [path.edges.tolist() for path in path_search.yen(tiny, weights, 1, 1, 10)] == [[]]


@pytest.mark.parametrize("solve", [path_search.bidirectional_dijkstra, zero_heuristic, path_search.yen])
@pytest.mark.parametrize(
    ("weights", "target"),
    [([1], 2), ([1, -1], 2), ([1, 2**61], 2), ([1, 1], 3), ([1, 1], -1), ([1, 1], 2**32)],
)
def test_point_to_point_refuses_what_rust_refuses(solve: Any, weights: Any, target: int):
    path = graph.Digraph(3, [0, 1], [1, 2])
    arguments = (path, weights, 0, target, 1) if solve is path_search.yen else (path, weights, 0, target)

    with pytest.raises(ValueError):
        solve(*arguments)


@pytest.mark.parametrize("solve", [path_search.bidirectional_dijkstra, zero_heuristic, path_search.yen])
def test_point_to_point_takes_int64_weights_only(solve: Any):
    single_edge = graph.Digraph(2, [0], [1])
    arguments = (single_edge, [1.0], 0, 1, 1) if solve is path_search.yen else (single_edge, [1.0], 0, 1)

    with pytest.raises(TypeError):
        solve(*arguments)


def test_yen_refuses_a_negative_k():
    with pytest.raises(ValueError, match="k must be a count"):
        path_search.yen(graph.Digraph(2, [0], [1]), [1], 0, 1, -1)


@pytest.mark.parametrize("kind", BOTH_KINDS)
def test_graph_edges_run_both_ways(kind: Any):
    path = kind(3, [1, 2], [0, 1])

    distances = path_search.dijkstra(path, [1, 2], 0).distances.tolist()
    all_pairs = path_search.johnson(path, [1, 2])
    assert isinstance(all_pairs, path_search.AllPairsShortestPaths)
    matrix = all_pairs.distances

    if kind is graph.Graph:
        assert distances == [0, 1, 3]
        assert (matrix == matrix.T).all()
    else:
        assert distances == [0, INF, INF]
        assert matrix.tolist() == [[0, INF, INF], [1, 0, INF], [3, 2, 0]]


def test_an_undirected_negative_edge_is_a_negative_cycle():
    cycle = path_search.bellman_ford(graph.Graph(2, [0], [1]), [-1], 0)

    assert isinstance(cycle, path_search.NegativeCycle)
    assert cycle.edges.tolist() == [0, 0]


def test_dag_paths_find_a_cycle_in_any_undirected_edge():
    cycle = path_search.dag_shortest_paths(graph.Graph(2, [0], [1]), [1], 0)

    assert isinstance(cycle, path_search.Cycle)
    assert cycle.edges.tolist() == [0, 0]


@pytest.mark.parametrize("solve", SINGLE_SOURCE)
def test_single_source_results_are_read_only(solve: Any):
    found = solve(graph.Digraph(2, [0], [1]), [1], 0)
    values = found.lengths if isinstance(found, path_search.LongestPaths) else found.distances

    with pytest.raises(ValueError):
        values[0] = 1
    with pytest.raises(ValueError):
        found.parents[0] = 1


@pytest.mark.parametrize("solve", ALL_PAIRS)
def test_all_pairs_results_are_read_only(solve: Any):
    found = solve(graph.Digraph(2, [0], [1]), [1])

    with pytest.raises(ValueError):
        found.distances[0, 0] = 1
    with pytest.raises(ValueError):
        found.parents[0, 0] = 1


def test_point_to_point_paths_are_read_only():
    single_edge = graph.Digraph(2, [0], [1])
    route = path_search.bidirectional_dijkstra(single_edge, [1], 0, 1)
    (path,) = path_search.yen(single_edge, [1], 0, 1, 1)

    assert route is not None
    with pytest.raises(ValueError):
        route.edges[0] = 1
    with pytest.raises(ValueError):
        path.edges[0] = 1


def test_hierarchy_route_is_read_only():
    route = path_search.ContractionHierarchy(graph.Digraph(2, [0], [1]), [1]).query(0, 1)

    assert route is not None
    with pytest.raises(ValueError):
        route.edges[0] = 1


@pytest.mark.parametrize("solve", SINGLE_SOURCE)
@pytest.mark.parametrize("dtype", [np.int64, np.float64])
def test_single_source_accepts_the_largest_magnitude(solve: Any, dtype: Any):
    # With three nodes k is 16, so kW stays below 2**63 up to W = 2**59 - 1.
    largest = 2**59 - 1 if dtype is np.int64 else np.finfo(np.float64).max / 16
    path = graph.Digraph(3, [0, 1], [1, 2])

    solve(path, np.array([largest, 0], dtype=dtype), 0)
    with pytest.raises(ValueError):
        solve(path, np.array([largest * 2 if dtype is np.float64 else 2**59, 0], dtype=dtype), 0)


@pytest.mark.parametrize("solve", ALL_PAIRS)
def test_all_pairs_accept_the_largest_magnitude(solve: Any):
    # With three nodes k is 16, so k**2 W stays below 2**63 up to W = 2**55 - 1.
    path = graph.Digraph(3, [0, 1], [1, 2])

    solve(path, [2**55 - 1, 0])
    with pytest.raises(ValueError):
        solve(path, [2**55, 0])


@pytest.mark.parametrize("solve", [path_search.bellman_ford, *ALL_PAIRS])
def test_float_rounding_that_fails_the_check_raises(solve: Any):
    # Node 1 falls from 0.1 to 0.09999999999999998 around a cycle of weight zero.
    rounding = graph.Digraph(3, [0, 1, 2], [1, 2, 1])
    weights = [0.1, 0.4, -0.4]

    with pytest.raises(ValueError, match="rounding"):
        solve(rounding, weights) if solve in ALL_PAIRS else solve(rounding, weights, 0)


@pytest.mark.parametrize("solve", SINGLE_SOURCE)
@pytest.mark.parametrize(
    ("weights", "source"),
    [
        ([1], 0),
        ([1, 2, 3], 0),
        ([math.nan, 1.0], 0),
        ([-math.inf, 1.0], 0),
        ([1, 2], 3),
        ([1, 2], -1),
        ([1, 2], 2**32),
        (np.ones((1, 2), dtype=np.int64), 0),
        (np.array(1, dtype=np.int64), 0),
    ],
)
def test_single_source_refuses_what_rust_refuses(solve: Any, weights: Any, source: int):
    with pytest.raises(ValueError):
        solve(graph.Digraph(3, [0, 1], [1, 2]), weights, source)


def test_dijkstra_refuses_a_negative_weight():
    with pytest.raises(ValueError, match="edge 1 has a negative weight"):
        path_search.dijkstra(graph.Digraph(3, [0, 1], [1, 2]), [1, -1], 0)


@pytest.mark.parametrize("solve", ALL_PAIRS)
@pytest.mark.parametrize("weights", [[1], [math.nan, 1.0], np.ones((1, 2), dtype=np.int64)])
def test_all_pairs_refuse_what_rust_refuses(solve: Any, weights: Any):
    with pytest.raises(ValueError):
        solve(graph.Digraph(3, [0, 1], [1, 2]), weights)


@pytest.mark.parametrize("solve", [*SINGLE_SOURCE, *ALL_PAIRS])
@pytest.mark.parametrize(
    "weights",
    [
        np.array([1], dtype=np.int32),
        np.array([1], dtype=np.float32),
        np.array([1], dtype=">i8"),
        np.array([1.0], dtype=">f8"),
        [2**64],
    ],
)
def test_other_weights_are_not_cast(solve: Any, weights: Any):
    single_edge = graph.Digraph(2, [0], [1])

    with pytest.raises(TypeError):
        solve(single_edge, weights) if solve in ALL_PAIRS else solve(single_edge, weights, 0)


@pytest.mark.parametrize("solve", [*SINGLE_SOURCE, *ALL_PAIRS])
def test_solvers_need_a_graph(solve: Any):
    with pytest.raises(TypeError):
        solve(None, [1]) if solve in ALL_PAIRS else solve(None, [1], 0)
