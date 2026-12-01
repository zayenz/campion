#include <campion/graph/CirculationError.hpp>
#include <campion/graph/CirculationOutcome.hpp>
#include <campion/graph/CirculationStatus.hpp>
#include <campion/graph/CutError.hpp>
#include <campion/graph/CutStatus.hpp>
#include <campion/graph/CutTreeError.hpp>
#include <campion/graph/Digraph.hpp>
#include <campion/graph/Float64CutOutcome.hpp>
#include <campion/graph/Float64CutTree.hpp>
#include <campion/graph/Float64FlowWorkspace.hpp>
#include <campion/graph/FlowAlgorithm.hpp>
#include <campion/graph/FlowError.hpp>
#include <campion/graph/FlowStatus.hpp>
#include <campion/graph/Graph.hpp>
#include <campion/graph/Int64CutOutcome.hpp>
#include <campion/graph/Int64CutTree.hpp>
#include <campion/graph/Int64FlowWorkspace.hpp>
#include <campion/graph/Subtree.hpp>
#include <campion/graph/free_functions.hpp>

#include "check.hpp"
#include "dimacs.hpp"

#include <array>
#include <cmath>
#include <cstdint>
#include <cstdlib>
#include <exception>
#include <iostream>
#include <limits>
#include <memory>
#include <string>
#include <vector>

// Only this test's build has this function: see `panic_injection` in src/lib.rs.
extern "C" void campion_test_panic_on_next_call();

namespace {

namespace graph = campion::graph;
using graph::CirculationError;
using graph::CirculationStatus;
using graph::CutError;
using graph::CutStatus;
using graph::CutTreeError;
using graph::FlowAlgorithm;
using graph::FlowError;
using graph::FlowStatus;

constexpr double infinity = std::numeric_limits<double>::infinity();
constexpr double not_a_number = std::numeric_limits<double>::quiet_NaN();

// The largest totals accepted, 2^61 - 1 where 4T must stay finite and 2^62 - 1
// where 2T must.
constexpr int64_t largest_quarter = graph::INF / 4;
constexpr int64_t largest_half = graph::INF / 2;

template <typename T> bool holds(campion::diplomat::span<const T> actual, const std::vector<T> &expected) {
    return std::vector<T>(actual.begin(), actual.end()) == expected;
}

template <typename Network> std::unique_ptr<Network> build(const EdgeList &edges) {
    return value_of(Network::create(edges.node_count, edges.sources, edges.targets));
}

/// A path of two edges, 0 to 1 to 2, of either kind.
template <typename Network> std::unique_ptr<Network> two_edge_path() {
    const std::array<uint32_t, 2> sources{0, 1};
    const std::array<uint32_t, 2> targets{1, 2};
    return value_of(Network::create(3, sources, targets));
}

constexpr std::array<FlowAlgorithm, 3> flow_algorithms{
    FlowAlgorithm::Dinic,
    FlowAlgorithm::PushRelabel,
    FlowAlgorithm::PushRelabelFifo,
};
constexpr std::array<FlowAlgorithm, 2> push_relabel_algorithms{
    FlowAlgorithm::PushRelabel,
    FlowAlgorithm::PushRelabelFifo,
};

template <typename Workspace, typename Cost>
void solves_the_cli_flow_fixture(const std::vector<Cost> &capacities, FlowAlgorithm algorithm) {
    const std::string path = CAMPION_GRAPH_FIXTURES "/flow-max.dimacs";
    const auto network = build<graph::Digraph>(read_edges(path));
    const auto [source, sink] = read_terminals(path);
    auto workspace = Workspace::create();

    expect(value_of(workspace->maximum_flow(*network, capacities, source, sink, algorithm)) == FlowStatus::Optimal);

    // The command-line tests of this fixture expect the same value and flows from
    // Dinic and from push-relabel with either selection, since the flow saturates
    // every arc.
    expect(workspace->value() == 5);
    expect(holds<Cost>(workspace->flows(), {3, 2, 1, 2, 3}));
    expect(holds<bool>(workspace->closest_to_source(), {true, false, false, false}));
    expect(holds<bool>(workspace->closest_to_sink(), {true, true, true, false}));
    expect(!workspace->is_cut_unique());
    expect(workspace->infinite_path().empty());
    expect(workspace->phases() > 0);
}

void maximum_flow_solves_the_cli_fixture() {
    const auto capacities = read_edges(CAMPION_GRAPH_FIXTURES "/flow-max.dimacs").costs;
    for (const auto algorithm : flow_algorithms) {
        solves_the_cli_flow_fixture<graph::Int64FlowWorkspace>(capacities, algorithm);
        solves_the_cli_flow_fixture<graph::Float64FlowWorkspace>(as_doubles(capacities), algorithm);
    }
}

void maximum_flow_of_an_infinite_path_returns_its_arcs() {
    const std::string path = CAMPION_GRAPH_FIXTURES "/tiny-max.dimacs";
    const auto edges = read_edges(path);
    const auto network = build<graph::Digraph>(edges);
    const auto [source, sink] = read_terminals(path);
    const auto capacities = as_doubles(edges.costs);
    auto int64_workspace = graph::Int64FlowWorkspace::create();
    auto double_workspace = graph::Float64FlowWorkspace::create();

    // The command-line tests of this fixture report it infeasible. Arc 4 runs
    // forward along edge 2, whose capacity is infinite.
    for (const auto algorithm : flow_algorithms) {
        expect(value_of(int64_workspace->maximum_flow(*network, edges.costs, source, sink, algorithm)) ==
               FlowStatus::Infeasible);
        expect(holds<uint32_t>(int64_workspace->infinite_path(), {4}));
        expect(value_of(double_workspace->maximum_flow(*network, capacities, source, sink, algorithm)) ==
               FlowStatus::Infeasible);
        expect(holds<uint32_t>(double_workspace->infinite_path(), {4}));
    }
}

void maximum_flow_on_a_graph_runs_either_way() {
    // The flow from node 1 to node 0 runs against both edges' ends.
    const std::array<uint32_t, 2> sources{0, 0};
    const std::array<uint32_t, 2> targets{1, 2};
    const auto path = value_of(graph::Graph::create(3, sources, targets));
    const std::array<int64_t, 2> capacities{4, 9};
    auto workspace = graph::Int64FlowWorkspace::create();

    expect(value_of(workspace->maximum_flow(*path, capacities, 1, 0)) == FlowStatus::Optimal);

    expect(workspace->value() == 4);
    expect(holds<int64_t>(workspace->flows(), {-4, 0}));
    expect(holds<bool>(workspace->closest_to_source(), {false, true, false}));
    expect(holds<bool>(workspace->closest_to_sink(), {false, true, false}));
    expect(workspace->is_cut_unique());
}

void flow_workspace_replaces_its_result() {
    const auto network = two_edge_path<graph::Digraph>();
    auto workspace = graph::Int64FlowWorkspace::create();
    const std::array<int64_t, 2> narrow{4, 2};
    const std::array<int64_t, 2> wide{4, 7};
    const std::array<int64_t, 2> infinite{graph::INF, graph::INF};
    const std::array<int64_t, 1> too_few{1};

    expect(workspace->flows().empty());
    expect(value_of(workspace->maximum_flow(*network, narrow, 0, 2)) == FlowStatus::Optimal);
    expect(workspace->value() == 2);
    expect(value_of(workspace->maximum_flow(*network, wide, 0, 2)) == FlowStatus::Optimal);
    expect(workspace->value() == 4);

    // A refused network leaves the previous result in place.
    expect(workspace->maximum_flow(*network, too_few, 0, 2).err() == FlowError::CapacityCount);
    expect(workspace->value() == 4);

    expect(value_of(workspace->maximum_flow(*network, infinite, 0, 2)) == FlowStatus::Infeasible);
    expect(holds<uint32_t>(workspace->infinite_path(), {0, 2}));
    expect(value_of(workspace->maximum_flow(*network, narrow, 0, 2)) == FlowStatus::Optimal);
    expect(workspace->infinite_path().empty());
}

void flow_workspace_reports_the_algorithm_that_ran_last() {
    const auto network = two_edge_path<graph::Digraph>();
    auto workspace = graph::Int64FlowWorkspace::create();
    const std::array<int64_t, 2> narrow{4, 2};
    const std::array<int64_t, 2> wide{4, 7};
    const std::array<int64_t, 2> infinite{graph::INF, graph::INF};
    const std::array<int64_t, 1> too_few{1};

    expect(value_of(workspace->maximum_flow(*network, narrow, 0, 2)) == FlowStatus::Optimal);
    expect(value_of(workspace->maximum_flow(*network, wide, 0, 2, FlowAlgorithm::PushRelabelFifo)) ==
           FlowStatus::Optimal);
    expect(workspace->value() == 4);
    expect(holds<int64_t>(workspace->flows(), {4, 4}));

    // A refused network leaves push-relabel's result in place.
    expect(workspace->maximum_flow(*network, too_few, 0, 2, FlowAlgorithm::Dinic).err() == FlowError::CapacityCount);
    expect(workspace->value() == 4);

    expect(value_of(workspace->maximum_flow(*network, infinite, 0, 2, FlowAlgorithm::PushRelabel)) ==
           FlowStatus::Infeasible);
    expect(holds<uint32_t>(workspace->infinite_path(), {0, 2}));
    expect(value_of(workspace->maximum_flow(*network, narrow, 0, 2)) == FlowStatus::Optimal);
    expect(workspace->value() == 2);
    expect(workspace->infinite_path().empty());
}

void push_relabel_on_a_graph_runs_either_way() {
    const std::array<uint32_t, 2> sources{0, 0};
    const std::array<uint32_t, 2> targets{1, 2};
    const auto path = value_of(graph::Graph::create(3, sources, targets));
    const std::array<int64_t, 2> capacities{4, 9};
    auto workspace = graph::Int64FlowWorkspace::create();

    for (const auto algorithm : push_relabel_algorithms) {
        expect(value_of(workspace->maximum_flow(*path, capacities, 1, 0, algorithm)) == FlowStatus::Optimal);
        expect(workspace->value() == 4);
        expect(holds<int64_t>(workspace->flows(), {-4, 0}));
    }
}

void maximum_flow_judges_the_range_on_the_total() {
    const auto network = two_edge_path<graph::Digraph>();
    auto int64_workspace = graph::Int64FlowWorkspace::create();
    auto double_workspace = graph::Float64FlowWorkspace::create();

    // With T the total of the finite capacities, 4T must stay finite, even when
    // the flow would fit.
    const std::array<int64_t, 2> largest{largest_quarter, 0};
    const std::array<int64_t, 2> past_largest{largest_quarter + 1, 0};
    expect(value_of(int64_workspace->maximum_flow(*network, largest, 0, 1)) == FlowStatus::Optimal);
    expect(int64_workspace->value() == largest[0]);
    expect(int64_workspace->maximum_flow(*network, past_largest, 0, 1).err() == FlowError::Overflow);

    const std::array<double, 2> largest_double{std::ldexp(1.0, 1021), 0.0};
    const std::array<double, 2> past_largest_double{std::ldexp(1.0, 1022), 0.0};
    expect(value_of(double_workspace->maximum_flow(*network, largest_double, 0, 1)) == FlowStatus::Optimal);
    expect(double_workspace->value() == largest_double[0]);
    expect(double_workspace->maximum_flow(*network, past_largest_double, 0, 1).err() == FlowError::Overflow);

    // Infinite capacities and self-loops do not count towards T.
    const std::array<uint32_t, 3> sources{0, 1, 2};
    const std::array<uint32_t, 3> targets{1, 2, 2};
    const auto looped = value_of(graph::Digraph::create(3, sources, targets));
    const std::array<int64_t, 3> uncounted{graph::INF, largest_quarter, graph::INF - 1};
    expect(value_of(int64_workspace->maximum_flow(*looped, uncounted, 0, 2)) == FlowStatus::Optimal);
    expect(int64_workspace->value() == uncounted[1]);
}

template <typename Network> void flow_refusals_are_typed() {
    const auto network = two_edge_path<Network>();
    auto int64_workspace = graph::Int64FlowWorkspace::create();
    auto double_workspace = graph::Float64FlowWorkspace::create();
    const std::array<int64_t, 1> too_few{1};
    const std::array<int64_t, 3> too_many{1, 2, 3};
    const std::array<int64_t, 2> negative{-1, 1};
    const std::array<double, 2> nan_capacity{not_a_number, 1.0};
    const std::array<double, 2> negative_infinity{-infinity, 1.0};
    const std::array<int64_t, 3> negative_self_loop{1, 1, -1};
    const std::array<int64_t, 2> valid{1, 1};

    expect(int64_workspace->maximum_flow(*network, too_few, 0, 2).err() == FlowError::CapacityCount);
    expect(int64_workspace->maximum_flow(*network, too_many, 0, 2).err() == FlowError::CapacityCount);
    expect(int64_workspace->maximum_flow(*network, negative, 0, 2).err() == FlowError::InvalidCapacity);
    expect(double_workspace->maximum_flow(*network, nan_capacity, 0, 2).err() == FlowError::InvalidCapacity);
    expect(double_workspace->maximum_flow(*network, negative_infinity, 0, 2).err() == FlowError::InvalidCapacity);
    expect(int64_workspace->maximum_flow(*network, valid, 0, 3).err() == FlowError::UnknownNode);
    expect(int64_workspace->maximum_flow(*network, valid, 1, 1).err() == FlowError::SameTerminals);

    const std::array<uint32_t, 3> sources{0, 1, 2};
    const std::array<uint32_t, 3> targets{1, 2, 2};
    const auto looped = value_of(Network::create(3, sources, targets));
    expect(int64_workspace->maximum_flow(*looped, negative_self_loop, 0, 2).err() == FlowError::InvalidCapacity);
}

void flow_panic_is_returned_as_an_error() {
    const auto network = two_edge_path<graph::Digraph>();
    auto workspace = graph::Int64FlowWorkspace::create();
    const std::array<int64_t, 2> capacities{3, 2};

    campion_test_panic_on_next_call();
    expect(workspace->maximum_flow(*network, capacities, 0, 2).err() == FlowError::Panic);

    expect(value_of(workspace->maximum_flow(*network, capacities, 0, 2)) == FlowStatus::Optimal);
    expect(workspace->value() == 2);
}

template <typename Cost>
void solves_the_cli_cut_fixture(const graph::Graph &weighted, const std::vector<Cost> &weights) {
    const auto found = value_of(graph::global_minimum_cut(weighted, weights));

    // The command-line test of this fixture expects the same value and side.
    expect(found->status() == CutStatus::Optimal);
    expect(found->value() == 4);
    expect(holds<bool>(found->side(), {false, false, true, true, false, false, true, true}));
    expect(found->infinite_edges().empty());
}

void global_minimum_cut_solves_the_cli_fixture() {
    const auto edges = read_edges(CAMPION_GRAPH_FIXTURES "/cut-edge.dimacs");
    const auto weighted = build<graph::Graph>(edges);
    solves_the_cli_cut_fixture(*weighted, edges.costs);
    solves_the_cli_cut_fixture(*weighted, as_doubles(edges.costs));
}

void global_minimum_cut_of_infinite_edges_returns_them() {
    const auto edges = read_edges(CAMPION_GRAPH_FIXTURES "/infinite-edge.dimacs");
    const auto weighted = build<graph::Graph>(edges);

    // The command-line test of this fixture reports it infeasible.
    const auto int64_found = value_of(graph::global_minimum_cut(*weighted, edges.costs));
    expect(int64_found->status() == CutStatus::Infeasible);
    expect(holds<uint32_t>(int64_found->infinite_edges(), {0, 1}));
    expect(int64_found->side().empty());
    expect(int64_found->value() == 0);
    const auto double_found = value_of(graph::global_minimum_cut(*weighted, as_doubles(edges.costs)));
    expect(double_found->status() == CutStatus::Infeasible);
    expect(holds<uint32_t>(double_found->infinite_edges(), {0, 1}));
}

void cut_refusals_are_typed() {
    const auto path = two_edge_path<graph::Graph>();
    const std::array<int64_t, 1> too_few{1};
    const std::array<double, 3> too_many{1.0, 2.0, 3.0};
    const std::array<int64_t, 2> negative{-1, 1};
    const std::array<double, 2> nan_weight{not_a_number, 1.0};
    const std::array<double, 2> negative_infinity{-infinity, 1.0};

    expect(graph::global_minimum_cut(*path, too_few).err() == CutError::WeightCount);
    expect(graph::global_minimum_cut(*path, too_many).err() == CutError::WeightCount);
    expect(graph::global_minimum_cut(*path, negative).err() == CutError::InvalidWeight);
    expect(graph::global_minimum_cut(*path, nan_weight).err() == CutError::InvalidWeight);
    expect(graph::global_minimum_cut(*path, negative_infinity).err() == CutError::InvalidWeight);

    const std::array<uint32_t, 1> loop{0};
    const auto single = value_of(graph::Graph::create(1, loop, loop));
    const std::array<int64_t, 1> one{1};
    expect(graph::global_minimum_cut(*single, one).err() == CutError::TooFewNodes);
}

void global_minimum_cut_judges_the_range_on_the_total() {
    const auto path = two_edge_path<graph::Graph>();

    // With T the total of the finite weights, 2T must stay finite, even when the
    // cut would fit.
    const std::array<int64_t, 2> largest{largest_half, 0};
    const std::array<int64_t, 2> past_largest{largest_half + 1, 0};
    expect(value_of(graph::global_minimum_cut(*path, largest))->value() == 0);
    expect(graph::global_minimum_cut(*path, past_largest).err() == CutError::Overflow);

    const std::array<double, 2> largest_double{std::ldexp(1.0, 1022), 0.0};
    const std::array<double, 2> past_largest_double{std::ldexp(1.0, 1023), 0.0};
    expect(value_of(graph::global_minimum_cut(*path, largest_double))->value() == 0.0);
    expect(graph::global_minimum_cut(*path, past_largest_double).err() == CutError::Overflow);
}

void cut_panic_is_returned_as_an_error() {
    const auto path = two_edge_path<graph::Graph>();
    const std::array<int64_t, 2> weights{3, 2};

    campion_test_panic_on_next_call();
    expect(graph::global_minimum_cut(*path, weights).err() == CutError::Panic);

    expect(value_of(graph::global_minimum_cut(*path, weights))->value() == 2);
}

template <typename Cost>
void solves_the_cli_directed_cut_fixture(const graph::Digraph &network, const std::vector<Cost> &capacities) {
    const auto found = value_of(graph::global_minimum_cut(network, capacities));

    // The command-line test of this fixture expects the same value and side: the arc
    // of 4 back into the first triangle is the only one that enters it.
    expect(found->status() == CutStatus::Optimal);
    expect(found->value() == 4);
    expect(holds<bool>(found->side(), {true, true, true, false, false, false}));
    expect(found->infinite_edges().empty());
}

void directed_global_minimum_cut_solves_the_cli_fixture() {
    const auto arcs = read_edges(CAMPION_GRAPH_FIXTURES "/cut-sp.dimacs");
    const auto network = build<graph::Digraph>(arcs);
    solves_the_cli_directed_cut_fixture(*network, arcs.costs);
    solves_the_cli_directed_cut_fixture(*network, as_doubles(arcs.costs));
}

void directed_global_minimum_cut_of_an_infinite_cycle_returns_its_edges() {
    const std::array<uint32_t, 3> sources{0, 1, 2};
    const std::array<uint32_t, 3> targets{1, 2, 0};
    const auto cycle = value_of(graph::Digraph::create(3, sources, targets));
    const std::array<int64_t, 3> infinite{graph::INF, graph::INF, graph::INF};

    const auto found = value_of(graph::global_minimum_cut(*cycle, infinite));

    expect(found->status() == CutStatus::Infeasible);
    expect(holds<uint32_t>(found->infinite_edges(), {0, 1, 2}));
    expect(found->side().empty());
    expect(found->value() == 0);
}

void directed_cut_refusals_are_typed() {
    const auto path = two_edge_path<graph::Digraph>();
    const std::array<int64_t, 1> too_few{1};
    const std::array<int64_t, 2> negative{-1, 1};
    const std::array<double, 2> nan_capacity{not_a_number, 1.0};

    expect(graph::global_minimum_cut(*path, too_few).err() == CutError::WeightCount);
    expect(graph::global_minimum_cut(*path, negative).err() == CutError::InvalidWeight);
    expect(graph::global_minimum_cut(*path, nan_capacity).err() == CutError::InvalidWeight);

    const std::array<uint32_t, 1> loop{0};
    const auto single = value_of(graph::Digraph::create(1, loop, loop));
    const std::array<int64_t, 1> one{1};
    expect(graph::global_minimum_cut(*single, one).err() == CutError::TooFewNodes);

    // With T the total of the finite capacities and no infinite one, 4T must stay
    // finite, even when the cut would fit.
    const std::array<int64_t, 2> largest{largest_quarter, 0};
    const std::array<int64_t, 2> past_largest{largest_quarter + 1, 0};
    expect(value_of(graph::global_minimum_cut(*path, largest))->value() == 0);
    expect(graph::global_minimum_cut(*path, past_largest).err() == CutError::Overflow);
}

/// Solves a `p min` fixture of `crates/campion-graph/tests/fixtures`, ignoring its costs.
std::unique_ptr<graph::CirculationOutcome> solve_circulation_fixture(const std::string &name) {
    const auto arcs = read_min_cost_arcs(CAMPION_GRAPH_FIXTURES "/" + name);
    const auto network = value_of(graph::Digraph::create(arcs.node_count, arcs.sources, arcs.targets));
    return value_of(graph::feasible_circulation(*network, arcs.supplies, arcs.capacities, arcs.lower_bounds));
}

void feasible_circulation_solves_the_cli_fixtures() {
    // The command-line tests expect the same flow: 1 unit by way of node 1, which its
    // lower bound asks for, and 2 along the second parallel arc.
    const auto feasible = solve_circulation_fixture("tiny-min.dimacs");
    expect(feasible->status() == CirculationStatus::Feasible);
    expect(holds<int64_t>(feasible->flows(), {1, 1, 0, 2}));
    expect(feasible->barrier().empty());

    // The command-line tests report this fixture infeasible. Nodes 1 and 2 need 4
    // units, but only 2 and 1 can enter them.
    const auto infeasible = solve_circulation_fixture("infeasible-min.dimacs");
    expect(infeasible->status() == CirculationStatus::Infeasible);
    expect(holds<uint32_t>(infeasible->barrier(), {1, 2}));
    expect(infeasible->flows().empty());
}

void circulation_refusals_are_typed() {
    // The command-line test refuses this fixture's supplies, which sum to 1.
    const auto arcs = read_min_cost_arcs(CAMPION_GRAPH_FIXTURES "/unbalanced-min.dimacs");
    const auto unbalanced = value_of(graph::Digraph::create(arcs.node_count, arcs.sources, arcs.targets));
    expect(graph::feasible_circulation(*unbalanced, arcs.supplies, arcs.capacities, arcs.lower_bounds).err() ==
           CirculationError::Unbalanced);

    const auto path = two_edge_path<graph::Digraph>();
    const std::array<int64_t, 3> supplies{1, 0, -1};
    const std::array<int64_t, 2> supplies_too_few{1, -1};
    const std::array<int64_t, 2> capacities{5, 5};
    const std::array<int64_t, 1> bounds_too_few{0};
    const std::array<int64_t, 2> zeros{0, 0};
    const std::array<int64_t, 2> above_capacity{6, 0};
    const std::array<int64_t, 2> negative{-1, 0};
    const std::array<int64_t, 2> past_range{graph::INF / 4, 0};

    expect(graph::feasible_circulation(*path, supplies_too_few, capacities, zeros).err() ==
           CirculationError::SupplyCount);
    expect(graph::feasible_circulation(*path, supplies, capacities, bounds_too_few).err() ==
           CirculationError::BoundCount);
    expect(graph::feasible_circulation(*path, supplies, capacities, above_capacity).err() ==
           CirculationError::InvalidBounds);
    expect(graph::feasible_circulation(*path, supplies, capacities, negative).err() == CirculationError::InvalidBounds);
    expect(graph::feasible_circulation(*path, supplies, past_range, zeros).err() == CirculationError::Overflow);
}

void circulation_panic_is_returned_as_an_error() {
    const auto path = two_edge_path<graph::Digraph>();
    const std::array<int64_t, 3> supplies{1, 0, -1};
    const std::array<int64_t, 2> capacities{5, 5};
    const std::array<int64_t, 2> zeros{0, 0};

    campion_test_panic_on_next_call();
    expect(graph::feasible_circulation(*path, supplies, capacities, zeros).err() == CirculationError::Panic);

    const auto found = value_of(graph::feasible_circulation(*path, supplies, capacities, zeros));
    expect(holds<int64_t>(found->flows(), {1, 1}));
}

template <typename Cost>
void solves_the_cli_cut_tree_fixture(const graph::Graph &weighted, const std::vector<Cost> &weights) {
    const auto tree = value_of(graph::minimum_cut_tree(weighted, weights));

    // The command-line test of this fixture expects the same total, and the same
    // parent and value per child.
    expect(tree->total() == 41);
    expect(holds<uint32_t>(tree->children(), {1, 2, 3, 4, 5}));
    expect(holds<uint32_t>(tree->parents(), {0, 0, 2, 3, 3}));
    expect(holds<Cost>(tree->values(), {10, 10, 1, 10, 10}));
    expect(tree->minimum_cut(0, 4) == 1);
    expect(tree->minimum_cut(4, 5) == 10);
    const auto side = tree->side(3);
    expect(side != nullptr && holds<bool>(side->flags(), {false, false, false, true, true, true}));
}

void minimum_cut_tree_solves_the_cli_fixture() {
    const auto edges = read_edges(CAMPION_GRAPH_FIXTURES "/two-triangles.dimacs");
    const auto weighted = build<graph::Graph>(edges);
    solves_the_cli_cut_tree_fixture(*weighted, edges.costs);
    solves_the_cli_cut_tree_fixture(*weighted, as_doubles(edges.costs));
}

void cut_tree_queries_return_none_for_nodes_it_lacks() {
    const auto path = two_edge_path<graph::Graph>();
    const std::array<int64_t, 2> weights{4, 1};

    const auto tree = value_of(graph::minimum_cut_tree(*path, weights));

    expect(!tree->minimum_cut(1, 1).has_value());
    expect(!tree->minimum_cut(0, 3).has_value());
    expect(tree->side(0) == nullptr);
    expect(tree->side(3) == nullptr);
}

void cut_tree_of_one_node_has_no_edges() {
    const auto single = value_of(graph::Graph::create(1, {}, {}));

    const auto tree = value_of(graph::minimum_cut_tree(*single, campion::diplomat::span<const int64_t>{}));

    expect(tree->children().empty());
    expect(tree->total() == 0);
}

void cut_tree_refusals_are_typed() {
    const auto path = two_edge_path<graph::Graph>();
    const std::array<int64_t, 1> too_few{1};
    const std::array<double, 3> too_many{1.0, 2.0, 3.0};
    const std::array<int64_t, 2> negative{-1, 1};
    const std::array<int64_t, 2> forbidden{graph::INF, 1};
    const std::array<double, 2> nan_weight{not_a_number, 1.0};
    const std::array<double, 2> positive_infinity{infinity, 1.0};
    const std::array<double, 2> negative_infinity{-infinity, 1.0};

    expect(graph::minimum_cut_tree(*path, too_few).err() == CutTreeError::WeightCount);
    expect(graph::minimum_cut_tree(*path, too_many).err() == CutTreeError::WeightCount);
    expect(graph::minimum_cut_tree(*path, negative).err() == CutTreeError::InvalidWeight);
    expect(graph::minimum_cut_tree(*path, forbidden).err() == CutTreeError::InvalidWeight);
    expect(graph::minimum_cut_tree(*path, nan_weight).err() == CutTreeError::InvalidWeight);
    expect(graph::minimum_cut_tree(*path, positive_infinity).err() == CutTreeError::InvalidWeight);
    expect(graph::minimum_cut_tree(*path, negative_infinity).err() == CutTreeError::InvalidWeight);

    // With T the total of the weights, 4T must stay finite.
    const std::array<int64_t, 2> largest{largest_quarter, 0};
    const std::array<int64_t, 2> past_largest{largest_quarter + 1, 0};
    expect(value_of(graph::minimum_cut_tree(*path, largest))->total() == largest[0]);
    expect(graph::minimum_cut_tree(*path, past_largest).err() == CutTreeError::Overflow);
    const std::array<double, 2> past_largest_double{std::ldexp(1.0, 1022), 0.0};
    expect(graph::minimum_cut_tree(*path, past_largest_double).err() == CutTreeError::Overflow);
}

void cut_tree_panic_is_returned_as_an_error() {
    const auto path = two_edge_path<graph::Graph>();
    const std::array<int64_t, 2> weights{4, 1};

    campion_test_panic_on_next_call();
    expect(graph::minimum_cut_tree(*path, weights).err() == CutTreeError::Panic);

    expect(value_of(graph::minimum_cut_tree(*path, weights))->total() == 5);
}

} // namespace

int main() try {
    maximum_flow_solves_the_cli_fixture();
    maximum_flow_of_an_infinite_path_returns_its_arcs();
    maximum_flow_on_a_graph_runs_either_way();
    flow_workspace_replaces_its_result();
    flow_workspace_reports_the_algorithm_that_ran_last();
    push_relabel_on_a_graph_runs_either_way();
    maximum_flow_judges_the_range_on_the_total();
    flow_refusals_are_typed<graph::Digraph>();
    flow_refusals_are_typed<graph::Graph>();
    flow_panic_is_returned_as_an_error();
    global_minimum_cut_solves_the_cli_fixture();
    global_minimum_cut_of_infinite_edges_returns_them();
    cut_refusals_are_typed();
    global_minimum_cut_judges_the_range_on_the_total();
    cut_panic_is_returned_as_an_error();
    directed_global_minimum_cut_solves_the_cli_fixture();
    directed_global_minimum_cut_of_an_infinite_cycle_returns_its_edges();
    directed_cut_refusals_are_typed();
    feasible_circulation_solves_the_cli_fixtures();
    circulation_refusals_are_typed();
    circulation_panic_is_returned_as_an_error();
    minimum_cut_tree_solves_the_cli_fixture();
    cut_tree_queries_return_none_for_nodes_it_lacks();
    cut_tree_of_one_node_has_no_edges();
    cut_tree_refusals_are_typed();
    cut_tree_panic_is_returned_as_an_error();

    return failures == 0 ? EXIT_SUCCESS : EXIT_FAILURE;
} catch (const std::exception &error) {
    std::cerr << error.what() << '\n';
    return EXIT_FAILURE;
}
