#include <campion/graph/ChordalOutcome.hpp>
#include <campion/graph/Colouring.hpp>
#include <campion/graph/ColouringAlgorithm.hpp>
#include <campion/graph/CoreDecomposition.hpp>
#include <campion/graph/DecompositionAlgorithm.hpp>
#include <campion/graph/Graph.hpp>
#include <campion/graph/OrderError.hpp>
#include <campion/graph/TreeDecomposition.hpp>
#include <campion/graph/free_functions.hpp>

#include "check.hpp"
#include "dimacs.hpp"

#include <cstddef>
#include <cstdint>
#include <cstdlib>
#include <exception>
#include <iostream>
#include <memory>
#include <string>
#include <vector>

// Only this test's build has this function: see `panic_injection` in src/lib.rs.
extern "C" void campion_test_panic_on_next_call();

namespace {

namespace graph = campion::graph;
using graph::ColouringAlgorithm;
using graph::DecompositionAlgorithm;
using graph::OrderError;

template <typename T> std::vector<T> as_vector(campion::diplomat::span<const T> values) {
    return std::vector<T>(values.begin(), values.end());
}

template <typename T> bool holds(campion::diplomat::span<const T> actual, const std::vector<T> &expected) {
    return as_vector(actual) == expected;
}

std::unique_ptr<graph::Graph> read_graph(const std::string &name) {
    const auto edges = read_edges(CAMPION_GRAPH_FIXTURES "/" + name);
    return value_of(graph::Graph::create(edges.node_count, edges.sources, edges.targets));
}

// The command-line tests in crates/campion-cli/tests/graph.rs assert the same results
// for `tiny-edge.dimacs`: a triangle of nodes 0, 1 and 3 through a parallel edge, and
// node 2 with only a self-loop.

void core_decomposition_solves_the_cli_fixture() {
    const auto found = value_of(graph::core_decomposition(*read_graph("tiny-edge.dimacs")));

    expect(holds<uint32_t>(found->core_numbers(), {2, 2, 0, 2}));
    expect(holds<uint32_t>(found->order(), {2, 3, 1, 0}));
    expect(found->degeneracy() == 2);
}

void dsatur_solves_the_cli_fixture() {
    const auto found = value_of(graph::greedy_colouring(*read_graph("tiny-edge.dimacs"), ColouringAlgorithm::Dsatur));

    expect(holds<uint32_t>(found->colours(), {0, 1, 0, 2}));
    expect(found->colour_count() == 3);
    expect(holds<uint32_t>(found->clique(), {0, 1, 3}));
}

void each_colouring_meets_the_clique_bound_on_the_cli_fixture() {
    const auto tiny = read_graph("tiny-edge.dimacs");

    for (const auto algorithm : {
             ColouringAlgorithm::Dsatur,
             ColouringAlgorithm::LargestFirst,
             ColouringAlgorithm::SmallestLast,
             ColouringAlgorithm::Rlf,
         }) {
        const auto found = value_of(graph::greedy_colouring(*tiny, algorithm));
        expect(found->colours().size() == 4);
        expect(found->colour_count() == 3);
        expect(found->clique().size() == 3);
    }
}

void chordal_recognition_solves_the_cli_fixture() {
    const auto found = value_of(graph::recognise_chordal(*read_graph("tiny-edge.dimacs")));

    expect(found->is_chordal());
    expect(holds<uint32_t>(found->order(), {2, 1, 3, 0}));
    const auto &colouring = found->colouring();
    expect(holds<uint32_t>(colouring.clique(), {0, 1, 3}));
    expect(colouring.colour_count() == 3);
    expect(holds<uint32_t>(colouring.colours(), {0, 2, 0, 1}));
    expect(holds<uint32_t>(found->independent_set(), {1, 2}));
    expect(found->cycle().empty());
}

void a_graph_that_is_not_chordal_returns_a_chordless_cycle() {
    // The command-line test of this fixture reports it infeasible.
    const auto found = value_of(graph::recognise_chordal(*read_graph("cut-edge.dimacs")));

    expect(!found->is_chordal());
    expect(holds<uint32_t>(found->cycle(), {2, 6, 5, 1}));
    expect(found->order().empty());
    expect(found->colouring().colour_count() == 0);
    expect(found->independent_set().empty());
}

struct ExpectedDecomposition {
    DecompositionAlgorithm algorithm;
    std::vector<uint32_t> order;
    std::vector<uint32_t> bag_nodes;
    std::vector<std::size_t> bag_offsets;
    std::vector<uint32_t> edge_sources;
    std::vector<uint32_t> edge_targets;
};

void tree_decomposition_solves_the_cli_fixture() {
    const auto tiny = read_graph("tiny-edge.dimacs");
    const std::vector<ExpectedDecomposition> cases{
        {
            .algorithm = DecompositionAlgorithm::MinFill,
            .order = {0, 1, 2, 3},
            .bag_nodes = {0, 1, 3, 1, 3, 2, 3},
            .bag_offsets = {0, 3, 5, 6, 7},
            .edge_sources = {0, 1, 2},
            .edge_targets = {1, 3, 3},
        },
        {
            .algorithm = DecompositionAlgorithm::MinDegree,
            .order = {2, 0, 1, 3},
            .bag_nodes = {2, 0, 1, 3, 1, 3, 3},
            .bag_offsets = {0, 1, 4, 6, 7},
            .edge_sources = {0, 1, 2},
            .edge_targets = {3, 2, 3},
        },
    };

    for (const auto &expected : cases) {
        const auto found = value_of(graph::tree_decomposition(*tiny, expected.algorithm));
        expect(holds<uint32_t>(found->order(), expected.order));
        expect(holds<uint32_t>(found->bag_nodes(), expected.bag_nodes));
        expect(holds<std::size_t>(found->bag_offsets(), expected.bag_offsets));
        expect(holds<uint32_t>(found->edge_sources(), expected.edge_sources));
        expect(holds<uint32_t>(found->edge_targets(), expected.edge_targets));
        expect(found->width() == 2);
    }
}

void results_of_no_nodes_are_empty() {
    const auto empty = value_of(graph::Graph::create(0, {}, {}));

    const auto cores = value_of(graph::core_decomposition(*empty));
    expect(cores->order().empty());
    expect(cores->degeneracy() == 0);
    const auto colouring = value_of(graph::greedy_colouring(*empty, ColouringAlgorithm::Rlf));
    expect(colouring->colour_count() == 0);
    expect(colouring->clique().empty());
    expect(value_of(graph::recognise_chordal(*empty))->is_chordal());
    const auto decomposition = value_of(graph::tree_decomposition(*empty, DecompositionAlgorithm::MinFill));
    expect(holds<std::size_t>(decomposition->bag_offsets(), {0}));
    expect(decomposition->edge_sources().empty());
    expect(decomposition->width() == 0);
}

void order_panics_are_returned_as_errors() {
    const auto tiny = read_graph("tiny-edge.dimacs");

    campion_test_panic_on_next_call();
    expect(graph::core_decomposition(*tiny).err() == OrderError::Panic);
    campion_test_panic_on_next_call();
    expect(graph::greedy_colouring(*tiny, ColouringAlgorithm::Dsatur).err() == OrderError::Panic);
    campion_test_panic_on_next_call();
    expect(graph::recognise_chordal(*tiny).err() == OrderError::Panic);
    campion_test_panic_on_next_call();
    expect(graph::tree_decomposition(*tiny, DecompositionAlgorithm::MinFill).err() == OrderError::Panic);

    expect(value_of(graph::core_decomposition(*tiny))->degeneracy() == 2);
}

} // namespace

int main() try {
    core_decomposition_solves_the_cli_fixture();
    dsatur_solves_the_cli_fixture();
    each_colouring_meets_the_clique_bound_on_the_cli_fixture();
    chordal_recognition_solves_the_cli_fixture();
    a_graph_that_is_not_chordal_returns_a_chordless_cycle();
    tree_decomposition_solves_the_cli_fixture();
    results_of_no_nodes_are_empty();
    order_panics_are_returned_as_errors();

    return failures == 0 ? EXIT_SUCCESS : EXIT_FAILURE;
} catch (const std::exception &error) {
    std::cerr << error.what() << '\n';
    return EXIT_FAILURE;
}
