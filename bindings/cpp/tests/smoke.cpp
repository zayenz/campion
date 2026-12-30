#include <campion/Cancellation.hpp>
#include <campion/free_functions.hpp>
#include <campion/pbqp/Direction.hpp>
#include <campion/pbqp/Float64Graph.hpp>
#include <campion/pbqp/Float64GraphBuilder.hpp>
#include <campion/pbqp/Int64Graph.hpp>
#include <campion/pbqp/Int64GraphBuilder.hpp>
#include <campion/pbqp/free_functions.hpp>

#include "check.hpp"

#include <array>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstdlib>
#include <exception>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <iterator>
#include <limits>
#include <memory>
#include <optional>
#include <set>
#include <sstream>
#include <string>
#include <thread>
#include <utility>
#include <vector>

// Only this test's build has this function: see `panic_injection` in src/lib.rs.
extern "C" void campion_test_panic_on_next_call();

namespace {

namespace pbqp = campion::pbqp;
using pbqp::BuildError;
using pbqp::Config;
using pbqp::Direction;
using pbqp::SolveError;
using pbqp::Status;

constexpr double infinity = std::numeric_limits<double>::infinity();
constexpr double nan = std::numeric_limits<double>::quiet_NaN();

static_assert(pbqp::INF == std::numeric_limits<int64_t>::max());

template <typename Cost> struct CostType;

template <> struct CostType<int64_t> {
    using Builder = pbqp::Int64GraphBuilder;
    static constexpr int64_t forbidden = pbqp::INF;
    static int64_t parse(const std::string &token) { return std::llround(std::stod(token) * 1'000'000); }
};

template <> struct CostType<double> {
    using Builder = pbqp::Float64GraphBuilder;
    static constexpr double forbidden = infinity;
    static double parse(const std::string &token) { return std::stod(token); }
};

template <typename Cost> std::vector<Cost> read_costs(std::istream &tokens) {
    std::vector<Cost> costs;
    for (std::string token; tokens >> token;) {
        costs.push_back(CostType<Cost>::parse(token));
    }
    return costs;
}

/// Builds a graph from the `node` and inline `edge` lines of a `.pbqp` file.
template <typename Cost> auto read_graph(const std::string &path) {
    auto builder = CostType<Cost>::Builder::create();
    std::vector<size_t> domain_sizes;
    std::ifstream file(path);
    expect(file.is_open());
    for (std::string line; std::getline(file, line);) {
        std::istringstream tokens(line);
        std::string keyword;
        tokens >> keyword;
        if (keyword == "node") {
            size_t node = 0;
            tokens >> node;
            const auto costs = read_costs<Cost>(tokens);
            domain_sizes.push_back(costs.size());
            value_of(builder->add_node(costs));
        } else if (keyword == "edge") {
            size_t first = 0;
            size_t second = 0;
            std::string storage;
            tokens >> first >> second >> storage;
            expect(storage == "inline");
            const auto costs = read_costs<Cost>(tokens);
            value_of(builder->add_edge(first, second, domain_sizes.at(first), domain_sizes.at(second), costs));
        }
    }
    return value_of(builder->build());
}

/// Returns a builder with nodes 0 and 1, each with two options, and `double` costs.
std::unique_ptr<pbqp::Float64GraphBuilder> float_builder() {
    auto builder = pbqp::Float64GraphBuilder::create();
    const std::array<double, 2> costs{};
    value_of(builder->add_node(costs));
    value_of(builder->add_node(costs));
    return builder;
}

/// Returns four nodes with two options each that pay 5 for each pair that
/// agrees, whose optimum is 10.
std::unique_ptr<pbqp::Int64Graph> all_different_graph() {
    auto builder = pbqp::Int64GraphBuilder::create();
    const std::array<int64_t, 2> free{0, 0};
    for (int node = 0; node < 4; ++node) {
        value_of(builder->add_node(free));
    }
    const std::array<int64_t, 4> agree{5, 0, 0, 5};
    for (size_t first = 0; first < 4; ++first) {
        for (size_t second = first + 1; second < 4; ++second) {
            value_of(builder->add_edge(first, second, 2, 2, agree));
        }
    }
    return value_of(builder->build());
}

template <typename Graph> auto solve(const Graph &graph) {
    return value_of(pbqp::solve(graph, Config::BruteForce, std::nullopt));
}

template <typename Result> bool has_assignment(const Result &result, const std::vector<size_t> &expected) {
    const auto assignment = result.assignment();
    return assignment.has_value() && std::vector<size_t>(assignment->begin(), assignment->end()) == expected;
}

template <typename Cost> void solves_the_cli_fixture(Cost expected_cost) {
    const auto graph = read_graph<Cost>(CAMPION_TINY_FIXTURE);

    const auto result = solve(*graph);

    expect(result->status() == Status::Optimal);
    expect(result->cost() == expected_cost);
    expect(has_assignment(*result, {1, 1}));
    expect(result->bound() == result->cost());
    expect(result->direction() == Direction::Minimise);
    expect(result->statistics().nodes == 4);
    expect(result->statistics().elapsed >= 0.0);
}

void heuristic_solves_the_cli_fixture() {
    const auto graph = read_graph<double>(CAMPION_TINY_FIXTURE);

    const auto result = value_of(pbqp::solve(*graph, Config::RnEarlyRatio, std::nullopt));

    // The fixture is a tree, which the reductions solve without a heuristic decision.
    expect(result->status() == Status::Optimal);
    expect(result->cost() == 1.75);
    expect(has_assignment(*result, {1, 1}));
    expect(result->bound() == result->cost());
    expect(result->statistics().nodes == 0);
}

template <typename Cost> void exact_solve_reports_progress_and_the_bound(Cost expected_cost) {
    const auto graph = read_graph<Cost>(CAMPION_TINY_FIXTURE);
    std::vector<std::pair<Cost, std::vector<uint64_t>>> solutions;
    std::vector<Cost> bounds;

    const auto result = value_of(pbqp::solve_exact(
        *graph, 60.0, {}, std::nullopt,
        [&](Cost cost, campion::diplomat::span<const uint64_t> assignment) {
            solutions.emplace_back(cost, std::vector<uint64_t>(assignment.begin(), assignment.end()));
        },
        [&](Cost bound) { bounds.push_back(bound); }));

    expect(result->status() == Status::Optimal);
    expect(result->cost() == expected_cost);
    expect(result->bound() == result->cost());
    expect(!solutions.empty() && solutions.back() == std::pair{expected_cost, std::vector<uint64_t>{1, 1}});
    expect(!bounds.empty() && bounds.back() <= expected_cost);
    expect(value_of(pbqp::solve(*graph, Config::DfsBab, std::nullopt))->cost() == expected_cost);
}

void exact_solve_takes_assumptions_and_a_warm_start() {
    const auto graph = read_graph<double>(CAMPION_TINY_FIXTURE);
    const auto ignore_bound = [](double) {};
    size_t solutions = 0;
    const auto count_solution = [&](double, campion::diplomat::span<const uint64_t>) { ++solutions; };
    const std::array assumptions{
        pbqp::Assumption{.kind = pbqp::AssumptionKind::Assign, .node = 0, .option = 0},
        pbqp::Assumption{.kind = pbqp::AssumptionKind::Remove, .node = 1, .option = 0},
    };
    const std::array<size_t, 2> optimum{1, 1};

    const auto assumed =
        value_of(pbqp::solve_exact(*graph, std::nullopt, assumptions, std::nullopt, count_solution, ignore_bound));
    solutions = 0;
    const auto warm = value_of(pbqp::solve_exact(*graph, std::nullopt, {}, optimum, count_solution, ignore_bound));

    expect(has_assignment(*assumed, {0, 1}));
    expect(has_assignment(*warm, {1, 1}));
    // A warm start is never reported as an improving solution.
    expect(solutions == 0);

    const std::array missing{pbqp::Assumption{.kind = pbqp::AssumptionKind::Assign, .node = 2, .option = 0}};
    const std::array<size_t, 1> short_start{1};
    expect(pbqp::solve_exact(*graph, std::nullopt, missing, std::nullopt, count_solution, ignore_bound).err() ==
           SolveError::InvalidAssumption);
    expect(pbqp::solve_exact(*graph, std::nullopt, {}, short_start, count_solution, ignore_bound).err() ==
           SolveError::InvalidWarmStart);
    expect(pbqp::solve_exact(*graph, std::nullopt, assumptions, optimum, count_solution, ignore_bound).err() ==
           SolveError::WarmStartOutsideAssumption);
}

void exact_solve_takes_a_configuration() {
    const auto graph = read_graph<double>(CAMPION_TINY_FIXTURE);
    std::vector<std::vector<uint64_t>> solutions;
    std::vector<double> bounds;
    const auto record_solution = [&](double, campion::diplomat::span<const uint64_t> assignment) {
        solutions.emplace_back(assignment.begin(), assignment.end());
    };
    const auto record_bound = [&](double bound) { bounds.push_back(bound); };
    const std::array assumptions{pbqp::Assumption{.kind = pbqp::AssumptionKind::Remove, .node = 1, .option = 0}};
    const std::array<size_t, 2> optimum{1, 1};

    const auto searched = value_of(pbqp::solve_exact(*graph, pbqp::ExactConfig::DfsBabWdegEdac, 60.0, {}, std::nullopt,
                                                     record_solution, record_bound));
    expect(searched->status() == Status::Optimal);
    expect(searched->bound() == searched->cost());
    expect(!solutions.empty() && solutions.back() == std::vector<uint64_t>{1, 1});
    expect(!bounds.empty());

    solutions.clear();
    const auto warm = value_of(pbqp::solve_exact(*graph, pbqp::ExactConfig::DfsBabWdegEdac, std::nullopt, assumptions,
                                                 optimum, record_solution, record_bound));
    expect(has_assignment(*warm, {1, 1}));
    // A warm start is never reported as an improving solution.
    expect(solutions.empty());
    expect(pbqp::solve_exact(*graph, pbqp::ExactConfig::DfsBabWdegEdac, -1.0, {}, std::nullopt, record_solution,
                             record_bound)
               .err() == SolveError::InvalidTimeLimit);

    expect(value_of(pbqp::solve(*graph, Config::DfsBabWdegEdac, std::nullopt))->cost() == 1.75);
    expect(value_of(pbqp::solve(*graph, Config::DfsBabWdegEdacAlt, std::nullopt))->cost() == 1.75);
    expect(value_of(pbqp::solve_exact(*graph, pbqp::ExactConfig::DfsBabWdegEdacAlt, std::nullopt, {}, std::nullopt,
                                      record_solution, record_bound))
               ->status() == Status::Optimal);
}

template <typename Cost> void exact_solve_takes_the_clique_bound(Cost expected_cost) {
    const auto graph = read_graph<Cost>(CAMPION_TINY_FIXTURE);
    std::vector<Cost> bounds;
    const auto ignore_solution = [](Cost, campion::diplomat::span<const uint64_t>) {};
    const auto record_bound = [&](Cost bound) { bounds.push_back(bound); };
    const std::array assumptions{pbqp::Assumption{.kind = pbqp::AssumptionKind::Remove, .node = 1, .option = 0}};
    const std::array<size_t, 2> optimum{1, 1};

    expect(value_of(pbqp::solve(*graph, Config::DfsBabWdegEdacLap, std::nullopt))->cost() == expected_cost);
    const auto solved = value_of(pbqp::solve_exact(*graph, pbqp::ExactConfig::DfsBabWdegEdacLap, 60.0, assumptions,
                                                   optimum, ignore_solution, record_bound));
    expect(solved->status() == Status::Optimal);
    expect(solved->cost() == expected_cost);
    expect(!bounds.empty());
}

void exact_solve_takes_a_local_search_budget() {
    const auto graph = read_graph<double>(CAMPION_TINY_FIXTURE);
    std::vector<double> bounds;
    const auto ignore_solution = [](double, campion::diplomat::span<const uint64_t>) {};
    const auto record_bound = [&](double bound) { bounds.push_back(bound); };
    const std::array assumptions{pbqp::Assumption{.kind = pbqp::AssumptionKind::Remove, .node = 1, .option = 0}};

    expect(value_of(pbqp::solve(*graph, Config::DfsBabWdegEdacLs, std::nullopt))->cost() == 1.75);
    expect(value_of(pbqp::solve_exact(*graph, pbqp::ExactConfig::DfsBabWdegEdacLs, std::nullopt, {}, std::nullopt,
                                      ignore_solution, record_bound))
               ->status() == Status::Optimal);

    bounds.clear();
    const auto seeded = value_of(pbqp::solve_exact(*graph, pbqp::LocalSearchSeed{.moves = 1}, 60.0, assumptions,
                                                   std::nullopt, ignore_solution, record_bound));
    expect(seeded->status() == Status::Optimal);
    expect(has_assignment(*seeded, {1, 1}));
    expect(!bounds.empty());
    expect(pbqp::solve_exact(*graph, pbqp::LocalSearchSeed{.moves = 0}, std::nullopt, {}, std::nullopt, ignore_solution,
                             record_bound)
               .err() == SolveError::InvalidMoves);
}

void exact_solve_runs_parallel_hbfs_on_threads() {
    const auto graph = all_different_graph();
    std::set<std::thread::id> callers;
    std::vector<int64_t> costs;
    const auto record_solution = [&](int64_t cost, campion::diplomat::span<const uint64_t>) {
        callers.insert(std::this_thread::get_id());
        costs.push_back(cost);
    };
    const auto record_bound = [&](int64_t) { callers.insert(std::this_thread::get_id()); };
    const std::array<size_t, 4> costly_start{0, 0, 0, 0};

    // The warm start costs 30, so the workers find the improving solutions.
    const auto searched = value_of(pbqp::solve_exact(*graph, pbqp::ParallelHbfs{.threads = 2}, 60.0, {}, costly_start,
                                                     record_solution, record_bound));
    expect(searched->status() == Status::Optimal);
    expect(searched->cost() == 10);
    expect(searched->bound() == searched->cost());
    expect(!costs.empty() && costs.back() == 10);
    expect(callers == std::set{std::this_thread::get_id()});

    const auto tiny = read_graph<double>(CAMPION_TINY_FIXTURE);
    const auto ignore_solution = [](double, campion::diplomat::span<const uint64_t>) {};
    const auto ignore_bound = [](double) {};
    const std::array assumptions{
        pbqp::Assumption{.kind = pbqp::AssumptionKind::Assign, .node = 0, .option = 0},
        pbqp::Assumption{.kind = pbqp::AssumptionKind::Remove, .node = 1, .option = 0},
    };
    const auto assumed = value_of(pbqp::solve_exact(*tiny, pbqp::ParallelHbfs{.threads = 2}, std::nullopt, assumptions,
                                                    std::nullopt, ignore_solution, ignore_bound));
    expect(assumed->status() == Status::Optimal);
    expect(has_assignment(*assumed, {0, 1}));
    expect(pbqp::solve_exact(*tiny, pbqp::ParallelHbfs{.threads = 0}, std::nullopt, {}, std::nullopt, ignore_solution,
                             ignore_bound)
               .err() == SolveError::InvalidThreads);
}

void exact_solve_stops_when_another_thread_cancels() {
    const auto graph = all_different_graph();
    const auto ignore_solution = [](int64_t, campion::diplomat::span<const uint64_t>) {};
    const auto ignore_bound = [](int64_t) {};
    const auto unheld = campion::Cancellation::create();
    const auto finished = value_of(pbqp::solve_exact(*graph, pbqp::ExactConfig::DfsBabWdegEdac, *unheld, std::nullopt,
                                                     {}, std::nullopt, ignore_solution, ignore_bound));
    expect(finished->status() == Status::Optimal);

    // The thread cancels at the RN seed's solution, before the search's first
    // node, and is joined there, so no timing decides the result.
    const auto cancellation = campion::Cancellation::create();
    std::vector<int64_t> costs;
    const auto cancel_at_first = [&](int64_t cost, campion::diplomat::span<const uint64_t>) {
        costs.push_back(cost);
        if (costs.size() == 1) {
            std::thread([&] { cancellation->cancel(); }).join();
        }
    };
    const auto cancelled = value_of(pbqp::solve_exact(*graph, pbqp::ExactConfig::DfsBabWdegEdac, *cancellation,
                                                      std::nullopt, {}, std::nullopt, cancel_at_first, ignore_bound));
    expect(cancellation->is_cancelled());
    expect(cancelled->status() == Status::Feasible);
    expect(costs.size() == 1 && cancelled->cost() == costs.back());
}

void fusion_finds_a_solution_and_repeats_for_a_seed_and_node_limit() {
    const auto graph = all_different_graph();

    const auto first = value_of(pbqp::solve_fusion(*graph, 7, std::nullopt, 10'000));
    const auto second = value_of(pbqp::solve_fusion(*graph, 7, 60.0, 10'000));

    // Fusion proves nothing, so it reports no bound.
    expect(first->status() == Status::Feasible);
    expect(first->cost() == 10);
    expect(!first->bound().has_value());
    const auto assignment = first->assignment();
    expect(assignment.has_value() && has_assignment(*second, {assignment->begin(), assignment->end()}));
    expect(second->statistics().nodes == first->statistics().nodes);
    expect(pbqp::solve_fusion(*graph, 7, -1.0, std::nullopt).err() == SolveError::InvalidTimeLimit);

    const auto fixture = value_of(pbqp::solve(*read_graph<double>(CAMPION_TINY_FIXTURE), Config::Fusion, std::nullopt));
    expect(fixture->status() == Status::Feasible);
    expect(fixture->cost() == 1.75);
}

template <typename Cost> void forbidden_cost_excludes_an_option_pair() {
    auto builder = CostType<Cost>::Builder::create();
    const std::array<Cost, 2> first_costs{0, 10};
    const std::array<Cost, 2> second_costs{5, 0};
    const auto first = value_of(builder->add_node(first_costs));
    const auto second = value_of(builder->add_node(second_costs));
    // Rows belong to `first`: the transpose of this matrix would allow [0, 1] at cost 0.
    const std::array<Cost, 4> matrix{0, CostType<Cost>::forbidden, 0, 0};
    value_of(builder->add_edge(first, second, 2, 2, matrix));

    const auto result = solve(*value_of(builder->build()));

    expect(result->status() == Status::Optimal);
    expect(has_assignment(*result, {0, 0}));
    expect(result->cost() == Cost{5});
}

template <typename Cost> void graph_with_only_forbidden_options_is_infeasible() {
    auto builder = CostType<Cost>::Builder::create();
    const std::array<Cost, 2> costs{CostType<Cost>::forbidden, CostType<Cost>::forbidden};
    value_of(builder->add_node(costs));

    const auto result = solve(*value_of(builder->build()));

    expect(result->status() == Status::Infeasible);
    expect(!result->assignment().has_value());
    expect(!result->cost().has_value());
    expect(!result->bound().has_value());
}

void builder_refusals_are_typed() {
    const std::array<double, 4> two_by_two{};
    const std::array<double, 6> three_by_two{};
    const std::array<double, 1> not_a_number{nan};
    const std::array<double, 1> negative_infinity{-infinity};
    const std::array<campion::diplomat::string_view_for_slice, 1> one_label{"only"};
    const std::array<campion::diplomat::string_view_for_slice, 2> invalid_labels{"valid", "\xff"};

    expect(float_builder()->add_node({}).err() == BuildError::EmptyDomain);
    expect(float_builder()->add_node(not_a_number).err() == BuildError::InvalidCost);
    expect(float_builder()->add_node(negative_infinity).err() == BuildError::InvalidCost);
    expect(float_builder()->add_edge(0, 0, 2, 2, two_by_two).err() == BuildError::SelfEdge);
    expect(float_builder()->add_edge(0, 2, 2, 2, two_by_two).err() == BuildError::UnknownNode);
    expect(float_builder()->label_node(2, "unknown").err() == BuildError::UnknownNode);
    expect(float_builder()->add_edge(0, 1, 2, 3, two_by_two).err() == BuildError::MatrixSize);
    expect(float_builder()->add_edge(0, 1, 3, 2, three_by_two).err() == BuildError::MatrixShape);
    expect(float_builder()->label_options(0, one_label).err() == BuildError::OptionLabelCount);
    expect(float_builder()->label_node(0, "\xff").err() == BuildError::InvalidLabel);
    expect(float_builder()->label_options(0, invalid_labels).err() == BuildError::InvalidLabel);
}

void build_refuses_costs_that_could_reach_infinity() {
    auto builder = pbqp::Int64GraphBuilder::create();
    const std::array<int64_t, 1> costs{4'611'686'018'427'387'904}; // 2^62
    value_of(builder->add_node(costs));
    value_of(builder->add_node(costs));

    expect(builder->build().err() == BuildError::CostRange);
    expect(builder->label_node(0, "gone").err() == BuildError::UnknownNode);
}

void build_empties_the_builder() {
    auto builder = float_builder();
    value_of(builder->build());

    expect(builder->label_node(0, "gone").err() == BuildError::UnknownNode);
    const std::array<double, 1> costs{1.0};
    expect(builder->add_node(costs).ok() == size_t{0});
    expect(value_of(builder->build())->node_count() == 1);
}

void solver_refuses_too_many_assignments() {
    auto builder = pbqp::Int64GraphBuilder::create();
    const std::array<int64_t, 2> costs{};
    for (int node = 0; node < 31; ++node) {
        value_of(builder->add_node(costs));
    }
    const auto graph = value_of(builder->build());

    expect(pbqp::solve(*graph, Config::BruteForce, std::nullopt).err() == SolveError::TooManyAssignments);
}

void reaching_the_time_limit_is_a_result() {
    const auto graph = value_of(float_builder()->build());

    const auto result = value_of(pbqp::solve(*graph, Config::BruteForce, 0.0));

    expect(result->status() == Status::Unknown);
    expect(!result->assignment().has_value());
}

void invalid_time_limits_are_refused() {
    const auto graph = value_of(float_builder()->build());

    for (const double time_limit : {-1.0, nan, infinity}) {
        expect(pbqp::solve(*graph, Config::BruteForce, time_limit).err() == SolveError::InvalidTimeLimit);
    }
}

void labels_reach_the_graph() {
    auto builder = float_builder();
    const std::array<campion::diplomat::string_view_for_slice, 2> labels{"left", "right"};
    value_of(builder->label_node(0, "first"));
    value_of(builder->label_options(1, labels));

    const auto graph = value_of(builder->build());

    expect(graph->node_label(0) == "first");
    expect(!graph->node_label(1).has_value());
    expect(!graph->node_label(2).has_value());
    expect(graph->option_label(1, 1) == "right");
    expect(!graph->option_label(0, 0).has_value());
    expect(!graph->option_label(1, 2).has_value());
    expect(!graph->option_label(2, 0).has_value());
}

void empty_graph_has_an_empty_optimal_assignment() {
    const auto graph = value_of(pbqp::Int64GraphBuilder::create()->build());

    const auto result = solve(*graph);

    expect(result->status() == Status::Optimal);
    expect(result->cost() == 0);
    expect(has_assignment(*result, {}));
}

void opengm_files_are_read() {
    std::ifstream file(CAMPION_OPENGM_FIXTURE, std::ios::binary);
    expect(file.is_open());
    const std::vector<uint8_t> bytes{std::istreambuf_iterator<char>(file), std::istreambuf_iterator<char>()};

    // The lowest of the 24 costs that crates/campion-pbqp/src/formats/opengm/tests.rs checks.
    const auto kept = solve(*value_of(pbqp::Float64Graph::read_opengm(bytes)));
    expect(kept->cost() == 2.125);
    expect(has_assignment(*kept, {1, 0, 0}));
    const auto scaled = solve(*value_of(pbqp::Int64Graph::read_opengm(bytes)));
    expect(scaled->cost() == 2'125'000);
    expect(has_assignment(*scaled, {1, 0, 0}));

    const std::array<uint8_t, 4> text{'g', 'r', 'i', 'd'};
    expect(pbqp::Int64Graph::read_opengm(text).err() == pbqp::ReadError::Layout);
}

void builder_panic_is_returned_as_an_error() {
    auto builder = pbqp::Int64GraphBuilder::create();
    const std::array<int64_t, 1> costs{1};

    campion_test_panic_on_next_call();
    expect(builder->add_node(costs).err() == BuildError::Panic);

    expect(builder->add_node(costs).is_ok());
}

void solve_panic_is_returned_as_an_error() {
    const auto graph = value_of(float_builder()->build());

    campion_test_panic_on_next_call();
    expect(pbqp::solve(*graph, Config::BruteForce, std::nullopt).err() == SolveError::Panic);

    expect(solve(*graph)->status() == Status::Optimal);
}

} // namespace

/// Returns the first line of the file at `path`.
std::string first_line(const std::filesystem::path &path) {
    std::ifstream file(path);
    std::string line;
    std::getline(file, line);
    return line;
}

void exact_solve_writes_a_proof_for_int64_costs() {
    const auto directory = std::filesystem::temp_directory_path() / "campion-smoke-proof";
    std::filesystem::create_directories(directory);
    const auto opb = (directory / "model.opb").string();
    const auto proof = (directory / "solve.pbp").string();
    const std::array assumptions{pbqp::Assumption{.kind = pbqp::AssumptionKind::Remove, .node = 1, .option = 0}};

    const auto result = value_of(pbqp::solve_exact_with_proof(*read_graph<int64_t>(CAMPION_TINY_FIXTURE),
                                                              pbqp::ExactConfig::DfsBabWdegEdac, std::nullopt,
                                                              assumptions, std::nullopt, opb, proof));
    expect(result->status() == Status::Optimal);
    expect(result->cost() == 1'750'000);
    expect(first_line(opb).starts_with("* #variable="));
    expect(first_line(proof).starts_with("pseudo-Boolean proof version"));

    const auto bounded = value_of(pbqp::solve_exact_with_proof(*read_graph<int64_t>(CAMPION_TINY_FIXTURE),
                                                               pbqp::ExactConfig::DfsBabWdegEdacLap, std::nullopt,
                                                               assumptions, std::nullopt, opb, proof));
    expect(bounded->status() == Status::Optimal);
    expect(first_line(proof).starts_with("pseudo-Boolean proof version"));

    const auto seeded = value_of(pbqp::solve_exact_with_proof(*read_graph<int64_t>(CAMPION_TINY_FIXTURE),
                                                              pbqp::LocalSearchSeed{.moves = 100}, std::nullopt,
                                                              assumptions, std::nullopt, opb, proof));
    expect(seeded->status() == Status::Optimal);
    expect(first_line(proof).starts_with("pseudo-Boolean proof version"));

    // A refused solve leaves an existing file as it was and creates no other.
    std::ofstream(opb) << "kept";
    std::filesystem::remove(proof);
    const std::array missing{pbqp::Assumption{.kind = pbqp::AssumptionKind::Assign, .node = 2, .option = 0}};
    expect(pbqp::solve_exact_with_proof(*read_graph<int64_t>(CAMPION_TINY_FIXTURE), pbqp::ExactConfig::DfsBab,
                                        std::nullopt, missing, std::nullopt, opb, proof)
               .err() == SolveError::InvalidAssumption);
    expect(pbqp::solve_exact_with_proof(*read_graph<double>(CAMPION_TINY_FIXTURE), pbqp::ExactConfig::DfsBab,
                                        std::nullopt, {}, std::nullopt, opb, proof)
               .err() == SolveError::InexactCosts);
    expect(pbqp::solve_exact_with_proof(*read_graph<int64_t>(CAMPION_TINY_FIXTURE), pbqp::ExactConfig::DfsBab,
                                        std::nullopt, {}, std::nullopt, opb, opb)
               .err() == SolveError::SameProofFile);
    expect(pbqp::solve_exact_with_proof(*read_graph<int64_t>(CAMPION_TINY_FIXTURE), pbqp::LocalSearchSeed{.moves = 0},
                                        std::nullopt, {}, std::nullopt, opb, proof)
               .err() == SolveError::InvalidMoves);
    expect(first_line(opb) == "kept");
    expect(!std::filesystem::exists(proof));
    expect(pbqp::solve_exact_with_proof(*read_graph<int64_t>(CAMPION_TINY_FIXTURE), pbqp::ExactConfig::DfsBab,
                                        std::nullopt, {}, std::nullopt, (directory / "missing" / "model.opb").string(),
                                        proof)
               .err() == SolveError::Io);
    std::filesystem::remove_all(directory);
}

int main() try {
    expect(campion::version() == CAMPION_EXPECTED_VERSION);

    // The CLI's run record holds this cost at six digits.
    solves_the_cli_fixture<int64_t>(1'750'000);
    // Every cost in the fixture is a multiple of 0.25, so the sum is exact.
    solves_the_cli_fixture<double>(1.75);
    heuristic_solves_the_cli_fixture();
    exact_solve_reports_progress_and_the_bound<int64_t>(1'750'000);
    exact_solve_reports_progress_and_the_bound<double>(1.75);
    exact_solve_takes_assumptions_and_a_warm_start();
    exact_solve_takes_a_configuration();
    exact_solve_takes_the_clique_bound<int64_t>(1'750'000);
    exact_solve_takes_the_clique_bound<double>(1.75);
    exact_solve_takes_a_local_search_budget();
    exact_solve_runs_parallel_hbfs_on_threads();
    exact_solve_stops_when_another_thread_cancels();
    fusion_finds_a_solution_and_repeats_for_a_seed_and_node_limit();
    exact_solve_writes_a_proof_for_int64_costs();

    forbidden_cost_excludes_an_option_pair<int64_t>();
    forbidden_cost_excludes_an_option_pair<double>();
    graph_with_only_forbidden_options_is_infeasible<int64_t>();
    graph_with_only_forbidden_options_is_infeasible<double>();
    builder_refusals_are_typed();
    build_refuses_costs_that_could_reach_infinity();
    build_empties_the_builder();
    solver_refuses_too_many_assignments();
    opengm_files_are_read();
    reaching_the_time_limit_is_a_result();
    invalid_time_limits_are_refused();
    labels_reach_the_graph();
    empty_graph_has_an_empty_optimal_assignment();
    builder_panic_is_returned_as_an_error();
    solve_panic_is_returned_as_an_error();

    return failures == 0 ? EXIT_SUCCESS : EXIT_FAILURE;
} catch (const std::exception &error) {
    std::cerr << error.what() << '\n';
    return EXIT_FAILURE;
}
