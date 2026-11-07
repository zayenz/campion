#include <campion/graph/Float64Forest.hpp>
#include <campion/graph/ForestError.hpp>
#include <campion/graph/Graph.hpp>
#include <campion/graph/GraphError.hpp>
#include <campion/graph/Int64Forest.hpp>
#include <campion/graph/free_functions.hpp>

#include "check.hpp"

#include <array>
#include <cstdint>
#include <cstdlib>
#include <exception>
#include <fstream>
#include <iostream>
#include <limits>
#include <memory>
#include <sstream>
#include <string>
#include <vector>

// Only this test's build has this function: see `panic_injection` in src/lib.rs.
extern "C" void campion_test_panic_on_next_call();

namespace {

namespace graph = campion::graph;
using graph::ForestError;
using graph::GraphError;

constexpr double infinity = std::numeric_limits<double>::infinity();

static_assert(graph::INF == std::numeric_limits<int64_t>::max());

/// A graph's edges and their weights, as they appear in a DIMACS `p edge` file.
struct EdgeList {
    uint32_t node_count = 0;
    std::vector<uint32_t> sources;
    std::vector<uint32_t> targets;
    std::vector<int64_t> weights;
};

/// Reads a DIMACS `p edge` file, with 0-based ends and a weight of 1 where an
/// edge has none.
EdgeList read_edges(const std::string &path) {
    EdgeList edges;
    std::ifstream file(path);
    expect(file.is_open());
    for (std::string line; std::getline(file, line);) {
        std::istringstream tokens(line);
        std::string keyword;
        tokens >> keyword;
        if (keyword == "p") {
            std::string format;
            tokens >> format >> edges.node_count;
        } else if (keyword == "e") {
            uint32_t source = 0;
            uint32_t target = 0;
            int64_t weight = 1;
            tokens >> source >> target >> weight;
            edges.sources.push_back(source - 1);
            edges.targets.push_back(target - 1);
            edges.weights.push_back(weight);
        }
    }
    return edges;
}

std::unique_ptr<graph::Graph> build(const EdgeList &edges) {
    return value_of(graph::Graph::create(edges.node_count, edges.sources, edges.targets));
}

template <typename Forest> bool has_edges(const Forest &forest, const std::vector<uint32_t> &expected) {
    const auto edges = forest.edges();
    return std::vector<uint32_t>(edges.begin(), edges.end()) == expected;
}

void solves_the_cli_fixture_with_int64_weights() {
    const auto edges = read_edges(CAMPION_TINY_EDGE_FIXTURE);

    const auto forest = value_of(graph::minimum_spanning_forest(*build(edges), edges.weights));

    // The command-line test of this fixture expects the same edges and cost.
    expect(has_edges(*forest, {1, 3}));
    expect(forest->weight() == -2);
}

void solves_the_cli_fixture_with_double_weights() {
    const auto edges = read_edges(CAMPION_TINY_EDGE_FIXTURE);
    std::vector<double> weights;
    weights.reserve(edges.weights.size());
    for (const int64_t weight : edges.weights) {
        weights.push_back(weight == graph::INF ? infinity : static_cast<double>(weight));
    }

    const auto forest = value_of(graph::minimum_spanning_forest(*build(edges), weights));

    expect(has_edges(*forest, {1, 3}));
    expect(forest->weight() == -2.0);
}

void graph_reports_its_size() {
    const std::array<uint32_t, 2> sources{0, 2};
    const std::array<uint32_t, 2> targets{1, 2};

    const auto built = value_of(graph::Graph::create(4, sources, targets));

    expect(built->node_count() == 4);
    expect(built->edge_count() == 2);
}

void graph_with_no_edges_has_an_empty_forest() {
    const auto built = value_of(graph::Graph::create(3, {}, {}));

    const auto forest = value_of(graph::minimum_spanning_forest(*built, campion::diplomat::span<const int64_t>{}));

    expect(forest->edges().empty());
    expect(forest->weight() == 0);
}

void graph_refusals_are_typed() {
    const std::array<uint32_t, 2> sources{0, 1};
    const std::array<uint32_t, 2> out_of_range{1, 2};
    const std::array<uint32_t, 1> one_target{1};

    expect(graph::Graph::create(2, sources, out_of_range).err() == GraphError::UnknownNode);
    expect(graph::Graph::create(2, sources, one_target).err() == GraphError::EndpointCounts);
}

void forest_refusals_are_typed() {
    const std::array<uint32_t, 2> sources{0, 1};
    const std::array<uint32_t, 2> targets{1, 2};
    const auto path = value_of(graph::Graph::create(3, sources, targets));
    const std::array<int64_t, 1> too_few{1};
    const std::array<double, 3> too_many{1.0, 2.0, 3.0};
    const std::array<double, 2> not_a_number{1.0, std::numeric_limits<double>::quiet_NaN()};
    const std::array<double, 2> negative_infinity{1.0, -infinity};
    const std::array<int64_t, 2> too_heavy{graph::INF - 1, 1};

    expect(graph::minimum_spanning_forest(*path, too_few).err() == ForestError::WeightCount);
    expect(graph::minimum_spanning_forest(*path, too_many).err() == ForestError::WeightCount);
    expect(graph::minimum_spanning_forest(*path, not_a_number).err() == ForestError::InvalidWeight);
    expect(graph::minimum_spanning_forest(*path, negative_infinity).err() == ForestError::InvalidWeight);
    expect(graph::minimum_spanning_forest(*path, too_heavy).err() == ForestError::Overflow);
}

void solve_panic_is_returned_as_an_error() {
    const std::array<uint32_t, 1> sources{0};
    const std::array<uint32_t, 1> targets{1};
    const auto edge = value_of(graph::Graph::create(2, sources, targets));
    const std::array<int64_t, 1> weights{5};

    campion_test_panic_on_next_call();
    expect(graph::minimum_spanning_forest(*edge, weights).err() == ForestError::Panic);

    expect(has_edges(*value_of(graph::minimum_spanning_forest(*edge, weights)), {0}));
}

} // namespace

int main() try {
    solves_the_cli_fixture_with_int64_weights();
    solves_the_cli_fixture_with_double_weights();
    graph_reports_its_size();
    graph_with_no_edges_has_an_empty_forest();
    graph_refusals_are_typed();
    forest_refusals_are_typed();
    solve_panic_is_returned_as_an_error();

    return failures == 0 ? EXIT_SUCCESS : EXIT_FAILURE;
} catch (const std::exception &error) {
    std::cerr << error.what() << '\n';
    return EXIT_FAILURE;
}
