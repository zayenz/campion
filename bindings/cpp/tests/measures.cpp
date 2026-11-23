#include <campion/graph/Clustering.hpp>
#include <campion/graph/Digraph.hpp>
#include <campion/graph/Graph.hpp>
#include <campion/graph/MeasureError.hpp>
#include <campion/graph/Ratio.hpp>
#include <campion/graph/TriangleCounts.hpp>
#include <campion/graph/TrussDecomposition.hpp>
#include <campion/graph/free_functions.hpp>

#include "check.hpp"
#include "dimacs.hpp"

#include <cmath>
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
using graph::MeasureError;

template <typename T> std::vector<T> as_vector(campion::diplomat::span<const T> values) {
    return std::vector<T>(values.begin(), values.end());
}

template <typename T> bool holds(campion::diplomat::span<const T> actual, const std::vector<T> &expected) {
    return as_vector(actual) == expected;
}

bool equals(const graph::Ratio &ratio, int64_t numerator, int64_t denominator) {
    return ratio.numerator == numerator && ratio.denominator == denominator;
}

/// Reads a DIMACS `p edge` fixture as a `graph::Graph` or a `graph::Digraph`.
template <typename Network> std::unique_ptr<Network> read_network(const std::string &name) {
    const auto edges = read_edges(CAMPION_GRAPH_FIXTURES "/" + name);
    return value_of(Network::create(edges.node_count, edges.sources, edges.targets));
}

// The command-line tests of `campion graph triangles`, `campion graph k-truss` and
// `campion graph statistics` in crates/campion-cli/tests/graph.rs assert the same results
// for `tiny-edge.dimacs` and `cut-edge.dimacs`. A `Digraph` counts as the undirected
// graph underneath it, so both kinds give the same results.

template <typename Network> void triangle_counts_solve_the_cli_fixtures() {
    const auto tiny = value_of(graph::triangle_counts(*read_network<Network>("tiny-edge.dimacs")));
    const auto cut = value_of(graph::triangle_counts(*read_network<Network>("cut-edge.dimacs")));

    expect(holds<uint64_t>(tiny->per_node(), {1, 1, 0, 1}));
    expect(tiny->total() == 1);
    expect(holds<uint64_t>(cut->per_node(), {1, 2, 1, 2, 2, 1, 2, 1}));
    expect(cut->total() == 4);
}

template <typename Network> void clustering_is_exact_on_the_cli_fixtures() {
    const auto tiny = value_of(graph::clustering(*read_network<Network>("tiny-edge.dimacs")));
    const auto cut = value_of(graph::clustering(*read_network<Network>("cut-edge.dimacs")));

    // The parallel edge closes the triangle once, and the self-loop at node 2 adds nothing.
    expect(holds<int64_t>(tiny->local_numerators(), {1, 1, 0, 1}));
    expect(holds<int64_t>(tiny->local_denominators(), {1, 1, 1, 1}));
    expect(tiny->average() == 0.75);
    expect(equals(tiny->transitivity(), 1, 1));
    expect(holds<int64_t>(cut->local_numerators(), {1, 1, 1, 2, 2, 1, 1, 1}));
    expect(holds<int64_t>(cut->local_denominators(), {1, 3, 3, 3, 3, 3, 3, 1}));
    expect(equals(cut->transitivity(), 6, 13));
    // The average is a sum of rounded thirds, so it compares within a tolerance.
    expect(std::abs(cut->average() - (7.0 / 12.0)) < 1e-15);
}

template <typename Network> void truss_decomposition_solves_the_cli_fixtures() {
    const auto tiny = value_of(graph::truss_decomposition(*read_network<Network>("tiny-edge.dimacs")));
    const auto cut = value_of(graph::truss_decomposition(*read_network<Network>("cut-edge.dimacs")));

    // The parallel edges share their pair's number, and the self-loop has none.
    expect(holds<int64_t>(tiny->truss_numbers(), {3, 3, -1, 3, 3}));
    expect(holds<uint32_t>(tiny->order(), {1, 3, 0, 3, 0, 1}));
    expect(tiny->max_truss() == 3);
    expect(holds<int64_t>(cut->truss_numbers(), {3, 3, 2, 3, 3, 3, 3, 3, 3, 3, 2, 3}));
    expect(holds<uint32_t>(cut->order(), {5, 6, 1, 2, 6, 7, 3, 6, 4, 5, 1, 4, 3, 7, 2, 6, 2, 3, 1, 5, 0, 4, 0, 1}));
    expect(cut->max_truss() == 3);
}

void measures_of_no_nodes_are_zero() {
    const auto empty = value_of(graph::Graph::create(0, {}, {}));

    expect(value_of(graph::triangle_counts(*empty))->total() == 0);
    const auto clustering = value_of(graph::clustering(*empty));
    expect(clustering->local_numerators().empty());
    expect(clustering->average() == 0.0);
    expect(equals(clustering->transitivity(), 0, 1));
    const auto decomposition = value_of(graph::truss_decomposition(*empty));
    expect(decomposition->order().empty());
    expect(decomposition->max_truss() == 0);
}

void measure_panics_are_returned_as_errors() {
    const auto tiny = read_network<graph::Graph>("tiny-edge.dimacs");

    campion_test_panic_on_next_call();
    expect(graph::triangle_counts(*tiny).err() == MeasureError::Panic);
    campion_test_panic_on_next_call();
    expect(graph::clustering(*tiny).err() == MeasureError::Panic);
    campion_test_panic_on_next_call();
    expect(graph::truss_decomposition(*tiny).err() == MeasureError::Panic);

    expect(value_of(graph::triangle_counts(*tiny))->total() == 1);
}

} // namespace

int main() try {
    triangle_counts_solve_the_cli_fixtures<graph::Graph>();
    triangle_counts_solve_the_cli_fixtures<graph::Digraph>();
    clustering_is_exact_on_the_cli_fixtures<graph::Graph>();
    clustering_is_exact_on_the_cli_fixtures<graph::Digraph>();
    truss_decomposition_solves_the_cli_fixtures<graph::Graph>();
    truss_decomposition_solves_the_cli_fixtures<graph::Digraph>();
    measures_of_no_nodes_are_zero();
    measure_panics_are_returned_as_errors();

    return failures == 0 ? EXIT_SUCCESS : EXIT_FAILURE;
} catch (const std::exception &error) {
    std::cerr << error.what() << '\n';
    return EXIT_FAILURE;
}
