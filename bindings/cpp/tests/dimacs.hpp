#pragma once

#include "check.hpp"

#include <campion/graph/ForestError.hpp>

#include <cstdint>
#include <fstream>
#include <limits>
#include <sstream>
#include <string>
#include <vector>

/// A graph's edges and their costs, as they appear in a DIMACS `p edge` or
/// `p max` file.
struct EdgeList {
    uint32_t node_count = 0;
    std::vector<uint32_t> sources;
    std::vector<uint32_t> targets;
    std::vector<int64_t> costs;
};

/// Reads the edges of a DIMACS `p edge` file, or the arcs of a `p max` file,
/// with 0-based ends and a cost of 1 where an edge has none.
inline EdgeList read_edges(const std::string &path) {
    EdgeList edges;
    std::ifstream file(path);
    expect(file.is_open());
    for (std::string line; std::getline(file, line);) {
        std::istringstream tokens(line);
        std::string keyword;
        tokens >> keyword;
        if (keyword == "p") {
            std::string format;
            tokens >> format >> edges.node_count;
        } else if (keyword == "e" || keyword == "a") {
            uint32_t source = 0;
            uint32_t target = 0;
            int64_t cost = 1;
            tokens >> source >> target >> cost;
            edges.sources.push_back(source - 1);
            edges.targets.push_back(target - 1);
            edges.costs.push_back(cost);
        }
    }
    return edges;
}

/// The 0-based source and sink of a DIMACS `p max` file.
struct Terminals {
    uint32_t source = 0;
    uint32_t sink = 0;
};

inline Terminals read_terminals(const std::string &path) {
    Terminals terminals;
    std::ifstream file(path);
    expect(file.is_open());
    for (std::string line; std::getline(file, line);) {
        std::istringstream tokens(line);
        std::string keyword;
        uint32_t node = 0;
        std::string kind;
        tokens >> keyword >> node >> kind;
        if (keyword == "n") {
            (kind == "s" ? terminals.source : terminals.sink) = node - 1;
        }
    }
    return terminals;
}

/// Returns the 0-based nodes that the `n` lines of a DIMACS `p asn` file name,
/// which are the left side.
inline std::vector<uint32_t> read_left_nodes(const std::string &path) {
    std::vector<uint32_t> nodes;
    std::ifstream file(path);
    expect(file.is_open());
    for (std::string line; std::getline(file, line);) {
        std::istringstream tokens(line);
        std::string keyword;
        uint32_t node = 0;
        tokens >> keyword >> node;
        if (keyword == "n") {
            nodes.push_back(node - 1);
        }
    }
    return nodes;
}

/// Returns `costs` as doubles, with `INF` as infinity.
inline std::vector<double> as_doubles(const std::vector<int64_t> &costs) {
    std::vector<double> doubles;
    doubles.reserve(costs.size());
    for (const int64_t cost : costs) {
        doubles.push_back(cost == campion::graph::INF ? std::numeric_limits<double>::infinity()
                                                      : static_cast<double>(cost));
    }
    return doubles;
}
