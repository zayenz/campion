#include <campion/graph/Digraph.hpp>
#include <campion/graph/DominatorError.hpp>
#include <campion/graph/DominatorTree.hpp>
#include <campion/graph/EulerError.hpp>
#include <campion/graph/EulerStatus.hpp>
#include <campion/graph/EulerTrail.hpp>
#include <campion/graph/FormulaError.hpp>
#include <campion/graph/Graph.hpp>
#include <campion/graph/TwoSatFormula.hpp>
#include <campion/graph/TwoSatOutcome.hpp>
#include <campion/graph/free_functions.hpp>

#include "check.hpp"
#include "dimacs.hpp"

#include <algorithm>
#include <cstdint>
#include <cstdlib>
#include <exception>
#include <fstream>
#include <iostream>
#include <iterator>
#include <memory>
#include <string>
#include <vector>

// Only this test's build has this function: see `panic_injection` in src/lib.rs.
extern "C" void campion_test_panic_on_next_call();

namespace {

namespace graph = campion::graph;
using graph::DominatorError;
using graph::EulerError;
using graph::EulerStatus;
using graph::FormulaError;

template <typename T> std::vector<T> as_vector(campion::diplomat::span<const T> values) {
    return std::vector<T>(values.begin(), values.end());
}

template <typename T> bool holds(campion::diplomat::span<const T> actual, const std::vector<T> &expected) {
    return as_vector(actual) == expected;
}

/// Reads a DIMACS `p edge` or `p sp` fixture as a `graph::Graph` or a `graph::Digraph`.
template <typename Network> std::unique_ptr<Network> read_network(const std::string &name) {
    const auto edges = read_edges(CAMPION_GRAPH_FIXTURES "/" + name);
    return value_of(Network::create(edges.node_count, edges.sources, edges.targets));
}

/// Reads a DIMACS `p cnf` fixture with Campion's reader.
std::unique_ptr<graph::TwoSatFormula> read_formula(const std::string &name) {
    std::ifstream file(CAMPION_GRAPH_FIXTURES "/" + name, std::ios::binary);
    expect(file.is_open());
    const std::vector<uint8_t> bytes{std::istreambuf_iterator<char>(file), std::istreambuf_iterator<char>()};
    return value_of(graph::TwoSatFormula::read(bytes));
}

// The command-line tests of `campion graph dominators`, `campion graph two-sat` and
// `campion graph euler` in crates/campion-cli/tests/graph.rs assert the same results.

void dominator_tree_solves_the_cli_fixtures() {
    const auto arborescence = read_network<graph::Digraph>("tiny-arborescence.dimacs");
    const auto tiny = read_network<graph::Digraph>("tiny-sp.dimacs");

    // From node 0 every path passes through node 2.
    const auto from_first = value_of(graph::dominator_tree(*arborescence, 0));
    expect(holds<int64_t>(from_first->immediate_dominators(), {-1, 2, 0, 2, 2}));
    expect(holds<uint32_t>(from_first->low_high_order(), {0, 2, 3, 1, 4}));
    expect(from_first->depth_sum() == 7);
    // From node 2, node 0 is entered from node 3 alone.
    const auto from_third = value_of(graph::dominator_tree(*arborescence, 2));
    expect(holds<int64_t>(from_third->immediate_dominators(), {3, 2, -1, 2, 2}));
    expect(holds<uint32_t>(from_third->low_high_order(), {2, 4, 1, 3, 0}));
    expect(from_third->depth_sum() == 5);
    // Node 2 of `tiny-sp.dimacs` is out of the root's reach.
    const auto unreached = value_of(graph::dominator_tree(*tiny, 0));
    expect(holds<int64_t>(unreached->immediate_dominators(), {-1, 0, -1}));
    expect(holds<uint32_t>(unreached->low_high_order(), {0, 1}));
    expect(unreached->depth_sum() == 1);
}

void dominator_tree_needs_a_root_in_the_graph() {
    const auto tiny = read_network<graph::Digraph>("tiny-sp.dimacs");

    expect(graph::dominator_tree(*tiny, 3).err() == DominatorError::UnknownRoot);
}

void two_sat_solves_the_cli_fixture() {
    const auto formula = read_formula("tiny-cnf.dimacs");
    expect(formula->variable_count() == 3);
    expect(formula->clause_count() == 4);

    const auto outcome = value_of(graph::two_sat(*formula));

    expect(outcome->is_satisfiable());
    expect(holds<bool>(outcome->assignment(), {false, true, false}));
    expect(outcome->cycle_literals().empty());
    expect(outcome->cycle_clauses().empty());
}

void unsatisfiable_cli_fixture_gives_an_implication_cycle() {
    const auto outcome = value_of(graph::two_sat(*read_formula("unsatisfiable-cnf.dimacs")));

    // Clause i of the fixture holds the negation of literal i and literal i + 1.
    expect(!outcome->is_satisfiable());
    expect(outcome->assignment().empty());
    expect(holds<int32_t>(outcome->cycle_literals(), {1, 2, -1, 2}));
    expect(holds<uint32_t>(outcome->cycle_clauses(), {1, 3, 0, 2}));
}

void two_sat_takes_clauses_as_signed_literals() {
    // x1 or x2, not x1 or x2 and x1 or not x2 hold only when both are true, and x3
    // alone repeats its literal.
    const auto formula = value_of(graph::TwoSatFormula::create(3, {{1, -1, 1, 3}}, {{2, 2, -2, 3}}));

    const auto outcome = value_of(graph::two_sat(*formula));

    expect(holds<bool>(outcome->assignment(), {true, true, true}));
}

void two_sat_refuses_formulas_that_do_not_fit() {
    expect(graph::TwoSatFormula::create(1, {{1}}, {}).err() == FormulaError::LiteralCounts);
    expect(graph::TwoSatFormula::create(1, {{0}}, {{1}}).err() == FormulaError::UnknownVariable);
    expect(graph::TwoSatFormula::create(1, {{1}}, {{-2}}).err() == FormulaError::UnknownVariable);
    expect(graph::TwoSatFormula::create(1U << 31U, {}, {}).err() == FormulaError::TooManyVariables);
    const std::string three_literals = "p cnf 3 1\n1 2 3 0\n";
    const std::vector<uint8_t> clause_bytes(three_literals.begin(), three_literals.end());
    expect(graph::TwoSatFormula::read(clause_bytes).err() == FormulaError::ClauseLength);
    const std::string not_cnf = "p edge 2 1\ne 1 2\n";
    const std::vector<uint8_t> layout_bytes(not_cnf.begin(), not_cnf.end());
    expect(graph::TwoSatFormula::read(layout_bytes).err() == FormulaError::Layout);
}

void two_sat_of_no_variables_is_satisfiable() {
    const auto outcome = value_of(graph::two_sat(*value_of(graph::TwoSatFormula::create(0, {}, {}))));

    expect(outcome->is_satisfiable());
    expect(outcome->assignment().empty());
}

void euler_trail_solves_the_cli_fixtures() {
    // Nodes 3 and 4 of `two-triangles.dimacs` are odd. Arc 2e traverses edge e forward.
    const auto undirected = value_of(graph::euler_trail(*read_network<graph::Graph>("two-triangles.dimacs")));
    expect(undirected->status() == EulerStatus::Trail);
    expect(holds<uint32_t>(undirected->arcs(), {4, 0, 2, 12, 6, 8, 10}));
    expect(undirected->nodes().empty());

    // Node 0 of `tiny-euler-sp.dimacs` has one more arc out than in.
    const auto directed = value_of(graph::euler_trail(*read_network<graph::Digraph>("tiny-euler-sp.dimacs")));
    expect(directed->status() == EulerStatus::Trail);
    expect(holds<uint32_t>(directed->arcs(), {0, 8, 2, 4, 6}));

    // The self-loop on node 2 of `tiny-edge.dimacs` lies apart from the other edges.
    const auto disconnected = value_of(graph::euler_trail(*read_network<graph::Graph>("tiny-edge.dimacs")));
    expect(disconnected->status() == EulerStatus::Disconnected);
    expect(disconnected->arcs().empty());
    auto nodes = as_vector(disconnected->nodes());
    std::ranges::sort(nodes);
    expect(nodes == std::vector<uint32_t>{0, 2});
}

template <typename Network> void euler_trail_of_a_cycle_is_a_circuit() {
    const auto cycle = value_of(Network::create(3, {{0, 1, 2}}, {{1, 2, 0}}));

    const auto found = value_of(graph::euler_trail(*cycle));

    expect(found->status() == EulerStatus::Circuit);
    expect(holds<uint32_t>(found->arcs(), {0, 2, 4}));
}

template <typename Network> void euler_trail_of_a_star_lists_its_unbalanced_nodes() {
    const auto star = value_of(Network::create(4, {{0, 0, 0}}, {{1, 2, 3}}));

    const auto found = value_of(graph::euler_trail(*star));

    expect(found->status() == EulerStatus::Unbalanced);
    expect(found->arcs().empty());
    expect(holds<uint32_t>(found->nodes(), {0, 1, 2, 3}));
}

void classic_panics_are_returned_as_errors() {
    const auto tiny = read_network<graph::Digraph>("tiny-sp.dimacs");
    const auto formula = read_formula("tiny-cnf.dimacs");

    campion_test_panic_on_next_call();
    expect(graph::dominator_tree(*tiny, 0).err() == DominatorError::Panic);
    campion_test_panic_on_next_call();
    expect(graph::two_sat(*formula).err() == FormulaError::Panic);
    campion_test_panic_on_next_call();
    expect(graph::euler_trail(*tiny).err() == EulerError::Panic);

    expect(value_of(graph::two_sat(*formula))->is_satisfiable());
}

} // namespace

int main() try {
    dominator_tree_solves_the_cli_fixtures();
    dominator_tree_needs_a_root_in_the_graph();
    two_sat_solves_the_cli_fixture();
    unsatisfiable_cli_fixture_gives_an_implication_cycle();
    two_sat_takes_clauses_as_signed_literals();
    two_sat_refuses_formulas_that_do_not_fit();
    two_sat_of_no_variables_is_satisfiable();
    euler_trail_solves_the_cli_fixtures();
    euler_trail_of_a_cycle_is_a_circuit<graph::Graph>();
    euler_trail_of_a_cycle_is_a_circuit<graph::Digraph>();
    euler_trail_of_a_star_lists_its_unbalanced_nodes<graph::Graph>();
    euler_trail_of_a_star_lists_its_unbalanced_nodes<graph::Digraph>();
    classic_panics_are_returned_as_errors();

    return failures == 0 ? EXIT_SUCCESS : EXIT_FAILURE;
} catch (const std::exception &error) {
    std::cerr << error.what() << '\n';
    return EXIT_FAILURE;
}
