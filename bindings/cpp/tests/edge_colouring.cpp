#include <campion/graph/EdgeColouring.hpp>
#include <campion/graph/EdgeColouringError.hpp>
#include <campion/graph/Graph.hpp>
#include <campion/graph/free_functions.hpp>

#include "check.hpp"
#include "dimacs.hpp"

#include <algorithm>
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

std::unique_ptr<graph::Graph> read_graph(const std::string &name) {
    const auto edges = read_edges(CAMPION_GRAPH_FIXTURES "/" + name);
    return value_of(graph::Graph::create(edges.node_count, edges.sources, edges.targets));
}

// The command-line tests named below are in crates/campion-cli/tests/graph.rs and expect
// the same results of the same fixtures.

void a_colouring_with_the_maximum_degree_of_colours_is_optimal() {
    // `edge_colouring_reports_the_colours`. The fourth edge is a self-loop.
    const auto found = value_of(graph::colour_edges(*read_graph("tiny-bipartite.dimacs")));

    expect(std::ranges::equal(found->colours(), std::vector<int64_t>{0, 2, 0, -1, 1}));
    expect(found->colour_count() == 3 && found->maximum_degree() == 3);
}

void a_colouring_with_one_colour_more_is_not_proven_optimal() {
    // `an_edge_colouring_json_option_prints_the_run_record`.
    const auto found = value_of(graph::colour_edges(*read_graph("cut-edge.dimacs")));

    expect(std::ranges::equal(found->colours(), std::vector<int64_t>{2, 0, 1, 3, 0, 4, 0, 1, 0, 1, 2, 3}));
    expect(found->colour_count() == 5 && found->maximum_degree() == 4);
}

void parallel_edges_beside_an_odd_cycle_are_refused() {
    // `edge_colouring_refuses_parallel_edges_beside_an_odd_cycle`.
    const auto triangle = read_graph("tiny-edge.dimacs");

    expect(graph::colour_edges(*triangle).err() == graph::EdgeColouringError::ParallelEdges);
}

void edge_colouring_panics_are_returned_as_errors() {
    const auto bipartite = read_graph("tiny-bipartite.dimacs");

    campion_test_panic_on_next_call();
    expect(graph::colour_edges(*bipartite).err() == graph::EdgeColouringError::Panic);
}

} // namespace

int main() try {
    a_colouring_with_the_maximum_degree_of_colours_is_optimal();
    a_colouring_with_one_colour_more_is_not_proven_optimal();
    parallel_edges_beside_an_odd_cycle_are_refused();
    edge_colouring_panics_are_returned_as_errors();

    return failures == 0 ? EXIT_SUCCESS : EXIT_FAILURE;
} catch (const std::exception &error) {
    std::cerr << error.what() << '\n';
    return EXIT_FAILURE;
}
