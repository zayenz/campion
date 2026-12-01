#include <campion/graph/AssignmentError.hpp>
#include <campion/graph/AssignmentStatus.hpp>
#include <campion/graph/Float64AssignmentOutcome.hpp>
#include <campion/graph/Float64Duals.hpp>
#include <campion/graph/Float64PerfectMatchingOutcome.hpp>
#include <campion/graph/Float64WeightedMatchingWorkspace.hpp>
#include <campion/graph/GeneralMatchingWorkspace.hpp>
#include <campion/graph/Graph.hpp>
#include <campion/graph/Int64AssignmentOutcome.hpp>
#include <campion/graph/Int64Duals.hpp>
#include <campion/graph/Int64PerfectMatchingOutcome.hpp>
#include <campion/graph/Int64WeightedMatchingWorkspace.hpp>
#include <campion/graph/MatchingError.hpp>
#include <campion/graph/MatchingWorkspace.hpp>
#include <campion/graph/PerfectMatchingStatus.hpp>
#include <campion/graph/SidesError.hpp>
#include <campion/graph/WeightError.hpp>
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
#include <optional>
#include <string>
#include <type_traits>
#include <vector>

// Only this test's build has this function: see `panic_injection` in src/lib.rs.
extern "C" void campion_test_panic_on_next_call();

namespace {

namespace graph = campion::graph;
using graph::AssignmentError;
using graph::AssignmentStatus;
using graph::PerfectMatchingStatus;
using graph::SidesError;
using graph::WeightError;

constexpr double infinity = std::numeric_limits<double>::infinity();
constexpr double not_a_number = std::numeric_limits<double>::quiet_NaN();
constexpr int64_t lowest = std::numeric_limits<int64_t>::min();

// The largest magnitudes accepted where 16, 32 and 64 times the magnitude must stay
// finite: 2^59 - 1, 2^58 - 1 and 2^57 - 1.
constexpr int64_t largest_sixteenth = graph::INF / 16;
constexpr int64_t largest_thirty_second = graph::INF / 32;
constexpr int64_t largest_sixty_fourth = graph::INF / 64;

template <typename T> bool holds(campion::diplomat::span<const T> actual, const std::vector<T> &expected) {
    return std::vector<T>(actual.begin(), actual.end()) == expected;
}

std::unique_ptr<graph::Graph> build(const EdgeList &edges) {
    return value_of(graph::Graph::create(edges.node_count, edges.sources, edges.targets));
}

/// A graph of the finite edges of a fixture, with the file's id of each, as the
/// command line reads it for an unweighted matching.
struct FiniteGraph {
    std::unique_ptr<graph::Graph> graph;
    std::vector<uint32_t> file_ids;
};

FiniteGraph read_finite_graph(const std::string &path) {
    const auto edges = read_edges(path);
    EdgeList finite;
    finite.node_count = edges.node_count;
    std::vector<uint32_t> file_ids;
    for (uint32_t edge = 0; edge < edges.costs.size(); ++edge) {
        if (edges.costs[edge] != graph::INF) {
            finite.sources.push_back(edges.sources[edge]);
            finite.targets.push_back(edges.targets[edge]);
            file_ids.push_back(edge);
        }
    }
    return {.graph = build(finite), .file_ids = file_ids};
}

std::vector<uint32_t> file_ids_of(campion::diplomat::span<const uint32_t> edges, const FiniteGraph &finite) {
    std::vector<uint32_t> ids;
    for (const uint32_t edge : edges) {
        ids.push_back(finite.file_ids[edge]);
    }
    return ids;
}

/// One edge between nodes 0 and 1, among `node_count` nodes.
std::unique_ptr<graph::Graph> single_edge(uint32_t node_count) {
    const std::array<uint32_t, 1> sources{0};
    const std::array<uint32_t, 1> targets{1};
    return value_of(graph::Graph::create(node_count, sources, targets));
}

void bipartite_matching_solves_the_cli_fixture() {
    const auto path = read_finite_graph(CAMPION_GRAPH_FIXTURES "/tiny-bipartite.dimacs");
    const std::array<bool, 4> is_right{false, true, false, true};
    auto workspace = graph::MatchingWorkspace::create();

    expect(workspace->edges().empty());
    expect(workspace->maximum_bipartite_matching(*path.graph, is_right).is_ok());

    // The command-line test of this fixture expects the same edges, which it reads
    // without the infinite edge and reports by the file's ids.
    expect(file_ids_of(workspace->edges(), path) == std::vector<uint32_t>{0, 2});
    expect(holds<int64_t>(workspace->mates(), {0, 1, 4, 5}));
    expect(workspace->cover().size() == 2);
}

void bipartite_workspace_is_reused() {
    auto workspace = graph::MatchingWorkspace::create();

    // Both left nodes want right node 2, and only node 1 has another choice.
    const std::array<uint32_t, 3> sources{0, 1, 1};
    const std::array<uint32_t, 3> targets{2, 2, 3};
    const auto contested = value_of(graph::Graph::create(5, sources, targets));
    const std::array<bool, 5> is_right{false, false, true, true, true};
    expect(workspace->maximum_bipartite_matching(*contested, is_right).is_ok());
    expect(holds<uint32_t>(workspace->edges(), {0, 2}));
    expect(holds<int64_t>(workspace->mates(), {0, 4, 1, 5, -1}));
    expect(holds<uint32_t>(workspace->cover(), {0, 1}));

    // A refused split leaves the previous result in place.
    const std::array<bool, 4> too_few{false, false, true, true};
    const std::array<bool, 5> one_side{false, false, false, true, true};
    expect(workspace->maximum_bipartite_matching(*contested, too_few).err() == SidesError::FlagCount);
    expect(workspace->maximum_bipartite_matching(*contested, one_side).err() == SidesError::EdgeInsideSide);
    expect(holds<uint32_t>(workspace->edges(), {0, 2}));

    // A self-loop is inert: it puts no edge inside a side and needs no covering.
    const std::array<uint32_t, 1> loop{0};
    const auto looped = value_of(graph::Graph::create(1, loop, loop));
    const std::array<bool, 1> left{false};
    expect(workspace->maximum_bipartite_matching(*looped, left).is_ok());
    expect(workspace->edges().empty());
    expect(workspace->cover().empty());
    expect(holds<int64_t>(workspace->mates(), {-1}));
}

void bipartite_panic_is_returned_as_an_error() {
    const auto edge = single_edge(2);
    const std::array<bool, 2> is_right{false, true};
    auto workspace = graph::MatchingWorkspace::create();

    campion_test_panic_on_next_call();
    expect(workspace->maximum_bipartite_matching(*edge, is_right).err() == SidesError::Panic);

    expect(workspace->maximum_bipartite_matching(*edge, is_right).is_ok());
    expect(holds<uint32_t>(workspace->edges(), {0}));
}

void general_matching_solves_the_cli_fixture_and_is_reused() {
    const auto blossom = read_finite_graph(CAMPION_GRAPH_FIXTURES "/tiny-blossom.dimacs");
    auto workspace = graph::GeneralMatchingWorkspace::create();

    expect(workspace->maximum_matching(*blossom.graph).is_ok());

    // The command-line test of this fixture expects the same edges.
    expect(file_ids_of(workspace->edges(), blossom) == std::vector<uint32_t>{3, 5, 6});
    expect(workspace->barrier().empty());
    expect(std::ranges::find(workspace->mates(), -1) == workspace->mates().end());

    // Node 1 is the only neighbour of nodes 0, 2 and 3.
    const std::array<uint32_t, 3> sources{1, 1, 1};
    const std::array<uint32_t, 3> targets{0, 2, 3};
    const auto star = value_of(graph::Graph::create(4, sources, targets));
    expect(workspace->maximum_matching(*star).is_ok());
    expect(workspace->edges().size() == 1);
    expect(holds<uint32_t>(workspace->barrier(), {1}));
    expect(std::ranges::count(workspace->mates(), -1) == 2);
}

void general_matching_panic_is_returned_as_an_error() {
    const auto edge = single_edge(2);
    auto workspace = graph::GeneralMatchingWorkspace::create();

    campion_test_panic_on_next_call();
    expect(workspace->maximum_matching(*edge).err() == graph::MatchingError::Panic);

    expect(workspace->maximum_matching(*edge).is_ok());
    expect(holds<uint32_t>(workspace->edges(), {0}));
}

void assignment_solves_the_cli_fixtures(const auto &convert) {
    const std::string path = CAMPION_GRAPH_FIXTURES "/tiny-asn.dimacs";
    const auto edges = read_edges(path);
    const auto bipartite = build(edges);
    std::array<bool, 4> is_right{true, true, true, true};
    expect(edges.node_count == is_right.size());
    for (const uint32_t node : read_left_nodes(path)) {
        is_right[node] = false;
    }

    const auto found = value_of(graph::minimum_assignment(*bipartite, is_right, convert(edges.costs)));

    // The command-line test of this fixture expects the same edges and cost.
    expect(found->status() == AssignmentStatus::Optimal);
    expect(holds<uint32_t>(found->edges(), {0, 1}));
    expect(found->cost() == 3);
    expect(found->potentials().size() == 4);
    // The initialisation solves this fixture, so no search runs.
    expect(found->scans() == 0);
    expect(found->violator().empty());

    // The command-line test of this fixture reports it infeasible. Node 0 has only
    // a forbidden edge.
    const std::string infeasible_path = CAMPION_CLI_FIXTURES "/infeasible-asn.dimacs";
    const auto infeasible_edges = read_edges(infeasible_path);
    const auto infeasible = build(infeasible_edges);
    const std::array<bool, 4> two_left{false, false, true, true};
    const auto violated = value_of(graph::minimum_assignment(*infeasible, two_left, convert(infeasible_edges.costs)));
    expect(violated->status() == AssignmentStatus::Infeasible);
    expect(holds<uint32_t>(violated->violator(), {0}));
    expect(violated->edges().empty());
}

void assignment_solves_the_cli_fixtures() {
    assignment_solves_the_cli_fixtures([](const std::vector<int64_t> &costs) { return costs; });
    assignment_solves_the_cli_fixtures(as_doubles);

    // The command-line test of this fixture reports an overflow, which only
    // `int64_t` reaches.
    const auto overflow_edges = read_edges(CAMPION_CLI_FIXTURES "/overflow-asn.dimacs");
    const auto overflow = build(overflow_edges);
    const std::array<bool, 2> one_left{false, true};
    expect(graph::minimum_assignment(*overflow, one_left, overflow_edges.costs).err() == AssignmentError::Overflow);
}

void assignment_refusals_are_typed() {
    // Node 0 on the left, nodes 1 and 2 on the right.
    const std::array<uint32_t, 2> sources{0, 0};
    const std::array<uint32_t, 2> targets{1, 2};
    const auto fan = value_of(graph::Graph::create(3, sources, targets));
    const std::array<bool, 3> is_right{false, true, true};
    const std::array<int64_t, 2> costs{1, 1};

    const std::array<int64_t, 1> too_few{1};
    expect(graph::minimum_assignment(*fan, is_right, too_few).err() == AssignmentError::CostCount);
    const std::array<double, 2> nan_cost{not_a_number, 1.0};
    expect(graph::minimum_assignment(*fan, is_right, nan_cost).err() == AssignmentError::InvalidCost);
    const std::array<double, 2> negative_infinity{-infinity, 1.0};
    expect(graph::minimum_assignment(*fan, is_right, negative_infinity).err() == AssignmentError::InvalidCost);
    const std::array<bool, 2> too_few_flags{false, true};
    expect(graph::minimum_assignment(*fan, too_few_flags, costs).err() == AssignmentError::FlagCount);
    const std::array<bool, 3> one_side{false, false, true};
    expect(graph::minimum_assignment(*fan, one_side, costs).err() == AssignmentError::EdgeInsideSide);
    // The sides are checked before the costs, and an infinite edge still has a side.
    expect(graph::minimum_assignment(*fan, one_side, too_few).err() == AssignmentError::EdgeInsideSide);
    const std::array<int64_t, 2> forbidden{graph::INF, 1};
    expect(graph::minimum_assignment(*fan, one_side, forbidden).err() == AssignmentError::EdgeInsideSide);

    // An invalid cost is refused on a self-loop too.
    const std::array<uint32_t, 2> loop_sources{0, 1};
    const std::array<uint32_t, 2> loop_targets{1, 1};
    const auto looped = value_of(graph::Graph::create(2, loop_sources, loop_targets));
    const std::array<bool, 2> pair{false, true};
    const std::array<double, 2> invalid_loop{1.0, -infinity};
    expect(graph::minimum_assignment(*looped, pair, invalid_loop).err() == AssignmentError::InvalidCost);

    campion_test_panic_on_next_call();
    expect(graph::minimum_assignment(*fan, is_right, costs).err() == AssignmentError::Panic);
    expect(value_of(graph::minimum_assignment(*fan, is_right, costs))->cost() == 1);
}

void assignment_judges_the_range_on_the_smaller_side() {
    // One node on the smaller side, so 16M must stay finite.
    const auto edge = single_edge(2);
    const std::array<bool, 2> is_right{false, true};

    for (const int64_t cost : {largest_sixteenth, -largest_sixteenth}) {
        const std::array<int64_t, 1> costs{cost};
        expect(value_of(graph::minimum_assignment(*edge, is_right, costs))->cost() == cost);
    }
    for (const int64_t cost : {largest_sixteenth + 1, -largest_sixteenth - 1, -graph::INF, lowest}) {
        const std::array<int64_t, 1> costs{cost};
        expect(graph::minimum_assignment(*edge, is_right, costs).err() == AssignmentError::Overflow);
    }
    const std::array<double, 1> largest_double{std::ldexp(1.0, 1019)};
    expect(value_of(graph::minimum_assignment(*edge, is_right, largest_double))->cost() == largest_double[0]);
    const std::array<double, 1> past_largest_double{std::ldexp(1.0, 1020)};
    expect(graph::minimum_assignment(*edge, is_right, past_largest_double).err() == AssignmentError::Overflow);

    // Two nodes on the smaller side, so 32M must stay finite.
    const std::array<uint32_t, 2> sources{0, 1};
    const std::array<uint32_t, 2> targets{2, 3};
    const auto pairs = value_of(graph::Graph::create(4, sources, targets));
    const std::array<bool, 4> two_left{false, false, true, true};
    const std::array<int64_t, 2> half_largest{largest_thirty_second, 1};
    expect(value_of(graph::minimum_assignment(*pairs, two_left, half_largest))->status() == AssignmentStatus::Optimal);
    const std::array<int64_t, 2> past_half_largest{largest_thirty_second + 1, 1};
    expect(graph::minimum_assignment(*pairs, two_left, past_half_largest).err() == AssignmentError::Overflow);

    // A self-loop does not count towards M.
    const std::array<uint32_t, 2> loop_sources{0, 0};
    const std::array<uint32_t, 2> loop_targets{1, 0};
    const auto looped = value_of(graph::Graph::create(2, loop_sources, loop_targets));
    const std::array<int64_t, 2> extreme_loop{3, lowest};
    expect(value_of(graph::minimum_assignment(*looped, is_right, extreme_loop))->cost() == 3);
}

template <typename Workspace, typename Cost>
void weighted_matching_solves_the_cli_fixture(const std::vector<Cost> &weights) {
    const auto path = build(read_edges(CAMPION_GRAPH_FIXTURES "/tiny-weighted.dimacs"));
    auto workspace = Workspace::create();

    expect(workspace->edges().empty());
    expect(workspace->maximum_weight_matching(*path, weights).is_ok());

    // The command-line tests of this fixture expect the same edges and weights.
    expect(holds<uint32_t>(workspace->edges(), {2}));
    expect(workspace->weight() == 10);
    expect(holds<int64_t>(workspace->mates(), {-1, 4, 5, -1}));
    expect(workspace->barrier().empty());
    expect(workspace->duals()->doubled_nodes().size() == 4);
    expect(workspace->stages() > 0);

    // The same workspace takes the other mode.
    expect(workspace->maximum_cardinality_matching(*path, weights).is_ok());
    expect(holds<uint32_t>(workspace->edges(), {0, 4}));
    expect(workspace->weight() == 2);
    expect(workspace->barrier().empty());

    // A refused input leaves the previous result in place.
    const std::vector<Cost> too_few(weights.begin(), weights.end() - 1);
    expect(workspace->maximum_weight_matching(*path, too_few).err() == WeightError::WeightCount);
    expect(holds<uint32_t>(workspace->edges(), {0, 4}));
}

void weighted_matching_solves_the_cli_fixture() {
    const auto weights = read_edges(CAMPION_GRAPH_FIXTURES "/tiny-weighted.dimacs").costs;
    weighted_matching_solves_the_cli_fixture<graph::Int64WeightedMatchingWorkspace>(weights);
    weighted_matching_solves_the_cli_fixture<graph::Float64WeightedMatchingWorkspace>(as_doubles(weights));
}

void maximum_cardinality_returns_its_barrier() {
    // Node 1 is the only neighbour of nodes 0, 2 and 3.
    const std::array<uint32_t, 3> sources{1, 1, 1};
    const std::array<uint32_t, 3> targets{0, 2, 3};
    const auto star = value_of(graph::Graph::create(4, sources, targets));
    const std::array<int64_t, 3> weights{1, 5, 2};
    auto workspace = graph::Int64WeightedMatchingWorkspace::create();

    expect(workspace->maximum_cardinality_matching(*star, weights).is_ok());
    expect(holds<uint32_t>(workspace->edges(), {1}));
    expect(holds<uint32_t>(workspace->barrier(), {1}));

    // Maximum weight leaves the barrier empty.
    expect(workspace->maximum_weight_matching(*star, weights).is_ok());
    expect(workspace->barrier().empty());
}

void perfect_matching_solves_the_cli_fixtures(const auto &convert) {
    const auto cycle_edges = read_edges(CAMPION_GRAPH_FIXTURES "/tiny-perfect.dimacs");
    const auto cycle = build(cycle_edges);

    const auto found = value_of(graph::minimum_weight_perfect_matching(*cycle, convert(cycle_edges.costs)));

    // The command-line test of this fixture expects the same edges and weight.
    expect(found->status() == PerfectMatchingStatus::Optimal);
    expect(holds<uint32_t>(found->edges(), {4, 5}));
    expect(found->weight() == 7);
    expect(found->mates().size() == 4);
    expect(found->duals()->doubled_nodes().size() == 4);
    expect(found->barrier().empty());

    // The command-line test of this fixture reports it infeasible.
    const auto star_edges = read_edges(CAMPION_GRAPH_FIXTURES "/tiny-no-perfect.dimacs");
    const auto star = build(star_edges);
    const auto none = value_of(graph::minimum_weight_perfect_matching(*star, convert(star_edges.costs)));
    expect(none->status() == PerfectMatchingStatus::Infeasible);
    expect(holds<uint32_t>(none->barrier(), {0}));
    expect(none->edges().empty());
    expect(none->duals()->doubled_nodes().empty());
}

void perfect_matching_solves_the_cli_fixtures() {
    perfect_matching_solves_the_cli_fixtures([](const std::vector<int64_t> &costs) { return costs; });
    perfect_matching_solves_the_cli_fixtures(as_doubles);

    const std::array<uint32_t, 0> no_ends{};
    const std::array<int64_t, 0> no_weights{};
    const auto empty = value_of(graph::Graph::create(0, no_ends, no_ends));
    const auto found = value_of(graph::minimum_weight_perfect_matching(*empty, no_weights));
    expect(found->status() == PerfectMatchingStatus::Optimal);
    expect(found->edges().empty());
    expect(found->weight() == 0);
}

void weighted_duals_list_each_blossom() {
    // A triangle of equal weights: every node dual is zero, and one blossom pays.
    const std::array<uint32_t, 3> sources{0, 1, 2};
    const std::array<uint32_t, 3> targets{1, 2, 0};
    const auto triangle = value_of(graph::Graph::create(3, sources, targets));
    const std::array<double, 3> weights{2.0, 2.0, 2.0};
    auto workspace = graph::Float64WeightedMatchingWorkspace::create();
    expect(workspace->maximum_weight_matching(*triangle, weights).is_ok());

    const auto duals = workspace->duals();

    expect(holds<double>(duals->doubled_nodes(), {0.0, 0.0, 0.0}));
    expect(holds<size_t>(duals->blossom_offsets(), {0, 3}));
    std::vector<uint32_t> nodes(duals->blossom_nodes().begin(), duals->blossom_nodes().end());
    std::ranges::sort(nodes);
    expect(nodes == std::vector<uint32_t>{0, 1, 2});
    expect(holds<double>(duals->blossom_duals(), {2.0}));
}

/// Returns the error of each of the three weighted solves of `graph`.
template <typename Cost>
std::array<std::optional<WeightError>, 3> weighted_errors(const graph::Graph &weighted,
                                                          const std::vector<Cost> &weights) {
    using Workspace = std::conditional_t<std::is_same_v<Cost, int64_t>, graph::Int64WeightedMatchingWorkspace,
                                         graph::Float64WeightedMatchingWorkspace>;
    auto workspace = Workspace::create();
    return {
        workspace->maximum_weight_matching(weighted, weights).err(),
        workspace->maximum_cardinality_matching(weighted, weights).err(),
        graph::minimum_weight_perfect_matching(weighted, weights).err(),
    };
}

template <typename Cost>
bool all_refuse(const graph::Graph &weighted, const std::vector<Cost> &weights, WeightError error) {
    return std::ranges::all_of(weighted_errors(weighted, weights), [error](auto refusal) { return refusal == error; });
}

template <typename Cost> bool all_accept(const graph::Graph &weighted, const std::vector<Cost> &weights) {
    return std::ranges::all_of(weighted_errors(weighted, weights), [](auto refusal) { return !refusal; });
}

void weighted_refusals_are_typed() {
    const auto edge = single_edge(2);

    expect(all_refuse<int64_t>(*edge, {1, 1}, WeightError::WeightCount));
    expect(all_refuse<int64_t>(*edge, {}, WeightError::WeightCount));
    expect(all_refuse<double>(*edge, {not_a_number}, WeightError::InvalidWeight));
    expect(all_refuse<double>(*edge, {-infinity}, WeightError::InvalidWeight));

    // An invalid weight is refused on a self-loop too, and an extreme one is not.
    const std::array<uint32_t, 2> sources{0, 0};
    const std::array<uint32_t, 2> targets{1, 0};
    const auto looped = value_of(graph::Graph::create(2, sources, targets));
    expect(all_refuse<double>(*looped, {1.0, -infinity}, WeightError::InvalidWeight));
    expect(all_accept<int64_t>(*looped, {3, lowest}));

    // The command-line test of this fixture reports an overflow.
    const auto overflow_edges = read_edges(CAMPION_CLI_FIXTURES "/overflow.dimacs");
    const auto overflow = build(overflow_edges);
    expect(all_refuse<int64_t>(*overflow, overflow_edges.costs, WeightError::Overflow));

    // The star has no perfect matching, but its weights are out of range first.
    const std::array<uint32_t, 3> star_sources{1, 1, 1};
    const std::array<uint32_t, 3> star_targets{0, 2, 3};
    const auto star = value_of(graph::Graph::create(4, star_sources, star_targets));
    const std::array<int64_t, 3> star_weights{largest_sixty_fourth + 1, 1, 1};
    expect(graph::minimum_weight_perfect_matching(*star, star_weights).err() == WeightError::Overflow);
}

void weighted_matching_judges_the_range_on_the_node_count() {
    // On two nodes 32W must stay finite, and on three 64W.
    const auto pair = single_edge(2);
    const auto triple = single_edge(3);

    expect(all_accept<int64_t>(*pair, {largest_thirty_second}));
    expect(all_accept<int64_t>(*pair, {-largest_thirty_second}));
    expect(all_accept<int64_t>(*triple, {largest_sixty_fourth}));
    expect(all_accept<double>(*pair, {std::ldexp(1.0, 1018)}));

    expect(all_refuse<int64_t>(*pair, {largest_thirty_second + 1}, WeightError::Overflow));
    expect(all_refuse<int64_t>(*triple, {largest_sixty_fourth + 1}, WeightError::Overflow));
    expect(all_refuse<int64_t>(*triple, {-largest_sixty_fourth - 1}, WeightError::Overflow));
    expect(all_refuse<int64_t>(*pair, {-graph::INF}, WeightError::Overflow));
    expect(all_refuse<int64_t>(*pair, {lowest}, WeightError::Overflow));
    expect(all_refuse<double>(*pair, {std::ldexp(1.0, 1019)}, WeightError::Overflow));
}

void weighted_panic_is_returned_as_an_error() {
    const auto edge = single_edge(2);
    const std::array<int64_t, 1> weights{4};
    auto workspace = graph::Int64WeightedMatchingWorkspace::create();

    campion_test_panic_on_next_call();
    expect(workspace->maximum_weight_matching(*edge, weights).err() == WeightError::Panic);
    campion_test_panic_on_next_call();
    expect(workspace->maximum_cardinality_matching(*edge, weights).err() == WeightError::Panic);
    campion_test_panic_on_next_call();
    expect(graph::minimum_weight_perfect_matching(*edge, weights).err() == WeightError::Panic);

    expect(workspace->maximum_weight_matching(*edge, weights).is_ok());
    expect(workspace->weight() == 4);
}

} // namespace

int main() try {
    bipartite_matching_solves_the_cli_fixture();
    bipartite_workspace_is_reused();
    bipartite_panic_is_returned_as_an_error();
    general_matching_solves_the_cli_fixture_and_is_reused();
    general_matching_panic_is_returned_as_an_error();
    assignment_solves_the_cli_fixtures();
    assignment_refusals_are_typed();
    assignment_judges_the_range_on_the_smaller_side();
    weighted_matching_solves_the_cli_fixture();
    maximum_cardinality_returns_its_barrier();
    perfect_matching_solves_the_cli_fixtures();
    weighted_duals_list_each_blossom();
    weighted_refusals_are_typed();
    weighted_matching_judges_the_range_on_the_node_count();
    weighted_panic_is_returned_as_an_error();

    return failures == 0 ? EXIT_SUCCESS : EXIT_FAILURE;
} catch (const std::exception &error) {
    std::cerr << error.what() << '\n';
    return EXIT_FAILURE;
}
