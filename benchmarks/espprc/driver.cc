// Solves the pricing rounds of one shared instance with ESPPRC's BiDirectional solver.
//
// benchmarks/espprc_reference.py writes the instance and runs this driver. It reads the
// instance file of that script, with whitespace-separated numbers:
//
//   nodes edges resources source sink
//   budget per resource
//   per edge: tail head, then its consumption of each resource
//   rounds
//   per round: one cost per edge, in edge order
//
// For each round it builds a solver, configures it as ESPPRC's Python wrapper
// `solve_espprc` would (elementary, both directions, no SRI floor costs, no time limit
// or threshold, serial, bounds pruning, bitwise visited sets, the given critical
// resource), and times `run()` alone. It prints one JSON line per round with the path
// as node ids, the cost, the seconds, and with --profile ESPPRC's dominance, extension
// and joining counters. Profiling adds timers to the search, so timed runs omit it.
//
// Usage: espprc-driver INSTANCE CRITICAL_RESOURCE [--profile]

#include "src/cc/bidirectional.h"

#include <chrono>
#include <cstddef>
#include <fstream>
#include <iostream>
#include <stdexcept>
#include <string>
#include <vector>

namespace {

struct Edge {
    int tail;
    int head;
    std::vector<double> consumption;
};

struct Instance {
    int nodes = 0;
    int source = 0;
    int sink = 0;
    std::vector<double> budgets;
    std::vector<Edge> edges;
    std::vector<std::vector<double>> round_costs;
};

Instance read_instance(const std::string &path) {
    std::ifstream in(path);
    if (!in) {
        throw std::runtime_error("cannot open " + path);
    }
    Instance instance;
    std::size_t edges = 0;
    std::size_t resources = 0;
    in >> instance.nodes >> edges >> resources >> instance.source >> instance.sink;
    instance.budgets.resize(resources);
    for (double &budget : instance.budgets) {
        in >> budget;
    }
    instance.edges.resize(edges);
    for (Edge &edge : instance.edges) {
        in >> edge.tail >> edge.head;
        edge.consumption.resize(resources);
        for (double &used : edge.consumption) {
            in >> used;
        }
    }
    std::size_t rounds = 0;
    in >> rounds;
    instance.round_costs.assign(rounds, std::vector<double>(edges));
    for (std::vector<double> &costs : instance.round_costs) {
        for (double &cost : costs) {
            in >> cost;
        }
    }
    if (!in) {
        throw std::runtime_error("malformed instance " + path);
    }
    return instance;
}

void print_counters(const char *name, const std::vector<const char *> &keys, const std::vector<double> &values) {
    std::cout << ", \"" << name << "\": {";
    for (std::size_t index = 0; index < keys.size(); ++index) {
        std::cout << (index == 0 ? "" : ", ") << '"' << keys[index] << "\": " << values[index];
    }
    std::cout << '}';
}

void solve_round(const Instance &instance, std::size_t round, int critical_resource, bool profile) {
    const std::vector<double> minima(instance.budgets.size(), 0.0);
    const std::vector<double> no_floor_costs(instance.budgets.size(), 0.0);
    bidirectional::BiDirectional solver(instance.nodes, static_cast<int>(instance.edges.size()), instance.source,
                                        instance.sink, instance.budgets, minima, no_floor_costs);
    solver.setCollectPaths(false);
    solver.setProfileDominance(profile);
    solver.setProfileExtension(profile);
    solver.setProfileJoining(profile);
    solver.setElementary(true);
    solver.setBoundsPruning(true);
    solver.setCriticalRes(critical_resource);
    solver.setBitwiseElementary(true, instance.nodes);
    std::vector<int> node_ids;
    for (int node = 0; node < instance.nodes; ++node) {
        node_ids.push_back(node);
    }
    solver.addNodes(node_ids);
    const std::vector<double> &costs = instance.round_costs[round];
    for (std::size_t index = 0; index < instance.edges.size(); ++index) {
        const Edge &edge = instance.edges[index];
        solver.addEdge(edge.tail, edge.head, costs[index], edge.consumption);
    }

    const auto start = std::chrono::steady_clock::now();
    solver.run();
    const std::chrono::duration<double> elapsed = std::chrono::steady_clock::now() - start;

    const std::vector<int> path = solver.getPath();
    std::cout << "{\"round\": " << round << ", \"path\": [";
    for (std::size_t index = 0; index < path.size(); ++index) {
        std::cout << (index == 0 ? "" : ", ") << path[index];
    }
    // An empty path means that ESPPRC found none; its cost is then not meaningful.
    std::cout << "], \"cost\": ";
    if (path.empty()) {
        std::cout << "null";
    } else {
        std::cout << solver.getTotalCost();
    }
    std::cout << ", \"seconds\": " << elapsed.count();
    if (profile) {
        print_counters(
            "dominance",
            {"queries", "label_pairs", "exact_checks", "bucket_checks", "bucket_directions_skipped", "seconds"},
            solver.getDominanceStats());
        print_counters("extension",
                       {"labels_processed", "arcs_considered", "eligible_extensions", "full_extensions",
                        "bucket_rejections", "infeasible_extensions", "cache_hits", "cache_rebuilds", "parallel_labels",
                        "generation_seconds", "total_seconds", "parallel_batches", "prepared_labels",
                        "prepared_extensions", "discarded_labels"},
                       solver.getExtensionStats());
        print_counters("joining",
                       {"group_checks", "groups_skipped", "blocks_skipped", "label_pairs", "full_merges",
                        "resource_shortcuts", "seconds", "parallel_batches", "parallel_pairs", "speculative_records"},
                       solver.getJoiningStats());
    }
    std::cout << '}' << std::endl;
}

} // namespace

int main(int argc, char **argv) {
    if (argc < 3 || argc > 4 || (argc == 4 && std::string(argv[3]) != "--profile")) {
        std::cerr << "usage: espprc-driver INSTANCE CRITICAL_RESOURCE [--profile]\n";
        return 2;
    }
    try {
        const Instance instance = read_instance(argv[1]);
        const int critical_resource = std::stoi(argv[2]);
        const bool profile = argc == 4;
        std::cout.precision(17);
        for (std::size_t round = 0; round < instance.round_costs.size(); ++round) {
            solve_round(instance, round, critical_resource, profile);
        }
    } catch (const std::exception &error) {
        std::cerr << "espprc-driver: " << error.what() << '\n';
        return 1;
    }
    return 0;
}
