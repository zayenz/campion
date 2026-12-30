import math
from fractions import Fraction
from pathlib import Path
from typing import Any, cast

import gecode_iris as iris
import numpy as np
import pytest
from campion import graph

FIXTURES = Path(__file__).parents[3] / "crates/campion-graph/tests/fixtures"
TINY_FIXTURE = FIXTURES / "tiny-edge.dimacs"
BOTH_KINDS = [graph.Graph, graph.Digraph]
FORMATS = Path(__file__).parents[3] / "crates/campion-graph/formats"
EDGE_SPEC = iris.Spec.load(FORMATS / "edge.iris")
SP_SPEC = iris.Spec.load(FORMATS / "sp.iris")
CNF_SPEC = iris.Spec.load(FORMATS / "dimacs-cnf.iris")
MAX_SPEC = iris.Spec.load(FORMATS / "max.iris")
MIN_SPEC = iris.Spec.load(FORMATS / "min.iris")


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


def read_finite_graph(path: Path) -> tuple[Any, list[int]]:
    """Reads a fixture as a graph of its finite edges, with the file's id of each,
    as the command line does for an unweighted matching."""
    node_count, sources, targets, costs = read_edges(path)
    file_edges = [edge for edge, cost in enumerate(costs) if cost != graph.INF]
    finite = graph.Graph(node_count, [sources[edge] for edge in file_edges], [targets[edge] for edge in file_edges])
    return finite, file_edges


def read_left_nodes(path: Path) -> list[int]:
    """Reads the 0-based left nodes of a DIMACS `p asn` file."""
    return [int(line.split()[1]) - 1 for line in path.read_text().splitlines() if line.startswith("n ")]


def test_bipartite_matching_solves_the_cli_fixture():
    path, file_edges = read_finite_graph(FIXTURES / "tiny-bipartite.dimacs")

    found = graph.maximum_bipartite_matching(path, [False, True, False, True])

    # The command-line test of this fixture expects the same edges, which it
    # reads without the infinite edge and reports by the file's ids.
    assert [file_edges[edge] for edge in found.edges] == [0, 2]
    assert found.edges.dtype == np.int64
    assert found.mates.tolist() == [0, 1, 4, 5]
    assert len(found.cover) == 2


def test_bipartite_matching_leaves_free_nodes_at_minus_one():
    # Both left nodes want right node 2, and only node 1 has another choice.
    found = graph.maximum_bipartite_matching(
        graph.Graph(5, [0, 1, 1], [2, 2, 3]), np.array([0, 0, 1, 1, 1], dtype=bool)
    )

    assert found.edges.tolist() == [0, 2]
    assert found.mates.tolist() == [0, 4, 1, 5, -1]
    assert found.cover.tolist() == [0, 1]


@pytest.mark.parametrize(
    "is_right",
    [
        [False, True, False],
        [False, True, False, True, False],
        [False, False, True, True],
        np.zeros((1, 4), dtype=bool),
        np.array(True),
    ],
)
def test_bipartite_matching_refuses_sides_that_do_not_fit(is_right: Any):
    with pytest.raises(ValueError):
        graph.maximum_bipartite_matching(graph.Graph(4, [0, 1, 2, 1], [1, 2, 3, 1]), is_right)


@pytest.mark.parametrize("is_right", [[0, 1], np.array([0, 1]), "ab", True])
def test_bipartite_sides_are_not_cast(is_right: Any):
    with pytest.raises(TypeError):
        graph.maximum_bipartite_matching(graph.Graph(2, [0], [1]), is_right)


def test_general_matching_solves_the_cli_fixture():
    blossom, file_edges = read_finite_graph(FIXTURES / "tiny-blossom.dimacs")

    found = graph.maximum_matching(blossom)

    # The command-line test of this fixture expects the same edges.
    assert [file_edges[edge] for edge in found.edges] == [3, 5, 6]
    assert found.edges.dtype == np.int64
    assert found.barrier.tolist() == []
    assert -1 not in found.mates.tolist()


def test_general_matching_returns_its_barrier():
    # Node 1 is the only neighbour of nodes 0, 2 and 3.
    found = graph.maximum_matching(graph.Graph(4, [1, 1, 1], [0, 2, 3]))

    assert len(found.edges) == 1
    assert found.barrier.tolist() == [1]
    assert found.mates.tolist().count(-1) == 2


@pytest.mark.parametrize(("dtype", "value_type"), COST_TYPES)
def test_assignment_solves_the_cli_fixture(dtype: Any, value_type: type):
    path = FIXTURES / "tiny-asn.dimacs"
    bipartite, costs = read_graph(path)
    left = read_left_nodes(path)
    is_right = [node not in left for node in range(bipartite.node_count)]

    found = graph.minimum_assignment(bipartite, is_right, costs_of(costs, dtype))

    # The command-line test of this fixture expects the same edges and cost.
    assert isinstance(found, graph.Assignment)
    assert found.edges.tolist() == [0, 1]
    assert found.cost == 3
    assert type(found.cost) is value_type
    assert found.potentials.dtype == dtype
    assert len(found.potentials) == 4
    # The initialisation solves this fixture, so no search runs.
    assert found.scans == 0


def test_infeasible_assignment_returns_a_hall_violator():
    # Without its finite edges, node 1 has no partner.
    bipartite = graph.Graph(4, [0, 0, 1, 1], [2, 3, 2, 3])

    found = graph.minimum_assignment(bipartite, [False, False, True, True], [1, 2, graph.INF, graph.INF])

    assert isinstance(found, graph.HallViolator)
    assert found.nodes.dtype == np.int64
    assert found.nodes.tolist() == [1]


def test_assignment_with_an_empty_side_is_empty():
    found = graph.minimum_assignment(graph.Graph(2, [], []), [True, True], np.array([], dtype=np.int64))

    assert isinstance(found, graph.Assignment)
    assert found.edges.tolist() == []
    assert found.cost == 0


@pytest.mark.parametrize("dtype", [np.int64, np.float64])
def test_assignment_accepts_the_largest_magnitude(dtype: Any):
    # One node on the smaller side, so 16M must stay finite.
    largest = 2**59 - 1 if dtype == np.int64 else 2.0**1019

    found = graph.minimum_assignment(graph.Graph(2, [0], [1]), [False, True], np.array([-largest], dtype=dtype))

    assert isinstance(found, graph.Assignment)
    assert found.cost == -largest


@pytest.mark.parametrize(
    ("is_right", "costs"),
    [
        ([False, True], [1, 1]),
        ([False, False, True], [1, 1]),
        ([False, True, True], [1]),
        ([False, True, True], [1, 1, 1]),
        ([False, True, True], np.ones((1, 2), dtype=np.int64)),
        ([False, True, True], np.array(1, dtype=np.int64)),
        ([False, True, True], [math.nan, 1.0]),
        ([False, True, True], [-math.inf, 1.0]),
        ([False, True, True], [2**59, 1]),
        ([False, True, True], [-(2**59), 1]),
        ([False, True, True], [2.0**1020, 1.0]),
        ([False, True, True], [-(2**63 - 1), 1]),
        ([False, True, True], [-(2**63), 1]),
    ],
)
def test_assignment_refuses_what_rust_refuses(is_right: list[bool], costs: Any):
    with pytest.raises(ValueError):
        graph.minimum_assignment(graph.Graph(3, [0, 0], [1, 2]), is_right, costs)


def test_assignment_refuses_an_invalid_cost_on_a_self_loop():
    with pytest.raises(ValueError):
        graph.minimum_assignment(graph.Graph(2, [0, 1], [1, 1]), [False, True], [1.0, -math.inf])


def test_assignment_refuses_other_types():
    bipartite = graph.Graph(2, [0], [1])
    with pytest.raises(TypeError):
        graph.minimum_assignment(bipartite, [False, True], np.array([1], dtype=np.int32))
    with pytest.raises(TypeError):
        graph.minimum_assignment(bipartite, [0, 1], [1])
    with pytest.raises(TypeError):
        graph.minimum_assignment(graph.Digraph(2, [0], [1]), [False, True], [1])  # ty: ignore[invalid-argument-type]


def read_assignment(path: Path) -> tuple[Any, list[bool], list[int]]:
    """Reads a DIMACS `p asn` file as a graph, its sides and its costs."""
    bipartite, costs = read_graph(path)
    left = read_left_nodes(path)
    return bipartite, [node not in left for node in range(bipartite.node_count)], costs


@pytest.mark.parametrize(("dtype", "value_type"), COST_TYPES)
def test_bottleneck_assignment_solves_the_cli_fixture(dtype: Any, value_type: type):
    bipartite, is_right, costs = read_assignment(FIXTURES / "bottleneck-asn.dimacs")

    found = graph.bottleneck_assignment(bipartite, is_right, costs_of(costs, dtype))

    # The command-line test of this fixture expects the same edges and bottleneck.
    assert isinstance(found, graph.BottleneckAssignment)
    assert found.edges.tolist() == [2, 3]
    assert found.bottleneck == 3
    assert type(found.bottleneck) is value_type
    # Below 3 only edge 0 is left, so node 1 has no partner.
    assert found.violator.dtype == np.int64
    assert found.violator.tolist() == [1]


@pytest.mark.parametrize(("dtype", "value_type"), COST_TYPES)
def test_k_best_assignments_solve_the_cli_fixture(dtype: Any, value_type: type):
    bipartite, is_right, costs = read_assignment(FIXTURES / "k-best-asn.dimacs")

    found = graph.k_best_assignments(bipartite, is_right, costs_of(costs, dtype), 10)

    # The command-line test of this fixture expects the same assignments, of which
    # the first two differ only in a parallel edge.
    assert isinstance(found, list)
    assert [assignment.edges.tolist() for assignment in found] == [[0, 2], [1, 2], [3, 4]]
    assert [assignment.cost for assignment in found] == [3, 6, 6]
    assert all(type(assignment.cost) is value_type for assignment in found)
    assert found[0].edges.dtype == np.int64


def test_k_best_assignments_stop_at_k():
    bipartite, is_right, costs = read_assignment(FIXTURES / "k-best-asn.dimacs")

    found = graph.k_best_assignments(bipartite, is_right, costs, 2)

    assert isinstance(found, list)
    assert [assignment.cost for assignment in found] == [3, 6]
    assert graph.k_best_assignments(bipartite, is_right, costs, 0) == []


@pytest.mark.parametrize("dtype", [np.int64, np.float64])
def test_forced_pair_costs_solve_the_fixture(dtype: Any):
    bipartite, is_right, costs = read_assignment(FIXTURES / "k-best-asn.dimacs")

    forced = graph.forced_pair_costs(bipartite, is_right, costs_of(costs, dtype))

    # Each edge costs what the cheapest assignment that k-best lists with it does.
    assert forced == [3, 6, 3, 6, 6]


def test_a_forced_pair_with_no_completion_is_none():
    # Edges 0 and 1 join the same pair, edge 1 at a large but finite cost, and
    # forcing edge 2 leaves node 1 with no partner.
    bipartite = graph.Graph(4, [0, 0, 0, 1], [2, 2, 3, 3])
    expensive = 2**50

    forced = graph.forced_pair_costs(bipartite, [False, False, True, True], [1, expensive, 2, 3])

    assert forced == [4, expensive + 3, None, 4]


def test_a_dense_forced_pair_with_no_completion_is_none():
    # Row 1 can only take column 0, so pairing row 0 with it leaves row 1 without one.
    costs = np.array([[1, 2, graph.INF], [3, graph.INF, graph.INF]])

    forced = graph.dense_forced_pair_costs(costs)

    assert forced == [[None, 5, None], [5, None, None]]


def test_dense_forced_pair_costs_of_float_costs_keep_their_type():
    forced = graph.dense_forced_pair_costs(np.array([[1.0, math.inf], [2.0, 4.0]]))

    assert forced == [[5.0, None], [None, 5.0]]
    assert all(type(cost) is float for row in forced for cost in row if cost is not None)


def test_forced_pair_costs_of_an_infeasible_assignment_are_none():
    bipartite = graph.Graph(4, [0, 0, 1, 1], [2, 3, 2, 3])

    forced = graph.forced_pair_costs(bipartite, [False, False, True, True], [1, 2, graph.INF, graph.INF])

    assert forced == [None, None, None, None]


def test_assignment_extensions_return_a_hall_violator_when_infeasible():
    # Without its finite edges, node 1 has no partner.
    bipartite = graph.Graph(4, [0, 0, 1, 1], [2, 3, 2, 3])
    is_right = [False, False, True, True]
    costs = [1, 2, graph.INF, graph.INF]

    bottleneck = graph.bottleneck_assignment(bipartite, is_right, costs)
    k_best = graph.k_best_assignments(bipartite, is_right, costs, 3)

    assert isinstance(bottleneck, graph.HallViolator)
    assert bottleneck.nodes.tolist() == [1]
    assert isinstance(k_best, graph.HallViolator)
    assert k_best.nodes.tolist() == [1]


def test_assignment_extensions_refuse_what_rust_refuses():
    bipartite = graph.Graph(2, [0], [1])
    with pytest.raises(ValueError):
        graph.bottleneck_assignment(bipartite, [False, True], [1, 2])
    with pytest.raises(ValueError):
        graph.k_best_assignments(bipartite, [False, True], [1], -1)
    with pytest.raises(ValueError):
        graph.forced_pair_costs(bipartite, [False, True], [math.nan])
    with pytest.raises(ValueError):
        graph.dense_forced_pair_costs([1, 2])
    with pytest.raises(TypeError):
        graph.dense_forced_pair_costs(np.array([[1]], dtype=np.int32))


@pytest.mark.parametrize(("dtype", "value_type"), COST_TYPES)
def test_maximum_weight_matching_solves_the_cli_fixture(dtype: Any, value_type: type):
    path, weights = read_graph(FIXTURES / "tiny-weighted.dimacs")

    found = graph.maximum_weight_matching(path, costs_of(weights, dtype))

    # The command-line test of this fixture expects the same edges and weight.
    assert found.edges.tolist() == [2]
    assert found.weight == 10
    assert type(found.weight) is value_type
    assert found.mates.tolist() == [-1, 4, 5, -1]
    assert found.duals.doubled_nodes.dtype == dtype
    assert len(found.duals.doubled_nodes) == 4


@pytest.mark.parametrize(("dtype", "value_type"), COST_TYPES)
def test_maximum_cardinality_matching_solves_the_cli_fixture(dtype: Any, value_type: type):
    path, weights = read_graph(FIXTURES / "tiny-weighted.dimacs")

    found = graph.maximum_cardinality_matching(path, costs_of(weights, dtype))

    # The command-line test of this fixture expects the same edges and weight.
    assert found.matching.edges.tolist() == [0, 4]
    assert found.matching.weight == 2
    assert type(found.matching.weight) is value_type
    assert found.barrier.dtype == np.int64
    assert found.barrier.tolist() == []


@pytest.mark.parametrize(("dtype", "value_type"), COST_TYPES)
def test_minimum_weight_perfect_matching_solves_the_cli_fixture(dtype: Any, value_type: type):
    cycle, weights = read_graph(FIXTURES / "tiny-perfect.dimacs")

    found = graph.minimum_weight_perfect_matching(cycle, costs_of(weights, dtype))

    # The command-line test of this fixture expects the same edges and weight.
    assert isinstance(found, graph.WeightedMatching)
    assert found.edges.tolist() == [4, 5]
    assert found.weight == 7
    assert type(found.weight) is value_type


def test_minimum_weight_perfect_matching_returns_a_barrier_if_none_exists():
    star, weights = read_graph(FIXTURES / "tiny-no-perfect.dimacs")

    found = graph.minimum_weight_perfect_matching(star, weights)

    # The command-line test of this fixture reports it infeasible.
    assert isinstance(found, graph.Barrier)
    assert found.nodes.dtype == np.int64
    assert found.nodes.tolist() == [0]


def test_graph_of_no_nodes_has_an_empty_perfect_matching():
    found = graph.minimum_weight_perfect_matching(graph.Graph(0, [], []), np.array([], dtype=np.int64))

    assert isinstance(found, graph.WeightedMatching)
    assert found.edges.tolist() == []
    assert found.weight == 0


def test_weighted_duals_list_each_blossom():
    # A triangle of equal weights: every node dual is zero, and one blossom pays.
    triangle = graph.Graph(3, [0, 1, 2], [1, 2, 0])

    duals = graph.maximum_weight_matching(triangle, [2, 2, 2]).duals

    assert duals.doubled_nodes.tolist() == [0, 0, 0]
    assert duals.blossom_offsets.tolist() == [0, 3]
    assert sorted(duals.blossom_nodes.tolist()) == [0, 1, 2]
    assert duals.blossom_duals.dtype == np.int64
    assert duals.blossom_duals.tolist() == [2]


def test_matching_results_are_read_only():
    triangle = graph.Graph(3, [0, 1, 2], [1, 2, 0])
    found = graph.maximum_weight_matching(triangle, [2, 2, 2])
    bipartite = graph.maximum_bipartite_matching(graph.Graph(2, [0], [1]), [False, True])

    arrays = [found.mates, found.edges, found.duals.doubled_nodes, found.duals.blossom_nodes]
    for array in [*arrays, found.duals.blossom_offsets, found.duals.blossom_duals, bipartite.cover]:
        with pytest.raises(ValueError):
            array[0] = 0


WEIGHTED_SOLVES = [
    graph.maximum_weight_matching,
    graph.maximum_cardinality_matching,
    graph.minimum_weight_perfect_matching,
]


@pytest.mark.parametrize("solve", WEIGHTED_SOLVES)
@pytest.mark.parametrize(
    ("node_count", "largest"),
    [(2, 2**58 - 1), (3, 2**57 - 1), (2, -(2**58 - 1)), (2, 2.0**1018)],
)
def test_weighted_matching_accepts_the_largest_magnitude(solve: Any, node_count: int, largest: Any):
    solve(graph.Graph(node_count, [0], [1]), [largest])


@pytest.mark.parametrize("solve", WEIGHTED_SOLVES)
@pytest.mark.parametrize(
    ("node_count", "weights"),
    [
        (2, [1, 1]),
        (2, []),
        (2, np.ones((1, 1), dtype=np.int64)),
        (2, np.array(1, dtype=np.int64)),
        (2, [math.nan]),
        (2, [-math.inf]),
        (2, [2**58]),
        (3, [2**57]),
        (3, [-(2**57)]),
        (2, [2.0**1019]),
        (2, [-(2**63 - 1)]),
        (2, [-(2**63)]),
    ],
)
def test_weighted_matching_refuses_what_rust_refuses(solve: Any, node_count: int, weights: Any):
    with pytest.raises(ValueError):
        solve(graph.Graph(node_count, [0], [1]), weights)


def test_perfect_matching_range_comes_before_a_verdict():
    # The star has no perfect matching, but its weights are out of range first.
    with pytest.raises(ValueError):
        graph.minimum_weight_perfect_matching(graph.Graph(4, [1, 1, 1], [0, 2, 3]), [2**57, 1, 1])


@pytest.mark.parametrize("solve", WEIGHTED_SOLVES)
def test_weighted_matching_refuses_other_dtypes_and_digraphs(solve: Any):
    with pytest.raises(TypeError):
        solve(graph.Graph(2, [0], [1]), np.array([1], dtype=np.int32))
    with pytest.raises(TypeError):
        solve(graph.Graph(2, [0], [1]), np.array([1], dtype=">i8"))
    with pytest.raises(TypeError):
        solve(graph.Digraph(2, [0], [1]), [1])


@pytest.mark.parametrize(
    "solve",
    [
        graph.maximum_matching,
        lambda digraph: graph.maximum_bipartite_matching(digraph, [False, True]),
    ],
)
def test_unweighted_matchings_refuse_digraphs(solve: Any):
    with pytest.raises(TypeError):
        solve(graph.Digraph(2, [0], [1]))


@pytest.mark.parametrize("extreme", [-(2**63 - 1), -(2**63)])
def test_extreme_costs_on_a_self_loop_are_accepted(extreme: int):
    built = graph.Graph(2, [0, 0], [1, 0])
    costs = np.array([3, extreme], dtype=np.int64)

    assignment = graph.minimum_assignment(built, [False, True], costs)
    assert isinstance(assignment, graph.Assignment)
    assert assignment.cost == 3
    assert graph.maximum_weight_matching(built, costs).weight == 3
    assert graph.maximum_cardinality_matching(built, costs).matching.weight == 3
    perfect = graph.minimum_weight_perfect_matching(built, costs)
    assert isinstance(perfect, graph.WeightedMatching)
    assert perfect.weight == 3


def test_cover_ignores_self_loops():
    found = graph.maximum_bipartite_matching(graph.Graph(1, [0], [0]), [False])

    assert found.edges.tolist() == []
    assert found.cover.tolist() == []


def test_strongly_connected_components_solve_the_cli_fixture():
    digraph, _ = read_graph(FIXTURES / "tiny-sp.dimacs", graph.Digraph)

    found = graph.strongly_connected_components(digraph)

    # The command-line test of this fixture expects the same count and labels.
    assert found.count == 2
    assert found.labels.dtype == np.int64
    assert found.labels.tolist() == [1, 1, 0]


def test_labels_never_fall_along_an_edge():
    # Nodes 1 and 2 form a cycle, entered from node 0 and leaving to node 3.
    digraph = graph.Digraph(4, [2, 1, 0, 2], [1, 2, 1, 3])

    found = graph.strongly_connected_components(digraph)

    assert found.count == 3
    assert found.labels.tolist() == [0, 1, 1, 2]


def test_topological_order_runs_every_edge_forward():
    chain = graph.Digraph(3, [2, 0, 1], [0, 1, 1])

    order = graph.topological_order(chain)

    assert isinstance(order, np.ndarray)
    assert order.dtype == np.int64
    assert order.tolist() == [2, 0, 1]


def test_topological_order_of_a_cycle_returns_its_arcs():
    digraph, _ = read_graph(FIXTURES / "tiny-sp.dimacs", graph.Digraph)

    found = graph.topological_order(digraph)

    # Arc 0 runs forward along edge 0 from node 0 to node 1, and arc 6 along
    # edge 3 back. The self-loop is no cycle.
    assert isinstance(found, graph.Cycle)
    assert found.arcs.dtype == np.int64
    assert sorted(found.arcs.tolist()) == [0, 6]


def test_self_loops_leave_a_topological_order():
    order = graph.topological_order(graph.Digraph(2, [0, 1, 0], [0, 1, 1]))

    assert isinstance(order, np.ndarray)
    assert order.tolist() == [0, 1]


def test_condensation_contracts_each_component():
    # Nodes 1 and 2 form a cycle with a self-loop on node 1, and two parallel
    # edges leave it for node 3.
    digraph = graph.Digraph(4, [0, 1, 2, 1, 1, 2], [1, 2, 1, 1, 3, 3])

    found = graph.condensation(digraph)

    assert isinstance(found.graph, graph.Digraph)
    assert (found.graph.node_count, found.graph.edge_count) == (3, 3)
    assert found.input_edges.tolist() == [0, 4, 5]
    assert found.labels.tolist() == [0, 1, 1, 2]


def test_directed_results_are_read_only():
    digraph = graph.Digraph(2, [0, 1], [1, 0])
    cycle = graph.topological_order(digraph)
    assert isinstance(cycle, graph.Cycle)
    order = graph.topological_order(graph.Digraph(1, [], []))
    assert isinstance(order, np.ndarray)
    contracted = graph.condensation(digraph)
    tree = graph.minimum_arborescence(digraph, [1, 1], 0)
    assert isinstance(tree, graph.Arborescence)

    labels = graph.strongly_connected_components(digraph).labels
    arrays = [labels, cycle.arcs, order, contracted.labels, tree.edges, tree.dual_parents, tree.dual_values]
    for array in arrays:
        with pytest.raises(ValueError):
            array[0] = 0


@pytest.mark.parametrize(
    "solve",
    [
        graph.strongly_connected_components,
        graph.topological_order,
        graph.condensation,
        lambda undirected: graph.minimum_arborescence(undirected, [1], 0),
    ],
)
def test_directed_algorithms_refuse_graphs(solve: Any):
    with pytest.raises(TypeError):
        solve(graph.Graph(2, [0], [1]))


@pytest.mark.parametrize(
    ("root", "dtype", "value_type", "expected_weight", "expected_edges"),
    [
        (0, np.int64, int, 13, [0, 2, 3, 5]),
        (0, np.float64, float, 13, [0, 2, 3, 5]),
        (2, np.int64, int, 9, [2, 3, 5, 8]),
    ],
)
def test_minimum_arborescence_solves_the_cli_fixture(
    root: int, dtype: Any, value_type: type, expected_weight: int, expected_edges: list[int]
):
    digraph, weights = read_graph(FIXTURES / "tiny-arborescence.dimacs", graph.Digraph)

    found = graph.minimum_arborescence(digraph, costs_of(weights, dtype), root)

    # The command-line tests of this fixture expect the same edges and weights,
    # with `--root 1` and `--root 3`, as the command line counts nodes from 1.
    assert isinstance(found, graph.Arborescence)
    assert found.edges.tolist() == expected_edges
    assert found.weight == expected_weight
    assert type(found.weight) is value_type
    assert found.dual_parents.dtype == np.int64
    assert found.dual_values.dtype == dtype
    assert len(found.dual_parents) == len(found.dual_values)
    assert sum(found.dual_values.tolist()) == expected_weight


def test_minimum_arborescence_returns_every_unreachable_node():
    digraph, weights = read_graph(FIXTURES / "tiny-sp.dimacs", graph.Digraph)

    found = graph.minimum_arborescence(digraph, costs_of(weights, np.int64), 0)

    # The command-line test of this fixture reports it infeasible. Node 2 has
    # only a self-loop, and its infinite edge into node 0 enters the root.
    assert isinstance(found, graph.Unreachable)
    assert found.nodes.dtype == np.int64
    assert found.nodes.tolist() == [2]


def test_arborescence_duals_list_each_contracted_set():
    # Nodes 1 and 2 form a cheap cycle, which the root must break into.
    digraph = graph.Digraph(3, [0, 0, 1, 2], [1, 2, 2, 1])

    found = graph.minimum_arborescence(digraph, [5, 7, 1, 1], 0)

    assert isinstance(found, graph.Arborescence)
    assert found.edges.tolist() == [0, 2]
    assert found.weight == 6
    assert found.dual_parents.tolist() == [-1, 3, 3, -1]
    assert found.dual_values.tolist() == [0, 1, 1, 4]


def test_arborescence_of_one_node_is_empty():
    found = graph.minimum_arborescence(graph.Digraph(1, [0], [0]), np.array([-(2**63)], dtype=np.int64), 0)

    assert isinstance(found, graph.Arborescence)
    assert found.edges.tolist() == []
    assert found.weight == 0


@pytest.mark.parametrize(
    ("node_count", "largest"),
    [(2, 2**58 - 1), (3, 2**57 - 1), (2, -(2**58 - 1)), (2, 2.0**1018)],
)
def test_minimum_arborescence_accepts_the_largest_magnitude(node_count: int, largest: Any):
    edges = node_count - 1
    chain = graph.Digraph(node_count, list(range(edges)), list(range(1, node_count)))
    weights = np.array([largest] + [0] * (edges - 1))

    found = graph.minimum_arborescence(chain, weights, 0)

    assert isinstance(found, graph.Arborescence)
    assert found.weight == largest


@pytest.mark.parametrize("extreme", [-(2**63 - 1), -(2**63), 2**60])
def test_unusable_arcs_are_exempt_from_the_range(extreme: int):
    # Edge 1 is a self-loop and edge 2 enters the root.
    digraph = graph.Digraph(2, [0, 1, 1], [1, 1, 0])
    for position in [1, 2]:
        weights = np.array([3, 0, 0], dtype=np.int64)
        weights[position] = extreme

        found = graph.minimum_arborescence(digraph, weights, 0)

        assert isinstance(found, graph.Arborescence)
        assert found.weight == 3


@pytest.mark.parametrize(
    ("node_count", "weights", "root"),
    [
        (2, [1, 1], 0),
        (2, [], 0),
        (2, np.ones((1, 1), dtype=np.int64), 0),
        (2, np.array(1, dtype=np.int64), 0),
        (2, [math.nan], 0),
        (2, [-math.inf], 0),
        (2, [1], 2),
        (2, [1], -1),
        (2, [1], 2**32),
        (2, [2**58], 0),
        (3, [2**57], 0),
        (3, [-(2**57)], 0),
        (2, [2.0**1019], 0),
        (2, [-(2**63 - 1)], 0),
        (2, [-(2**63)], 0),
    ],
)
def test_minimum_arborescence_refuses_what_rust_refuses(node_count: int, weights: Any, root: int):
    with pytest.raises(ValueError):
        graph.minimum_arborescence(graph.Digraph(node_count, [0], [1]), weights, root)


@pytest.mark.parametrize("weights", [[math.nan, 1.0], [-math.inf, 1.0]])
def test_minimum_arborescence_refuses_an_invalid_weight_on_an_unusable_arc(weights: list[float]):
    # Edge 0 is a self-loop.
    with pytest.raises(ValueError):
        graph.minimum_arborescence(graph.Digraph(2, [0, 0], [0, 1]), weights, 0)


def test_minimum_arborescence_needs_a_root_in_the_graph():
    with pytest.raises(ValueError):
        graph.minimum_arborescence(graph.Digraph(0, [], []), np.array([], dtype=np.int64), 0)


def test_minimum_arborescence_weights_are_not_cast():
    with pytest.raises(TypeError):
        graph.minimum_arborescence(graph.Digraph(2, [0], [1]), np.array([1], dtype=np.int32), 0)
    with pytest.raises(TypeError):
        graph.minimum_arborescence(graph.Digraph(2, [0], [1]), np.array([1], dtype=">i8"), 0)


def read_edge_fixture(name: str, kind: Any = graph.Graph) -> Any:
    """Reads a DIMACS `p edge` fixture as a graph of `kind` with Iris."""
    path = FIXTURES / name
    data = EDGE_SPEC.read(path.read_bytes(), origin=str(path))
    # The spec declares node_count an integer.
    node_count = cast(int, data["node_count"])
    sources = [node - 1 for node in data.ints("first")]
    targets = [node - 1 for node in data.ints("second")]
    return kind(node_count, sources, targets)


# The command-line tests in crates/campion-cli/tests/graph.rs assert the same results for
# `tiny-edge.dimacs`: a triangle of nodes 0, 1 and 3 through a parallel edge, and node 2
# with only a self-loop.


def test_core_decomposition_solves_the_cli_fixture():
    found = graph.core_decomposition(read_edge_fixture("tiny-edge.dimacs"))

    assert found.core_numbers.dtype == np.int64
    assert found.core_numbers.tolist() == [2, 2, 0, 2]
    assert found.order.tolist() == [2, 3, 1, 0]
    assert found.degeneracy == 2


def test_dsatur_solves_the_cli_fixture():
    found = graph.greedy_colouring(read_edge_fixture("tiny-edge.dimacs"))

    assert found.colours.dtype == np.int64
    assert found.colours.tolist() == [0, 1, 0, 2]
    assert found.colour_count == 3
    assert found.clique.tolist() == [0, 1, 3]


@pytest.mark.parametrize("algorithm", ["dsatur", "largest_first", "smallest_last", "rlf"])
def test_each_colouring_meets_the_clique_bound_on_the_cli_fixture(algorithm: Any):
    found = graph.greedy_colouring(read_edge_fixture("tiny-edge.dimacs"), algorithm)

    assert found.colour_count == 3
    assert len(found.clique) == 3


def test_chordal_recognition_solves_the_cli_fixture():
    found = graph.recognise_chordal(read_edge_fixture("tiny-edge.dimacs"))

    assert isinstance(found, graph.PerfectEliminationOrder)
    assert found.order.tolist() == [2, 1, 3, 0]
    assert found.colouring.clique.tolist() == [0, 1, 3]
    assert found.colouring.colour_count == 3
    assert found.colouring.colours.tolist() == [0, 2, 0, 1]
    assert found.independent_set.tolist() == [1, 2]


def test_a_graph_that_is_not_chordal_returns_a_chordless_cycle():
    found = graph.recognise_chordal(read_edge_fixture("cut-edge.dimacs"))

    # The command-line test of this fixture reports it infeasible.
    assert isinstance(found, graph.ChordlessCycle)
    assert found.nodes.dtype == np.int64
    assert found.nodes.tolist() == [2, 6, 5, 1]


@pytest.mark.parametrize(
    ("algorithm", "order", "bag_nodes", "bag_offsets", "edges"),
    [
        ("min_fill", [0, 1, 2, 3], [0, 1, 3, 1, 3, 2, 3], [0, 3, 5, 6, 7], [[0, 1], [1, 3], [2, 3]]),
        ("min_degree", [2, 0, 1, 3], [2, 0, 1, 3, 1, 3, 3], [0, 1, 4, 6, 7], [[0, 3], [1, 2], [2, 3]]),
    ],
)
def test_tree_decomposition_solves_the_cli_fixture(
    algorithm: Any, order: list[int], bag_nodes: list[int], bag_offsets: list[int], edges: list[list[int]]
):
    found = graph.tree_decomposition(read_edge_fixture("tiny-edge.dimacs"), algorithm)

    assert found.order.tolist() == order
    assert found.bag_nodes.tolist() == bag_nodes
    assert found.bag_offsets.tolist() == bag_offsets
    assert found.edges.dtype == np.int64
    assert found.edges.tolist() == edges
    assert found.width == 2


def test_tree_decomposition_of_no_nodes_has_no_bags():
    found = graph.tree_decomposition(graph.Graph(0, [], []))

    assert found.bag_offsets.tolist() == [0]
    assert found.edges.shape == (0, 2)
    assert found.width == 0


def test_order_results_are_read_only():
    tiny = read_edge_fixture("tiny-edge.dimacs")
    cores = graph.core_decomposition(tiny)
    colouring = graph.greedy_colouring(tiny)
    chordal = graph.recognise_chordal(tiny)
    assert isinstance(chordal, graph.PerfectEliminationOrder)
    cycle = graph.recognise_chordal(read_edge_fixture("cut-edge.dimacs"))
    assert isinstance(cycle, graph.ChordlessCycle)
    decomposition = graph.tree_decomposition(tiny)

    arrays = [cores.core_numbers, cores.order, colouring.colours, colouring.clique, chordal.order]
    arrays += [chordal.independent_set, cycle.nodes, decomposition.order, decomposition.bag_nodes]
    for array in [*arrays, decomposition.bag_offsets, decomposition.edges]:
        with pytest.raises(ValueError):
            array[0] = 0


def test_maximal_cliques_solve_the_cli_fixture():
    found = graph.maximal_cliques(read_edge_fixture("tiny-edge.dimacs"))

    assert all(clique.dtype == np.int64 for clique in found)
    assert sorted(clique.tolist() for clique in found) == [[0, 1, 3], [2]]
    with pytest.raises(ValueError):
        found[0][0] = 0


def test_maximal_cliques_stop_at_the_limit():
    # The command-line test of this fixture counts two cliques of two nodes and four
    # triangles.
    cut_graph = read_edge_fixture("cut-edge.dimacs")
    every = sorted(clique.tolist() for clique in graph.maximal_cliques(cut_graph))

    assert sorted(len(clique) for clique in every) == [2, 2, 3, 3, 3, 3]
    first = graph.maximal_cliques(cut_graph, 4)
    assert len(first) == 4
    assert all(clique.tolist() in every for clique in first)
    assert graph.maximal_cliques(cut_graph, 0) == []
    assert sorted(clique.tolist() for clique in graph.maximal_cliques(cut_graph, 7)) == every


def test_maximal_cliques_of_no_nodes_are_none():
    assert graph.maximal_cliques(graph.Graph(0, [], [])) == []


def test_maximal_cliques_refuse_a_negative_limit():
    with pytest.raises(ValueError, match="limit"):
        graph.maximal_cliques(graph.Graph(1, [], []), -1)


# The command-line tests of `campion graph edge-colouring` and `campion graph planarity`
# assert the same results for these fixtures.


def test_edge_colouring_of_a_bipartite_graph_is_optimal():
    found = graph.colour_edges(read_edge_fixture("tiny-bipartite.dimacs"))

    # Edge 3 is a self-loop.
    assert found.colours.dtype == np.int64
    assert found.colours.tolist() == [0, 2, 0, -1, 1]
    assert (found.colour_count, found.maximum_degree) == (3, 3)
    with pytest.raises(ValueError):
        found.colours[0] = 0


def test_edge_colouring_may_take_one_colour_more_than_the_maximum_degree():
    found = graph.colour_edges(read_edge_fixture("cut-edge.dimacs"))

    assert found.colours.tolist() == [2, 0, 1, 3, 0, 4, 0, 1, 0, 1, 2, 3]
    assert (found.colour_count, found.maximum_degree) == (5, 4)


def test_edge_colouring_refuses_parallel_edges_beside_an_odd_cycle():
    with pytest.raises(graph.ParallelEdgesError, match="edges 0 and 1 are parallel") as refusal:
        graph.colour_edges(read_edge_fixture("tiny-edge.dimacs"))
    assert isinstance(refusal.value, ValueError)


def test_a_planar_graph_returns_an_embedding():
    tiny = read_edge_fixture("tiny-edge.dimacs")

    found = graph.planarity(tiny)

    assert isinstance(found, graph.Embedding)
    assert found.rotation.dtype == np.int64
    assert found.rotation.tolist() == [0, 3, 8, 2, 1, 7, 4, 5, 9, 6]
    assert found.face_count == 4
    assert graph.is_planar(tiny) is True
    with pytest.raises(ValueError):
        found.rotation[0] = 0


def test_a_graph_that_is_not_planar_returns_a_kuratowski_subdivision():
    kuratowski = read_edge_fixture("kuratowski-edge.dimacs")

    found = graph.planarity(kuratowski)

    # Edges 10 and 11 are a parallel edge and a pendant edge.
    assert isinstance(found, graph.KuratowskiSubdivision)
    assert found.graph == "K3,3"
    assert found.edges.dtype == np.int64
    assert found.edges.tolist() == list(range(10))
    assert graph.is_planar(kuratowski) is False
    with pytest.raises(ValueError):
        found.edges[0] = 0


def test_a_complete_graph_of_five_nodes_is_its_own_kuratowski_subdivision():
    sources, targets = np.triu_indices(5, k=1)

    found = graph.planarity(graph.Graph(5, sources, targets))

    assert isinstance(found, graph.KuratowskiSubdivision)
    assert found.graph == "K5"
    assert found.edges.tolist() == list(range(10))


@pytest.mark.parametrize("solve", [graph.greedy_colouring, graph.tree_decomposition])
def test_an_unknown_algorithm_is_refused(solve: Any):
    with pytest.raises(ValueError, match="unknown"):
        solve(graph.Graph(1, [], []), "exact")


@pytest.mark.parametrize(
    "solve",
    [
        graph.core_decomposition,
        graph.greedy_colouring,
        graph.recognise_chordal,
        graph.tree_decomposition,
        graph.maximal_cliques,
        graph.colour_edges,
        graph.planarity,
        graph.is_planar,
    ],
)
def test_orders_and_decompositions_refuse_digraphs(solve: Any):
    with pytest.raises(TypeError):
        solve(graph.Digraph(2, [0], [1]))


# The command-line tests of `campion graph triangles`, `campion graph k-truss` and
# `campion graph statistics` assert the same results for `tiny-edge.dimacs` and
# `cut-edge.dimacs`. A `Digraph` counts as the undirected graph underneath it, so both
# kinds give the same results.


@pytest.mark.parametrize("kind", BOTH_KINDS)
def test_triangle_counts_solve_the_cli_fixtures(kind: Any):
    tiny = graph.triangle_counts(read_edge_fixture("tiny-edge.dimacs", kind))
    cut = graph.triangle_counts(read_edge_fixture("cut-edge.dimacs", kind))

    assert tiny.per_node.dtype == np.int64
    assert tiny.per_node.tolist() == [1, 1, 0, 1]
    assert tiny.total == 1
    assert cut.per_node.tolist() == [1, 2, 1, 2, 2, 1, 2, 1]
    assert cut.total == 4


@pytest.mark.parametrize("kind", BOTH_KINDS)
def test_clustering_is_exact_on_the_cli_fixtures(kind: Any):
    tiny = graph.clustering(read_edge_fixture("tiny-edge.dimacs", kind))
    cut = graph.clustering(read_edge_fixture("cut-edge.dimacs", kind))

    # The parallel edge closes the triangle once, and the self-loop at node 2 adds nothing.
    assert tiny.local == (1, 1, 0, 1)
    assert tiny.average == 0.75
    assert tiny.transitivity == 1
    third, two_thirds = Fraction(1, 3), Fraction(2, 3)
    assert cut.local == (1, third, third, two_thirds, two_thirds, third, third, 1)
    assert all(type(ratio) is Fraction for ratio in cut.local)
    assert cut.transitivity == Fraction(6, 13)
    assert type(cut.transitivity) is Fraction
    assert cut.average == pytest.approx(7 / 12, abs=1e-15)


@pytest.mark.parametrize("kind", BOTH_KINDS)
def test_truss_decomposition_solves_the_cli_fixtures(kind: Any):
    tiny = graph.truss_decomposition(read_edge_fixture("tiny-edge.dimacs", kind))
    cut = graph.truss_decomposition(read_edge_fixture("cut-edge.dimacs", kind))

    # The parallel edges share their pair's number, and the self-loop has none.
    assert tiny.truss_numbers.dtype == np.int64
    assert tiny.truss_numbers.tolist() == [3, 3, -1, 3, 3]
    assert tiny.order.dtype == np.int64
    assert tiny.order.tolist() == [[1, 3], [0, 3], [0, 1]]
    assert tiny.max_truss == 3
    assert cut.truss_numbers.tolist() == [3, 3, 2, 3, 3, 3, 3, 3, 3, 3, 2, 3]
    order = [[5, 6], [1, 2], [6, 7], [3, 6], [4, 5], [1, 4], [3, 7], [2, 6], [2, 3], [1, 5], [0, 4], [0, 1]]
    assert cut.order.tolist() == order
    assert cut.max_truss == 3


def test_measures_of_no_nodes_are_zero():
    empty = graph.Graph(0, [], [])

    assert graph.triangle_counts(empty).total == 0
    found = graph.clustering(empty)
    assert found.local == ()
    assert (found.average, found.transitivity) == (0.0, 0)
    decomposition = graph.truss_decomposition(empty)
    assert decomposition.order.shape == (0, 2)
    assert decomposition.max_truss == 0


def test_measure_results_are_read_only():
    tiny = read_edge_fixture("tiny-edge.dimacs")
    decomposition = graph.truss_decomposition(tiny)

    for array in [graph.triangle_counts(tiny).per_node, decomposition.truss_numbers, decomposition.order]:
        with pytest.raises(ValueError):
            array[0] = 0


def read_weighted_sp_fixture(name: str) -> tuple[Any, list[int]]:
    """Reads a DIMACS `p sp` fixture as a `Digraph` and its arc weights with Iris."""
    path = FIXTURES / name
    data = SP_SPEC.read(path.read_bytes(), origin=str(path))
    # The spec declares node_count an integer.
    node_count = cast(int, data["node_count"])
    tails = [node - 1 for node in data.ints("tail")]
    heads = [node - 1 for node in data.ints("head")]
    return graph.Digraph(node_count, tails, heads), data.ints("weight")


def read_sp_fixture(name: str) -> Any:
    """Reads a DIMACS `p sp` fixture as a `Digraph` with Iris."""
    return read_weighted_sp_fixture(name)[0]


def read_cnf_fixture(name: str) -> tuple[int, list[list[int]]]:
    """Reads a DIMACS `p cnf` fixture as a variable count and signed clauses with Iris."""
    path = FIXTURES / name
    data = CNF_SPEC.read(path.read_bytes(), origin=str(path))
    # The spec declares both counts integers.
    variable_count = cast(int, data["vars"])
    clauses = [data.ints("clause", position) for position in range(cast(int, data["clauses"]))]
    return variable_count, clauses


# The command-line tests in crates/campion-cli/tests/graph.rs assert the same immediate
# dominators and depth sums. From node 0 of `tiny-arborescence.dimacs` every path passes
# through node 2, and from node 2, node 0 is entered from node 3 alone.


@pytest.mark.parametrize(
    ("name", "root", "dominators", "order", "depth_sum"),
    [
        ("tiny-arborescence.dimacs", 0, [-1, 2, 0, 2, 2], [0, 2, 3, 1, 4], 7),
        ("tiny-arborescence.dimacs", 2, [3, 2, -1, 2, 2], [2, 4, 1, 3, 0], 5),
        ("tiny-sp.dimacs", 0, [-1, 0, -1], [0, 1], 1),
    ],
)
def test_dominator_tree_solves_the_cli_fixtures(
    name: str, root: int, dominators: list[int], order: list[int], depth_sum: int
):
    found = graph.dominator_tree(read_sp_fixture(name), root)

    assert found.immediate_dominators.tolist() == dominators
    assert found.low_high_order.tolist() == order
    assert found.depth_sum == depth_sum


@pytest.mark.parametrize("root", [3, -1, 2**32])
def test_dominator_tree_needs_a_root_in_the_graph(root: int):
    with pytest.raises(ValueError):
        graph.dominator_tree(graph.Digraph(3, [0], [1]), root)


def test_two_sat_solves_the_cli_fixture():
    variable_count, clauses = read_cnf_fixture("tiny-cnf.dimacs")

    assignment = graph.two_sat(variable_count, clauses)

    # The command-line test of this fixture expects the same assignment.
    assert isinstance(assignment, np.ndarray)
    assert assignment.dtype == np.bool_
    assert assignment.tolist() == [False, True, False]


def test_unsatisfiable_cli_fixture_returns_an_implication_cycle():
    variable_count, clauses = read_cnf_fixture("unsatisfiable-cnf.dimacs")

    cycle = graph.two_sat(variable_count, clauses)

    # The command line reports this fixture infeasible.
    assert isinstance(cycle, graph.ImplicationCycle)
    literals = cycle.literals.tolist()
    assert -literals[0] in literals
    following = literals[1:] + literals[:1]
    for literal, clause, implied in zip(literals, cycle.clauses.tolist(), following, strict=True):
        assert sorted(clauses[clause]) == sorted([-literal, implied])


def test_two_sat_reads_rows_of_an_array():
    # x1 or x2, not x1 or x2 and x1 or not x2 hold only when both are true.
    assignment = graph.two_sat(2, np.array([[1, 2], [-1, 2], [1, -2]], dtype=np.int32))

    assert isinstance(assignment, np.ndarray)
    assert assignment.tolist() == [True, True]


def test_two_sat_of_no_variables_is_empty():
    assignment = graph.two_sat(0, [])

    assert isinstance(assignment, np.ndarray)
    assert assignment.tolist() == []


@pytest.mark.parametrize(
    ("variable_count", "clauses"),
    [
        (3, [[1, 2, 3]]),
        (1, [[]]),
        (1, [[0]]),
        (1, [[1, 2]]),
        (1, [[-2]]),
        (1, [[2**64]]),
        (2**31, []),
        (2**32, []),
    ],
)
def test_two_sat_refuses_clauses_that_do_not_fit(variable_count: int, clauses: Any):
    with pytest.raises(ValueError):
        graph.two_sat(variable_count, clauses)


@pytest.mark.parametrize("clauses", [[[1.0]], [1], ["1"]])
def test_two_sat_literals_are_not_cast(clauses: Any):
    with pytest.raises(TypeError):
        graph.two_sat(1, clauses)


# The command-line tests assert the same trails. Nodes 3 and 4 of `two-triangles.dimacs`
# are odd, and node 0 of `tiny-euler-sp.dimacs` has one more arc out than in.


def test_euler_trail_solves_the_cli_fixture_of_a_graph():
    found = graph.euler_trail(read_edge_fixture("two-triangles.dimacs"))

    assert isinstance(found, graph.EulerTrail)
    assert found.arcs.tolist() == [4, 0, 2, 12, 6, 8, 10]
    assert not found.is_circuit


def test_euler_trail_solves_the_cli_fixture_of_a_digraph():
    found = graph.euler_trail(read_sp_fixture("tiny-euler-sp.dimacs"))

    assert isinstance(found, graph.EulerTrail)
    assert found.arcs.tolist() == [0, 8, 2, 4, 6]
    assert not found.is_circuit


def test_euler_trail_of_disconnected_edges_names_two_nodes():
    # The self-loop on node 2 of `tiny-edge.dimacs` lies apart from the other edges, so
    # the command line reports it infeasible.
    found = graph.euler_trail(read_edge_fixture("tiny-edge.dimacs"))

    assert isinstance(found, graph.Disconnected)
    assert sorted(found.nodes.tolist()) == [0, 2]


@pytest.mark.parametrize("kind", BOTH_KINDS)
def test_euler_trail_of_unbalanced_nodes_lists_them(kind: Any):
    star = kind(4, [0, 0, 0], [1, 2, 3])

    found = graph.euler_trail(star)

    assert isinstance(found, graph.Unbalanced)
    assert found.nodes.tolist() == [0, 1, 2, 3]


@pytest.mark.parametrize("kind", BOTH_KINDS)
def test_euler_trail_of_a_cycle_is_a_circuit(kind: Any):
    found = graph.euler_trail(kind(3, [0, 1, 2], [1, 2, 0]))

    assert isinstance(found, graph.EulerTrail)
    assert found.arcs.tolist() == [0, 2, 4]
    assert found.is_circuit


def test_classic_results_are_read_only():
    digraph = graph.Digraph(2, [0], [1])
    unsatisfiable = graph.two_sat(1, [[1], [-1]])
    assert isinstance(unsatisfiable, graph.ImplicationCycle)
    trail = graph.euler_trail(digraph)
    assert isinstance(trail, graph.EulerTrail)
    arrays = [
        graph.dominator_tree(digraph, 0).immediate_dominators,
        graph.two_sat(1, [[1]]),
        unsatisfiable.literals,
        trail.arcs,
    ]

    for array in arrays:
        with pytest.raises(ValueError):
            cast(Any, array)[0] = 0


def read_max_fixture(name: str) -> tuple[Any, list[int], int, int]:
    """Reads a DIMACS `p max` fixture as a `Digraph`, its capacities and its 0-based
    source and sink with Iris."""
    path = FIXTURES / name
    data = MAX_SPEC.read(path.read_bytes(), origin=str(path))
    # The spec declares node_count and both terminals integers.
    node_count = cast(int, data["node_count"])
    tails = [node - 1 for node in data.ints("tail")]
    heads = [node - 1 for node in data.ints("head")]
    source, sink = cast(int, data["source"]) - 1, cast(int, data["sink"]) - 1
    return graph.Digraph(node_count, tails, heads), data.ints("capacity"), source, sink


PUSH_RELABEL = ["push_relabel", "push_relabel_fifo"]

# The command-line tests in crates/campion-cli/tests/graph.rs assert the same values,
# flows, cuts and outcomes for push-relabel, Hao-Orlin and circulation.


@pytest.mark.parametrize("algorithm", PUSH_RELABEL)
@pytest.mark.parametrize(("dtype", "value_type"), COST_TYPES)
def test_push_relabel_solves_the_cli_fixture(algorithm: Any, dtype: Any, value_type: type):
    network, capacities, source, sink = read_max_fixture("flow-max.dimacs")

    found = graph.maximum_flow(network, costs_of(capacities, dtype), source, sink, algorithm)

    # The flow saturates every arc, so it is Dinic's flow too.
    assert isinstance(found, graph.MaximumFlow)
    assert found.value == 5
    assert type(found.value) is value_type
    assert found.flows.dtype == dtype
    assert found.flows.tolist() == [3, 2, 1, 2, 3]
    assert found.closest_to_source.tolist() == [True, False, False, False]
    assert found.closest_to_sink.tolist() == [True, True, True, False]
    assert found.is_cut_unique is False


@pytest.mark.parametrize("algorithm", PUSH_RELABEL)
def test_push_relabel_of_an_infinite_path_returns_its_arcs(algorithm: Any):
    network, capacities, source, sink = read_max_fixture("tiny-max.dimacs")

    found = graph.maximum_flow(network, capacities, source, sink, algorithm)

    # Arc 4 runs forward along edge 2, whose capacity is infinite.
    assert isinstance(found, graph.InfinitePath)
    assert found.arcs.tolist() == [4]


@pytest.mark.parametrize("algorithm", PUSH_RELABEL)
def test_push_relabel_on_a_graph_runs_either_way(algorithm: Any):
    found = graph.maximum_flow(graph.Graph(3, [0, 0], [1, 2]), [4, 9], 1, 0, algorithm)

    assert isinstance(found, graph.MaximumFlow)
    assert found.value == 4
    assert found.flows.tolist() == [-4, 0]


def test_maximum_flow_refuses_an_unknown_algorithm():
    with pytest.raises(ValueError, match="unknown maximum flow algorithm"):
        graph.maximum_flow(graph.Digraph(2, [0], [1]), [1], 0, 1, "fifo")  # ty: ignore[invalid-argument-type]


@pytest.mark.parametrize(("dtype", "value_type"), COST_TYPES)
def test_hao_orlin_solves_the_cli_fixture_of_a_digraph(dtype: Any, value_type: type):
    digraph, capacities = read_weighted_sp_fixture("cut-sp.dimacs")

    found = graph.global_minimum_cut(digraph, costs_of(capacities, dtype), "hao_orlin")

    # The arc of 4 back into the first triangle is the only one that enters it.
    assert isinstance(found, graph.GlobalCut)
    assert found.value == 4
    assert type(found.value) is value_type
    assert found.side.tolist() == [True, True, True, False, False, False]


def test_hao_orlin_finds_stoer_and_wagners_value_on_the_cli_fixture_of_a_graph():
    weighted, weights = read_graph(FIXTURES / "cut-edge.dimacs")

    found = graph.global_minimum_cut(weighted, weights, "hao_orlin")

    assert isinstance(found, graph.GlobalCut)
    assert found.value == 4
    assert found.side[0] == np.False_


def test_hao_orlin_of_an_infinite_cycle_returns_its_edges():
    cycle = graph.Digraph(3, [0, 1, 2], [1, 2, 0])

    found = graph.global_minimum_cut(cycle, [graph.INF] * 3, "hao_orlin")

    assert isinstance(found, graph.InfiniteEdges)
    assert found.edges.tolist() == [0, 1, 2]


@pytest.mark.parametrize(
    "capacities",
    [[1], [-1, 1], [math.nan, 1.0], [2**61, 0], np.ones((1, 2), dtype=np.int64)],
)
def test_hao_orlin_refuses_what_rust_refuses(capacities: Any):
    with pytest.raises(ValueError):
        graph.global_minimum_cut(graph.Digraph(3, [0, 1], [1, 2]), capacities, "hao_orlin")


def test_global_minimum_cut_refuses_an_unknown_algorithm():
    with pytest.raises(ValueError, match="unknown global minimum cut algorithm"):
        graph.global_minimum_cut(graph.Graph(2, [0], [1]), [1], "karger")  # ty: ignore[invalid-argument-type]


def read_min_fixture(name: str) -> tuple[Any, list[int], list[int], list[int]]:
    """Reads a DIMACS `p min` fixture with Iris as a `Digraph`, its supplies, its
    capacities and its lower bounds, ignoring its costs."""
    path = FIXTURES / name
    data = MIN_SPEC.read(path.read_bytes(), origin=str(path))
    # The spec declares node_count an integer.
    node_count = cast(int, data["node_count"])
    supplies = [0] * node_count
    # Each line is a row of every column, and id 0 marks a field its kind of line lacks.
    for node, supply in zip(data.ints("node"), data.ints("supply"), strict=True):
        if node != 0:
            supplies[node - 1] = supply
    columns = [data.ints(name) for name in ["tail", "head", "capacity", "lower"]]
    arcs = [row for row in zip(*columns, strict=True) if row[0] != 0]
    tails = [tail - 1 for tail, _, _, _ in arcs]
    heads = [head - 1 for _, head, _, _ in arcs]
    capacities = [capacity for _, _, capacity, _ in arcs]
    lower_bounds = [lower for _, _, _, lower in arcs]
    return graph.Digraph(node_count, tails, heads), supplies, capacities, lower_bounds


def test_feasible_circulation_solves_the_cli_fixture():
    network, supplies, capacities, lower_bounds = read_min_fixture("tiny-min.dimacs")

    flows = graph.feasible_circulation(network, supplies, capacities, lower_bounds)

    # 1 unit by way of node 1, which its lower bound asks for, and 2 along the second
    # parallel arc.
    assert isinstance(flows, np.ndarray)
    assert flows.dtype == np.int64
    assert flows.tolist() == [1, 1, 0, 2]


def test_infeasible_cli_fixture_returns_a_hoffman_barrier():
    network, supplies, capacities, lower_bounds = read_min_fixture("infeasible-min.dimacs")

    barrier = graph.feasible_circulation(network, supplies, capacities, lower_bounds)

    # Nodes 1 and 2 need 4 units, but only 2 and 1 can enter them.
    assert isinstance(barrier, graph.HoffmanBarrier)
    assert barrier.nodes.dtype == np.int64
    assert barrier.nodes.tolist() == [1, 2]


def test_feasible_circulation_refuses_the_unbalanced_cli_fixture():
    network, supplies, capacities, lower_bounds = read_min_fixture("unbalanced-min.dimacs")

    with pytest.raises(ValueError, match="the supplies sum to 1, not zero"):
        graph.feasible_circulation(network, supplies, capacities, lower_bounds)


def test_feasible_circulation_lower_bounds_default_to_zero():
    cycle = graph.Digraph(3, [0, 1, 2], [1, 2, 0])

    idle = graph.feasible_circulation(cycle, [0, 0, 0], [5, 5, 5])
    forced = graph.feasible_circulation(cycle, [0, 0, 0], [5, 5, 5], [0, 2, 0])

    assert isinstance(idle, np.ndarray)
    assert idle.tolist() == [0, 0, 0]
    assert isinstance(forced, np.ndarray)
    assert forced.tolist() == [2, 2, 2]


@pytest.mark.parametrize(
    ("supplies", "capacities", "lower_bounds"),
    [
        ([1, -1], [1], [0]),
        ([1, -1, 0], [1, 1], [0]),
        ([1, -1, 0], [1, 1], [2, 0]),
        ([1, -1, 0], [1, 1], [-1, 0]),
        ([1, -1, 0], [graph.INF, graph.INF], [graph.INF, 0]),
        ([1, -1, 0], [2**61, 0], [0, 0]),
        ([1, -1, 0], np.ones((1, 2), dtype=np.int64), [0, 0]),
    ],
)
def test_feasible_circulation_refuses_what_rust_refuses(supplies: Any, capacities: Any, lower_bounds: Any):
    with pytest.raises(ValueError):
        graph.feasible_circulation(graph.Digraph(3, [0, 1], [1, 2]), supplies, capacities, lower_bounds)


def test_feasible_circulation_takes_int64_and_a_digraph_only():
    path = graph.Digraph(2, [0], [1])
    with pytest.raises(TypeError):
        graph.feasible_circulation(path, [1, -1], [1.0])
    with pytest.raises(TypeError):
        graph.feasible_circulation(path, np.array([1, -1], dtype=np.int32), [1])
    with pytest.raises(TypeError):
        graph.feasible_circulation(path, [1, -1], [1], np.array([0], dtype=">i8"))
    with pytest.raises(TypeError):
        graph.feasible_circulation(graph.Graph(2, [0], [1]), [1, -1], [1])  # ty: ignore[invalid-argument-type]


def test_flow_extension_results_are_read_only():
    path = graph.Digraph(2, [0, 1], [1, 0])
    found = graph.maximum_flow(path, [1, 1], 0, 1, "push_relabel")
    assert isinstance(found, graph.MaximumFlow)
    cut = graph.global_minimum_cut(path, [1, 1], "hao_orlin")
    assert isinstance(cut, graph.GlobalCut)
    flows = graph.feasible_circulation(path, [0, 0], [1, 1], [1, 1])
    assert isinstance(flows, np.ndarray)
    barrier = graph.feasible_circulation(path, [1, -1], [0, 0])
    assert isinstance(barrier, graph.HoffmanBarrier)

    for array in [found.flows, cut.side, flows, barrier.nodes]:
        with pytest.raises(ValueError):
            cast(Any, array)[0] = 0
