#include <campion/graph/Digraph.hpp>
#include <campion/graph/ForestError.hpp>
#include <campion/graph/Graph.hpp>
#include <campion/path_search/ContractionHierarchy.hpp>
#include <campion/path_search/CycleStatus.hpp>
#include <campion/path_search/Float64AllPairsOutcome.hpp>
#include <campion/path_search/Float64DijkstraWorkspace.hpp>
#include <campion/path_search/Float64LongestPathsOutcome.hpp>
#include <campion/path_search/Float64ShortestPathsOutcome.hpp>
#include <campion/path_search/Int64AllPairsOutcome.hpp>
#include <campion/path_search/Int64DijkstraWorkspace.hpp>
#include <campion/path_search/Int64LongestPathsOutcome.hpp>
#include <campion/path_search/Int64ShortestPathsOutcome.hpp>
#include <campion/path_search/MeanCycleOutcome.hpp>
#include <campion/path_search/PathError.hpp>
#include <campion/path_search/PathStatus.hpp>
#include <campion/path_search/QueryStatus.hpp>
#include <campion/path_search/QueryWorkspace.hpp>
#include <campion/path_search/RatioCycleOutcome.hpp>
#include <campion/path_search/free_functions.hpp>

#include "check.hpp"
#include "dimacs.hpp"

#include <algorithm>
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
namespace path_search = campion::path_search;
using graph::INF;
using path_search::CycleStatus;
using path_search::PathError;
using path_search::PathStatus;
using path_search::QueryStatus;

constexpr double infinity = std::numeric_limits<double>::infinity();
constexpr double not_a_number = std::numeric_limits<double>::quiet_NaN();

template <typename T> std::vector<T> as_vector(campion::diplomat::span<const T> values) {
    return std::vector<T>(values.begin(), values.end());
}

template <typename T> bool holds(campion::diplomat::span<const T> actual, const std::vector<T> &expected) {
    return as_vector(actual) == expected;
}

/// A fixture of `crates/campion-path-search/tests/fixtures`, as a digraph and its weights.
struct Fixture {
    std::unique_ptr<graph::Digraph> network;
    std::vector<int64_t> weights;
};

Fixture read_fixture(const std::string &name) {
    EdgeList edges = read_edges(CAMPION_PATH_SEARCH_FIXTURES "/" + name + ".dimacs");
    return {
        .network = value_of(graph::Digraph::create(edges.node_count, edges.sources, edges.targets)),
        .weights = edges.costs,
    };
}

/// A DIMACS `p sp` or `p ratio` fixture of `crates/campion-path-search/tests/fixtures`, as
/// a digraph and its arcs, with a time of 1 for each arc of a `p sp` fixture.
struct CycleFixture {
    std::unique_ptr<graph::Digraph> network;
    std::vector<uint32_t> sources;
    std::vector<uint32_t> targets;
    std::vector<int64_t> weights;
    std::vector<int64_t> times;
};

CycleFixture read_cycle_fixture(const std::string &name) {
    std::ifstream file(CAMPION_PATH_SEARCH_FIXTURES "/" + name + ".dimacs");
    expect(file.is_open());
    uint32_t node_count = 0;
    CycleFixture fixture;
    for (std::string line; std::getline(file, line);) {
        std::istringstream tokens(line);
        std::string keyword;
        tokens >> keyword;
        if (keyword == "p") {
            std::string format;
            tokens >> format >> node_count;
        } else if (keyword == "a") {
            uint32_t source = 0;
            uint32_t target = 0;
            int64_t weight = 0;
            int64_t time = 1;
            tokens >> source >> target >> weight >> time;
            fixture.sources.push_back(source - 1);
            fixture.targets.push_back(target - 1);
            fixture.weights.push_back(weight);
            fixture.times.push_back(time);
        }
    }
    fixture.network = value_of(graph::Digraph::create(node_count, fixture.sources, fixture.targets));
    return fixture;
}

/// Whether every arc of `fixture` from u to v of weight w and time t has
/// potentials[v] <= potentials[u] + time * w - weight * t, so that no cycle has a lower
/// ratio than weight / time.
bool potentials_prove(campion::diplomat::span<const int64_t> potentials, const CycleFixture &fixture, int64_t weight,
                      int64_t time) {
    if (potentials.size() != fixture.network->node_count()) {
        return false;
    }
    for (size_t edge = 0; edge < fixture.weights.size(); ++edge) {
        const int64_t reduced = (time * fixture.weights[edge]) - (weight * fixture.times[edge]);
        if (potentials[fixture.targets[edge]] > potentials[fixture.sources[edge]] + reduced) {
            return false;
        }
    }
    return true;
}

/// Whether `order` holds every node of `fixture` once, with every arc from an earlier node
/// to a later one.
bool is_topological(campion::diplomat::span<const uint32_t> order, const CycleFixture &fixture) {
    const uint32_t node_count = fixture.network->node_count();
    if (order.size() != node_count) {
        return false;
    }
    std::vector<uint32_t> positions(node_count, node_count);
    for (uint32_t position = 0; position < node_count; ++position) {
        if (order[position] >= node_count || positions[order[position]] != node_count) {
            return false;
        }
        positions[order[position]] = position;
    }
    for (size_t edge = 0; edge < fixture.sources.size(); ++edge) {
        if (positions[fixture.sources[edge]] >= positions[fixture.targets[edge]]) {
            return false;
        }
    }
    return true;
}

std::unique_ptr<graph::Digraph> digraph(uint32_t node_count, const std::vector<uint32_t> &sources,
                                        const std::vector<uint32_t> &targets) {
    return value_of(graph::Digraph::create(node_count, sources, targets));
}

std::unique_ptr<graph::Graph> undirected(uint32_t node_count, const std::vector<uint32_t> &sources,
                                         const std::vector<uint32_t> &targets) {
    return value_of(graph::Graph::create(node_count, sources, targets));
}

std::vector<uint32_t> sorted(campion::diplomat::span<const uint32_t> edges) {
    auto values = as_vector(edges);
    std::ranges::sort(values);
    return values;
}

void dijkstra_solves_the_cli_fixture() {
    const auto tiny = read_fixture("tiny-sp");
    auto workspace = path_search::Int64DijkstraWorkspace::create();
    expect(workspace->distances().empty());

    // The command-line tests `shortest_paths_start_from_the_first_node_by_default` and
    // `a_source_counts_nodes_from_one` expect the same distances.
    value_of(workspace->shortest_paths(*tiny.network, tiny.weights, 0));
    expect(holds<int64_t>(workspace->distances(), {0, 2, 3, INF}));
    expect(holds<int64_t>(workspace->parents(), {-1, 0, 3, -1}));
    value_of(workspace->shortest_paths(*tiny.network, tiny.weights, 2));
    expect(holds<int64_t>(workspace->distances(), {0, 2, 0, INF}));
    expect(holds<int64_t>(workspace->parents(), {4, 0, -1, -1}));

    auto doubles = path_search::Float64DijkstraWorkspace::create();
    value_of(doubles->shortest_paths(*tiny.network, as_doubles(tiny.weights), 0));
    expect(holds<double>(doubles->distances(), {0.0, 2.0, 3.0, infinity}));
}

void dijkstra_runs_a_graph_either_way() {
    // The direct edge to node 2 is heavier than the way through node 1.
    const auto network = undirected(3, {0, 0, 1}, {2, 1, 2});
    const std::array<int64_t, 3> weights{10, 1, 1};
    auto workspace = path_search::Int64DijkstraWorkspace::create();

    value_of(workspace->shortest_paths(*network, weights, 2));

    expect(holds<int64_t>(workspace->distances(), {2, 1, 0}));
    expect(holds<int64_t>(workspace->parents(), {1, 2, -1}));
}

void dijkstra_refusals_keep_the_previous_result() {
    const auto tiny = read_fixture("tiny-sp");
    const auto negative = read_fixture("negative-sp");
    auto workspace = path_search::Int64DijkstraWorkspace::create();
    value_of(workspace->shortest_paths(*tiny.network, tiny.weights, 0));

    expect(workspace->shortest_paths(*negative.network, negative.weights, 0).err() == PathError::NegativeWeight);
    expect(workspace->shortest_paths(*tiny.network, tiny.weights, 4).err() == PathError::UnknownSource);
    const std::array<int64_t, 1> too_few{1};
    expect(workspace->shortest_paths(*tiny.network, too_few, 0).err() == PathError::WeightCount);
    const std::array<double, 5> not_a_weight{1.0, not_a_number, 1.0, 1.0, 1.0};
    auto doubles = path_search::Float64DijkstraWorkspace::create();
    expect(doubles->shortest_paths(*tiny.network, not_a_weight, 0).err() == PathError::InvalidWeight);
    // On four nodes k is 16, so 2^59 is refused.
    const std::array<int64_t, 5> too_heavy{1, 576'460'752'303'423'488, 1, 1, 1};
    expect(workspace->shortest_paths(*tiny.network, too_heavy, 0).err() == PathError::Overflow);

    expect(holds<int64_t>(workspace->distances(), {0, 2, 3, INF}));
    expect(holds<int64_t>(workspace->parents(), {-1, 0, 3, -1}));
}

void bellman_ford_solves_the_cli_fixtures() {
    // `bellman_ford_takes_negative_weights` expects these distances on the command line.
    const auto negative = read_fixture("negative-sp");
    const auto paths = value_of(path_search::bellman_ford(*negative.network, negative.weights, 0));
    expect(paths->status() == PathStatus::Optimal);
    expect(holds<int64_t>(paths->distances(), {0, -1, 1, INF}));
    expect(holds<int64_t>(paths->parents(), {-1, 2, 1, -1}));
    expect(paths->cycle_edges().empty());

    const auto doubles = value_of(path_search::bellman_ford(*negative.network, as_doubles(negative.weights), 0));
    expect(holds<double>(doubles->distances(), {0.0, -1.0, 1.0, infinity}));

    // `a_negative_cycle_is_infeasible` expects the cycle through nodes 2 and 3.
    const auto cyclic = read_fixture("negative-cycle-sp");
    const auto cycle = value_of(path_search::bellman_ford(*cyclic.network, cyclic.weights, 0));
    expect(cycle->status() == PathStatus::NegativeCycle);
    expect(cycle->cycle_start() == 1 || cycle->cycle_start() == 2);
    expect(sorted(cycle->cycle_edges()) == std::vector<uint32_t>{1, 2});
    expect(cycle->distances().empty() && cycle->parents().empty());
}

void bellman_ford_finds_a_negative_edge_of_a_graph() {
    // An undirected edge of negative weight is a cycle, there and back.
    const auto network = undirected(2, {0}, {1});
    const std::array<int64_t, 1> weights{-1};

    const auto outcome = value_of(path_search::bellman_ford(*network, weights, 0));

    expect(outcome->status() == PathStatus::NegativeCycle);
    expect(holds<uint32_t>(outcome->cycle_edges(), {0, 0}));
}

void rounding_that_fails_the_check_is_an_error() {
    // Node 1 falls from 0.1 to 0.09999999999999998 around a cycle of weight zero.
    const auto network = digraph(3, {0, 1, 2}, {1, 2, 1});
    const std::array<double, 3> weights{0.1, 0.4, -0.4};

    expect(path_search::bellman_ford(*network, weights, 0).err() == PathError::Rounding);
    expect(path_search::floyd_warshall(*network, weights).err() == PathError::Rounding);
    expect(path_search::johnson(*network, weights).err() == PathError::Rounding);
}

void dag_paths_solve_the_cli_fixture() {
    // `dag_paths_find_shortest_paths_by_default` and `the_longest_option_finds_longest_paths`
    // expect these distances and lengths on the command line.
    const auto dag = read_fixture("dag-sp");
    const auto shortest = value_of(path_search::dag_shortest_paths(*dag.network, dag.weights, 0));
    expect(shortest->status() == PathStatus::Optimal);
    expect(holds<int64_t>(shortest->distances(), {0, -1, 1, 0, INF}));
    expect(holds<int64_t>(shortest->parents(), {-1, 2, 1, 0, -1}));

    const auto longest = value_of(path_search::dag_longest_paths(*dag.network, dag.weights, 0));
    expect(longest->status() == PathStatus::Optimal);
    expect(holds<int64_t>(longest->lengths(), {0, 5, 1, 6, -INF}));
    expect(holds<int64_t>(longest->parents(), {-1, 3, 1, 0, -1}));

    const auto doubles = value_of(path_search::dag_longest_paths(*dag.network, as_doubles(dag.weights), 0));
    expect(holds<double>(doubles->lengths(), {0.0, 5.0, 1.0, 6.0, -infinity}));
}

void dag_paths_return_a_cycle() {
    // `a_cycle_is_infeasible_for_dag_paths` expects the fixture to have a cycle.
    const auto tiny = read_fixture("tiny-sp");
    const auto longest = value_of(path_search::dag_longest_paths(*tiny.network, tiny.weights, 0));
    expect(longest->status() == PathStatus::Cycle);
    expect(longest->lengths().empty());
    expect(longest->cycle_edges().size() >= 2);

    // An undirected edge of finite weight is a cycle of two edges, and an infinite one is absent.
    const auto network = undirected(2, {0}, {1});
    const std::array<int64_t, 1> finite{3};
    const auto cycle = value_of(path_search::dag_shortest_paths(*network, finite, 0));
    expect(cycle->status() == PathStatus::Cycle);
    expect(holds<uint32_t>(cycle->cycle_edges(), {0, 0}));
    const std::array<double, 1> absent{infinity};
    const auto paths = value_of(path_search::dag_shortest_paths(*network, absent, 0));
    expect(paths->status() == PathStatus::Optimal);
    expect(holds<double>(paths->distances(), {0.0, infinity}));
}

void all_pairs_solve_the_cli_fixtures() {
    // `all_pairs_print_the_distance_matrix_with_either_algorithm` expects this matrix.
    const std::vector<int64_t> distances{0, -1, 1, INF, INF, 0, INF, INF, INF, -2, 0, INF, 1, 0, 2, 0};
    const std::vector<int64_t> parents{-1, 2, 1, -1, -1, -1, -1, -1, -1, 2, -1, -1, 3, 2, 1, -1};
    const auto negative = read_fixture("negative-sp");
    const auto cyclic = read_fixture("negative-cycle-sp");
    const std::array solves{
        +[](const graph::Digraph &network, campion::diplomat::span<const int64_t> weights) {
            return path_search::floyd_warshall(network, weights);
        },
        +[](const graph::Digraph &network, campion::diplomat::span<const int64_t> weights) {
            return path_search::johnson(network, weights);
        },
    };
    for (const auto solve : solves) {
        const auto paths = value_of(solve(*negative.network, negative.weights));
        expect(paths->status() == PathStatus::Optimal);
        expect(holds<int64_t>(paths->distances(), distances));
        expect(holds<int64_t>(paths->parents(), parents));

        // `a_negative_cycle_is_infeasible_for_all_pairs` expects the cycle.
        const auto cycle = value_of(solve(*cyclic.network, cyclic.weights));
        expect(cycle->status() == PathStatus::NegativeCycle);
        expect(sorted(cycle->cycle_edges()) == std::vector<uint32_t>{1, 2});
    }

    const auto doubles = value_of(path_search::johnson(*negative.network, as_doubles(negative.weights)));
    expect(doubles->distances()[1] == -1.0 && doubles->distances()[3] == infinity);
}

void all_pairs_run_a_graph_either_way() {
    const auto network = undirected(3, {0, 1}, {1, 2});
    const std::array<int64_t, 2> weights{2, 3};
    const std::vector<int64_t> distances{0, 2, 5, 2, 0, 3, 5, 3, 0};

    expect(holds<int64_t>(value_of(path_search::floyd_warshall(*network, weights))->distances(), distances));
    expect(holds<int64_t>(value_of(path_search::johnson(*network, weights))->distances(), distances));
    // On three nodes the all-pairs rule accepts 2^55 - 1 and refuses 2^55.
    const std::array<int64_t, 2> heaviest{36'028'797'018'963'967, 1};
    expect(path_search::johnson(*network, heaviest).is_ok());
    const std::array<int64_t, 2> too_heavy{36'028'797'018'963'968, 1};
    expect(path_search::johnson(*network, too_heavy).err() == PathError::Overflow);
    expect(path_search::floyd_warshall(*network, too_heavy).err() == PathError::Overflow);
}

void a_hierarchy_answers_the_cli_queries() {
    const auto tiny = read_fixture("tiny-sp");
    const auto hierarchy = value_of(path_search::ContractionHierarchy::create(*tiny.network, tiny.weights));
    expect(hierarchy->node_count() == 4);
    auto workspace = path_search::QueryWorkspace::create();
    expect(workspace->distance() == INF && workspace->path().empty());

    // `the_hierarchy_prints_the_distance_and_the_edges_of_the_path` expects this answer.
    expect(value_of(workspace->query(*hierarchy, 0, 2)) == QueryStatus::Reached);
    expect(workspace->distance() == 3);
    expect(holds<uint32_t>(workspace->path(), {0, 3}));
    // So does `the_hierarchy_names_its_source_and_target_in_the_record`.
    expect(value_of(workspace->query(*hierarchy, 1, 0)) == QueryStatus::Reached);
    expect(workspace->distance() == 1);
    expect(holds<uint32_t>(workspace->path(), {3, 4}));

    // A refused query keeps the previous answer.
    expect(workspace->query(*hierarchy, 0, 4).err() == PathError::UnknownNode);
    expect(workspace->distance() == 1);
    expect(holds<uint32_t>(workspace->path(), {3, 4}));

    // `the_hierarchy_finds_the_last_node_unreachable_by_default` expects no path.
    expect(value_of(workspace->query(*hierarchy, 0, 3)) == QueryStatus::Unreachable);
    expect(workspace->distance() == INF && workspace->path().empty());
}

void a_hierarchy_built_once_answers_every_pair_as_dijkstra_does() {
    // A ring of 12 nodes with chords, both ways, with weights that vary.
    std::vector<uint32_t> sources;
    std::vector<uint32_t> targets;
    std::vector<int64_t> weights;
    constexpr uint32_t nodes = 12;
    for (uint32_t node = 0; node < nodes; ++node) {
        for (const uint32_t step : {1U, 5U}) {
            sources.push_back(node);
            targets.push_back((node + step) % nodes);
            weights.push_back(1 + (((node * 7) + (step * 3)) % 11));
        }
        sources.push_back((node + 1) % nodes);
        targets.push_back(node);
        weights.push_back(2 + (node % 4));
    }
    const auto network = digraph(nodes, sources, targets);
    const auto hierarchy = value_of(path_search::ContractionHierarchy::create(*network, weights));
    auto queries = path_search::QueryWorkspace::create();
    auto dijkstra = path_search::Int64DijkstraWorkspace::create();

    for (uint32_t source = 0; source < nodes; ++source) {
        value_of(dijkstra->shortest_paths(*network, weights, source));
        for (uint32_t target = 0; target < nodes; ++target) {
            expect(value_of(queries->query(*hierarchy, source, target)) == QueryStatus::Reached);
            expect(queries->distance() == dijkstra->distances()[target]);
            int64_t length = 0;
            uint32_t node = source;
            for (const uint32_t edge : queries->path()) {
                expect(sources[edge] == node);
                length += weights[edge];
                node = targets[edge];
            }
            expect(node == target && length == queries->distance());
        }
    }
}

void a_hierarchy_refuses_a_negative_weight() {
    const auto negative = read_fixture("negative-sp");
    expect(path_search::ContractionHierarchy::create(*negative.network, negative.weights).err() ==
           PathError::NegativeWeight);
    const std::array<int64_t, 1> too_few{1};
    expect(path_search::ContractionHierarchy::create(*negative.network, too_few).err() == PathError::WeightCount);
}

void min_mean_cycle_solves_the_cli_fixtures() {
    // `the_min_mean_cycle_prints_the_mean_to_six_digits_and_the_edges` expects the mean
    // -1/2 and the edges 1 and 2.
    const auto cyclic = read_cycle_fixture("negative-cycle-sp");
    const auto half = value_of(path_search::min_mean_cycle(*cyclic.network, cyclic.weights));
    expect(half->status() == CycleStatus::Optimal);
    expect(half->weight() == -1 && half->arcs() == 2);
    expect(half->cycle_start() == 1);
    expect(holds<uint32_t>(half->cycle_edges(), {1, 2}));
    expect(potentials_prove(half->potentials(), cyclic, half->weight(), half->arcs()));
    expect(half->order().empty());

    // `the_min_mean_cycle_records_six_digits` expects the mean 1 and the edges 0, 3 and 4.
    const auto tiny = read_cycle_fixture("tiny-sp");
    const auto one = value_of(path_search::min_mean_cycle(*tiny.network, tiny.weights));
    expect(one->status() == CycleStatus::Optimal);
    expect(one->weight() == 3 && one->arcs() == 3);
    expect(one->cycle_start() == 0);
    expect(holds<uint32_t>(one->cycle_edges(), {0, 3, 4}));
    expect(potentials_prove(one->potentials(), tiny, one->weight(), one->arcs()));
}

void min_ratio_cycle_solves_the_cli_fixture() {
    // `the_min_ratio_cycle_records_the_ratio_to_six_digits` expects the ratio 2/3, recorded
    // as 666667, and the edges 0 and 1.
    const auto tiny = read_cycle_fixture("tiny-ratio");
    const auto found = value_of(path_search::min_ratio_cycle(*tiny.network, tiny.weights, tiny.times));
    expect(found->status() == CycleStatus::Optimal);
    expect(found->weight() == 2 && found->time() == 3);
    expect(found->cycle_start() == 0);
    expect(holds<uint32_t>(found->cycle_edges(), {0, 1}));
    expect(potentials_prove(found->potentials(), tiny, found->weight(), found->time()));
    expect(found->order().empty());
}

void cycle_solvers_order_an_acyclic_digraph() {
    // `a_digraph_with_no_cycle_has_no_min_mean_cycle` and
    // `a_digraph_with_no_cycle_has_no_min_ratio_cycle` expect these to be infeasible.
    const auto dag = read_cycle_fixture("dag-sp");
    const auto mean = value_of(path_search::min_mean_cycle(*dag.network, dag.weights));
    expect(mean->status() == CycleStatus::Infeasible);
    expect(is_topological(mean->order(), dag));
    expect(mean->cycle_edges().empty() && mean->potentials().empty());

    const auto chain = read_cycle_fixture("dag-ratio");
    const auto ratio = value_of(path_search::min_ratio_cycle(*chain.network, chain.weights, chain.times));
    expect(ratio->status() == CycleStatus::Infeasible);
    expect(is_topological(ratio->order(), chain));
    expect(ratio->cycle_edges().empty() && ratio->potentials().empty());
}

void cycle_solvers_refuse_what_rust_refuses() {
    // `the_min_ratio_cycle_refuses_a_cycle_of_zero_total_time` expects this refusal.
    const auto instant = read_cycle_fixture("zero-time-ratio");
    expect(path_search::min_ratio_cycle(*instant.network, instant.weights, instant.times).err() ==
           PathError::ZeroTimeCycle);

    const auto tiny = read_cycle_fixture("tiny-ratio");
    const std::vector<int64_t> too_few{1};
    expect(path_search::min_ratio_cycle(*tiny.network, tiny.weights, too_few).err() == PathError::TimeCount);
    expect(path_search::min_ratio_cycle(*tiny.network, too_few, tiny.times).err() == PathError::WeightCount);
    const std::vector<int64_t> negative{2, 1, 0, 2, -1};
    expect(path_search::min_ratio_cycle(*tiny.network, tiny.weights, negative).err() == PathError::NegativeTime);
    expect(path_search::min_mean_cycle(*tiny.network, too_few).err() == PathError::WeightCount);
    // On two nodes the mean's range rule accepts 2^58 - 1 and refuses 2^58.
    const auto pair = digraph(2, {0, 1}, {1, 0});
    const std::array<int64_t, 2> heaviest{288'230'376'151'711'743, 1};
    expect(path_search::min_mean_cycle(*pair, heaviest).is_ok());
    const std::array<int64_t, 2> too_heavy{288'230'376'151'711'744, 1};
    expect(path_search::min_mean_cycle(*pair, too_heavy).err() == PathError::Overflow);
}

void panic_is_returned_as_an_error() {
    const auto tiny = read_fixture("tiny-sp");
    auto workspace = path_search::Int64DijkstraWorkspace::create();

    campion_test_panic_on_next_call();
    expect(workspace->shortest_paths(*tiny.network, tiny.weights, 0).err() == PathError::Panic);
    campion_test_panic_on_next_call();
    expect(path_search::johnson(*tiny.network, tiny.weights).err() == PathError::Panic);
    campion_test_panic_on_next_call();
    expect(path_search::ContractionHierarchy::create(*tiny.network, tiny.weights).err() == PathError::Panic);
    campion_test_panic_on_next_call();
    expect(path_search::min_mean_cycle(*tiny.network, tiny.weights).err() == PathError::Panic);

    value_of(workspace->shortest_paths(*tiny.network, tiny.weights, 0));
    expect(holds<int64_t>(workspace->distances(), {0, 2, 3, INF}));
}

} // namespace

int main() try {
    dijkstra_solves_the_cli_fixture();
    dijkstra_runs_a_graph_either_way();
    dijkstra_refusals_keep_the_previous_result();
    bellman_ford_solves_the_cli_fixtures();
    bellman_ford_finds_a_negative_edge_of_a_graph();
    rounding_that_fails_the_check_is_an_error();
    dag_paths_solve_the_cli_fixture();
    dag_paths_return_a_cycle();
    all_pairs_solve_the_cli_fixtures();
    all_pairs_run_a_graph_either_way();
    a_hierarchy_answers_the_cli_queries();
    a_hierarchy_built_once_answers_every_pair_as_dijkstra_does();
    a_hierarchy_refuses_a_negative_weight();
    min_mean_cycle_solves_the_cli_fixtures();
    min_ratio_cycle_solves_the_cli_fixture();
    cycle_solvers_order_an_acyclic_digraph();
    cycle_solvers_refuse_what_rust_refuses();
    panic_is_returned_as_an_error();

    return failures == 0 ? EXIT_SUCCESS : EXIT_FAILURE;
} catch (const std::exception &error) {
    std::cerr << error.what() << '\n';
    return EXIT_FAILURE;
}
