import math
import threading
from collections.abc import Callable
from decimal import Decimal
from importlib.metadata import version
from pathlib import Path
from typing import Any

import campion
import numpy as np
import pytest
from campion import pbqp

FIXTURES = Path(__file__).parents[3] / "crates/campion-pbqp/tests/fixtures"
TINY_FIXTURE = FIXTURES / "tiny.pbqp"
OPENGM_FIXTURE = FIXTURES / "tiny.h5"

FORBIDDEN_COSTS = [(pbqp.INF, np.int64), (math.inf, np.float64)]

EXACT_CONFIGS: list[pbqp.Config] = [
    "dfs_bab",
    "dfs_bab_wdeg_edac",
    "dfs_bab_wdeg_edac_alt",
    "dfs_bab_wdeg_edac_ls",
    "dfs_bab_wdeg_edac_lap",
]


def read_graph(path: Path, cost_of: Callable[[str], Any], dtype: Any) -> pbqp.Graph:
    """Builds a graph from the `node` and inline `edge` lines of a `.pbqp` file."""
    builder = pbqp.GraphBuilder()
    domain_sizes = []
    for line in path.read_text().splitlines():
        match line.split():
            case ["node", _, *tokens]:
                builder.add_node(np.array([cost_of(token) for token in tokens], dtype=dtype))
                domain_sizes.append(len(tokens))
            case ["edge", first, second, "inline", *tokens]:
                matrix = np.array([cost_of(token) for token in tokens], dtype=dtype)
                shape = (domain_sizes[int(first)], domain_sizes[int(second)])
                builder.add_edge(int(first), int(second), matrix.reshape(shape))
    return builder.build()


def scaled_cost(token: str) -> int:
    """Returns a decimal cost of the fixture in millionths, which int64 costs hold exactly."""
    return int(Decimal(token) * 10**6)


def all_different_graph() -> pbqp.Graph:
    """Returns four nodes with two options each that pay 5 for each pair that agrees, whose optimum is 10."""
    builder = pbqp.GraphBuilder()
    for _ in range(4):
        builder.add_node(np.zeros(2, dtype=np.int64))
    for first in range(4):
        for second in range(first + 1, 4):
            builder.add_edge(first, second, np.array([[5, 0], [0, 5]], dtype=np.int64))
    return builder.build()


def spilling_clique(forbidden: Any, dtype: Any) -> pbqp.Graph:
    """Returns five values that interfere pairwise, with two registers and spill costs 3 to 7, whose optimum is 12."""
    builder = pbqp.GraphBuilder()
    for spill in range(3, 8):
        builder.add_node(np.array([spill, 0, 0], dtype=dtype))
    interference = np.zeros((3, 3), dtype=dtype)
    interference[1, 1] = interference[2, 2] = forbidden
    for first in range(5):
        for second in range(first + 1, 5):
            builder.add_edge(first, second, interference)
    return builder.build()


def float_builder() -> pbqp.GraphBuilder:
    """Returns a builder with nodes 0 and 1, each with two options, and `float64` costs."""
    builder = pbqp.GraphBuilder()
    builder.add_node(np.zeros(2))
    builder.add_node(np.zeros(2))
    return builder


def test_native_version_matches_distribution():
    assert campion.version() == campion.__version__ == version("campion")


@pytest.mark.parametrize(
    ("cost_of", "dtype", "graph_type", "expected_cost"),
    [
        # The CLI's run record holds this cost at six digits.
        (lambda token: int(Decimal(token) * 10**6), np.int64, pbqp.Int64Graph, 1_750_000),
        # Every cost in the fixture is a multiple of 0.25, so the sum is exact.
        (float, np.float64, pbqp.Float64Graph, 1.75),
    ],
)
def test_solves_the_cli_fixture(cost_of: Any, dtype: Any, graph_type: Any, expected_cost: Any):
    graph = read_graph(TINY_FIXTURE, cost_of, dtype)
    assert isinstance(graph, graph_type)

    result = pbqp.solve(graph, config="brute_force")

    assert result.status == pbqp.Status.Optimal
    assert result.cost == expected_cost
    assert result.assignment == [1, 1]
    assert result.bound == result.cost
    assert result.direction == pbqp.Direction.Minimise
    assert result.statistics.nodes == 4
    assert result.statistics.elapsed >= 0


@pytest.mark.parametrize("config", ["rn_llvm", "rn_early_llvm", "rn_early_ratio"])
@pytest.mark.parametrize(
    ("cost_of", "dtype", "expected_cost"),
    [(lambda token: int(Decimal(token) * 10**6), np.int64, 1_750_000), (float, np.float64, 1.75)],
)
def test_heuristic_configs_solve_the_cli_fixture(config: Any, cost_of: Any, dtype: Any, expected_cost: Any):
    graph = read_graph(TINY_FIXTURE, cost_of, dtype)

    result = pbqp.solve(graph, config=config)

    # The fixture is a tree, which the reductions solve without a heuristic decision.
    assert result.status == pbqp.Status.Optimal
    assert result.cost == expected_cost
    assert result.assignment == [1, 1]
    assert result.bound == result.cost
    assert result.statistics.nodes == 0


@pytest.mark.parametrize("config", EXACT_CONFIGS)
@pytest.mark.parametrize(
    ("cost_of", "dtype", "expected_cost"),
    [(lambda token: int(Decimal(token) * 10**6), np.int64, 1_750_000), (float, np.float64, 1.75)],
)
def test_exact_solve_reports_progress_and_the_bound(config: pbqp.Config, cost_of: Any, dtype: Any, expected_cost: Any):
    graph = read_graph(TINY_FIXTURE, cost_of, dtype)
    solutions = []
    bounds = []

    result = pbqp.solve(
        graph,
        config=config,
        time_limit=60.0,
        on_solution=lambda cost, assignment: solutions.append((cost, assignment)),
        on_bound=bounds.append,
    )

    assert result.status == pbqp.Status.Optimal
    assert result.cost == expected_cost
    assert result.bound == result.cost
    assert solutions[-1] == (result.cost, result.assignment)
    assert bounds
    assert all(bound <= result.cost for bound in bounds)


@pytest.mark.parametrize("config", EXACT_CONFIGS)
def test_exact_solve_takes_assumptions_and_a_warm_start(config: pbqp.Config):
    graph = read_graph(TINY_FIXTURE, float, np.float64)
    solutions = []

    assumed = pbqp.solve(graph, config=config, assumptions=[pbqp.Assign(0, 0), pbqp.Remove(1, 0)])
    warm = pbqp.solve(graph, config=config, warm_start=[1, 1], on_solution=lambda *solution: solutions.append(solution))

    assert assumed.assignment == [0, 1]
    assert warm.assignment == [1, 1]
    # A warm start is never reported as an improving solution.
    assert solutions == []


@pytest.mark.parametrize(
    ("forbidden", "dtype", "expected"),
    [(pbqp.INF, np.int64, "dfs_bab_wdeg_edac_lap"), (math.inf, np.float64, "dfs_bab_wdeg_edac")],
)
def test_the_default_config_depends_on_the_cost_type(forbidden: Any, dtype: Any, expected: Any):
    graph = spilling_clique(forbidden, dtype)

    default = pbqp.solve(graph)
    nodes = {
        config: pbqp.solve(graph, config=config).statistics.nodes
        for config in ("dfs_bab_wdeg_edac", "dfs_bab_wdeg_edac_lap")
    }

    assert default.status == pbqp.Status.Optimal
    assert default.cost == 12
    # The clique bound saves search nodes here, so the node count tells which config ran.
    assert nodes["dfs_bab_wdeg_edac_lap"] < nodes["dfs_bab_wdeg_edac"]
    assert default.statistics.nodes == nodes[expected]


def test_the_default_config_writes_a_proof_for_int64_costs(tmp_path: Path):
    files = pbqp.ProofFiles(tmp_path / "model.opb", tmp_path / "solve.pbp")

    result = pbqp.solve(spilling_clique(pbqp.INF, np.int64), proof=files)

    assert result.status == pbqp.Status.Optimal
    assert Path(files.proof).read_text().startswith("pseudo-Boolean proof version")


@pytest.mark.parametrize(("cost_of", "dtype"), [(scaled_cost, np.int64), (float, np.float64)])
def test_the_default_config_is_exact_and_takes_incremental_arguments(cost_of: Any, dtype: Any):
    graph = read_graph(TINY_FIXTURE, cost_of, dtype)
    bounds = []

    result = pbqp.solve(graph, assumptions=[pbqp.Remove(1, 0)], warm_start=[1, 1], on_bound=bounds.append)

    assert result.status == pbqp.Status.Optimal
    assert result.assignment == [1, 1]
    assert result.bound == result.cost
    assert bounds


def test_the_seeded_config_takes_a_local_search_budget():
    graph = read_graph(TINY_FIXTURE, float, np.float64)

    result = pbqp.solve(graph, config="dfs_bab_wdeg_edac_ls", local_search_moves=1, assumptions=[pbqp.Remove(1, 0)])

    assert result.status == pbqp.Status.Optimal
    assert result.assignment == [1, 1]
    with pytest.raises(ValueError):
        pbqp.solve(graph, config="dfs_bab_wdeg_edac_ls", local_search_moves=0)


def test_parallel_hbfs_takes_threads_assumptions_and_a_warm_start():
    graph = read_graph(TINY_FIXTURE, float, np.float64)
    solutions = []

    assumed = pbqp.solve(graph, config="phbfs_wdeg_edac", threads=2, assumptions=[pbqp.Assign(0, 0), pbqp.Remove(1, 0)])
    warm = pbqp.solve(
        graph,
        config="phbfs_wdeg_edac",
        threads=2,
        warm_start=[1, 1],
        on_solution=lambda *solution: solutions.append(solution),
    )

    assert assumed.status == pbqp.Status.Optimal
    assert assumed.assignment == [0, 1]
    assert warm.assignment == [1, 1]
    assert solutions == []


def test_parallel_hbfs_runs_the_callbacks_on_the_calling_thread():
    callers = []
    solutions = []

    def on_solution(cost: Any, assignment: list[int]) -> None:
        callers.append(threading.get_ident())
        solutions.append((cost, assignment))

    def on_bound(_bound: Any) -> None:
        callers.append(threading.get_ident())

    # The warm start costs 30, so the workers find the improving solutions.
    result = pbqp.solve(
        all_different_graph(),
        config="phbfs_wdeg_edac",
        threads=2,
        warm_start=[0, 0, 0, 0],
        on_solution=on_solution,
        on_bound=on_bound,
    )

    assert result.status == pbqp.Status.Optimal
    assert result.cost == 10
    assert solutions[-1] == (result.cost, result.assignment)
    assert set(callers) == {threading.get_ident()}


def test_another_thread_can_cancel_an_exact_solve():
    graph = all_different_graph()
    assert pbqp.solve(graph).status == pbqp.Status.Optimal
    cancellation = campion.Cancellation()
    solutions = []

    # The thread cancels at the RN seed's solution, before the search's first
    # node. Joining it releases the GIL, so it runs without a timed wait.
    def on_solution(cost: Any, assignment: list[int]) -> None:
        solutions.append((cost, assignment))
        if len(solutions) == 1:
            canceller = threading.Thread(target=cancellation.cancel)
            canceller.start()
            canceller.join()

    result = pbqp.solve(graph, on_solution=on_solution, cancellation=cancellation)

    assert cancellation.is_cancelled()
    assert result.status == pbqp.Status.Feasible
    assert solutions == [(result.cost, result.assignment)]


@pytest.mark.parametrize("threads", [None, 0])
def test_parallel_hbfs_needs_a_positive_thread_count(threads: int | None):
    with pytest.raises(ValueError):
        pbqp.solve(float_builder().build(), config="phbfs_wdeg_edac", threads=threads)


@pytest.mark.parametrize("config", ["dfs_bab_wdeg_edac", "fusion", "rn_llvm"])
def test_only_parallel_hbfs_takes_a_thread_count(config: pbqp.Config):
    with pytest.raises(ValueError):
        pbqp.solve(float_builder().build(), config=config, threads=2)


@pytest.mark.parametrize("config", ["dfs_bab_wdeg_edac", "fusion", "rn_llvm"])
def test_only_the_seeded_config_takes_a_local_search_budget(config: pbqp.Config):
    with pytest.raises(ValueError):
        pbqp.solve(float_builder().build(), config=config, local_search_moves=100)


def test_fusion_finds_a_solution_and_repeats_for_a_seed_and_node_limit():
    graph = all_different_graph()

    first = pbqp.solve(graph, config="fusion", seed=7, node_limit=10_000)
    second = pbqp.solve(graph, config="fusion", seed=7, node_limit=10_000, time_limit=60.0)

    # Fusion proves nothing, so it reports no bound.
    assert first.status == pbqp.Status.Feasible
    assert first.cost == 10
    assert first.bound is None
    assert (second.assignment, second.statistics.nodes) == (first.assignment, first.statistics.nodes)


def test_fusion_solves_float64_graphs_with_the_default_seed():
    result = pbqp.solve(read_graph(TINY_FIXTURE, float, np.float64), config="fusion")

    assert result.status == pbqp.Status.Feasible
    assert result.cost == 1.75
    assert result.assignment == [1, 1]


@pytest.mark.parametrize("options", [{"seed": 1}, {"node_limit": 100}])
@pytest.mark.parametrize("config", ["brute_force", "rn_llvm", "dfs_bab_wdeg_edac_ls"])
def test_only_fusion_takes_a_seed_and_a_node_limit(config: pbqp.Config, options: Any):
    with pytest.raises(ValueError):
        pbqp.solve(float_builder().build(), config=config, **options)


@pytest.mark.parametrize("raising", ["solution", "bound"])
def test_exception_in_a_callback_stops_the_solve_and_propagates(raising: str):
    class CallbackError(Exception):
        pass

    calls = []

    def record(kind: str) -> None:
        calls.append(kind)
        if kind == raising:
            raise CallbackError(kind)

    with pytest.raises(CallbackError, match=raising):
        pbqp.solve(
            read_graph(TINY_FIXTURE, float, np.float64),
            config="dfs_bab",
            on_solution=lambda _cost, _assignment: record("solution"),
            on_bound=lambda _bound: record("bound"),
        )

    # Nothing is called after the exception.
    assert calls.count(raising) == 1
    assert calls[-1] == raising


@pytest.mark.parametrize(
    ("assumptions", "warm_start"),
    [([pbqp.Assign(2, 0)], None), ([pbqp.Remove(0, 2)], None), ([], [0]), ([pbqp.Assign(0, 1)], [0, 0])],
)
def test_exact_solve_refuses_invalid_inputs(assumptions: list[pbqp.Assumption], warm_start: list[int] | None):
    with pytest.raises(ValueError):
        pbqp.solve(float_builder().build(), config="dfs_bab", assumptions=assumptions, warm_start=warm_start)


@pytest.mark.parametrize("config", ["brute_force", "rn_llvm", "fusion"])
def test_only_the_exact_solver_takes_incremental_arguments(config: Any):
    with pytest.raises(ValueError):
        pbqp.solve(float_builder().build(), config=config, warm_start=[0, 0])
    with pytest.raises(ValueError):
        pbqp.solve(float_builder().build(), config=config, cancellation=campion.Cancellation())


@pytest.mark.parametrize("config", EXACT_CONFIGS)
def test_exact_solve_writes_a_proof_for_int64_costs(config: pbqp.Config, tmp_path: Path):
    graph = read_graph(TINY_FIXTURE, scaled_cost, np.int64)
    files = pbqp.ProofFiles(tmp_path / "model.opb", tmp_path / "solve.pbp")

    result = pbqp.solve(graph, config=config, assumptions=[pbqp.Remove(1, 0)], proof=files)

    assert result.status == pbqp.Status.Optimal
    assert result.cost == 1_750_000
    assert Path(files.opb).read_text().startswith("* #variable=")
    assert Path(files.proof).read_text().startswith("pseudo-Boolean proof version")


@pytest.mark.parametrize(
    ("graph", "config", "options"),
    [
        (float_builder().build(), "dfs_bab", {}),
        (read_graph(TINY_FIXTURE, scaled_cost, np.int64), "dfs_bab", {"on_bound": print}),
        (read_graph(TINY_FIXTURE, scaled_cost, np.int64), "dfs_bab", {"assumptions": [pbqp.Assign(2, 0)]}),
        (read_graph(TINY_FIXTURE, scaled_cost, np.int64), "brute_force", {}),
        (read_graph(TINY_FIXTURE, scaled_cost, np.int64), "phbfs_wdeg_edac", {"threads": 2}),
    ],
)
def test_a_refused_proof_leaves_the_files_untouched(graph: Any, config: Any, options: Any, tmp_path: Path):
    existing = tmp_path / "model.opb"
    existing.write_text("kept")
    missing = tmp_path / "solve.pbp"

    with pytest.raises(ValueError):
        pbqp.solve(graph, config=config, proof=pbqp.ProofFiles(existing, missing), **options)

    assert existing.read_text() == "kept"
    assert not missing.exists()


def test_a_proof_needs_two_different_files(tmp_path: Path):
    graph = read_graph(TINY_FIXTURE, scaled_cost, np.int64)
    shared = tmp_path / "both"

    with pytest.raises(ValueError):
        pbqp.solve(graph, proof=pbqp.ProofFiles(shared, shared))

    assert not shared.exists()


def test_inf_is_the_int64_sentinel():
    assert pbqp.INF == campion.pbqp.INF == np.iinfo(np.int64).max


@pytest.mark.parametrize(("forbidden", "dtype"), FORBIDDEN_COSTS)
def test_forbidden_cost_excludes_an_option_pair(forbidden: Any, dtype: Any):
    builder = pbqp.GraphBuilder()
    first = builder.add_node(np.array([0, 10], dtype=dtype))
    second = builder.add_node(np.array([5, 0], dtype=dtype))
    # Rows belong to `first`: the transpose of this matrix would allow [0, 1] at cost 0.
    builder.add_edge(first, second, np.array([[0, forbidden], [0, 0]], dtype=dtype))

    result = pbqp.solve(builder.build())

    assert result.status == pbqp.Status.Optimal
    assert result.assignment == [0, 0]
    assert result.cost == 5


@pytest.mark.parametrize(("forbidden", "dtype"), FORBIDDEN_COSTS)
def test_graph_with_only_forbidden_options_is_infeasible(forbidden: Any, dtype: Any):
    builder = pbqp.GraphBuilder()
    builder.add_node(np.array([forbidden, forbidden], dtype=dtype))

    result = pbqp.solve(builder.build())

    assert result.status == pbqp.Status.Infeasible
    assert result.assignment is None
    assert result.cost is None
    assert result.bound is None


@pytest.mark.parametrize(
    ("refused_call", "error"),
    [
        (lambda builder: builder.add_node(np.array([], dtype=np.float64)), pbqp.EmptyDomainError),
        (lambda builder: builder.add_node(np.array([math.nan])), pbqp.InvalidCostError),
        (lambda builder: builder.add_node(np.array([-math.inf])), pbqp.InvalidCostError),
        (lambda builder: builder.add_edge(0, 0, np.zeros((2, 2))), pbqp.SelfEdgeError),
        (lambda builder: builder.add_edge(0, 2, np.zeros((2, 2))), pbqp.UnknownNodeError),
        (lambda builder: builder.label_node(2, "unknown"), pbqp.UnknownNodeError),
        (lambda builder: builder.add_edge(0, 1, np.zeros((3, 2))), pbqp.MatrixShapeError),
        (lambda builder: builder.label_options(0, ["only"]), pbqp.OptionLabelCountError),
    ],
)
def test_builder_refusals_are_typed(refused_call: Callable[[pbqp.GraphBuilder], Any], error: Any):
    with pytest.raises(error) as refusal:
        refused_call(float_builder())

    assert isinstance(refusal.value, pbqp.BuildError)
    assert isinstance(refusal.value, ValueError)


def test_build_refuses_costs_that_could_reach_infinity():
    builder = pbqp.GraphBuilder()
    builder.add_node(np.array([2**62]))
    builder.add_node(np.array([2**62]))

    with pytest.raises(pbqp.CostRangeError):
        builder.build()


def test_build_empties_the_builder():
    builder = float_builder()
    builder.build()

    with pytest.raises(pbqp.UnknownNodeError):
        builder.label_node(0, "gone")
    assert builder.add_node(np.array([1])) == 0
    assert isinstance(builder.build(), pbqp.Int64Graph)


@pytest.mark.parametrize(
    "costs",
    [
        np.array([1], dtype=np.int32),
        np.array([1], dtype=np.float32),
        np.array([True]),
        np.array([1], dtype=np.uint64),
        np.array([1], dtype=object),
        [1, 2],
    ],
)
def test_other_costs_are_not_cast(costs: Any):
    with pytest.raises(TypeError):
        pbqp.GraphBuilder().add_node(costs)


def test_dtypes_cannot_be_mixed():
    with pytest.raises(TypeError):
        float_builder().add_node(np.array([1]))


def test_wrong_rank_is_refused():
    with pytest.raises(ValueError):
        pbqp.GraphBuilder().add_node(np.zeros((2, 2)))
    with pytest.raises(ValueError):
        float_builder().add_edge(0, 1, np.zeros(2))


def test_solver_refuses_too_many_assignments():
    builder = pbqp.GraphBuilder()
    for _ in range(31):
        builder.add_node(np.zeros(2, dtype=np.int64))

    with pytest.raises(pbqp.TooManyAssignmentsError):
        pbqp.solve(builder.build(), config="brute_force")


def test_reaching_the_time_limit_is_a_result():
    result = pbqp.solve(float_builder().build(), config="brute_force", time_limit=0.0)

    assert result.status == pbqp.Status.Unknown
    assert result.assignment is None


@pytest.mark.parametrize("config", ["brute_force", "rn_llvm", "fusion", *EXACT_CONFIGS])
def test_negative_time_limit_is_refused(config: Any):
    with pytest.raises(ValueError):
        pbqp.solve(float_builder().build(), config=config, time_limit=-1.0)


def test_unknown_config_is_refused():
    config: Any = "branch_and_bound"

    with pytest.raises(ValueError):
        pbqp.solve(float_builder().build(), config=config)


def test_labels_reach_the_graph():
    builder = float_builder()
    builder.label_node(0, "first")
    builder.label_options(1, ["left", "right"])

    graph = builder.build()

    assert graph.node_labels == ["first", None]
    assert graph.option_labels == [None, ["left", "right"]]


def test_empty_graph_has_an_empty_optimal_assignment():
    graph = pbqp.GraphBuilder().build()
    assert isinstance(graph, pbqp.Int64Graph)

    result = pbqp.solve(graph)

    assert result.status == pbqp.Status.Optimal
    assert result.cost == 0
    assert result.assignment == []


def test_reads_an_opengm_file():
    # The lowest of the 24 costs that crates/campion-pbqp/src/formats/opengm/tests.rs checks.
    kept = pbqp.solve(pbqp.read_opengm(OPENGM_FIXTURE))
    assert (kept.status, kept.cost, kept.assignment) == (pbqp.Status.Optimal, 2.125, [1, 0, 0])

    scaled = pbqp.solve(pbqp.read_opengm(OPENGM_FIXTURE, np.int64))
    assert (scaled.status, scaled.cost, scaled.assignment) == (pbqp.Status.Optimal, 2_125_000, [1, 0, 0])


def test_refused_opengm_files_raise(tmp_path: Path):
    with pytest.raises(ValueError, match="not HDF5"):
        pbqp.read_opengm(TINY_FIXTURE)
    with pytest.raises(FileNotFoundError):
        pbqp.read_opengm(tmp_path / "missing.h5")
    unsupported: Any = np.float32
    with pytest.raises(TypeError, match="dtype"):
        pbqp.read_opengm(OPENGM_FIXTURE, unsupported)
