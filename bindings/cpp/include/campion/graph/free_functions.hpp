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
#include "Float64Forest.hpp"
#include "ForestError.hpp"
#include "Graph.hpp"
#include "Int64Forest.hpp"


namespace campion::graph {
namespace capi {
    extern "C" {

    typedef struct campion_graph_minimum_spanning_forest_float64_result {union {campion::graph::capi::Float64Forest* ok; campion::graph::capi::ForestError err;}; bool is_ok;} campion_graph_minimum_spanning_forest_float64_result;
    campion_graph_minimum_spanning_forest_float64_result campion_graph_minimum_spanning_forest_float64(const campion::graph::capi::Graph* graph, campion::diplomat::capi::DiplomatF64View weights);

    typedef struct campion_graph_minimum_spanning_forest_int64_result {union {campion::graph::capi::Int64Forest* ok; campion::graph::capi::ForestError err;}; bool is_ok;} campion_graph_minimum_spanning_forest_int64_result;
    campion_graph_minimum_spanning_forest_int64_result campion_graph_minimum_spanning_forest_int64(const campion::graph::capi::Graph* graph, campion::diplomat::capi::DiplomatI64View weights);

    } // extern "C"
} // namespace capi
} // namespace

namespace campion::graph {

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
