#include <campion/clique/Direction.hpp>
#include <campion/clique/Outcome.hpp>
#include <campion/clique/SolveError.hpp>
#include <campion/clique/Statistics.hpp>
#include <campion/clique/Status.hpp>
#include <campion/clique/free_functions.hpp>
#include <campion/graph/Graph.hpp>

#include "check.hpp"
#include "dimacs.hpp"

#include <array>
#include <cstdint>
#include <cstdlib>
#include <exception>
#include <iostream>
#include <limits>
#include <memory>
#include <optional>
#include <string>
#include <vector>

// Only this test's build has this function: see `panic_injection` in src/lib.rs.
extern "C" void campion_test_panic_on_next_call();

namespace {

namespace clique = campion::clique;
namespace graph = campion::graph;
using clique::Direction;
using clique::SolveError;
using clique::Status;

/// `clique::max_clique`, `clique::max_independent_set` or `clique::min_vertex_cover`.
using Solver = decltype(&clique::max_clique);

constexpr std::array<Solver, 3> solvers{clique::max_clique, clique::max_independent_set, clique::min_vertex_cover};

std::vector<uint32_t> nodes_of(const clique::Outcome &outcome) {
    const auto nodes = outcome.nodes();
    return {nodes.begin(), nodes.end()};
}

/// A DIMACS `p edge` fixture of `crates/campion-clique/tests/fixtures`, as a graph.
std::unique_ptr<graph::Graph> read_fixture(const std::string &name) {
    const EdgeList edges = read_edges(CAMPION_CLIQUE_FIXTURES "/" + name + ".dimacs");
    return value_of(graph::Graph::create(edges.node_count, edges.sources, edges.targets));
}

void solvers_find_the_cli_sets() {
    // The branch-and-bound tests in crates/campion-cli/tests/clique.rs expect the same sets
    // from the command line.
    struct Case {
        Solver solve;
        std::string fixture;
        std::vector<uint32_t> nodes;
        Direction direction;
    };
    const std::vector<Case> cases{
        {.solve = clique::max_clique, .fixture = "two-triangles", .nodes = {3, 4, 5}, .direction = Direction::Maximise},
        {
            .solve = clique::max_independent_set,
            .fixture = "two-triangles",
            .nodes = {0, 3},
            .direction = Direction::Maximise,
        },
        {
            .solve = clique::min_vertex_cover,
            .fixture = "two-triangles",
            .nodes = {1, 2, 4, 5},
            .direction = Direction::Minimise,
        },
        {.solve = clique::max_clique, .fixture = "petersen", .nodes = {0, 1}, .direction = Direction::Maximise},
        {
            .solve = clique::max_independent_set,
            .fixture = "petersen",
            .nodes = {0, 2, 8, 9},
            .direction = Direction::Maximise,
        },
        {
            .solve = clique::min_vertex_cover,
            .fixture = "petersen",
            .nodes = {1, 3, 4, 5, 6, 7},
            .direction = Direction::Minimise,
        },
    };
    for (const Case &test : cases) {
        const auto outcome = value_of(test.solve(*read_fixture(test.fixture), std::nullopt, std::nullopt));
        expect(outcome->status() == Status::Optimal);
        expect(nodes_of(*outcome) == test.nodes);
        expect(outcome->bound() == static_cast<int64_t>(test.nodes.size()));
        expect(outcome->direction() == test.direction);
        expect(outcome->statistics().elapsed >= 0);
    }
}

void a_node_limit_stops_with_the_best_set_so_far() {
    const auto petersen = read_fixture("petersen");
    for (const Solver solve : solvers) {
        expect(value_of(solve(*petersen, std::nullopt, std::nullopt))->statistics().nodes > 1);

        const auto stopped = value_of(solve(*petersen, std::nullopt, 1));
        expect(stopped->status() == Status::Feasible);
        const auto bound = stopped->bound();
        const auto size = static_cast<int64_t>(nodes_of(*stopped).size());
        if (solve == clique::max_clique) {
            expect(!bound.has_value());
        } else if (stopped->direction() == Direction::Maximise) {
            expect(bound.has_value() && *bound >= size);
        } else {
            expect(bound.has_value() && *bound <= size);
        }
        expect(stopped->statistics().nodes == 1);
        expect(nodes_of(*value_of(solve(*petersen, std::nullopt, 1))) == nodes_of(*stopped));
    }
}

void an_invalid_time_limit_is_refused() {
    const auto petersen = read_fixture("petersen");
    for (const Solver solve : solvers) {
        for (const double time_limit : {-1.0, std::numeric_limits<double>::quiet_NaN()}) {
            expect(solve(*petersen, time_limit, std::nullopt).err() == SolveError::InvalidTimeLimit);
        }
    }
}

void a_component_too_large_for_the_search_is_refused() {
    // The kernel leaves a prism, two cycles joined node by node, whole.
    constexpr uint32_t rungs = 1025;
    std::vector<uint32_t> sources;
    std::vector<uint32_t> targets;
    const auto add_edge = [&](uint32_t first, uint32_t second) {
        sources.push_back(first);
        targets.push_back(second);
    };
    for (uint32_t node = 0; node < rungs; ++node) {
        const uint32_t next = (node + 1) % rungs;
        add_edge(node, next);
        add_edge(rungs + node, rungs + next);
        add_edge(node, rungs + node);
    }
    const auto prism = value_of(graph::Graph::create(2 * rungs, sources, targets));

    expect(clique::max_independent_set(*prism, std::nullopt, std::nullopt).err() == SolveError::ComponentTooLarge);
    expect(clique::min_vertex_cover(*prism, std::nullopt, std::nullopt).err() == SolveError::ComponentTooLarge);
}

void panic_is_returned_as_an_error() {
    const auto petersen = read_fixture("petersen");
    for (const Solver solve : solvers) {
        campion_test_panic_on_next_call();
        expect(solve(*petersen, std::nullopt, std::nullopt).err() == SolveError::Panic);
    }
}

} // namespace

int main() try {
    solvers_find_the_cli_sets();
    a_node_limit_stops_with_the_best_set_so_far();
    an_invalid_time_limit_is_refused();
    a_component_too_large_for_the_search_is_refused();
    panic_is_returned_as_an_error();

    return failures == 0 ? EXIT_SUCCESS : EXIT_FAILURE;
} catch (const std::exception &error) {
    std::cerr << error.what() << '\n';
    return EXIT_FAILURE;
}
