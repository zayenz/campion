import math
from pathlib import Path
from typing import Any

import numpy as np
import pytest
from campion import graph

TINY_FIXTURE = Path(__file__).parents[3] / "crates/campion-graph/tests/fixtures/tiny-edge.dimacs"


def read_edges(path: Path) -> tuple[int, list[int], list[int], list[int]]:
    """Reads a DIMACS `p edge` file as a node count, 0-based edge ends and weights."""
    node_count = 0
    sources = []
    targets = []
    weights = []
    for line in path.read_text().splitlines():
        match line.split():
            case ["p", "edge", nodes, _]:
                node_count = int(nodes)
            case ["e", source, target, *weight]:
                sources.append(int(source) - 1)
                targets.append(int(target) - 1)
                weights.append(int(weight[0]) if weight else 1)
    return node_count, sources, targets, weights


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
def test_out_of_range_end_is_refused(end: Any):
    with pytest.raises(ValueError):
        graph.Graph(3, end, [0])
    with pytest.raises(ValueError):
        graph.Graph(3, [0], end)


def test_ends_must_pair_up():
    with pytest.raises(ValueError):
        graph.Graph(3, [0, 1], [1])


@pytest.mark.parametrize("node_count", [-1, 2**32])
def test_node_count_must_fit_in_32_bits(node_count: int):
    with pytest.raises(ValueError):
        graph.Graph(node_count, [], [])


@pytest.mark.parametrize("ends", [[0.0], np.array([0.0]), ["0"]])
def test_ends_that_are_not_integers_are_not_cast(ends: Any):
    with pytest.raises(TypeError):
        graph.Graph(3, ends, [1])


@pytest.mark.parametrize("dtype", [np.int16, np.int32, np.int64, np.uint32, np.uint64, ">i8"])
@pytest.mark.parametrize("shape", [(1, 1), (0, 2)])
def test_ends_must_have_one_dimension(dtype: Any, shape: tuple[int, int]):
    ends = np.zeros(shape, dtype=dtype)

    with pytest.raises(ValueError):
        graph.Graph(3, ends, [])
    with pytest.raises(ValueError):
        graph.Graph(3, [], ends)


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
