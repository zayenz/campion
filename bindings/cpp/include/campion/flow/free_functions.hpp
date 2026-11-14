#ifndef CAMPION_flow_free_functions_HPP
#define CAMPION_flow_free_functions_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "Float64BipartiteOutcome.hpp"
#include "Float64FlowOutcome.hpp"
#include "FlowError.hpp"
#include "Int64BipartiteOutcome.hpp"
#include "Int64FlowOutcome.hpp"
#include "PostmanOutcome.hpp"
#include "../graph/Digraph.hpp"
#include "../graph/Graph.hpp"


namespace campion::flow {
namespace capi {
    extern "C" {

    typedef struct campion_flow_b_matching_float64_result {union {campion::flow::capi::Float64BipartiteOutcome* ok; campion::flow::capi::FlowError err;}; bool is_ok;} campion_flow_b_matching_float64_result;
    campion_flow_b_matching_float64_result campion_flow_b_matching_float64(campion::diplomat::capi::DiplomatI64View row_degrees, campion::diplomat::capi::DiplomatI64View column_degrees, campion::diplomat::capi::DiplomatU32View rows, campion::diplomat::capi::DiplomatU32View columns, campion::diplomat::capi::DiplomatF64View costs);

    typedef struct campion_flow_b_matching_int64_result {union {campion::flow::capi::Int64BipartiteOutcome* ok; campion::flow::capi::FlowError err;}; bool is_ok;} campion_flow_b_matching_int64_result;
    campion_flow_b_matching_int64_result campion_flow_b_matching_int64(campion::diplomat::capi::DiplomatI64View row_degrees, campion::diplomat::capi::DiplomatI64View column_degrees, campion::diplomat::capi::DiplomatU32View rows, campion::diplomat::capi::DiplomatU32View columns, campion::diplomat::capi::DiplomatI64View costs);

    typedef struct campion_flow_chinese_postman_directed_result {union {campion::flow::capi::PostmanOutcome* ok; campion::flow::capi::FlowError err;}; bool is_ok;} campion_flow_chinese_postman_directed_result;
    campion_flow_chinese_postman_directed_result campion_flow_chinese_postman_directed(const campion::graph::capi::Digraph* graph, campion::diplomat::capi::DiplomatI64View weights);

    typedef struct campion_flow_chinese_postman_undirected_result {union {campion::flow::capi::PostmanOutcome* ok; campion::flow::capi::FlowError err;}; bool is_ok;} campion_flow_chinese_postman_undirected_result;
    campion_flow_chinese_postman_undirected_result campion_flow_chinese_postman_undirected(const campion::graph::capi::Graph* graph, campion::diplomat::capi::DiplomatI64View weights);

    typedef struct campion_flow_network_simplex_result {union {campion::flow::capi::Int64FlowOutcome* ok; campion::flow::capi::FlowError err;}; bool is_ok;} campion_flow_network_simplex_result;
    campion_flow_network_simplex_result campion_flow_network_simplex(const campion::graph::capi::Digraph* graph, campion::diplomat::capi::DiplomatI64View supplies, campion::diplomat::capi::DiplomatI64View capacities, campion::diplomat::capi::DiplomatI64View costs, campion::diplomat::capi::DiplomatI64View lower_bounds);

    typedef struct campion_flow_semi_assignment_float64_result {union {campion::flow::capi::Float64BipartiteOutcome* ok; campion::flow::capi::FlowError err;}; bool is_ok;} campion_flow_semi_assignment_float64_result;
    campion_flow_semi_assignment_float64_result campion_flow_semi_assignment_float64(uint32_t row_count, campion::diplomat::capi::DiplomatI64View lower_quotas, campion::diplomat::capi::DiplomatI64View upper_quotas, campion::diplomat::capi::DiplomatU32View rows, campion::diplomat::capi::DiplomatU32View columns, campion::diplomat::capi::DiplomatF64View costs);

    typedef struct campion_flow_semi_assignment_int64_result {union {campion::flow::capi::Int64BipartiteOutcome* ok; campion::flow::capi::FlowError err;}; bool is_ok;} campion_flow_semi_assignment_int64_result;
    campion_flow_semi_assignment_int64_result campion_flow_semi_assignment_int64(uint32_t row_count, campion::diplomat::capi::DiplomatI64View lower_quotas, campion::diplomat::capi::DiplomatI64View upper_quotas, campion::diplomat::capi::DiplomatU32View rows, campion::diplomat::capi::DiplomatU32View columns, campion::diplomat::capi::DiplomatI64View costs);

    typedef struct campion_flow_ssp_float64_result {union {campion::flow::capi::Float64FlowOutcome* ok; campion::flow::capi::FlowError err;}; bool is_ok;} campion_flow_ssp_float64_result;
    campion_flow_ssp_float64_result campion_flow_ssp_float64(const campion::graph::capi::Digraph* graph, campion::diplomat::capi::DiplomatI64View supplies, campion::diplomat::capi::DiplomatI64View capacities, campion::diplomat::capi::DiplomatF64View costs, campion::diplomat::capi::DiplomatI64View lower_bounds);

    typedef struct campion_flow_ssp_int64_result {union {campion::flow::capi::Int64FlowOutcome* ok; campion::flow::capi::FlowError err;}; bool is_ok;} campion_flow_ssp_int64_result;
    campion_flow_ssp_int64_result campion_flow_ssp_int64(const campion::graph::capi::Digraph* graph, campion::diplomat::capi::DiplomatI64View supplies, campion::diplomat::capi::DiplomatI64View capacities, campion::diplomat::capi::DiplomatI64View costs, campion::diplomat::capi::DiplomatI64View lower_bounds);

    typedef struct campion_flow_transportation_float64_result {union {campion::flow::capi::Float64BipartiteOutcome* ok; campion::flow::capi::FlowError err;}; bool is_ok;} campion_flow_transportation_float64_result;
    campion_flow_transportation_float64_result campion_flow_transportation_float64(campion::diplomat::capi::DiplomatI64View supplies, campion::diplomat::capi::DiplomatI64View demands, campion::diplomat::capi::DiplomatU32View rows, campion::diplomat::capi::DiplomatU32View columns, campion::diplomat::capi::DiplomatF64View costs);

    typedef struct campion_flow_transportation_int64_result {union {campion::flow::capi::Int64BipartiteOutcome* ok; campion::flow::capi::FlowError err;}; bool is_ok;} campion_flow_transportation_int64_result;
    campion_flow_transportation_int64_result campion_flow_transportation_int64(campion::diplomat::capi::DiplomatI64View supplies, campion::diplomat::capi::DiplomatI64View demands, campion::diplomat::capi::DiplomatU32View rows, campion::diplomat::capi::DiplomatU32View columns, campion::diplomat::capi::DiplomatI64View costs);

    } // extern "C"
} // namespace capi
} // namespace

namespace campion::flow {

inline campion::diplomat::result<std::unique_ptr<campion::flow::Float64BipartiteOutcome>, campion::flow::FlowError> b_matching(campion::diplomat::span<const int64_t> row_degrees, campion::diplomat::span<const int64_t> column_degrees, campion::diplomat::span<const uint32_t> rows, campion::diplomat::span<const uint32_t> columns, campion::diplomat::span<const double> costs) {
    auto result = campion::flow::capi::campion_flow_b_matching_float64({row_degrees.data(), row_degrees.size()},
        {column_degrees.data(), column_degrees.size()},
        {rows.data(), rows.size()},
        {columns.data(), columns.size()},
        {costs.data(), costs.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::flow::Float64BipartiteOutcome>, campion::flow::FlowError>(campion::diplomat::Ok<std::unique_ptr<campion::flow::Float64BipartiteOutcome>>(std::unique_ptr<campion::flow::Float64BipartiteOutcome>(campion::flow::Float64BipartiteOutcome::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::flow::Float64BipartiteOutcome>, campion::flow::FlowError>(campion::diplomat::Err<campion::flow::FlowError>(campion::flow::FlowError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::flow::Int64BipartiteOutcome>, campion::flow::FlowError> b_matching(campion::diplomat::span<const int64_t> row_degrees, campion::diplomat::span<const int64_t> column_degrees, campion::diplomat::span<const uint32_t> rows, campion::diplomat::span<const uint32_t> columns, campion::diplomat::span<const int64_t> costs) {
    auto result = campion::flow::capi::campion_flow_b_matching_int64({row_degrees.data(), row_degrees.size()},
        {column_degrees.data(), column_degrees.size()},
        {rows.data(), rows.size()},
        {columns.data(), columns.size()},
        {costs.data(), costs.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::flow::Int64BipartiteOutcome>, campion::flow::FlowError>(campion::diplomat::Ok<std::unique_ptr<campion::flow::Int64BipartiteOutcome>>(std::unique_ptr<campion::flow::Int64BipartiteOutcome>(campion::flow::Int64BipartiteOutcome::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::flow::Int64BipartiteOutcome>, campion::flow::FlowError>(campion::diplomat::Err<campion::flow::FlowError>(campion::flow::FlowError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::flow::PostmanOutcome>, campion::flow::FlowError> chinese_postman(const campion::graph::Digraph& graph, campion::diplomat::span<const int64_t> weights) {
    auto result = campion::flow::capi::campion_flow_chinese_postman_directed(graph.AsFFI(),
        {weights.data(), weights.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::flow::PostmanOutcome>, campion::flow::FlowError>(campion::diplomat::Ok<std::unique_ptr<campion::flow::PostmanOutcome>>(std::unique_ptr<campion::flow::PostmanOutcome>(campion::flow::PostmanOutcome::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::flow::PostmanOutcome>, campion::flow::FlowError>(campion::diplomat::Err<campion::flow::FlowError>(campion::flow::FlowError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::flow::PostmanOutcome>, campion::flow::FlowError> chinese_postman(const campion::graph::Graph& graph, campion::diplomat::span<const int64_t> weights) {
    auto result = campion::flow::capi::campion_flow_chinese_postman_undirected(graph.AsFFI(),
        {weights.data(), weights.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::flow::PostmanOutcome>, campion::flow::FlowError>(campion::diplomat::Ok<std::unique_ptr<campion::flow::PostmanOutcome>>(std::unique_ptr<campion::flow::PostmanOutcome>(campion::flow::PostmanOutcome::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::flow::PostmanOutcome>, campion::flow::FlowError>(campion::diplomat::Err<campion::flow::FlowError>(campion::flow::FlowError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::flow::Int64FlowOutcome>, campion::flow::FlowError> network_simplex(const campion::graph::Digraph& graph, campion::diplomat::span<const int64_t> supplies, campion::diplomat::span<const int64_t> capacities, campion::diplomat::span<const int64_t> costs, campion::diplomat::span<const int64_t> lower_bounds) {
    auto result = campion::flow::capi::campion_flow_network_simplex(graph.AsFFI(),
        {supplies.data(), supplies.size()},
        {capacities.data(), capacities.size()},
        {costs.data(), costs.size()},
        {lower_bounds.data(), lower_bounds.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::flow::Int64FlowOutcome>, campion::flow::FlowError>(campion::diplomat::Ok<std::unique_ptr<campion::flow::Int64FlowOutcome>>(std::unique_ptr<campion::flow::Int64FlowOutcome>(campion::flow::Int64FlowOutcome::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::flow::Int64FlowOutcome>, campion::flow::FlowError>(campion::diplomat::Err<campion::flow::FlowError>(campion::flow::FlowError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::flow::Float64BipartiteOutcome>, campion::flow::FlowError> semi_assignment(uint32_t row_count, campion::diplomat::span<const int64_t> lower_quotas, campion::diplomat::span<const int64_t> upper_quotas, campion::diplomat::span<const uint32_t> rows, campion::diplomat::span<const uint32_t> columns, campion::diplomat::span<const double> costs) {
    auto result = campion::flow::capi::campion_flow_semi_assignment_float64(row_count,
        {lower_quotas.data(), lower_quotas.size()},
        {upper_quotas.data(), upper_quotas.size()},
        {rows.data(), rows.size()},
        {columns.data(), columns.size()},
        {costs.data(), costs.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::flow::Float64BipartiteOutcome>, campion::flow::FlowError>(campion::diplomat::Ok<std::unique_ptr<campion::flow::Float64BipartiteOutcome>>(std::unique_ptr<campion::flow::Float64BipartiteOutcome>(campion::flow::Float64BipartiteOutcome::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::flow::Float64BipartiteOutcome>, campion::flow::FlowError>(campion::diplomat::Err<campion::flow::FlowError>(campion::flow::FlowError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::flow::Int64BipartiteOutcome>, campion::flow::FlowError> semi_assignment(uint32_t row_count, campion::diplomat::span<const int64_t> lower_quotas, campion::diplomat::span<const int64_t> upper_quotas, campion::diplomat::span<const uint32_t> rows, campion::diplomat::span<const uint32_t> columns, campion::diplomat::span<const int64_t> costs) {
    auto result = campion::flow::capi::campion_flow_semi_assignment_int64(row_count,
        {lower_quotas.data(), lower_quotas.size()},
        {upper_quotas.data(), upper_quotas.size()},
        {rows.data(), rows.size()},
        {columns.data(), columns.size()},
        {costs.data(), costs.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::flow::Int64BipartiteOutcome>, campion::flow::FlowError>(campion::diplomat::Ok<std::unique_ptr<campion::flow::Int64BipartiteOutcome>>(std::unique_ptr<campion::flow::Int64BipartiteOutcome>(campion::flow::Int64BipartiteOutcome::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::flow::Int64BipartiteOutcome>, campion::flow::FlowError>(campion::diplomat::Err<campion::flow::FlowError>(campion::flow::FlowError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::flow::Float64FlowOutcome>, campion::flow::FlowError> ssp(const campion::graph::Digraph& graph, campion::diplomat::span<const int64_t> supplies, campion::diplomat::span<const int64_t> capacities, campion::diplomat::span<const double> costs, campion::diplomat::span<const int64_t> lower_bounds) {
    auto result = campion::flow::capi::campion_flow_ssp_float64(graph.AsFFI(),
        {supplies.data(), supplies.size()},
        {capacities.data(), capacities.size()},
        {costs.data(), costs.size()},
        {lower_bounds.data(), lower_bounds.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::flow::Float64FlowOutcome>, campion::flow::FlowError>(campion::diplomat::Ok<std::unique_ptr<campion::flow::Float64FlowOutcome>>(std::unique_ptr<campion::flow::Float64FlowOutcome>(campion::flow::Float64FlowOutcome::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::flow::Float64FlowOutcome>, campion::flow::FlowError>(campion::diplomat::Err<campion::flow::FlowError>(campion::flow::FlowError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::flow::Int64FlowOutcome>, campion::flow::FlowError> ssp(const campion::graph::Digraph& graph, campion::diplomat::span<const int64_t> supplies, campion::diplomat::span<const int64_t> capacities, campion::diplomat::span<const int64_t> costs, campion::diplomat::span<const int64_t> lower_bounds) {
    auto result = campion::flow::capi::campion_flow_ssp_int64(graph.AsFFI(),
        {supplies.data(), supplies.size()},
        {capacities.data(), capacities.size()},
        {costs.data(), costs.size()},
        {lower_bounds.data(), lower_bounds.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::flow::Int64FlowOutcome>, campion::flow::FlowError>(campion::diplomat::Ok<std::unique_ptr<campion::flow::Int64FlowOutcome>>(std::unique_ptr<campion::flow::Int64FlowOutcome>(campion::flow::Int64FlowOutcome::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::flow::Int64FlowOutcome>, campion::flow::FlowError>(campion::diplomat::Err<campion::flow::FlowError>(campion::flow::FlowError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::flow::Float64BipartiteOutcome>, campion::flow::FlowError> transportation(campion::diplomat::span<const int64_t> supplies, campion::diplomat::span<const int64_t> demands, campion::diplomat::span<const uint32_t> rows, campion::diplomat::span<const uint32_t> columns, campion::diplomat::span<const double> costs) {
    auto result = campion::flow::capi::campion_flow_transportation_float64({supplies.data(), supplies.size()},
        {demands.data(), demands.size()},
        {rows.data(), rows.size()},
        {columns.data(), columns.size()},
        {costs.data(), costs.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::flow::Float64BipartiteOutcome>, campion::flow::FlowError>(campion::diplomat::Ok<std::unique_ptr<campion::flow::Float64BipartiteOutcome>>(std::unique_ptr<campion::flow::Float64BipartiteOutcome>(campion::flow::Float64BipartiteOutcome::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::flow::Float64BipartiteOutcome>, campion::flow::FlowError>(campion::diplomat::Err<campion::flow::FlowError>(campion::flow::FlowError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::flow::Int64BipartiteOutcome>, campion::flow::FlowError> transportation(campion::diplomat::span<const int64_t> supplies, campion::diplomat::span<const int64_t> demands, campion::diplomat::span<const uint32_t> rows, campion::diplomat::span<const uint32_t> columns, campion::diplomat::span<const int64_t> costs) {
    auto result = campion::flow::capi::campion_flow_transportation_int64({supplies.data(), supplies.size()},
        {demands.data(), demands.size()},
        {rows.data(), rows.size()},
        {columns.data(), columns.size()},
        {costs.data(), costs.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::flow::Int64BipartiteOutcome>, campion::flow::FlowError>(campion::diplomat::Ok<std::unique_ptr<campion::flow::Int64BipartiteOutcome>>(std::unique_ptr<campion::flow::Int64BipartiteOutcome>(campion::flow::Int64BipartiteOutcome::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::flow::Int64BipartiteOutcome>, campion::flow::FlowError>(campion::diplomat::Err<campion::flow::FlowError>(campion::flow::FlowError::FromFFI(result.err)));
}

} // namespace
#endif // CAMPION_flow_free_functions_HPP
