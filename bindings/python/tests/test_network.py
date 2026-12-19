import math
from collections.abc import Callable
from fractions import Fraction
from pathlib import Path

import numpy as np
import pytest
from campion import graph, network

FIXTURES = Path(__file__).parents[3] / "crates/campion-network/tests/fixtures"


def read_edge_list(name: str) -> graph.Graph:
    """Reads a fixture edge list whose node ids already run from 0 without gaps."""
    lines = (FIXTURES / name).read_text().splitlines()
    pairs = [[int(end) for end in line.split()] for line in lines if line and not line.startswith("#")]
    sources, targets = zip(*pairs, strict=True)
    return graph.Graph(max(max(sources), max(targets)) + 1, sources, targets)


def read_dimacs(name: str) -> tuple[graph.Graph | graph.Digraph, np.ndarray]:
    """Reads a fixture DIMACS file, `p edge` as a graph and `p sp` as a digraph,
    with its weights."""
    kind, node_count, sources, targets, weights = "", 0, [], [], []
    for line in (FIXTURES / name).read_text().splitlines():
        match line.split():
            case ["p", problem, nodes, _]:
                kind, node_count = problem, int(nodes)
            case ["e" | "a", source, target, weight]:
                sources.append(int(source) - 1)
                targets.append(int(target) - 1)
                weights.append(int(weight))
    kind_of_graph = graph.Digraph if kind == "sp" else graph.Graph
    return kind_of_graph(node_count, sources, targets), np.array(weights, dtype=np.int64)


# The command-line tests in crates/campion-cli/tests/network.rs assert the same values
# for these fixtures.


@pytest.mark.parametrize(
    ("name", "weighted", "length", "witness"),
    [
        ("cycle-with-pendant.txt", False, 4, (1, 6)),
        ("multigraph-path.dimacs", False, 3, (3, 0)),
        ("multigraph-path.dimacs", True, 9, (3, 0)),
        ("chorded-cycle.dimacs", False, 3, (1, 0)),
        ("chorded-cycle.dimacs", True, 7, (0, 3)),
    ],
)
def test_diameter_matches_the_cli_fixtures(name: str, weighted: bool, length: int, witness: tuple[int, int]):
    if name.endswith(".txt"):
        found = network.diameter(read_edge_list(name))
    else:
        instance, weights = read_dimacs(name)
        found = network.diameter(instance, weights if weighted else None)

    assert (found.length, found.witness) == (length, witness)


@pytest.mark.parametrize(
    ("graph_of", "message"),
    [
        (lambda: read_edge_list("disconnected.txt"), "not connected"),
        (lambda: read_dimacs("empty.dimacs")[0], "no node"),
        (lambda: read_dimacs("linked-pages.dimacs")[0], "not strongly connected"),
    ],
)
def test_a_graph_without_a_diameter_raises(graph_of: Callable[[], graph.Graph | graph.Digraph], message: str):
    with pytest.raises(ValueError, match=message):
        network.diameter(graph_of())


def test_distance_weights_must_be_positive_int64():
    instance, weights = read_dimacs("zero-weight.dimacs")

    with pytest.raises(ValueError, match="edge 1 has a weight that is not positive"):
        network.diameter(instance, weights)
    with pytest.raises(TypeError, match="int64"):
        network.closeness(instance, weights.astype(np.float64))


def test_eccentricity_matches_the_cli_fixtures():
    found = network.eccentricity(read_edge_list("cycle-with-pendant.txt"))

    assert found.per_node.tolist() == [3, 4, 3, 3, 3, 3, 4]
    assert (found.radius, found.diameter) == (3, 4)
    assert found.centre.tolist() == [0, 2, 3, 4, 5]
    assert found.periphery.tolist() == [1, 6]
    assert not found.per_node.flags.writeable

    instance, weights = read_dimacs("multigraph-path.dimacs")
    assert network.eccentricity(instance, weights).per_node.tolist() == [9, 6, 7, 9]


def test_a_graph_without_nodes_has_no_radius():
    found = network.eccentricity(graph.Graph(0, [], []))

    assert (found.per_node.tolist(), found.radius, found.diameter) == ([], None, None)


def test_closeness_matches_the_cli_fixtures():
    found = network.closeness(read_edge_list("disconnected.txt"))
    assert found.per_node == (Fraction(1, 3),) * 4
    assert found.distance_total == 4

    instance, weights = read_dimacs("multigraph-path.dimacs")
    weighted = network.closeness(instance, weights)
    # Node 1 is 3, 4 and 6 from the others, along the lightest parallel edge.
    assert weighted.harmonic[1] == pytest.approx(1 / 3 + 1 / 4 + 1 / 6, abs=1e-15)
    assert weighted.distance_total == 62


def test_closeness_gives_rusts_exact_ratios():
    # The path 0-1-2 and a node 3 on its own, as in the Rust example.
    found = network.closeness(graph.Graph(4, [0, 1], [1, 2]))

    assert found.per_node == (Fraction(4, 9), Fraction(2, 3), Fraction(4, 9), Fraction(0))
    assert all(isinstance(value, Fraction) for value in found.per_node)
    assert found.harmonic.tolist() == [1.5, 2.0, 1.5, 0.0]


def test_betweenness_matches_the_cli_fixtures():
    found = network.betweenness(read_edge_list("cycle-with-pendant.txt"))
    assert found.per_node.tolist() == [2.5, 2, 2.5, 3.5, 7, 3.5, 0]
    assert found.maximum == 7

    instance, weights = read_dimacs("multigraph-path.dimacs")
    unweighted = network.betweenness(instance)
    assert unweighted.per_node.tolist() == [0, 2, 2, 0]
    assert unweighted.per_edge.tolist() == [3, 4, 4, 0, 3]
    # The heavy parallel edge 1-2 and the self-loop carry nothing.
    assert network.betweenness(instance, weights).per_edge.tolist() == [3, 0, 4, 0, 3]


def diamond_chain(diamonds: int) -> graph.Graph:
    """Returns a chain of diamonds, with 2**diamonds shortest paths from end to end."""
    sources, targets = [], []
    for diamond in range(diamonds):
        left, upper, lower, right = 3 * diamond, 3 * diamond + 1, 3 * diamond + 2, 3 * diamond + 3
        sources += [left, left, upper, lower]
        targets += [upper, lower, right, right]
    return graph.Graph(3 * diamonds + 1, sources, targets)


def test_a_path_count_overflow_raises_its_own_error():
    chain = diamond_chain(129)

    with pytest.raises(network.PathCountOverflowError, match="128 bits"):
        network.betweenness(chain)
    assert issubclass(network.PathCountOverflowError, OverflowError)
    assert not issubclass(network.PathCountOverflowError, network.NotConvergedError)
    assert network.betweenness(chain, counting="float").maximum > 0


def test_pagerank_matches_the_cli_fixture():
    instance, _ = read_dimacs("linked-pages.dimacs")

    found = network.pagerank(instance, alpha=0.5, dangling="uniform")

    assert found.converged
    exact = np.array([3, 4, 4, 3, 3]) / 17
    assert np.abs(found.scores - exact).sum() <= found.error_bound
    assert found.error_bound == found.residual / 0.5
    assert not found.scores.flags.writeable


def test_an_unconverged_pagerank_is_a_result_with_its_residual():
    instance, _ = read_dimacs("linked-pages.dimacs")

    found = network.pagerank(instance, max_iterations=2)

    assert isinstance(found, network.PageRank)
    assert not found.converged
    assert found.iterations == 2
    assert found.residual > 5 * 1e-12
    assert found.error_bound == pytest.approx(found.residual / 0.15)


def test_pagerank_personalises_and_refuses_what_rust_refuses():
    instance, _ = read_dimacs("linked-pages.dimacs")

    uniform = network.pagerank(instance)
    personalised = network.pagerank(instance, personalisation=[0, 0, 0, 1, 0])
    assert personalised.scores[3] > uniform.scores[3]

    with pytest.raises(ValueError, match="alpha must be strictly between 0 and 1"):
        network.pagerank(instance, alpha=1)
    with pytest.raises(ValueError, match="dangling"):
        network.pagerank(instance, dangling="nowhere")  # ty: ignore[invalid-argument-type]


def test_eigenvector_matches_the_cli_fixture():
    found = network.eigenvector(read_edge_list("star.txt"))

    assert found.converged
    leaf = 1 / math.sqrt(6)
    assert found.scores.tolist() == pytest.approx([1 / math.sqrt(2), leaf, leaf, leaf], abs=1e-9)
    assert found.eigenvalue == pytest.approx(math.sqrt(3), abs=1e-9)


def test_eigenvector_needs_a_connected_graph():
    with pytest.raises(ValueError, match="not connected"):
        network.eigenvector(read_edge_list("disconnected.txt"))
    with pytest.raises(TypeError):
        network.eigenvector(read_dimacs("linked-pages.dimacs")[0])  # ty: ignore[invalid-argument-type]


def test_katz_matches_the_cli_fixture():
    star = read_edge_list("star.txt")

    found = network.katz(star, alpha=0.5, beta=2)

    assert found.scores.tolist() == pytest.approx([20, 12, 12, 12], abs=1e-9)
    assert found.error_bound is None
    with pytest.raises(network.NotConvergedError, match="did not converge"):
        network.katz(star, alpha=0.6)
    with pytest.raises(ValueError, match="alpha must be finite and non-negative"):
        network.katz(star, alpha=-0.5)


def test_hits_matches_the_cli_fixture():
    instance, _ = read_dimacs("multigraph-path.dimacs")

    found = network.hits(instance)

    assert found.hubs.sum() == pytest.approx(1, abs=1e-12)
    assert found.hubs.tolist() == pytest.approx(found.authorities.tolist(), abs=1e-9)
    with pytest.raises(ValueError, match="not unique"):
        network.hits(read_edge_list("star.txt"))


@pytest.mark.parametrize("search", [network.louvain, network.leiden])
def test_communities_match_the_cli_fixture(search: Callable[[graph.Graph], network.Communities]):
    found = search(read_edge_list("two-triangles.txt"))

    assert found.labels.tolist() == [0, 0, 0, 1, 1, 1]
    # m = 7 and each triangle's degrees sum to 7, so 4m·ΣLc − Σdc² = 4·7·6 − 2·49.
    assert (found.scaled, found.scale) == (70, 4 * 49)
    assert found.quality == Fraction(70, 4 * 49)


def test_louvain_takes_a_resolution_and_a_seed():
    found = network.louvain(read_edge_list("two-triangles.txt"), resolution=Fraction(1, 2), seed=3)

    assert found.labels.tolist() == [0, 0, 0, 1, 1, 1]
    assert found.scaled == 2 * 4 * 7 * 6 - 2 * 49


def test_leiden_takes_cpm_a_resolution_and_a_seed():
    found = network.leiden(read_edge_list("two-triangles.txt"), objective="cpm", resolution=Fraction(1, 2), seed=3)

    assert found.labels.tolist() == [0, 0, 0, 1, 1, 1]
    # q·ΣLc − p·Σ nc(nc − 1)/2 with p/q = 1/2: each triangle holds 3 edges and 3 pairs.
    assert (found.scaled, found.scale, found.quality) == (6, 2, 3)


def test_communities_refuse_a_negative_resolution_and_a_digraph():
    with pytest.raises(ValueError, match="negative"):
        network.louvain(read_edge_list("two-triangles.txt"), resolution=Fraction(-1, 2))
    with pytest.raises(TypeError):
        network.leiden(read_dimacs("chorded-cycle.dimacs")[0])  # ty: ignore[invalid-argument-type]


def test_one_graph_and_one_digraph_serve_several_measures():
    cycle = read_edge_list("cycle-with-pendant.txt")
    pages, _ = read_dimacs("linked-pages.dimacs")

    assert network.diameter(cycle).length == 4
    assert network.betweenness(cycle).maximum == 7
    assert network.pagerank(cycle).converged
    assert network.eigenvector(cycle).converged
    assert network.louvain(cycle).labels.shape == (7,)
    assert network.closeness(pages).per_node[4] > 0
    assert network.pagerank(pages).converged
    assert network.katz(pages).scores.shape == (5,)
    assert network.hits(pages).iterations > 0
    assert (cycle.node_count, cycle.edge_count, pages.node_count, pages.edge_count) == (7, 7, 5, 8)


def test_the_documented_shared_graph_example():
    # A four-cycle 0-1-2-3 with the chord 0-2, built once.
    square = graph.Graph(4, [0, 1, 2, 3, 0], [1, 2, 3, 0, 2])

    assert network.diameter(square).length == 2
    assert network.closeness(square).per_node == (1, Fraction(3, 4), 1, Fraction(3, 4))
    ranked = network.pagerank(square)
    assert ranked.converged
    stopped = network.pagerank(square, max_iterations=3)
    assert (stopped.converged, stopped.iterations) == (False, 3)
    assert stopped.residual > ranked.residual


def test_the_documented_multigraph_semantics():
    # A path 0-1-2 whose edge 1-2 is doubled, with a self-loop on node 2.
    multigraph = graph.Graph(3, [0, 1, 1, 2], [1, 2, 2, 2])
    weights = [1, 4, 2, 3]

    # Distances take the lighter parallel edge and ignore the self-loop.
    assert network.eccentricity(multigraph, weights).per_node.tolist() == [3, 2, 3]
    # PageRank counts every link, so the doubled edge and the self-loop raise node 2
    # above node 0, its equal on the simple path.
    scores = network.pagerank(multigraph).scores
    simple = network.pagerank(graph.Graph(3, [0, 1], [1, 2])).scores
    assert simple[2] == pytest.approx(simple[0])
    assert scores[2] > scores[0] + 0.2
    # Modularity takes the simple graph without weights, W = 2, and sums every weight
    # with them, W = 10, so q·4W² differs.
    assert network.louvain(multigraph).scale == 4 * 2**2
    assert network.louvain(multigraph, weights).scale == 4 * 10**2
