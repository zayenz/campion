#include <campion/graph/Embedding.hpp>
#include <campion/graph/Graph.hpp>
#include <campion/graph/KuratowskiGraph.hpp>
#include <campion/graph/KuratowskiSubdivision.hpp>
#include <campion/graph/PlanarityError.hpp>
#include <campion/graph/PlanarityOutcome.hpp>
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

void a_planar_graph_has_only_an_embedding() {
    // `planarity_prints_the_faces_and_the_arcs_around_each_node` in
    // crates/campion-cli/tests/graph.rs expects the same faces and rotation.
    const auto tiny = read_graph("tiny-edge.dimacs");
    const auto outcome = value_of(graph::planarity(*tiny));

    expect(outcome->is_planar() && outcome->subdivision() == nullptr);
    const auto *embedding = outcome->embedding();
    expect(embedding != nullptr);
    if (embedding != nullptr) {
        expect(embedding->face_count() == 4);
        expect(std::ranges::equal(embedding->rotation(), std::vector<uint32_t>{0, 3, 8, 2, 1, 7, 4, 5, 9, 6}));
    }
    expect(value_of(graph::is_planar(*tiny)));
}

void a_non_planar_graph_has_only_a_subdivision() {
    // `a_planarity_json_option_prints_the_record_with_the_subdivision` in
    // crates/campion-cli/tests/graph.rs expects the same subdivision.
    const auto kuratowski = read_graph("kuratowski-edge.dimacs");
    const auto outcome = value_of(graph::planarity(*kuratowski));

    expect(!outcome->is_planar() && outcome->embedding() == nullptr);
    const auto *subdivision = outcome->subdivision();
    expect(subdivision != nullptr);
    if (subdivision != nullptr) {
        expect(subdivision->graph() == graph::KuratowskiGraph::K33);
        expect(std::ranges::equal(subdivision->edges(), std::vector<uint32_t>{0, 1, 2, 3, 4, 5, 6, 7, 8, 9}));
    }
    expect(!value_of(graph::is_planar(*kuratowski)));
}

void planarity_panics_are_returned_as_errors() {
    const auto tiny = read_graph("tiny-edge.dimacs");

    campion_test_panic_on_next_call();
    expect(graph::planarity(*tiny).err() == graph::PlanarityError::Panic);
    campion_test_panic_on_next_call();
    expect(graph::is_planar(*tiny).err() == graph::PlanarityError::Panic);
}

} // namespace

int main() try {
    a_planar_graph_has_only_an_embedding();
    a_non_planar_graph_has_only_a_subdivision();
    planarity_panics_are_returned_as_errors();

    return failures == 0 ? EXIT_SUCCESS : EXIT_FAILURE;
} catch (const std::exception &error) {
    std::cerr << error.what() << '\n';
    return EXIT_FAILURE;
}
