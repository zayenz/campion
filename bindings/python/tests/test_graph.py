import math
from pathlib import Path
from typing import Any

import numpy as np
import pytest
from campion import graph

FIXTURES = Path(__file__).parents[3] / "crates/campion-graph/tests/fixtures"
TINY_FIXTURE = FIXTURES / "tiny-edge.dimacs"
BOTH_KINDS = [graph.Graph, graph.Digraph]


def read_edges(path: Path) -> tuple[int, list[int], list[int], list[int]]:
    """Reads a DIMACS `p edge` or `p max` file as a node count, 0-based edge ends
    and costs."""
    node_count = 0
    sources = []
    targets = []
    costs = []
    for line in path.read_text().splitlines():
        match line.split():
            case ["p", _, nodes, _]:
                node_count = int(nodes)
            case ["e" | "a", source, target, *cost]:
                sources.append(int(source) - 1)
                targets.append(int(target) - 1)
                costs.append(int(cost[0]) if cost else 1)
    return node_count, sources, targets, costs


def read_terminals(path: Path) -> tuple[int, int]:
    """Reads the 0-based source and sink of a DIMACS `p max` file."""
    terminals = {}
    for line in path.read_text().splitlines():
        match line.split():
            case ["n", node, kind]:
                terminals[kind] = int(node) - 1
    return terminals["s"], terminals["t"]


def read_graph(path: Path, kind: Any = graph.Graph) -> tuple[Any, list[int]]:
    """Reads a fixture as a graph of `kind` and its costs."""
    node_count, sources, targets, costs = read_edges(path)
    return kind(node_count, np.array(sources), np.array(targets)), costs


@pytest.mark.parametrize(
    ("dtype", "forbidden", "expected_weight"),
    [(np.int64, graph.INF, -2), (np.float64, math.inf, -2.0)],
)
def test_solves_the_cli_fixture(dtype: Any, forbidden: Any, expected_weight: Any):
    node_count, sources, targets, weights = read_edges(TINY_FIXTURE)
    costs = [forbidden if weight == graph.INF else weight for weight in weights]

    forest = graph.minimum_spanning_forest(
        graph.Graph(node_count, np.array(sources), np.array(targets)),
        np.array(costs, dtype=dtype),
    )

    # The command-line test of this fixture expects the same edges and cost.
    assert forest.edges.tolist() == [1, 3]
    assert forest.weight == expected_weight
    assert type(forest.weight) is type(expected_weight)


@pytest.mark.parametrize(
    ("weights", "expected_weight"),
    [([5, 5, -1], 4), ([0.5, 0.5, -0.25], 0.25)],
)
def test_solves_from_lists(weights: list[Any], expected_weight: Any):
    two_components = graph.Graph(4, [0, 0, 2], [1, 1, 3])

    forest = graph.minimum_spanning_forest(two_components, weights)

    assert forest.edges.tolist() == [0, 2]
    assert forest.weight == expected_weight
    assert type(forest.weight) is type(expected_weight)


@pytest.mark.parametrize("dtype", [np.int16, np.int32, np.int64, np.uint32, np.uint64, ">i8"])
def test_ends_may_have_any_integer_dtype(dtype: Any):
    built = graph.Graph(3, np.array([0, 1], dtype=dtype), np.array([1, 2], dtype=dtype))

    assert (built.node_count, built.edge_count) == (3, 2)
    assert graph.minimum_spanning_forest(built, [1, 2]).edges.tolist() == [0, 1]


def test_strided_arrays_are_read_by_element():
    ends = np.array([0, 9, 1, 9, 2, 9])
    costs = np.array([1, 9, 2, 9])

    forest = graph.minimum_spanning_forest(graph.Graph(4, ends[0:4:2], ends[2:6:2]), costs[::2])

    assert forest.edges.tolist() == [0, 1]
    assert forest.weight == 3


@pytest.mark.parametrize(("dtype", "expected_weight"), [("i8", 2), ("f8", 2.0)])
def test_unaligned_weights_keep_their_dtype(dtype: str, expected_weight: Any):
    costs = np.array([(1, 2)], dtype=[("tag", "u1"), ("cost", dtype)])["cost"]

    weight = graph.minimum_spanning_forest(graph.Graph(2, [0], [1]), costs).weight

    assert weight == expected_weight
    assert type(weight) is type(expected_weight)


def test_graph_with_no_edges_has_an_empty_forest():
    forest = graph.minimum_spanning_forest(graph.Graph(2, [], []), np.array([], dtype=np.int64))

    assert forest.edges.dtype == np.int64
    assert forest.edges.tolist() == []
    assert forest.weight == 0


def test_forest_edges_are_read_only():
    forest = graph.minimum_spanning_forest(graph.Graph(2, [0], [1]), [1])

    with pytest.raises(ValueError):
        forest.edges[0] = 1


@pytest.mark.parametrize(
    "end",
    [
        [3],
        [-1],
        [2**32],
        [2**64],
        np.array([3]),
        np.array([3], dtype=np.uint32),
        np.array([-1]),
        np.array([2**32]),
        np.array([-1], dtype=np.int32),
        np.array([2**63], dtype=np.uint64),
    ],
)
@pytest.mark.parametrize("kind", BOTH_KINDS)
def test_out_of_range_end_is_refused(kind: Any, end: Any):
    with pytest.raises(ValueError):
        kind(3, end, [0])
    with pytest.raises(ValueError):
        kind(3, [0], end)


@pytest.mark.parametrize("kind", BOTH_KINDS)
def test_ends_must_pair_up(kind: Any):
    with pytest.raises(ValueError):
        kind(3, [0, 1], [1])


@pytest.mark.parametrize("kind", BOTH_KINDS)
@pytest.mark.parametrize("node_count", [-1, 2**32])
def test_node_count_must_fit_in_32_bits(kind: Any, node_count: int):
    with pytest.raises(ValueError):
        kind(node_count, [], [])


@pytest.mark.parametrize("kind", BOTH_KINDS)
@pytest.mark.parametrize("ends", [[0.0], np.array([0.0]), ["0"]])
def test_ends_that_are_not_integers_are_not_cast(kind: Any, ends: Any):
    with pytest.raises(TypeError):
        kind(3, ends, [1])


@pytest.mark.parametrize("kind", BOTH_KINDS)
@pytest.mark.parametrize("dtype", [np.int16, np.int32, np.int64, np.uint32, np.uint64, ">i8"])
@pytest.mark.parametrize("shape", [(), (1, 1), (0, 2)])
def test_ends_must_have_one_dimension(kind: Any, dtype: Any, shape: tuple[int, ...]):
    ends = np.zeros(shape, dtype=dtype)

    with pytest.raises(ValueError):
        kind(3, ends, [])
    with pytest.raises(ValueError):
        kind(3, [], ends)


@pytest.mark.parametrize(
    "weights",
    [
        [1],
        [1, 2, 3],
        np.array([1.0]),
        np.ones((1, 2), dtype=np.int64),
        np.array(1, dtype=np.int64),
        np.array(1.0),
        [math.nan, 1.0],
        [-math.inf, 1.0],
        [-(2**63), 0],
    ],
)
def test_weights_that_do_not_fit_are_refused(weights: Any):
    with pytest.raises(ValueError):
        graph.minimum_spanning_forest(graph.Graph(3, [0, 1], [1, 2]), weights)


@pytest.mark.parametrize(
    "weights",
    [
        np.array([1], dtype=np.int32),
        np.array([1], dtype=np.float32),
        np.array([1], dtype=np.uint64),
        np.array([True]),
        np.array([1], dtype=">i8"),
        np.array([1.0], dtype=">f8"),
        [2**64],
    ],
)
def test_other_weights_are_not_cast(weights: Any):
    with pytest.raises(TypeError):
        graph.minimum_spanning_forest(graph.Graph(2, [0], [1]), weights)


def test_digraph_counts_its_nodes_and_edges():
    built = graph.Digraph(3, np.array([0, 1, 1]), np.array([1, 0, 2]))

    assert (built.node_count, built.edge_count) == (3, 3)


def costs_of(costs: list[int], dtype: Any) -> Any:
    """Returns fixture costs as an array of `dtype`, with infinite costs kept."""
    forbidden = graph.INF if dtype == np.int64 else math.inf
    return np.array([forbidden if cost == graph.INF else cost for cost in costs], dtype=dtype)


COST_TYPES = [(np.int64, int), (np.float64, float)]


@pytest.mark.parametrize(("dtype", "value_type"), COST_TYPES)
def test_maximum_flow_solves_the_cli_fixture(dtype: Any, value_type: type):
    path = FIXTURES / "flow-max.dimacs"
    network, capacities = read_graph(path, graph.Digraph)
    source, sink = read_terminals(path)

    found = graph.maximum_flow(network, costs_of(capacities, dtype), source, sink)

    # The command-line test of this fixture expects the same value and flows.
    assert isinstance(found, graph.MaximumFlow)
    assert found.value == 5
    assert type(found.value) is value_type
    assert found.flows.dtype == dtype
    assert found.flows.tolist() == [3, 2, 1, 2, 3]
    assert found.closest_to_source.dtype == np.bool_
    assert found.closest_to_source.tolist() == [True, False, False, False]
    assert found.closest_to_sink.tolist() == [True, True, True, False]
    assert found.is_cut_unique is False
    assert found.phases > 0


def test_maximum_flow_of_an_infinite_path_returns_its_arcs():
    path = FIXTURES / "tiny-max.dimacs"
    network, capacities = read_graph(path, graph.Digraph)
    source, sink = read_terminals(path)

    found = graph.maximum_flow(network, costs_of(capacities, np.int64), source, sink)

    # The command-line test of this fixture reports it infeasible. Arc 4 runs
    # forward along edge 2, whose capacity is infinite.
    assert isinstance(found, graph.InfinitePath)
    assert found.arcs.dtype == np.int64
    assert found.arcs.tolist() == [4]


def test_maximum_flow_on_a_graph_runs_either_way():
    # The flow from node 1 to node 0 runs against both edges' ends.
    path = graph.Graph(3, [0, 0], [1, 2])

    found = graph.maximum_flow(path, [4, 9], 1, 0)

    assert isinstance(found, graph.MaximumFlow)
    assert found.value == 4
    assert found.flows.tolist() == [-4, 0]
    assert found.closest_to_source.tolist() == [False, True, False]
    assert found.closest_to_sink.tolist() == [False, True, False]
    assert found.is_cut_unique is True


def test_maximum_flow_results_are_read_only():
    found = graph.maximum_flow(graph.Digraph(2, [0], [1]), [1], 0, 1)

    assert isinstance(found, graph.MaximumFlow)
    for array in [found.flows, found.closest_to_source, found.closest_to_sink]:
        with pytest.raises(ValueError):
            array[0] = 0


@pytest.mark.parametrize("dtype", [np.int64, np.float64])
def test_maximum_flow_accepts_the_largest_total(dtype: Any):
    # With T the total of the finite capacities, 4T must stay finite.
    largest = 2**61 - 1 if dtype == np.int64 else 2.0**1021
    capacities = np.array([largest, 0], dtype=dtype)

    found = graph.maximum_flow(graph.Digraph(3, [0, 1], [1, 2]), capacities, 0, 1)

    assert isinstance(found, graph.MaximumFlow)
    assert found.value == largest


@pytest.mark.parametrize(
    ("capacities", "source", "sink"),
    [
        ([1], 0, 2),
        ([1, 2, 3], 0, 2),
        ([math.nan, 1.0], 0, 2),
        ([-math.inf, 1.0], 0, 2),
        ([-1, 1], 0, 2),
        ([2**61, 0], 0, 2),
        ([2.0**1022, 0.0], 0, 2),
        (np.ones((1, 2), dtype=np.int64), 0, 2),
        (np.zeros((0, 2), dtype=np.int64), 0, 2),
        (np.array(1, dtype=np.int64), 0, 2),
        ([1, 1], 0, 3),
        ([1, 1], -1, 2),
        ([1, 1], 0, 2**32),
        ([1, 1], 1, 1),
    ],
)
@pytest.mark.parametrize("kind", BOTH_KINDS)
def test_maximum_flow_refuses_what_rust_refuses(kind: Any, capacities: Any, source: int, sink: int):
    with pytest.raises(ValueError):
        graph.maximum_flow(kind(3, [0, 1], [1, 2]), capacities, source, sink)


@pytest.mark.parametrize(
    "capacities",
    [np.array([1], dtype=np.int32), np.array([1], dtype=">i8"), np.array([1.0], dtype=">f8")],
)
def test_maximum_flow_capacities_are_not_cast(capacities: Any):
    with pytest.raises(TypeError):
        graph.maximum_flow(graph.Digraph(2, [0], [1]), capacities, 0, 1)


def test_maximum_flow_needs_a_graph():
    with pytest.raises(TypeError):
        graph.maximum_flow(None, [1], 0, 1)  # ty: ignore[invalid-argument-type]


@pytest.mark.parametrize(("dtype", "value_type"), COST_TYPES)
def test_global_minimum_cut_solves_the_cli_fixture(dtype: Any, value_type: type):
    weighted, weights = read_graph(FIXTURES / "cut-edge.dimacs")

    found = graph.global_minimum_cut(weighted, costs_of(weights, dtype))

    # The command-line test of this fixture expects the same value and side.
    assert isinstance(found, graph.GlobalCut)
    assert found.value == 4
    assert type(found.value) is value_type
    assert found.side.dtype == np.bool_
    assert found.side.tolist() == [False, False, True, True, False, False, True, True]


def test_global_minimum_cut_of_infinite_edges_returns_them():
    weighted, weights = read_graph(FIXTURES / "infinite-edge.dimacs")

    found = graph.global_minimum_cut(weighted, costs_of(weights, np.float64))

    # The command-line test of this fixture reports it infeasible.
    assert isinstance(found, graph.InfiniteEdges)
    assert found.edges.dtype == np.int64
    assert found.edges.tolist() == [0, 1]


@pytest.mark.parametrize(
    "weights",
    [
        [1],
        [1, 2, 3],
        [math.nan, 1.0],
        [-math.inf, 1.0],
        [-1, 1],
        [2**62, 0],
        [2.0**1023, 0.0],
        np.ones((1, 2), dtype=np.int64),
        np.array(1.0),
    ],
)
def test_global_minimum_cut_refuses_what_rust_refuses(weights: Any):
    with pytest.raises(ValueError):
        graph.global_minimum_cut(graph.Graph(3, [0, 1], [1, 2]), weights)


def test_global_minimum_cut_needs_two_nodes():
    with pytest.raises(ValueError):
        graph.global_minimum_cut(graph.Graph(1, [0], [0]), [1])


@pytest.mark.parametrize(("dtype", "value_type"), COST_TYPES)
def test_minimum_cut_tree_solves_the_cli_fixture(dtype: Any, value_type: type):
    weighted, weights = read_graph(FIXTURES / "two-triangles.dimacs")

    tree = graph.minimum_cut_tree(weighted, costs_of(weights, dtype))

    # The command-line test of this fixture expects the same total, and the same
    # parent and value per child.
    assert tree.total == 41
    assert type(tree.total) is value_type
    assert tree.children.tolist() == [1, 2, 3, 4, 5]
    assert tree.parents.tolist() == [0, 0, 2, 3, 3]
    assert tree.values.dtype == dtype
    assert tree.values.tolist() == [10, 10, 1, 10, 10]
    assert tree.minimum_cut(0, 4) == 1
    assert type(tree.minimum_cut(0, 1)) is value_type
    assert tree.minimum_cut(4, 5) == 10
    side = tree.side(3)
    assert side is not None
    assert side.tolist() == [False, False, False, True, True, True]


def test_cut_tree_methods_return_none_for_nodes_it_lacks():
    tree = graph.minimum_cut_tree(graph.Graph(3, [0, 1], [1, 2]), [4, 1])

    assert tree.minimum_cut(1, 1) is None
    assert tree.minimum_cut(0, 3) is None
    assert tree.side(0) is None
    assert tree.side(3) is None


@pytest.mark.parametrize("node", [-1, 2**32])
def test_cut_tree_methods_refuse_ids_outside_32_bits(node: int):
    tree = graph.minimum_cut_tree(graph.Graph(2, [0], [1]), [1])

    with pytest.raises(ValueError):
        tree.minimum_cut(0, node)
    with pytest.raises(ValueError):
        tree.side(node)


def test_cut_tree_of_one_node_has_no_edges():
    tree = graph.minimum_cut_tree(graph.Graph(1, [], []), np.array([], dtype=np.int64))

    assert tree.children.tolist() == []
    assert tree.total == 0


@pytest.mark.parametrize(
    "weights",
    [
        [1],
        [1, 2, 3],
        [math.nan, 1.0],
        [math.inf, 1.0],
        [-math.inf, 1.0],
        [graph.INF, 1],
        [-1, 1],
        [2**61, 0],
        [2.0**1022, 0.0],
        np.ones((1, 2), dtype=np.int64),
        np.array(1, dtype=np.int64),
    ],
)
def test_minimum_cut_tree_refuses_what_rust_refuses(weights: Any):
    with pytest.raises(ValueError):
        graph.minimum_cut_tree(graph.Graph(3, [0, 1], [1, 2]), weights)


@pytest.mark.parametrize("solve", [graph.global_minimum_cut, graph.minimum_cut_tree])
def test_cuts_refuse_other_dtypes_and_digraphs(solve: Any):
    with pytest.raises(TypeError):
        solve(graph.Graph(2, [0], [1]), np.array([1], dtype=np.int32))
    with pytest.raises(TypeError):
        solve(graph.Graph(2, [0], [1]), np.array([1], dtype=">i8"))
    with pytest.raises(TypeError):
        solve(graph.Digraph(2, [0], [1]), [1])
