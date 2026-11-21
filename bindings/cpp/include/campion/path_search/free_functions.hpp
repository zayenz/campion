#ifndef CAMPION_path_search_free_functions_HPP
#define CAMPION_path_search_free_functions_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "../graph/Digraph.hpp"
#include "../graph/Graph.hpp"
#include "Float64AllPairsOutcome.hpp"
#include "Float64LongestPathsOutcome.hpp"
#include "Float64ShortestPathsOutcome.hpp"
#include "Int64AllPairsOutcome.hpp"
#include "Int64LongestPathsOutcome.hpp"
#include "Int64ShortestPathsOutcome.hpp"
#include "MeanCycleOutcome.hpp"
#include "PathError.hpp"
#include "RatioCycleOutcome.hpp"
#include "SimplePaths.hpp"


namespace campion::path_search {
namespace capi {
    extern "C" {

    typedef struct campion_path_search_bellman_ford_directed_float64_result {union {campion::path_search::capi::Float64ShortestPathsOutcome* ok; campion::path_search::capi::PathError err;}; bool is_ok;} campion_path_search_bellman_ford_directed_float64_result;
    campion_path_search_bellman_ford_directed_float64_result campion_path_search_bellman_ford_directed_float64(const campion::graph::capi::Digraph* graph, campion::diplomat::capi::DiplomatF64View weights, uint32_t source);

    typedef struct campion_path_search_bellman_ford_directed_int64_result {union {campion::path_search::capi::Int64ShortestPathsOutcome* ok; campion::path_search::capi::PathError err;}; bool is_ok;} campion_path_search_bellman_ford_directed_int64_result;
    campion_path_search_bellman_ford_directed_int64_result campion_path_search_bellman_ford_directed_int64(const campion::graph::capi::Digraph* graph, campion::diplomat::capi::DiplomatI64View weights, uint32_t source);

    typedef struct campion_path_search_bellman_ford_undirected_float64_result {union {campion::path_search::capi::Float64ShortestPathsOutcome* ok; campion::path_search::capi::PathError err;}; bool is_ok;} campion_path_search_bellman_ford_undirected_float64_result;
    campion_path_search_bellman_ford_undirected_float64_result campion_path_search_bellman_ford_undirected_float64(const campion::graph::capi::Graph* graph, campion::diplomat::capi::DiplomatF64View weights, uint32_t source);

    typedef struct campion_path_search_bellman_ford_undirected_int64_result {union {campion::path_search::capi::Int64ShortestPathsOutcome* ok; campion::path_search::capi::PathError err;}; bool is_ok;} campion_path_search_bellman_ford_undirected_int64_result;
    campion_path_search_bellman_ford_undirected_int64_result campion_path_search_bellman_ford_undirected_int64(const campion::graph::capi::Graph* graph, campion::diplomat::capi::DiplomatI64View weights, uint32_t source);

    typedef struct campion_path_search_dag_longest_paths_directed_float64_result {union {campion::path_search::capi::Float64LongestPathsOutcome* ok; campion::path_search::capi::PathError err;}; bool is_ok;} campion_path_search_dag_longest_paths_directed_float64_result;
    campion_path_search_dag_longest_paths_directed_float64_result campion_path_search_dag_longest_paths_directed_float64(const campion::graph::capi::Digraph* graph, campion::diplomat::capi::DiplomatF64View weights, uint32_t source);

    typedef struct campion_path_search_dag_longest_paths_directed_int64_result {union {campion::path_search::capi::Int64LongestPathsOutcome* ok; campion::path_search::capi::PathError err;}; bool is_ok;} campion_path_search_dag_longest_paths_directed_int64_result;
    campion_path_search_dag_longest_paths_directed_int64_result campion_path_search_dag_longest_paths_directed_int64(const campion::graph::capi::Digraph* graph, campion::diplomat::capi::DiplomatI64View weights, uint32_t source);

    typedef struct campion_path_search_dag_longest_paths_undirected_float64_result {union {campion::path_search::capi::Float64LongestPathsOutcome* ok; campion::path_search::capi::PathError err;}; bool is_ok;} campion_path_search_dag_longest_paths_undirected_float64_result;
    campion_path_search_dag_longest_paths_undirected_float64_result campion_path_search_dag_longest_paths_undirected_float64(const campion::graph::capi::Graph* graph, campion::diplomat::capi::DiplomatF64View weights, uint32_t source);

    typedef struct campion_path_search_dag_longest_paths_undirected_int64_result {union {campion::path_search::capi::Int64LongestPathsOutcome* ok; campion::path_search::capi::PathError err;}; bool is_ok;} campion_path_search_dag_longest_paths_undirected_int64_result;
    campion_path_search_dag_longest_paths_undirected_int64_result campion_path_search_dag_longest_paths_undirected_int64(const campion::graph::capi::Graph* graph, campion::diplomat::capi::DiplomatI64View weights, uint32_t source);

    typedef struct campion_path_search_dag_shortest_paths_directed_float64_result {union {campion::path_search::capi::Float64ShortestPathsOutcome* ok; campion::path_search::capi::PathError err;}; bool is_ok;} campion_path_search_dag_shortest_paths_directed_float64_result;
    campion_path_search_dag_shortest_paths_directed_float64_result campion_path_search_dag_shortest_paths_directed_float64(const campion::graph::capi::Digraph* graph, campion::diplomat::capi::DiplomatF64View weights, uint32_t source);

    typedef struct campion_path_search_dag_shortest_paths_directed_int64_result {union {campion::path_search::capi::Int64ShortestPathsOutcome* ok; campion::path_search::capi::PathError err;}; bool is_ok;} campion_path_search_dag_shortest_paths_directed_int64_result;
    campion_path_search_dag_shortest_paths_directed_int64_result campion_path_search_dag_shortest_paths_directed_int64(const campion::graph::capi::Digraph* graph, campion::diplomat::capi::DiplomatI64View weights, uint32_t source);

    typedef struct campion_path_search_dag_shortest_paths_undirected_float64_result {union {campion::path_search::capi::Float64ShortestPathsOutcome* ok; campion::path_search::capi::PathError err;}; bool is_ok;} campion_path_search_dag_shortest_paths_undirected_float64_result;
    campion_path_search_dag_shortest_paths_undirected_float64_result campion_path_search_dag_shortest_paths_undirected_float64(const campion::graph::capi::Graph* graph, campion::diplomat::capi::DiplomatF64View weights, uint32_t source);

    typedef struct campion_path_search_dag_shortest_paths_undirected_int64_result {union {campion::path_search::capi::Int64ShortestPathsOutcome* ok; campion::path_search::capi::PathError err;}; bool is_ok;} campion_path_search_dag_shortest_paths_undirected_int64_result;
    campion_path_search_dag_shortest_paths_undirected_int64_result campion_path_search_dag_shortest_paths_undirected_int64(const campion::graph::capi::Graph* graph, campion::diplomat::capi::DiplomatI64View weights, uint32_t source);

    typedef struct campion_path_search_floyd_warshall_directed_float64_result {union {campion::path_search::capi::Float64AllPairsOutcome* ok; campion::path_search::capi::PathError err;}; bool is_ok;} campion_path_search_floyd_warshall_directed_float64_result;
    campion_path_search_floyd_warshall_directed_float64_result campion_path_search_floyd_warshall_directed_float64(const campion::graph::capi::Digraph* graph, campion::diplomat::capi::DiplomatF64View weights);

    typedef struct campion_path_search_floyd_warshall_directed_int64_result {union {campion::path_search::capi::Int64AllPairsOutcome* ok; campion::path_search::capi::PathError err;}; bool is_ok;} campion_path_search_floyd_warshall_directed_int64_result;
    campion_path_search_floyd_warshall_directed_int64_result campion_path_search_floyd_warshall_directed_int64(const campion::graph::capi::Digraph* graph, campion::diplomat::capi::DiplomatI64View weights);

    typedef struct campion_path_search_floyd_warshall_undirected_float64_result {union {campion::path_search::capi::Float64AllPairsOutcome* ok; campion::path_search::capi::PathError err;}; bool is_ok;} campion_path_search_floyd_warshall_undirected_float64_result;
    campion_path_search_floyd_warshall_undirected_float64_result campion_path_search_floyd_warshall_undirected_float64(const campion::graph::capi::Graph* graph, campion::diplomat::capi::DiplomatF64View weights);

    typedef struct campion_path_search_floyd_warshall_undirected_int64_result {union {campion::path_search::capi::Int64AllPairsOutcome* ok; campion::path_search::capi::PathError err;}; bool is_ok;} campion_path_search_floyd_warshall_undirected_int64_result;
    campion_path_search_floyd_warshall_undirected_int64_result campion_path_search_floyd_warshall_undirected_int64(const campion::graph::capi::Graph* graph, campion::diplomat::capi::DiplomatI64View weights);

    typedef struct campion_path_search_johnson_directed_float64_result {union {campion::path_search::capi::Float64AllPairsOutcome* ok; campion::path_search::capi::PathError err;}; bool is_ok;} campion_path_search_johnson_directed_float64_result;
    campion_path_search_johnson_directed_float64_result campion_path_search_johnson_directed_float64(const campion::graph::capi::Digraph* graph, campion::diplomat::capi::DiplomatF64View weights);

    typedef struct campion_path_search_johnson_directed_int64_result {union {campion::path_search::capi::Int64AllPairsOutcome* ok; campion::path_search::capi::PathError err;}; bool is_ok;} campion_path_search_johnson_directed_int64_result;
    campion_path_search_johnson_directed_int64_result campion_path_search_johnson_directed_int64(const campion::graph::capi::Digraph* graph, campion::diplomat::capi::DiplomatI64View weights);

    typedef struct campion_path_search_johnson_undirected_float64_result {union {campion::path_search::capi::Float64AllPairsOutcome* ok; campion::path_search::capi::PathError err;}; bool is_ok;} campion_path_search_johnson_undirected_float64_result;
    campion_path_search_johnson_undirected_float64_result campion_path_search_johnson_undirected_float64(const campion::graph::capi::Graph* graph, campion::diplomat::capi::DiplomatF64View weights);

    typedef struct campion_path_search_johnson_undirected_int64_result {union {campion::path_search::capi::Int64AllPairsOutcome* ok; campion::path_search::capi::PathError err;}; bool is_ok;} campion_path_search_johnson_undirected_int64_result;
    campion_path_search_johnson_undirected_int64_result campion_path_search_johnson_undirected_int64(const campion::graph::capi::Graph* graph, campion::diplomat::capi::DiplomatI64View weights);

    typedef struct campion_path_search_min_mean_cycle_result {union {campion::path_search::capi::MeanCycleOutcome* ok; campion::path_search::capi::PathError err;}; bool is_ok;} campion_path_search_min_mean_cycle_result;
    campion_path_search_min_mean_cycle_result campion_path_search_min_mean_cycle(const campion::graph::capi::Digraph* graph, campion::diplomat::capi::DiplomatI64View weights);

    typedef struct campion_path_search_min_ratio_cycle_result {union {campion::path_search::capi::RatioCycleOutcome* ok; campion::path_search::capi::PathError err;}; bool is_ok;} campion_path_search_min_ratio_cycle_result;
    campion_path_search_min_ratio_cycle_result campion_path_search_min_ratio_cycle(const campion::graph::capi::Digraph* graph, campion::diplomat::capi::DiplomatI64View weights, campion::diplomat::capi::DiplomatI64View times);

    typedef struct campion_path_search_yen_directed_result {union {campion::path_search::capi::SimplePaths* ok; campion::path_search::capi::PathError err;}; bool is_ok;} campion_path_search_yen_directed_result;
    campion_path_search_yen_directed_result campion_path_search_yen_directed(const campion::graph::capi::Digraph* graph, campion::diplomat::capi::DiplomatI64View weights, uint32_t source, uint32_t target, size_t k);

    typedef struct campion_path_search_yen_undirected_result {union {campion::path_search::capi::SimplePaths* ok; campion::path_search::capi::PathError err;}; bool is_ok;} campion_path_search_yen_undirected_result;
    campion_path_search_yen_undirected_result campion_path_search_yen_undirected(const campion::graph::capi::Graph* graph, campion::diplomat::capi::DiplomatI64View weights, uint32_t source, uint32_t target, size_t k);

    } // extern "C"
} // namespace capi
} // namespace

namespace campion::path_search {

inline campion::diplomat::result<std::unique_ptr<campion::path_search::Float64ShortestPathsOutcome>, campion::path_search::PathError> bellman_ford(const campion::graph::Digraph& graph, campion::diplomat::span<const double> weights, uint32_t source) {
    auto result = campion::path_search::capi::campion_path_search_bellman_ford_directed_float64(graph.AsFFI(),
        {weights.data(), weights.size()},
        source);
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::path_search::Float64ShortestPathsOutcome>, campion::path_search::PathError>(campion::diplomat::Ok<std::unique_ptr<campion::path_search::Float64ShortestPathsOutcome>>(std::unique_ptr<campion::path_search::Float64ShortestPathsOutcome>(campion::path_search::Float64ShortestPathsOutcome::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::path_search::Float64ShortestPathsOutcome>, campion::path_search::PathError>(campion::diplomat::Err<campion::path_search::PathError>(campion::path_search::PathError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::path_search::Int64ShortestPathsOutcome>, campion::path_search::PathError> bellman_ford(const campion::graph::Digraph& graph, campion::diplomat::span<const int64_t> weights, uint32_t source) {
    auto result = campion::path_search::capi::campion_path_search_bellman_ford_directed_int64(graph.AsFFI(),
        {weights.data(), weights.size()},
        source);
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::path_search::Int64ShortestPathsOutcome>, campion::path_search::PathError>(campion::diplomat::Ok<std::unique_ptr<campion::path_search::Int64ShortestPathsOutcome>>(std::unique_ptr<campion::path_search::Int64ShortestPathsOutcome>(campion::path_search::Int64ShortestPathsOutcome::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::path_search::Int64ShortestPathsOutcome>, campion::path_search::PathError>(campion::diplomat::Err<campion::path_search::PathError>(campion::path_search::PathError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::path_search::Float64ShortestPathsOutcome>, campion::path_search::PathError> bellman_ford(const campion::graph::Graph& graph, campion::diplomat::span<const double> weights, uint32_t source) {
    auto result = campion::path_search::capi::campion_path_search_bellman_ford_undirected_float64(graph.AsFFI(),
        {weights.data(), weights.size()},
        source);
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::path_search::Float64ShortestPathsOutcome>, campion::path_search::PathError>(campion::diplomat::Ok<std::unique_ptr<campion::path_search::Float64ShortestPathsOutcome>>(std::unique_ptr<campion::path_search::Float64ShortestPathsOutcome>(campion::path_search::Float64ShortestPathsOutcome::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::path_search::Float64ShortestPathsOutcome>, campion::path_search::PathError>(campion::diplomat::Err<campion::path_search::PathError>(campion::path_search::PathError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::path_search::Int64ShortestPathsOutcome>, campion::path_search::PathError> bellman_ford(const campion::graph::Graph& graph, campion::diplomat::span<const int64_t> weights, uint32_t source) {
    auto result = campion::path_search::capi::campion_path_search_bellman_ford_undirected_int64(graph.AsFFI(),
        {weights.data(), weights.size()},
        source);
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::path_search::Int64ShortestPathsOutcome>, campion::path_search::PathError>(campion::diplomat::Ok<std::unique_ptr<campion::path_search::Int64ShortestPathsOutcome>>(std::unique_ptr<campion::path_search::Int64ShortestPathsOutcome>(campion::path_search::Int64ShortestPathsOutcome::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::path_search::Int64ShortestPathsOutcome>, campion::path_search::PathError>(campion::diplomat::Err<campion::path_search::PathError>(campion::path_search::PathError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::path_search::Float64LongestPathsOutcome>, campion::path_search::PathError> dag_longest_paths(const campion::graph::Digraph& graph, campion::diplomat::span<const double> weights, uint32_t source) {
    auto result = campion::path_search::capi::campion_path_search_dag_longest_paths_directed_float64(graph.AsFFI(),
        {weights.data(), weights.size()},
        source);
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::path_search::Float64LongestPathsOutcome>, campion::path_search::PathError>(campion::diplomat::Ok<std::unique_ptr<campion::path_search::Float64LongestPathsOutcome>>(std::unique_ptr<campion::path_search::Float64LongestPathsOutcome>(campion::path_search::Float64LongestPathsOutcome::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::path_search::Float64LongestPathsOutcome>, campion::path_search::PathError>(campion::diplomat::Err<campion::path_search::PathError>(campion::path_search::PathError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::path_search::Int64LongestPathsOutcome>, campion::path_search::PathError> dag_longest_paths(const campion::graph::Digraph& graph, campion::diplomat::span<const int64_t> weights, uint32_t source) {
    auto result = campion::path_search::capi::campion_path_search_dag_longest_paths_directed_int64(graph.AsFFI(),
        {weights.data(), weights.size()},
        source);
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::path_search::Int64LongestPathsOutcome>, campion::path_search::PathError>(campion::diplomat::Ok<std::unique_ptr<campion::path_search::Int64LongestPathsOutcome>>(std::unique_ptr<campion::path_search::Int64LongestPathsOutcome>(campion::path_search::Int64LongestPathsOutcome::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::path_search::Int64LongestPathsOutcome>, campion::path_search::PathError>(campion::diplomat::Err<campion::path_search::PathError>(campion::path_search::PathError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::path_search::Float64LongestPathsOutcome>, campion::path_search::PathError> dag_longest_paths(const campion::graph::Graph& graph, campion::diplomat::span<const double> weights, uint32_t source) {
    auto result = campion::path_search::capi::campion_path_search_dag_longest_paths_undirected_float64(graph.AsFFI(),
        {weights.data(), weights.size()},
        source);
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::path_search::Float64LongestPathsOutcome>, campion::path_search::PathError>(campion::diplomat::Ok<std::unique_ptr<campion::path_search::Float64LongestPathsOutcome>>(std::unique_ptr<campion::path_search::Float64LongestPathsOutcome>(campion::path_search::Float64LongestPathsOutcome::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::path_search::Float64LongestPathsOutcome>, campion::path_search::PathError>(campion::diplomat::Err<campion::path_search::PathError>(campion::path_search::PathError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::path_search::Int64LongestPathsOutcome>, campion::path_search::PathError> dag_longest_paths(const campion::graph::Graph& graph, campion::diplomat::span<const int64_t> weights, uint32_t source) {
    auto result = campion::path_search::capi::campion_path_search_dag_longest_paths_undirected_int64(graph.AsFFI(),
        {weights.data(), weights.size()},
        source);
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::path_search::Int64LongestPathsOutcome>, campion::path_search::PathError>(campion::diplomat::Ok<std::unique_ptr<campion::path_search::Int64LongestPathsOutcome>>(std::unique_ptr<campion::path_search::Int64LongestPathsOutcome>(campion::path_search::Int64LongestPathsOutcome::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::path_search::Int64LongestPathsOutcome>, campion::path_search::PathError>(campion::diplomat::Err<campion::path_search::PathError>(campion::path_search::PathError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::path_search::Float64ShortestPathsOutcome>, campion::path_search::PathError> dag_shortest_paths(const campion::graph::Digraph& graph, campion::diplomat::span<const double> weights, uint32_t source) {
    auto result = campion::path_search::capi::campion_path_search_dag_shortest_paths_directed_float64(graph.AsFFI(),
        {weights.data(), weights.size()},
        source);
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::path_search::Float64ShortestPathsOutcome>, campion::path_search::PathError>(campion::diplomat::Ok<std::unique_ptr<campion::path_search::Float64ShortestPathsOutcome>>(std::unique_ptr<campion::path_search::Float64ShortestPathsOutcome>(campion::path_search::Float64ShortestPathsOutcome::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::path_search::Float64ShortestPathsOutcome>, campion::path_search::PathError>(campion::diplomat::Err<campion::path_search::PathError>(campion::path_search::PathError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::path_search::Int64ShortestPathsOutcome>, campion::path_search::PathError> dag_shortest_paths(const campion::graph::Digraph& graph, campion::diplomat::span<const int64_t> weights, uint32_t source) {
    auto result = campion::path_search::capi::campion_path_search_dag_shortest_paths_directed_int64(graph.AsFFI(),
        {weights.data(), weights.size()},
        source);
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::path_search::Int64ShortestPathsOutcome>, campion::path_search::PathError>(campion::diplomat::Ok<std::unique_ptr<campion::path_search::Int64ShortestPathsOutcome>>(std::unique_ptr<campion::path_search::Int64ShortestPathsOutcome>(campion::path_search::Int64ShortestPathsOutcome::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::path_search::Int64ShortestPathsOutcome>, campion::path_search::PathError>(campion::diplomat::Err<campion::path_search::PathError>(campion::path_search::PathError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::path_search::Float64ShortestPathsOutcome>, campion::path_search::PathError> dag_shortest_paths(const campion::graph::Graph& graph, campion::diplomat::span<const double> weights, uint32_t source) {
    auto result = campion::path_search::capi::campion_path_search_dag_shortest_paths_undirected_float64(graph.AsFFI(),
        {weights.data(), weights.size()},
        source);
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::path_search::Float64ShortestPathsOutcome>, campion::path_search::PathError>(campion::diplomat::Ok<std::unique_ptr<campion::path_search::Float64ShortestPathsOutcome>>(std::unique_ptr<campion::path_search::Float64ShortestPathsOutcome>(campion::path_search::Float64ShortestPathsOutcome::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::path_search::Float64ShortestPathsOutcome>, campion::path_search::PathError>(campion::diplomat::Err<campion::path_search::PathError>(campion::path_search::PathError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::path_search::Int64ShortestPathsOutcome>, campion::path_search::PathError> dag_shortest_paths(const campion::graph::Graph& graph, campion::diplomat::span<const int64_t> weights, uint32_t source) {
    auto result = campion::path_search::capi::campion_path_search_dag_shortest_paths_undirected_int64(graph.AsFFI(),
        {weights.data(), weights.size()},
        source);
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::path_search::Int64ShortestPathsOutcome>, campion::path_search::PathError>(campion::diplomat::Ok<std::unique_ptr<campion::path_search::Int64ShortestPathsOutcome>>(std::unique_ptr<campion::path_search::Int64ShortestPathsOutcome>(campion::path_search::Int64ShortestPathsOutcome::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::path_search::Int64ShortestPathsOutcome>, campion::path_search::PathError>(campion::diplomat::Err<campion::path_search::PathError>(campion::path_search::PathError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::path_search::Float64AllPairsOutcome>, campion::path_search::PathError> floyd_warshall(const campion::graph::Digraph& graph, campion::diplomat::span<const double> weights) {
    auto result = campion::path_search::capi::campion_path_search_floyd_warshall_directed_float64(graph.AsFFI(),
        {weights.data(), weights.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::path_search::Float64AllPairsOutcome>, campion::path_search::PathError>(campion::diplomat::Ok<std::unique_ptr<campion::path_search::Float64AllPairsOutcome>>(std::unique_ptr<campion::path_search::Float64AllPairsOutcome>(campion::path_search::Float64AllPairsOutcome::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::path_search::Float64AllPairsOutcome>, campion::path_search::PathError>(campion::diplomat::Err<campion::path_search::PathError>(campion::path_search::PathError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::path_search::Int64AllPairsOutcome>, campion::path_search::PathError> floyd_warshall(const campion::graph::Digraph& graph, campion::diplomat::span<const int64_t> weights) {
    auto result = campion::path_search::capi::campion_path_search_floyd_warshall_directed_int64(graph.AsFFI(),
        {weights.data(), weights.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::path_search::Int64AllPairsOutcome>, campion::path_search::PathError>(campion::diplomat::Ok<std::unique_ptr<campion::path_search::Int64AllPairsOutcome>>(std::unique_ptr<campion::path_search::Int64AllPairsOutcome>(campion::path_search::Int64AllPairsOutcome::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::path_search::Int64AllPairsOutcome>, campion::path_search::PathError>(campion::diplomat::Err<campion::path_search::PathError>(campion::path_search::PathError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::path_search::Float64AllPairsOutcome>, campion::path_search::PathError> floyd_warshall(const campion::graph::Graph& graph, campion::diplomat::span<const double> weights) {
    auto result = campion::path_search::capi::campion_path_search_floyd_warshall_undirected_float64(graph.AsFFI(),
        {weights.data(), weights.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::path_search::Float64AllPairsOutcome>, campion::path_search::PathError>(campion::diplomat::Ok<std::unique_ptr<campion::path_search::Float64AllPairsOutcome>>(std::unique_ptr<campion::path_search::Float64AllPairsOutcome>(campion::path_search::Float64AllPairsOutcome::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::path_search::Float64AllPairsOutcome>, campion::path_search::PathError>(campion::diplomat::Err<campion::path_search::PathError>(campion::path_search::PathError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::path_search::Int64AllPairsOutcome>, campion::path_search::PathError> floyd_warshall(const campion::graph::Graph& graph, campion::diplomat::span<const int64_t> weights) {
    auto result = campion::path_search::capi::campion_path_search_floyd_warshall_undirected_int64(graph.AsFFI(),
        {weights.data(), weights.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::path_search::Int64AllPairsOutcome>, campion::path_search::PathError>(campion::diplomat::Ok<std::unique_ptr<campion::path_search::Int64AllPairsOutcome>>(std::unique_ptr<campion::path_search::Int64AllPairsOutcome>(campion::path_search::Int64AllPairsOutcome::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::path_search::Int64AllPairsOutcome>, campion::path_search::PathError>(campion::diplomat::Err<campion::path_search::PathError>(campion::path_search::PathError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::path_search::Float64AllPairsOutcome>, campion::path_search::PathError> johnson(const campion::graph::Digraph& graph, campion::diplomat::span<const double> weights) {
    auto result = campion::path_search::capi::campion_path_search_johnson_directed_float64(graph.AsFFI(),
        {weights.data(), weights.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::path_search::Float64AllPairsOutcome>, campion::path_search::PathError>(campion::diplomat::Ok<std::unique_ptr<campion::path_search::Float64AllPairsOutcome>>(std::unique_ptr<campion::path_search::Float64AllPairsOutcome>(campion::path_search::Float64AllPairsOutcome::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::path_search::Float64AllPairsOutcome>, campion::path_search::PathError>(campion::diplomat::Err<campion::path_search::PathError>(campion::path_search::PathError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::path_search::Int64AllPairsOutcome>, campion::path_search::PathError> johnson(const campion::graph::Digraph& graph, campion::diplomat::span<const int64_t> weights) {
    auto result = campion::path_search::capi::campion_path_search_johnson_directed_int64(graph.AsFFI(),
        {weights.data(), weights.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::path_search::Int64AllPairsOutcome>, campion::path_search::PathError>(campion::diplomat::Ok<std::unique_ptr<campion::path_search::Int64AllPairsOutcome>>(std::unique_ptr<campion::path_search::Int64AllPairsOutcome>(campion::path_search::Int64AllPairsOutcome::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::path_search::Int64AllPairsOutcome>, campion::path_search::PathError>(campion::diplomat::Err<campion::path_search::PathError>(campion::path_search::PathError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::path_search::Float64AllPairsOutcome>, campion::path_search::PathError> johnson(const campion::graph::Graph& graph, campion::diplomat::span<const double> weights) {
    auto result = campion::path_search::capi::campion_path_search_johnson_undirected_float64(graph.AsFFI(),
        {weights.data(), weights.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::path_search::Float64AllPairsOutcome>, campion::path_search::PathError>(campion::diplomat::Ok<std::unique_ptr<campion::path_search::Float64AllPairsOutcome>>(std::unique_ptr<campion::path_search::Float64AllPairsOutcome>(campion::path_search::Float64AllPairsOutcome::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::path_search::Float64AllPairsOutcome>, campion::path_search::PathError>(campion::diplomat::Err<campion::path_search::PathError>(campion::path_search::PathError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::path_search::Int64AllPairsOutcome>, campion::path_search::PathError> johnson(const campion::graph::Graph& graph, campion::diplomat::span<const int64_t> weights) {
    auto result = campion::path_search::capi::campion_path_search_johnson_undirected_int64(graph.AsFFI(),
        {weights.data(), weights.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::path_search::Int64AllPairsOutcome>, campion::path_search::PathError>(campion::diplomat::Ok<std::unique_ptr<campion::path_search::Int64AllPairsOutcome>>(std::unique_ptr<campion::path_search::Int64AllPairsOutcome>(campion::path_search::Int64AllPairsOutcome::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::path_search::Int64AllPairsOutcome>, campion::path_search::PathError>(campion::diplomat::Err<campion::path_search::PathError>(campion::path_search::PathError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::path_search::MeanCycleOutcome>, campion::path_search::PathError> min_mean_cycle(const campion::graph::Digraph& graph, campion::diplomat::span<const int64_t> weights) {
    auto result = campion::path_search::capi::campion_path_search_min_mean_cycle(graph.AsFFI(),
        {weights.data(), weights.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::path_search::MeanCycleOutcome>, campion::path_search::PathError>(campion::diplomat::Ok<std::unique_ptr<campion::path_search::MeanCycleOutcome>>(std::unique_ptr<campion::path_search::MeanCycleOutcome>(campion::path_search::MeanCycleOutcome::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::path_search::MeanCycleOutcome>, campion::path_search::PathError>(campion::diplomat::Err<campion::path_search::PathError>(campion::path_search::PathError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::path_search::RatioCycleOutcome>, campion::path_search::PathError> min_ratio_cycle(const campion::graph::Digraph& graph, campion::diplomat::span<const int64_t> weights, campion::diplomat::span<const int64_t> times) {
    auto result = campion::path_search::capi::campion_path_search_min_ratio_cycle(graph.AsFFI(),
        {weights.data(), weights.size()},
        {times.data(), times.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::path_search::RatioCycleOutcome>, campion::path_search::PathError>(campion::diplomat::Ok<std::unique_ptr<campion::path_search::RatioCycleOutcome>>(std::unique_ptr<campion::path_search::RatioCycleOutcome>(campion::path_search::RatioCycleOutcome::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::path_search::RatioCycleOutcome>, campion::path_search::PathError>(campion::diplomat::Err<campion::path_search::PathError>(campion::path_search::PathError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::path_search::SimplePaths>, campion::path_search::PathError> yen(const campion::graph::Digraph& graph, campion::diplomat::span<const int64_t> weights, uint32_t source, uint32_t target, size_t k) {
    auto result = campion::path_search::capi::campion_path_search_yen_directed(graph.AsFFI(),
        {weights.data(), weights.size()},
        source,
        target,
        k);
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::path_search::SimplePaths>, campion::path_search::PathError>(campion::diplomat::Ok<std::unique_ptr<campion::path_search::SimplePaths>>(std::unique_ptr<campion::path_search::SimplePaths>(campion::path_search::SimplePaths::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::path_search::SimplePaths>, campion::path_search::PathError>(campion::diplomat::Err<campion::path_search::PathError>(campion::path_search::PathError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::path_search::SimplePaths>, campion::path_search::PathError> yen(const campion::graph::Graph& graph, campion::diplomat::span<const int64_t> weights, uint32_t source, uint32_t target, size_t k) {
    auto result = campion::path_search::capi::campion_path_search_yen_undirected(graph.AsFFI(),
        {weights.data(), weights.size()},
        source,
        target,
        k);
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::path_search::SimplePaths>, campion::path_search::PathError>(campion::diplomat::Ok<std::unique_ptr<campion::path_search::SimplePaths>>(std::unique_ptr<campion::path_search::SimplePaths>(campion::path_search::SimplePaths::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::path_search::SimplePaths>, campion::path_search::PathError>(campion::diplomat::Err<campion::path_search::PathError>(campion::path_search::PathError::FromFFI(result.err)));
}

} // namespace
#endif // CAMPION_path_search_free_functions_HPP
