#ifndef CAMPION_graph_free_functions_HPP
#define CAMPION_graph_free_functions_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "CutError.hpp"
#include "CutTreeError.hpp"
#include "Float64CutOutcome.hpp"
#include "Float64CutTree.hpp"
#include "Float64Forest.hpp"
#include "ForestError.hpp"
#include "Graph.hpp"
#include "Int64CutOutcome.hpp"
#include "Int64CutTree.hpp"
#include "Int64Forest.hpp"


namespace campion::graph {
namespace capi {
    extern "C" {

    typedef struct campion_graph_global_minimum_cut_float64_result {union {campion::graph::capi::Float64CutOutcome* ok; campion::graph::capi::CutError err;}; bool is_ok;} campion_graph_global_minimum_cut_float64_result;
    campion_graph_global_minimum_cut_float64_result campion_graph_global_minimum_cut_float64(const campion::graph::capi::Graph* graph, campion::diplomat::capi::DiplomatF64View weights);

    typedef struct campion_graph_global_minimum_cut_int64_result {union {campion::graph::capi::Int64CutOutcome* ok; campion::graph::capi::CutError err;}; bool is_ok;} campion_graph_global_minimum_cut_int64_result;
    campion_graph_global_minimum_cut_int64_result campion_graph_global_minimum_cut_int64(const campion::graph::capi::Graph* graph, campion::diplomat::capi::DiplomatI64View weights);

    typedef struct campion_graph_minimum_cut_tree_float64_result {union {campion::graph::capi::Float64CutTree* ok; campion::graph::capi::CutTreeError err;}; bool is_ok;} campion_graph_minimum_cut_tree_float64_result;
    campion_graph_minimum_cut_tree_float64_result campion_graph_minimum_cut_tree_float64(const campion::graph::capi::Graph* graph, campion::diplomat::capi::DiplomatF64View weights);

    typedef struct campion_graph_minimum_cut_tree_int64_result {union {campion::graph::capi::Int64CutTree* ok; campion::graph::capi::CutTreeError err;}; bool is_ok;} campion_graph_minimum_cut_tree_int64_result;
    campion_graph_minimum_cut_tree_int64_result campion_graph_minimum_cut_tree_int64(const campion::graph::capi::Graph* graph, campion::diplomat::capi::DiplomatI64View weights);

    typedef struct campion_graph_minimum_spanning_forest_float64_result {union {campion::graph::capi::Float64Forest* ok; campion::graph::capi::ForestError err;}; bool is_ok;} campion_graph_minimum_spanning_forest_float64_result;
    campion_graph_minimum_spanning_forest_float64_result campion_graph_minimum_spanning_forest_float64(const campion::graph::capi::Graph* graph, campion::diplomat::capi::DiplomatF64View weights);

    typedef struct campion_graph_minimum_spanning_forest_int64_result {union {campion::graph::capi::Int64Forest* ok; campion::graph::capi::ForestError err;}; bool is_ok;} campion_graph_minimum_spanning_forest_int64_result;
    campion_graph_minimum_spanning_forest_int64_result campion_graph_minimum_spanning_forest_int64(const campion::graph::capi::Graph* graph, campion::diplomat::capi::DiplomatI64View weights);

    } // extern "C"
} // namespace capi
} // namespace

namespace campion::graph {

inline campion::diplomat::result<std::unique_ptr<campion::graph::Float64CutOutcome>, campion::graph::CutError> global_minimum_cut(const campion::graph::Graph& graph, campion::diplomat::span<const double> weights) {
    auto result = campion::graph::capi::campion_graph_global_minimum_cut_float64(graph.AsFFI(),
        {weights.data(), weights.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::graph::Float64CutOutcome>, campion::graph::CutError>(campion::diplomat::Ok<std::unique_ptr<campion::graph::Float64CutOutcome>>(std::unique_ptr<campion::graph::Float64CutOutcome>(campion::graph::Float64CutOutcome::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::graph::Float64CutOutcome>, campion::graph::CutError>(campion::diplomat::Err<campion::graph::CutError>(campion::graph::CutError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::graph::Int64CutOutcome>, campion::graph::CutError> global_minimum_cut(const campion::graph::Graph& graph, campion::diplomat::span<const int64_t> weights) {
    auto result = campion::graph::capi::campion_graph_global_minimum_cut_int64(graph.AsFFI(),
        {weights.data(), weights.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::graph::Int64CutOutcome>, campion::graph::CutError>(campion::diplomat::Ok<std::unique_ptr<campion::graph::Int64CutOutcome>>(std::unique_ptr<campion::graph::Int64CutOutcome>(campion::graph::Int64CutOutcome::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::graph::Int64CutOutcome>, campion::graph::CutError>(campion::diplomat::Err<campion::graph::CutError>(campion::graph::CutError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::graph::Float64CutTree>, campion::graph::CutTreeError> minimum_cut_tree(const campion::graph::Graph& graph, campion::diplomat::span<const double> weights) {
    auto result = campion::graph::capi::campion_graph_minimum_cut_tree_float64(graph.AsFFI(),
        {weights.data(), weights.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::graph::Float64CutTree>, campion::graph::CutTreeError>(campion::diplomat::Ok<std::unique_ptr<campion::graph::Float64CutTree>>(std::unique_ptr<campion::graph::Float64CutTree>(campion::graph::Float64CutTree::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::graph::Float64CutTree>, campion::graph::CutTreeError>(campion::diplomat::Err<campion::graph::CutTreeError>(campion::graph::CutTreeError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::graph::Int64CutTree>, campion::graph::CutTreeError> minimum_cut_tree(const campion::graph::Graph& graph, campion::diplomat::span<const int64_t> weights) {
    auto result = campion::graph::capi::campion_graph_minimum_cut_tree_int64(graph.AsFFI(),
        {weights.data(), weights.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::graph::Int64CutTree>, campion::graph::CutTreeError>(campion::diplomat::Ok<std::unique_ptr<campion::graph::Int64CutTree>>(std::unique_ptr<campion::graph::Int64CutTree>(campion::graph::Int64CutTree::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::graph::Int64CutTree>, campion::graph::CutTreeError>(campion::diplomat::Err<campion::graph::CutTreeError>(campion::graph::CutTreeError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::graph::Float64Forest>, campion::graph::ForestError> minimum_spanning_forest(const campion::graph::Graph& graph, campion::diplomat::span<const double> weights) {
    auto result = campion::graph::capi::campion_graph_minimum_spanning_forest_float64(graph.AsFFI(),
        {weights.data(), weights.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::graph::Float64Forest>, campion::graph::ForestError>(campion::diplomat::Ok<std::unique_ptr<campion::graph::Float64Forest>>(std::unique_ptr<campion::graph::Float64Forest>(campion::graph::Float64Forest::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::graph::Float64Forest>, campion::graph::ForestError>(campion::diplomat::Err<campion::graph::ForestError>(campion::graph::ForestError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::graph::Int64Forest>, campion::graph::ForestError> minimum_spanning_forest(const campion::graph::Graph& graph, campion::diplomat::span<const int64_t> weights) {
    auto result = campion::graph::capi::campion_graph_minimum_spanning_forest_int64(graph.AsFFI(),
        {weights.data(), weights.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::graph::Int64Forest>, campion::graph::ForestError>(campion::diplomat::Ok<std::unique_ptr<campion::graph::Int64Forest>>(std::unique_ptr<campion::graph::Int64Forest>(campion::graph::Int64Forest::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::graph::Int64Forest>, campion::graph::ForestError>(campion::diplomat::Err<campion::graph::ForestError>(campion::graph::ForestError::FromFFI(result.err)));
}

} // namespace
#endif // CAMPION_graph_free_functions_HPP
