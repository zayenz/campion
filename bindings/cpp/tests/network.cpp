#include <campion/graph/Digraph.hpp>
#include <campion/graph/Graph.hpp>
#include <campion/graph/Ratio.hpp>
#include <campion/network/Betweenness.hpp>
#include <campion/network/BetweennessOptions.hpp>
#include <campion/network/BetweennessWorkspace.hpp>
#include <campion/network/Closeness.hpp>
#include <campion/network/ClosenessWorkspace.hpp>
#include <campion/network/Communities.hpp>
#include <campion/network/Counting.hpp>
#include <campion/network/Dangling.hpp>
#include <campion/network/Diameter.hpp>
#include <campion/network/DiameterWorkspace.hpp>
#include <campion/network/Eccentricities.hpp>
#include <campion/network/EccentricityWorkspace.hpp>
#include <campion/network/Eigenvector.hpp>
#include <campion/network/EigenvectorOptions.hpp>
#include <campion/network/EigenvectorWorkspace.hpp>
#include <campion/network/Hits.hpp>
#include <campion/network/HitsOptions.hpp>
#include <campion/network/HitsWorkspace.hpp>
#include <campion/network/Katz.hpp>
#include <campion/network/KatzOptions.hpp>
#include <campion/network/KatzWorkspace.hpp>
#include <campion/network/LeidenOptions.hpp>
#include <campion/network/LeidenWorkspace.hpp>
#include <campion/network/LouvainOptions.hpp>
#include <campion/network/LouvainWorkspace.hpp>
#include <campion/network/NetworkError.hpp>
#include <campion/network/NodePair.hpp>
#include <campion/network/Objective.hpp>
#include <campion/network/PageRank.hpp>
#include <campion/network/PageRankOptions.hpp>
#include <campion/network/PageRankWorkspace.hpp>

#include "check.hpp"
#include "dimacs.hpp"

#include <algorithm>
#include <array>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstdlib>
#include <exception>
#include <fstream>
#include <iostream>
#include <memory>
#include <numbers>
#include <numeric>
#include <optional>
#include <sstream>
#include <string>
#include <vector>

// Only this test's build has this function: see `panic_injection` in src/lib.rs.
extern "C" void campion_test_panic_on_next_call();

namespace {

namespace graph = campion::graph;
namespace network = campion::network;
using network::NetworkError;

template <typename T> std::vector<T> as_vector(campion::diplomat::span<const T> values) {
    return std::vector<T>(values.begin(), values.end());
}

template <typename T> bool holds(campion::diplomat::span<const T> actual, const std::vector<T> &expected) {
    return as_vector(actual) == expected;
}

bool near(double actual, double expected, double tolerance = 1e-9) { return std::abs(actual - expected) <= tolerance; }

bool equals(const graph::Ratio &ratio, int64_t numerator, int64_t denominator) {
    return ratio.numerator == numerator && ratio.denominator == denominator;
}

/// Reads a fixture edge list, one pair of 0-based nodes per line, as a `Graph`.
std::unique_ptr<graph::Graph> read_edge_list(const std::string &name) {
    std::ifstream file(CAMPION_NETWORK_FIXTURES "/" + name);
    expect(file.is_open());
    std::vector<uint32_t> sources;
    std::vector<uint32_t> targets;
    uint32_t node_count = 0;
    for (std::string line; std::getline(file, line);) {
        if (line.empty() || line.starts_with('#')) {
            continue;
        }
        std::istringstream ends(line);
        uint32_t source = 0;
        uint32_t target = 0;
        ends >> source >> target;
        sources.push_back(source);
        targets.push_back(target);
        node_count = std::max({node_count, source + 1, target + 1});
    }
    return value_of(graph::Graph::create(node_count, sources, targets));
}

/// Reads a fixture DIMACS file, `p edge` as a `Graph` and `p sp` as a `Digraph`, with its
/// weights.
template <typename Network> struct Weighted {
    std::unique_ptr<Network> graph;
    std::vector<int64_t> weights;
};

template <typename Network> Weighted<Network> read_dimacs(const std::string &name) {
    auto edges = read_edges(CAMPION_NETWORK_FIXTURES "/" + name);
    return {value_of(Network::create(edges.node_count, edges.sources, edges.targets)), std::move(edges.costs)};
}

// The command-line tests in crates/campion-cli/tests/network.rs assert the same values for
// these fixtures.

void diameter_solves_the_cli_fixtures() {
    auto workspace = network::DiameterWorkspace::create();
    const auto is = [](const network::Diameter &found, uint64_t length, uint32_t from, uint32_t to) {
        const auto witness = found.witness();
        return found.length() == length && witness.from == from && witness.to == to;
    };

    expect(is(*value_of(workspace->solve(*read_edge_list("cycle-with-pendant.txt"), std::nullopt)), 4, 1, 6));
    const auto path = read_dimacs<graph::Graph>("multigraph-path.dimacs");
    expect(is(*value_of(workspace->solve(*path.graph, std::nullopt)), 3, 3, 0));
    expect(is(*value_of(workspace->solve(*path.graph, path.weights)), 9, 3, 0));
    const auto cycle = read_dimacs<graph::Digraph>("chorded-cycle.dimacs");
    expect(is(*value_of(workspace->solve(*cycle.graph, std::nullopt)), 3, 1, 0));
    expect(is(*value_of(workspace->solve(*cycle.graph, cycle.weights)), 7, 0, 3));
}

void a_graph_without_a_diameter_is_an_error() {
    auto workspace = network::DiameterWorkspace::create();

    expect(workspace->solve(*read_edge_list("disconnected.txt"), std::nullopt).err() == NetworkError::Disconnected);
    const auto empty = read_dimacs<graph::Graph>("empty.dimacs");
    expect(workspace->solve(*empty.graph, std::nullopt).err() == NetworkError::NoNodes);
    const auto pages = read_dimacs<graph::Digraph>("linked-pages.dimacs");
    expect(workspace->solve(*pages.graph, std::nullopt).err() == NetworkError::Disconnected);
    const auto zero = read_dimacs<graph::Graph>("zero-weight.dimacs");
    expect(workspace->solve(*zero.graph, zero.weights).err() == NetworkError::InvalidWeight);
    expect(workspace->solve(*zero.graph, std::vector<int64_t>{1}).err() == NetworkError::WeightCount);
}

void eccentricity_solves_the_cli_fixtures() {
    auto workspace = network::EccentricityWorkspace::create();

    const auto found = value_of(workspace->solve(*read_edge_list("cycle-with-pendant.txt"), std::nullopt));
    expect(holds<uint64_t>(found->per_node(), {3, 4, 3, 3, 3, 3, 4}));
    expect(found->radius() == 3 && found->diameter() == 4);
    expect(holds<uint32_t>(found->centre(), {0, 2, 3, 4, 5}));
    expect(holds<uint32_t>(found->periphery(), {1, 6}));

    const auto path = read_dimacs<graph::Graph>("multigraph-path.dimacs");
    expect(holds<uint64_t>(value_of(workspace->solve(*path.graph, path.weights))->per_node(), {9, 6, 7, 9}));
    const auto empty = value_of(workspace->solve(*value_of(graph::Graph::create(0, {}, {})), std::nullopt));
    expect(empty->per_node().empty() && !empty->radius() && !empty->diameter());
}

void closeness_solves_the_cli_fixtures() {
    auto workspace = network::ClosenessWorkspace::create();

    const auto found = value_of(workspace->solve(*read_edge_list("disconnected.txt"), std::nullopt));
    expect(holds<int64_t>(found->numerators(), {1, 1, 1, 1}));
    expect(holds<int64_t>(found->denominators(), {3, 3, 3, 3}));
    expect(found->distance_total() == 4);

    const auto path = read_dimacs<graph::Graph>("multigraph-path.dimacs");
    const auto weighted = value_of(workspace->solve(*path.graph, path.weights));
    // Node 1 is 3, 4 and 6 from the others, along the lightest parallel edge.
    expect(near(weighted->harmonic()[1], (1.0 / 3) + (1.0 / 4) + (1.0 / 6), 1e-15));
    expect(weighted->distance_total() == 62);
    expect(holds<int64_t>(weighted->numerators(), {3, 3, 3, 3}));
    expect(holds<int64_t>(weighted->denominators(), {19, 13, 13, 17}));
}

void closeness_gives_rusts_exact_ratios() {
    // The path 0-1-2 and a node 3 on its own, as in the Rust example.
    const std::array<uint32_t, 2> sources{0, 1};
    const std::array<uint32_t, 2> targets{1, 2};
    const auto path = value_of(graph::Graph::create(4, sources, targets));

    const auto found = value_of(network::ClosenessWorkspace::create()->solve(*path, std::nullopt));

    expect(holds<int64_t>(found->numerators(), {4, 2, 4, 0}));
    expect(holds<int64_t>(found->denominators(), {9, 3, 9, 1}));
    expect(holds<double>(found->harmonic(), {1.5, 2.0, 1.5, 0.0}));
}

void a_closeness_outside_int64_is_an_error() {
    // On a path of 16 nodes whose edges weigh 2^57 - 1, the largest the range rule allows,
    // node 1 is 1, 1, 2, ..., 14 edges from the others, so its closeness is 15 over 106
    // times the weight, which exceeds 2^63.
    std::vector<uint32_t> sources(15);
    std::ranges::iota(sources, 0);
    std::vector<uint32_t> targets(15);
    std::ranges::iota(targets, 1);
    const std::vector<int64_t> weights(15, (INT64_C(1) << 57U) - 1);
    const auto path = value_of(graph::Graph::create(16, sources, targets));

    expect(network::ClosenessWorkspace::create()->solve(*path, weights).err() == NetworkError::OutOfRange);
}

void betweenness_solves_the_cli_fixtures() {
    auto workspace = network::BetweennessWorkspace::create();
    const auto options = network::BetweennessOptions::defaults();

    const auto found = value_of(workspace->solve(*read_edge_list("cycle-with-pendant.txt"), std::nullopt, options));
    expect(holds<double>(found->per_node(), {2.5, 2, 2.5, 3.5, 7, 3.5, 0}));
    expect(found->maximum() == 7);

    const auto path = read_dimacs<graph::Graph>("multigraph-path.dimacs");
    const auto unweighted = value_of(workspace->solve(*path.graph, std::nullopt, options));
    expect(holds<double>(unweighted->per_node(), {0, 2, 2, 0}));
    expect(holds<double>(unweighted->per_edge(), {3, 4, 4, 0, 3}));
    // The heavy parallel edge 1-2 and the self-loop carry nothing.
    expect(holds<double>(value_of(workspace->solve(*path.graph, path.weights, options))->per_edge(), {3, 0, 4, 0, 3}));
}

/// Returns a chain of diamonds, with 2^diamonds shortest paths from end to end.
std::unique_ptr<graph::Graph> diamond_chain(uint32_t diamonds) {
    std::vector<uint32_t> sources;
    std::vector<uint32_t> targets;
    for (uint32_t diamond = 0; diamond < diamonds; ++diamond) {
        const uint32_t left = 3 * diamond;
        sources.insert(sources.end(), {left, left, left + 1, left + 2});
        targets.insert(targets.end(), {left + 1, left + 2, left + 3, left + 3});
    }
    return value_of(graph::Graph::create((3 * diamonds) + 1, sources, targets));
}

void a_path_count_overflow_is_its_own_error() {
    const auto chain = diamond_chain(129);
    auto workspace = network::BetweennessWorkspace::create();
    auto options = network::BetweennessOptions::defaults();

    expect(workspace->solve(*chain, std::nullopt, options).err() == NetworkError::PathCountOverflow);
    options.counting = network::Counting::Float;
    expect(value_of(workspace->solve(*chain, std::nullopt, options))->maximum() > 0);
}

void pagerank_solves_the_cli_fixture() {
    const auto pages = read_dimacs<graph::Digraph>("linked-pages.dimacs");
    auto options = network::PageRankOptions::defaults();
    options.alpha = 0.5;
    options.dangling = network::Dangling::Uniform;

    const auto found = value_of(network::PageRankWorkspace::create()->solve(*pages.graph, options, std::nullopt));

    expect(found->converged());
    const std::array<double, 5> exact{3.0 / 17, 4.0 / 17, 4.0 / 17, 3.0 / 17, 3.0 / 17};
    double error = 0;
    for (std::size_t node = 0; node < exact.size(); ++node) {
        error += std::abs(found->scores()[node] - exact[node]);
    }
    expect(error <= found->error_bound());
    expect(found->error_bound() == found->residual() / 0.5);
}

void an_unconverged_pagerank_is_a_result_with_its_residual() {
    const auto pages = read_dimacs<graph::Digraph>("linked-pages.dimacs");
    auto options = network::PageRankOptions::defaults();
    options.max_iterations = 2;

    const auto found = value_of(network::PageRankWorkspace::create()->solve(*pages.graph, options, std::nullopt));

    expect(!found->converged());
    expect(found->iterations() == 2);
    expect(found->residual() > 5 * 1e-12);
    expect(near(found->error_bound(), found->residual() / 0.15, 1e-12));
}

void pagerank_personalises_and_refuses_what_rust_refuses() {
    const auto pages = read_dimacs<graph::Digraph>("linked-pages.dimacs");
    auto workspace = network::PageRankWorkspace::create();
    auto options = network::PageRankOptions::defaults();

    const auto uniform = value_of(workspace->solve(*pages.graph, options, std::nullopt));
    const std::vector<double> weights{0, 0, 0, 1, 0};
    const auto personalised = value_of(workspace->solve(*pages.graph, options, weights));
    expect(personalised->scores()[3] > uniform->scores()[3]);

    const std::vector<double> too_few{0.5, 0.5};
    expect(workspace->solve(*pages.graph, options, too_few).err() == NetworkError::InvalidOption);
    options.alpha = 1;
    expect(workspace->solve(*pages.graph, options, std::nullopt).err() == NetworkError::InvalidOption);
}

void eigenvector_solves_the_cli_fixture() {
    auto workspace = network::EigenvectorWorkspace::create();
    const auto options = network::EigenvectorOptions::defaults();

    const auto found = value_of(workspace->solve(*read_edge_list("star.txt"), options));

    expect(found->converged());
    const double leaf = 1 / std::sqrt(6.0);
    const std::array<double, 4> exact{std::numbers::sqrt2 / 2, leaf, leaf, leaf};
    for (std::size_t node = 0; node < exact.size(); ++node) {
        expect(near(found->scores()[node], exact[node]));
    }
    expect(near(found->eigenvalue(), std::numbers::sqrt3));
    expect(workspace->solve(*read_edge_list("disconnected.txt"), options).err() == NetworkError::Disconnected);
}

void katz_solves_the_cli_fixture() {
    const auto star = read_edge_list("star.txt");
    auto workspace = network::KatzWorkspace::create();
    auto options = network::KatzOptions::defaults();
    options.alpha = 0.5;
    options.beta = 2;

    const auto found = value_of(workspace->solve(*star, options));

    const std::array<double, 4> exact{20, 12, 12, 12};
    for (std::size_t node = 0; node < exact.size(); ++node) {
        expect(near(found->scores()[node], exact[node]));
    }
    expect(!found->error_bound());
    options.alpha = 0.6;
    options.beta = 1;
    expect(workspace->solve(*star, options).err() == NetworkError::NotConverged);
    options.alpha = -0.5;
    expect(workspace->solve(*star, options).err() == NetworkError::InvalidOption);
}

void hits_solves_the_cli_fixture() {
    const auto path = read_dimacs<graph::Graph>("multigraph-path.dimacs");
    auto workspace = network::HitsWorkspace::create();
    const auto options = network::HitsOptions::defaults();

    const auto found = value_of(workspace->solve(*path.graph, options));

    const auto hubs = as_vector(found->hubs());
    expect(near(std::accumulate(hubs.begin(), hubs.end(), 0.0), 1, 1e-12));
    for (std::size_t node = 0; node < hubs.size(); ++node) {
        expect(near(hubs[node], found->authorities()[node]));
    }
    expect(workspace->solve(*read_edge_list("star.txt"), options).err() == NetworkError::NotUnique);
}

void communities_solve_the_cli_fixture() {
    const auto triangles = read_edge_list("two-triangles.txt");
    const std::vector<std::size_t> halves{0, 0, 0, 1, 1, 1};

    // m = 7 and each triangle's degrees sum to 7, so the modularity is
    // (4·7·6 − 2·49) / (4·49) = 70/196.
    const auto louvain = value_of(
        network::LouvainWorkspace::create()->solve(*triangles, std::nullopt, network::LouvainOptions::defaults()));
    expect(holds(louvain->labels(), halves) && equals(louvain->quality(), 5, 14));
    const auto leiden = value_of(
        network::LeidenWorkspace::create()->solve(*triangles, std::nullopt, network::LeidenOptions::defaults()));
    expect(holds(leiden->labels(), halves) && equals(leiden->quality(), 5, 14));
}

void louvain_takes_a_resolution_and_a_seed() {
    const auto triangles = read_edge_list("two-triangles.txt");
    auto workspace = network::LouvainWorkspace::create();

    // q·4m·ΣLc − p·Σdc² over q·4m² with p/q = 1/2: (2·4·7·6 − 2·49) / (2·4·49).
    const auto found = value_of(
        workspace->solve(*triangles, std::nullopt, {.resolution = {.numerator = 1, .denominator = 2}, .seed = 3}));
    expect(holds(found->labels(), std::vector<std::size_t>{0, 0, 0, 1, 1, 1}));
    expect(equals(found->quality(), 17, 28));
    expect(workspace->solve(*triangles, std::nullopt, {.resolution = {.numerator = -1, .denominator = 2}, .seed = 0})
               .err() == NetworkError::InvalidOption);
    expect(workspace->solve(*triangles, std::nullopt, {.resolution = {.numerator = 1, .denominator = 0}, .seed = 0})
               .err() == NetworkError::InvalidOption);
}

void leiden_takes_cpm_a_resolution_and_a_seed() {
    const auto triangles = read_edge_list("two-triangles.txt");

    // q·ΣLc − p·Σ nc(nc − 1)/2 over q with p/q = 1/2: each triangle holds 3 edges and 3
    // pairs, so (2·6 − 6) / 2.
    const auto found = value_of(network::LeidenWorkspace::create()->solve(
        *triangles, std::nullopt,
        {.objective = network::Objective::Cpm, .resolution = {.numerator = 1, .denominator = 2}, .seed = 3}));
    expect(holds(found->labels(), std::vector<std::size_t>{0, 0, 0, 1, 1, 1}));
    expect(equals(found->quality(), 3, 1));
}

void one_graph_and_one_digraph_serve_several_measures() {
    const auto cycle = read_edge_list("cycle-with-pendant.txt");
    const auto pages = read_dimacs<graph::Digraph>("linked-pages.dimacs");
    // One workspace ranks both, reusing its buffers.
    auto ranking = network::PageRankWorkspace::create();
    const auto ranking_options = network::PageRankOptions::defaults();

    expect(value_of(network::DiameterWorkspace::create()->solve(*cycle, std::nullopt))->length() == 4);
    const auto betweenness = value_of(
        network::BetweennessWorkspace::create()->solve(*cycle, std::nullopt, network::BetweennessOptions::defaults()));
    expect(betweenness->maximum() == 7);
    expect(value_of(ranking->solve(*cycle, ranking_options, std::nullopt))->converged());
    expect(value_of(network::EigenvectorWorkspace::create()->solve(*cycle, network::EigenvectorOptions::defaults()))
               ->converged());
    expect(
        value_of(network::LouvainWorkspace::create()->solve(*cycle, std::nullopt, network::LouvainOptions::defaults()))
            ->labels()
            .size() == 7);

    expect(value_of(network::ClosenessWorkspace::create()->solve(*pages.graph, std::nullopt))->numerators()[4] > 0);
    const auto ranked = value_of(ranking->solve(*pages.graph, ranking_options, std::nullopt));
    expect(ranked->converged() && ranked->scores().size() == 5);
    expect(value_of(network::KatzWorkspace::create()->solve(*pages.graph, network::KatzOptions::defaults()))
               ->scores()
               .size() == 5);
    expect(value_of(network::HitsWorkspace::create()->solve(*pages.graph, network::HitsOptions::defaults()))
               ->iterations() > 0);
    expect(cycle->node_count() == 7 && cycle->edge_count() == 7);
    expect(pages.graph->node_count() == 5 && pages.graph->edge_count() == 8);
}

void the_documented_shared_graph_example() {
    // A four-cycle 0-1-2-3 with the chord 0-2, built once.
    const std::array<uint32_t, 5> sources{0, 1, 2, 3, 0};
    const std::array<uint32_t, 5> targets{1, 2, 3, 0, 2};
    const auto square = value_of(graph::Graph::create(4, sources, targets));

    expect(value_of(network::DiameterWorkspace::create()->solve(*square, std::nullopt))->length() == 2);
    const auto closeness = value_of(network::ClosenessWorkspace::create()->solve(*square, std::nullopt));
    expect(holds<int64_t>(closeness->numerators(), {1, 3, 1, 3}));
    expect(holds<int64_t>(closeness->denominators(), {1, 4, 1, 4}));

    auto ranking = network::PageRankWorkspace::create();
    auto options = network::PageRankOptions::defaults();
    const auto ranked = value_of(ranking->solve(*square, options, std::nullopt));
    expect(ranked->converged() && ranked->iterations() == 44);
    options.max_iterations = 3;
    const auto stopped = value_of(ranking->solve(*square, options, std::nullopt));
    expect(!stopped->converged() && stopped->iterations() == 3);
    expect(stopped->residual() > ranked->residual());
}

void the_documented_multigraph_semantics() {
    // A path 0-1-2 whose edge 1-2 is doubled, with a self-loop on node 2.
    const std::array<uint32_t, 4> sources{0, 1, 1, 2};
    const std::array<uint32_t, 4> targets{1, 2, 2, 2};
    const std::vector<int64_t> weights{1, 4, 2, 3};
    const auto multigraph = value_of(graph::Graph::create(3, sources, targets));

    // Distances take the lighter parallel edge and ignore the self-loop.
    const auto eccentricities = value_of(network::EccentricityWorkspace::create()->solve(*multigraph, weights));
    expect(holds<uint64_t>(eccentricities->per_node(), {3, 2, 3}));
    // PageRank counts every link, so the doubled edge and the self-loop raise node 2
    // above node 0, its equal on the simple path.
    const auto scores = as_vector(value_of(network::PageRankWorkspace::create()->solve(
                                               *multigraph, network::PageRankOptions::defaults(), std::nullopt))
                                      ->scores());
    expect(scores[2] > scores[0] + 0.2);
    // At resolution 2, modularity takes the simple path without weights, whose nodes end
    // apart, and adds up every weight with them: W = 10, node 2's degree is 4 + 2 + 2·3,
    // and its self-loop lies inside its community, so 4/10 − 2((8/20)² + (12/20)²).
    auto communities = network::LouvainWorkspace::create();
    const network::LouvainOptions options{.resolution = {.numerator = 2, .denominator = 1}, .seed = 0};
    const auto simple = value_of(communities->solve(*multigraph, std::nullopt, options));
    const auto weighted = value_of(communities->solve(*multigraph, weights, options));
    expect(holds(simple->labels(), std::vector<std::size_t>{0, 1, 2}) && equals(simple->quality(), -3, 4));
    expect(holds(weighted->labels(), std::vector<std::size_t>{0, 0, 1}) && equals(weighted->quality(), -16, 25));
}

void network_panics_are_returned_as_errors() {
    const auto star = read_edge_list("star.txt");
    auto workspace = network::KatzWorkspace::create();

    campion_test_panic_on_next_call();
    expect(workspace->solve(*star, network::KatzOptions::defaults()).err() == NetworkError::Panic);

    expect(value_of(workspace->solve(*star, network::KatzOptions::defaults()))->scores().size() == 4);
}

} // namespace

int main() try {
    diameter_solves_the_cli_fixtures();
    a_graph_without_a_diameter_is_an_error();
    eccentricity_solves_the_cli_fixtures();
    closeness_solves_the_cli_fixtures();
    closeness_gives_rusts_exact_ratios();
    a_closeness_outside_int64_is_an_error();
    betweenness_solves_the_cli_fixtures();
    a_path_count_overflow_is_its_own_error();
    pagerank_solves_the_cli_fixture();
    an_unconverged_pagerank_is_a_result_with_its_residual();
    pagerank_personalises_and_refuses_what_rust_refuses();
    eigenvector_solves_the_cli_fixture();
    katz_solves_the_cli_fixture();
    hits_solves_the_cli_fixture();
    communities_solve_the_cli_fixture();
    louvain_takes_a_resolution_and_a_seed();
    leiden_takes_cpm_a_resolution_and_a_seed();
    one_graph_and_one_digraph_serve_several_measures();
    the_documented_shared_graph_example();
    the_documented_multigraph_semantics();
    network_panics_are_returned_as_errors();

    return failures == 0 ? EXIT_SUCCESS : EXIT_FAILURE;
} catch (const std::exception &error) {
    std::cerr << error.what() << '\n';
    return EXIT_FAILURE;
}
