#include <campion/graph/ArborescenceError.hpp>
#include <campion/graph/ArborescenceStatus.hpp>
#include <campion/graph/Condensation.hpp>
#include <campion/graph/Digraph.hpp>
#include <campion/graph/Float64ArborescenceOutcome.hpp>
#include <campion/graph/Int64ArborescenceOutcome.hpp>
#include <campion/graph/SccError.hpp>
#include <campion/graph/SccWorkspace.hpp>
#include <campion/graph/free_functions.hpp>

#include "check.hpp"
#include "dimacs.hpp"

#include <algorithm>
#include <array>
#include <cmath>
#include <cstdint>
#include <cstdlib>
#include <exception>
#include <iostream>
#include <limits>
#include <memory>
#include <numeric>
#include <string>
#include <vector>

// Only this test's build has this function: see `panic_injection` in src/lib.rs.
extern "C" void campion_test_panic_on_next_call();

namespace {

namespace graph = campion::graph;
using graph::ArborescenceError;
using graph::ArborescenceStatus;
using graph::SccError;

constexpr double infinity = std::numeric_limits<double>::infinity();
constexpr double not_a_number = std::numeric_limits<double>::quiet_NaN();

template <typename T> std::vector<T> as_vector(campion::diplomat::span<const T> values) {
    return std::vector<T>(values.begin(), values.end());
}

template <typename T> bool holds(campion::diplomat::span<const T> actual, const std::vector<T> &expected) {
    return as_vector(actual) == expected;
}

std::unique_ptr<graph::Digraph> build(const EdgeList &edges) {
    return value_of(graph::Digraph::create(edges.node_count, edges.sources, edges.targets));
}

std::unique_ptr<graph::Digraph> digraph(uint32_t node_count, const std::vector<uint32_t> &sources,
                                        const std::vector<uint32_t> &targets) {
    return value_of(graph::Digraph::create(node_count, sources, targets));
}

void scc_workspace_solves_the_cli_fixture() {
    const auto network = build(read_edges(CAMPION_GRAPH_FIXTURES "/tiny-sp.dimacs"));
    auto workspace = graph::SccWorkspace::create();

    expect(workspace->count() == 0);
    expect(workspace->labels().empty());
    value_of(workspace->solve(*network));

    // The command-line test of this fixture expects the same count and labels.
    expect(workspace->count() == 2);
    expect(holds<uint32_t>(workspace->labels(), {1, 1, 0}));
    expect(holds<uint32_t>(workspace->grouped_nodes(), {2, 0, 1}));
    // Arc 0 runs forward along edge 0 from node 0 to node 1, and arc 6 along
    // edge 3 back. The self-loop is no cycle.
    auto cycle = as_vector(workspace->cycle());
    std::ranges::sort(cycle);
    expect(cycle == std::vector<uint32_t>{0, 6});
    expect(workspace->topological_order().empty());
}

void scc_workspace_replaces_its_result() {
    auto workspace = graph::SccWorkspace::create();
    const auto cyclic = digraph(2, {0, 1}, {1, 0});
    // Nodes 1 and 2 form a cycle, entered from node 0 and leaving to node 3.
    const auto entered = digraph(4, {2, 1, 0, 2}, {1, 2, 1, 3});
    const auto chain = digraph(3, {2, 0, 1}, {0, 1, 1});
    const auto looped = digraph(2, {0, 1, 0}, {0, 1, 1});

    value_of(workspace->solve(*cyclic));
    expect(workspace->count() == 1);
    expect(workspace->cycle().size() == 2);

    value_of(workspace->solve(*entered));
    expect(workspace->count() == 3);
    expect(holds<uint32_t>(workspace->labels(), {0, 1, 1, 2}));
    expect(workspace->topological_order().empty());

    value_of(workspace->solve(*chain));
    expect(workspace->cycle().empty());
    expect(holds<uint32_t>(workspace->topological_order(), {2, 0, 1}));

    // Self-loops leave a topological order.
    value_of(workspace->solve(*looped));
    expect(workspace->cycle().empty());
    expect(holds<uint32_t>(workspace->topological_order(), {0, 1}));

    const auto empty = digraph(0, {}, {});
    value_of(workspace->solve(*empty));
    expect(workspace->count() == 0);
    expect(workspace->labels().empty());
    expect(workspace->topological_order().empty());
}

void condensation_contracts_each_component() {
    // Nodes 1 and 2 form a cycle with a self-loop on node 1, and two parallel
    // edges leave it for node 3.
    const auto network = digraph(4, {0, 1, 2, 1, 1, 2}, {1, 2, 1, 1, 3, 3});

    const auto found = value_of(graph::condensation(*network));

    expect(found->graph().node_count() == 3);
    expect(found->graph().edge_count() == 3);
    expect(holds<uint32_t>(found->input_edges(), {0, 4, 5}));
    expect(holds<uint32_t>(found->labels(), {0, 1, 1, 2}));

    // The contracted graph is a digraph like any other.
    auto workspace = graph::SccWorkspace::create();
    value_of(workspace->solve(found->graph()));
    expect(holds<uint32_t>(workspace->topological_order(), {0, 1, 2}));
}

void scc_panic_is_returned_as_an_error() {
    const auto network = digraph(2, {0, 1}, {1, 0});
    auto workspace = graph::SccWorkspace::create();

    campion_test_panic_on_next_call();
    expect(workspace->solve(*network).err() == SccError::Panic);
    campion_test_panic_on_next_call();
    expect(graph::condensation(*network).err() == SccError::Panic);

    value_of(workspace->solve(*network));
    expect(workspace->count() == 1);
    expect(value_of(graph::condensation(*network))->graph().node_count() == 1);
}

template <typename Cost>
void solves_the_cli_arborescence_fixture(const std::vector<Cost> &weights, uint32_t root, Cost expected_weight,
                                         const std::vector<uint32_t> &expected_edges) {
    const auto network = build(read_edges(CAMPION_GRAPH_FIXTURES "/tiny-arborescence.dimacs"));

    const auto found = value_of(graph::minimum_arborescence(*network, weights, root));

    expect(found->status() == ArborescenceStatus::Optimal);
    expect(holds<uint32_t>(found->edges(), expected_edges));
    expect(found->weight() == expected_weight);
    expect(found->dual_parents().size() == found->dual_values().size());
    expect(found->dual_parents().size() >= network->node_count());
    const auto values = as_vector(found->dual_values());
    expect(std::accumulate(values.begin(), values.end(), Cost{0}) == expected_weight);
    expect(found->unreachable().empty());
}

void minimum_arborescence_solves_the_cli_fixture() {
    const auto weights = read_edges(CAMPION_GRAPH_FIXTURES "/tiny-arborescence.dimacs").costs;

    // The command-line tests of this fixture expect the same edges and weights,
    // with `--root 1` and `--root 3`, as the command line counts nodes from 1.
    solves_the_cli_arborescence_fixture<int64_t>(weights, 0, 13, {0, 2, 3, 5});
    solves_the_cli_arborescence_fixture<double>(as_doubles(weights), 0, 13.0, {0, 2, 3, 5});
    solves_the_cli_arborescence_fixture<int64_t>(weights, 2, 9, {2, 3, 5, 8});
}

void minimum_arborescence_returns_every_unreachable_node() {
    const auto edges = read_edges(CAMPION_GRAPH_FIXTURES "/tiny-sp.dimacs");
    const auto network = build(edges);

    // The command-line test of this fixture reports it infeasible. Node 2 has
    // only a self-loop, and its infinite edge into node 0 enters the root.
    const auto found = value_of(graph::minimum_arborescence(*network, edges.costs, 0));
    expect(found->status() == ArborescenceStatus::Infeasible);
    expect(holds<uint32_t>(found->unreachable(), {2}));
    expect(found->edges().empty());
    expect(found->dual_values().empty());

    const auto rounded = value_of(graph::minimum_arborescence(*network, as_doubles(edges.costs), 0));
    expect(rounded->status() == ArborescenceStatus::Infeasible);
    expect(holds<uint32_t>(rounded->unreachable(), {2}));
}

void arborescence_duals_list_each_contracted_set() {
    // Nodes 1 and 2 form a cheap cycle, which the root must break into.
    const auto network = digraph(3, {0, 0, 1, 2}, {1, 2, 2, 1});
    const std::array<int64_t, 4> weights{5, 7, 1, 1};

    const auto found = value_of(graph::minimum_arborescence(*network, weights, 0));

    expect(holds<uint32_t>(found->edges(), {0, 2}));
    expect(found->weight() == 6);
    expect(holds<int64_t>(found->dual_parents(), {-1, 3, 3, -1}));
    expect(holds<int64_t>(found->dual_values(), {0, 1, 1, 4}));
}

void arborescence_of_one_node_is_empty() {
    const auto network = digraph(1, {0}, {0});
    const std::array<int64_t, 1> weights{std::numeric_limits<int64_t>::min()};

    const auto found = value_of(graph::minimum_arborescence(*network, weights, 0));

    expect(found->status() == ArborescenceStatus::Optimal);
    expect(found->edges().empty());
    expect(found->weight() == 0);
}

void minimum_arborescence_judges_the_range_on_usable_arcs() {
    const auto two = digraph(2, {0}, {1});
    const auto three = digraph(3, {0, 1}, {1, 2});
    // The largest magnitudes accepted, 2^58 - 1 on two nodes and 2^57 - 1 on three.
    constexpr int64_t largest_on_two = graph::INF / 32;
    constexpr int64_t largest_on_three = graph::INF / 64;
    const auto solve = [](const graph::Digraph &network, std::vector<int64_t> weights) {
        return graph::minimum_arborescence(network, weights, 0);
    };

    expect(value_of(solve(*two, {largest_on_two}))->weight() == largest_on_two);
    expect(value_of(solve(*two, {-largest_on_two}))->weight() == -largest_on_two);
    expect(solve(*two, {largest_on_two + 1}).err() == ArborescenceError::Overflow);
    expect(value_of(solve(*three, {largest_on_three, 0}))->weight() == largest_on_three);
    expect(solve(*three, {largest_on_three + 1, 0}).err() == ArborescenceError::Overflow);
    expect(solve(*three, {-largest_on_three - 1, 0}).err() == ArborescenceError::Overflow);
    expect(solve(*two, {-graph::INF}).err() == ArborescenceError::Overflow);
    expect(solve(*two, {std::numeric_limits<int64_t>::min()}).err() == ArborescenceError::Overflow);

    // On two nodes k is 32, so 2^1018 is the largest power of two accepted.
    const std::array<double, 1> largest_double{std::ldexp(1.0, 1018)};
    const std::array<double, 1> past_largest_double{std::ldexp(1.0, 1019)};
    expect(value_of(graph::minimum_arborescence(*two, largest_double, 0))->weight() == largest_double[0]);
    expect(graph::minimum_arborescence(*two, past_largest_double, 0).err() == ArborescenceError::Overflow);

    // Edge 1 is a self-loop and edge 2 enters the root, so neither is usable, and
    // an infinite weight makes edge 3 absent.
    const auto exempt = digraph(2, {0, 1, 1, 0}, {1, 1, 0, 1});
    for (const int64_t extreme : {-graph::INF, std::numeric_limits<int64_t>::min(), graph::INF / 8}) {
        for (const std::size_t position : {1, 2}) {
            std::vector<int64_t> weights{3, 0, 0, graph::INF};
            weights[position] = extreme;
            expect(value_of(solve(*exempt, weights))->weight() == 3);
        }
    }
}

void arborescence_refusals_are_typed() {
    const auto two = digraph(2, {0}, {1});
    const std::array<int64_t, 0> none{};
    const std::array<int64_t, 2> too_many{1, 1};
    const std::array<int64_t, 1> valid{1};
    const std::array<double, 1> nan_weight{not_a_number};
    const std::array<double, 1> negative_infinity{-infinity};

    expect(graph::minimum_arborescence(*two, none, 0).err() == ArborescenceError::WeightCount);
    expect(graph::minimum_arborescence(*two, too_many, 0).err() == ArborescenceError::WeightCount);
    expect(graph::minimum_arborescence(*two, nan_weight, 0).err() == ArborescenceError::InvalidWeight);
    expect(graph::minimum_arborescence(*two, negative_infinity, 0).err() == ArborescenceError::InvalidWeight);
    expect(graph::minimum_arborescence(*two, valid, 2).err() == ArborescenceError::UnknownRoot);
    expect(graph::minimum_arborescence(*digraph(0, {}, {}), none, 0).err() == ArborescenceError::UnknownRoot);

    // An invalid weight is refused on an unusable arc too. Edge 0 is a self-loop.
    const auto looped = digraph(2, {0, 0}, {0, 1});
    const std::array<double, 2> nan_on_loop{not_a_number, 1.0};
    const std::array<double, 2> negative_infinity_on_loop{-infinity, 1.0};
    expect(graph::minimum_arborescence(*looped, nan_on_loop, 0).err() == ArborescenceError::InvalidWeight);
    expect(graph::minimum_arborescence(*looped, negative_infinity_on_loop, 0).err() ==
           ArborescenceError::InvalidWeight);
}

void arborescence_panic_is_returned_as_an_error() {
    const auto two = digraph(2, {0}, {1});
    const std::array<int64_t, 1> weights{4};

    campion_test_panic_on_next_call();
    expect(graph::minimum_arborescence(*two, weights, 0).err() == ArborescenceError::Panic);

    expect(value_of(graph::minimum_arborescence(*two, weights, 0))->weight() == 4);
}

} // namespace

int main() try {
    scc_workspace_solves_the_cli_fixture();
    scc_workspace_replaces_its_result();
    condensation_contracts_each_component();
    scc_panic_is_returned_as_an_error();
    minimum_arborescence_solves_the_cli_fixture();
    minimum_arborescence_returns_every_unreachable_node();
    arborescence_duals_list_each_contracted_set();
    arborescence_of_one_node_is_empty();
    minimum_arborescence_judges_the_range_on_usable_arcs();
    arborescence_refusals_are_typed();
    arborescence_panic_is_returned_as_an_error();

    return failures == 0 ? EXIT_SUCCESS : EXIT_FAILURE;
} catch (const std::exception &error) {
    std::cerr << error.what() << '\n';
    return EXIT_FAILURE;
}
