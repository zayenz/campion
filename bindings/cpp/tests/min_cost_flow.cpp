#include <campion/flow/Float64BipartiteOutcome.hpp>
#include <campion/flow/Float64FlowOutcome.hpp>
#include <campion/flow/Float64SspWorkspace.hpp>
#include <campion/flow/FlowError.hpp>
#include <campion/flow/FlowStatus.hpp>
#include <campion/flow/Int64BipartiteOutcome.hpp>
#include <campion/flow/Int64FlowOutcome.hpp>
#include <campion/flow/Int64SspWorkspace.hpp>
#include <campion/flow/PostmanOutcome.hpp>
#include <campion/flow/free_functions.hpp>
#include <campion/graph/Digraph.hpp>
#include <campion/graph/Graph.hpp>

#include "check.hpp"
#include "dimacs.hpp"

#include <algorithm>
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

namespace flow = campion::flow;
namespace graph = campion::graph;
using flow::FlowError;
using flow::FlowStatus;
using graph::INF;

constexpr double not_a_number = std::numeric_limits<double>::quiet_NaN();

template <typename T> bool holds(campion::diplomat::span<const T> actual, const std::vector<T> &expected) {
    return std::vector<T>(actual.begin(), actual.end()) == expected;
}

std::vector<uint32_t> sorted(campion::diplomat::span<const uint32_t> edges) {
    std::vector<uint32_t> values(edges.begin(), edges.end());
    std::ranges::sort(values);
    return values;
}

/// A network as a DIMACS `p min` file gives it, with 0-based nodes.
struct Network {
    std::unique_ptr<graph::Digraph> digraph;
    std::vector<int64_t> supplies;
    std::vector<int64_t> lower_bounds;
    std::vector<int64_t> capacities;
    std::vector<int64_t> costs;
};

/// Reads a `p min` fixture of `crates/campion-flow/tests/fixtures`.
Network read_network(const std::string &name) {
    std::ifstream file(CAMPION_FLOW_FIXTURES "/" + name + ".dimacs");
    expect(file.is_open());
    Network network;
    std::vector<uint32_t> sources;
    std::vector<uint32_t> targets;
    for (std::string line; std::getline(file, line);) {
        std::istringstream tokens(line);
        std::string keyword;
        tokens >> keyword;
        if (keyword == "p") {
            std::string format;
            size_t node_count = 0;
            tokens >> format >> node_count;
            network.supplies.assign(node_count, 0);
        } else if (keyword == "n") {
            uint32_t node = 0;
            tokens >> node >> network.supplies.at(node - 1);
        } else if (keyword == "a") {
            uint32_t source = 0;
            uint32_t target = 0;
            int64_t lower = 0;
            int64_t capacity = 0;
            int64_t cost = 0;
            tokens >> source >> target >> lower >> capacity >> cost;
            sources.push_back(source - 1);
            targets.push_back(target - 1);
            network.lower_bounds.push_back(lower);
            network.capacities.push_back(capacity);
            network.costs.push_back(cost);
        }
    }
    const auto node_count = static_cast<uint32_t>(network.supplies.size());
    network.digraph = value_of(graph::Digraph::create(node_count, sources, targets));
    return network;
}

auto ssp(const Network &network) {
    return flow::ssp(*network.digraph, network.supplies, network.capacities, network.costs, network.lower_bounds);
}

auto network_simplex(const Network &network) {
    return flow::network_simplex(*network.digraph, network.supplies, network.capacities, network.costs,
                                 network.lower_bounds);
}

void both_solvers_solve_the_cli_fixture() {
    // `min_cost_prints_the_optimal_flow` and `the_algorithm_option_runs_network_simplex`
    // expect this cost and these flows on the command line.
    const auto tiny = read_network("tiny");
    for (const auto &optimal : {value_of(ssp(tiny)), value_of(network_simplex(tiny))}) {
        expect(optimal->status() == FlowStatus::Optimal);
        expect(optimal->cost() == 8);
        expect(holds<int64_t>(optimal->flows(), {3, 3, 1}));
        expect(optimal->potentials().size() == 3);
        expect(optimal->inside().empty() && optimal->cycle().empty());
    }

    const auto doubles =
        value_of(flow::ssp(*tiny.digraph, tiny.supplies, tiny.capacities, as_doubles(tiny.costs), tiny.lower_bounds));
    expect(doubles->cost() == 8.0);
    expect(holds<int64_t>(doubles->flows(), {3, 3, 1}));
}

void both_solvers_return_the_cut_of_an_infeasible_fixture() {
    // `an_infeasible_network_exits_with_its_code` expects both to find it infeasible.
    const auto infeasible = read_network("infeasible");
    for (const auto &cut : {value_of(ssp(infeasible)), value_of(network_simplex(infeasible))}) {
        expect(cut->status() == FlowStatus::Infeasible);
        expect(holds<bool>(cut->inside(), {false, true}));
        expect(cut->flows().empty() && cut->cost() == 0);
    }
}

void both_solvers_return_the_cycle_of_an_unbounded_fixture() {
    // `an_unbounded_network_is_an_error_shaped_like_invalid_input` expects both to find it
    // unbounded, which the command line reports as an error.
    const auto unbounded = read_network("unbounded");
    for (const auto &cycle : {value_of(ssp(unbounded)), value_of(network_simplex(unbounded))}) {
        expect(cycle->status() == FlowStatus::Unbounded);
        expect(cycle->flows().size() == 3 && cycle->flows()[0] == 1);
        expect(sorted(cycle->cycle()) == std::vector<uint32_t>{1, 2});
        expect(cycle->potentials().empty());
    }
}

void refusals_are_errors() {
    const auto tiny = read_network("tiny");
    const std::vector<int64_t> too_few{1};
    expect(flow::ssp(*tiny.digraph, too_few, tiny.capacities, tiny.costs, tiny.lower_bounds).err() ==
           FlowError::SupplyCount);
    expect(flow::ssp(*tiny.digraph, tiny.supplies, tiny.capacities, too_few, tiny.lower_bounds).err() ==
           FlowError::ArcCount);
    expect(flow::network_simplex(*tiny.digraph, tiny.supplies, tiny.capacities, tiny.costs, too_few).err() ==
           FlowError::ArcCount);
    const std::vector<int64_t> unbalanced{4, 0, -3};
    expect(flow::ssp(*tiny.digraph, unbalanced, tiny.capacities, tiny.costs, tiny.lower_bounds).err() ==
           FlowError::UnbalancedSupplies);
    const std::vector<int64_t> negative{-1, 0, 0};
    expect(flow::ssp(*tiny.digraph, tiny.supplies, tiny.capacities, tiny.costs, negative).err() ==
           FlowError::NegativeLowerBound);
    const std::vector<int64_t> above{4, 0, 0};
    expect(flow::network_simplex(*tiny.digraph, tiny.supplies, tiny.capacities, tiny.costs, above).err() ==
           FlowError::LowerAboveCapacity);
    const std::vector<double> not_a_cost{2.0, not_a_number, 5.0};
    expect(flow::ssp(*tiny.digraph, tiny.supplies, tiny.capacities, not_a_cost, tiny.lower_bounds).err() ==
           FlowError::InvalidCost);
    // On three nodes k is 16, so (2^63 - 1) / 16 + 1 is refused.
    const std::vector<int64_t> too_dear{2, (INF / 16) + 1, 5};
    expect(flow::ssp(*tiny.digraph, tiny.supplies, tiny.capacities, too_dear, tiny.lower_bounds).err() ==
           FlowError::CostRange);
    const std::vector<int64_t> too_much{INF / 4, 0, -(INF / 4)};
    expect(flow::ssp(*tiny.digraph, too_much, tiny.capacities, tiny.costs, tiny.lower_bounds).err() ==
           FlowError::AmountRange);
}

void one_workspace_solves_several_networks_in_turn() {
    const auto tiny = read_network("tiny");
    auto workspace = flow::Int64SspWorkspace::create();
    expect(workspace->flows().empty() && workspace->cost() == 0);

    expect(value_of(workspace->solve(*tiny.digraph, tiny.supplies, tiny.capacities, tiny.costs, tiny.lower_bounds)) ==
           FlowStatus::Optimal);
    expect(workspace->cost() == 8);
    expect(holds<int64_t>(workspace->flows(), {3, 3, 1}));

    // Each warm solve starts from the potentials of the solve before it, and ends with the
    // optimal cost of a cold one.
    const std::vector<std::vector<int64_t>> costs{{2, -1, 0}, {2, 3, 1}, {0, -2, 7}};
    for (const auto &changed : costs) {
        expect(value_of(workspace->solve_warm(*tiny.digraph, tiny.supplies, tiny.capacities, changed,
                                              tiny.lower_bounds)) == FlowStatus::Optimal);
        const auto cold =
            value_of(flow::ssp(*tiny.digraph, tiny.supplies, tiny.capacities, changed, tiny.lower_bounds));
        expect(workspace->cost() == cold->cost());
        expect(workspace->potentials().size() == 3);
    }
    expect(workspace->cost() == 1);

    // Another network, of other nodes, in the same workspace.
    const auto infeasible = read_network("infeasible");
    expect(value_of(workspace->solve_warm(*infeasible.digraph, infeasible.supplies, infeasible.capacities,
                                          infeasible.costs, infeasible.lower_bounds)) == FlowStatus::Infeasible);
    expect(holds<bool>(workspace->inside(), {false, true}));
    const auto unbounded = read_network("unbounded");
    expect(value_of(workspace->solve(*unbounded.digraph, unbounded.supplies, unbounded.capacities, unbounded.costs,
                                     unbounded.lower_bounds)) == FlowStatus::Unbounded);
    expect(sorted(workspace->cycle()) == std::vector<uint32_t>{1, 2});

    // Potentials that are wrong, or of the wrong length, are repaired or replaced.
    for (const auto &potentials : {std::vector<int64_t>{-50, 7, 0}, std::vector<int64_t>{0}}) {
        workspace->set_potentials(potentials);
        expect(value_of(workspace->solve_warm(*tiny.digraph, tiny.supplies, tiny.capacities, tiny.costs,
                                              tiny.lower_bounds)) == FlowStatus::Optimal);
        expect(workspace->cost() == 8);
    }

    // A refusal keeps the previous result.
    const std::vector<int64_t> too_few{1};
    expect(workspace->solve(*tiny.digraph, tiny.supplies, tiny.capacities, too_few, tiny.lower_bounds).err() ==
           FlowError::ArcCount);
    expect(workspace->cost() == 8);
    expect(holds<int64_t>(workspace->flows(), {3, 3, 1}));

    auto doubles = flow::Float64SspWorkspace::create();
    value_of(doubles->solve(*tiny.digraph, tiny.supplies, tiny.capacities, as_doubles(tiny.costs), tiny.lower_bounds));
    const std::vector<double> cheaper{2.0, -1.0, 0.0};
    expect(value_of(doubles->solve_warm(*tiny.digraph, tiny.supplies, tiny.capacities, cheaper, tiny.lower_bounds)) ==
           FlowStatus::Optimal);
    expect(doubles->cost() == 1.0);
}

void transportation_meets_every_supply_and_demand() {
    // Row 0 ships everything to column 0, and row 1 makes up the rest.
    const std::vector<int64_t> supplies{3, 2};
    const std::vector<int64_t> demands{4, 1};
    const std::vector<uint32_t> rows{0, 0, 1, 1};
    const std::vector<uint32_t> columns{0, 1, 0, 1};
    const std::vector<int64_t> costs{1, 4, 2, 1};

    const auto shipped = value_of(flow::transportation(supplies, demands, rows, columns, costs));

    expect(shipped->status() == FlowStatus::Optimal);
    expect(holds<int64_t>(shipped->solution(), {3, 0, 1, 1}));
    expect(shipped->cost() == 6);
    expect(holds<int64_t>(shipped->flows(), {3, 0, 1, 1}));
    expect(shipped->potentials().size() == 4);
    const auto doubles = value_of(flow::transportation(supplies, demands, rows, columns, as_doubles(costs)));
    expect(doubles->cost() == 6.0);

    const std::vector<int64_t> short_demands{4, 0};
    expect(flow::transportation(supplies, short_demands, rows, columns, costs).err() == FlowError::UnbalancedSupplies);
    expect(flow::transportation(supplies, demands, rows, columns, std::vector<int64_t>{1}).err() ==
           FlowError::LinkCount);
    const std::vector<uint32_t> unknown{0, 2, 0, 1};
    expect(flow::transportation(supplies, demands, rows, unknown, costs).err() == FlowError::UnknownEnd);
}

void b_matching_chooses_the_cheapest_perfect_links() {
    const std::vector<int64_t> degrees{1, 1};
    const std::vector<uint32_t> rows{0, 0, 1, 1};
    const std::vector<uint32_t> columns{0, 1, 0, 1};
    const std::vector<int64_t> costs{1, 3, 2, 5};

    const auto matched = value_of(flow::b_matching(degrees, degrees, rows, columns, costs));

    expect(matched->status() == FlowStatus::Optimal);
    expect(holds<int64_t>(matched->solution(), {1, 2}));
    expect(matched->cost() == 5);

    // Row 0 cannot lie on two links to one column.
    const std::vector<int64_t> two{2, 0};
    const std::vector<uint32_t> zeros{0, 0};
    const auto unmatched = value_of(flow::b_matching(two, degrees, zeros, zeros, std::vector<int64_t>{1, 1}));
    expect(unmatched->status() == FlowStatus::Infeasible);
    expect(unmatched->inside().size() == 5 && unmatched->solution().empty());
    expect(flow::b_matching(std::vector<int64_t>{-1, 1}, degrees, rows, columns, costs).err() ==
           FlowError::NegativeAmount);
}

void semi_assignment_assigns_each_row_within_the_quotas() {
    // Both rows prefer column 0, but column 1 must take at least one of them.
    const std::vector<int64_t> lower{0, 1};
    const std::vector<int64_t> upper{2, 2};
    const std::vector<uint32_t> rows{0, 0, 1, 1};
    const std::vector<uint32_t> columns{0, 1, 0, 1};
    const std::vector<int64_t> costs{0, 4, 0, 3};

    const auto assigned = value_of(flow::semi_assignment(2, lower, upper, rows, columns, costs));

    expect(assigned->status() == FlowStatus::Optimal);
    expect(holds<int64_t>(assigned->solution(), {0, 1}));
    expect(assigned->cost() == 3);
    const auto doubles = value_of(flow::semi_assignment(2, lower, upper, rows, columns, as_doubles(costs)));
    expect(holds<int64_t>(doubles->solution(), {0, 1}) && doubles->cost() == 3.0);

    // Two rows cannot fill quotas of three.
    const std::vector<int64_t> three{3, 0};
    const std::vector<int64_t> wide{INF, INF};
    const auto overfull = value_of(flow::semi_assignment(2, three, wide, rows, columns, costs));
    expect(overfull->status() == FlowStatus::Infeasible);

    expect(flow::semi_assignment(2, lower, std::vector<int64_t>{2}, rows, columns, costs).err() ==
           FlowError::QuotaCount);
    expect(flow::semi_assignment(2, upper, lower, rows, columns, costs).err() == FlowError::InvalidQuota);
}

/// Whether `walk` is a closed walk of `edges` that takes every edge, along arc 2e from the
/// first end of edge e to its second and, unless `directed`, along arc 2e + 1 back.
bool is_closed_cover(campion::diplomat::span<const uint32_t> walk, const EdgeList &edges, bool directed) {
    std::vector<bool> taken(edges.sources.size(), false);
    std::vector<uint32_t> tails;
    std::vector<uint32_t> heads;
    for (const uint32_t arc : walk) {
        const uint32_t edge = arc / 2;
        const bool forward = arc % 2 == 0;
        if (edge >= taken.size() || (directed && !forward)) {
            return false;
        }
        taken[edge] = true;
        tails.push_back(forward ? edges.sources[edge] : edges.targets[edge]);
        heads.push_back(forward ? edges.targets[edge] : edges.sources[edge]);
    }
    for (size_t step = 0; step < heads.size(); ++step) {
        if (heads[step] != tails[(step + 1) % tails.size()]) {
            return false;
        }
    }
    return std::ranges::all_of(taken, [](bool edge_taken) { return edge_taken; });
}

void chinese_postman_walks_a_graph_and_a_digraph() {
    // `chinese_postman_walks_a_graph_and_a_digraph` expects these weights on the command
    // line, and `chinese_postman_prints_the_walk_as_arcs` this walk of the digraph.
    const auto graph_edges = read_edges(CAMPION_FLOW_FIXTURES "/postman-graph.dimacs");
    const auto undirected =
        value_of(graph::Graph::create(graph_edges.node_count, graph_edges.sources, graph_edges.targets));
    const auto tour = value_of(flow::chinese_postman(*undirected, graph_edges.costs));
    expect(tour->status() == FlowStatus::Optimal);
    expect(tour->weight() == 14);
    expect(is_closed_cover(tour->walk(), graph_edges, false));
    expect(tour->inside().empty());

    const auto digraph_edges = read_edges(CAMPION_FLOW_FIXTURES "/postman-digraph.dimacs");
    const auto directed =
        value_of(graph::Digraph::create(digraph_edges.node_count, digraph_edges.sources, digraph_edges.targets));
    const auto directed_tour = value_of(flow::chinese_postman(*directed, digraph_edges.costs));
    expect(directed_tour->status() == FlowStatus::Optimal);
    expect(directed_tour->weight() == 11);
    expect(holds<uint32_t>(directed_tour->walk(), {0, 2, 0, 4, 6}));
    expect(is_closed_cover(directed_tour->walk(), digraph_edges, true));
}

void chinese_postman_finds_edges_apart() {
    // `chinese_postman_reports_edges_apart_as_infeasible` expects this to be infeasible.
    const auto edges = read_edges(CAMPION_FLOW_FIXTURES "/postman-apart.dimacs");
    const auto apart = value_of(graph::Graph::create(edges.node_count, edges.sources, edges.targets));

    const auto closed = value_of(flow::chinese_postman(*apart, edges.costs));

    expect(closed->status() == FlowStatus::Infeasible);
    const auto inside = closed->inside();
    expect(inside.size() == 4 && inside[0] == inside[1] && inside[2] == inside[3] && inside[0] != inside[2]);
    expect(closed->walk().empty() && closed->weight() == 0);

    expect(flow::chinese_postman(*apart, std::vector<int64_t>{1, -1}).err() == FlowError::NegativeWeight);
    expect(flow::chinese_postman(*apart, std::vector<int64_t>{1}).err() == FlowError::WeightCount);
    expect(flow::chinese_postman(*apart, std::vector<int64_t>{1, INF}).err() == FlowError::Overflow);
}

void panic_is_returned_as_an_error() {
    const auto tiny = read_network("tiny");
    auto workspace = flow::Int64SspWorkspace::create();
    value_of(workspace->solve(*tiny.digraph, tiny.supplies, tiny.capacities, tiny.costs, tiny.lower_bounds));

    campion_test_panic_on_next_call();
    expect(ssp(tiny).err() == FlowError::Panic);
    campion_test_panic_on_next_call();
    expect(workspace->solve_warm(*tiny.digraph, tiny.supplies, tiny.capacities, tiny.costs, tiny.lower_bounds).err() ==
           FlowError::Panic);
    campion_test_panic_on_next_call();
    const std::vector<int64_t> lower{0};
    const std::vector<int64_t> upper{1};
    const std::vector<uint32_t> link{0};
    expect(flow::semi_assignment(1, lower, upper, link, link, lower).err() == FlowError::Panic);
    campion_test_panic_on_next_call();
    expect(flow::chinese_postman(*tiny.digraph, tiny.costs).err() == FlowError::Panic);

    expect(value_of(workspace->solve(*tiny.digraph, tiny.supplies, tiny.capacities, tiny.costs, tiny.lower_bounds)) ==
           FlowStatus::Optimal);
    expect(workspace->cost() == 8);
}

} // namespace

int main() try {
    both_solvers_solve_the_cli_fixture();
    both_solvers_return_the_cut_of_an_infeasible_fixture();
    both_solvers_return_the_cycle_of_an_unbounded_fixture();
    refusals_are_errors();
    one_workspace_solves_several_networks_in_turn();
    transportation_meets_every_supply_and_demand();
    b_matching_chooses_the_cheapest_perfect_links();
    semi_assignment_assigns_each_row_within_the_quotas();
    chinese_postman_walks_a_graph_and_a_digraph();
    chinese_postman_finds_edges_apart();
    panic_is_returned_as_an_error();

    return failures == 0 ? EXIT_SUCCESS : EXIT_FAILURE;
} catch (const std::exception &error) {
    std::cerr << error.what() << '\n';
    return EXIT_FAILURE;
}
