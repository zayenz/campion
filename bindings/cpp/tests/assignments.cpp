#include <campion/graph/AssignmentError.hpp>
#include <campion/graph/AssignmentStatus.hpp>
#include <campion/graph/Float64AssignmentWorkspace.hpp>
#include <campion/graph/Float64BottleneckAssignment.hpp>
#include <campion/graph/Float64DenseAssignmentWorkspace.hpp>
#include <campion/graph/Float64KBestAssignments.hpp>
#include <campion/graph/Graph.hpp>
#include <campion/graph/Int64AssignmentWorkspace.hpp>
#include <campion/graph/Int64BottleneckAssignment.hpp>
#include <campion/graph/Int64DenseAssignmentWorkspace.hpp>
#include <campion/graph/Int64KBestAssignments.hpp>
#include <campion/graph/free_functions.hpp>

#include "check.hpp"
#include "dimacs.hpp"

#include <array>
#include <cstdint>
#include <cstdlib>
#include <exception>
#include <iostream>
#include <limits>
#include <memory>
#include <string>
#include <vector>

// Only this test's build has this function: see `panic_injection` in src/lib.rs.
extern "C" void campion_test_panic_on_next_call();

namespace {

namespace graph = campion::graph;
using graph::AssignmentError;
using graph::AssignmentStatus;

template <typename T> bool holds(campion::diplomat::span<const T> actual, const std::vector<T> &expected) {
    return std::vector<T>(actual.begin(), actual.end()) == expected;
}

std::vector<int64_t> as_int64s(const std::vector<int64_t> &costs) { return costs; }

/// A DIMACS `p asn` fixture of four nodes: its graph, its sides and its costs.
struct AssignmentFixture {
    std::unique_ptr<graph::Graph> graph;
    std::array<bool, 4> is_right;
    std::vector<int64_t> costs;
};

AssignmentFixture read_assignment(const std::string &path) {
    const auto edges = read_edges(path);
    std::array<bool, 4> is_right{true, true, true, true};
    expect(edges.node_count == is_right.size());
    for (const uint32_t node : read_left_nodes(path)) {
        is_right[node] = false;
    }
    return {
        .graph = value_of(graph::Graph::create(edges.node_count, edges.sources, edges.targets)),
        .is_right = is_right,
        .costs = edges.costs,
    };
}

/// The cost that forbids a pair: `INF` for `int64_t` and infinity for `double`.
template <typename Cost> constexpr Cost forbidden() {
    if constexpr (std::numeric_limits<Cost>::has_infinity) {
        return std::numeric_limits<Cost>::infinity();
    } else {
        return graph::INF;
    }
}

void bottleneck_assignment_solves_the_cli_fixtures(const auto &convert) {
    const auto fixture = read_assignment(CAMPION_GRAPH_FIXTURES "/bottleneck-asn.dimacs");
    const auto &is_right = fixture.is_right;

    const auto found = value_of(graph::bottleneck_assignment(*fixture.graph, is_right, convert(fixture.costs)));

    // The command-line test of this fixture expects the same edges and largest cost.
    expect(found->status() == AssignmentStatus::Optimal);
    expect(holds<uint32_t>(found->edges(), {2, 3}));
    expect(found->bottleneck() == 3);
    // Below 3 only edge 0 is left, and node 1 has no edge at all.
    expect(holds<uint32_t>(found->violator(), {1}));

    // The command-line test of this fixture reports it infeasible. Node 0 has only a
    // forbidden edge.
    const auto infeasible = read_assignment(CAMPION_CLI_FIXTURES "/infeasible-asn.dimacs");
    const auto &two_left = infeasible.is_right;
    const auto violated =
        value_of(graph::bottleneck_assignment(*infeasible.graph, two_left, convert(infeasible.costs)));
    expect(violated->status() == AssignmentStatus::Infeasible);
    expect(violated->edges().empty());
    expect(holds<uint32_t>(violated->violator(), {0}));
}

void k_best_assignments_solve_the_cli_fixtures(const auto &convert) {
    using Cost = decltype(convert(std::vector<int64_t>{}))::value_type;
    const auto fixture = read_assignment(CAMPION_GRAPH_FIXTURES "/k-best-asn.dimacs");
    const auto &is_right = fixture.is_right;
    const auto costs = convert(fixture.costs);

    // The command-line test of this fixture expects these three assignments, of which
    // the second differs from the first only in a parallel edge.
    const auto every = value_of(graph::k_best_assignments(*fixture.graph, is_right, costs, 5));
    expect(every->status() == AssignmentStatus::Optimal);
    expect(holds<Cost>(every->costs(), {3, 6, 6}));
    expect(holds<uint32_t>(every->edges(), {0, 2, 1, 2, 3, 4}));
    expect(holds<size_t>(every->offsets(), {0, 2, 4, 6}));
    expect(every->violator().empty());

    // With k of 2, the command-line test expects the first two, which cost 9 together.
    const auto two = value_of(graph::k_best_assignments(*fixture.graph, is_right, costs, 2));
    expect(holds<Cost>(two->costs(), {3, 6}));
    expect(holds<uint32_t>(two->edges(), {0, 2, 1, 2}));

    const auto infeasible = read_assignment(CAMPION_CLI_FIXTURES "/infeasible-asn.dimacs");
    const auto &two_left = infeasible.is_right;
    const auto violated =
        value_of(graph::k_best_assignments(*infeasible.graph, two_left, convert(infeasible.costs), 5));
    expect(violated->status() == AssignmentStatus::Infeasible);
    expect(violated->costs().empty());
    expect(holds<size_t>(violated->offsets(), {0}));
    expect(holds<uint32_t>(violated->violator(), {0}));
}

template <typename Workspace> void sparse_workspace_solves_the_cli_fixture_again(const auto &convert) {
    using Cost = decltype(convert(std::vector<int64_t>{}))::value_type;
    // Nodes 1 and 3 on the left. Edge 0 joins 1 and 0 at 5, and edges 1 and 2 join 3
    // and 2 at -2 and 0.
    const auto fixture = read_assignment(CAMPION_GRAPH_FIXTURES "/tiny-asn.dimacs");
    const auto &is_right = fixture.is_right;
    auto costs = convert(fixture.costs);
    auto workspace = Workspace::create();

    // The command-line test of this fixture expects the same edges and cost.
    expect(value_of(workspace->solve(*fixture.graph, is_right, costs)) == AssignmentStatus::Optimal);
    expect(holds<uint32_t>(workspace->edges(), {0, 1}));
    expect(workspace->cost() == 3);
    expect(workspace->potentials().size() == 4);
    expect(workspace->forced_costs().empty());

    expect(workspace->compute_forced_costs(*fixture.graph, is_right, costs).is_ok());
    expect(holds<Cost>(workspace->forced_costs(), {3, 3, 5}));
    expect(holds<bool>(workspace->completable(), {true, true, true}));

    // Edge 2 falls below edge 1, so its node is named.
    costs[2] = -4;
    const std::array<uint32_t, 1> fallen{3};
    expect(value_of(workspace->reoptimise(*fixture.graph, is_right, costs, fallen)) == AssignmentStatus::Optimal);
    expect(holds<uint32_t>(workspace->edges(), {0, 2}));
    expect(workspace->cost() == 1);
    expect(workspace->forced_costs().empty());
    expect(workspace->completable().empty());

    // Forbidding edge 0 leaves node 1 with no partner, so every edge loses its forced cost.
    costs[0] = forbidden<Cost>();
    expect(value_of(workspace->reoptimise(*fixture.graph, is_right, costs, {})) == AssignmentStatus::Infeasible);
    expect(holds<uint32_t>(workspace->violator(), {1}));
    expect(workspace->compute_forced_costs(*fixture.graph, is_right, costs).is_ok());
    expect(holds<bool>(workspace->completable(), {false, false, false}));

    // A refused re-solve keeps the result.
    const std::array<uint32_t, 1> unknown{4};
    expect(workspace->reoptimise(*fixture.graph, is_right, costs, unknown).err() == AssignmentError::UnknownNode);
    expect(holds<uint32_t>(workspace->violator(), {1}));
}

template <typename Workspace, typename Cost> void dense_workspace_is_reused_across_re_solves() {
    auto workspace = Workspace::create();
    expect(workspace->columns().empty());

    std::vector<Cost> costs{4, 1, 3, 2, 0, 5, 3, 2, 2};
    expect(value_of(workspace->solve(3, 3, costs)) == AssignmentStatus::Optimal);
    expect(holds<int64_t>(workspace->columns(), {1, 0, 2}));
    expect(workspace->cost() == 5);

    // Forbidding a chosen pair is a rise, which needs no declaration.
    costs[1] = forbidden<Cost>();
    expect(value_of(workspace->reoptimise(3, 3, costs, {})) == AssignmentStatus::Optimal);
    expect(workspace->cost() == 6);

    // Column 2 is node 5, and a cost that falls in it needs a declaration.
    costs[5] = -1;
    const std::array<uint32_t, 1> fallen{5};
    expect(value_of(workspace->reoptimise(3, 3, costs, fallen)) == AssignmentStatus::Optimal);
    expect(holds<int64_t>(workspace->columns(), {0, 2, 1}));
    expect(workspace->cost() == 5);
    expect(workspace->row_potentials().size() == 3);
    expect(workspace->column_potentials().size() == 3);

    // Refusals keep the result.
    const std::array<uint32_t, 1> unknown{6};
    expect(workspace->reoptimise(3, 3, costs, unknown).err() == AssignmentError::UnknownNode);
    const std::vector<Cost> too_few{1};
    expect(workspace->solve(3, 3, too_few).err() == AssignmentError::CostCount);
    expect(workspace->solve(std::numeric_limits<uint32_t>::max(), 1, too_few).err() == AssignmentError::TooManyNodes);
    expect(holds<int64_t>(workspace->columns(), {0, 2, 1}));

    // Row 0 can only take column 0, so pair (1, 0) has no completion although its own
    // cost is finite, while pair (1, 2) completes at a finite but large cost.
    constexpr Cost expensive = 100'000'000'000'000;
    const std::vector<Cost> narrow{1, forbidden<Cost>(), forbidden<Cost>(), 5, 2, expensive};
    expect(value_of(workspace->solve(2, 3, narrow)) == AssignmentStatus::Optimal);
    expect(holds<int64_t>(workspace->columns(), {0, 1}));
    expect(workspace->cost() == 3);
    expect(workspace->compute_forced_costs(2, 3, narrow).is_ok());
    expect(holds<bool>(workspace->completable(), {true, false, false, false, true, true}));
    const auto forced = workspace->forced_costs();
    expect(forced.size() == 6);
    expect(forced[0] == 3);
    expect(forced[4] == 3);
    expect(forced[5] == expensive + 1);

    // A solve empties the forced-pair costs.
    expect(value_of(workspace->solve(2, 3, narrow)) == AssignmentStatus::Optimal);
    expect(workspace->forced_costs().empty());
    expect(workspace->completable().empty());

    // A tall matrix leaves a row free.
    const std::vector<Cost> tall{1, 2, 3};
    expect(value_of(workspace->solve(3, 1, tall)) == AssignmentStatus::Optimal);
    expect(holds<int64_t>(workspace->columns(), {0, -1, -1}));

    // Row 1 has no finite pair.
    const std::vector<Cost> blocked{1, 2, forbidden<Cost>(), forbidden<Cost>()};
    expect(value_of(workspace->solve(2, 2, blocked)) == AssignmentStatus::Infeasible);
    expect(holds<uint32_t>(workspace->violator(), {1}));
}

void workspace_panics_are_returned_as_errors() {
    auto dense = graph::Int64DenseAssignmentWorkspace::create();
    const std::array<int64_t, 1> costs{4};
    campion_test_panic_on_next_call();
    expect(dense->solve(1, 1, costs).err() == AssignmentError::Panic);
    expect(value_of(dense->solve(1, 1, costs)) == AssignmentStatus::Optimal);
    expect(dense->cost() == 4);

    const std::array<uint32_t, 1> sources{0};
    const std::array<uint32_t, 1> targets{1};
    const auto edge = value_of(graph::Graph::create(2, sources, targets));
    const std::array<bool, 2> is_right{false, true};
    auto sparse = graph::Int64AssignmentWorkspace::create();
    campion_test_panic_on_next_call();
    expect(sparse->solve(*edge, is_right, costs).err() == AssignmentError::Panic);
    const std::array<bool, 2> one_side{false, false};
    expect(sparse->solve(*edge, one_side, costs).err() == AssignmentError::EdgeInsideSide);
    expect(value_of(sparse->solve(*edge, is_right, costs)) == AssignmentStatus::Optimal);
    expect(sparse->cost() == 4);

    campion_test_panic_on_next_call();
    expect(graph::bottleneck_assignment(*edge, is_right, costs).err() == AssignmentError::Panic);
    campion_test_panic_on_next_call();
    expect(graph::k_best_assignments(*edge, is_right, costs, 1).err() == AssignmentError::Panic);
}

} // namespace

int main() try {
    bottleneck_assignment_solves_the_cli_fixtures(as_int64s);
    bottleneck_assignment_solves_the_cli_fixtures(as_doubles);
    k_best_assignments_solve_the_cli_fixtures(as_int64s);
    k_best_assignments_solve_the_cli_fixtures(as_doubles);
    sparse_workspace_solves_the_cli_fixture_again<graph::Int64AssignmentWorkspace>(as_int64s);
    sparse_workspace_solves_the_cli_fixture_again<graph::Float64AssignmentWorkspace>(as_doubles);
    dense_workspace_is_reused_across_re_solves<graph::Int64DenseAssignmentWorkspace, int64_t>();
    dense_workspace_is_reused_across_re_solves<graph::Float64DenseAssignmentWorkspace, double>();
    workspace_panics_are_returned_as_errors();

    return failures == 0 ? EXIT_SUCCESS : EXIT_FAILURE;
} catch (const std::exception &error) {
    std::cerr << error.what() << '\n';
    return EXIT_FAILURE;
}
