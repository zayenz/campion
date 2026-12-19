#include <campion/graph/CliqueError.hpp>
#include <campion/graph/Graph.hpp>
#include <campion/graph/MaximalCliques.hpp>
#include <campion/graph/free_functions.hpp>

#include "check.hpp"
#include "dimacs.hpp"

#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdlib>
#include <exception>
#include <iostream>
#include <memory>
#include <optional>
#include <ranges>
#include <string>
#include <vector>

// Only this test's build has this function: see `panic_injection` in src/lib.rs.
extern "C" void campion_test_panic_on_next_call();

namespace {

namespace graph = campion::graph;
using Clique = std::vector<uint32_t>;

std::unique_ptr<graph::Graph> read_graph(const std::string &name) {
    const auto edges = read_edges(CAMPION_GRAPH_FIXTURES "/" + name);
    return value_of(graph::Graph::create(edges.node_count, edges.sources, edges.targets));
}

/// Returns the cliques of `found` in the order it holds them.
std::vector<Clique> cliques_of(const graph::MaximalCliques &found) {
    const auto nodes = found.nodes();
    const auto offsets = found.offsets();
    expect(offsets.size() == found.count() + 1 && offsets[0] == 0);
    std::vector<Clique> cliques(found.count());
    for (std::size_t i = 0; i < cliques.size(); ++i) {
        for (std::size_t j = offsets[i]; j < offsets[i + 1]; ++j) {
            cliques[i].push_back(nodes[j]);
        }
    }
    return cliques;
}

std::vector<Clique> sorted(std::vector<Clique> cliques) {
    std::ranges::sort(cliques);
    return cliques;
}

void maximal_cliques_solve_the_cli_fixture() {
    // The command-line test in crates/campion-cli/tests/graph.rs counts the same cliques
    // of `tiny-edge.dimacs`: a triangle of nodes 0, 1 and 3 through a parallel edge, and
    // node 2 with only a self-loop.
    const auto found = value_of(graph::maximal_cliques(*read_graph("tiny-edge.dimacs"), std::nullopt));

    expect(sorted(cliques_of(*found)) == std::vector<Clique>{{0, 1, 3}, {2}});
}

void maximal_cliques_stop_at_the_limit() {
    // The command-line test of this fixture counts two cliques of two nodes and four
    // triangles.
    const auto cut_graph = read_graph("cut-edge.dimacs");
    const auto every = cliques_of(*value_of(graph::maximal_cliques(*cut_graph, std::nullopt)));

    std::vector<std::size_t> sizes(every.size());
    std::ranges::transform(every, sizes.begin(), [](const Clique &clique) { return clique.size(); });
    std::ranges::sort(sizes);
    expect(sizes == std::vector<std::size_t>{2, 2, 3, 3, 3, 3});
    const auto first = cliques_of(*value_of(graph::maximal_cliques(*cut_graph, 4)));
    expect(first.size() == 4 && std::ranges::equal(first, every | std::views::take(4)));
    const auto none = value_of(graph::maximal_cliques(*cut_graph, 0));
    expect(none->count() == 0 && none->nodes().empty() && none->offsets().size() == 1);
    expect(cliques_of(*value_of(graph::maximal_cliques(*cut_graph, 7))) == every);
}

void maximal_cliques_of_no_nodes_are_none() {
    const auto empty = value_of(graph::Graph::create(0, {}, {}));

    expect(value_of(graph::maximal_cliques(*empty, std::nullopt))->count() == 0);
}

void clique_panics_are_returned_as_errors() {
    const auto tiny = read_graph("tiny-edge.dimacs");

    campion_test_panic_on_next_call();
    expect(graph::maximal_cliques(*tiny, std::nullopt).err() == graph::CliqueError::Panic);

    expect(value_of(graph::maximal_cliques(*tiny, std::nullopt))->count() == 2);
}

} // namespace

int main() try {
    maximal_cliques_solve_the_cli_fixture();
    maximal_cliques_stop_at_the_limit();
    maximal_cliques_of_no_nodes_are_none();
    clique_panics_are_returned_as_errors();

    return failures == 0 ? EXIT_SUCCESS : EXIT_FAILURE;
} catch (const std::exception &error) {
    std::cerr << error.what() << '\n';
    return EXIT_FAILURE;
}
